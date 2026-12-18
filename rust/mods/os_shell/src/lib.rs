//! Rust port of `src/nvim/os/shell.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/shell.rs.h (cbindgen).
//!
//! Running the user's 'shell': wildcard expansion through the shell
//! (os_expand_wildcards), building the shell argv from 'shell',
//! 'shellcmdflag', 'shellxquote' and 'shellxescape', `:!` and filters
//! (os_call_shell, call_shell), system()-style capture (os_system,
//! get_cmd_output), and the throttled forwarding of `:!` output to the
//! screen.
//!
//! Only the Linux code is here (plan Q13, `cfg(target_os = "linux")`);
//! shell.c keeps the MSWIN code of do_os_system behind `#ifndef __linux__`.
//!
//! The function statics of shell.c (`did_find_nul`, the throttle state and
//! the skipped-output ring) are Rust statics, used on the main thread only
//! (plan Q6), as in C. buf_T and win_T are opaque: their few fields are
//! reached through the offset enums in nvim-sys/wrapper.h.
#![cfg(target_os = "linux")]

use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr::{null, null_mut};
use nvim_mod_event_rstream::{rstream_init, rstream_start};
use nvim_mod_event_stream::stream_may_close;
use nvim_mod_os_signal::{signal_accept_deadly, signal_reject_deadly};
use nvim_mod_os_time::{os_delay, os_hrtime};
use nvim_sys::ShellOpts::{
    kShellOptDoOut, kShellOptExpand, kShellOptHideMess, kShellOptRead, kShellOptSilent,
    kShellOptWrite,
};
use nvim_sys::String as NvimString;
use nvim_sys::UIExtension::kUIMessages;
use nvim_sys::VimVarIndex::VV_SHELL_ERROR;
use nvim_sys::hlf_T::{HLF_SE, HLF_SO};
use nvim_sys::{
    MAXPATHL, RStream, Rows, State, Stream, StringBuilder, add_pathsep, backslash_halve, buf_T,
    check_secure, cmdline_row, curbuf, curwin, do_profiling, emsg, emsg_silent, gettext, got_int,
    invocation_path_tail, libuv_proc_init, linenr_T, lines_left, loop_poll_events, main_loop,
    make_filter_cmd, ml_append, msg, msg_end, msg_ext_no_fast, msg_ext_set_append,
    msg_ext_set_kind, msg_multiline, msg_no_more, msg_outnum, msg_outtrans, msg_putchar, msg_puts,
    msg_sb_eol, msg_schedule_semsg, msg_start, multiqueue_empty, multiqueue_free,
    multiqueue_new_child, multiqueue_put_event, no_check_timestamps, no_wait_return, os_can_exe,
    os_isdir, os_path_exists, os_remove, p_sh, p_shcf, p_sxe, p_sxq, p_verbose, path_has_wildcard,
    path_tail, proc_spawn, proc_stop, proc_wait, prof_child_enter, prof_child_exit, proftime_T,
    read_buffer_into, sandbox, secure, semsg, set_vim_var_nr, smsg, tag_freematch, ui_busy_start,
    ui_busy_stop, ui_flush, ui_has, utf8len_tab_zero, utfc_ptr2len_len, uv_err_name, uv_strerror,
    varnumber_T, verbose_enter, verbose_leave, vim_snprintf, vim_strnsave_unquoted,
    vim_strsave_escaped_ext, vim_tempname, win_T, wstream_init, wstream_new_buffer,
    wstream_set_write_cb, wstream_write, xcalloc, xfree, xmalloc, xmemdupz, xrealloc, xstrdup,
    xstrlcat, xstrlcpy,
};
use std::os::unix::ffi::OsStrExt;

const OK: c_int = 1;
const FAIL: c_int = 0;
const NUL: u8 = 0;
const NL: u8 = b'\n';
const CAR: u8 = b'\r';
const STDOUT_FILENO: c_int = 1;
const STDERR_FILENO: c_int = 2;
const NS_PER_SEC: u64 = 1_000_000_000;
/// MODE_EXTERNCMD (state_defs.h, anonymous enum)
const MODE_EXTERNCMD: c_int = 0x5000;
/// PROF_YES (globals.h)
const PROF_YES: c_int = 1;
// EW_* (path.h, anonymous enum)
const EW_DIR: c_int = 0x01;
const EW_FILE: c_int = 0x02;
const EW_NOTFOUND: c_int = 0x04;
const EW_SILENT: c_int = 0x20;
const EW_EXEC: c_int = 0x40;
const EW_KEEPDOLLAR: c_int = 0x800;
const EW_SHELLCMD: c_int = 0x2000;

/// 10KB, "a few screenfuls" of data.
const OUT_DATA_THRESHOLD: usize = 1024 * 10;
const MAX_CHUNK_SIZE: usize = OUT_DATA_THRESHOLD / 2;
const SHELL_SPECIAL: &[u8] = b"\t \"&'$;<>()\\|\n";

/// vimglob() function to define for Posix shell
const SH_VIMGLOB_FUNC: &[u8] =
    b"vimglob() { while [ $# -ge 1 ]; do printf '%s\n' \"$1\"; shift; done }; vimglob >";
/// vimglob() function with globstar setting enabled, only for bash >= 4.X
const SH_GLOBSTAR_OPT: &[u8] = b"[[ ${BASH_VERSINFO[0]} -ge 4 ]] && shopt -s globstar; ";

/// How the shell is asked to list the expanded names (STYLE_* in C).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ShellStyle {
    /// use "echo", the default; space separated
    Echo,
    /// use "glob", for csh; NUL separated
    Glob,
    /// use "vimglob", for Posix sh; NL separated
    VimGlob,
    /// use "print -N", for zsh; NL or NUL separated
    Print,
    /// `cmd` expansion, execute the pattern directly; NL separated
    Bt,
    /// use extended shell glob for bash (globstar, needs bash > 4); NL separated
    GlobStar,
}

// Function statics of shell.c. Main thread only (Q6).
static mut DID_FIND_NUL: bool = false;
/// Start time of the current throttle.
static mut THROTTLE_STARTED: u64 = 0;
/// Bytes observed since last throttle.
static mut THROTTLE_RECEIVED: usize = 0;
/// "Pulse" count of the current throttle.
static mut THROTTLE_VISIT: usize = 0;
/// Saved output.
static mut LAST_SKIPPED: [c_char; MAX_CHUNK_SIZE] = [0; MAX_CHUNK_SIZE];
static mut LAST_SKIPPED_LEN: usize = 0;

/// `_(s)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn tr(s: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    unsafe { gettext(s) }
}

/// A C error-message array as a pointer.
macro_rules! msg {
    ($e:ident) => {
        (&raw const nvim_sys::$e).cast::<c_char>()
    };
}

/// The bytes of a C string, without the NUL.
///
/// # Safety
/// `p` is NUL-terminated and outlives the slice.
unsafe fn cbytes<'a>(p: *const c_char) -> &'a [u8] {
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(p) }.to_bytes()
}

/// Reads a `char *` option or global.
fn opt(p: *const *mut c_char) -> *mut c_char {
    // SAFETY: option values are set at startup; main thread only.
    unsafe { p.read() }
}

/// Reads an `int` global.
fn int_global(p: *const c_int) -> c_int {
    // SAFETY: a C global; main thread only.
    unsafe { p.read() }
}

/// Writes an `int` global.
fn set_int_global(p: *mut c_int, v: c_int) {
    // SAFETY: a C global; main thread only.
    unsafe { p.write(v) };
}

