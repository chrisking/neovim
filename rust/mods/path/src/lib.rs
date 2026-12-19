//! Rust port of `src/nvim/path.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/path.rs.h (cbindgen).
//!
//! Only the Linux behaviour is here (plan Q15): `/` is the only path
//! separator, `:` separates path lists, `~` starts an absolute name, and
//! `SPECIAL_WILDCHAR` is "`'{" (wildcards the shell must expand). path.c
//! keeps the code for other systems (`MSWIN`, `BACKSLASH_IN_FILENAME`,
//! `CASE_INSENSITIVE_FILENAME`, `slash_adjust`) behind `#ifndef __linux__`.
//!
//! The function-local statics of the C code stay statics at a fixed address
//! (plan Q8), main thread only: `stardepth` (depth of `**` expansion), the
//! `.`/`..` counter of `scandir_next_with_dots` (one counter shared by all
//! nesting levels, as in C) and `recursive` of `gen_expand_wildcards`.
//! `path_guess_exepath` uses `NameBuff` as scratch space, as C does. Matches
//! are sorted with libc `qsort` and the `pstrcmp` comparator (plan Q9).
//! C `assert()`s are `assert!` (plan Q6).
//!
//! `buf_T` stays opaque to Rust; `b_ffname` and `b_p_path` are reached
//! through their C offsets (nvim-sys wrapper.h).

use core::ffi::{CStr, c_char, c_int, c_void};
use core::mem::MaybeUninit;
use core::ptr::{null, null_mut};
use nvim_sys::String as NvimString;
use nvim_sys::{
    Directory, FAIL, FileID, FileInfo, NameBuff, OK, PathCmpFlags, RE_MAGIC, RE_NOBREAK, RE_STRING,
    ShellOpts, backslash_halve, backslash_halve_save, buf_T, concat_str, copy_option_part, curbuf,
    emsg_off, emsg_silent, eval_to_string, eval_vars, expand_env_esc, expand_env_save_opt,
    file_pat_to_reg_pat, ga_clear_strings, ga_concat_strings, ga_grow, ga_init,
    ga_remove_duplicate_strings, garray_T, get_cmd_output, getdigits, globpath, got_int, linenr_T,
    match_file_list, mb_isalpha, mb_strcmp_ic, nvim_path_consts, nvim_path_offsets, os_breakcheck,
    os_can_exe, os_closedir, os_dirname, os_expand_wildcards, os_file_is_readable, os_fileid,
    os_fileid_equal, os_fileinfo, os_fileinfo_id_equal, os_fileinfo_link, os_getenv, os_isdir,
    os_path_exists, os_realpath, os_scandir, os_scandir_next, p_cdpath, p_fic, p_path, p_su, p_wig,
    qsort, regmatch_T, rem_backslash, skipwhite, strcasecmp, strchrsub, strcmp, strncmp, utf_fold,
    utf_head_off, utf_ptr2char, utfc_ptr2len, vim_env_iter, vim_regcomp, vim_regexec, vim_regfree,
    vim_snprintf, xcalloc, xfree, xmalloc, xmemcpyz, xmemdupz, xrealloc, xstrdup, xstrlcat,
    xstrlcpy,
};

/// `PathCmpFlags` (path.h), the typedef'd enum `path_equal` takes.
pub type PathCmpFlagsT = PathCmpFlags::Type;

const NUL: u8 = 0;
const PATHSEP: u8 = b'/';
const PATHSEPSTR: &CStr = c"/";
const MAXPATHL: usize = nvim_sys::MAXPATHL as usize;
/// `PATH_ESC_WILDCARDS` (path.h, not MSWIN).
const PATH_ESC_WILDCARDS: &CStr = c"*?[{";
/// `PATH_ALL_WILDCARDS` (path.h, not MSWIN).
const PATH_ALL_WILDCARDS: &CStr = c"*?[{`'$";
/// `SPECIAL_WILDCHAR` (os/unix_defs.h).
const SPECIAL_WILDCHAR: &[u8] = b"`'{";
/// `ENV_SEPCHAR` (os/unix_defs.h).
const ENV_SEPCHAR: c_char = b':' as c_char;
/// `FF_MAX_LIMITER_PATHS`: limit of paths one `**N` item expands into.
const FF_MAX_LIMITER_PATHS: i64 = 100;
/// `MAXSUFLEN` (match_suffix): maximum length of a file suffix.
const MAXSUFLEN: usize = 30;
/// `NSUBEXP` (regexp_defs.h).
const NSUBEXP: usize = 10;

const EW_DIR: c_int = nvim_path_consts::NVIM_EW_DIR as c_int;
const EW_FILE: c_int = nvim_path_consts::NVIM_EW_FILE as c_int;
const EW_NOTFOUND: c_int = nvim_path_consts::NVIM_EW_NOTFOUND as c_int;
const EW_ADDSLASH: c_int = nvim_path_consts::NVIM_EW_ADDSLASH as c_int;
const EW_KEEPALL: c_int = nvim_path_consts::NVIM_EW_KEEPALL as c_int;
const EW_SILENT: c_int = nvim_path_consts::NVIM_EW_SILENT as c_int;
const EW_EXEC: c_int = nvim_path_consts::NVIM_EW_EXEC as c_int;
const EW_PATH: c_int = nvim_path_consts::NVIM_EW_PATH as c_int;
const EW_ICASE: c_int = nvim_path_consts::NVIM_EW_ICASE as c_int;
const EW_NOERROR: c_int = nvim_path_consts::NVIM_EW_NOERROR as c_int;
const EW_NOTWILD: c_int = nvim_path_consts::NVIM_EW_NOTWILD as c_int;
const EW_KEEPDOLLAR: c_int = nvim_path_consts::NVIM_EW_KEEPDOLLAR as c_int;
const EW_ALLLINKS: c_int = nvim_path_consts::NVIM_EW_ALLLINKS as c_int;
const EW_SHELLCMD: c_int = nvim_path_consts::NVIM_EW_SHELLCMD as c_int;
const EW_DODOT: c_int = nvim_path_consts::NVIM_EW_DODOT as c_int;
const EW_EMPTYOK: c_int = nvim_path_consts::NVIM_EW_EMPTYOK as c_int;
const EW_NOTENV: c_int = nvim_path_consts::NVIM_EW_NOTENV as c_int;
const EW_CDPATH: c_int = nvim_path_consts::NVIM_EW_CDPATH as c_int;
const EW_NOBREAK: c_int = nvim_path_consts::NVIM_EW_NOBREAK as c_int;
const WILD_ICASE: c_int = nvim_path_consts::NVIM_WILD_ICASE as c_int;
const WILD_ADD_SLASH: c_int = nvim_path_consts::NVIM_WILD_ADD_SLASH as c_int;
const K_SHELL_OPT_SILENT: c_int = ShellOpts::kShellOptSilent as c_int;
const K_PATH_CMP_LITERAL: PathCmpFlagsT = PathCmpFlags::kPathCmpLiteral;
const K_PATH_CMP_EXPAND: PathCmpFlagsT = PathCmpFlags::kPathCmpExpand;
const K_PATH_CMP_FULL: PathCmpFlagsT = PathCmpFlags::kPathCmpFull;

/// `count` of `scandir_next_with_dots()`. Main thread only (plan Q8).
static mut SCANDIR_COUNT: c_int = 0;
/// `stardepth` of `do_path_expand()`: depth of "**" expansion.
static mut STARDEPTH: c_int = 0;
/// `recursive` of `gen_expand_wildcards()`.
static mut RECURSIVE: bool = false;

// ---------------------------------------------------------------------------
// Small helpers

/// Reads the byte at `p`.
///
/// # Safety
/// `p` must be readable.
#[inline]
unsafe fn rd(p: *const c_char) -> u8 {
    // SAFETY: the caller guarantees `p` is readable.
    unsafe { p.read() as u8 }
}

/// Reads `p[0]`, and `p[1]` unless `p[0]` is the NUL (then 0).
///
/// # Safety
/// `p` must point into a NUL-terminated string.
#[inline]
unsafe fn rd2(p: *const c_char) -> (u8, u8) {
    // SAFETY: the caller guarantees `p` is in a string.
    let c0 = unsafe { rd(p) };
    if c0 == NUL {
        return (NUL, NUL);
    }
    // SAFETY: `p[0]` is not the NUL, so `p[1]` is in the string.
    (c0, unsafe { rd(p.wrapping_add(1)) })
}

/// Writes the byte `v` at `p`.
///
/// # Safety
/// `p` must be writable.
#[inline]
unsafe fn wr(p: *mut c_char, v: u8) {
    // SAFETY: the caller guarantees `p` is writable.
    unsafe { p.write(v as c_char) }
}

/// `strlen(p)`.
///
/// # Safety
/// `p` must be a NUL-terminated string.
#[inline]
unsafe fn slen(p: *const c_char) -> usize {
    // SAFETY: the caller guarantees `p` is NUL-terminated.
    unsafe { CStr::from_ptr(p) }.count_bytes()
}

/// `memmove(dst, src, n)`.
///
/// # Safety
/// Both ranges must be valid for `n` bytes.
#[inline]
unsafe fn mmove(dst: *mut c_char, src: *const c_char, n: usize) {
    // SAFETY: the caller guarantees both ranges are valid; they may overlap.
    unsafe { core::ptr::copy(src, dst, n) }
}

/// `STRMOVE(d, s)`: `memmove(d, s, strlen(s) + 1)` (also `STRCPY`).
///
/// # Safety
/// `s` must be NUL-terminated and `d` writable for its length plus one.
#[inline]
unsafe fn strmove(d: *mut c_char, s: *const c_char) {
    // SAFETY: the caller guarantees `s` is NUL-terminated.
    let n = unsafe { slen(s) } + 1;
    // SAFETY: as above, `d` has room for `n` bytes.
    unsafe { mmove(d, s, n) }
}

/// `a - b` for two pointers into the same buffer with `a >= b`.
#[inline]
fn pdiff(a: *const c_char, b: *const c_char) -> usize {
    a.addr() - b.addr()
}

/// `strchr(s, c) != NULL` for an ASCII `c`, which is also what `vim_strchr`
/// does for one.
///
/// # Safety
/// `s` must be a NUL-terminated string.
unsafe fn has_byte(s: *const c_char, c: u8) -> bool {
    // SAFETY: the caller guarantees `s` is NUL-terminated.
    unsafe { CStr::from_ptr(s) }.to_bytes().contains(&c)
}

/// `vim_ispathsep()` on Unix: only '/'.
#[inline]
fn is_sep(c: u8) -> bool {
    c == PATHSEP
}

/// The 'fileignorecase' option as C's `bool` conversion sees it.
fn p_fic_set() -> bool {
    // SAFETY: an option variable; main thread only.
    (unsafe { (&raw const p_fic).read() }) != 0
}

fn got_int_set() -> bool {
    // SAFETY: a C global; main thread only.
    unsafe { (&raw const got_int).read() }
}

/// Pointer to a field of `curbuf`, which stays opaque to Rust.
fn curbuf_field<T>(off: nvim_path_offsets::Type) -> *mut T {
    // SAFETY: curbuf is always set while editing; main thread only.
    let buf: *mut buf_T = unsafe { (&raw const curbuf).read() };
    buf.cast::<u8>().wrapping_add(off as usize).cast::<T>()
}

/// `curbuf->b_ffname`.
fn curbuf_ffname() -> *mut c_char {
    let p = curbuf_field::<*mut c_char>(nvim_path_offsets::NVIM_BUF_B_FFNAME_OFFSET);
    // SAFETY: the field of the live current buffer.
    unsafe { p.read() }
}

/// `*curbuf->b_p_path == NUL ? p_path : curbuf->b_p_path`.
fn path_option_of_curbuf() -> *mut c_char {
    let p = curbuf_field::<*mut c_char>(nvim_path_offsets::NVIM_BUF_B_P_PATH_OFFSET);
    // SAFETY: the 'path' option of the live current buffer (never NULL).
    let b_p_path = unsafe { p.read() };
    // SAFETY: options are NUL-terminated strings.
    if unsafe { rd(b_p_path) } == NUL {
        // SAFETY: an option variable; main thread only.
        unsafe { (&raw const p_path).read() }
    } else {
        b_p_path
    }
}

fn emsg_silent_add(d: c_int) {
    // SAFETY: a C global; main thread only.
    let v = unsafe { (&raw const emsg_silent).read() };
    // SAFETY: as above.
    unsafe { (&raw mut emsg_silent).write(v + d) };
}

fn emsg_off_add(d: c_int) {
    // SAFETY: a C global; main thread only.
    let v = unsafe { (&raw const emsg_off).read() };
    // SAFETY: as above.
    unsafe { (&raw mut emsg_off).write(v + d) };
}

/// `GA_APPEND(char *, gap, item)`.
///
/// # Safety
/// `gap` must be a valid growarray of `char *`.
unsafe fn ga_append_str(gap: *mut garray_T, item: *mut c_char) {
    // SAFETY: the caller guarantees `gap` is valid.
    unsafe { ga_grow(gap, 1) };
    // SAFETY: as above; no other reference to it is live.
    let ga = unsafe { &mut *gap };
    let slot = ga
        .ga_data
        .cast::<*mut c_char>()
        .wrapping_add(ga.ga_len as usize);
    // SAFETY: ga_grow() made room for one more item.
    unsafe { slot.write(item) };
    ga.ga_len += 1;
}

/// The `i`-th `char *` of an array.
///
/// # Safety
/// `data` must hold more than `i` items.
#[inline]
unsafe fn item(data: *mut *mut c_char, i: usize) -> *mut c_char {
    // SAFETY: the caller guarantees index `i` is in bounds.
    unsafe { data.wrapping_add(i).read() }
}

/// Sets the `i`-th `char *` of an array.
///
/// # Safety
/// `data` must hold more than `i` items.
#[inline]
unsafe fn set_item(data: *mut *mut c_char, i: usize, v: *mut c_char) {
    // SAFETY: the caller guarantees index `i` is in bounds.
    unsafe { data.wrapping_add(i).write(v) }
}

/// `MB_PTR_BACK(s, p)`. Only use with `p > s`.
///
/// # Safety
/// `s..p` must be inside one string.
unsafe fn mb_ptr_back(s: *const c_char, p: *mut c_char) -> *mut c_char {
    // SAFETY: the caller guarantees `s < p` inside one string.
    let off = unsafe { utf_head_off(s, p.wrapping_sub(1)) };
    p.wrapping_sub(off as usize + 1)
}

/// `mb_isalpha(utf_ptr2char(p))`.
///
/// # Safety
/// `p` must point into a NUL-terminated string.
unsafe fn is_alpha_at(p: *const c_char) -> bool {
    // SAFETY: the caller guarantees `p` is in a string.
    let ch = unsafe { utf_ptr2char(p) };
    // SAFETY: a plain character test.
    unsafe { mb_isalpha(ch) }
}

/// A `regmatch_T` with no program yet.
fn new_regmatch(rm_ic: bool) -> regmatch_T {
    regmatch_T {
        regprog: null_mut(),
        startp: [null_mut(); NSUBEXP],
        endp: [null_mut(); NSUBEXP],
        rm_matchcol: 0,
        rm_ic,
    }
}

/// A new, empty growarray of `char *`.
fn new_str_ga(growsize: c_int) -> garray_T {
    let mut ga = MaybeUninit::<garray_T>::uninit();
    // SAFETY: ga_init() initializes every field.
    unsafe { ga_init(ga.as_mut_ptr(), size_of::<*mut c_char>() as c_int, growsize) };
    // SAFETY: initialized just above.
    unsafe { ga.assume_init() }
}

// ---------------------------------------------------------------------------
// Exported functions

