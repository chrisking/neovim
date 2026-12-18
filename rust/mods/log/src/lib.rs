//! Rust port of `src/nvim/log.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/log.rs.h (cbindgen).
//!
//! The log file: choosing its path ($NVIM_LOG_FILE, then
//! $XDG_STATE_HOME/nvim/logs/nvim.log, then ./nvim.log, then stderr), the
//! recursive log mutex, opening the file, and the callstack dump.
//!
//! Per plan Q1 the C-variadic `logmsg` and its formatting core
//! (`do_log_to_file`, `v_do_log_to_file`, with the instance name) stay in C,
//! in src/nvim/log_shim.c (a C boundary, like lua/base64). `did_log_init`
//! moved there too, as a global that `log_init` sets: logmsg reads it.
//!
//! The statics are shared between threads: `logmsg` runs on any thread. The
//! log path is written only by `log_init` (main thread, at startup, before
//! other threads log) and read under the log mutex afterwards.

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_mod_os_stdpaths::{get_xdg_home, stdpaths_user_state_subpath};
use nvim_sys::{
    FILE, LOGLVL_DBG, LOGLVL_ERR, MAXPATHL, XDGVarType, concat_fnames_realloc, did_log_init,
    do_log_to_file, expand_env, fclose, fopen, os_isdir, os_mkdir_recurse, os_setenv, stderr,
    stdout, uv_loop_t, uv_mutex_init_recursive, uv_mutex_lock, uv_mutex_t, uv_mutex_unlock,
    uv_print_all_handles, uv_strerror, xfree, xstrlcpy,
};

const PATH_SIZE: usize = MAXPATHL as usize + 1;

/// A C static shared under the log mutex (see the module docs).
struct Shared<T>(UnsafeCell<T>);
// SAFETY: every access is serialized as the module docs describe.
unsafe impl<T> Sync for Shared<T> {}

/// Cached location of the expanded log file path decided by log_path_init().
static LOG_FILE_PATH: Shared<[c_char; PATH_SIZE]> = Shared(UnsafeCell::new([0; PATH_SIZE]));

// SAFETY: all-zero is the state of C's (uninitialized, zero) static mutex;
// log_init initializes it before use.
static MUTEX: Shared<uv_mutex_t> = Shared(UnsafeCell::new(unsafe {
    core::mem::MaybeUninit::zeroed().assume_init()
}));

fn log_file_path() -> *mut c_char {
    LOG_FILE_PATH.0.get().cast::<c_char>()
}

/// `errno`, set or read.
fn errno_ptr() -> *mut c_int {
    // SAFETY: no preconditions; the thread's errno.
    unsafe { nvim_sys::__errno_location() }
}

/// `stderr`/`stdout` (glibc's FILE pointers).
fn std_streams() -> (*mut FILE, *mut FILE) {
    // SAFETY: libc's stream pointer, set before main.
    let err = unsafe { stderr };
    // SAFETY: as above.
    let out = unsafe { stdout };
    (err, out)
}

fn log_try_create(fname: *const c_char) -> bool {
    // SAFETY: NULL or a NUL-terminated string.
    if fname.is_null() || unsafe { fname.read() } == 0 {
        return false;
    }
    // SAFETY: a path and a mode string.
    let log_file = unsafe { fopen(fname, c"a".as_ptr()) };
    if log_file.is_null() {
        return false;
    }
    // SAFETY: the stream just opened.
    unsafe { fclose(log_file) };
    true
}