/// `ascii_iswhite()`
fn ascii_iswhite(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

/// `skipwhite()` on a byte buffer: index of the first non-blank at or after
/// `i`. The buffer ends in a non-blank (NUL or NL), as in C.
fn skipwhite_idx(b: &[u8], mut i: usize) -> usize {
    while ascii_iswhite(b[i]) {
        i += 1;
    }
    i
}

/// `pat[i]`
///
/// # Safety
/// `pat` has more than `i` entries.
unsafe fn pat_at(pat: *mut *mut c_char, i: c_int) -> *mut c_char {
    // SAFETY: caller contract.
    unsafe { pat.wrapping_add(i as usize).read() }
}

/// A buf_T field at its C offset (buf_T is opaque here).
fn buf_field<T>(buf: *mut buf_T, off: nvim_sys::nvim_field_offsets::Type) -> *mut T {
    buf.cast::<u8>().wrapping_add(off as usize).cast::<T>()
}

fn cur_buf() -> *mut buf_T {
    // SAFETY: curbuf is always set while editing; main thread only.
    unsafe { (&raw const curbuf).read() }
}

/// `&curwin->w_cursor.lnum`
fn cursor_lnum() -> *mut linenr_T {
    // SAFETY: curwin is always set while editing; main thread only.
    let win: *mut win_T = unsafe { (&raw const curwin).read() };
    let off = nvim_sys::nvim_win_offsets::NVIM_WIN_W_CURSOR_LNUM_OFFSET as usize;
    win.cast::<u8>().wrapping_add(off).cast::<linenr_T>()
}

/// `curwin->w_cursor.lnum++`
fn cursor_lnum_postinc() -> linenr_T {
    let p = cursor_lnum();
    // SAFETY: a field of the current window.
    let lnum = unsafe { p.read() };
    // SAFETY: as above.
    unsafe { p.write(lnum + 1) };
    lnum
}

/// `curbuf->b_p_bin`
fn curbuf_binary() -> bool {
    let p: *mut c_int = buf_field(
        cur_buf(),
        nvim_sys::nvim_field_offsets::NVIM_BUF_B_P_BIN_OFFSET,
    );
    // SAFETY: the 'binary' option of the current buffer.
    (unsafe { p.read() }) != 0
}

/// `kv_roundup32()`: ORs in the lower 32 bits only, as in kvec.h.
fn kv_roundup32(x: usize) -> usize {
    let mut x = x - 1;
    x |= x >> 1;
    x |= x >> 2;
    x |= x >> 4;
    x |= x >> 8;
    x |= x >> 16;
    x + 1
}

/// `kv_resize(v, s)`
fn kv_resize(v: &mut StringBuilder, s: usize) {
    v.capacity = s;
    // SAFETY: items is NULL or from xmalloc/xrealloc.
    v.items = unsafe { xrealloc(v.items.cast(), v.capacity) }.cast();
}

/// `kv_concat_len(v, data, len)`
///
/// # Safety
/// `data` has `len` readable bytes.
unsafe fn kv_concat_len(v: &mut StringBuilder, data: *const c_char, len: usize) {
    if len > 0 {
        assert!(len <= usize::MAX - v.size);
        if v.capacity < v.size + len {
            let cap = kv_roundup32(v.size + len);
            kv_resize(v, cap);
        }
        // SAFETY: room for `len` more bytes after `size`; caller contract.
        unsafe { core::ptr::copy_nonoverlapping(data, v.items.wrapping_add(v.size), len) };
        v.size += len;
    }
}

/// `kv_push(v, x)`
fn kv_push(v: &mut StringBuilder, x: c_char) {
    if v.size == v.capacity {
        let cap = if v.capacity != 0 { v.capacity << 1 } else { 8 };
        kv_resize(v, cap);
    }
    // SAFETY: size < capacity.
    unsafe { v.items.wrapping_add(v.size).write(x) };
    v.size += 1;
}

/// `KV_INITIAL_VALUE`
fn kv_initial() -> StringBuilder {
    StringBuilder {
        size: 0,
        capacity: 0,
        items: null_mut(),
    }
}

/// `kv_destroy(v)`
fn kv_destroy(v: &mut StringBuilder) {
    // SAFETY: items is NULL or from xmalloc/xrealloc.
    unsafe { xfree(v.items.cast()) };
    *v = kv_initial();
}

/// `multiqueue_put(q, handler, args...)` (multiqueue.h).
///
/// # Safety
/// `q` is a valid queue; the args stay valid until the handler runs.
unsafe fn mq_put(
    q: *mut nvim_sys::MultiQueue,
    handler: nvim_sys::event::ArgvHandler,
    args: &[*mut c_void],
) {
    // SAFETY: Event is a nullable fn pointer and raw pointers: zero is valid.
    let mut ev: nvim_sys::Event = unsafe { core::mem::zeroed() };
    ev.handler = Some(handler);
    ev.argv[..args.len()].copy_from_slice(args);
    // SAFETY: caller contract.
    unsafe { multiqueue_put_event(q, ev) };
}

/// # Safety
/// `pat` has `num_pat` strings; `num_file` and `file` are writable.
unsafe fn save_patterns(
    num_pat: c_int,
    pat: *mut *mut c_char,
    num_file: *mut c_int,
    file: *mut *mut *mut c_char,
) {
    let size = (num_pat as usize).wrapping_mul(size_of::<*mut c_char>());
    // SAFETY: xmalloc aborts on failure.
    let arr = unsafe { xmalloc(size) }.cast::<*mut c_char>();
    // SAFETY: caller contract.
    unsafe { file.write(arr) };
    for i in 0..num_pat {
        // SAFETY: caller contract.
        let p = unsafe { pat_at(pat, i) };
        // SAFETY: a NUL-terminated pattern.
        let s = unsafe { xstrdup(p) };
        // Be compatible with expand_filename(): halve the number of
        // backslashes.
        // SAFETY: a fresh NUL-terminated copy.
        unsafe { backslash_halve(s) };
        // SAFETY: `arr` has `num_pat` slots.
        unsafe { arr.wrapping_add(i as usize).write(s) };
    }
    // SAFETY: caller contract.
    unsafe { num_file.write(num_pat) };
}

/// # Safety
/// `file` has `num` strings.
unsafe fn have_wildcard(num: c_int, file: *mut *mut c_char) -> bool {
    for i in 0..num {
        // SAFETY: caller contract.
        let f = unsafe { pat_at(file, i) };
        // SAFETY: a NUL-terminated pattern.
        if unsafe { path_has_wildcard(f, true) } {
            return true;
        }
    }
    false
}

/// # Safety
/// `file` has `num` strings.
unsafe fn have_dollars(num: c_int, file: *mut *mut c_char) -> bool {
    for i in 0..num {
        // SAFETY: caller contract.
        let f = unsafe { pat_at(file, i) };
        // SAFETY: a NUL-terminated pattern.
        if unsafe { cbytes(f) }.contains(&b'$') {
            return true;
        }
    }
    false
}

/// The shell style for the patterns and 'shell'.
///
/// # Safety
/// `pat0` is the only pattern when `num_pat == 1`; `sh` is NUL-terminated.
unsafe fn shell_style_for(num_pat: c_int, pat0: &[u8], sh: *const c_char) -> ShellStyle {
    // SAFETY: caller contract.
    let sh_b = unsafe { cbytes(sh) };
    let mut style = ShellStyle::Echo;
    if num_pat == 1 && pat0.first() == Some(&b'`') && pat0.len() > 2 && pat0.ends_with(b"`") {
        style = ShellStyle::Bt;
    } else if sh_b.len() >= 3 {
        if sh_b.ends_with(b"csh") {
            style = ShellStyle::Glob;
        } else if sh_b.ends_with(b"zsh") {
            style = ShellStyle::Print;
        }
    }
    if style == ShellStyle::Echo {
        // SAFETY: caller contract.
        let tail = unsafe { path_tail(sh) };
        // SAFETY: points into 'shell'.
        let tail = unsafe { cbytes(tail) };
        if tail.windows(4).any(|w| w == b"bash") {
            style = ShellStyle::GlobStar;
        } else if tail.windows(2).any(|w| w == b"sh") {
            style = ShellStyle::VimGlob;
        }
    }
    style
}

/// Performs wildcard pattern matching using the shell.
///
/// Returns OK or FAIL. `*file` gets an allocated array of `*num_file`
/// allocated names, or NULL on FAIL. If matching fails but EW_NOTFOUND is
/// set in `flags`, or there are no wildcards, the patterns are copied into
/// `*file`.
///
/// # Safety
/// `pat` has `num_pat` NUL-terminated strings; `num_file` and `file` are
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_expand_wildcards(
    num_pat: c_int,
    pat: *mut *mut c_char,
    num_file: *mut c_int,
    file: *mut *mut *mut c_char,
    flags: c_int,
) -> c_int {
    let mut extra_shell_arg: *const c_char = null();
    let mut shellopts = (kShellOptExpand | kShellOptSilent) as c_int;
    let mut ampersand = false;
    let sh = opt(&raw const p_sh);

    // SAFETY: 'shell' is a NUL-terminated option value.
    let sh_tail = unsafe { invocation_path_tail(sh, null_mut()) };
    // SAFETY: points into 'shell'.
    let is_fish_shell = unsafe { cbytes(sh_tail) }.starts_with(b"fish");

    // SAFETY: caller contract.
    unsafe { num_file.write(0) }; // default: no files found
    // SAFETY: caller contract.
    unsafe { file.write(null_mut()) };

    // If there are no wildcards, just copy the names to allocated memory.
    // Saves a lot of time, because we don't have to start a new shell.
    // SAFETY: caller contract.
    if !unsafe { have_wildcard(num_pat, pat) } {
        // SAFETY: caller contract.
        unsafe { save_patterns(num_pat, pat, num_file, file) };
        return OK;
    }

    // Don't allow any shell command in the sandbox.
    if int_global(&raw const sandbox) != 0 {
        // SAFETY: no preconditions.
        if unsafe { check_secure() } {
            return FAIL;
        }
    }

    // Don't allow the use of backticks in secure.
    if int_global(&raw const secure) != 0 {
        for i in 0..num_pat {
            // SAFETY: caller contract.
            let p = unsafe { pat_at(pat, i) };
            // SAFETY: a NUL-terminated pattern.
            if unsafe { cbytes(p) }.contains(&b'`') {
                // SAFETY: no preconditions.
                if unsafe { check_secure() } {
                    return FAIL;
                }
            }
        }
    }

    // get a name for the temp file
    // SAFETY: no preconditions.
    let tempname = unsafe { vim_tempname() };
    if tempname.is_null() {
        // SAFETY: a NUL-terminated message.
        let m = unsafe { tr(msg!(e_notmp)) };
        // SAFETY: as above.
        unsafe { emsg(m) };
        return FAIL;
    }

    // Let the shell expand the patterns and write the result into the temp
    // file (see ShellStyle for the output format of each style).
    // SAFETY: num_pat >= 1 here (have_wildcard found one); caller contract.
    let pat0 = unsafe { pat_at(pat, 0) };
    // SAFETY: a NUL-terminated pattern.
    let pat0 = unsafe { cbytes(pat0) };
    // SAFETY: 'shell' is NUL-terminated.
    let shell_style = unsafe { shell_style_for(num_pat, pat0, sh) };

    // Build the shell command:
    // - Set $nonomatch depending on EW_NOTFOUND (hopefully the shell
    //    recognizes this).
    // - Add the shell command to print the expanded names.
    // - Add the temp file name.
    // - Add the file name patterns.
    let mut command: Vec<u8> = Vec::new();
    if shell_style == ShellStyle::Bt {
        // change `command; command& ` to (command; command )
        command.extend_from_slice(if is_fish_shell { b"begin; " } else { b"(" });
        command.extend_from_slice(&pat0[1..]); // exclude first backtick
        let mut p = command.len() - 1;
        if is_fish_shell {
            command[p] = b';';
            p -= 1;
            command.extend_from_slice(b" end");
        } else {
            command[p] = b')'; // remove last backtick
            p -= 1;
        }
        while p > 0 && ascii_iswhite(command[p]) {
            p -= 1;
        }
        if command[p] == b'&' {
            // remove trailing '&'
            ampersand = true;
            command[p] = b' ';
        }
        command.push(b'>');
    } else {
        if shell_style == ShellStyle::Glob {
            // Assume the nonomatch option is valid only for csh like shells,
            // otherwise, this may set the positional parameters for the shell,
            // e.g. "$*".
            command.extend_from_slice(if flags & EW_NOTFOUND != 0 {
                b"set nonomatch; "
            } else {
                b"unset nonomatch; "
            });
        }
        match shell_style {
            ShellStyle::Glob => command.extend_from_slice(b"glob >"),
            ShellStyle::Print => command.extend_from_slice(b"print -N >"),
            ShellStyle::VimGlob => command.extend_from_slice(SH_VIMGLOB_FUNC),
            ShellStyle::GlobStar => {
                command.extend_from_slice(SH_GLOBSTAR_OPT);
                command.extend_from_slice(SH_VIMGLOB_FUNC);
            }
            ShellStyle::Echo | ShellStyle::Bt => command.extend_from_slice(b"echo >"),
        }
    }

    // SAFETY: vim_tempname returns a NUL-terminated name.
    let tempname_b = unsafe { cbytes(tempname) };
    command.extend_from_slice(tempname_b);

    if shell_style != ShellStyle::Bt {
        for i in 0..num_pat {
            // Put a backslash before special
            // characters, except inside ``.
            let mut intick = false;
            // SAFETY: caller contract.
            let pb = unsafe { pat_at(pat, i) };
            // SAFETY: a NUL-terminated pattern.
            let pb = unsafe { cbytes(pb) };
            command.push(b' ');
            let mut j = 0;
            while j < pb.len() {
                let c = pb[j];
                if c == b'`' {
                    intick = !intick;
                } else if c == b'\\' && j + 1 < pb.len() {
                    // Remove a backslash, take char literally.  But keep
                    // backslash inside backticks, before a special character
                    // and before a backtick.
                    let next = pb[j + 1];
                    if intick || SHELL_SPECIAL.contains(&next) || next == b'`' {
                        command.push(b'\\');
                    }
                    j += 1;
                } else if !intick
                    && ((flags & EW_KEEPDOLLAR) == 0 || c != b'$')
                    && SHELL_SPECIAL.contains(&c)
                {
                    // Put a backslash before a special character, but not
                    // when inside ``. And not for $var when EW_KEEPDOLLAR is
                    // set.
                    command.push(b'\\');
                }

                // Copy one character.
                command.push(pb[j]);
                j += 1;
            }
        }
    }

    if flags & EW_SILENT != 0 {
        shellopts |= kShellOptHideMess as c_int;
    }

    if ampersand {
        command.push(b'&'); // put the '&' after the redirection
    }

    // Using zsh -G: If a pattern has no matches, it is just deleted from
    // the argument list, otherwise zsh gives an error message and doesn't
    // expand any other pattern.
    if shell_style == ShellStyle::Print {
        extra_shell_arg = c"-G".as_ptr(); // Use zsh NULL_GLOB option
    } else if shell_style == ShellStyle::Glob {
        // If we use -f then shell variables set in .cshrc won't get expanded.
        // vi can do it, so we will too, but it is only necessary if there is a "$"
        // in one of the patterns, otherwise we can still use the fast option.
        // SAFETY: caller contract.
        if !unsafe { have_dollars(num_pat, pat) } {
            extra_shell_arg = c"-f".as_ptr(); // Use csh fast option
        }
    }

    // execute the shell command
    command.push(NUL);
    // SAFETY: a NUL-terminated command; call_shell only reads it.
    let i = unsafe {
        call_shell(
            command.as_mut_ptr().cast(),
            shellopts,
            extra_shell_arg.cast_mut(),
        )
    };

    // When running in the background, give it some time to create the temp
    // file, but don't wait for it to finish.
    if ampersand {
        os_delay(10, true);
    }

    drop(command);

    if i != 0 {
        // os_call_shell() failed
        // SAFETY: the temp name from vim_tempname.
        unsafe { os_remove(tempname) };
        // SAFETY: allocated by vim_tempname.
        unsafe { xfree(tempname.cast()) };
        // With interactive completion, the error message is not printed.
        if flags & EW_SILENT == 0 {
            // SAFETY: no preconditions.
            unsafe { msg_putchar(c_int::from(NL)) }; // clear bottom line quickly
            // continue on last line
            set_int_global(&raw mut cmdline_row, int_global(&raw const Rows) - 1);
            // SAFETY: a NUL-terminated message.
            let m = unsafe { tr(msg!(e_wildexpand)) };
            // SAFETY: as above.
            unsafe { msg(m, 0) };
            // SAFETY: no preconditions.
            unsafe { msg_start() }; // don't overwrite this message
        }

        // If a `cmd` expansion failed, don't list `cmd` as a match, even when
        // EW_NOTFOUND is given
        if shell_style == ShellStyle::Bt {
            return FAIL;
        }
        // SAFETY: caller contract.
        return unsafe { notfound(num_pat, pat, num_file, file, flags) };
    }

    // read the names from the file into memory
    let path = std::ffi::OsStr::from_bytes(tempname_b);
    let Ok(mut fd) = std::fs::File::open(path) else {
        // Something went wrong, perhaps a file name with a special char.
        if flags & EW_SILENT == 0 {
            // SAFETY: a NUL-terminated message.
            let m = unsafe { tr(msg!(e_wildexpand)) };
            // SAFETY: as above.
            unsafe { msg(m, 0) };
            // SAFETY: no preconditions.
            unsafe { msg_start() }; // don't overwrite this message
        }
        // SAFETY: allocated by vim_tempname.
        unsafe { xfree(tempname.cast()) };
        // SAFETY: caller contract.
        return unsafe { notfound(num_pat, pat, num_file, file, flags) };
    };
    let mut buffer: Vec<u8> = Vec::new();
    let read = std::io::Read::read_to_end(&mut fd, &mut buffer);
    drop(fd);
    // SAFETY: the temp name from vim_tempname.
    unsafe { os_remove(tempname) };
    if read.is_err() {
        // unexpected read error
        // SAFETY: a NUL-terminated message.
        let m = unsafe { tr(msg!(e_cant_read_file_str)) };
        // SAFETY: a "%s" format and a NUL-terminated name.
        unsafe { semsg(m, tempname) };
        // SAFETY: allocated by vim_tempname.
        unsafe { xfree(tempname.cast()) };
        return FAIL;
    }
    // SAFETY: allocated by vim_tempname; `tempname_b` is not used below.
    unsafe { xfree(tempname.cast()) };
    let mut len = buffer.len();
    buffer.push(NUL); // room for the terminator, as xmalloc(len + 1)

    let count = count_entries(&mut buffer, &mut len, shell_style);

    if count == 0 {
        // Can happen when using /bin/sh and typing ":e $NO_SUCH_VAR^I".
        // /bin/sh will happily expand it to nothing rather than returning an
        // error; and hey, it's good to check anyway -- webb.
        drop(buffer);
        // SAFETY: caller contract.
        return unsafe { notfound(num_pat, pat, num_file, file, flags) };
    }
    // SAFETY: caller contract.
    unsafe { num_file.write(count as c_int) };
    // SAFETY: xmalloc aborts on failure.
    let arr = unsafe { xmalloc(size_of::<*mut c_char>() * count) }.cast::<*mut c_char>();
    // SAFETY: caller contract.
    unsafe { file.write(arr) };

    let starts = isolate_entries(&mut buffer, len, count, shell_style);

    // Move the file names to allocated memory.
    let mut j: usize = 0;
    for &start in &starts {
        let name = buffer[start..].as_ptr().cast::<c_char>();
        // Require the files to exist. Helps when using /bin/sh
        if flags & EW_NOTFOUND == 0 {
            // SAFETY: a NUL-terminated name inside `buffer`.
            if !unsafe { os_path_exists(name) } {
                continue;
            }
        }

        // check if this entry should be included
        // SAFETY: as above.
        let dir = unsafe { os_isdir(name) };
        if (dir && flags & EW_DIR == 0) || (!dir && flags & EW_FILE == 0) {
            continue;
        }

        // Skip files that are not executable if we check for that.
        if !dir && flags & EW_EXEC != 0 {
            // SAFETY: as above.
            if !unsafe { os_can_exe(name, null_mut(), flags & EW_SHELLCMD == 0) } {
                continue;
            }
        }

        // SAFETY: as above.
        let nlen = unsafe { cbytes(name) }.len();
        // SAFETY: xmalloc aborts on failure.
        let s = unsafe { xmalloc(nlen + 1 + usize::from(dir)) }.cast::<c_char>();
        // SAFETY: room for the name and its NUL.
        unsafe { core::ptr::copy_nonoverlapping(name, s, nlen + 1) };
        if dir {
            // SAFETY: room for one more byte.
            unsafe { add_pathsep(s) }; // add '/' to a directory name
        }
        // SAFETY: `arr` has `count` slots and j < count.
        unsafe { arr.wrapping_add(j).write(s) };
        j += 1;
    }
    drop(buffer);
    // SAFETY: caller contract.
    unsafe { num_file.write(j as c_int) };

    if j == 0 {
        // rejected all entries
        // SAFETY: allocated above.
        unsafe { xfree(arr.cast()) };
        // SAFETY: caller contract.
        unsafe { file.write(null_mut()) };
        // SAFETY: caller contract.
        return unsafe { notfound(num_pat, pat, num_file, file, flags) };
    }

    OK
}

/// Counts the names in the shell output. `buffer` holds `len` bytes plus one
/// spare byte; separators may be rewritten and `len` shortened, as in C.
fn count_entries(buffer: &mut [u8], len: &mut usize, shell_style: ShellStyle) -> usize {
    let mut i: usize = 0;
    match shell_style {
        ShellStyle::Echo => {
            // file names are separated with Space
            buffer[*len] = NL; // make sure the buffer ends in NL
            let mut p = 0;
            while buffer[p] != NL {
                // count number of entries
                while buffer[p] != b' ' && buffer[p] != NL {
                    p += 1;
                }
                p = skipwhite_idx(buffer, p); // skip to next entry
                i += 1;
            }
        }
        ShellStyle::Bt | ShellStyle::VimGlob | ShellStyle::GlobStar => {
            // file names are separated with NL
            buffer[*len] = NUL; // make sure the buffer ends in NUL
            let mut p = 0;
            while buffer[p] != NUL {
                // count number of entries
                while buffer[p] != NL && buffer[p] != NUL {
                    p += 1;
                }
                if buffer[p] != NUL {
                    p += 1;
                }
                p = skipwhite_idx(buffer, p); // skip leading white space
                i += 1;
            }
        }
        ShellStyle::Glob | ShellStyle::Print => {
            // file names are separated with NUL
            //
            // Some versions of zsh use spaces instead of NULs to separate
            // results.  Only do this when there is no NUL before the end of the
            // buffer, otherwise we would never be able to use file names with
            // embedded spaces when zsh does use NULs.
            // When we found a NUL once, we know zsh is OK, set did_find_nul and
            // don't check for spaces again.
            let mut check_spaces = false;
            let did_find_nul = &raw mut DID_FIND_NUL;
            // SAFETY: main thread only.
            if shell_style == ShellStyle::Print && !unsafe { did_find_nul.read() } {
                // If there is a NUL, set did_find_nul, else set check_spaces
                buffer[*len] = NUL;
                let first_nul = buffer.iter().position(|&c| c == NUL).unwrap_or(*len);
                if *len != 0 && (first_nul as c_int) < (*len as c_int) {
                    // SAFETY: main thread only.
                    unsafe { did_find_nul.write(true) };
                } else {
                    check_spaces = true;
                }
            }

            // Make sure the buffer ends with a NUL.  For STYLE_PRINT there
            // already is one, for STYLE_GLOB it needs to be added.
            if *len != 0 && buffer[*len - 1] == NUL {
                *len -= 1;
            } else {
                buffer[*len] = NUL;
            }
            for c in &mut buffer[..*len] {
                if *c == NUL || (*c == b' ' && check_spaces) {
                    // count entry
                    i += 1;
                    *c = NUL;
                }
            }
            if *len != 0 {
                i += 1; // count last entry
            }
        }
    }
    debug_assert!(buffer[*len] == NUL || buffer[*len] == NL);
    i
}

/// Isolates the `count` names in `buffer` (NUL-terminating each in place)
/// and returns their start offsets.
fn isolate_entries(
    buffer: &mut [u8],
    len: usize,
    count: usize,
    shell_style: ShellStyle,
) -> Vec<usize> {
    let mut starts: Vec<usize> = Vec::with_capacity(count);
    let mut p = 0;
    for _ in 0..count {
        starts.push(p);
        if shell_style == ShellStyle::Glob || shell_style == ShellStyle::Print {
            // NUL separates
            while buffer[p] != NUL && p < len {
                // skip entry
                p += 1;
            }
            p += 1; // skip NUL
        } else {
            // Space or NL separates
            while !(shell_style == ShellStyle::Echo && buffer[p] == b' ')
                && buffer[p] != NL
                && buffer[p] != NUL
            {
                p += 1;
            }
            if p == len {
                // last entry
                buffer[p] = NUL;
            } else {
                buffer[p] = NUL;
                p += 1;
                p = skipwhite_idx(buffer, p); // skip to next entry
            }
        }
    }
    starts
}

/// The `notfound:` exit of os_expand_wildcards.
///
/// # Safety
/// As os_expand_wildcards.
unsafe fn notfound(
    num_pat: c_int,
    pat: *mut *mut c_char,
    num_file: *mut c_int,
    file: *mut *mut *mut c_char,
    flags: c_int,
) -> c_int {
    if flags & EW_NOTFOUND != 0 {
        // SAFETY: caller contract.
        unsafe { save_patterns(num_pat, pat, num_file, file) };
        return OK;
    }
    FAIL
}

/// Builds the argument vector for running the user-configured 'shell' (p_sh)
/// with an optional command prefixed by 'shellcmdflag' (p_shcf). E.g.:
///
///   ["shell", "-extra_args", "-shellcmdflag", "command with spaces"]
///
/// Returns a newly allocated argument vector; free it with shell_free_argv.
///
/// # Safety
/// `cmd` and `extra_args` are NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shell_build_argv(
    cmd: *const c_char,
    extra_args: *const c_char,
) -> *mut *mut c_char {
    let sh = opt(&raw const p_sh);
    let shcf = opt(&raw const p_shcf);
    // SAFETY: option values are NUL-terminated.
    let mut argc = unsafe { tokenize(sh, null_mut()) };
    if !cmd.is_null() {
        // SAFETY: as above.
        argc += unsafe { tokenize(shcf, null_mut()) };
    }
    // SAFETY: xmalloc aborts on failure.
    let rv = unsafe { xmalloc((argc + 4) * size_of::<*mut c_char>()) }.cast::<*mut c_char>();

    // Split 'shell'
    // SAFETY: `rv` has room for every word.
    let mut i = unsafe { tokenize(sh, rv) };

    if !extra_args.is_null() {
        // SAFETY: caller contract.
        let copy = unsafe { xstrdup(extra_args) }; // Push a copy of `extra_args`
        // SAFETY: room for argc + 4 entries.
        unsafe { rv.wrapping_add(i).write(copy) };
        i += 1;
    }

    if !cmd.is_null() {
        // SAFETY: room as above.
        i += unsafe { tokenize(shcf, rv.wrapping_add(i)) }; // Split 'shellcmdflag'
        // SAFETY: caller contract.
        let c = unsafe { shell_xescape_xquote(cmd) }; // Copy (and escape) `cmd`.
        // SAFETY: room as above.
        unsafe { rv.wrapping_add(i).write(c) };
        i += 1;
    }

    // SAFETY: room as above.
    unsafe { rv.wrapping_add(i).write(null_mut()) };

    // SAFETY: rv[0] was written above.
    debug_assert!(!unsafe { rv.read() }.is_null());

    rv
}