/// Checks whether two paths refer to the same file.
///
/// # Safety
/// `s1` and `s2` must be NUL-terminated strings (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_equal(
    s1: *const c_char,
    s2: *const c_char,
    flags: PathCmpFlagsT,
) -> bool {
    debug_assert!(!s1.is_null() && !s2.is_null());
    let mut expanded_s1 = [0 as c_char; MAXPATHL];
    let mut full1 = [0 as c_char; MAXPATHL];
    let mut full2 = [0 as c_char; MAXPATHL];
    let mut file_id1 = MaybeUninit::<FileID>::uninit();
    let mut file_id2 = MaybeUninit::<FileID>::uninit();

    assert!((flags & K_PATH_CMP_LITERAL) == 0 || flags == K_PATH_CMP_LITERAL);

    if flags == K_PATH_CMP_LITERAL {
        // SAFETY: both are NUL-terminated strings (caller).
        let is_url = unsafe { path_with_url(s1) } || unsafe { path_with_url(s2) };
        // SAFETY: as above.
        let l1 = unsafe { slen(s1) };
        // SAFETY: as above.
        let l2 = unsafe { slen(s2) };
        // URI comparison is scheme-agnostic, so a trailing slash is significant.
        // SAFETY: as above.
        return (!is_url || l1 == l2) && unsafe { path_cmp(p_fic_set(), s1, s2, MAXPATHL) } == 0;
    }

    if flags & K_PATH_CMP_EXPAND != 0 {
        // SAFETY: `s1` is a string and the buffer holds MAXPATHL bytes.
        unsafe {
            expand_env_esc(
                s1,
                expanded_s1.as_mut_ptr(),
                MAXPATHL as c_int,
                null_mut(),
                false,
                null_mut(),
            )
        };
    } else if flags != 0 {
        // SAFETY: as above.
        unsafe { xstrlcpy(expanded_s1.as_mut_ptr(), s1, MAXPATHL) };
    }

    // SAFETY: `expanded_s1` is NUL-terminated; `file_id1` is written.
    let id_ok1 = unsafe { os_fileid(expanded_s1.as_ptr(), file_id1.as_mut_ptr()) };
    // SAFETY: `s2` is a string (caller).
    let id_ok2 = unsafe { os_fileid(s2, file_id2.as_mut_ptr()) };
    // SAFETY: both ids were filled in by os_fileid().
    if id_ok1 && id_ok2 && unsafe { os_fileid_equal(file_id1.as_ptr(), file_id2.as_ptr()) } {
        return true;
    }
    if !id_ok1 && !id_ok2 && (flags & K_PATH_CMP_FULL) != 0 {
        // SAFETY: strings and MAXPATHL buffers.
        unsafe { vim_FullName(expanded_s1.as_ptr(), full1.as_mut_ptr(), MAXPATHL, false) };
        // SAFETY: as above.
        unsafe { vim_FullName(s2, full2.as_mut_ptr(), MAXPATHL, false) };
        // SAFETY: both are NUL-terminated (vim_FullName always terminates).
        return unsafe { path_cmp(p_fic_set(), full1.as_ptr(), full2.as_ptr(), MAXPATHL) } == 0;
    }
    false
}

/// Gets the tail (filename segment) of path `fname`, or "" if it is NULL.
///
/// # Safety
/// `fname` must be NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_tail(fname: *const c_char) -> *mut c_char {
    if fname.is_null() {
        return c"".as_ptr().cast_mut();
    }

    // SAFETY: `fname` is a string (caller).
    let mut tail = unsafe { get_past_head(fname) }.cast_const();
    // Find last part of path.
    let mut p = tail;
    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let c = unsafe { rd(p) };
        if c == NUL {
            break;
        }
        if is_sep(c) {
            tail = p.wrapping_add(1);
        }
        p = p.wrapping_add(1);
    }
    tail.cast_mut()
}

/// Get pointer to tail of "fname", including path separators.
///
/// # Safety
/// `fname` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_tail_with_sep(fname: *mut c_char) -> *mut c_char {
    debug_assert!(!fname.is_null());
    // Don't remove the '/' from "c:/file".
    // SAFETY: `fname` is a string (caller).
    let past_head = unsafe { get_past_head(fname) };
    // SAFETY: as above.
    let mut tail = unsafe { path_tail(fname) };
    // SAFETY: `tail` points into `fname`.
    while tail > past_head && unsafe { after_pathsep(fname, tail) } != 0 {
        tail = tail.wrapping_sub(1);
    }
    tail
}

/// Finds the executable name (path tail) in a program invocation.
///
/// # Safety
/// `invocation` must be a NUL-terminated string; `len` NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn invocation_path_tail(
    invocation: *const c_char,
    len: *mut usize,
) -> *const c_char {
    debug_assert!(!invocation.is_null());
    // SAFETY: `invocation` is a string (caller).
    let mut tail = unsafe { get_past_head(invocation) }.cast_const();
    let mut tail_end = tail;
    let mut p = tail;
    let mut inquote = false;
    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let c = unsafe { rd(p) };
        if c == NUL || (!inquote && c == b' ') {
            break;
        }
        // SAFETY: as above.
        let l = unsafe { utfc_ptr2len(p) } as usize;
        if is_sep(c) {
            tail = p.wrapping_add(1); // Now tail points one past the separator.
            tail_end = tail;
        } else if c == b'\\' && inquote {
            p = p.wrapping_add(1);
        } else if c == b'"' {
            inquote = !inquote;
        } else {
            tail_end = p.wrapping_add(l);
        }
        p = p.wrapping_add(l);
    }

    if !len.is_null() {
        // SAFETY: `len` is writable (caller).
        unsafe { len.write(pdiff(tail_end, tail)) };
    }

    tail
}

/// Get the next separator-delimited component of a path name.
///
/// # Safety
/// `fname` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_next_component(fname: *const c_char) -> *const c_char {
    debug_assert!(!fname.is_null());
    let mut fname = fname;
    loop {
        // SAFETY: `fname` stays inside the string up to its NUL.
        let c = unsafe { rd(fname) };
        if c == NUL {
            return fname;
        }
        fname = fname.wrapping_add(1);
        if is_sep(c) {
            return fname;
        }
    }
}

/// Advances past consecutive path separators. On Unix ':' is never a
/// separator, so `colon` makes no difference.
///
/// # Safety
/// `path` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_skip_sep(path: *const c_char, colon: bool) -> *mut c_char {
    debug_assert!(!path.is_null());
    let _ = colon;
    let mut path = path;
    // SAFETY: `path` stays inside the string up to its NUL.
    while is_sep(unsafe { rd(path) }) {
        path = path.wrapping_add(1);
    }
    path.cast_mut()
}

/// Returns the length of the path head on the current platform (1).
#[unsafe(no_mangle)]
pub extern "C" fn path_head_length() -> c_int {
    1
}

/// Returns true if path begins with characters denoting the head of a path.
///
/// # Safety
/// `path` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn is_path_head(path: *const c_char) -> bool {
    debug_assert!(!path.is_null());
    // SAFETY: `path` is a string (caller).
    is_sep(unsafe { rd(path) })
}

/// Get a pointer to one character past the head of a path name.
///
/// # Safety
/// `path` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_past_head(path: *const c_char) -> *mut c_char {
    // SAFETY: `path` is a string (caller).
    unsafe { path_skip_sep(path, false) }
}

/// @return true if 'c' is a path separator.
#[unsafe(no_mangle)]
pub extern "C" fn vim_ispathsep(c: c_int) -> bool {
    c == c_int::from(PATHSEP) // Unix has ':' inside file names
}

/// Like vim_ispathsep(c), but exclude the colon for MS-Windows.
#[unsafe(no_mangle)]
pub extern "C" fn vim_ispathsep_nocolon(c: c_int) -> bool {
    vim_ispathsep(c)
}

/// @return true if 'c' is a path list separator.
#[unsafe(no_mangle)]
pub extern "C" fn vim_ispathlistsep(c: c_int) -> bool {
    c == c_int::from(b':')
}

/// Shorten the path of a file from "~/foo/../.bar/fname" to "~/f/../.b/fname",
/// keeping `trim_len` characters of each directory. In place.
///
/// # Safety
/// `str` must be a writable NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shorten_dir_len(str: *mut c_char, trim_len: c_int) {
    debug_assert!(!str.is_null());
    // SAFETY: `str` is a string (caller).
    let tail = unsafe { path_tail(str) };
    let mut d = str;
    let mut skip = false;
    let mut dirchunk_len: c_int = 0;
    let mut s = str;
    loop {
        // SAFETY: `s` stays inside the string up to its NUL, and `d <= s`.
        let c = unsafe { rd(s) };
        if s >= tail {
            // copy the whole tail
            // SAFETY: as above.
            unsafe { wr(d, c) };
            d = d.wrapping_add(1);
            if c == NUL {
                break;
            }
        } else if is_sep(c) {
            // copy '/' and next char
            // SAFETY: as above.
            unsafe { wr(d, c) };
            d = d.wrapping_add(1);
            skip = false;
            dirchunk_len = 0;
        } else if !skip {
            // SAFETY: as above.
            unsafe { wr(d, c) }; // copy next char
            d = d.wrapping_add(1);
            if c != b'~' && c != b'.' {
                // and leading "~" and "."
                dirchunk_len += 1; // only count word chars for the size
                // keep copying chars until we have our preferred length (or
                // until the above if/else branches move us along)
                if dirchunk_len >= trim_len {
                    skip = true;
                }
            }
            // SAFETY: as above.
            let mut l = unsafe { utfc_ptr2len(s) };
            l -= 1;
            while l > 0 {
                s = s.wrapping_add(1);
                // SAFETY: the bytes of one character, before the NUL.
                let b = unsafe { rd(s) };
                // SAFETY: `d <= s`.
                unsafe { wr(d, b) };
                d = d.wrapping_add(1);
                l -= 1;
            }
        }
        s = s.wrapping_add(1);
    }
}

/// Shorten the path of a file from "~/foo/../.bar/fname" to "~/f/../.b/fname".
///
/// # Safety
/// `str` must be a writable NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shorten_dir(str: *mut c_char) {
    // SAFETY: forwarded from the caller.
    unsafe { shorten_dir_len(str, 1) }
}

/// Return true if the directory of "fname" exists (or there is none).
///
/// # Safety
/// `fname` must be a writable NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dir_of_file_exists(fname: *mut c_char) -> bool {
    // SAFETY: `fname` is a string (caller).
    let p = unsafe { path_tail_with_sep(fname) };
    if p == fname {
        return true;
    }
    // SAFETY: `p` points into `fname`, which is writable.
    let c = unsafe { rd(p) };
    // SAFETY: as above.
    unsafe { wr(p, NUL) };
    // SAFETY: `fname` is now the directory part.
    let retval = unsafe { os_isdir(fname) };
    // SAFETY: as above.
    unsafe { wr(p, c) };
    retval
}

/// `do_concat_fnames()`: append `fname2` to `fname1` (which has room).
///
/// # Safety
/// `fname1` must hold `len1` bytes plus a NUL and have room for the result.
unsafe fn do_concat_fnames(
    fname1: *mut c_char,
    len1: usize,
    fname2: *const c_char,
    len2: usize,
    sep: bool,
    len: &mut usize,
) -> *mut c_char {
    let end1 = fname1.wrapping_add(len1);
    // SAFETY: `fname1` holds at least a NUL (caller); `end1` is its end.
    if sep && unsafe { rd(fname1) } != NUL && unsafe { after_pathsep(fname1, end1) } == 0 {
        // SAFETY: `fname1` has room for the separator and `fname2` (caller).
        unsafe { wr(end1, PATHSEP) };
        // SAFETY: as above.
        unsafe { mmove(end1.wrapping_add(1), fname2, len2 + 1) };
        *len = len1 + 1 + len2;
    } else {
        // SAFETY: as above.
        unsafe { mmove(end1, fname2, len2 + 1) };
        *len = len1 + len2;
    }

    fname1
}

/// Concatenate file names fname1 and fname2 into allocated memory.
///
/// # Safety
/// Both `data` pointers must be NUL-terminated strings of `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn concat_fnames(
    fname1: NvimString,
    fname2: NvimString,
    sep: bool,
) -> NvimString {
    let size = fname1.size + usize::from(sep) + fname2.size + 1;
    // SAFETY: allocation; never returns NULL.
    let data = unsafe { xmalloc(size) }.cast::<c_char>();
    // SAFETY: `fname1` holds `size` bytes plus its NUL (caller).
    unsafe { mmove(data, fname1.data, fname1.size + 1) };
    let mut ret = NvimString { data, size: 0 };
    // SAFETY: `data` has room for both names, the separator and the NUL.
    unsafe {
        do_concat_fnames(
            data,
            fname1.size,
            fname2.data,
            fname2.size,
            sep,
            &mut ret.size,
        )
    };
    ret
}

/// Concatenate file names fname1 and fname2, reallocating fname1.
///
/// # Safety
/// `fname1` must be allocated with xmalloc; both must be NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn concat_fnames_realloc(
    fname1: *mut c_char,
    fname2: *const c_char,
    sep: bool,
) -> *mut c_char {
    debug_assert!(!fname1.is_null() && !fname2.is_null());
    // SAFETY: both are strings (caller).
    let len1 = unsafe { slen(fname1) };
    // SAFETY: as above.
    let len2 = unsafe { slen(fname2) };
    let mut len = 0;
    // SAFETY: `fname1` is an xmalloc'd block (caller).
    let p = unsafe { xrealloc(fname1.cast(), len1 + len2 + 3) }.cast::<c_char>();
    // SAFETY: `p` has room for both names plus a separator and NUL.
    unsafe { do_concat_fnames(p, len1, fname2, len2, sep, &mut len) }
}

/// Adds a path separator to a filename, unless it already ends in one.
///
/// # Safety
/// `p` must be a NUL-terminated string in a buffer of MAXPATHL bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn add_pathsep(p: *mut c_char) -> bool {
    debug_assert!(!p.is_null());
    // SAFETY: `p` is a string (caller).
    if unsafe { rd(p) } == NUL {
        return true;
    }

    // SAFETY: as above.
    let plen = unsafe { slen(p) };
    // SAFETY: as above.
    if unsafe { after_pathsep(p, p.wrapping_add(plen)) } == 0 {
        let pathsep_len = PATHSEPSTR.count_bytes() + 1; // sizeof(PATHSEPSTR)
        if plen > MAXPATHL - pathsep_len {
            return false;
        }
        // SAFETY: the buffer holds MAXPATHL bytes (caller), checked above.
        unsafe { mmove(p.wrapping_add(plen), PATHSEPSTR.as_ptr(), pathsep_len) };
    }
    true
}

/// Get an allocated copy of the full path to a file.
///
/// # Safety
/// `fname` must be NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn FullName_save(fname: *const c_char, force: bool) -> *mut c_char {
    if fname.is_null() {
        return null_mut();
    }

    // SAFETY: allocation; never returns NULL.
    let buf = unsafe { xmalloc(MAXPATHL) }.cast::<c_char>();
    // SAFETY: `fname` is a string and `buf` holds MAXPATHL bytes.
    if unsafe { vim_FullName(fname, buf, MAXPATHL, force) } == FAIL {
        // SAFETY: allocated just above.
        unsafe { xfree(buf.cast()) };
        // SAFETY: `fname` is a string.
        return unsafe { xstrdup(fname) };
    }
    buf
}

/// Saves the absolute path.
///
/// # Safety
/// `name` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn save_abs_path(name: *const c_char) -> *mut c_char {
    // SAFETY: `name` is a string (caller).
    if !unsafe { path_is_absolute(name) } {
        // SAFETY: as above.
        return unsafe { FullName_save(name, true) };
    }
    // SAFETY: as above.
    unsafe { xstrdup(name) }
}