/// Initializes the log file path and sets $NVIM_LOG_FILE if empty.
///
/// Tries $NVIM_LOG_FILE, or falls back to $XDG_STATE_HOME/nvim/logs/nvim.log.
/// Failed initialization indicates either a bug in expand_env() or both
/// $NVIM_LOG_FILE and $HOME environment variables are undefined.
fn log_path_init() {
    let path = log_file_path();
    let size = PATH_SIZE;
    // SAFETY: a writable buffer of `size` bytes (expand_env writes at most size - 1).
    unsafe {
        expand_env(
            c"$NVIM_LOG_FILE".as_ptr().cast_mut(),
            path,
            size as c_int - 1,
        )
    };
    // SAFETY: expand_env NUL-terminates.
    let user_set = unsafe { CStr::from_ptr(path) } != c"$NVIM_LOG_FILE";

    // SAFETY: as above.
    let empty = unsafe { path.read() } == 0;
    // SAFETY: as above.
    if !user_set || empty || unsafe { os_isdir(path) } || !log_try_create(path) {
        if user_set {
            // User-provided $NVIM_LOG_FILE.
            // Used by _core/log.lua:check_log_file to validate logfile on startup.
            // SAFETY: NUL-terminated name and value.
            unsafe { os_setenv(c"__NVIM_LOG_FILE_WANT".as_ptr(), path, 1) };
        }
        // Make $XDG_STATE_HOME/logs if it does not exist.
        let state_home = get_xdg_home(XDGVarType::kXDGStateHome);
        // SAFETY: an allocated string (or NULL) that concat_fnames_realloc takes over.
        let loghome = unsafe { concat_fnames_realloc(state_home, c"logs".as_ptr(), true) };
        let mut failed_dir: *mut c_char = core::ptr::null_mut();
        let mut log_dir_failure: c_int = 0;
        // SAFETY: a NUL-terminated path.
        if !unsafe { os_isdir(loghome) } {
            log_dir_failure =
                // SAFETY: as above; `failed_dir` receives an allocated path on failure.
                unsafe { os_mkdir_recurse(loghome, 0o700, &mut failed_dir, core::ptr::null_mut()) };
        }
        // SAFETY: allocated above.
        unsafe { xfree(loghome.cast::<c_void>()) };
        // Invalid $NVIM_LOG_FILE or failed to expand; fall back to default.
        let defaultpath =
            // SAFETY: a NUL-terminated name.
            unsafe { stdpaths_user_state_subpath(c"logs/nvim.log".as_ptr(), 0, true) };
        // SAFETY: `size` writable bytes; a NUL-terminated source.
        let mut len = unsafe { xstrlcpy(path, defaultpath, size) };
        // SAFETY: allocated by stdpaths_user_state_subpath.
        unsafe { xfree(defaultpath.cast::<c_void>()) };
        // Fall back to $CWD/nvim.log
        if len >= size || !log_try_create(path) {
            if !user_set {
                // Default fallback path.
                // Used by _core/log.lua:check_log_file to validate logfile on startup.
                // SAFETY: NUL-terminated name and value.
                unsafe { os_setenv(c"__NVIM_LOG_FILE_WANT".as_ptr(), path, 1) };
            }
            // SAFETY: as above.
            len = unsafe { xstrlcpy(path, c"nvim.log".as_ptr(), size) };
        }
        // Fall back to stderr
        if len >= size || !log_try_create(path) {
            // SAFETY: the path buffer.
            unsafe { path.write(0) };
            return;
        }
        // SAFETY: NUL-terminated name and value.
        unsafe { os_setenv(c"NVIM_LOG_FILE".as_ptr(), path, 1) };
        if log_dir_failure != 0 {
            // SAFETY: allocated by os_mkdir_recurse on failure.
            let dir = unsafe { CStr::from_ptr(failed_dir) };
            // SAFETY: a libuv error code.
            let msg = unsafe { uv_strerror(log_dir_failure) };
            // SAFETY: libuv returns a NUL-terminated string.
            let msg = unsafe { CStr::from_ptr(msg) };
            nvim_sys::wlog!(
                "log_path_init",
                "Failed to create directory {} for writing logs: {}",
                dir.to_string_lossy(),
                msg.to_string_lossy()
            );
        }
        // SAFETY: NULL or allocated by os_mkdir_recurse.
        unsafe { xfree(failed_dir.cast::<c_void>()) };
    }
}

/// Set up the log mutex and the log file path.
#[unsafe(no_mangle)]
pub extern "C" fn log_init() {
    // SAFETY: called once at startup, before any other thread logs.
    unsafe { uv_mutex_init_recursive(MUTEX.0.get()) };
    // AFTER init_homedir ("~", XDG) and set_init_1 (env vars). 22b52dd462e5 #11501
    log_path_init();
    // SAFETY: log_shim.c's flag; written once here, at startup.
    unsafe { did_log_init = true };
}