/// Releases the memory allocated by `shell_build_argv`.
///
/// # Safety
/// `argv` is NULL or a NULL-terminated vector of allocated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shell_free_argv(argv: *mut *mut c_char) {
    if argv.is_null() {
        // Nothing was allocated, return
        return;
    }
    let mut p = argv;
    loop {
        // SAFETY: caller contract: NULL-terminated.
        let a = unsafe { p.read() };
        if a.is_null() {
            break;
        }
        // Free each argument
        // SAFETY: allocated by the caller's builder.
        unsafe { xfree(a.cast()) };
        p = p.wrapping_add(1);
    }
    // SAFETY: as above.
    unsafe { xfree(argv.cast()) };
}

/// Joins shell arguments from `argv` into a new string.
/// If the result is too long it is truncated with ellipsis ("...").
///
/// # Safety
/// `argv` is a NULL-terminated vector of NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shell_argv_to_str(argv: *mut *mut c_char) -> *mut c_char {
    let mut n: usize = 0;
    let mut p = argv;
    // SAFETY: xcalloc aborts on failure.
    let rv = unsafe { xcalloc(256, size_of::<c_char>()) }.cast::<c_char>();
    let maxsize = 256 * size_of::<c_char>();
    // SAFETY: caller contract.
    if unsafe { p.read() }.is_null() {
        return rv;
    }
    loop {
        // SAFETY: caller contract.
        let a = unsafe { p.read() };
        if a.is_null() {
            break;
        }
        // SAFETY: `rv` is a NUL-terminated buffer of `maxsize` bytes.
        unsafe { xstrlcat(rv, c"'".as_ptr(), maxsize) };
        // SAFETY: as above; caller contract.
        unsafe { xstrlcat(rv, a, maxsize) };
        // SAFETY: as above.
        n = unsafe { xstrlcat(rv, c"' ".as_ptr(), maxsize) };
        if n >= maxsize {
            break;
        }
        p = p.wrapping_add(1);
    }
    if n < maxsize {
        // SAFETY: 0 < n < maxsize.
        unsafe { rv.wrapping_add(n - 1).write(0) };
    } else {
        // Command too long, show ellipsis: "/bin/bash 'foo' 'bar'..."
        for k in maxsize - 4..maxsize - 1 {
            // SAFETY: inside the buffer.
            unsafe { rv.wrapping_add(k).write(b'.' as c_char) };
        }
        // SAFETY: inside the buffer.
        unsafe { rv.wrapping_add(maxsize - 1).write(0) };
    }
    rv
}

