//! Rust port of `src/nvim/os/env.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/env.rs.h (cbindgen).
//!
//! Environment variables (get/set/unset through libuv, names, iteration),
//! the home directory, `$VAR`/`~` expansion (expand_env_esc), the
//! `$VIM`/`$VIMRUNTIME` fallbacks (vim_getenv), and `~` replacement
//! (home_replace).
//!
//! Only the Linux code is here (plan Q13, `cfg(target_os = "linux")`); env.c
//! keeps the Windows/Apple code behind `#ifndef __linux__`, and still
//! includes auto/pathdef.h, which defines default_vim_dir & co.
//!
//! Statics (`homedir`, `homedir_buf`) are main-thread only, as in C.
#![cfg(target_os = "linux")]

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_sys::{
    IOSIZE, IObuff, MAXPATHL, NameBuff, VimVarIndex, after_pathsep, append_path, concat_fnames,
    default_vim_dir, default_vimruntime_dir, didset_vim, didset_vimruntime, emsg, environ,
    expand_T, get_vim_var_str, getpid, internal_error, modify_fname, nvim_testing, os_buf,
    os_dirname, os_get_userdir, os_isdir, os_realpath, p_fic, p_hf, path_cmp, path_is_absolute,
    path_tail, path_tail_with_sep, skip_expr, skipwhite, strcasecmp, strpbrk, utf_isalnum,
    utf_ptr2char, utf_ptr2len, uv_err_name, uv_os_getenv, uv_os_homedir, uv_os_setenv,
    uv_os_unsetenv, uv_strerror, vim_isfilec, vim_ispathsep, vim_strchr, vim_strsave_escaped,
    xfree, xmalloc, xmemcpyz, xmemdupz, xmemrchr, xstrdup, xstrlcat, xstrlcpy,
};

const OK: c_int = 1;
const NUL: c_char = 0;
const ENV_SEPCHAR: c_char = b':' as c_char;
const UV_ENOBUFS: c_int = nvim_sys::uv_errno_t::UV_ENOBUFS;
const UV_ENOENT: c_int = nvim_sys::uv_errno_t::UV_ENOENT;
const UV_UNKNOWN: c_int = nvim_sys::uv_errno_t::UV_UNKNOWN;
const UV_EINVAL: c_int = nvim_sys::uv_errno_t::UV_EINVAL;
/// EXPAND_BUF_LEN (cmdexpand_defs.h, anonymous enum)
const EXPAND_BUF_LEN: usize = 256;
/// RUNTIME_DIRNAME
const RUNTIME_DIRNAME: &CStr = c"runtime";
/// MAX_ENVPATHLEN: no prescribed maximum on unix.
const MAX_ENVPATHLEN: usize = c_int::MAX as usize;

/// Main-thread-only C statics.
struct MainThread<T>(UnsafeCell<T>);
// SAFETY: only touched on the main thread.
unsafe impl<T> Sync for MainThread<T> {}

/// The "real" home directory as determined by `init_homedir`.
static HOMEDIR: MainThread<*mut c_char> = MainThread(UnsafeCell::new(core::ptr::null_mut()));
static HOMEDIR_BUF: MainThread<[c_char; MAXPATHL as usize]> =
    MainThread(UnsafeCell::new([0; MAXPATHL as usize]));

fn homedir() -> *mut c_char {
    // SAFETY: main thread only.
    unsafe { HOMEDIR.0.get().read() }
}

fn set_homedir(p: *mut c_char) {
    // SAFETY: main thread only.
    unsafe { HOMEDIR.0.get().write(p) };
}

/// `sizeof(arr)` for a C global array, without dereferencing it.
const fn array_len<const N: usize>(_: *const [c_char; N]) -> usize {
    N
}

/// utf_isalnum(utf_ptr2char(p))
///
/// # Safety
/// `p` is inside a NUL-terminated string.
unsafe fn utf_isalnum_at(p: *const c_char) -> bool {
    // SAFETY: caller contract.
    let c = unsafe { utf_ptr2char(p) };
    // SAFETY: no preconditions.
    unsafe { utf_isalnum(c) }
}

/// strncmp(p, prefix, len) == 0, for a `prefix` of exactly `len` bytes.
///
/// # Safety
/// `p` has `len` readable bytes; `prefix` is NUL-terminated with length `len`.
unsafe fn prefix_at(p: *const c_char, prefix: *const c_char, len: usize) -> bool {
    // SAFETY: caller contract.
    let a = unsafe { core::slice::from_raw_parts(p.cast::<u8>(), len) };
    // SAFETY: caller contract.
    let b = unsafe { CStr::from_ptr(prefix) }.to_bytes();
    a == b
}

/// strlen
///
/// # Safety
/// `p` is NUL-terminated.
unsafe fn strlen(p: *const c_char) -> usize {
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(p) }.count_bytes()
}