/// Checks if a path has an unescaped wildcard requiring expansion.
///
/// # Safety
/// `p` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_has_wildcard(p: *const c_char, all: bool) -> bool {
    debug_assert!(!p.is_null());
    let wildcards = if all {
        PATH_ALL_WILDCARDS
    } else {
        PATH_ESC_WILDCARDS
    }
    .to_bytes();
    let mut p = p;
    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let (c0, c1) = unsafe { rd2(p) };
        if c0 == NUL {
            return false;
        }
        if c0 == b'\\' && c1 != NUL {
            p = p.wrapping_add(2);
            continue;
        }
        if wildcards.contains(&c0) || (all && c0 == b'~' && c1 != NUL) {
            return true;
        }
        p = p.wrapping_add(1);
    }
}

/// `pstrcmp()`: qsort comparator for the matches of `do_path_expand()`.
unsafe extern "C" fn pstrcmp(a: *const c_void, b: *const c_void) -> c_int {
    // SAFETY: qsort passes pointers to two `char *` items of the array.
    let a = unsafe { a.cast::<*const c_char>().read() };
    // SAFETY: as above.
    let b = unsafe { b.cast::<*const c_char>().read() };
    // SAFETY: both are NUL-terminated match names.
    unsafe { path_cmp(p_fic_set(), a, b, MAXPATHL) }
}

/// Recursively expands one path component into all matching files and/or
/// directories. Handles "*", "?", "[a-z]", "**", etc.
///
/// # Safety
/// `gap` must be a growarray of `char *`, `path` a NUL-terminated string.
unsafe fn path_expand(gap: *mut garray_T, path: *const c_char, flags: c_int) -> usize {
    // SAFETY: forwarded from the caller.
    unsafe { do_path_expand(gap, path, 0, flags, false) }
}

/// `scandir_next_with_dots()`: "." and ".." first, then the directory
/// entries. NULL `dir` resets the (shared) counter.
///
/// # Safety
/// `dir` must be NULL or an open directory.
unsafe fn scandir_next_with_dots(dir: *mut Directory) -> *const c_char {
    if dir.is_null() {
        // initialize
        // SAFETY: main thread only (plan Q8).
        unsafe { (&raw mut SCANDIR_COUNT).write(0) };
        return null();
    }

    // SAFETY: as above.
    let count = unsafe { (&raw const SCANDIR_COUNT).read() } + 1;
    // SAFETY: as above.
    unsafe { (&raw mut SCANDIR_COUNT).write(count) };
    if count == 1 || count == 2 {
        return if count == 1 {
            c".".as_ptr()
        } else {
            c"..".as_ptr()
        };
    }
    // SAFETY: `dir` is open (caller).
    unsafe { os_scandir_next(dir) }
}

fn stardepth() -> c_int {
    // SAFETY: main thread only (plan Q8).
    unsafe { (&raw const STARDEPTH).read() }
}

fn stardepth_add(d: c_int) {
    // SAFETY: main thread only (plan Q8).
    unsafe { (&raw mut STARDEPTH).write(stardepth() + d) };
}

/// `vim_snprintf(buf, size, "%s", s)`.
///
/// # Safety
/// `buf` must hold `size` bytes and `s` be a NUL-terminated string.
unsafe fn snprintf_s(buf: *mut c_char, size: usize, s: *const c_char) -> c_int {
    // SAFETY: the caller guarantees the buffer and the string.
    unsafe { vim_snprintf(buf, size, c"%s".as_ptr(), s) }
}

/// Implementation of path_expand().
///
/// Chars before `path + wildoff` do not get expanded.
///
/// # Safety
/// `gap` must be a growarray of `char *`, `path` a NUL-terminated string
/// with `wildoff <= strlen(path)`.
unsafe fn do_path_expand(
    gap: *mut garray_T,
    path: *const c_char,
    wildoff: usize,
    flags: c_int,
    didstar: bool,
) -> usize {
    // SAFETY: `gap` is valid (caller).
    let start_len = unsafe { (*gap).ga_len };
    let mut starstar = false;

    // Expanding "**" may take a long time, check for CTRL-C.
    if stardepth() > 0 && (flags & EW_NOBREAK) == 0 {
        // SAFETY: may process events; no Rust reference is held across it.
        unsafe { os_breakcheck() };
        if got_int_set() {
            return 0;
        }
    }

    // Make room for file name (a bit too much to stay on the safe side).
    // SAFETY: `path` is a string (caller).
    let buflen = unsafe { slen(path) } + MAXPATHL;
    // SAFETY: allocation; never returns NULL.
    let buf = unsafe { xmalloc(buflen) }.cast::<c_char>();

    // Find the first part in the path name that contains a wildcard.
    // When EW_ICASE is set every letter is considered to be a wildcard.
    // Copy it into "buf", including the preceding characters.
    let wild_start = path.wrapping_add(wildoff);
    let mut p = buf;
    let mut s = buf;
    let mut e: *mut c_char = null_mut();
    let mut path_end = path;
    loop {
        // `path_end` stays inside `path` up to its NUL, `p` inside `buf`
        // (which is longer than `path`).
        // SAFETY: as above.
        let c = unsafe { rd(path_end) };
        if c == NUL {
            break;
        }
        // May ignore a wildcard that has a backslash before it; it will
        // be removed by rem_backslash() or file_pat_to_reg_pat() below.
        // SAFETY: as above.
        if path_end >= wild_start && unsafe { rem_backslash(path_end) } {
            // SAFETY: as above.
            unsafe { wr(p, c) };
            p = p.wrapping_add(1);
            path_end = path_end.wrapping_add(1);
        } else if is_sep(c) {
            if !e.is_null() {
                break;
            }
            s = p.wrapping_add(1);
        } else if path_end >= wild_start
            // "~" not included here, we want to treat it as literal.
            // "~/", "~user/" and env expansion are already handled in `gen_expand_wildcards`.
            && (PATH_ESC_WILDCARDS.to_bytes().contains(&c)
                || (!p_fic_set()
                    && (flags & EW_ICASE) != 0
                    // SAFETY: as above.
                    && unsafe { is_alpha_at(path_end) }))
        {
            e = p;
        }
        // SAFETY: as above.
        let charlen = unsafe { utfc_ptr2len(path_end) } as usize;
        // SAFETY: one character of `path`, copied into `buf`.
        unsafe { mmove(p, path_end, charlen) };
        p = p.wrapping_add(charlen);
        path_end = path_end.wrapping_add(charlen);
    }
    e = p;
    // SAFETY: inside `buf`.
    unsafe { wr(e, NUL) };

    // Now we have one wildcard component between "s" and "e".
    // Remove backslashes between "wildoff" and the start of the wildcard
    // component.
    p = buf.wrapping_add(wildoff);
    while p < s {
        // SAFETY: `p` is inside the NUL-terminated `buf`.
        if unsafe { rem_backslash(p) } {
            // SAFETY: as above.
            unsafe { strmove(p, p.wrapping_add(1)) };
            e = e.wrapping_sub(1);
            s = s.wrapping_sub(1);
        }
        p = p.wrapping_add(1);
    }

    // Check for "**" between "s" and "e".
    p = s;
    while p < e {
        // SAFETY: `p < e` and `buf` is NUL-terminated at `e`.
        if unsafe { rd2(p) } == (b'*', b'*') {
            starstar = true;
        }
        p = p.wrapping_add(1);
    }

    // convert the file pattern to a regexp pattern
    // SAFETY: `s` is inside `buf`.
    let starts_with_dot = unsafe { rd(s) } == b'.';
    // SAFETY: `s..e` is inside `buf`.
    let pat = unsafe { file_pat_to_reg_pat(s, e, null_mut(), 0) };
    if pat.is_null() {
        // SAFETY: allocated above.
        unsafe { xfree(buf.cast()) };
        return 0;
    }

    // compile the regexp into a program
    // Ignore case if given 'wildignorecase', else respect 'fileignorecase'.
    let mut regmatch = new_regmatch((flags & EW_ICASE) != 0 || p_fic_set());
    if flags & (EW_NOERROR | EW_NOTWILD) != 0 {
        emsg_silent_add(1);
    }
    let nobreak = (flags & EW_NOBREAK) != 0;
    // SAFETY: `pat` is a NUL-terminated pattern.
    regmatch.regprog = unsafe { vim_regcomp(pat, RE_MAGIC | if nobreak { RE_NOBREAK } else { 0 }) };
    if flags & (EW_NOERROR | EW_NOTWILD) != 0 {
        emsg_silent_add(-1);
    }
    // SAFETY: allocated by file_pat_to_reg_pat().
    unsafe { xfree(pat.cast()) };

    if regmatch.regprog.is_null() && (flags & EW_NOTWILD) == 0 {
        // SAFETY: allocated above.
        unsafe { xfree(buf.cast()) };
        return 0;
    }

    let mut len = pdiff(s, buf);
    // If "**" is by itself, this is the first time we encounter it and more
    // is following then find matches without any directory.
    // SAFETY: `path_end` points into `path`.
    let path_end_c = unsafe { rd(path_end) };
    if !didstar && stardepth() < 100 && starstar && pdiff(e, s) == 2 && path_end_c == b'/' {
        // SAFETY: `buf` has `buflen - len` bytes from `s`.
        unsafe { snprintf_s(s, buflen - len, path_end.wrapping_add(1)) };
        stardepth_add(1);
        // SAFETY: `buf` is a string; `len` is inside it.
        unsafe { do_path_expand(gap, buf, len, flags, true) };
        stardepth_add(-1);
    }
    // SAFETY: inside `buf`.
    unsafe { wr(s, NUL) };

    let mut dir = MaybeUninit::<Directory>::uninit();
    // SAFETY: `buf` is a string.
    let dirpath = if unsafe { rd(buf) } == NUL {
        c".".as_ptr()
    } else {
        buf.cast_const()
    };
    // SAFETY: `dirpath` is a string; `dir` is filled in by os_scandir().
    if unsafe { os_file_is_readable(dirpath) } && unsafe { os_scandir(dir.as_mut_ptr(), dirpath) } {
        // Find all matching entries.
        // SAFETY: NULL initializes.
        unsafe { scandir_next_with_dots(null_mut()) };
        while !got_int_set() {
            // SAFETY: `dir` is open.
            let name = unsafe { scandir_next_with_dots(dir.as_mut_ptr()) };
            if name.is_null() {
                break;
            }
            len = pdiff(s, buf);
            // SAFETY: `name` is a NUL-terminated entry name.
            let (n0, n1) = unsafe { rd2(name) };
            let dot_ok = n0 != b'.'
                || starts_with_dot
                || ((flags & EW_DODOT) != 0
                    && n1 != NUL
                    // SAFETY: `n1` is not the NUL, so `name[2]` is readable.
                    && (n1 != b'.' || unsafe { rd(name.wrapping_add(2)) } != NUL));
            if dot_ok
                && ((!regmatch.regprog.is_null()
                    // SAFETY: a compiled program and a string.
                    && unsafe { vim_regexec(&mut regmatch, name, 0) })
                    || ((flags & EW_NOTWILD) != 0
                        // SAFETY: strings; compares at most `e - s` bytes.
                        && unsafe {
                            path_cmp(p_fic_set(), path.wrapping_add(len), name, pdiff(e, s))
                        } == 0))
            {
                // SAFETY: `buf` has `buflen - len` bytes from `s`.
                let n = unsafe { snprintf_s(s, buflen - len, name) };
                len = len.wrapping_add(n as usize);
                if len + 1 >= buflen {
                    continue;
                }

                if starstar && stardepth() < 100 {
                    // For "**" in the pattern first go deeper in the tree to
                    // find matches.
                    // SAFETY: `len < buflen`; `path_end` is a string.
                    unsafe {
                        vim_snprintf(
                            buf.wrapping_add(len),
                            buflen - len,
                            c"/**%s".as_ptr(),
                            path_end,
                        )
                    };
                    stardepth_add(1);
                    // SAFETY: `buf` is a string.
                    unsafe { do_path_expand(gap, buf, len + 1, flags, true) };
                    stardepth_add(-1);
                }

                // SAFETY: as above.
                unsafe { snprintf_s(buf.wrapping_add(len), buflen - len, path_end) };
                // SAFETY: `path_end` is a string.
                if unsafe { path_has_wildcard(path_end, false) } {
                    // handle more wildcards
                    if stardepth() < 100 {
                        stardepth_add(1);
                        // need to expand another component of the path
                        // remove backslashes for the remaining components only
                        // SAFETY: `buf` is a string.
                        unsafe { do_path_expand(gap, buf, len + 1, flags, false) };
                        stardepth_add(-1);
                    }
                } else {
                    let mut file_info = MaybeUninit::<FileInfo>::uninit();

                    // no more wildcards, check if there is a match
                    // remove backslashes for the remaining components only
                    if path_end_c != NUL {
                        // SAFETY: `buf + len + 1` is inside the string in `buf`.
                        unsafe { backslash_halve(buf.wrapping_add(len + 1)) };
                    }
                    // add existing file or symbolic link
                    let exists = if flags & EW_ALLLINKS != 0 {
                        // SAFETY: `buf` is a string; `file_info` is written.
                        unsafe { os_fileinfo_link(buf, file_info.as_mut_ptr()) }
                    } else {
                        // SAFETY: `buf` is a string.
                        unsafe { os_path_exists(buf) }
                    };
                    if exists {
                        // SAFETY: `gap` is valid, `buf` a string.
                        unsafe { addfile(gap, buf, flags) };
                    }
                }
            }
        }
        // SAFETY: opened above.
        unsafe { os_closedir(dir.as_mut_ptr()) };
    }

    // SAFETY: allocated above.
    unsafe { xfree(buf.cast()) };
    // SAFETY: compiled above (NULL is accepted).
    unsafe { vim_regfree(regmatch.regprog) };

    // When interrupted the matches probably won't be used and sorting can be
    // slow, thus skip it.
    // SAFETY: `gap` is valid (caller).
    let ga = unsafe { &*gap };
    let (ga_len, ga_data) = (ga.ga_len, ga.ga_data);
    let matches = (ga_len - start_len) as usize;
    if matches > 0 && !got_int_set() {
        let base = ga_data
            .cast::<*mut c_char>()
            .wrapping_add(start_len as usize);
        // SAFETY: `matches` items of `char *` from `start_len`; plan Q9.
        unsafe {
            qsort(
                base.cast(),
                matches,
                size_of::<*mut c_char>(),
                Some(pstrcmp),
            )
        };
    }
    matches
}

/// Moves "*psep" back to the previous path separator in "path".
/// Returns false (FAIL) if "*psep" ends up at the beginning of "path".
///
/// # Safety
/// `*psep` must point into the string `path`.
unsafe fn find_previous_pathsep(path: *mut c_char, psep: &mut *mut c_char) -> bool {
    // skip the current separator
    // SAFETY: `*psep` is inside `path` (caller).
    if *psep > path && is_sep(unsafe { rd(*psep) }) {
        *psep = psep.wrapping_sub(1);
    }

    // find the previous separator
    while *psep > path {
        // SAFETY: as above.
        if is_sep(unsafe { rd(*psep) }) {
            return true;
        }
        // SAFETY: `path < *psep` inside one string.
        *psep = unsafe { mb_ptr_back(path, *psep) };
    }

    false
}