/// Calls the user-configured 'shell' (p_sh) for running a command or wildcard
/// expansion.
///
/// `cmd` is the command to execute, or NULL to run an interactive shell;
/// `opts` are ShellOpts flags; `extra_args` are extra arguments to the
/// shell, or NULL. Returns the shell command exit code.
///
/// # Safety
/// `cmd` and `extra_args` are NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_call_shell(
    cmd: *mut c_char,
    opts: c_int,
    extra_args: *mut c_char,
) -> c_int {
    let mut input = kv_initial();
    let mut output: *mut c_char = null_mut();
    let mut output_ptr: *mut *mut c_char = null_mut();
    let current_state = int_global(&raw const State);
    let mut forward_output = true;

    // While the child is running, ignore terminating signals
    signal_reject_deadly();

    if opts & (kShellOptHideMess | kShellOptExpand) as c_int != 0 {
        forward_output = false;
    } else {
        set_int_global(&raw mut State, MODE_EXTERNCMD);

        if opts & kShellOptWrite as c_int != 0 {
            read_input(&mut input);
        }

        if opts & kShellOptRead as c_int != 0 {
            output_ptr = &raw mut output;
            forward_output = false;
        } else if opts & kShellOptDoOut as c_int != 0 {
            // Caller has already redirected output
            forward_output = false;
        }
    }

    let mut nread: usize = 0;
    // SAFETY: caller contract.
    let argv = unsafe { shell_build_argv(cmd, extra_args) };
    let silent = int_global(&raw const emsg_silent) != 0;
    // SAFETY: a fresh argv; the input buffer stays alive until the call returns.
    let exitcode = unsafe {
        do_os_system(
            argv,
            input.items,
            input.size,
            output_ptr,
            &mut nread,
            silent,
            forward_output,
        )
    };
    kv_destroy(&mut input);

    if !output.is_null() {
        // SAFETY: `nread` bytes plus a NUL from do_os_system.
        unsafe { write_output(output, nread, true) };
        // SAFETY: allocated by do_os_system.
        unsafe { xfree(output.cast()) };
    }

    if int_global(&raw const emsg_silent) == 0
        && exitcode != 0
        && opts & kShellOptSilent as c_int == 0
    {
        // SAFETY: a NUL-terminated kind.
        unsafe { msg_ext_set_kind(c"shell_ret".as_ptr()) };
        // SAFETY: no preconditions.
        unsafe { msg_ext_no_fast() };
        // SAFETY: no preconditions.
        if !unsafe { ui_has(kUIMessages) } {
            // SAFETY: no preconditions.
            unsafe { msg_putchar(c_int::from(NL)) };
        }
        // SAFETY: a NUL-terminated message.
        let m = unsafe { tr(c"shell returned ".as_ptr()) };
        // SAFETY: as above.
        unsafe { msg_puts(m) };
        // SAFETY: no preconditions.
        unsafe { msg_outnum(exitcode) };
    }

    set_int_global(&raw mut State, current_state);
    signal_accept_deadly();

    exitcode
}