/// Lossy text of a C string, for log messages.
fn lossy(p: *const c_char) -> String {
    if p.is_null() {
        return "(null)".into();
    }
    // SAFETY: callers pass NUL-terminated strings.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// `uv_err_name(r)` as text.
fn err_name(r: c_int) -> String {
    // SAFETY: libuv returns a static NUL-terminated name.
    lossy(unsafe { uv_err_name(r) })
}

/// STRICMP(a, b) == 0
///
/// # Safety
/// Both are NUL-terminated.
unsafe fn stricmp_eq(a: *const c_char, b: &CStr) -> bool {
    // SAFETY: caller contract.
    unsafe { strcasecmp(a, b.as_ptr()) == 0 }
}

/// striequal(a, b) (strings.h)
///
/// # Safety
/// Both are NULL or NUL-terminated.
unsafe fn striequal(a: *const c_char, b: *const c_char) -> bool {
    (a.is_null() && b.is_null())
        // SAFETY: caller contract.
        || (!a.is_null() && !b.is_null() && unsafe { strcasecmp(a, b) } == 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn env_init() {
    // SAFETY: a NUL-terminated name.
    let v = unsafe { os_env_exists(c"NVIM_TEST".as_ptr(), false) };
    // SAFETY: a C global, set once at startup.
    unsafe { nvim_testing = v };
}

/// Checks that `name` can be an env var name: not empty, and (Windows) valid UTF-8, which libuv
/// needs to convert it to UTF-16.
fn env_name_valid(name: *const c_char) -> bool {
    // SAFETY: callers pass NUL-terminated names.
    (unsafe { name.read() }) != NUL
}

/// Gets the length (bytes) of the env var name at `p`.
///
/// Valid characters: ASCII letters/digits/"_", Unicode letters/marks/numbers. Same on all platforms
/// (not controlled by 'isident').
///
/// Example: "aあ-b" => 4 bytes ("aあ").
///
/// # Safety
/// `p` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn env_name_len(p: *const c_char) -> usize {
    let mut s = p;
    loop {
        // SAFETY: inside the NUL-terminated string.
        let c = unsafe { s.read() } as u8;
        if c < 0x80 {
            if !c.is_ascii_alphanumeric() && c != b'_' {
                break;
            }
            s = s.wrapping_add(1);
            continue;
        }
        // SAFETY: as above.
        let len = unsafe { utf_ptr2len(s) };
        // SAFETY: as above.
        if len == 1 || !unsafe { utf_isalnum_at(s) } {
            break; // Illegal byte, or not a letter/mark/number.
        }
        s = s.wrapping_add(len as usize);
    }
    s as usize - p as usize
}

/// Like getenv(), but returns NULL if the variable is empty.
/// Result must be freed by the caller.
/// @see os_env_exists
/// @see os_getenv_noalloc
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_getenv(name: *const c_char) -> *mut c_char {
    if !env_name_valid(name) {
        return core::ptr::null_mut();
    }
    const INIT_SIZE: usize = 64;
    let mut size = INIT_SIZE;
    let mut buf = [0 as c_char; INIT_SIZE];
    // SAFETY: caller contract; a buffer of `size` bytes.
    let mut r = unsafe { uv_os_getenv(name, buf.as_mut_ptr(), &mut size) };
    let e = if r == UV_ENOBUFS {
        // SAFETY: xmalloc returns `size` bytes or exits.
        let e = unsafe { xmalloc(size) }.cast::<c_char>();
        // SAFETY: as above.
        r = unsafe { uv_os_getenv(name, e, &mut size) };
        // SAFETY: `e` holds at least one byte.
        if r != 0 || size == 0 || unsafe { e.read() } == NUL {
            // SAFETY: allocated above.
            unsafe { xfree(e.cast::<c_void>()) };
            core::ptr::null_mut()
        } else {
            e
        }
    } else if r != 0 || size == 0 || buf[0] == NUL {
        core::ptr::null_mut()
    } else {
        // NB: `size` param of uv_os_getenv() includes the NUL-terminator,
        // except when it does not include the NUL-terminator.
        // SAFETY: `size` bytes of `buf`.
        unsafe { xmemdupz(buf.as_ptr().cast::<c_void>(), size) }.cast::<c_char>()
    };
    // end:
    debug_assert!(r != UV_EINVAL);
    if r != 0 && r != UV_ENOENT && r != UV_UNKNOWN {
        nvim_sys::elog!(
            "os_getenv",
            "uv_os_getenv({}) failed: {} {}",
            lossy(name),
            r,
            err_name(r)
        );
    }
    e
}

/// Like getenv(), but stores the value in `buf` instead of allocating.
/// Value is truncated if it exceeds `bufsize`.
///
/// @return `buf` on success, NULL on failure
/// @see os_env_exists
/// @see os_getenv_noalloc
///
/// # Safety
/// `name` is NUL-terminated; `buf` has room for `bufsize` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_getenv_buf(
    name: *const c_char,
    buf: *mut c_char,
    bufsize: usize,
) -> *mut c_char {
    if !env_name_valid(name) {
        return core::ptr::null_mut();
    }

    let mut size = bufsize;
    // SAFETY: caller contract.
    let mut r = unsafe { uv_os_getenv(name, buf, &mut size) };
    if r == UV_ENOBUFS {
        // SAFETY: xmalloc returns `size` bytes or exits.
        let e = unsafe { xmalloc(size) }.cast::<c_char>();
        // SAFETY: as above.
        r = unsafe { uv_os_getenv(name, e, &mut size) };
        // SAFETY: `e` holds at least one byte.
        if r == 0 && size != 0 && unsafe { e.read() } != NUL {
            // SAFETY: caller contract; at most bufsize - 1 bytes plus NUL.
            unsafe {
                xmemcpyz(
                    buf.cast::<c_void>(),
                    e.cast::<c_void>(),
                    bufsize.min(size).wrapping_sub(1),
                )
            };
        }
        // SAFETY: allocated above.
        unsafe { xfree(e.cast::<c_void>()) };
    }
    debug_assert!(r != UV_EINVAL);

    // SAFETY: caller contract.
    if r != 0 || size == 0 || unsafe { buf.read() } == NUL {
        if r != 0 && r != UV_ENOENT && r != UV_UNKNOWN {
            nvim_sys::elog!(
                "os_getenv_buf",
                "uv_os_getenv({}) failed: {} {}",
                lossy(name),
                r,
                err_name(r)
            );
        }
        return core::ptr::null_mut();
    }
    buf
}

/// Like getenv(), but use `NameBuff` instead of allocating.
/// Value is truncated if it exceeds sizeof(NameBuff).
///
/// @return pointer to `NameBuff` on success, NULL on failure
/// @see os_env_exists
/// @see os_getenv_buf
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_getenv_noalloc(name: *const c_char) -> *mut c_char {
    let nb = (&raw mut NameBuff).cast::<c_char>();
    // SAFETY: caller contract; NameBuff has MAXPATHL bytes.
    unsafe { os_getenv_buf(name, nb, MAXPATHL as usize) }
}

/// Returns true if environment variable `name` is defined (even if empty).
/// Returns false if not found (UV_ENOENT) or other failure.
///
/// @param name the environment variable in question
/// @param nonempty Require a non-empty value. Treat empty as "does not exist".
/// @return whether the variable exists
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_env_exists(name: *const c_char, nonempty: bool) -> bool {
    if !env_name_valid(name) {
        return false;
    }
    // Use a tiny buffer because we don't care about the value: if uv_os_getenv()
    // returns UV_ENOBUFS, the env var was found.
    let mut buf = [0 as c_char; 2];
    let mut size = buf.len();
    // SAFETY: a NUL-terminated name and a buffer of `size` bytes.
    let r = unsafe { uv_os_getenv(name, buf.as_mut_ptr(), &mut size) };
    debug_assert!(r != UV_EINVAL);
    if r != 0 && r != UV_ENOENT && r != UV_ENOBUFS {
        nvim_sys::elog!(
            "os_env_exists",
            "uv_os_getenv({}) failed: {} {}",
            lossy(name),
            r,
            err_name(r)
        );
    }
    (r == 0 && (!nonempty || size > 0)) || r == UV_ENOBUFS
}

/// Sets an environment variable.
///
/// Windows (Vim-compat): Empty string (:let $FOO="") undefines the env var.
///
/// # Safety
/// `name` and `value` are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_setenv(
    name: *const c_char,
    value: *const c_char,
    overwrite: c_int,
) -> c_int {
    if !env_name_valid(name) {
        return -1;
    }
    // SAFETY: caller contract.
    if overwrite == 0 && unsafe { os_env_exists(name, false) } {
        return 0;
    }
    // SAFETY: caller contract.
    let r = unsafe { uv_os_setenv(name, value) };
    debug_assert!(r != UV_EINVAL);
    if r != 0 {
        nvim_sys::elog!(
            "os_setenv",
            "uv_os_setenv({}) failed: {} {}",
            lossy(name),
            r,
            err_name(r)
        );
    }
    if r == 0 { 0 } else { -1 }
}

/// Unset environment variable
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_unsetenv(name: *const c_char) -> c_int {
    if !env_name_valid(name) {
        return -1;
    }
    // SAFETY: caller contract.
    let r = unsafe { uv_os_unsetenv(name) };
    if r != 0 {
        nvim_sys::elog!(
            "os_unsetenv",
            "uv_os_unsetenv({}) failed: {} {}",
            lossy(name),
            r,
            err_name(r)
        );
    }
    if r == 0 { 0 } else { -1 }
}

/// Free an environment block from tv_dict_to_env.
///
/// # Safety
/// `env` is NULL or a NULL-terminated array of allocated strings, itself allocated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_free_fullenv(env: *mut *mut c_char) {
    if env.is_null() {
        return;
    }
    let mut it = env;
    // SAFETY: caller contract; NULL-terminated.
    while !unsafe { it.read() }.is_null() {
        // SAFETY: inside the array.
        let e = unsafe { it.read() };
        // SAFETY: an allocated entry.
        unsafe { xfree(e.cast::<c_void>()) };
        // SAFETY: as above (XFREE_CLEAR).
        unsafe { it.write(core::ptr::null_mut()) };
        it = it.wrapping_add(1);
    }
    // SAFETY: caller contract.
    unsafe { xfree(env.cast::<c_void>()) };
}