/// Returns true if "maybe_unique" is unique wrt other_paths in "gap".
/// "maybe_unique" is the end portion of "((char **)gap->ga_data)[i]".
///
/// # Safety
/// `maybe_unique` must be a string, `gap` a growarray of strings.
unsafe fn is_unique(maybe_unique: *const c_char, gap: *const garray_T, i: c_int) -> bool {
    // SAFETY: a string (caller).
    let candidate_len = unsafe { slen(maybe_unique) };
    // SAFETY: `gap` is valid (caller).
    let ga = unsafe { &*gap };
    let (ga_len, ga_data) = (ga.ga_len, ga.ga_data);
    let other_paths = ga_data.cast::<*mut c_char>();

    for j in 0..ga_len {
        if j == i {
            continue; // don't compare it with itself
        }
        // SAFETY: `j < ga_len`.
        let other = unsafe { item(other_paths, j as usize) };
        // SAFETY: the items are strings.
        let other_path_len = unsafe { slen(other) };
        if other_path_len < candidate_len {
            continue; // it's different when it's shorter
        }
        let rival = other.wrapping_add(other_path_len - candidate_len);
        // SAFETY: both are strings.
        if unsafe { path_equal(maybe_unique, rival, K_PATH_CMP_LITERAL) }
            // SAFETY: `rival > other` here, so `rival[-1]` is in the string.
            && (rival == other || is_sep(unsafe { rd(rival.wrapping_sub(1)) }))
        {
            return false; // match
        }
    }
    true // no match found
}

/// Add a copy of a path to a garray.
///
/// # Safety
/// `gap` must be a growarray of `char *`, `path` hold `pathlen` bytes.
unsafe fn add_path_to_ga(gap: *mut garray_T, path: *const c_char, pathlen: usize) {
    // SAFETY: `path` holds `pathlen` bytes (caller).
    let copy = unsafe { xmemdupz(path.cast(), pathlen) }.cast::<c_char>();
    // SAFETY: `gap` is valid (caller).
    unsafe { ga_append_str(gap, copy) };
}

/// Add `path[pathlen]` to gap, with the path limiter (**N) notation expanded
/// (a path for every number of directory levels from 0 to N, up to
/// FF_MAX_LIMITER_PATHS paths). `count` is the number of paths the item has
/// already been expanded into.
///
/// # Safety
/// `path` must be a NUL-terminated string of `pathlen` bytes in a buffer of
/// MAXPATHL bytes; `off <= pathlen`.
unsafe fn add_path_expand_limiter(
    gap: *mut garray_T,
    path: *mut c_char,
    pathlen: usize,
    off: usize,
    count: c_int,
) {
    let mut pathlen = pathlen;
    let mut count = count;
    let mut p = path.wrapping_add(off);

    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let (c0, c1) = unsafe { rd2(p) };
        if c0 == NUL {
            break;
        }
        // "**" is only special at the start of a directory name.
        // SAFETY: `p > path`, so `p[-1]` is in the string.
        if c0 != b'*' || c1 != b'*' || (p > path && !is_sep(unsafe { rd(p.wrapping_sub(1)) })) {
            // SAFETY: as above.
            p = p.wrapping_add(unsafe { utfc_ptr2len(p) } as usize);
            continue;
        }

        // Get the limit, like vim_findfile_init()
        let mut end = p.wrapping_add(2);
        // An out-of-range limit reads as 255, which is ignored below, like
        // vim_findfile_init() does.
        // SAFETY: `end` points into the string.
        let limit: i64 = unsafe { getdigits(&mut end, false, 255) };
        let mut rest = end;
        // SAFETY: as above.
        let rest_c = unsafe { rd(rest) };
        if rest == p.wrapping_add(2) || (rest_c != NUL && !is_sep(rest_c)) {
            // no limit given or not valid, ignore
            p = p.wrapping_add(2);
            continue;
        }

        let mut restlen = pathlen - pdiff(rest, path);
        if limit == 0 {
            // "**0" matches zero directory levels, remove it together with the
            // path separator that follows.
            if rest_c != NUL {
                rest = rest.wrapping_add(1);
                restlen -= 1;
            }
            // SAFETY: `restlen + 1` bytes (with the NUL) from `rest`.
            unsafe { mmove(p, rest, restlen + 1) };
            pathlen = pdiff(p, path) + restlen;
            continue;
        }

        if !(0..255).contains(&limit) || i64::from(count) * (limit + 1) > FF_MAX_LIMITER_PATHS {
            // Ignore
            p = p.wrapping_add(2);
            // SAFETY: as above.
            unsafe { mmove(p, rest, restlen + 1) };
            pathlen = pdiff(p, path) + restlen;
            continue;
        }

        // Add a path for every number of directory levels, "**N" in what
        // follows is handled recursively.
        // SAFETY: allocation; never returns NULL.
        let buf = unsafe { xmalloc(MAXPATHL) }.cast::<c_char>();
        let mut len = pdiff(p, path);
        // SAFETY: `len < pathlen < MAXPATHL`.
        unsafe { mmove(buf, path, len) };

        count *= limit as c_int + 1;

        for level in 0..=limit {
            let mut tail = rest.cast_const();
            let mut taillen = restlen;
            if level == 0 {
                // zero directory levels: skip the path separator
                if rest_c != NUL {
                    tail = tail.wrapping_add(1);
                    taillen -= 1;
                }
            } else {
                if len + 2 + restlen >= MAXPATHL {
                    break; // path is getting too long
                }

                // Use a slash also on MS-Windows, like globpath()
                if level > 1 {
                    // SAFETY: `len + 2 + restlen < MAXPATHL`.
                    unsafe { wr(buf.wrapping_add(len), b'/') };
                    len += 1;
                }
                // SAFETY: as above.
                unsafe { wr(buf.wrapping_add(len), b'*') };
                len += 1;
            }
            // SAFETY: `len + taillen + 1 <= MAXPATHL`; +1 for NUL.
            unsafe { mmove(buf.wrapping_add(len), tail, taillen + 1) };
            // SAFETY: `buf` is a MAXPATHL string of `len + taillen` bytes.
            unsafe { add_path_expand_limiter(gap, buf, len + taillen, len, count) };
        }
        // SAFETY: allocated above.
        unsafe { xfree(buf.cast()) };
        return;
    }

    // SAFETY: `path` holds `pathlen` bytes.
    unsafe { add_path_to_ga(gap, path, pathlen) };
}

/// Split the 'path' option into an array of strings in garray_T. Relative
/// paths are expanded to their equivalent fullpath. This includes the "."
/// (relative to current buffer directory) and empty path (relative to current
/// directory) notations. The path limiter (**N) notation is expanded into the
/// equivalent paths.
///
/// # Safety
/// `curdir` and `path_option` must be strings, `gap` a growarray of `char *`.
unsafe fn expand_path_option(curdir: *const c_char, path_option: *mut c_char, gap: *mut garray_T) {
    // SAFETY: allocation; never returns NULL.
    let buf = unsafe { xmalloc(MAXPATHL) }.cast::<c_char>();
    let mut curdirlen = 0usize;
    let mut path_option = path_option;

    // SAFETY: `path_option` stays inside the option string.
    while unsafe { rd(path_option) } != NUL {
        let sep = c" ,".as_ptr().cast_mut();
        // SAFETY: `buf` holds MAXPATHL bytes.
        let mut buflen = unsafe { copy_option_part(&mut path_option, buf, MAXPATHL, sep) };

        // do not expand backticks, could have been set via a modeline
        // SAFETY: `buf` is a string.
        if unsafe { has_byte(buf, b'`') } {
            continue;
        }

        // SAFETY: `buf` is a string.
        let (b0, b1) = unsafe { rd2(buf) };
        if b0 == b'.' && (b1 == NUL || is_sep(b1)) {
            // Relative to current buffer:
            // "/path/file" + "." -> "/path/"
            // "/path/file"  + "./subdir" -> "/path/subdir"
            let ffname = curbuf_ffname();
            if ffname.is_null() {
                continue;
            }
            // SAFETY: `ffname` is a string.
            let p = unsafe { path_tail(ffname) };
            let plen = pdiff(p, ffname);
            if plen + buflen >= MAXPATHL {
                continue;
            }
            if b1 == NUL {
                // SAFETY: `plen < MAXPATHL`.
                unsafe { wr(buf.wrapping_add(plen), NUL) };
            } else {
                // SAFETY: `plen + buflen < MAXPATHL`; +1 for NUL.
                unsafe {
                    mmove(
                        buf.wrapping_add(plen),
                        buf.wrapping_add(2),
                        (buflen - 2) + 1,
                    )
                };
            }
            // SAFETY: `plen` bytes of `ffname`.
            unsafe { mmove(buf, ffname, plen) };
            // SAFETY: `buf` is a string.
            buflen = unsafe { simplify_filename(buf) };
        } else if b0 == NUL {
            // relative to current directory
            // SAFETY: `curdir` is shorter than MAXPATHL.
            unsafe { strmove(buf, curdir) };
            if curdirlen == 0 {
                // SAFETY: a string.
                curdirlen = unsafe { slen(curdir) };
            }
            buflen = curdirlen;
        } else {
            // SAFETY: `buf` is a string.
            if unsafe { path_with_url(buf) } {
                continue; // URL can't be used here
            }
            // SAFETY: as above.
            if !unsafe { path_is_absolute(buf) } {
                // Expand relative path to their full path equivalent
                if curdirlen == 0 {
                    // SAFETY: a string.
                    curdirlen = unsafe { slen(curdir) };
                }
                if curdirlen + buflen + 3 > MAXPATHL {
                    continue;
                }
                // SAFETY: `curdirlen + buflen + 2 < MAXPATHL`; +1 for NUL.
                unsafe { mmove(buf.wrapping_add(curdirlen + 1), buf, buflen + 1) };
                // SAFETY: `curdir` plus its NUL fits.
                unsafe { mmove(buf, curdir, curdirlen + 1) };
                // SAFETY: as above.
                unsafe { wr(buf.wrapping_add(curdirlen), PATHSEP) };
                // SAFETY: `buf` is a string.
                buflen = unsafe { simplify_filename(buf) };
            }
        }

        // SAFETY: `buf` is a MAXPATHL string of `buflen` bytes.
        unsafe { add_path_expand_limiter(gap, buf, buflen, 0, 1) };
    }

    // SAFETY: allocated above.
    unsafe { xfree(buf.cast()) };
}

/// Returns a pointer to the file or directory name in "fname" that matches
/// the longest path in "gap", or NULL if there is no match.
///
/// # Safety
/// `fname` must be a string, `gap` a growarray of strings.
unsafe fn get_path_cutoff(fname: *mut c_char, gap: *const garray_T) -> *mut c_char {
    let mut maxlen = 0usize;
    // SAFETY: `gap` is valid (caller).
    let ga = unsafe { &*gap };
    let (ga_len, ga_data) = (ga.ga_len, ga.ga_data);
    let path_part = ga_data.cast::<*mut c_char>();
    let mut cutoff: *mut c_char = null_mut();

    for i in 0..ga_len as usize {
        // SAFETY: `i < ga_len`.
        let part = unsafe { item(path_part, i) };
        let mut j = 0usize;
        loop {
            // SAFETY: both strings are read up to their first NUL only.
            let a = unsafe { rd(fname.wrapping_add(j)) };
            if a == NUL {
                break;
            }
            // SAFETY: as above.
            let b = unsafe { rd(part.wrapping_add(j)) };
            if a != b {
                break;
            }
            j += 1;
        }
        if j > maxlen {
            maxlen = j;
            cutoff = fname.wrapping_add(j);
        }
    }

    // skip to the file or directory name
    if !cutoff.is_null() {
        // SAFETY: `cutoff` points into `fname`.
        cutoff = unsafe { path_skip_sep(cutoff, true) };
    }

    cutoff
}