/// os_call_shell() wrapper. Handles 'verbose', :profile, and v:shell_error.
/// Invalidates cached tags.
///
/// `opts` is a combination of ShellOpts flags. Returns the shell command
/// exit code.
///
/// # Safety
/// `cmd` and `extra_shell_arg` are NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call_shell(
    cmd: *mut c_char,
    opts: c_int,
    extra_shell_arg: *mut c_char,
) -> c_int {
    let mut wait_time: proftime_T = 0;
    let sh = opt(&raw const p_sh);

    // SAFETY: an option global; main thread only.
    if (unsafe { (&raw const p_verbose).read() }) > 3 {
        // SAFETY: no preconditions.
        unsafe { verbose_enter() };
        let shown = if cmd.is_null() { sh } else { cmd };
        // SAFETY: a NUL-terminated message.
        let fmt = unsafe { tr(c"Executing command: \"%s\"".as_ptr()) };
        // SAFETY: a "%s" format and a NUL-terminated string.
        unsafe { smsg(0, fmt, shown) };
        // SAFETY: no preconditions.
        if !unsafe { ui_has(kUIMessages) } {
            // SAFETY: no preconditions.
            unsafe { msg_putchar(c_int::from(NL)) };
        }
        // SAFETY: no preconditions.
        unsafe { verbose_leave() };
    }

    if int_global(&raw const do_profiling) == PROF_YES {
        // SAFETY: a local.
        unsafe { prof_child_enter(&mut wait_time) };
    }

    // SAFETY: 'shell' is NUL-terminated.
    let retval = if (unsafe { sh.read() }) == 0 {
        // SAFETY: a NUL-terminated message.
        let m = unsafe { tr(msg!(e_shellempty)) };
        // SAFETY: as above.
        unsafe { emsg(m) };
        -1
    } else {
        // The external command may update a tags file, clear cached tags.
        // SAFETY: no preconditions.
        unsafe { tag_freematch() };

        // SAFETY: caller contract.
        unsafe { os_call_shell(cmd, opts, extra_shell_arg) }
    };

    // SAFETY: a valid v: variable index.
    unsafe { set_vim_var_nr(VV_SHELL_ERROR, varnumber_T::from(retval)) };
    if int_global(&raw const do_profiling) == PROF_YES {
        // SAFETY: a local.
        unsafe { prof_child_exit(&mut wait_time) };
    }

    retval
}

/// Get the stdout of an external command.
/// If "ret_len" is NULL replace NUL characters with NL. When "ret_len" is not
/// NULL store the length there.
///
/// Returns an allocated string, or NULL for error.
///
/// # Safety
/// `cmd` is NUL-terminated; `infile` is NULL or NUL-terminated; `ret_len`
/// is NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_cmd_output(
    cmd: *mut c_char,
    infile: *mut c_char,
    flags: c_int,
    ret_len: *mut usize,
) -> *mut c_char {
    let mut buffer: *mut c_char = null_mut();

    // SAFETY: no preconditions.
    if unsafe { check_secure() } {
        return null_mut();
    }

    // get a name for the temp file
    // SAFETY: no preconditions.
    let tempname = unsafe { vim_tempname() };
    if tempname.is_null() {
        // SAFETY: a NUL-terminated message.
        let m = unsafe { tr(msg!(e_notmp)) };
        // SAFETY: as above.
        unsafe { emsg(m) };
        return null_mut();
    }

    // Add the redirection stuff
    // SAFETY: caller contract; a NUL-terminated temp name.
    let command = unsafe { make_filter_cmd(cmd, infile, tempname, false) };

    // Call the shell to execute the command (errors are ignored).
    // Don't check timestamps here.
    let nct = &raw mut no_check_timestamps;
    set_int_global(nct, int_global(nct) + 1);
    let opts = (kShellOptDoOut | kShellOptExpand) as c_int | flags;
    // SAFETY: a NUL-terminated command.
    unsafe { call_shell(command, opts, null_mut()) };
    set_int_global(nct, int_global(nct) - 1);

    // SAFETY: allocated by make_filter_cmd.
    unsafe { xfree(command.cast()) };

    // read the names from the file into memory
    // SAFETY: vim_tempname returns a NUL-terminated name.
    let path = std::ffi::OsStr::from_bytes(unsafe { cbytes(tempname) });
    match std::fs::File::open(path) {
        Err(_) => {
            // Not being able to open the file means we can't read it.
            // SAFETY: a NUL-terminated message.
            let m = unsafe { tr(msg!(e_cannot_read_from_str_2)) };
            // SAFETY: a "%s" format and a NUL-terminated name.
            unsafe { semsg(m, tempname) };
        }
        Ok(mut fd) => {
            let mut data: Vec<u8> = Vec::new();
            let read = std::io::Read::read_to_end(&mut fd, &mut data);
            drop(fd);
            if read.is_err() {
                // SAFETY: a NUL-terminated message.
                let m = unsafe { tr(msg!(e_cant_read_file_str)) };
                // SAFETY: a "%s" format and a NUL-terminated name.
                unsafe { semsg(m, tempname) };
            } else {
                let len = data.len();
                if ret_len.is_null() {
                    // Change NUL into SOH, otherwise the string is truncated.
                    for c in &mut data {
                        if *c == NUL {
                            *c = 1;
                        }
                    }
                }
                // SAFETY: xmalloc aborts on failure.
                buffer = unsafe { xmalloc(len + 1) }.cast();
                // SAFETY: room for `len` bytes.
                unsafe { core::ptr::copy_nonoverlapping(data.as_ptr().cast(), buffer, len) };
                if ret_len.is_null() {
                    // make sure the buffer is terminated
                    // SAFETY: room for the terminator.
                    unsafe { buffer.wrapping_add(len).write(0) };
                } else {
                    // SAFETY: caller contract.
                    unsafe { ret_len.write(len) };
                }
            }
        }
    }

    // SAFETY: the temp name from vim_tempname.
    unsafe { os_remove(tempname) };
    // SAFETY: allocated by vim_tempname.
    unsafe { xfree(tempname.cast()) };
    buffer
}