/// Copy value of the environment variable at `index` in the current
/// environment variables block.
/// Result must be freed by the caller.
///
/// @param index nth item in environment variables block
/// @return [allocated] environment variable's value, or NULL
#[unsafe(no_mangle)]
pub extern "C" fn os_getenvname_at_index(index: usize) -> *mut c_char {
    // SAFETY: libc's environment block; main thread only.
    let env = unsafe { environ };
    // check if index is inside the environ array
    for i in 0..=index {
        // SAFETY: NULL-terminated; we stop at the NULL.
        if unsafe { env.wrapping_add(i).read() }.is_null() {
            return core::ptr::null_mut();
        }
    }
    // SAFETY: index is inside the array.
    let s = unsafe { env.wrapping_add(index).read() };
    debug_assert!(!s.is_null());
    // SAFETY: a NUL-terminated "name=value" entry.
    let bytes = unsafe { CStr::from_ptr(s) }.to_bytes();
    let len = bytes.iter().position(|&b| b == b'=');
    debug_assert!(len.is_some_and(|l| l > 0));
    let len = len.unwrap_or(bytes.len());
    // SAFETY: `len` bytes of the entry.
    unsafe { xmemdupz(s.cast::<c_void>(), len) }.cast::<c_char>()
}

/// Get the process ID of the Nvim process.
///
/// @return the process ID.
#[unsafe(no_mangle)]
pub extern "C" fn os_get_pid() -> i64 {
    // SAFETY: no preconditions.
    i64::from(unsafe { getpid() })
}

/// Signals to the OS that Nvim is an application for "interactive work"
/// which should be prioritized similar to a GUI app. (macOS only.)
#[unsafe(no_mangle)]
pub extern "C" fn os_hint_priority() {}

/// Gets the hostname of the current machine.
///
/// @param hostname   Buffer to store the hostname.
/// @param size       Size of `hostname`.
///
/// # Safety
/// `hostname` has room for `size` (> 0) bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_get_hostname(hostname: *mut c_char, size: usize) {
    // SAFETY: all-zero is a valid utsname.
    let mut vutsname: nvim_sys::utsname = unsafe { core::mem::zeroed() };
    // SAFETY: a writable utsname.
    if unsafe { nvim_sys::uname(&mut vutsname) } < 0 {
        // SAFETY: caller contract.
        unsafe { hostname.write(NUL) };
    } else {
        // SAFETY: caller contract; a NUL-terminated node name.
        unsafe { xstrlcpy(hostname, vutsname.nodename.as_ptr(), size) };
    }
}

/// Gets the "real", resolved user home directory as determined by `init_homedir`.
#[unsafe(no_mangle)]
pub extern "C" fn os_homedir() -> *const c_char {
    let h = homedir();
    if h.is_null() {
        // SAFETY: a NUL-terminated message.
        unsafe { emsg(c"os_homedir failed: homedir not initialized".as_ptr()) };
        return core::ptr::null();
    }
    h
}

/// Sets `homedir` to the "real", resolved user home directory, as follows:
///   1. get value of $HOME
///   2. if $HOME is not set, try the following
///
/// For Unix:
///   1. try os_uv_homedir()
///   2. go to that directory
///      This also works with mounts and links.
///      Don't do this for Windows, it will change the "current dir" for a drive.
///   3. fall back to current working directory as a last resort
#[unsafe(no_mangle)]
pub extern "C" fn init_homedir() {
    // In case we are called a second time.
    // SAFETY: NULL or allocated by a previous call.
    unsafe { xfree(homedir().cast::<c_void>()) };
    set_homedir(core::ptr::null_mut());

    // SAFETY: a NUL-terminated name.
    let mut var = unsafe { os_getenv(c"HOME".as_ptr()) };
    let tofree = var;

    if var.is_null() {
        var = os_uv_homedir();
    }

    // Get the actual path.  This resolves links.
    let iobuff = (&raw mut IObuff).cast::<c_char>();
    // SAFETY: a NUL-terminated path; IObuff has IOSIZE bytes.
    if !var.is_null() && !unsafe { os_realpath(var, iobuff, IOSIZE as usize) }.is_null() {
        var = iobuff;
    }

    // Fall back to current working directory if home is not found
    let osbuf = (&raw mut os_buf).cast::<c_char>();
    // SAFETY: NUL-terminated if not NULL.
    if (var.is_null() || unsafe { var.read() } == NUL)
        // SAFETY: os_buf has sizeof(os_buf) bytes.
        && unsafe { os_dirname(osbuf, array_len(&raw const os_buf)) } == OK
    {
        var = osbuf;
    }
    if !var.is_null() {
        // SAFETY: NUL-terminated (TO_SLASH_SAVE is xstrdup on Unix).
        set_homedir(unsafe { xstrdup(var) });
    }
    // SAFETY: NULL or allocated by os_getenv.
    unsafe { xfree(tofree.cast::<c_void>()) };
}

fn os_uv_homedir() -> *mut c_char {
    let buf = HOMEDIR_BUF.0.get().cast::<c_char>();
    // SAFETY: main thread only; MAXPATHL bytes.
    unsafe { buf.write(NUL) };
    let mut homedir_size = MAXPATHL as usize;
    // http://docs.libuv.org/en/v1.x/misc.html#c.uv_os_homedir
    // SAFETY: as above.
    let ret_value = unsafe { uv_os_homedir(buf, &mut homedir_size) };
    if ret_value == 0 && homedir_size < MAXPATHL as usize {
        return buf;
    }
    // SAFETY: a libuv error code.
    let msg = lossy(unsafe { uv_strerror(ret_value) });
    nvim_sys::elog!(
        "os_uv_homedir",
        "uv_os_homedir() failed {}: {}",
        ret_value,
        msg
    );
    // SAFETY: as above.
    unsafe { buf.write(NUL) };
    core::ptr::null_mut()
}

/// Free `homedir` at exit (EXITFREE; always defined here, as free_locales).
#[unsafe(no_mangle)]
pub extern "C" fn free_homedir() {
    // SAFETY: NULL or allocated by init_homedir.
    unsafe { xfree(homedir().cast::<c_void>()) };
}

/// Call expand_env() and store the result in an allocated string.
/// This is not very memory efficient, this expects the result to be freed
/// again soon.
/// @param src String containing environment variables to expand
/// @see {expand_env}
///
/// # Safety
/// `src` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn expand_env_save(src: *mut c_char) -> *mut c_char {
    // SAFETY: caller contract.
    unsafe { expand_env_save_opt(src, false, core::ptr::null_mut()) }
}

/// Similar to expand_env_save() but when "one" is `true` handle the string as
/// one file name, i.e. only expand "~" at the start.
/// @param src String containing environment variables to expand
/// @param one Should treat as only one file name
/// @param esc_chars chars to escape in expanded vars
/// @see {expand_env}
///
/// # Safety
/// `src` is NUL-terminated; `esc_chars` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn expand_env_save_opt(
    src: *mut c_char,
    one: bool,
    esc_chars: *mut c_char,
) -> *mut c_char {
    // SAFETY: xmalloc returns MAXPATHL bytes or exits.
    let p = unsafe { xmalloc(MAXPATHL as usize) }.cast::<c_char>();
    // SAFETY: caller contract; MAXPATHL bytes.
    unsafe {
        expand_env_esc(
            src,
            p,
            MAXPATHL as c_int,
            esc_chars,
            one,
            core::ptr::null_mut(),
        )
    };
    p
}

/// Expand environment variable with path name.
/// "~/" is also expanded, using $HOME. For Unix "~user/" is expanded.
/// Skips over "\ ", "\~" and "\$" (not for Win32 though).
/// If anything fails no expansion is done and dst equals src.
///
/// @param src        Input string e.g. "$HOME/vim.hlp"
/// @param dst[out]   Where to put the result
/// @param dstlen     Maximum length of the result
///
/// # Safety
/// `src` is NUL-terminated; `dst` has room for `dstlen` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn expand_env(src: *mut c_char, dst: *mut c_char, dstlen: c_int) -> usize {
    // SAFETY: caller contract.
    unsafe {
        expand_env_esc(
            src,
            dst,
            dstlen,
            core::ptr::null_mut(),
            false,
            core::ptr::null_mut(),
        )
    }
}