/// Sorts, removes duplicates and modifies all the fullpath names in "gap" so
/// that they are unique with respect to each other while conserving the part
/// that matches the pattern. Beware, this is at least O(n^2) wrt "gap->ga_len".
///
/// # Safety
/// `gap` must be a growarray of allocated strings; `pattern` and
/// `path_option` strings.
unsafe fn uniquefy_paths(gap: *mut garray_T, pattern: *const c_char, path_option: *mut c_char) {
    // SAFETY: `gap` is valid (caller).
    let fnames = unsafe { (*gap).ga_data }.cast::<*mut c_char>();
    let mut sort_again = false;

    // SAFETY: `gap` is valid.
    unsafe { ga_remove_duplicate_strings(gap) };
    let mut path_ga = new_str_ga(1);

    // We need to prepend a '*' at the beginning of file_pattern so that the
    // regex matches anywhere in the path. FIXME: is this valid for all
    // possible patterns?
    // SAFETY: `pattern` is a string.
    let len = unsafe { slen(pattern) };
    // SAFETY: allocation; never returns NULL.
    let file_pattern = unsafe { xmalloc(len + 2) }.cast::<c_char>();
    // SAFETY: `file_pattern` holds `len + 2` bytes.
    unsafe { wr(file_pattern, b'*') };
    // SAFETY: as above.
    unsafe { mmove(file_pattern.wrapping_add(1), pattern, len + 1) };
    // SAFETY: a string.
    let pat = unsafe { file_pat_to_reg_pat(file_pattern, null(), null_mut(), 0) };
    // SAFETY: allocated above.
    unsafe { xfree(file_pattern.cast()) };
    if pat.is_null() {
        return;
    }

    let mut regmatch = new_regmatch(true); // always ignore case
    // SAFETY: a NUL-terminated pattern.
    regmatch.regprog = unsafe { vim_regcomp(pat, RE_MAGIC + RE_STRING) };
    // SAFETY: allocated by file_pat_to_reg_pat().
    unsafe { xfree(pat.cast()) };
    if regmatch.regprog.is_null() {
        return;
    }

    // SAFETY: allocation; never returns NULL.
    let curdir = unsafe { xmalloc(MAXPATHL) }.cast::<c_char>();
    // SAFETY: `curdir` holds MAXPATHL bytes.
    unsafe { os_dirname(curdir, MAXPATHL) };
    // SAFETY: strings and a growarray.
    unsafe { expand_path_option(curdir, path_option, &mut path_ga) };

    // SAFETY: `gap` is valid.
    let n = unsafe { (*gap).ga_len } as usize;
    // SAFETY: allocation; never returns NULL.
    let in_curdir = unsafe { xcalloc(n, size_of::<*mut c_char>()) }.cast::<*mut c_char>();

    let mut i = 0usize;
    // The length of `gap` does not change in these loops.
    while i < n && !got_int_set() {
        // SAFETY: `i < ga_len`.
        let path = unsafe { item(fnames, i) };
        // SAFETY: a string.
        let dir_end = unsafe { gettail_dir(path) };

        // SAFETY: a string.
        let len = unsafe { slen(path) };
        let dlen = pdiff(dir_end, path);
        // SAFETY: strings; `curdir[dlen]` is inside the MAXPATHL buffer, as in C.
        let is_in_curdir = unsafe { path_cmp(p_fic_set(), curdir, path, dlen) } == 0
            // SAFETY: as above.
            && unsafe { rd(curdir.wrapping_add(dlen)) } == NUL;
        if is_in_curdir {
            // SAFETY: `path` holds `len` bytes.
            let copy = unsafe { xmemdupz(path.cast(), len) }.cast::<c_char>();
            // SAFETY: `i < ga_len`, the size of `in_curdir`.
            unsafe { set_item(in_curdir, i, copy) };
        }

        // Shorten the filename while maintaining its uniqueness
        // SAFETY: a string and a growarray of strings.
        let path_cutoff = unsafe { get_path_cutoff(path, &path_ga) };

        // Don't assume all files can be reached without path when search
        // pattern starts with **/, so only remove path_cutoff
        // when possible.
        // SAFETY: `pattern` is a string.
        let pat_starstar = unsafe { rd2(pattern) } == (b'*', b'*')
            // SAFETY: `pattern[1]` is not the NUL, so `pattern[2]` is readable.
            && is_sep(unsafe { rd(pattern.wrapping_add(2)) });
        if pat_starstar
            && !path_cutoff.is_null()
            // SAFETY: a compiled program and a string.
            && unsafe { vim_regexec(&mut regmatch, path_cutoff, 0) }
            // SAFETY: a string and a growarray of strings.
            && unsafe { is_unique(path_cutoff, gap, i as c_int) }
        {
            sort_again = true;
            // SAFETY: `path_cutoff` points into `path`.
            unsafe { strmove(path, path_cutoff) };
        } else {
            // Here all files can be reached without path, so get shortest
            // unique path.  We start at the end of the path.
            let mut pathsep_p = path.wrapping_add(len).wrapping_sub(1);
            // SAFETY: `pathsep_p` points into `path`.
            while unsafe { find_previous_pathsep(path, &mut pathsep_p) } {
                let cand = pathsep_p.wrapping_add(1);
                // SAFETY: a compiled program and a string.
                if unsafe { vim_regexec(&mut regmatch, cand, 0) }
                    // SAFETY: a string and a growarray of strings.
                    && unsafe { is_unique(cand, gap, i as c_int) }
                    && !path_cutoff.is_null()
                    && cand >= path_cutoff
                {
                    sort_again = true;
                    // SAFETY: `cand` points into `path`; +1 for NUL.
                    unsafe { mmove(path, cand, pdiff(path.wrapping_add(len), cand) + 1) };
                    break;
                }
            }
        }

        // SAFETY: a string.
        if unsafe { path_is_absolute(path) } {
            // Last resort: shorten relative to curdir if possible.
            // 'possible' means:
            // 1. It is under the current directory.
            // 2. The result is actually shorter than the original.
            //
            //     Before                curdir        After
            //     /foo/bar/file.txt     /foo/bar      ./file.txt
            //     /file.txt             /             /file.txt
            // SAFETY: strings.
            let short_name = unsafe { path_shorten_fname(path, curdir) };
            if !short_name.is_null() && short_name > path.wrapping_add(1) {
                // SAFETY: as in C; `short_name` lies at least two bytes into
                // `path`, so the copy reads ahead of the writes.
                unsafe {
                    vim_snprintf(
                        path,
                        MAXPATHL,
                        c".%s%s".as_ptr(),
                        PATHSEPSTR.as_ptr(),
                        short_name,
                    )
                };
            }
        }
        // SAFETY: may process events; no Rust reference is held across it.
        unsafe { os_breakcheck() };
        i += 1;
    }

    // Shorten filenames in /in/current/directory/{filename}
    let mut i = 0usize;
    while i < n && !got_int_set() {
        // SAFETY: `i < ga_len`, the size of `in_curdir`.
        let path = unsafe { item(in_curdir, i) };

        if path.is_null() {
            i += 1;
            continue;
        }

        // If the {filename} is not unique, change it to ./{filename}.
        // Else reduce it to {filename}
        // SAFETY: strings.
        let mut short_name = unsafe { path_shorten_fname(path, curdir) };
        if short_name.is_null() {
            short_name = path;
        }
        // SAFETY: a string and a growarray of strings.
        if unsafe { is_unique(short_name, gap, i as c_int) } {
            // SAFETY: `i < ga_len`.
            let fname = unsafe { item(fnames, i) };
            // SAFETY: `short_name` is no longer than the original name.
            unsafe { strmove(fname, short_name) };
            i += 1;
            continue;
        }

        // SAFETY: a string.
        let rel_pathsize = 1 + PATHSEPSTR.count_bytes() + unsafe { slen(short_name) } + 1;
        // SAFETY: allocation; never returns NULL.
        let rel_path = unsafe { xmalloc(rel_pathsize) }.cast::<c_char>();

        // SAFETY: `rel_path` holds `rel_pathsize` bytes.
        unsafe {
            vim_snprintf(
                rel_path,
                rel_pathsize,
                c".%s%s".as_ptr(),
                PATHSEPSTR.as_ptr(),
                short_name,
            )
        };

        // SAFETY: `i < ga_len`.
        let old = unsafe { item(fnames, i) };
        // SAFETY: an allocated match name, replaced right after.
        unsafe { xfree(old.cast()) };
        // SAFETY: `i < ga_len`.
        unsafe { set_item(fnames, i, rel_path) };
        sort_again = true;
        // SAFETY: may process events; no Rust reference is held across it.
        unsafe { os_breakcheck() };
        i += 1;
    }

    // SAFETY: allocated above.
    unsafe { xfree(curdir.cast()) };
    for i in 0..n {
        // SAFETY: `in_curdir` has `n` items.
        let p = unsafe { item(in_curdir, i) };
        // SAFETY: allocated above, or NULL.
        unsafe { xfree(p.cast()) };
    }
    // SAFETY: allocated above.
    unsafe { xfree(in_curdir.cast()) };
    // SAFETY: a growarray of allocated strings.
    unsafe { ga_clear_strings(&mut path_ga) };
    // SAFETY: compiled above.
    unsafe { vim_regfree(regmatch.regprog) };

    if sort_again {
        // SAFETY: `gap` is valid.
        unsafe { ga_remove_duplicate_strings(gap) };
    }
}

/// Find end of the directory name
///
/// # Safety
/// `fname` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gettail_dir(fname: *const c_char) -> *const c_char {
    debug_assert!(!fname.is_null());
    let mut dir_end = fname;
    let mut next_dir_end = fname;
    let mut look_for_sep = true;

    let mut p = fname;
    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let c = unsafe { rd(p) };
        if c == NUL {
            break;
        }
        if is_sep(c) {
            if look_for_sep {
                next_dir_end = p;
                look_for_sep = false;
            }
        } else {
            if !look_for_sep {
                dir_end = next_dir_end;
            }
            look_for_sep = true;
        }
        p = p.wrapping_add(1);
    }
    dir_end
}

/// Calls globpath() with 'path' values for the given pattern and stores the
/// result in "gap". Returns the total number of matches.
///
/// # Safety
/// `gap` must be a growarray of `char *`, `pattern` a string.
unsafe fn expand_in_path(gap: *mut garray_T, pattern: *mut c_char, flags: c_int) -> c_int {
    let path_option = path_option_of_curbuf();

    // SAFETY: allocation; never returns NULL.
    let curdir = unsafe { xmalloc(MAXPATHL) }.cast::<c_char>();
    // SAFETY: `curdir` holds MAXPATHL bytes.
    unsafe { os_dirname(curdir, MAXPATHL) };

    let mut path_ga = new_str_ga(1);
    if flags & EW_CDPATH != 0 {
        // SAFETY: an option variable; main thread only.
        let cdpath = unsafe { (&raw const p_cdpath).read() };
        // SAFETY: strings and a growarray.
        unsafe { expand_path_option(curdir, cdpath, &mut path_ga) };
    } else {
        // SAFETY: as above.
        unsafe { expand_path_option(curdir, path_option, &mut path_ga) };
    }
    // SAFETY: allocated above.
    unsafe { xfree(curdir.cast()) };
    if path_ga.ga_len == 0 {
        return 0;
    }

    // SAFETY: a growarray of strings.
    let paths = unsafe { ga_concat_strings(&path_ga, c",".as_ptr()) };
    // SAFETY: as above.
    unsafe { ga_clear_strings(&mut path_ga) };

    let mut glob_flags = 0;
    if flags & EW_ICASE != 0 {
        glob_flags |= WILD_ICASE;
    }
    if flags & EW_ADDSLASH != 0 {
        glob_flags |= WILD_ADD_SLASH;
    }
    // SAFETY: strings and a growarray.
    unsafe { globpath(paths, pattern, gap, glob_flags, flags & EW_CDPATH != 0) };
    // SAFETY: allocated by ga_concat_strings().
    unsafe { xfree(paths.cast()) };

    // SAFETY: `gap` is valid.
    unsafe { (*gap).ga_len }
}

/// Return true if "p" contains what looks like an environment variable.
/// Allowing for escaping.
///
/// # Safety
/// `p` must be a NUL-terminated string.
unsafe fn has_env_var(p: *const c_char) -> bool {
    let mut p = p;
    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let (c0, c1) = unsafe { rd2(p) };
        if c0 == NUL {
            return false;
        }
        if c0 == b'\\' && c1 != NUL {
            p = p.wrapping_add(1);
        } else if c0 == b'$' {
            return true;
        }
        p = p.wrapping_add(1);
    }
}

/// Return true if "p" contains a special wildcard character, one that Vim
/// cannot expand, requires using a shell.
///
/// # Safety
/// `p` must be a NUL-terminated string.
unsafe fn has_special_wildchar(p: *const c_char, flags: c_int) -> bool {
    let mut p = p;
    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let (c, c1) = unsafe { rd2(p) };
        // Disallow line break characters.
        if c == NUL || c == b'\r' || c == b'\n' {
            return false;
        }
        // Allow for escaping.
        if c == b'\\' && c1 != NUL && c1 != b'\r' && c1 != b'\n' {
            p = p.wrapping_add(1);
        } else if SPECIAL_WILDCHAR.contains(&c) {
            // Need a shell for curly braces only when including non-existing files.
            // A { must be followed by a matching }.
            // A quote and backtick must be followed by another one.
            let skip = (c == b'{' && (flags & EW_NOTFOUND) == 0)
                // SAFETY: `p` is a string.
                || (c == b'{' && !unsafe { has_byte(p, b'}') })
                // SAFETY: `p + 1` is a string.
                || ((c == b'`' || c == b'\'') && !unsafe { has_byte(p.wrapping_add(1), c) });
            if !skip {
                return true;
            }
        }
        p = p.wrapping_add(1);
    }
}

fn set_recursive(v: bool) {
    // SAFETY: main thread only (plan Q8).
    unsafe { (&raw mut RECURSIVE).write(v) };
}

/// Generic wildcard expansion code.
///
/// # Safety
/// `pat` must hold `num_pat` strings; `num_file` and `file` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gen_expand_wildcards(
    num_pat: c_int,
    pat: *mut *mut c_char,
    num_file: *mut c_int,
    file: *mut *mut *mut c_char,
    flags: c_int,
) -> c_int {
    let mut did_expand_in_path = false;
    let path_option = path_option_of_curbuf();

    // A recursive call can happen when a `=expr` item evaluates an expression
    // that starts another expansion.  In this case, always call the machine
    // specific expansion function, if possible.  Otherwise, return FAIL.
    // SAFETY: main thread only (plan Q8).
    if unsafe { (&raw const RECURSIVE).read() } {
        // SAFETY: forwarded from the caller.
        return unsafe { os_expand_wildcards(num_pat, pat, num_file, file, flags) };
    }

    // If there are any special wildcard characters which we cannot handle
    // here, call machine specific function for all the expansion.  This
    // avoids starting the shell for each argument separately.
    // For `=expr` do use the internal function.
    for i in 0..num_pat {
        // SAFETY: `pat` holds `num_pat` strings (caller).
        let p = unsafe { item(pat, i as usize) };
        // SAFETY: a string.
        if unsafe { has_special_wildchar(p, flags) }
            // SAFETY: a string; `p[1]` is in it when vim_backtick() is true.
            && !(unsafe { vim_backtick(p) } && unsafe { rd(p.wrapping_add(1)) } == b'=')
        {
            // SAFETY: forwarded from the caller.
            return unsafe { os_expand_wildcards(num_pat, pat, num_file, file, flags) };
        }
    }

    set_recursive(true);

    // The matching file names are stored in a growarray.  Init it empty.
    let mut ga = new_str_ga(30);

    let mut i: c_int = 0;
    while i < num_pat && !got_int_set() {
        let mut add_pat: c_int = -1;
        // SAFETY: `i < num_pat`.
        let pat_i = unsafe { item(pat, i as usize) };
        let mut p = pat_i;

        // SAFETY: a string.
        if unsafe { vim_backtick(p) } {
            // SAFETY: a growarray and a string.
            add_pat = unsafe { expand_backtick(&mut ga, p, flags) };
            if add_pat == -1 {
                set_recursive(false);
                // SAFETY: a growarray of allocated strings.
                unsafe { ga_clear_strings(&mut ga) };
                // SAFETY: writable (caller).
                unsafe { num_file.write(0) };
                // SAFETY: as above.
                unsafe { file.write(null_mut()) };
                return FAIL;
            }
        } else {
            // First expand environment variables, "~/" and "~user/".
            // SAFETY: a string.
            let env = unsafe { has_env_var(p) } && (flags & EW_NOTENV) == 0;
            // SAFETY: as above.
            if env || unsafe { rd(p) } == b'~' {
                // SAFETY: a string; the escape set is a string.
                p = unsafe { expand_env_save_opt(p, true, PATH_ESC_WILDCARDS.as_ptr().cast_mut()) };
                if p.is_null() {
                    p = pat_i;
                } else {
                    // On Unix, if expand_env() can't expand an environment
                    // variable, use the shell to do that.  Discard previously
                    // found file names and start all over again.
                    // SAFETY: a string.
                    if unsafe { has_env_var(p) } || unsafe { rd(p) } == b'~' {
                        // SAFETY: allocated by expand_env_save_opt().
                        unsafe { xfree(p.cast()) };
                        // SAFETY: a growarray of allocated strings.
                        unsafe { ga_clear_strings(&mut ga) };
                        // SAFETY: forwarded from the caller.
                        let r = unsafe {
                            os_expand_wildcards(num_pat, pat, num_file, file, flags | EW_KEEPDOLLAR)
                        };
                        set_recursive(false);
                        return r;
                    }
                }
            }

            // If there are wildcards or case-insensitive expansion is
            // required: Expand file names and add each match to the list.  If
            // there is no match, and EW_NOTFOUND is given, add the pattern.
            // Otherwise: Add the file name if it exists or when EW_NOTFOUND is
            // given.
            // SAFETY: a string.
            if unsafe { path_has_wildcard(p, false) } || (flags & EW_ICASE) != 0 {
                // SAFETY: a string.
                let (c0, c1) = unsafe { rd2(p) };
                let dot_rel = c0 == b'.'
                    && (is_sep(c1)
                        // SAFETY: `c1` is not the NUL, so `p[2]` is readable.
                        || (c1 == b'.' && is_sep(unsafe { rd(p.wrapping_add(2)) })));
                // SAFETY: a string.
                let abs = unsafe { path_is_absolute(p) };
                if (flags & (EW_PATH | EW_CDPATH)) != 0 && !abs && !dot_rel {
                    // :find completion where 'path' is used.
                    // Recursiveness is OK here.
                    set_recursive(false);
                    // SAFETY: a growarray and a string.
                    add_pat = unsafe { expand_in_path(&mut ga, p, flags) };
                    set_recursive(true);
                    did_expand_in_path = true;
                } else {
                    // Recursive gen_expand_wildcards() can only happen here when called from an
                    // event handler in os_breakcheck(), in which case it should be allowed.
                    set_recursive(false);
                    // SAFETY: a growarray and a string.
                    let tmp_add_pat = unsafe { path_expand(&mut ga, p, flags) };
                    set_recursive(true);
                    assert!(tmp_add_pat <= c_int::MAX as usize);
                    add_pat = tmp_add_pat as c_int;
                }
            }
        }

        if add_pat == -1 || (add_pat == 0 && (flags & EW_NOTFOUND) != 0) {
            // SAFETY: a string.
            let t = unsafe { backslash_halve_save(p) };

            // When EW_NOTFOUND is used, always add files and dirs.  Makes
            // "vim c:/" work.
            if flags & EW_NOTFOUND != 0 {
                // SAFETY: a growarray and a string.
                unsafe { addfile(&mut ga, t, flags | EW_DIR | EW_FILE) };
            } else {
                // SAFETY: as above.
                unsafe { addfile(&mut ga, t, flags) };
            }

            if t != p {
                // SAFETY: allocated by backslash_halve_save().
                unsafe { xfree(t.cast()) };
            }
        }

        if did_expand_in_path && ga.ga_len != 0 && (flags & (EW_PATH | EW_CDPATH)) != 0 {
            // Recursive gen_expand_wildcards() can only happen here when called from an
            // event handler in os_breakcheck(), in which case it should be allowed.
            set_recursive(false);
            // SAFETY: a growarray of allocated strings, a string and the option.
            unsafe { uniquefy_paths(&mut ga, p, path_option) };
            set_recursive(true);
        }
        if p != pat_i {
            // SAFETY: allocated by expand_env_save_opt().
            unsafe { xfree(p.cast()) };
        }
        i += 1;
    }

    // SAFETY: writable (caller).
    unsafe { num_file.write(ga.ga_len) };
    // SAFETY: as above.
    unsafe { file.write(ga.ga_data.cast()) };

    set_recursive(false);

    if (flags & EW_EMPTYOK) != 0 || !ga.ga_data.is_null() {
        OK
    } else {
        FAIL
    }
}