/// os_system - synchronously execute a command in the shell
///
/// `argv` is consumed. `input` (NULL for no input) of `len` bytes goes to
/// the child's stdin. If `output` is not NULL it gets the allocated output
/// (NULL if there was none) and `nread` its length. Returns the exit code,
/// or -1 if the process couldn't be started properly.
///
/// # Safety
/// `argv` is an allocated NULL-terminated vector; `input` has `len` bytes;
/// `output` and `nread` are NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_system(
    argv: *mut *mut c_char,
    input: *const c_char,
    len: usize,
    output: *mut *mut c_char,
    nread: *mut usize,
) -> c_int {
    // SAFETY: caller contract.
    unsafe { do_os_system(argv, input, len, output, nread, true, false) }
}

/// # Safety
/// As os_system.
unsafe fn do_os_system(
    argv: *mut *mut c_char,
    input: *const c_char,
    len: usize,
    output: *mut *mut c_char,
    nread: *mut usize,
    silent: bool,
    forward_output: bool,
) -> c_int {
    let mut exitcode = -1;

    out_data_decide_throttle(0); // Initialize throttle decider.
    // SAFETY: init mode.
    unsafe { out_data_ring(null(), 0) }; // Initialize output ring-buffer.
    let has_input = !input.is_null() && len > 0;

    // the output buffer
    let mut buf = kv_initial();
    let mut data_cb: nvim_sys::stream_read_cb = Some(system_data_cb);
    if !nread.is_null() {
        // SAFETY: caller contract.
        unsafe { nread.write(0) };
    }

    if forward_output {
        data_cb = Some(out_data_cb);
    } else if output.is_null() {
        data_cb = None;
    }

    // Copy the program name in case we need to report an error.
    let mut prog = [0 as c_char; MAXPATHL as usize];
    // SAFETY: caller contract: argv[0] is NUL-terminated.
    let argv0 = unsafe { argv.read() };
    // SAFETY: `prog` has MAXPATHL bytes.
    unsafe { xstrlcpy(prog.as_mut_ptr(), argv0, MAXPATHL as usize) };

    let bufp: *mut c_void = (&raw mut buf).cast();
    // SAFETY: the main loop; `buf` outlives the process.
    let mut uvproc = unsafe { libuv_proc_init(&raw mut main_loop, bufp) };
    let proc_ = &raw mut uvproc.proc_;
    // SAFETY: the main loop is initialized; main thread only.
    let main_events = unsafe { main_loop.events };
    // SAFETY: a valid parent queue.
    let events = unsafe { multiqueue_new_child(main_events) };
    // SAFETY: `proc_` points into the local `uvproc`, which does not move.
    unsafe { (*proc_).events = events };
    // SAFETY: as above.
    unsafe { (*proc_).argv = argv };
    // SAFETY: as above.
    unsafe { (*proc_).interrupt = true }; // Send CTRL-C as SIGINT to the child. #8678
    // SAFETY: an initialized process.
    let status = unsafe { proc_spawn(proc_, has_input, true, true) };
    if status != 0 {
        // SAFETY: the main loop.
        unsafe { loop_poll_events(&raw mut main_loop, 0) };
        // Failed, probably 'shell' is not executable.
        if !silent {
            // SAFETY: a NUL-terminated message.
            let m = unsafe { tr(c"\nshell failed to start: ".as_ptr()) };
            // SAFETY: as above.
            unsafe { msg_puts(m) };
            // SAFETY: a libuv error code.
            let err = unsafe { uv_strerror(status) };
            // SAFETY: a NUL-terminated message.
            unsafe { msg_outtrans(err, 0, false) };
            // SAFETY: a NUL-terminated string.
            unsafe { msg_puts(c": ".as_ptr()) };
            // SAFETY: `prog` is NUL-terminated.
            unsafe { msg_outtrans(prog.as_ptr(), 0, false) };
            // SAFETY: no preconditions.
            unsafe { msg_putchar(c_int::from(NL)) };
        }
        // SAFETY: created above.
        unsafe { multiqueue_free(events) };
        return exitcode;
    }

    // Note: unlike process events, stream events are not queued, as we want to
    // deal with stream events as fast a possible.  It prevents closing the
    // streams while there's still data in the OS buffer (due to the process
    // exiting before all data is read).
    // SAFETY: fields of the local process (address only).
    let in_ = unsafe { &raw mut (*proc_).in_ };
    // SAFETY: as above.
    let out = unsafe { &raw mut (*proc_).out };
    // SAFETY: as above.
    let err = unsafe { &raw mut (*proc_).err };
    if has_input {
        // SAFETY: the stdin stream of a spawned process.
        unsafe { wstream_init(in_, 0) };
    }
    // SAFETY: the stdout stream of a spawned process.
    unsafe { rstream_init(out) };
    // SAFETY: as above; `buf` outlives the process.
    unsafe { rstream_start(out, data_cb, bufp) };
    // SAFETY: the stderr stream of a spawned process.
    unsafe { rstream_init(err) };
    // SAFETY: as above.
    unsafe { rstream_start(err, data_cb, bufp) };

    // write the input, if any
    if has_input {
        // SAFETY: the caller's input outlives the wait below; refcount 1, no finalizer.
        let input_buffer = unsafe { wstream_new_buffer(input.cast_mut(), len, 1, None) };

        // SAFETY: an initialized stdin stream.
        if unsafe { wstream_write(in_, input_buffer) } != 0 {
            // couldn't write, stop the process and tell the user about it
            // SAFETY: a spawned process.
            unsafe { proc_stop(proc_) };
            // SAFETY: created above.
            unsafe { multiqueue_free(events) };
            return exitcode;
        }
        // close the input stream after everything is written
        // SAFETY: as above.
        unsafe { wstream_set_write_cb(in_, Some(shell_write_cb), null_mut()) };
    }

    // Invoke busy_start here so LOOP_PROCESS_EVENTS_UNTIL will not change the
    // busy state.
    // SAFETY: no preconditions.
    unsafe { ui_busy_start() };
    // SAFETY: no preconditions.
    unsafe { ui_flush() };
    if forward_output {
        // SAFETY: no preconditions.
        unsafe { msg_sb_eol() };
        // SAFETY: no preconditions.
        unsafe { msg_start() };
        // SAFETY: main thread only.
        unsafe { (&raw mut msg_no_more).write(true) };
        set_int_global(&raw mut lines_left, -1);
    }
    // SAFETY: a spawned process.
    exitcode = unsafe { proc_wait(proc_, -1, null_mut()) };
    // SAFETY: main thread only.
    if !unsafe { (&raw const got_int).read() } && out_data_decide_throttle(0) {
        // Last chunk of output was skipped; display it now.
        // SAFETY: print mode.
        unsafe { out_data_ring(null(), usize::MAX) };
    }
    if forward_output {
        // caller should decide if wait_return() is invoked
        let nwr = &raw mut no_wait_return;
        set_int_global(nwr, int_global(nwr) + 1);
        // SAFETY: no preconditions.
        unsafe { msg_end() };
        set_int_global(nwr, int_global(nwr) - 1);
        // SAFETY: main thread only.
        unsafe { (&raw mut msg_no_more).write(false) };
    }

    // SAFETY: no preconditions.
    unsafe { ui_busy_stop() };

    // prepare the out parameters if requested
    if !output.is_null() {
        debug_assert!(!nread.is_null());
        if buf.size == 0 {
            // no data received from the process, return NULL
            // SAFETY: caller contract.
            unsafe { output.write(null_mut()) };
            // SAFETY: caller contract.
            unsafe { nread.write(0) };
            kv_destroy(&mut buf);
        } else {
            // SAFETY: caller contract.
            unsafe { nread.write(buf.size) };
            // NUL-terminate to make the output directly usable as a C string
            kv_push(&mut buf, 0);
            // SAFETY: caller contract.
            unsafe { output.write(buf.items) };
        }
    }

    // SAFETY: created above.
    debug_assert!(unsafe { multiqueue_empty(events) });
    // SAFETY: created above.
    unsafe { multiqueue_free(events) };

    exitcode
}

/// Appends the data to the StringBuilder in `data`.
unsafe extern "C" fn system_data_cb(
    _stream: *mut RStream,
    buf: *const c_char,
    count: usize,
    data: *mut c_void,
    _eof: bool,
) -> usize {
    // SAFETY: `data` is the StringBuilder of do_os_system.
    let dbuf = unsafe { &mut *data.cast::<StringBuilder>() };
    // SAFETY: `buf` has `count` bytes.
    unsafe { kv_concat_len(dbuf, buf, count) };
    count
}