/// Expand environment variable with path name and escaping.
/// @see expand_env
///
/// @param srcp       Input string e.g. "$HOME/vim.hlp"
/// @param dst[out]   Where to put the result
/// @param dstlen     Maximum length of the result
/// @param esc_chars  chars to escape in expanded vars
/// @param one        `srcp` is a single filename
/// @param prefix     Start again after this (can be NULL)
///
/// # Safety
/// `srcp` is NUL-terminated; `dst` has room for `dstlen` (> 0) bytes; `esc_chars`
/// and `prefix` are NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn expand_env_esc(
    srcp: *const c_char,
    dst: *mut c_char,
    dstlen: c_int,
    esc_chars: *mut c_char,
    one: bool,
    prefix: *mut c_char,
) -> usize {
    let mut dst = dst;
    let mut dstlen = dstlen;
    let mut at_start = true; // at start of a name
    let dst_start = dst;

    let prefix_len = if prefix.is_null() {
        0
    } else {
        // SAFETY: caller contract.
        unsafe { strlen(prefix) }
    };

    // SAFETY: caller contract.
    let mut src = unsafe { skipwhite(srcp) };
    // Reads the byte at `p + i`.
    // SAFETY: every call reads inside the NUL-terminated source (or inside `dst`
    // for the `~user`/`${VAR}` copies), as the C indexing does.
    let at = |p: *const c_char, i: usize| unsafe { p.wrapping_add(i).read() };
    dstlen -= 1; // leave one char space for "\,"
    while at(src, 0) != NUL && dstlen > 0 {
        // Skip over `=expr`.
        if at(src, 0) == b'`' as c_char && at(src, 1) == b'=' as c_char {
            let var = src;
            src = src.wrapping_add(2);
            // SAFETY: inside the NUL-terminated source; skip_expr advances `src`.
            unsafe { skip_expr(&mut src, core::ptr::null_mut()) };
            if at(src, 0) == b'`' as c_char {
                src = src.wrapping_add(1);
            }
            let len = (src as usize - var as usize).min(dstlen as usize);
            // SAFETY: caller contract; `len` <= dstlen bytes.
            unsafe { core::ptr::copy_nonoverlapping(var, dst, len) };
            dst = dst.wrapping_add(len);
            dstlen -= len as c_int;
            continue;
        }

        let mut copy_char = true;
        if at(src, 0) == b'$' as c_char || (at(src, 0) == b'~' as c_char && at_start) {
            let mut mustfree = false; // var was allocated, need to free it later
            let mut var: *mut c_char;
            let mut tail: *mut c_char;

            // The variable name is copied into dst temporarily, because it may
            // be a string in read-only memory and a NUL needs to be appended.
            if at(src, 0) != b'~' as c_char {
                // environment var
                tail = src.wrapping_add(1);
                var = dst;
                let mut c = dstlen - 1;

                // Unix has ${var-name} type environment vars
                if at(tail, 0) == b'{' as c_char {
                    tail = tail.wrapping_add(1); // ignore '{'
                    loop {
                        let go = c > 0;
                        c -= 1;
                        if !(go && at(tail, 0) != NUL && at(tail, 0) != b'}' as c_char) {
                            break;
                        }
                        // SAFETY: inside `dst` (c counts the room left).
                        unsafe { var.write(at(tail, 0)) };
                        var = var.wrapping_add(1);
                        tail = tail.wrapping_add(1);
                    }
                } else {
                    // SAFETY: NUL-terminated.
                    let len = unsafe { env_name_len(tail) }.min(c.max(0) as usize);
                    // SAFETY: `len` bytes fit in `dst`.
                    unsafe { core::ptr::copy_nonoverlapping(tail, var, len) };
                    var = var.wrapping_add(len);
                    tail = tail.wrapping_add(len);
                }

                // Verify that we have found the end of a Unix ${VAR} style variable
                if at(src, 1) == b'{' as c_char && at(tail, 0) != b'}' as c_char {
                    var = core::ptr::null_mut();
                } else {
                    if at(src, 1) == b'{' as c_char {
                        tail = tail.wrapping_add(1);
                    }
                    // SAFETY: inside `dst`.
                    unsafe { var.write(NUL) };
                    // SAFETY: the NUL-terminated name in `dst`.
                    var = unsafe { vim_getenv(dst) };
                    // Backslashes in `srcp` might just be used for escaping. Expanded env
                    // vars represent paths, so their backslashes can be safely normalized.
                    // Autocmd file patterns require this normalization. (TO_SLASH: no-op on Unix.)
                    mustfree = true;
                }
            } else if at(src, 1) == NUL // home directory
                // SAFETY: no preconditions.
                || unsafe { vim_ispathsep(c_int::from(at(src, 1) as u8)) }
                // SAFETY: a NUL-terminated set.
                || !unsafe { vim_strchr(c" ,\t\n".as_ptr(), c_int::from(at(src, 1) as u8)) }.is_null()
            {
                var = homedir();
                tail = src.wrapping_add(1);
            } else {
                // user directory
                // Copy ~user to dst[], so we can put a NUL after it.
                tail = src;
                var = dst;
                let mut c = dstlen - 1;
                loop {
                    let go = c > 0;
                    c -= 1;
                    let t = at(tail, 0);
                    if !(go
                        && t != NUL
                        // SAFETY: no preconditions.
                        && unsafe { vim_isfilec(c_int::from(t as u8)) }
                        // SAFETY: no preconditions.
                        && !unsafe { vim_ispathsep(c_int::from(t as u8)) })
                    {
                        break;
                    }
                    // SAFETY: inside `dst`.
                    unsafe { var.write(t) };
                    var = var.wrapping_add(1);
                    tail = tail.wrapping_add(1);
                }
                // SAFETY: inside `dst`.
                unsafe { var.write(NUL) };
                // SAFETY: `dst` holds "~user", NUL-terminated.
                var = if unsafe { dst.read() } == NUL {
                    core::ptr::null_mut()
                } else {
                    // SAFETY: as above.
                    unsafe { os_get_userdir(dst.wrapping_add(1)) }
                };
                mustfree = true;
            }

            // If "var" contains any character from "esc_chars", escape it
            // with a backslash.  The historical use is escaping spaces so
            // that ":e ~/tt" works when $HOME contains a space.
            if !esc_chars.is_null()
                && !var.is_null()
                // SAFETY: NUL-terminated strings.
                && !unsafe { strpbrk(var, esc_chars) }.is_null()
            {
                // SAFETY: as above.
                let p = unsafe { vim_strsave_escaped(var, esc_chars) };

                if mustfree {
                    // SAFETY: allocated above.
                    unsafe { xfree(var.cast::<c_void>()) };
                }
                var = p;
                mustfree = true;
            }

            // SAFETY: NUL-terminated if not NULL.
            if !var.is_null() && unsafe { var.read() } != NUL {
                // SAFETY: as above.
                let c = unsafe { strlen(var) } as c_int;
                // SAFETY: NUL-terminated.
                if (c as usize) + unsafe { strlen(tail) } + 1 < dstlen as u32 as usize {
                    // SAFETY: `c` + 1 bytes fit in `dst` (checked above).
                    unsafe { core::ptr::copy_nonoverlapping(var, dst, c as usize + 1) };
                    dstlen -= c;
                    // if var[] ends in a path separator and tail[] starts
                    // with it, skip a character
                    // SAFETY: inside `dst`; NUL-terminated `tail`.
                    if unsafe { after_pathsep(dst, dst.wrapping_add(c as usize)) } != 0
                        // SAFETY: no preconditions.
                        && unsafe { vim_ispathsep(c_int::from(at(tail, 0) as u8)) }
                    {
                        tail = tail.wrapping_add(1);
                    }
                    dst = dst.wrapping_add(c as usize);
                    src = tail;
                    copy_char = false;
                }
            }
            if mustfree {
                // SAFETY: NULL or allocated above.
                unsafe { xfree(var.cast::<c_void>()) };
            }
        }

        if copy_char {
            // copy at least one char
            // Recognize the start of a new name, for '~'.
            // Don't do this when "one" is true, to avoid expanding "~" in
            // ":edit foo ~ foo".
            at_start = false;
            if at(src, 0) == b'\\' as c_char && at(src, 1) != NUL {
                // SAFETY: inside `dst`.
                unsafe { dst.write(at(src, 0)) };
                dst = dst.wrapping_add(1);
                src = src.wrapping_add(1);
                dstlen -= 1;
            } else if (at(src, 0) == b' ' as c_char || at(src, 0) == b',' as c_char) && !one {
                at_start = true;
            }
            if dstlen > 0 {
                // SAFETY: inside `dst`.
                unsafe { dst.write(at(src, 0)) };
                dst = dst.wrapping_add(1);
                src = src.wrapping_add(1);
                dstlen -= 1;

                if !prefix.is_null()
                    && src.wrapping_sub(prefix_len) >= srcp.cast_mut()
                    // SAFETY: `prefix_len` bytes before `src` are inside the source.
                    && unsafe { prefix_at(src.wrapping_sub(prefix_len), prefix, prefix_len) }
                {
                    at_start = true;
                }
            }
        }
    }
    // SAFETY: inside `dst` (one byte was kept for it).
    unsafe { dst.write(NUL) };

    dst as usize - dst_start as usize
}