/// Free the list of files returned by expand_wildcards() or other expansion functions.
///
/// # Safety
/// `files` must be NULL or an allocated array of `count` allocated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn FreeWild(count: c_int, files: *mut *mut c_char) {
    if count <= 0 || files.is_null() {
        return;
    }
    let mut count = count;
    while count > 0 {
        count -= 1;
        // SAFETY: `count` is in bounds (caller).
        let f = unsafe { item(files, count as usize) };
        // SAFETY: an allocated string (caller).
        unsafe { xfree(f.cast()) };
    }
    // SAFETY: an allocated array (caller).
    unsafe { xfree(files.cast()) };
}

/// @return  true if we can expand this backtick thing here.
///
/// # Safety
/// `p` must be a NUL-terminated string.
unsafe fn vim_backtick(p: *const c_char) -> bool {
    // SAFETY: a string (caller).
    let (c0, c1) = unsafe { rd2(p) };
    if c0 != b'`' || c1 == NUL {
        return false;
    }
    // SAFETY: as above; the string is at least two bytes long.
    let l = unsafe { slen(p) };
    // SAFETY: as above.
    (unsafe { rd(p.wrapping_add(l - 1)) }) == b'`'
}

/// Expand an item in `backticks` by executing it as a command.
/// Currently only works when pat[] starts and ends with a `.
/// Returns number of file names found, -1 if an error is encountered.
///
/// # Safety
/// `gap` must be a growarray of `char *`, `pat` a string for which
/// `vim_backtick()` is true.
unsafe fn expand_backtick(gap: *mut garray_T, pat: *const c_char, flags: c_int) -> c_int {
    let mut cnt: c_int = 0;

    // Create the command: lop off the backticks.
    // SAFETY: `pat` is a string.
    let plen = unsafe { slen(pat) };
    // SAFETY: `pat` is at least two bytes long (vim_backtick()).
    let cmd = unsafe { xmemdupz(pat.wrapping_add(1).cast(), plen - 2) }.cast::<c_char>();

    // SAFETY: `cmd` is a string.
    let buffer = if unsafe { rd(cmd) } == b'=' {
        // `={expr}`: Expand expression
        // SAFETY: a string.
        unsafe { eval_to_string(cmd.wrapping_add(1), true, false) }
    } else {
        let opts = if flags & EW_SILENT != 0 {
            K_SHELL_OPT_SILENT
        } else {
            0
        };
        // SAFETY: a string.
        unsafe { get_cmd_output(cmd, null_mut(), opts, null_mut()) }
    };
    // SAFETY: allocated above.
    unsafe { xfree(cmd.cast()) };
    if buffer.is_null() {
        return -1;
    }

    let mut cmd = buffer;
    // SAFETY: `cmd` stays inside `buffer` up to its NUL.
    while unsafe { rd(cmd) } != NUL {
        // SAFETY: as above.
        cmd = unsafe { skipwhite(cmd) }; // skip over white space
        let mut p = cmd;
        loop {
            // SAFETY: as above.
            let c = unsafe { rd(p) };
            if c == NUL || c == b'\r' || c == b'\n' {
                break;
            }
            p = p.wrapping_add(1); // skip over entry
        }
        // add an entry if it is not empty
        if p > cmd {
            // SAFETY: `p` is inside `buffer`.
            let i = unsafe { rd(p) };
            // SAFETY: as above.
            unsafe { wr(p, NUL) };
            // SAFETY: a growarray and a string.
            unsafe { addfile(gap, cmd, flags) };
            // SAFETY: as above.
            unsafe { wr(p, i) };
            cnt += 1;
        }
        cmd = p;
        loop {
            // SAFETY: as above.
            let c = unsafe { rd(cmd) };
            if c != b'\r' && c != b'\n' {
                break;
            }
            cmd = cmd.wrapping_add(1);
        }
    }

    // SAFETY: allocated by eval_to_string() or get_cmd_output().
    unsafe { xfree(buffer.cast()) };
    cnt
}

/// Convert all slashes to backslashes in-place.
///
/// # Safety
/// `p` must be NULL or a writable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_to_backslash(p: *mut c_char) -> *mut c_char {
    if !p.is_null() {
        // SAFETY: a writable string (caller).
        unsafe { strchrsub(p, PATHSEP as c_char, b'\\' as c_char) };
    }
    p
}

/// Convert all backslashes to forward slashes in-place, unless when it looks
/// like a URL.
///
/// # Safety
/// `p` must be NULL or a writable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_to_slash(p: *mut c_char) -> *mut c_char {
    // SAFETY: a string (caller).
    if !p.is_null() && !unsafe { path_with_url(p) } {
        // SAFETY: a writable string (caller).
        unsafe { strchrsub(p, b'\\' as c_char, PATHSEP as c_char) };
    }
    p
}

/// Get an allocated copy of path to convert backslashes.
///
/// # Safety
/// `p` must be NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_to_slash_save(p: *const c_char) -> *mut c_char {
    if p.is_null() {
        return null_mut();
    }
    // SAFETY: a string (caller).
    let copy = unsafe { xstrdup(p) };
    // SAFETY: the copy is a writable string.
    unsafe { path_to_slash(copy) }
}

/// Add a file to a file list (EW_DIR, EW_FILE, EW_EXEC, EW_NOTFOUND,
/// EW_ADDSLASH, EW_ALLLINKS).
///
/// # Safety
/// `gap` must be a growarray of `char *`, `f` a string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn addfile(gap: *mut garray_T, f: *mut c_char, flags: c_int) {
    debug_assert!(!gap.is_null() && !f.is_null());
    let mut file_info = MaybeUninit::<FileInfo>::uninit();

    // if the file/dir/link doesn't exist, may not add it
    if flags & EW_NOTFOUND == 0 {
        let exists = if flags & EW_ALLLINKS != 0 {
            // SAFETY: a string; `file_info` is written.
            unsafe { os_fileinfo_link(f, file_info.as_mut_ptr()) }
        } else {
            // SAFETY: a string.
            unsafe { os_path_exists(f) }
        };
        if !exists {
            return;
        }
    }

    // SAFETY: a string.
    let isdir = unsafe { os_isdir(f) };
    if (isdir && (flags & EW_DIR) == 0) || (!isdir && (flags & EW_FILE) == 0) {
        return;
    }

    // If the file isn't executable, may not add it.  Do accept directories.
    // When invoked from expand_shellcmd() do not use $PATH.
    if !isdir && (flags & EW_EXEC) != 0 {
        // SAFETY: a string.
        if !unsafe { os_can_exe(f, null_mut(), (flags & EW_SHELLCMD) == 0) } {
            return;
        }
    }

    // SAFETY: a string.
    let flen = unsafe { slen(f) };
    // SAFETY: allocation; never returns NULL.
    let p = unsafe { xmalloc(flen + 1 + usize::from(isdir)) }.cast::<c_char>();

    // SAFETY: `p` holds `flen + 1` bytes at least.
    unsafe { mmove(p, f, flen + 1) };
    // Append a slash or backslash after directory names if none is present.
    if isdir && (flags & EW_ADDSLASH) != 0 {
        // SAFETY: a string with room for one more byte, as in C.
        unsafe { add_pathsep(p) };
    }
    // SAFETY: a growarray of `char *`.
    unsafe { ga_append_str(gap, p) };
}

/// Converts a file name into a canonical form, in place. The result is the
/// same length as the input, or shorter.
///
/// # Safety
/// `filename` must be a writable NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn simplify_filename(filename: *mut c_char) -> usize {
    debug_assert!(!filename.is_null());
    let mut components: c_int = 0;
    let mut stripping_disabled = false;
    let mut relative = true;

    // Every pointer below stays inside the string `filename` (caller).
    let mut p = filename;

    // SAFETY: as above.
    if is_sep(unsafe { rd(p) }) {
        relative = false;
        // SAFETY: as above.
        p = unsafe { path_skip_sep(p, true) };
    }
    let mut start = p; // remember start after "c:/" or "/" or "///"
    // SAFETY: as above.
    let mut p_end = p.wrapping_add(unsafe { slen(p) }); // point to NUL at end of string "p"
    // Posix says that "//path" is unchanged but "///path" is "/path".
    if start > filename.wrapping_add(2) {
        // SAFETY: as above; +1 for NUL.
        unsafe { mmove(filename.wrapping_add(1), p, pdiff(p_end, p) + 1) };
        p_end = p_end.wrapping_sub(pdiff(p, filename.wrapping_add(1)));
        p = filename.wrapping_add(1);
        start = p;
    }

    loop {
        // At this point "p" is pointing to the char following a single "/"
        // or "p" is at the "start" of the (absolute or relative) path name.
        // SAFETY: as above.
        let (c0, c1) = unsafe { rd2(p) };
        if is_sep(c0) {
            // remove duplicate "/"
            // SAFETY: as above.
            unsafe { mmove(p, p.wrapping_add(1), pdiff(p_end, p.wrapping_add(1)) + 1) };
            p_end = p_end.wrapping_sub(1);
        } else if c0 == b'.' && (is_sep(c1) || c1 == NUL) {
            if p == start && relative {
                p = p.wrapping_add(1 + usize::from(c1 != NUL)); // keep single "." or leading "./"
            } else {
                // Strip "./" or ".///".  If we are at the end of the file name
                // and there is no trailing path separator, either strip "/." if
                // we are after "start", or strip "." if we are at the beginning
                // of an absolute path name.
                let mut tail = p.wrapping_add(1);
                if c1 != NUL {
                    // SAFETY: as above.
                    tail = unsafe { path_skip_sep(tail, true) };
                } else if p > start {
                    p = p.wrapping_sub(1); // strip preceding path separator
                }
                // SAFETY: as above.
                unsafe { mmove(p, tail, pdiff(p_end, tail) + 1) };
                p_end = p_end.wrapping_sub(pdiff(tail, p));
            }
        } else if c0 == b'.'
            && c1 == b'.'
            // SAFETY: `p[1]` is not the NUL, so `p[2]` is readable.
            && matches!(unsafe { rd(p.wrapping_add(2)) }, PATHSEP | NUL)
        {
            // Skip to after ".." or "../" or "..///".
            // SAFETY: as above.
            let mut tail = unsafe { path_skip_sep(p.wrapping_add(2), true) };

            if components > 0 {
                // strip one preceding component
                let mut do_strip = false;

                // Don't strip for an erroneous file name.
                if !stripping_disabled {
                    // If the preceding component does not exist in the file
                    // system, we strip it.  On Unix, we don't accept a symbolic
                    // link that refers to a non-existent file.
                    let pm1 = p.wrapping_sub(1);
                    // SAFETY: `components > 0`, so `p > start` and `p[-1]` is in the string.
                    let mut saved_char = unsafe { rd(pm1) };
                    // SAFETY: as above.
                    unsafe { wr(pm1, NUL) };
                    let mut file_info = MaybeUninit::<FileInfo>::uninit();
                    // SAFETY: a string; `file_info` is written.
                    if !unsafe { os_fileinfo_link(filename, file_info.as_mut_ptr()) } {
                        do_strip = true;
                    }
                    // SAFETY: as above.
                    unsafe { wr(pm1, saved_char) };

                    p = pm1;
                    // Skip back to after previous '/'.
                    // SAFETY: `start <= p` inside the string.
                    while p > start && unsafe { after_pathsep(start, p) } == 0 {
                        // SAFETY: as above.
                        p = unsafe { mb_ptr_back(start, p) };
                    }

                    if !do_strip {
                        // If the component exists in the file system, check
                        // that stripping it won't change the meaning of the
                        // file name.  First get information about the
                        // unstripped file name.  This may fail if the component
                        // to strip is not a searchable directory (but a regular
                        // file, for instance), since the trailing "/.." cannot
                        // be applied then.  We don't strip it then since we
                        // don't want to replace an erroneous file name by
                        // a valid one, and we disable stripping of later
                        // components.
                        // SAFETY: `tail` is in the string.
                        saved_char = unsafe { rd(tail) };
                        // SAFETY: as above.
                        unsafe { wr(tail, NUL) };
                        // SAFETY: a string; `file_info` is written.
                        if unsafe { os_fileinfo(filename, file_info.as_mut_ptr()) } {
                            do_strip = true;
                        } else {
                            stripping_disabled = true;
                        }
                        // SAFETY: as above.
                        unsafe { wr(tail, saved_char) };
                        if do_strip {
                            // The check for the unstripped file name
                            // above works also for a symbolic link pointing to
                            // a searchable directory.  But then the parent of
                            // the directory pointed to by the link must be the
                            // same as the stripped file name.  (The latter
                            // exists in the file system since it is the
                            // component's parent directory.)
                            let mut new_file_info = MaybeUninit::<FileInfo>::uninit();
                            if p == start && relative {
                                // SAFETY: a string; the info is written on success.
                                unsafe { os_fileinfo(c".".as_ptr(), new_file_info.as_mut_ptr()) };
                            } else {
                                // SAFETY: `p` is in the string.
                                saved_char = unsafe { rd(p) };
                                // SAFETY: as above.
                                unsafe { wr(p, NUL) };
                                // SAFETY: a string; the info is written on success.
                                unsafe { os_fileinfo(filename, new_file_info.as_mut_ptr()) };
                                // SAFETY: as above.
                                unsafe { wr(p, saved_char) };
                            }

                            // SAFETY: `file_info` was filled in above; the parent
                            // exists, so `new_file_info` was too.
                            let same = unsafe {
                                os_fileinfo_id_equal(file_info.as_ptr(), new_file_info.as_ptr())
                            };
                            if !same {
                                do_strip = false;
                                // We don't disable stripping of later
                                // components since the unstripped path name is
                                // still valid.
                            }
                        }
                    }
                }

                if !do_strip {
                    // Skip the ".." or "../" and reset the counter for the
                    // components that might be stripped later on.
                    p = tail;
                    components = 0;
                } else {
                    // Strip previous component.  If the result would get empty
                    // and there is no trailing path separator, leave a single
                    // "." instead.  If we are at the end of the file name and
                    // there is no trailing path separator and a preceding
                    // component is left after stripping, strip its trailing
                    // path separator as well.
                    // SAFETY: `tail > p` inside the string.
                    let tail_dot = unsafe { rd(tail.wrapping_sub(1)) } == b'.';
                    if p == start && relative && tail_dot {
                        // SAFETY: inside the string.
                        unsafe { wr(p, b'.') };
                        p = p.wrapping_add(1);
                        // SAFETY: as above.
                        unsafe { wr(p, NUL) };
                    } else {
                        if p > start && tail_dot {
                            p = p.wrapping_sub(1);
                        }
                        // strip previous component
                        // SAFETY: inside the string.
                        unsafe { mmove(p, tail, pdiff(p_end, tail) + 1) };
                        p_end = p_end.wrapping_sub(pdiff(tail, p));
                    }

                    components -= 1;
                }
            } else if p == start && !relative {
                // leading "/.." or "/../"
                // strip ".." or "../"
                // SAFETY: inside the string.
                unsafe { mmove(p, tail, pdiff(p_end, tail) + 1) };
                p_end = p_end.wrapping_sub(pdiff(tail, p));
            } else {
                // SAFETY: `p[-2]` is read only when `p == start + 2`.
                if p == start.wrapping_add(2) && unsafe { rd(p.wrapping_sub(2)) } == b'.' {
                    // leading "./../"
                    // strip leading "./"
                    // SAFETY: inside the string.
                    unsafe { mmove(p.wrapping_sub(2), p, pdiff(p_end, p) + 1) };
                    p_end = p_end.wrapping_sub(2);
                    tail = tail.wrapping_sub(2);
                }
                p = tail; // skip to char after ".." or "../"
            }
        } else {
            components += 1; // Simple path component.
            // SAFETY: inside the string.
            p = unsafe { path_next_component(p) }.cast_mut();
        }
        // SAFETY: inside the string.
        if unsafe { rd(p) } == NUL {
            break;
        }
    }

    pdiff(p_end, filename)
}