/// Tracks output received for the current executing shell command, and displays
/// a pulsing "..." when output should be skipped. Tracking depends on the
/// synchronous/blocking nature of ":!".
///
/// `size` is the length of data, used with internal state to decide whether
/// output should be skipped. size=0 resets the internal state and returns
/// the previous decision.
///
/// Returns true if output should be skipped and pulse was displayed.
fn out_data_decide_throttle(size: usize) -> bool {
    let started = &raw mut THROTTLE_STARTED;
    let received = &raw mut THROTTLE_RECEIVED;
    let visit = &raw mut THROTTLE_VISIT;

    if size == 0 {
        // SAFETY: main thread only.
        let previous_decision = unsafe { visit.read() } > 0;
        // SAFETY: main thread only.
        unsafe { started.write(0) };
        // SAFETY: main thread only.
        unsafe { received.write(0) };
        // SAFETY: main thread only.
        unsafe { visit.write(0) };
        return previous_decision;
    }

    // SAFETY: main thread only.
    let rec = unsafe { received.read() } + size;
    // SAFETY: main thread only.
    unsafe { received.write(rec) };
    // SAFETY: main thread only.
    let st = unsafe { started.read() };
    // SAFETY: main thread only.
    let vis = unsafe { visit.read() };
    if rec < OUT_DATA_THRESHOLD
        // Display at least the first chunk of output even if it is big.
        || (st == 0 && rec < size + 1000)
    {
        return false;
    } else if vis == 0 {
        let now = os_hrtime();
        // SAFETY: main thread only.
        unsafe { started.write(now) };
    } else {
        let since = os_hrtime().wrapping_sub(st);
        if since < (vis as u64).wrapping_mul(NS_PER_SEC / 10) {
            return true;
        }
        if since > 3 * NS_PER_SEC {
            // SAFETY: main thread only.
            unsafe { received.write(0) };
            // SAFETY: main thread only.
            unsafe { visit.write(0) };
            return false;
        }
    }

    let vis = vis + 1;
    // SAFETY: main thread only.
    unsafe { visit.write(vis) };
    // Pulse "..." at the bottom of the screen.
    let tick = vis % 4;
    let dot = |on: bool| if on { b'.' as c_char } else { b' ' as c_char };
    let pulse_msg: [c_char; 4] = [dot(tick > 0), dot(tick > 1), dot(tick > 2), 0];
    if vis == 1 {
        // SAFETY: a NUL-terminated string.
        unsafe { msg_puts(c"...\n".as_ptr()) };
    }
    // SAFETY: no preconditions.
    unsafe { msg_putchar(c_int::from(b'\r')) }; // put cursor at start of line
    // SAFETY: NUL-terminated.
    unsafe { msg_puts(pulse_msg.as_ptr()) };
    // SAFETY: no preconditions.
    unsafe { msg_putchar(c_int::from(b'\r')) };
    // SAFETY: no preconditions.
    unsafe { ui_flush() };
    true
}

/// Saves output in a quasi-ringbuffer. Used to ensure the last ~page of
/// output for a shell-command is always displayed.
///
/// Init mode (output = NULL, size = 0) resets the internal state; print mode
/// (output = NULL, size = SIZE_MAX) displays the saved data.
///
/// # Safety
/// `output` is NULL (for the two modes) or has `size` bytes.
unsafe fn out_data_ring(output: *const c_char, size: usize) {
    let last_skipped = (&raw mut LAST_SKIPPED).cast::<c_char>();
    let last_skipped_len = &raw mut LAST_SKIPPED_LEN;

    debug_assert!(!output.is_null() || (size == 0 || size == usize::MAX));

    if output.is_null() && size == 0 {
        // Init mode
        // SAFETY: main thread only.
        unsafe { last_skipped_len.write(0) };
        return;
    }

    if output.is_null() && size == usize::MAX {
        // Print mode
        // SAFETY: the saved bytes and their length; main thread only.
        unsafe { out_data_append_to_screen(last_skipped, last_skipped_len, STDOUT_FILENO, true) };
        return;
    }

    // This is basically a ring-buffer...
    if size >= MAX_CHUNK_SIZE {
        // Save mode
        let start = size - MAX_CHUNK_SIZE;
        // SAFETY: caller contract; the ring holds MAX_CHUNK_SIZE bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(
                output.wrapping_add(start),
                last_skipped,
                MAX_CHUNK_SIZE,
            );
        }
        // SAFETY: main thread only.
        unsafe { last_skipped_len.write(MAX_CHUNK_SIZE) };
    } else if size > 0 {
        // SAFETY: main thread only.
        let old_len = unsafe { last_skipped_len.read() };
        // Length of the old data that can be kept.
        let keep_len = old_len.min(MAX_CHUNK_SIZE - size);
        let keep_start = old_len - keep_len;
        // Shift the kept part of the old data to the start.
        if keep_start != 0 {
            // SAFETY: both ranges are inside the ring.
            unsafe {
                core::ptr::copy(
                    last_skipped.wrapping_add(keep_start),
                    last_skipped,
                    keep_len,
                );
            }
        }
        // Copy the entire new data to the remaining space.
        // SAFETY: keep_len + size <= MAX_CHUNK_SIZE; caller contract.
        unsafe {
            core::ptr::copy_nonoverlapping(output, last_skipped.wrapping_add(keep_len), size);
        }
        // SAFETY: main thread only.
        unsafe { last_skipped_len.write(keep_len + size) };
    }
}

/// Shows a chunk of shell output: argv = [str (allocated), len, fd].
unsafe extern "C" fn out_data_event(argv: *mut *mut c_void) {
    let mut need_clear = true;
    // SAFETY: the three arguments put by out_data_append_to_screen.
    let str_ = unsafe { argv.read() };
    // SAFETY: as above.
    let len = unsafe { argv.wrapping_add(1).read() }.addr();
    // SAFETY: as above.
    let fd = unsafe { argv.wrapping_add(2).read() }.addr() as c_int;
    let hl = (if fd == STDERR_FILENO { HLF_SE } else { HLF_SO }) as c_int;
    let kind = if fd == STDERR_FILENO {
        c"shell_err"
    } else {
        c"shell_out"
    };
    // SAFETY: a NUL-terminated kind.
    unsafe { msg_ext_set_kind(kind.as_ptr()) };
    // SAFETY: no preconditions.
    unsafe { msg_ext_set_append(true) };
    // SAFETY: no preconditions.
    unsafe { msg_ext_no_fast() };
    // cbuf_as_string()
    let s = NvimString {
        data: str_.cast(),
        size: len,
    };
    // SAFETY: `len` bytes of output.
    unsafe { msg_multiline(s, hl, false, false, &mut need_clear) };
    // SAFETY: allocated by xmemdupz.
    unsafe { xfree(str_) };
    // SAFETY: no preconditions.
    unsafe { ui_flush() };
}

/// Continue to append data to last screen line.
///
/// `count` is the size of the data; unless `eof` (no more data will follow)
/// it is cut back before an incomplete UTF-8 sequence at the end.
///
/// # Safety
/// `output` has `*count` bytes; `count` is writable.
unsafe fn out_data_append_to_screen(
    output: *const c_char,
    count: *mut usize,
    fd: c_int,
    eof: bool,
) {
    // SAFETY: caller contract.
    let n = unsafe { count.read() };
    let mut off: usize = 0;
    // Note: this is not 100% precise:
    // 1. we don't check if received continuation bytes are already invalid
    //    and we thus do some buffering that could be avoided
    // 2. we don't compose chars over buffer boundaries, even if we see an
    //    incomplete UTF-8 sequence that could be composing with the last
    //    complete sequence.
    // This can be corrected by handling grapheme clusters across buffer boundaries.
    while off < n {
        let p = output.wrapping_add(off);
        // SAFETY: off < n.
        let c = (unsafe { p.read() }) as u8;
        let i = if c != 0 {
            // SAFETY: n - off readable bytes at `p`.
            unsafe { utfc_ptr2len_len(p, n as c_int - off as c_int) }
        } else {
            1
        };
        // SAFETY: a constant table.
        let need = unsafe { utf8len_tab_zero[usize::from(c)] };
        if !eof && i == 1 && isize::from(need) > (n - off) as isize {
            // SAFETY: caller contract.
            unsafe { count.write(off) };
            break;
        }
        off = off.wrapping_add(i as usize);
    }
    // Process after uv_run() to avoid recursion in vim.ui_attach() msg_show callback #38664.
    // SAFETY: caller contract.
    let n = unsafe { count.read() };
    // SAFETY: `n` bytes at `output`.
    let str_ = unsafe { xmemdupz(output.cast(), n) };
    let mut args = [
        str_.cast::<c_void>(),
        core::ptr::without_provenance_mut(n),
        core::ptr::without_provenance_mut(fd as usize),
    ];
    // SAFETY: no preconditions.
    if unsafe { ui_has(kUIMessages) } {
        // SAFETY: the main loop is initialized; main thread only.
        let fast = unsafe { main_loop.fast_events };
        // SAFETY: a valid queue; the string is owned by the event.
        unsafe { mq_put(fast, out_data_event, &args) };
    } else {
        // SAFETY: the three arguments out_data_event expects.
        unsafe { out_data_event(args.as_mut_ptr()) };
    }
}