/// Check if the directory "vimdir/runtime" exists.
/// Return NULL if not, return its name in allocated memory otherwise.
/// @param vimdir directory to test
fn vim_runtime_dir(vimdir: *const c_char) -> *mut c_char {
    // SAFETY: NULL or NUL-terminated.
    if vimdir.is_null() || unsafe { vimdir.read() } == NUL {
        return core::ptr::null_mut();
    }
    // SAFETY: NUL-terminated.
    let vimdir_len = unsafe { strlen(vimdir) };
    let a = nvim_sys::String {
        data: vimdir.cast_mut(),
        size: vimdir_len,
    };
    let b = nvim_sys::String {
        data: RUNTIME_DIRNAME.as_ptr().cast_mut(),
        size: RUNTIME_DIRNAME.count_bytes(),
    };
    // SAFETY: two strings with their sizes; returns an allocated string.
    let p = unsafe { concat_fnames(a, b, true) };
    // SAFETY: NUL-terminated.
    if unsafe { os_isdir(p.data) } {
        return p.data;
    }
    // SAFETY: allocated by concat_fnames.
    unsafe { xfree(p.data.cast::<c_void>()) };
    core::ptr::null_mut()
}

/// If `dirname + "/"` precedes `pend` in the path, return the pointer to
/// `dirname + "/" + pend`.  Otherwise return `pend`.
///
/// Examples (path = /usr/local/share/nvim/runtime/doc/help.txt):
///
///   pend    = help.txt
///   dirname = doc
///   -> doc/help.txt
///
///   pend    = doc/help.txt
///   dirname = runtime
///   -> runtime/doc/help.txt
///
///   pend    = runtime/doc/help.txt
///   dirname = vim74
///   -> runtime/doc/help.txt
///
/// @param path    Path to a file
/// @param pend    A suffix of the path
/// @param dirname The immediate path fragment before the pend
/// @return The new pend including dirname or just pend
///
/// # Safety
/// `pend` is inside the NUL-terminated `path`.
unsafe fn remove_tail(path: *mut c_char, pend: *mut c_char, dirname: &CStr) -> *mut c_char {
    let len = dirname.count_bytes();
    let new_tail = pend.wrapping_sub(len + 1);
    // SAFETY: an option value, main thread only.
    let fic = unsafe { p_fic } != 0;

    if new_tail >= path
        // SAFETY: `len` bytes from new_tail are inside `path`.
        && unsafe { path_cmp(fic, new_tail, dirname.as_ptr(), len) } == 0
        // SAFETY: inside `path`.
        && (new_tail == path || unsafe { after_pathsep(path, new_tail) } != 0)
    {
        return new_tail;
    }
    pend
}

/// Iterates $PATH-like delimited list `val`.
///
/// @note Environment variables must not be modified during iteration.
///
/// @param[in]   delim Delimiter character.
/// @param[in]   val   Value of the environment variable to iterate over.
/// @param[in]   iter  Pointer used for iteration. Must be NULL on first
///                    iteration.
/// @param[out]  dir   Location where pointer to the start of the current
///                    directory name should be saved. May be set to NULL.
/// @param[out]  len   Location where current directory length should be saved.
///
/// @return Next iter argument value or NULL when iteration should stop.
///
/// # Safety
/// `val` is NUL-terminated; `iter` is NULL or a previous result; `dir` and
/// `len` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_env_iter(
    delim: c_char,
    val: *const c_char,
    iter: *const c_void,
    dir: *mut *const c_char,
    len: *mut usize,
) -> *const c_void {
    let varval = if iter.is_null() {
        val
    } else {
        iter.cast::<c_char>()
    };
    // SAFETY: caller contract.
    unsafe { dir.write(varval) };
    // SAFETY: NUL-terminated.
    let bytes = unsafe { CStr::from_ptr(varval) }.to_bytes();
    match bytes.iter().position(|&b| b as c_char == delim) {
        None => {
            // SAFETY: caller contract.
            unsafe { len.write(bytes.len()) };
            core::ptr::null()
        }
        Some(n) => {
            // SAFETY: caller contract.
            unsafe { len.write(n) };
            varval.wrapping_add(n + 1).cast::<c_void>()
        }
    }
}

/// Iterates $PATH-like delimited list `val` in reverse order.
///
/// @note Environment variables must not be modified during iteration.
///
/// @param[in]   delim Delimiter character.
/// @param[in]   val   Value of the environment variable to iterate over.
/// @param[in]   iter  Pointer used for iteration. Must be NULL on first
///                    iteration.
/// @param[out]  dir   Location where pointer to the start of the current
///                    directory name should be saved. May be set to NULL.
/// @param[out]  len   Location where current directory length should be saved.
///
/// @return Next iter argument value or NULL when iteration should stop.
///
/// # Safety
/// As vim_env_iter.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_env_iter_rev(
    delim: c_char,
    val: *const c_char,
    iter: *const c_void,
    dir: *mut *const c_char,
    len: *mut usize,
) -> *const c_void {
    let varend = if iter.is_null() {
        // SAFETY: caller contract.
        val.wrapping_add(unsafe { strlen(val) }).wrapping_sub(1)
    } else {
        iter.cast::<c_char>()
    };
    let varlen = (varend as usize).wrapping_sub(val as usize).wrapping_add(1);
    // SAFETY: `varlen` bytes of `val`.
    let colon = unsafe { xmemrchr(val.cast::<c_void>(), delim as u8, varlen) }.cast::<c_char>();
    if colon.is_null() {
        // SAFETY: caller contract.
        unsafe { len.write(varlen) };
        // SAFETY: caller contract.
        unsafe { dir.write(val) };
        return core::ptr::null();
    }
    // SAFETY: caller contract.
    unsafe { dir.write(colon.wrapping_add(1)) };
    // SAFETY: caller contract.
    unsafe { len.write(varend as usize - colon as usize) };
    colon.wrapping_sub(1).cast::<c_void>()
}