/// Checks for a Windows drive letter ("C:/") at the start of the path.
///
/// # Safety
/// `p` must hold `path_len` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_has_drive_letter(p: *const c_char, path_len: usize) -> bool {
    debug_assert!(!p.is_null());
    if path_len < 2 {
        return false;
    }
    // SAFETY: `path_len >= 2` (caller).
    let c0 = unsafe { rd(p) };
    // SAFETY: as above.
    let c1 = unsafe { rd(p.wrapping_add(1)) };
    if !c0.is_ascii_alphabetic() || (c1 != b':' && c1 != b'|') {
        return false;
    }
    if path_len == 2 {
        return true;
    }
    // SAFETY: `path_len > 2`.
    let c2 = unsafe { rd(p.wrapping_add(2)) };
    c2 == b'/' || c2 == b'\\' || c2 == b'?' || c2 == b'#'
}

/// Checks if the ":/" of a URL is at the pointer.
///
/// # Safety
/// `p` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_is_url(p: *const c_char) -> bool {
    debug_assert!(!p.is_null());
    // strncmp(p, ":/", 2) == 0
    // SAFETY: a string (caller).
    (unsafe { rd2(p) }) == (b':', b'/')
}

/// Checks if `fname` is a URL (not a filepath).
///
/// # Safety
/// `fname` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_with_url(fname: *const c_char) -> bool {
    debug_assert!(!fname.is_null());
    // first character must be alpha
    // SAFETY: a string (caller).
    if !unsafe { rd(fname) }.is_ascii_alphabetic() {
        return false;
    }

    // SAFETY: as above.
    let flen = unsafe { slen(fname) };
    // SAFETY: as above.
    if unsafe { path_has_drive_letter(fname, flen) } {
        return false;
    }

    // check body: (alpha, digit, '+', '-', '.') following RFC3986
    let mut p = fname.wrapping_add(1);
    loop {
        // SAFETY: `p` stays inside the string up to its NUL.
        let c = unsafe { rd(p) };
        if !(c.is_ascii_alphanumeric() || c == b'+' || c == b'-' || c == b'.') {
            break;
        }
        p = p.wrapping_add(1);
    }

    // check last char is not '+', '-', or '.'
    // SAFETY: `p > fname`.
    let last = unsafe { rd(p.wrapping_sub(1)) };
    if last == b'+' || last == b'-' || last == b'.' {
        return false;
    }

    // ":/" must follow
    // SAFETY: a string.
    unsafe { path_is_url(p) }
}

/// Whether the extension of `path` (after its last '.') is `extension`.
///
/// # Safety
/// Both must be NUL-terminated strings (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_with_extension(
    path: *const c_char,
    extension: *const c_char,
) -> bool {
    debug_assert!(!path.is_null() && !extension.is_null());
    // SAFETY: a string (caller).
    let bytes = unsafe { CStr::from_ptr(path) }.to_bytes();
    let Some(dot) = bytes.iter().rposition(|&b| b == b'.') else {
        return false;
    };
    // SAFETY: strings.
    unsafe { mb_strcmp_ic(p_fic_set(), path.wrapping_add(dot + 1), extension) == 0 }
}

/// Return true if "name" is a full (absolute) path name or URL.
///
/// # Safety
/// `name` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_isAbsName(name: *const c_char) -> bool {
    // SAFETY: a string (caller).
    (unsafe { path_with_url(name) }) || unsafe { path_is_absolute(name) }
}

/// Save absolute file name to "buf[len]".
///
/// # Safety
/// `fname` must be NULL or a string, `buf` hold `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_FullName(
    fname: *const c_char,
    buf: *mut c_char,
    len: usize,
    force: bool,
) -> c_int {
    debug_assert!(!buf.is_null());
    // SAFETY: `buf` holds at least one byte (caller).
    unsafe { wr(buf, NUL) };
    if fname.is_null() {
        return FAIL;
    }

    // SAFETY: a string (caller).
    if unsafe { slen(fname) } > len.wrapping_sub(1) {
        // SAFETY: `buf` holds `len` bytes.
        unsafe { xstrlcpy(buf, fname, len) }; // truncate
        return FAIL;
    }

    // SAFETY: a string.
    if unsafe { path_with_url(fname) } {
        // SAFETY: as above.
        unsafe { xstrlcpy(buf, fname, len) };
        return OK;
    }

    // SAFETY: as above.
    let rv = unsafe { path_to_absolute(fname, buf, len, force) };
    if rv == FAIL {
        // SAFETY: as above.
        unsafe { xstrlcpy(buf, fname, len) }; // something failed; use the filename
    }
    rv
}

/// Get the full resolved path for `fname` (allocated, NULL for failure).
///
/// # Safety
/// `fname` must be NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fix_fname(fname: *const c_char) -> *mut c_char {
    // SAFETY: forwarded from the caller.
    unsafe { FullName_save(fname, true) }
}

/// Set the case of the file name, if it already exists.
///
/// # Safety
/// `name` must be a writable NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_fix_case(name: *mut c_char) {
    debug_assert!(!name.is_null());
    let mut file_info = MaybeUninit::<FileInfo>::uninit();
    // SAFETY: a string; `file_info` is written.
    if !unsafe { os_fileinfo_link(name, file_info.as_mut_ptr()) } {
        return;
    }

    // Open the directory where the file is located.
    // SAFETY: a string.
    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();
    let slash = bytes.iter().rposition(|&b| b == b'/');
    let tail;
    let mut dir = MaybeUninit::<Directory>::uninit();
    let ok;
    match slash {
        None => {
            // SAFETY: `dir` is filled in by os_scandir().
            ok = unsafe { os_scandir(dir.as_mut_ptr(), c".".as_ptr()) };
            tail = name;
        }
        Some(i) => {
            let slash = name.wrapping_add(i);
            // SAFETY: inside the string.
            unsafe { wr(slash, NUL) };
            // SAFETY: as above.
            ok = unsafe { os_scandir(dir.as_mut_ptr(), name) };
            // SAFETY: as above.
            unsafe { wr(slash, b'/') };
            tail = slash.wrapping_add(1);
        }
    }

    if !ok {
        return;
    }

    // SAFETY: a string.
    let taillen = unsafe { slen(tail) };
    loop {
        // SAFETY: `dir` is open.
        let entry = unsafe { os_scandir_next(dir.as_mut_ptr()) };
        if entry.is_null() {
            break;
        }
        // Only accept names that differ in case and are the same byte
        // length. TODO: accept different length name.
        // SAFETY: strings.
        if unsafe { strcasecmp(tail, entry) } == 0 && taillen == unsafe { slen(entry) } {
            let mut newname = [0 as c_char; MAXPATHL + 1];

            // Verify the inode is equal.
            // SAFETY: `newname` holds MAXPATHL + 1 bytes.
            unsafe { xstrlcpy(newname.as_mut_ptr(), name, MAXPATHL + 1) };
            let toff = pdiff(tail, name);
            // SAFETY: as above, from offset `toff`.
            unsafe {
                xstrlcpy(
                    newname.as_mut_ptr().wrapping_add(toff),
                    entry,
                    MAXPATHL - toff + 1,
                )
            };
            let mut file_info_new = MaybeUninit::<FileInfo>::uninit();
            // SAFETY: a string; `file_info_new` is written.
            if unsafe { os_fileinfo_link(newname.as_ptr(), file_info_new.as_mut_ptr()) }
                // SAFETY: both were filled in.
                && unsafe { os_fileinfo_id_equal(file_info.as_ptr(), file_info_new.as_ptr()) }
            {
                // SAFETY: same length as the old tail.
                unsafe { mmove(tail, entry, taillen + 1) };
                break;
            }
        }
    }

    // SAFETY: opened above.
    unsafe { os_closedir(dir.as_mut_ptr()) };
}

/// Return true if "p" points to just after a path separator.
/// Takes care of multi-byte characters. "b" must point to the start of the
/// file name.
///
/// # Safety
/// `b <= p` inside one string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn after_pathsep(b: *const c_char, p: *const c_char) -> c_int {
    debug_assert!(!b.is_null() && !p.is_null());
    let r = p > b
        // SAFETY: `p > b`, so `p[-1]` is in the string.
        && is_sep(unsafe { rd(p.wrapping_sub(1)) })
        // SAFETY: as above.
        && unsafe { utf_head_off(b, p.wrapping_sub(1)) } == 0;
    c_int::from(r)
}

/// Return true if file names "f1" and "f2" are in the same directory.
/// "f1" may be a short name, "f2" must be a full path.
///
/// # Safety
/// Both must be NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn same_directory(f1: *mut c_char, f2: *mut c_char) -> bool {
    let mut ffname = [0 as c_char; MAXPATHL];

    // safety check
    if f1.is_null() || f2.is_null() {
        return false;
    }

    // SAFETY: a string and a MAXPATHL buffer.
    unsafe { vim_FullName(f1, ffname.as_mut_ptr(), MAXPATHL, false) };
    // SAFETY: `ffname` is NUL-terminated.
    let t1 = unsafe { path_tail_with_sep(ffname.as_mut_ptr()) };
    // SAFETY: a string (caller).
    let t2 = unsafe { path_tail_with_sep(f2) };
    let l1 = pdiff(t1, ffname.as_ptr());
    // SAFETY: strings.
    l1 == pdiff(t2, f2) && unsafe { path_cmp(p_fic_set(), ffname.as_ptr(), f2, l1) } == 0
}

/// One character of a path for comparing: the separator, or a byte, or with
/// `ic` the case-folded character (and its length in `*len`).
///
/// # Safety
/// `p` must point into a NUL-terminated string; `len` writable
/// (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_fold_char(ic: bool, p: *const c_char, len: *mut c_int) -> c_int {
    debug_assert!(!p.is_null() && !len.is_null());
    // SAFETY: a string (caller).
    let c = unsafe { rd(p) };
    if is_sep(c) {
        // SAFETY: writable (caller).
        unsafe { len.write(1) };
        return c_int::from(PATHSEP);
    }
    if !ic {
        // SAFETY: writable (caller).
        unsafe { len.write(1) };
        return c_int::from(c);
    }
    // SAFETY: a string.
    let l = unsafe { utfc_ptr2len(p) };
    // SAFETY: writable (caller).
    unsafe { len.write(l) };
    // SAFETY: a string.
    let ch = unsafe { utf_ptr2char(p) };
    // SAFETY: a plain character mapping.
    unsafe { utf_fold(ch) }
}

/// Compares filepaths (like `strncmp()`), path-aware, without filesystem
/// calls. Returns 0 if the paths are equal, non-zero otherwise.
///
/// # Safety
/// `p` and `q` must be NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_cmp(
    ic: bool,
    p: *const c_char,
    q: *const c_char,
    maxlen: usize,
) -> c_int {
    let mut p = p;
    let mut q = q;
    let mut c1: c_int = 0;
    let mut c2: c_int = 0;
    let mut len = 0usize;
    let mut i: c_int = 0;
    let mut j: c_int = 0;

    while len < maxlen {
        // SAFETY: `p` and `q` stay inside their strings up to the NUL.
        c1 = unsafe { path_fold_char(ic, p, &mut i) };
        // SAFETY: as above.
        c2 = unsafe { path_fold_char(ic, q, &mut j) };
        if c1 == 0 || c2 == 0 || c1 != c2 {
            break;
        }
        p = p.wrapping_add(i as usize);
        q = q.wrapping_add(j as usize);
        len = len.wrapping_add(i as usize);
    }

    if (c1 == 0 && c2 == 0) || len >= maxlen {
        return 0;
    }

    if c1 != 0 && c2 != 0 {
        if vim_ispathsep(c1) {
            return -1;
        }
        if vim_ispathsep(c2) {
            return 1;
        }
        return c1 - c2;
    }

    let s = if c1 == 0 { q } else { p };
    // match with a single trailing slash, but not "//" or ":/"
    // SAFETY: `s` is in its string.
    if unsafe { rd2(s) } == (PATHSEP, NUL)
        && len > 0
        // SAFETY: `len > 0`: both strings advanced, so `s[-1]` is in its string.
        && !is_sep(unsafe { rd(s.wrapping_sub(1)) })
    {
        return 0;
    }
    if s == q { -1 } else { 1 }
}

/// Try to find a shortname by comparing the fullname with the current
/// directory.
///
/// # Safety
/// `full_path` must be NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_try_shorten_fname(full_path: *mut c_char) -> *mut c_char {
    // SAFETY: allocation; never returns NULL.
    let dirname = unsafe { xmalloc(MAXPATHL) }.cast::<c_char>();
    let mut p = full_path;

    // SAFETY: `dirname` holds MAXPATHL bytes.
    if unsafe { os_dirname(dirname, MAXPATHL) } == OK {
        // SAFETY: strings (or NULL `full_path`).
        p = unsafe { path_shorten_fname(full_path, dirname) };
        // SAFETY: a string when not NULL.
        if p.is_null() || unsafe { rd(p) } == NUL {
            p = full_path;
        }
    }
    // SAFETY: allocated above.
    unsafe { xfree(dirname.cast()) };
    p
}

/// Try to find a shortname by comparing the fullname with `dir_name`.
///
/// # Safety
/// `full_path` must be NULL or a string, `dir_name` a string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_shorten_fname(
    full_path: *mut c_char,
    dir_name: *mut c_char,
) -> *mut c_char {
    if full_path.is_null() {
        return null_mut();
    }

    assert!(!dir_name.is_null());
    // SAFETY: a string (caller).
    let len = unsafe { slen(dir_name) };

    // If full_path and dir_name do not match, it's impossible to make one
    // relative to the other.
    // SAFETY: strings.
    if unsafe { strncmp(dir_name, full_path, len as u64) } != 0 // Fast path: byte-equal (common case).
        // SAFETY: as above.
        && unsafe { path_cmp(p_fic_set(), dir_name, full_path, len) } != 0
    {
        return null_mut();
    }

    // If dir_name is a path head, full_path can always be made relative.
    if len == path_head_length() as usize
        // SAFETY: a string.
        && unsafe { get_past_head(dir_name) } == dir_name.wrapping_add(len)
    {
        return full_path.wrapping_add(len);
    }

    let p = full_path.wrapping_add(len);

    // If *p is not pointing to a path separator, this means that full_path's
    // last directory name is longer than *dir_name's last directory, so they
    // don't actually match.
    // SAFETY: the first `len` bytes matched, so `p` is inside `full_path`.
    if !is_sep(unsafe { rd(p) }) {
        return null_mut();
    }

    // Skip the matched separator, then any following separators (but not a colon).
    // SAFETY: as above.
    unsafe { path_skip_sep(p.wrapping_add(1), false) }
}