/// Forwards `:!` output to the screen, throttled.
unsafe extern "C" fn out_data_cb(
    stream: *mut RStream,
    ptr: *const c_char,
    count: usize,
    _data: *mut c_void,
    eof: bool,
) -> usize {
    let mut count = count;
    if count > 0 && out_data_decide_throttle(count) {
        // Skip output above a threshold.
        // Save the skipped output. If it is the final chunk, we display it later.
        // SAFETY: `ptr` has `count` bytes.
        unsafe { out_data_ring(ptr, count) };
    } else if count > 0 {
        // SAFETY: the reading stream.
        let fd = unsafe { (*stream).s.fd };
        // SAFETY: `ptr` has `count` bytes.
        unsafe { out_data_append_to_screen(ptr, &mut count, fd, eof) };
    }

    count
}

/// Parses a command string into a sequence of words, taking quotes into
/// consideration.
///
/// `argv` is filled with copies of the parsed words; it can be NULL if the
/// caller only needs to count words. Returns the number of words parsed.
///
/// # Safety
/// `str_` is NUL-terminated; `argv` is NULL or has room for every word.
unsafe fn tokenize(str_: *const c_char, argv: *mut *mut c_char) -> usize {
    // SAFETY: caller contract.
    let s = unsafe { cbytes(str_) };
    let mut argc = 0;
    let mut p = 0;

    while p < s.len() {
        let len = word_length(&s[p..]);

        if !argv.is_null() {
            // Fill the slot
            // SAFETY: the word; vim_strnsave_unquoted stops at the NUL.
            let w = unsafe { vim_strnsave_unquoted(str_.wrapping_add(p), len) };
            // SAFETY: caller contract.
            unsafe { argv.wrapping_add(argc).write(w) };
        }

        argc += 1;
        // skipwhite(p + len); a word that ends past the NUL ends the string.
        p += len;
        while p < s.len() && ascii_iswhite(s[p]) {
            p += 1;
        }
    }

    argc
}

/// Calculates the length of a shell word: the offset from the start of `s`
/// (a string without its NUL) at which the word ends.
///
/// A backslash inside quotes takes the next byte with it; at the end of the
/// string that byte is the NUL, which is counted, as in C, but C would then
/// read on past the NUL: here the word ends there.
fn word_length(s: &[u8]) -> usize {
    let mut p = 0;
    let mut inquote = false;
    let mut length = 0;

    // Move `p` to the end of shell word by advancing the pointer while it's
    // inside a quote or it's a non-whitespace character
    while p < s.len() && (inquote || (s[p] != b' ' && s[p] != b'\t')) {
        if s[p] == b'"' {
            // Found a quote character, switch the `inquote` flag
            inquote = !inquote;
        } else if s[p] == b'\\' && inquote {
            p += 1;
            length += 1;
        }

        p += 1;
        length += 1;
    }

    length
}

/// To remain compatible with the old implementation (which forked a process
/// for writing) the entire text is copied to a temporary buffer before the
/// event loop starts. If we don't (by writing in chunks returned by `ml_get`)
/// the buffer being modified might get modified by reading from the process
/// before we finish writing.
fn read_input(buf: &mut StringBuilder) {
    let cb = cur_buf();
    let start: *mut linenr_T = buf_field(
        cb,
        nvim_sys::nvim_field_offsets::NVIM_BUF_B_OP_START_LNUM_OFFSET,
    );
    let end: *mut linenr_T = buf_field(
        cb,
        nvim_sys::nvim_field_offsets::NVIM_BUF_B_OP_END_LNUM_OFFSET,
    );
    // SAFETY: fields of the current buffer.
    let start = unsafe { start.read() };
    // SAFETY: as above.
    let end = unsafe { end.read() };
    // SAFETY: the current buffer and a StringBuilder.
    unsafe { read_buffer_into(cb, start, end, buf) };
}

/// Appends the shell output to the current buffer below the cursor, one line
/// per NL (or CR, or CR NL, unless 'binary'); NUL becomes NL. Returns the
/// number of bytes consumed.
///
/// # Safety
/// `output` is NULL or has `remaining` bytes plus a NUL.
unsafe fn write_output(output: *mut c_char, remaining: usize, eof: bool) -> usize {
    if output.is_null() {
        return 0;
    }

    let start = output;
    let mut output = output;
    let mut remaining = remaining;
    let mut off: usize = 0;
    let at = |o: *mut c_char, i: usize| -> u8 {
        // SAFETY: caller contract: inside the output or its NUL.
        (unsafe { o.wrapping_add(i).read() }) as u8
    };
    let set = |o: *mut c_char, i: usize, c: u8| {
        // SAFETY: caller contract: inside the output.
        unsafe { o.wrapping_add(i).write(c as c_char) };
    };
    while off < remaining {
        // CRLF
        // special case: for binary mode, don't remove CR.
        if at(output, off) == CAR && at(output, off + 1) == NL && !curbuf_binary() {
            set(output, off, NUL);
            let lnum = cursor_lnum_postinc();
            // SAFETY: a NUL-terminated line.
            unsafe { ml_append(lnum, output, off as c_int + 1, false) };
            let skip = off + 2;
            output = output.wrapping_add(skip);
            remaining -= skip;
            off = 0;
            continue;
        } else if (at(output, off) == CAR && !curbuf_binary()) || at(output, off) == NL {
            // Insert the line
            set(output, off, NUL);
            let lnum = cursor_lnum_postinc();
            // SAFETY: a NUL-terminated line.
            unsafe { ml_append(lnum, output, off as c_int + 1, false) };
            let skip = off + 1;
            output = output.wrapping_add(skip);
            remaining -= skip;
            off = 0;
            continue;
        }

        if at(output, off) == NUL {
            // Translate NUL to NL
            set(output, off, NL);
        }
        off += 1;
    }

    if eof {
        let no_eol: *mut linenr_T = buf_field(
            cur_buf(),
            nvim_sys::nvim_field_offsets::NVIM_BUF_B_NO_EOL_LNUM_OFFSET,
        );
        if remaining != 0 {
            // append unfinished line
            let lnum = cursor_lnum_postinc();
            // SAFETY: a NUL-terminated line.
            unsafe { ml_append(lnum, output, 0, false) };
            // remember that the line ending was missing
            // SAFETY: a field of the current window.
            let cur = unsafe { cursor_lnum().read() };
            // SAFETY: a field of the current buffer.
            unsafe { no_eol.write(cur) };
            output = output.wrapping_add(remaining);
        } else {
            // SAFETY: a field of the current buffer.
            unsafe { no_eol.write(0) };
        }
    }

    // SAFETY: no preconditions.
    unsafe { ui_flush() };

    output.addr() - start.addr()
}

/// Closes stdin after the input was written; reports a write error.
unsafe extern "C" fn shell_write_cb(stream: *mut Stream, _data: *mut c_void, status: c_int) {
    if status != 0 {
        // Can happen if system() tries to send input to a shell command that was
        // backgrounded (:call system("cat - &", "foo")). #3529 #5241
        // SAFETY: a NUL-terminated message.
        let fmt = unsafe { tr(c"E5677: Error writing input to shell-command: %s".as_ptr()) };
        // SAFETY: a libuv error code.
        let name = unsafe { uv_err_name(status) };
        // SAFETY: a "%s" format and a NUL-terminated name.
        unsafe { msg_schedule_semsg(fmt, name) };
    }
    // SAFETY: the process's stdin stream.
    unsafe { stream_may_close(stream) };
}

/// Applies 'shellxescape' (p_sxe) and 'shellxquote' (p_sxq) to a command.
/// Returns the escaped/quoted command string (allocated).
///
/// # Safety
/// `cmd` is NUL-terminated.
unsafe fn shell_xescape_xquote(cmd: *const c_char) -> *mut c_char {
    let sxq = opt(&raw const p_sxq);
    let sxe = opt(&raw const p_sxe);
    // SAFETY: option values are NUL-terminated.
    let sxq_b = unsafe { cbytes(sxq) };
    if sxq_b.is_empty() {
        // SAFETY: caller contract.
        return unsafe { xstrdup(cmd) };
    }

    let mut ecmd = cmd;
    // SAFETY: option values are NUL-terminated.
    let sxe_set = !unsafe { cbytes(sxe) }.is_empty();
    if sxe_set && sxq_b == b"(" {
        // SAFETY: caller contract; option value.
        ecmd = unsafe { vim_strsave_escaped_ext(cmd, sxe, b'^' as c_char, false) };
    }
    // SAFETY: NUL-terminated.
    let ecmd_len = unsafe { cbytes(ecmd) }.len();
    let ncmd_size = ecmd_len + sxq_b.len() * 2 + 1;
    // SAFETY: xmalloc aborts on failure.
    let ncmd = unsafe { xmalloc(ncmd_size) }.cast::<c_char>();

    // When 'shellxquote' is ( append ).
    // When 'shellxquote' is "( append )".
    if sxq_b == b"(" {
        // SAFETY: room for the result; a "%s" format.
        unsafe { vim_snprintf(ncmd, ncmd_size, c"(%s)".as_ptr(), ecmd) };
    } else if sxq_b == b"\"(" {
        // SAFETY: as above.
        unsafe { vim_snprintf(ncmd, ncmd_size, c"\"(%s)\"".as_ptr(), ecmd) };
    } else {
        // SAFETY: as above.
        unsafe { vim_snprintf(ncmd, ncmd_size, c"%s%s%s".as_ptr(), sxq, ecmd, sxq) };
    }

    if ecmd != cmd {
        // SAFETY: allocated by vim_strsave_escaped_ext.
        unsafe { xfree(ecmd.cast_mut().cast()) };
    }

    ncmd
}