/// @param[out] exe_name should be at least MAXPATHL in size
///
/// # Safety
/// `exe_name` has room for MAXPATHL bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_get_prefix_from_exepath(exe_name: *mut c_char) {
    // TODO(bfredl): param could have been written as "char exe_name[MAXPATHL]"
    // but c_grammar.lua does not recognize it (yet).
    // SAFETY: a v: variable index.
    let progpath = unsafe { get_vim_var_str(VimVarIndex::VV_PROGPATH) };
    // SAFETY: caller contract; MAXPATHL bytes.
    unsafe { xstrlcpy(exe_name, progpath, MAXPATHL as usize) };
    // SAFETY: NUL-terminated.
    let path_end = unsafe { path_tail_with_sep(exe_name) };
    // SAFETY: inside `exe_name`.
    unsafe { path_end.write(NUL) }; // remove the trailing "nvim.exe"
    // SAFETY: NUL-terminated.
    let path_end = unsafe { path_tail(exe_name) };
    // SAFETY: inside `exe_name`.
    unsafe { path_end.write(NUL) }; // remove the trailing "bin/"
}

/// Vim getenv() wrapper with special handling of $HOME, $VIM, $VIMRUNTIME,
/// allowing the user to override the Nvim runtime directory at runtime.
/// Result must be freed by the caller.
///
/// @param name Environment variable to expand
/// @return [allocated] Expanded environment variable, or NULL
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_getenv(name: *const c_char) -> *mut c_char {
    // init_path() should have been called before now.
    // SAFETY: a v: variable index.
    let progpath = unsafe { get_vim_var_str(VimVarIndex::VV_PROGPATH) };
    // SAFETY: a NUL-terminated value.
    debug_assert!(unsafe { progpath.read() } != NUL);

    // SAFETY: caller contract.
    let mut kos_env_path = unsafe { os_getenv(name) };
    if !kos_env_path.is_null() {
        return kos_env_path;
    }

    // SAFETY: caller contract.
    let name_s = unsafe { CStr::from_ptr(name) };
    let vimruntime = name_s == c"VIMRUNTIME";
    if !vimruntime && name_s != c"VIM" {
        return core::ptr::null_mut();
    }

    // SAFETY: C globals from auto/pathdef.h, set at build time.
    let (dflt_vim_dir, dflt_rt_dir) = (unsafe { default_vim_dir }, unsafe {
        default_vimruntime_dir
    });

    // When expanding $VIMRUNTIME fails, try using $VIM/vim<version> or $VIM.
    // Don't do this when default_vimruntime_dir is non-empty.
    let mut vim_path: *mut c_char = core::ptr::null_mut();
    // SAFETY: NUL-terminated.
    if vimruntime && unsafe { dflt_rt_dir.read() } == NUL {
        // SAFETY: a NUL-terminated name.
        kos_env_path = unsafe { os_getenv(c"VIM".as_ptr()) }; // kos_env_path was NULL.
        if !kos_env_path.is_null() {
            vim_path = vim_runtime_dir(kos_env_path);
            if vim_path.is_null() {
                vim_path = kos_env_path;
            } else {
                // SAFETY: allocated by os_getenv.
                unsafe { xfree(kos_env_path.cast::<c_void>()) };
            }
        }
    }

    // When expanding $VIM or $VIMRUNTIME fails, try using:
    // - the directory name from 'helpfile' (unless it contains '$')
    // - the executable name from argv[0]
    if vim_path.is_null() {
        // SAFETY: an option value, main thread only.
        let hf = unsafe { p_hf };
        // SAFETY: NUL-terminated option value.
        if !hf.is_null() && unsafe { vim_strchr(hf, c_int::from(b'$')) }.is_null() {
            vim_path = hf;
        }

        let mut exe_name = [0 as c_char; MAXPATHL as usize];
        // Find runtime path relative to the nvim binary: ../share/nvim/runtime
        if vim_path.is_null() {
            // SAFETY: MAXPATHL bytes.
            unsafe { vim_get_prefix_from_exepath(exe_name.as_mut_ptr()) };
            // SAFETY: MAXPATHL bytes; NUL-terminated.
            if unsafe {
                append_path(
                    exe_name.as_mut_ptr(),
                    c"share/nvim/runtime/".as_ptr(),
                    MAXPATHL as usize,
                )
            } == OK
            {
                vim_path = exe_name.as_mut_ptr();
            }
        }

        if !vim_path.is_null() {
            // remove the file name
            // SAFETY: NUL-terminated.
            let mut vim_path_end = unsafe { path_tail(vim_path) };

            // remove "doc/" from 'helpfile', if present
            if vim_path == hf {
                // SAFETY: the tail is inside the path.
                vim_path_end = unsafe { remove_tail(vim_path, vim_path_end, c"doc") };
            }

            // for $VIM, remove "runtime/", if present
            if !vimruntime {
                // SAFETY: as above.
                vim_path_end = unsafe { remove_tail(vim_path, vim_path_end, RUNTIME_DIRNAME) };
            }

            // remove trailing path separator
            // SAFETY: inside the path.
            if vim_path_end > vim_path && unsafe { after_pathsep(vim_path, vim_path_end) } != 0 {
                vim_path_end = vim_path_end.wrapping_sub(1);
            }

            // check that the result is a directory name
            debug_assert!(vim_path_end >= vim_path);
            // SAFETY: the bytes before the end.
            vim_path = unsafe {
                xmemdupz(
                    vim_path.cast::<c_void>(),
                    vim_path_end as usize - vim_path as usize,
                )
            }
            .cast::<c_char>();

            // SAFETY: NUL-terminated.
            if !unsafe { os_isdir(vim_path) } {
                // SAFETY: allocated above.
                unsafe { xfree(vim_path.cast::<c_void>()) };
                vim_path = core::ptr::null_mut();
            }
        }
        debug_assert!(vim_path != exe_name.as_mut_ptr());
    }

    // When there is a pathdef.c file we can use default_vim_dir and
    // default_vimruntime_dir
    if vim_path.is_null() {
        // Only use default_vimruntime_dir when it is not empty
        // SAFETY: NUL-terminated.
        if vimruntime && unsafe { dflt_rt_dir.read() } != NUL {
            // SAFETY: as above.
            vim_path = unsafe { xstrdup(dflt_rt_dir) };
        // SAFETY: as above.
        } else if unsafe { dflt_vim_dir.read() } != NUL && vimruntime {
            vim_path = vim_runtime_dir(dflt_vim_dir);
            if vim_path.is_null() {
                // SAFETY: as above.
                vim_path = unsafe { xstrdup(dflt_vim_dir) };
            }
        }
    }

    // Set the environment variable, so that the new value can be found fast
    // next time, and others can also use it (e.g. Perl).
    if !vim_path.is_null() {
        if vimruntime {
            // SAFETY: NUL-terminated name and value.
            unsafe { os_setenv(c"VIMRUNTIME".as_ptr(), vim_path, 1) };
            // SAFETY: a C global, main thread only.
            unsafe { didset_vimruntime = true };
        } else {
            // SAFETY: as above.
            unsafe { os_setenv(c"VIM".as_ptr(), vim_path, 1) };
            // SAFETY: as above.
            unsafe { didset_vim = true };
        }
    }
    vim_path
}