/// Invoke expand_wildcards() for one pattern.
///
/// # Safety
/// `pat` must point to a string; `num_file` and `file` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn expand_wildcards_eval(
    pat: *mut *mut c_char,
    num_file: *mut c_int,
    file: *mut *mut *mut c_char,
    flags: c_int,
) -> c_int {
    let mut ret = FAIL;
    let mut eval_pat: *mut c_char = null_mut();
    // SAFETY: `pat` points to a string (caller).
    let mut exp_pat = unsafe { pat.read() };
    let mut ignored_msg: *const c_char = null();
    let mut usedlen = 0usize;
    // SAFETY: a string.
    let c0 = unsafe { rd(exp_pat) };
    let is_cur_alt_file = c0 == b'%' || c0 == b'#';
    let mut star_follows = false;

    if is_cur_alt_file || c0 == b'<' {
        emsg_off_add(1);
        // SAFETY: a string; the out-parameters are locals.
        eval_pat = unsafe {
            eval_vars(
                exp_pat,
                exp_pat,
                &mut usedlen,
                null_mut::<linenr_T>(),
                &mut ignored_msg,
                null_mut(),
                true,
            )
        };
        emsg_off_add(-1);
        if !eval_pat.is_null() {
            let rest = exp_pat.wrapping_add(usedlen);
            // SAFETY: `usedlen` bytes of `exp_pat` were used; the rest is a string.
            star_follows = unsafe { strcmp(rest, c"*".as_ptr()) } == 0;
            // SAFETY: strings.
            exp_pat = unsafe { concat_str(eval_pat, rest) };
        }
    }

    if !exp_pat.is_null() {
        // SAFETY: one string; out-parameters from the caller.
        ret = unsafe { expand_wildcards(1, &mut exp_pat, num_file, file, flags) };
    }

    if !eval_pat.is_null() {
        // SAFETY: writable (caller).
        if unsafe { num_file.read() } == 0 && is_cur_alt_file && star_follows {
            // Expanding "%" or "#" and the file does not exist: Add the
            // pattern anyway (without the star) so that this works for remote
            // files and non-file buffer names.
            // SAFETY: allocation; never returns NULL.
            let arr = unsafe { xmalloc(size_of::<*mut c_char>()) }.cast::<*mut c_char>();
            // SAFETY: holds one pointer.
            unsafe { arr.write(eval_pat) };
            // SAFETY: writable (caller).
            unsafe { file.write(arr) };
            eval_pat = null_mut();
            // SAFETY: as above.
            unsafe { num_file.write(1) };
            ret = OK;
        }
        // SAFETY: allocated by concat_str().
        unsafe { xfree(exp_pat.cast()) };
        // SAFETY: allocated by eval_vars() (or NULL).
        unsafe { xfree(eval_pat.cast()) };
    }

    ret
}

/// Expand wildcards. Calls gen_expand_wildcards() and removes files matching
/// 'wildignore'.
///
/// # Safety
/// `pat` must hold `num_pat` strings; `num_files` and `files` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn expand_wildcards(
    num_pat: c_int,
    pat: *mut *mut c_char,
    num_files: *mut c_int,
    files: *mut *mut *mut c_char,
    flags: c_int,
) -> c_int {
    // SAFETY: forwarded from the caller.
    let retval = unsafe { gen_expand_wildcards(num_pat, pat, num_files, files, flags) };

    // When keeping all matches, return here
    if (flags & EW_KEEPALL) != 0 || retval == FAIL {
        return retval;
    }

    // Remove names that match 'wildignore'.
    // SAFETY: an option variable; main thread only.
    let wig = unsafe { (&raw const p_wig).read() };
    // SAFETY: options are NUL-terminated strings.
    if unsafe { rd(wig) } != NUL {
        // check all files in (*files)[]
        // SAFETY: written by gen_expand_wildcards().
        let n = unsafe { num_files.read() };
        // SAFETY: as above.
        let arr = unsafe { files.read() };
        assert!(n == 0 || !arr.is_null());
        let mut i: c_int = 0;
        // SAFETY: as above.
        while i < unsafe { num_files.read() } {
            // SAFETY: `i < *num_files`.
            let fi = unsafe { item(arr, i as usize) };
            // SAFETY: a string.
            let ffname = unsafe { FullName_save(fi, false) };
            assert!(!fi.is_null());
            assert!(!ffname.is_null());
            // SAFETY: the option and two strings.
            if unsafe { match_file_list(wig, fi, ffname) } {
                // remove this matching file from the list
                // SAFETY: an allocated match name, removed right after.
                unsafe { xfree(fi.cast()) };
                // SAFETY: as above.
                let n = unsafe { num_files.read() };
                let mut j = i;
                while j + 1 < n {
                    // SAFETY: `j + 1 < *num_files`.
                    let next = unsafe { item(arr, j as usize + 1) };
                    // SAFETY: as above.
                    unsafe { set_item(arr, j as usize, next) };
                    j += 1;
                }
                // SAFETY: writable (caller).
                unsafe { num_files.write(n - 1) };
                i -= 1;
            }
            // SAFETY: allocated by FullName_save().
            unsafe { xfree(ffname.cast()) };
            i += 1;
        }
    }

    // Move the names where 'suffixes' match to the end.
    // Skip when interrupted, the result probably won't be used.
    // SAFETY: written by gen_expand_wildcards().
    let n = unsafe { num_files.read() };
    // SAFETY: as above.
    let arr = unsafe { files.read() };
    assert!(n == 0 || !arr.is_null());
    if n > 1 && !got_int_set() {
        let mut non_suf_match: c_int = 0; // number without matching suffix
        for i in 0..n {
            // SAFETY: `i < *num_files`.
            let p = unsafe { item(arr, i as usize) };
            // SAFETY: a string.
            if !unsafe { match_suffix(p) } {
                // Move the name without matching suffix to the front of the list.
                let mut j = i;
                while j > non_suf_match {
                    // SAFETY: `0 <= j - 1 < j < *num_files`.
                    let prev = unsafe { item(arr, j as usize - 1) };
                    // SAFETY: as above.
                    unsafe { set_item(arr, j as usize, prev) };
                    j -= 1;
                }
                // SAFETY: `non_suf_match <= i`.
                unsafe { set_item(arr, non_suf_match as usize, p) };
                non_suf_match += 1;
            }
        }
    }

    // Free empty array of matches
    if n == 0 {
        // SAFETY: an allocated array or NULL.
        unsafe { xfree(arr.cast()) };
        // SAFETY: writable (caller).
        unsafe { files.write(null_mut()) };
        return FAIL;
    }

    retval
}

/// @return  true if "fname" matches with an entry in 'suffixes'.
///
/// # Safety
/// `fname` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn match_suffix(fname: *mut c_char) -> bool {
    debug_assert!(!fname.is_null());
    let mut suf_buf = [0 as c_char; MAXSUFLEN];

    // SAFETY: a string (caller).
    let fnamelen = unsafe { slen(fname) };
    let mut setsuflen = 0usize;
    // SAFETY: an option variable; main thread only.
    let mut setsuf = unsafe { (&raw const p_su).read() };
    // SAFETY: `setsuf` stays inside the option string.
    while unsafe { rd(setsuf) } != NUL {
        // SAFETY: `suf_buf` holds MAXSUFLEN bytes.
        setsuflen = unsafe {
            copy_option_part(
                &mut setsuf,
                suf_buf.as_mut_ptr(),
                MAXSUFLEN,
                c".,".as_ptr().cast_mut(),
            )
        };
        if setsuflen == 0 {
            // SAFETY: a string.
            let tail = unsafe { path_tail(fname) };

            // empty entry: match name without a '.'
            // SAFETY: a string.
            if !unsafe { has_byte(tail, b'.') } {
                setsuflen = 1;
                break;
            }
        } else {
            if fnamelen >= setsuflen
                // SAFETY: strings; at most `setsuflen` bytes are compared.
                && unsafe {
                    path_cmp(
                        p_fic_set(),
                        suf_buf.as_ptr(),
                        fname.wrapping_add(fnamelen - setsuflen),
                        setsuflen,
                    )
                } == 0
            {
                break;
            }
            setsuflen = 0;
        }
    }
    setsuflen != 0
}

/// Get the absolute name of the given relative directory.
///
/// # Safety
/// `directory` must be a string, `buffer` hold `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_full_dir_name(
    directory: *mut c_char,
    buffer: *mut c_char,
    len: usize,
) -> c_int {
    debug_assert!(!directory.is_null() && !buffer.is_null());
    // SAFETY: a string (caller).
    if unsafe { rd(directory) } == NUL {
        // SAFETY: `buffer` holds `len` bytes.
        return unsafe { os_dirname(buffer, len) };
    }

    // SAFETY: as above.
    if !unsafe { os_realpath(directory, buffer, len) }.is_null() {
        return OK;
    }

    // Path does not exist (yet).  For a full path fail, will use the path as-is.
    // SAFETY: a string.
    if unsafe { path_is_absolute(directory) } {
        return FAIL;
    }
    // For a relative path use the current directory and append the file name.

    let mut old_dir = [0 as c_char; MAXPATHL];

    // Get current directory name.
    // SAFETY: a MAXPATHL buffer.
    if unsafe { os_dirname(old_dir.as_mut_ptr(), MAXPATHL) } == FAIL {
        return FAIL;
    }

    // SAFETY: `buffer` holds `len` bytes.
    unsafe { xstrlcpy(buffer, old_dir.as_ptr(), len) };
    // SAFETY: as above.
    if unsafe { append_path(buffer, directory, len) } == FAIL {
        return FAIL;
    }

    OK
}

/// Append to_append to path with a slash in between.
///
/// # Safety
/// `path` must be a string in a buffer of `max_len` bytes, `to_append` a string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn append_path(
    path: *mut c_char,
    to_append: *const c_char,
    max_len: usize,
) -> c_int {
    debug_assert!(!path.is_null() && !to_append.is_null());
    // SAFETY: strings (caller).
    let mut current_length = unsafe { slen(path) };
    // SAFETY: as above.
    let to_append_s = unsafe { CStr::from_ptr(to_append) };
    let to_append_length = to_append_s.count_bytes();

    // Do not append empty string or a dot.
    if to_append_length == 0 || to_append_s == c"." {
        return OK;
    }

    // Combine the path segments, separated by a slash.
    // SAFETY: `current_length > 0`, so the last byte is in the string.
    if current_length > 0 && !is_sep(unsafe { rd(path.wrapping_add(current_length - 1)) }) {
        let sep_len = PATHSEPSTR.count_bytes();
        // +1 for the NUL at the end.
        if current_length + sep_len + 1 > max_len {
            return FAIL; // No space for trailing slash.
        }
        let dst = path.wrapping_add(current_length);
        // SAFETY: `path` holds `max_len` bytes.
        unsafe { xstrlcpy(dst, PATHSEPSTR.as_ptr(), max_len - current_length) };
        current_length += sep_len;
    }

    // +1 for the NUL at the end.
    if current_length + to_append_length + 1 > max_len {
        return FAIL;
    }

    let dst = path.wrapping_add(current_length);
    // SAFETY: as above.
    unsafe { xstrlcpy(dst, to_append, max_len - current_length) };
    OK
}

/// Used by `vim_FullName` and `fix_fname` to expand a filename to its full path.
///
/// # Safety
/// `fname` must be a string, `buf` hold `len` bytes.
unsafe fn path_to_absolute(
    fname: *const c_char,
    buf: *mut c_char,
    len: usize,
    force: bool,
) -> c_int {
    // SAFETY: `buf` holds at least one byte (caller).
    unsafe { wr(buf, NUL) };

    // SAFETY: a string.
    if !force && unsafe { path_is_absolute(fname) } {
        // SAFETY: as above.
        return unsafe { append_path(buf, fname, len) };
    }

    // SAFETY: a string.
    let mut tail = unsafe { path_tail(fname) }.cast_const();
    // "dir/.." => realpath("dir/.."), because append_path() doesn't resolve "..".
    // SAFETY: a string.
    if unsafe { CStr::from_ptr(tail) } == c".." {
        tail = tail.wrapping_add(2);
    }
    // SAFETY: `tail` points into `fname`.
    let dir = unsafe { xmemdupz(fname.cast(), pdiff(tail, fname)) }.cast::<c_char>();
    // SAFETY: a string and the caller's buffer.
    let ret = unsafe { path_full_dir_name(dir, buf, len) };
    // SAFETY: allocated above.
    unsafe { xfree(dir.cast()) };
    if ret == FAIL {
        return FAIL;
    }
    // SAFETY: as above.
    unsafe { append_path(buf, tail, len) }
}

/// Check if file `fname` is a full (absolute) path.
///
/// # Safety
/// `fname` must be a NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_is_absolute(fname: *const c_char) -> bool {
    debug_assert!(!fname.is_null());
    // UNIX: This just checks if the file name starts with '/' or '~'.
    // SAFETY: a string (caller).
    let c = unsafe { rd(fname) };
    c == b'/' || c == b'~'
}

/// Builds a full path from an invocation name `argv0`, based on heuristics.
/// Uses `NameBuff` as scratch space, as C does.
///
/// # Safety
/// `argv0` must be a string, `buf` hold `bufsize` bytes (and MAXPATHL for a
/// relative `argv0`, as C assumes).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn path_guess_exepath(
    argv0: *const c_char,
    buf: *mut c_char,
    bufsize: usize,
) {
    debug_assert!(!argv0.is_null() && !buf.is_null());
    // SAFETY: a NUL-terminated name.
    let path = unsafe { os_getenv(c"PATH".as_ptr()) };

    // SAFETY: a string (caller).
    let abs = unsafe { path_is_absolute(argv0) };
    // SAFETY: as above.
    let rel = unsafe { rd(argv0) } == b'.' || unsafe { has_byte(argv0, PATHSEP) };
    if path.is_null() || abs {
        // SAFETY: `buf` holds `bufsize` bytes.
        unsafe { xstrlcpy(buf, argv0, bufsize) };
    } else if rel {
        // Relative to CWD.
        // SAFETY: `buf` holds MAXPATHL bytes here, as C assumes.
        if unsafe { os_dirname(buf, MAXPATHL) } != OK {
            // SAFETY: as above.
            unsafe { wr(buf, NUL) };
        }
        // SAFETY: `buf` holds `bufsize` bytes.
        unsafe { xstrlcat(buf, PATHSEPSTR.as_ptr(), bufsize) };
        // SAFETY: as above.
        unsafe { xstrlcat(buf, argv0, bufsize) };
    } else {
        // Search $PATH for plausible location.
        let name_buff = (&raw mut NameBuff).cast::<c_char>();
        let name_buff_size = MAXPATHL; // sizeof(NameBuff)
        let mut iter: *const c_void = null();
        loop {
            let mut dir: *const c_char = null();
            let mut dir_len = 0usize;
            // SAFETY: `path` is a string; the out-parameters are locals.
            iter = unsafe { vim_env_iter(ENV_SEPCHAR, path, iter, &mut dir, &mut dir_len) };
            if dir.is_null() || dir_len == 0 {
                break;
            }
            if dir_len < name_buff_size {
                // SAFETY: `dir_len + 1 <= sizeof(NameBuff)`; main thread only.
                unsafe { xmemcpyz(name_buff.cast(), dir.cast(), dir_len) };
                // SAFETY: as above.
                unsafe { xstrlcat(name_buff, PATHSEPSTR.as_ptr(), name_buff_size) };
                // SAFETY: as above.
                unsafe { xstrlcat(name_buff, argv0, name_buff_size) };
                // SAFETY: a string.
                if unsafe { os_can_exe(name_buff, null_mut(), false) } {
                    // SAFETY: `buf` holds `bufsize` bytes.
                    unsafe { xstrlcpy(buf, name_buff, bufsize) };
                    // `path` is not freed on this return, as in C.
                    return;
                }
            }
            if iter.is_null() {
                break;
            }
        }
        // Not found in $PATH, fall back to argv0.
        // SAFETY: `buf` holds `bufsize` bytes.
        unsafe { xstrlcpy(buf, argv0, bufsize) };
    }
    // SAFETY: allocated by os_getenv() (or NULL).
    unsafe { xfree(path.cast()) };
}