#[unsafe(no_mangle)]
pub extern "C" fn log_lock() {
    // SAFETY: initialized by log_init, which runs before anything logs.
    unsafe { uv_mutex_lock(MUTEX.0.get()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn log_unlock() {
    // SAFETY: as above; held by this thread.
    unsafe { uv_mutex_unlock(MUTEX.0.get()) };
}

/// Closes `f` unless it is stderr or stdout.
fn close_log_file(f: *mut FILE) {
    let (err, out) = std_streams();
    if f != err && f != out {
        // SAFETY: a stream opened by open_log_file.
        unsafe { fclose(f) };
    }
}

/// Log every handle of the libuv loop `loop_`.
///
/// # Safety
/// `loop_` is a valid `uv_loop_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn log_uv_handles(loop_: *mut c_void) {
    let l = loop_.cast::<uv_loop_t>();
    log_lock();
    let log_file = open_log_file();

    // SAFETY: caller contract; an open stream.
    unsafe { uv_print_all_handles(l, log_file) };

    close_log_file(log_file);
    log_unlock();
}

/// Open the log file for appending.
///
/// @return Log file, or stderr on failure
#[unsafe(no_mangle)]
pub extern "C" fn open_log_file() -> *mut FILE {
    let errp = errno_ptr();
    // SAFETY: the thread's errno.
    unsafe { errp.write(0) };
    let path = log_file_path();
    // SAFETY: the path buffer (see the module docs).
    if unsafe { path.read() } != 0 {
        // SAFETY: a NUL-terminated path and mode.
        let f = unsafe { fopen(path, c"a".as_ptr()) };
        if !f.is_null() {
            return f;
        }
    }

    // May happen if:
    //  - fopen() failed
    //  - LOG() is called before log_init()
    //  - Directory does not exist
    //  - File is not writable
    let (err, _) = std_streams();
    // SAFETY: the thread's errno.
    let e = unsafe { errp.read() };
    // SAFETY: strerror returns a NUL-terminated string.
    let msg = unsafe { nvim_sys::strerror(e) };
    // SAFETY: a format with two %s and two NUL-terminated strings.
    unsafe {
        do_log_to_file(
            err,
            LOGLVL_ERR as c_int,
            core::ptr::null(),
            c"open_log_file".as_ptr(),
            line!() as c_int,
            true,
            c"failed to open $NVIM_LOG_FILE (%s): %s".as_ptr(),
            msg,
            path,
        )
    };
    err
}

/// Logs the call stack (through addr2line) to `log_file`, then closes it
/// unless it is stderr/stdout.
///
/// # Safety
/// `log_file` is an open stream; `func_name` is NULL or NUL-terminated.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn log_callstack_to_file(
    log_file: *mut FILE,
    func_name: *const c_char,
    line_num: c_int,
) {
    let mut trace = [core::ptr::null_mut::<c_void>(); 100];
    // SAFETY: room for 100 frames.
    let trace_size = unsafe { nvim_sys::backtrace(trace.as_mut_ptr(), trace.len() as c_int) };

    let mut exepath = [0 as c_char; MAXPATHL as usize];
    let mut exepathlen = MAXPATHL as usize;
    // SAFETY: a buffer and its size.
    if unsafe { nvim_sys::os_exepath(exepath.as_mut_ptr(), &mut exepathlen) } != 0 {
        // SAFETY: no preconditions.
        unsafe { nvim_sys::abort() };
    }
    debug_assert!(24 + exepathlen < nvim_sys::IOSIZE as usize); // Must fit in `cmdbuf` below.

    // SAFETY: os_exepath NUL-terminates.
    let exe = unsafe { CStr::from_ptr(exepath.as_ptr()) };
    let mut cmd = format!("addr2line -e {} -f -p", exe.to_string_lossy());
    for t in trace.iter().take(trace_size.max(0) as usize).skip(1) {
        // 64-bit pointer 0xNNNNNNNNNNNNNNNN with leading space.
        cmd.push_str(&format!(" {t:p}"));
    }
    // Now we have a command string like:
    //    addr2line -e /path/to/exe -f -p 0x123 0x456 ...
    cmd.push('\0');

    // SAFETY: an open stream; a format without conversions.
    unsafe {
        do_log_to_file(
            log_file,
            LOGLVL_DBG as c_int,
            core::ptr::null(),
            func_name,
            line_num,
            true,
            c"trace:".as_ptr(),
        )
    };
    // This function is never called by default.
    // SAFETY: a NUL-terminated command and mode.
    let fp = unsafe { nvim_sys::popen(cmd.as_ptr().cast::<c_char>(), c"r".as_ptr()) };
    assert!(!fp.is_null());
    let mut linebuf = [0 as c_char; nvim_sys::IOSIZE as usize];
    loop {
        // SAFETY: a buffer of IOSIZE bytes; reads at most IOSIZE - 2 plus NUL.
        let l = unsafe { nvim_sys::fgets(linebuf.as_mut_ptr(), linebuf.len() as c_int - 1, fp) };
        if l.is_null() {
            break;
        }
        // SAFETY: an open stream; NUL-terminated strings.
        unsafe { nvim_sys::fputs(c"  ".as_ptr(), log_file) };
        // SAFETY: as above.
        unsafe { nvim_sys::fputs(linebuf.as_ptr(), log_file) };
    }
    // SAFETY: the stream from popen.
    unsafe { nvim_sys::pclose(fp) };

    close_log_file(log_file);
}

/// Logs the call stack to the log file.
///
/// # Safety
/// `func_name` is NULL or NUL-terminated.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn log_callstack(func_name: *const c_char, line_num: c_int) {
    log_lock();
    let log_file = open_log_file();
    // SAFETY: an open stream; caller contract.
    unsafe { log_callstack_to_file(log_file, func_name, line_num) };
    log_unlock();
}