/// `buf->b_help`
///
/// # Safety
/// `buf` is a valid buffer.
unsafe fn buf_is_help(buf: *const nvim_sys::buf_T) -> bool {
    let off = nvim_sys::nvim_field_offsets::NVIM_BUF_B_HELP_OFFSET as usize;
    // SAFETY: caller contract; the offset of b_help, computed by the C compiler.
    unsafe { buf.cast::<u8>().wrapping_add(off).cast::<bool>().read() }
}

/// Replace home directory by "~" in each space or comma separated file name in
/// 'src'.
///
/// Replace home directory with tilde in each file name
///
/// If anything fails (except when out of space) dst equals src.
///
/// @param[in]  buf  When not NULL, uses this buffer to check whether it is
///                  a help file. If it is then path to file is removed
///                  completely, `one` is ignored and assumed to be true.
/// @param[in]  src  Input file names. Assumed to be a space/comma separated
///                  list unless `one` is true.
/// @param[out]  dst  Where to put the result.
/// @param[in]  dstlen  Destination length.
/// @param[in]  one  If true, assumes source is a single file name and not
///                  a list of them.
///
/// @return length of the string put into dst, does not include NUL byte.
///
/// # Safety
/// `buf` is NULL or valid; `src` is NULL or NUL-terminated; `dst` has room
/// for `dstlen` (> 0) bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn home_replace(
    buf: *const nvim_sys::buf_T,
    src: *const c_char,
    dst: *mut c_char,
    dstlen: usize,
    one: bool,
) -> usize {
    let mut dstlen = dstlen;
    let mut dirlen = 0;
    let mut envlen = 0;

    if src.is_null() {
        // SAFETY: caller contract.
        unsafe { dst.write(NUL) };
        return 0;
    }

    // SAFETY: caller contract.
    if !buf.is_null() && unsafe { buf_is_help(buf) } {
        // SAFETY: caller contract.
        let tail = unsafe { path_tail(src) };
        // SAFETY: caller contract.
        let dlen = unsafe { xstrlcpy(dst, tail, dstlen) };
        return dlen.min(dstlen - 1);
    }

    // We check both the value of the $HOME environment variable and the
    // "real" home directory.
    let home = homedir();
    if !home.is_null() {
        // SAFETY: NUL-terminated.
        dirlen = unsafe { strlen(home) };
    }

    // SAFETY: a NUL-terminated name.
    let homedir_env = unsafe { os_getenv(c"HOME".as_ptr()) };
    let mut homedir_env_mod = homedir_env;
    let mut must_free = false;

    // SAFETY: NUL-terminated if not NULL.
    if !homedir_env_mod.is_null() && unsafe { homedir_env_mod.read() } == b'~' as c_char {
        must_free = true;
        let mut usedlen: usize = 0;
        // SAFETY: NUL-terminated.
        let mut flen = unsafe { strlen(homedir_env_mod) };
        let mut fbuf: *mut c_char = core::ptr::null_mut();
        // SAFETY: a modifier string and writable out-params.
        unsafe {
            modify_fname(
                c":p".as_ptr().cast_mut(),
                false,
                &mut usedlen,
                &mut homedir_env_mod,
                &mut fbuf,
                &mut flen,
                false,
            )
        };
        // SAFETY: modify_fname returns a NUL-terminated (allocated) name.
        flen = unsafe { strlen(homedir_env_mod) };
        debug_assert!(homedir_env_mod != homedir_env);
        let last = homedir_env_mod.wrapping_add(flen.wrapping_sub(1));
        // SAFETY: the last byte of the name.
        let lastc = unsafe { last.read() };
        // SAFETY: no preconditions.
        if unsafe { vim_ispathsep(c_int::from(lastc as u8)) } {
            // Remove the trailing / that is added to a directory.
            // SAFETY: as above.
            unsafe { last.write(NUL) };
        }
    }

    if !homedir_env_mod.is_null() {
        // SAFETY: NUL-terminated.
        envlen = unsafe { strlen(homedir_env_mod) };
    }

    let mut src = src;
    if !one {
        // SAFETY: NUL-terminated.
        src = unsafe { skipwhite(src) };
    }
    // Reads the byte at `p + i`.
    // SAFETY: every call reads inside the NUL-terminated source, as the C does.
    let at = |p: *const c_char, i: usize| unsafe { p.wrapping_add(i).read() };
    let mut dst_p = dst;
    while at(src, 0) != NUL && dstlen > 0 {
        // Here we are at the beginning of a file name.
        // First, check to see if the beginning of the file name matches
        // $HOME or the "real" home directory. Check that there is a '/'
        // after the match (so that if e.g. the file is "/home/pieter/bla",
        // and the home directory is "/home/piet", the file does not end up
        // as "~er/bla" (which would seem to indicate the file "bla" in user
        // er's home directory)).
        let mut p = home;
        let mut len = dirlen;
        // SAFETY: an option value, main thread only.
        let fic = unsafe { p_fic } != 0;
        loop {
            if len != 0
                // SAFETY: NUL-terminated strings.
                && unsafe { path_cmp(fic, src, p, len) } == 0
                // SAFETY: path_cmp matched `len` bytes, so src[len] is in bounds.
                && (unsafe { vim_ispathsep(c_int::from(at(src, len) as u8)) }
                    || (!one && (at(src, len) == b',' as c_char || at(src, len) == b' ' as c_char))
                    || at(src, len) == NUL)
            {
                src = src.wrapping_add(len);
                dstlen -= 1;
                if dstlen > 0 {
                    // SAFETY: inside `dst`.
                    unsafe { dst_p.write(b'~' as c_char) };
                    dst_p = dst_p.wrapping_add(1);
                }

                // Do not add directory separator into dst, because dst is
                // expected to just return the directory name without the
                // directory separator '/'.
                break;
            }
            if p == homedir_env_mod {
                break;
            }
            p = homedir_env_mod;
            len = envlen;
        }

        if dstlen == 0 {
            break; // Avoid overflowing below.
        }
        // if (!one) skip to separator: space or comma.
        while at(src, 0) != NUL
            && (one || (at(src, 0) != b',' as c_char && at(src, 0) != b' ' as c_char))
        {
            dstlen -= 1;
            if dstlen == 0 {
                break;
            }
            // SAFETY: inside `dst`.
            unsafe { dst_p.write(at(src, 0)) };
            dst_p = dst_p.wrapping_add(1);
            src = src.wrapping_add(1);
        }
        if dstlen == 0 {
            break; // Avoid overflowing below.
        }
        // Skip separator.
        while at(src, 0) == b' ' as c_char || at(src, 0) == b',' as c_char {
            dstlen -= 1;
            if dstlen == 0 {
                break;
            }
            // SAFETY: inside `dst`.
            unsafe { dst_p.write(at(src, 0)) };
            dst_p = dst_p.wrapping_add(1);
            src = src.wrapping_add(1);
        }
    }
    // If (dstlen == 0) out of space, what to do???

    // SAFETY: inside `dst`.
    unsafe { dst_p.write(NUL) };

    // SAFETY: NULL or allocated by os_getenv.
    unsafe { xfree(homedir_env.cast::<c_void>()) };

    if must_free {
        // SAFETY: allocated by modify_fname.
        unsafe { xfree(homedir_env_mod.cast::<c_void>()) };
    }
    dst_p as usize - dst as usize
}

/// Like home_replace, store the replaced string in allocated memory.
/// @param buf When not NULL, check for help files
/// @param src Input file name
///
/// # Safety
/// As home_replace.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn home_replace_save(
    buf: *mut nvim_sys::buf_T,
    src: *const c_char,
) -> *mut c_char {
    let mut len = 3; // space for "~/" and trailing NUL
    if !src.is_null() {
        // just in case
        // SAFETY: caller contract.
        len += unsafe { strlen(src) };
    }
    // SAFETY: xmalloc returns `len` bytes or exits.
    let dst = unsafe { xmalloc(len) }.cast::<c_char>();
    // SAFETY: caller contract; `len` bytes.
    unsafe { home_replace(buf, src, dst, len, true) };
    dst
}

/// Function given to ExpandGeneric() to obtain an environment variable name.
///
/// # Safety
/// `xp` is a valid expand_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_env_name(xp: *mut expand_T, idx: c_int) -> *mut c_char {
    debug_assert!(idx >= 0);
    let envname = os_getenvname_at_index(idx as usize);
    if !envname.is_null() {
        let off = nvim_sys::nvim_expand_offsets::NVIM_EXPAND_XP_BUF_OFFSET as usize;
        let xp_buf = xp.cast::<u8>().wrapping_add(off).cast::<c_char>();
        // SAFETY: caller contract; xp_buf has EXPAND_BUF_LEN bytes.
        unsafe { xstrlcpy(xp_buf, envname, EXPAND_BUF_LEN) };
        // SAFETY: allocated above.
        unsafe { xfree(envname.cast::<c_void>()) };
        return xp_buf;
    }
    core::ptr::null_mut()
}

/// Appends the head of `fname` to $PATH (if not already there) and sets it in the environment.
///
/// @param fname  Full path whose parent directory will be appended to $PATH.
///
/// @return true if `path` was appended-to
///
/// # Safety
/// `fname` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_setenv_append_path(fname: *const c_char) -> bool {
    // SAFETY: caller contract.
    if !unsafe { path_is_absolute(fname) } {
        // SAFETY: a NUL-terminated message.
        unsafe { internal_error(c"os_setenv_append_path()".as_ptr()) };
        return false;
    }
    // SAFETY: caller contract.
    let tail = unsafe { path_tail_with_sep(fname.cast_mut()) };
    let dirlen = tail as usize - fname as usize;
    let osbuf = (&raw mut os_buf).cast::<c_char>();
    let osbuf_len = array_len(&raw const os_buf);
    debug_assert!(tail >= fname.cast_mut() && dirlen + 1 < osbuf_len);
    // SAFETY: `dirlen` + 1 bytes fit in os_buf.
    unsafe { xmemcpyz(osbuf.cast::<c_void>(), fname.cast::<c_void>(), dirlen) };
    // SAFETY: a NUL-terminated name.
    let path = unsafe { os_getenv(c"PATH".as_ptr()) };
    let pathlen = if path.is_null() {
        0
    } else {
        // SAFETY: NUL-terminated.
        unsafe { strlen(path) }
    };
    let newlen = pathlen + dirlen + 2;

    // Already in $PATH? E.g. inherited from TUI client, or from the Nvim that ran `:restart`. #22572
    let ic = false;
    let mut found = false;
    let namebuff = (&raw mut NameBuff).cast::<c_char>();
    let mut iter: *const c_void = core::ptr::null();
    while !path.is_null() && !found {
        let mut dir: *const c_char = core::ptr::null();
        let mut dir_len: usize = 0;
        // SAFETY: NUL-terminated $PATH value; writable out-params.
        iter = unsafe { vim_env_iter(ENV_SEPCHAR, path, iter, &mut dir, &mut dir_len) };
        if dir_len < MAXPATHL as usize {
            // SAFETY: `dir_len` + 1 bytes fit in NameBuff.
            unsafe { xmemcpyz(namebuff.cast::<c_void>(), dir.cast::<c_void>(), dir_len) };
            // SAFETY: NUL-terminated strings.
            found = unsafe { path_cmp(ic, namebuff, osbuf, MAXPATHL as usize) } == 0;
        }
        if iter.is_null() {
            break;
        }
    }

    let mut retval = false;
    if !found && newlen < MAX_ENVPATHLEN {
        // SAFETY: xmalloc returns `newlen` bytes or exits.
        let temp = unsafe { xmalloc(newlen) }.cast::<c_char>();
        if pathlen == 0 {
            // SAFETY: at least one byte.
            unsafe { temp.write(NUL) };
        } else {
            // SAFETY: `newlen` bytes; NUL-terminated $PATH.
            unsafe { xstrlcpy(temp, path, newlen) };
            // SAFETY: the last byte of $PATH.
            if ENV_SEPCHAR != unsafe { path.wrapping_add(pathlen - 1).read() } {
                // SAFETY: as above.
                unsafe { xstrlcat(temp, c":".as_ptr(), newlen) };
            }
        }
        // SAFETY: as above.
        unsafe { xstrlcat(temp, osbuf, newlen) };
        // SAFETY: NUL-terminated name and value.
        unsafe { os_setenv(c"PATH".as_ptr(), temp, 1) };
        // SAFETY: allocated above.
        unsafe { xfree(temp.cast::<c_void>()) };
        retval = true;
    }
    // SAFETY: NULL or allocated by os_getenv.
    unsafe { xfree(path.cast::<c_void>()) };
    retval
}

/// Returns true if `sh` looks like it resolves to "cmd.exe".
///
/// # Safety
/// `sh` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_shell_is_cmdexe(sh: *const c_char) -> bool {
    // SAFETY: caller contract.
    if unsafe { sh.read() } == NUL {
        return false;
    }
    // SAFETY: caller contract.
    if unsafe { stricmp_eq(sh, c"$COMSPEC") } {
        // SAFETY: a NUL-terminated name.
        let comspec = unsafe { os_getenv_noalloc(c"COMSPEC".as_ptr()) };
        // SAFETY: path_tail(NULL) is "".
        let tail = unsafe { path_tail(comspec) };
        // SAFETY: NUL-terminated strings.
        return unsafe { striequal(c"cmd.exe".as_ptr(), tail) };
    }
    // SAFETY: caller contract.
    if unsafe { stricmp_eq(sh, c"cmd.exe") } || unsafe { stricmp_eq(sh, c"cmd") } {
        return true;
    }
    // SAFETY: caller contract.
    let tail = unsafe { path_tail(sh) };
    // SAFETY: NUL-terminated strings.
    unsafe { striequal(c"cmd.exe".as_ptr(), tail) }
}

/// Removes environment variable "name" and take care of side effects.
///
/// # Safety
/// `var` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_unsetenv_ext(var: *const c_char) {
    // SAFETY: caller contract.
    unsafe { os_unsetenv(var) };

    // "homedir" is not cleared, keep using the old value until $HOME is set.
    // SAFETY: caller contract.
    if unsafe { stricmp_eq(var, c"VIM") } {
        // SAFETY: a C global, main thread only.
        unsafe { didset_vim = false };
    // SAFETY: caller contract.
    } else if unsafe { stricmp_eq(var, c"VIMRUNTIME") } {
        // SAFETY: as above.
        unsafe { didset_vimruntime = false };
    }
}

/// Set environment variable "name" and take care of side effects.
///
/// # Safety
/// `name` and `val` are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_setenv_ext(name: *const c_char, val: *const c_char) {
    // SAFETY: caller contract.
    unsafe { os_setenv(name, val, 1) };
    // SAFETY: C globals, main thread only; caller contract.
    let (dv, dvr) = (unsafe { didset_vim }, unsafe { didset_vimruntime });
    // SAFETY: caller contract.
    if unsafe { stricmp_eq(name, c"HOME") } {
        init_homedir();
    // SAFETY: caller contract.
    } else if dv && unsafe { stricmp_eq(name, c"VIM") } {
        // SAFETY: as above.
        unsafe { didset_vim = false };
    // SAFETY: caller contract.
    } else if dvr && unsafe { stricmp_eq(name, c"VIMRUNTIME") } {
        // SAFETY: as above.
        unsafe { didset_vimruntime = false };
    }
}
