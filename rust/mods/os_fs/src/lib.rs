//! Rust port of `src/nvim/os/fs.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/fs.rs.h (cbindgen).
//!
//! Filesystem access through libuv (and a few direct syscalls): stat and
//! permissions, open/read/write/dup, directories, executables in $PATH,
//! extended attributes, FileInfo/FileID helpers.
//!
//! Only the Linux code is here (plan Q13, `cfg(target_os = "linux")`); fs.c
//! keeps the Windows and other-Unix code behind `#ifndef __linux__`.
#![cfg(target_os = "linux")]

use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_sys::{
    Directory, FileID, FileInfo, FullName_save, PathType, append_path, dir_of_file_exists, e_mkdir,
    e_noname, emsg, fcntl, fdopen, g_stats, get_past_head, gettail_dir, gettext, getuid, iovec,
    memcnt, os_getenv, p_verbose, path_skip_sep, path_tail_with_sep, path_with_url, save_abs_path,
    semsg, smsg, stdin_fd, uv_cwd, uv_dirent_t, uv_exepath, uv_fs_access, uv_fs_chmod, uv_fs_chown,
    uv_fs_close, uv_fs_copyfile, uv_fs_fchmod, uv_fs_fchown, uv_fs_fstat, uv_fs_fsync, uv_fs_lstat,
    uv_fs_mkdir, uv_fs_mkdtemp, uv_fs_open, uv_fs_realpath, uv_fs_rename, uv_fs_req_cleanup,
    uv_fs_rmdir, uv_fs_scandir, uv_fs_scandir_next, uv_fs_stat, uv_fs_t, uv_fs_unlink, uv_fs_utime,
    uv_gid_t, uv_stat_t, uv_strerror, uv_translate_sys_error, uv_uid_t, verbose_enter,
    verbose_leave, xfree, xmalloc, xmemcpyz, xmemdupz, xstrchrnul, xstrdup, xstrlcpy,
};

// Many fs functions from libuv return that value on success.
const K_LIBUV_SUCCESS: c_int = 0;
const OK: c_int = 1;
const FAIL: c_int = 0;
/// libuv error codes (negated errno on Unix).
const UV_EINVAL: c_int = -(nvim_sys::EINVAL as c_int);
const UV_EINTR: c_int = -(nvim_sys::EINTR as c_int);
const UV_EAGAIN: c_int = -(nvim_sys::EAGAIN as c_int);
const UV_EOF: c_int = -4095;
const UV_UNKNOWN: c_int = -4094;
const _: () = assert!(UV_EOF == nvim_sys::uv_errno_t::UV_EOF);
const _: () = assert!(UV_UNKNOWN == nvim_sys::uv_errno_t::UV_UNKNOWN);
const _: () = assert!(UV_EINVAL == nvim_sys::uv_errno_t::UV_EINVAL);

const NODE_NORMAL: c_int = 0;
const NODE_WRITABLE: c_int = 1;
const NODE_OTHER: c_int = 2;
const PATHSEP: c_char = b'/' as c_char;
const ENV_SEPCHAR: c_char = b':' as c_char;
/// TEMP_FILE_PATH_MAXLEN (os/unix_defs.h)
const TEMP_FILE_PATH_MAXLEN: usize = 256;
const STDIN_FILENO: c_int = 0;
const X_OK: c_int = 1;
const W_OK: c_int = 2;
const R_OK: c_int = 4;

// <sys/stat.h> file types.
const S_IFMT: u64 = 0o170000;
const S_IFDIR: u64 = 0o040000;
const S_IFREG: u64 = 0o100000;
const S_IFLNK: u64 = 0o120000;
const S_IFBLK: u64 = 0o060000;
const fn s_isdir(m: u64) -> bool {
    m & S_IFMT == S_IFDIR
}
const fn s_isreg(m: u64) -> bool {
    m & S_IFMT == S_IFREG
}
const fn s_islnk(m: u64) -> bool {
    m & S_IFMT == S_IFLNK
}
const fn s_isblk(m: u64) -> bool {
    m & S_IFMT == S_IFBLK
}

/// The thread's errno.
fn errno_ptr() -> *mut c_int {
    // SAFETY: no preconditions.
    unsafe { nvim_sys::__errno_location() }
}
fn errno() -> c_int {
    // SAFETY: the thread's errno.
    unsafe { errno_ptr().read() }
}
fn set_errno(e: c_int) {
    // SAFETY: the thread's errno.
    unsafe { errno_ptr().write(e) };
}

/// RUN_UV_FS_FUNC: run a synchronous libuv fs call on a fresh request, then
/// clean the request up.
fn run_uv_fs(f: impl FnOnce(*mut uv_fs_t) -> c_int) -> c_int {
    // SAFETY: all-zero is a valid (unused) request; C left it uninitialized.
    let mut req: uv_fs_t = unsafe { core::mem::zeroed() };
    let r = f(&mut req);
    // SAFETY: the request the call used.
    unsafe { uv_fs_req_cleanup(&mut req) };
    r
}

/// An all-zero FileInfo (CLEAR_POINTER).
fn zeroed_fileinfo() -> FileInfo {
    // SAFETY: all-zero is a valid FileInfo (plain C data).
    unsafe { core::mem::zeroed() }
}

/// `_(s)`
fn tr(s: *const c_char) -> *const c_char {
    // SAFETY: a NUL-terminated message; gettext returns it or a translation.
    unsafe { gettext(s) }
}

/// Changes the current directory to `path`.
///
/// @return 0 on success, or negative error code.
///
/// # Safety
/// `path` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_chdir(path: *const c_char) -> c_int {
    // SAFETY: an option value, main thread only.
    if unsafe { p_verbose } >= 5 {
        // SAFETY: no preconditions.
        unsafe { verbose_enter() };
        // SAFETY: a format with one %s and a NUL-terminated path.
        unsafe { smsg(0, c"chdir(%s)".as_ptr(), path) };
        // SAFETY: no preconditions.
        unsafe { verbose_leave() };
    }
    // SAFETY: caller contract.
    unsafe { nvim_sys::uv_chdir(path) }
}

/// Get the name of current directory.
///
/// @param buf Buffer to store the directory name.
/// @param len Length of `buf`.
/// @return `OK` for success, `FAIL` for failure.
///
/// # Safety
/// `buf` has room for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_dirname(buf: *mut c_char, len: usize) -> c_int {
    let mut len = len;
    // SAFETY: caller contract.
    let error_number = unsafe { uv_cwd(buf, &mut len) };
    if error_number != K_LIBUV_SUCCESS {
        // SAFETY: a libuv error code.
        let msg = unsafe { uv_strerror(error_number) };
        // SAFETY: caller contract; uv_cwd leaves `len` as the size on error.
        unsafe { xstrlcpy(buf, msg, len) };
        return FAIL;
    }
    OK
}

/// Check if the given path is a directory and not a symlink to a directory.
/// @return `true` if `name` is a directory and NOT a symlink to a directory.
///         `false` if `name` is not a directory or if an error occurred.
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_isrealdir(name: *const c_char) -> bool {
    // SAFETY: all-zero is a valid request.
    let mut request: uv_fs_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract; a synchronous call. (C does not clean up this request.)
    if unsafe { uv_fs_lstat(core::ptr::null_mut(), &mut request, name, None) } != K_LIBUV_SUCCESS {
        return false;
    }
    if s_islnk(request.statbuf.st_mode) {
        return false;
    }
    s_isdir(request.statbuf.st_mode)
}

/// Check if the given path exists and is a directory.
///
/// @return `true` if `name` is a directory.
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_isdir(name: *const c_char) -> bool {
    // SAFETY: caller contract.
    let mode = unsafe { os_getperm(name) };
    if mode < 0 {
        return false;
    }
    s_isdir(mode as u64)
}

/// Check what `name` is:
/// @return NODE_NORMAL: file or directory (or doesn't exist)
///         NODE_WRITABLE: writable device, socket, fifo, etc.
///         NODE_OTHER: non-writable things
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_nodetype(name: *const c_char) -> c_int {
    // SAFETY: all-zero is a valid uv_stat_t.
    let mut statbuf: uv_stat_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract.
    if 0 != unsafe { os_stat(name, &mut statbuf) } {
        return NODE_NORMAL; // File doesn't exist.
    }
    // uv_handle_type does not distinguish BLK and DIR.
    //    Related: https://github.com/joyent/libuv/pull/1421
    if s_isreg(statbuf.st_mode) || s_isdir(statbuf.st_mode) {
        return NODE_NORMAL;
    }
    if s_isblk(statbuf.st_mode) {
        // block device isn't writable
        return NODE_OTHER;
    }
    // Everything else is writable?
    // buf_write() expects NODE_WRITABLE for char device /dev/stderr.
    NODE_WRITABLE
}

/// Gets the absolute path of the currently running executable.
/// May fail if procfs is missing. #6734
/// @see path_exepath
///
/// @param[out] buffer Full path to the executable.
/// @param[in]  size   Size of `buffer`.
///
/// @return 0 on success, or libuv error code.
///
/// # Safety
/// `buffer` has room for `*size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_exepath(buffer: *mut c_char, size: *mut usize) -> c_int {
    // SAFETY: caller contract.
    unsafe { uv_exepath(buffer, size) }
}

/// Checks if the file `name` is executable.
///
/// @param[in]  name     Filename to check.
/// @param[out,allocated] abspath  Returns resolved exe path, if not NULL.
/// @param[in] use_path  Also search $PATH.
///
/// @return true if `name` is executable and
///   - can be found in $PATH,
///   - is relative to current dir or
///   - is absolute.
///
/// @return `false` otherwise.
///
/// # Safety
/// `name` is NUL-terminated; `abspath` is NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_can_exe(
    name: *const c_char,
    abspath: *mut *mut c_char,
    use_path: bool,
) -> bool {
    // SAFETY: caller contract.
    let has_dir = || unsafe { gettail_dir(name) } != name;
    if !use_path || has_dir() {
        // Must have path separator, cannot execute files in the current directory.
        // SAFETY: caller contract.
        return (use_path || has_dir()) && unsafe { is_executable(name, abspath) };
    }

    // SAFETY: caller contract.
    unsafe { is_executable_in_path(name, abspath) }
}

/// Returns true if `name` is an executable file.
///
/// @param[in]            name     Filename to check.
/// @param[out,allocated] abspath  Returns full exe path, if not NULL.
///
/// # Safety
/// As os_can_exe.
unsafe fn is_executable(name: *const c_char, abspath: *mut *mut c_char) -> bool {
    // SAFETY: caller contract.
    let mode = unsafe { os_getperm(name) };

    if mode < 0 {
        return false;
    }

    let mut r = -1;
    if s_isreg(mode as u64) {
        // SAFETY: caller contract; a synchronous call.
        r = run_uv_fs(|req| unsafe { uv_fs_access(core::ptr::null_mut(), req, name, X_OK, None) });
    }
    let ok = r == 0;
    if ok && !abspath.is_null() {
        // SAFETY: caller contract.
        let p = unsafe { save_abs_path(name) };
        // SAFETY: caller contract.
        unsafe { abspath.write(p) };
    }
    ok
}

/// Checks if a file is in `$PATH` and is executable.
///
/// @param[in]  name  Filename to check.
/// @param[out] abspath  Returns resolved executable path, if not NULL.
///
/// @return `true` if `name` is an executable inside `$PATH`.
///
/// # Safety
/// As os_can_exe.
unsafe fn is_executable_in_path(name: *const c_char, abspath: *mut *mut c_char) -> bool {
    // SAFETY: a NUL-terminated name.
    let path_env = unsafe { os_getenv(c"PATH".as_ptr()) };
    if path_env.is_null() {
        return false;
    }

    // SAFETY: an allocated NUL-terminated string.
    let path = unsafe { xstrdup(path_env) };

    // SAFETY: NUL-terminated strings.
    let bufsize = unsafe { CStr::from_ptr(name) }.count_bytes()
        // SAFETY: as above.
        + unsafe { CStr::from_ptr(path) }.count_bytes()
        + 2;
    // SAFETY: xmalloc returns `bufsize` bytes or exits.
    let buf = unsafe { xmalloc(bufsize) }.cast::<c_char>();

    // Walk through all entries in $PATH to check if "name" exists there and
    // is an executable file.
    let mut p = path;
    let rv = loop {
        // SAFETY: `p` is inside the NUL-terminated copy of $PATH.
        let e = unsafe { xstrchrnul(p, ENV_SEPCHAR) };

        // Combine the $PATH segment with `name`.
        // SAFETY: the segment is shorter than `bufsize`.
        unsafe {
            xmemcpyz(
                buf.cast::<c_void>(),
                p.cast::<c_void>(),
                e as usize - p as usize,
            )
        };
        // SAFETY: `buf` has room for the segment, a separator and `name`.
        unsafe { append_path(buf, name, bufsize) };

        // SAFETY: caller contract; `buf` is NUL-terminated.
        if unsafe { is_executable(buf, abspath) } {
            break true;
        }

        // SAFETY: `e` points at a separator or the NUL.
        if unsafe { e.read() } != ENV_SEPCHAR {
            // End of $PATH without finding any executable called name.
            break false;
        }

        p = e.wrapping_add(1);
    };

    // end:
    // SAFETY: allocated above.
    unsafe { xfree(buf.cast::<c_void>()) };
    // SAFETY: as above.
    unsafe { xfree(path.cast::<c_void>()) };
    // SAFETY: allocated by os_getenv.
    unsafe { xfree(path_env.cast::<c_void>()) };
    rv
}

/// Opens or creates a file and returns a non-negative integer representing
/// the lowest-numbered unused file descriptor, for use in subsequent system
/// calls (read, write, lseek, fcntl, etc.). If the operation fails, a libuv
/// error code is returned, and no file is created or modified.
///
/// @param path Filename
/// @param flags Bitwise OR of flags defined in <fcntl.h>
/// @param mode Permissions for the newly-created file (IGNORED if 'flags' is
///        not `O_CREAT` or `O_TMPFILE`), subject to the current umask
/// @return file descriptor, or negative error code on failure
///
/// # Safety
/// `path` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_open(path: *const c_char, flags: c_int, mode: c_int) -> c_int {
    if path.is_null() {
        // uv_fs_open asserts on NULL. #7561
        return UV_EINVAL;
    }
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe { uv_fs_open(core::ptr::null_mut(), req, path, flags, mode, None) })
}

/// Compatibility wrapper conforming to fopen(3).
///
/// Windows: works with UTF-16 filepaths by delegating to libuv (os_open).
///
/// Future: remove this, migrate callers to os/fileio.c ?
///         But file_open_fd does not support O_RDWR yet.
///
/// @param path  Filename
/// @param flags  String flags, one of { r w a r+ w+ a+ rb wb ab }
/// @return FILE pointer, or NULL on error.
///
/// # Safety
/// `path` is NULL or NUL-terminated; `flags` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fopen(
    path: *const c_char,
    flags: *const c_char,
) -> *mut nvim_sys::FILE {
    use nvim_sys::{O_APPEND, O_CREAT, O_RDONLY, O_RDWR, O_TRUNC, O_WRONLY};
    // SAFETY: caller contract.
    let f = unsafe { CStr::from_ptr(flags) }.to_bytes();
    debug_assert!(!f.is_empty() && f.len() <= 2);
    let f1 = f.get(1).copied().unwrap_or(0);
    // Per table in fopen(3) manpage.
    let iflags = if f1 == 0 || f1 == b'b' {
        match f[0] {
            b'r' => O_RDONLY,
            b'w' => O_WRONLY | O_CREAT | O_TRUNC,
            b'a' => O_WRONLY | O_CREAT | O_APPEND,
            // SAFETY: no preconditions.
            _ => unsafe { nvim_sys::abort() },
        }
    } else {
        // char 0 must be one of ('r','w','a').
        // char 1 is always '+' ('b' is handled above).
        debug_assert!(f1 == b'+');
        match f[0] {
            b'r' => O_RDWR,
            b'w' => O_RDWR | O_CREAT | O_TRUNC,
            b'a' => O_RDWR | O_CREAT | O_APPEND,
            // SAFETY: no preconditions.
            _ => unsafe { nvim_sys::abort() },
        }
    };
    // Per fopen(3) manpage: default to 0666, it will be umask-adjusted.
    // SAFETY: caller contract.
    let fd = unsafe { os_open(path, iflags as c_int, 0o666) };
    if fd < 0 {
        return core::ptr::null_mut();
    }
    // SAFETY: an open fd and the caller's mode string.
    unsafe { fdopen(fd, flags) }
}

/// Sets file descriptor `fd` to close-on-exec (Unix) or non-inheritable (Windows).
///
/// @return -1 if failed to set, 0 otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn os_set_cloexec(fd: c_int) -> c_int {
    use nvim_sys::{F_GETFD, F_SETFD, FD_CLOEXEC};
    // SAFETY: any fd.
    let fdflags = unsafe { fcntl(fd, F_GETFD as c_int) };
    if fdflags < 0 {
        let e = errno();
        nvim_sys::elog!(
            "os_set_cloexec",
            "Failed to get flags on descriptor {}: {}",
            fd,
            std::io::Error::from_raw_os_error(e)
        );
        set_errno(e);
        return -1;
    }
    if (fdflags & FD_CLOEXEC as c_int) == 0
        // SAFETY: as above.
        && unsafe { fcntl(fd, F_SETFD as c_int, fdflags | FD_CLOEXEC as c_int) } == -1
    {
        let e = errno();
        nvim_sys::elog!(
            "os_set_cloexec",
            "Failed to set CLOEXEC on descriptor {}: {}",
            fd,
            std::io::Error::from_raw_os_error(e)
        );
        set_errno(e);
        return -1;
    }
    0
}

/// Close a file
///
/// @return 0 or libuv error code on failure.
#[unsafe(no_mangle)]
pub extern "C" fn os_close(fd: c_int) -> c_int {
    // SAFETY: a synchronous call on any fd.
    run_uv_fs(|req| unsafe { uv_fs_close(core::ptr::null_mut(), req, fd, None) })
}

/// Duplicate file descriptor
///
/// @param[in]  fd  File descriptor to duplicate.
///
/// @return New file descriptor or libuv error code (< 0).
#[unsafe(no_mangle)]
pub extern "C" fn os_dup(fd: c_int) -> c_int {
    loop {
        // SAFETY: any fd.
        let ret = unsafe { nvim_sys::dup(fd) };
        if ret < 0 {
            // SAFETY: no preconditions.
            let error = unsafe { uv_translate_sys_error(errno()) };
            set_errno(0);
            if error == UV_EINTR {
                continue;
            }
            return error;
        }
        return ret;
    }
}

/// Duplicates file descriptor `fd` and marks the copy close-on-exec (Unix) / non-inheritable
/// (Windows), so the duped fd is not leaked to spawned child processes.
///
/// @return New file descriptor, or libuv error code (< 0) if the dup failed.
#[unsafe(no_mangle)]
pub extern "C" fn os_dup_cloexec(fd: c_int) -> c_int {
    let newfd = os_dup(fd);
    if newfd >= 0 {
        os_set_cloexec(newfd);
    }
    newfd
}

/// Open the file descriptor for stdin.
#[unsafe(no_mangle)]
pub extern "C" fn os_open_stdin_fd() -> c_int {
    // SAFETY: a C global, main thread only.
    let fd = unsafe { stdin_fd };
    if fd > 0 { fd } else { os_dup(STDIN_FILENO) }
}

/// Read from a file
///
/// Handles EINTR, but not other errors.
///
/// @param[in]  fd  File descriptor to read from.
/// @param[out]  ret_eof  Is set to true if EOF was encountered, otherwise set
///                       to false. Initial value is ignored.
/// @param[out]  ret_buf  Buffer to write to. May be NULL if size is zero.
/// @param[in]  size  Amount of bytes to read.
/// @param[in]  non_blocking  Do not restart syscall if EAGAIN was encountered.
///
/// @return Number of bytes read or libuv error code (< 0).
///
/// # Safety
/// `ret_eof` is writable; `ret_buf` has room for `size` bytes (or is NULL with size 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_read(
    fd: c_int,
    ret_eof: *mut bool,
    ret_buf: *mut c_char,
    size: usize,
    non_blocking: bool,
) -> isize {
    // SAFETY: caller contract.
    unsafe { ret_eof.write(false) };
    if ret_buf.is_null() {
        debug_assert!(size == 0);
        return 0;
    }
    let mut read_bytes: usize = 0;
    while read_bytes != size {
        debug_assert!(size >= read_bytes);
        // SAFETY: caller contract; the rest of the buffer.
        let cur_read_bytes = unsafe {
            nvim_sys::read(
                fd,
                ret_buf.wrapping_add(read_bytes).cast::<c_void>(),
                size - read_bytes,
            )
        };
        if cur_read_bytes > 0 {
            read_bytes += cur_read_bytes as usize;
        }
        if cur_read_bytes < 0 {
            // SAFETY: no preconditions.
            let error = unsafe { uv_translate_sys_error(errno()) };
            set_errno(0);
            if non_blocking && error == UV_EAGAIN {
                break;
            } else if error == UV_EINTR || error == UV_EAGAIN {
                continue;
            } else {
                return error as isize;
            }
        }
        if cur_read_bytes == 0 {
            // SAFETY: caller contract.
            unsafe { ret_eof.write(true) };
            break;
        }
    }
    read_bytes as isize
}

/// Read from a file to multiple buffers at once
///
/// Wrapper for readv().
///
/// @param[in]  fd  File descriptor to read from.
/// @param[out]  ret_eof  Is set to true if EOF was encountered, otherwise set
///                       to false. Initial value is ignored.
/// @param[out]  iov  Description of buffers to write to. Note: this description
///                   may change, it is incorrect to use data it points to after
///                   os_readv().
/// @param[in]  iov_size  Number of buffers in iov.
/// @param[in]  non_blocking  Do not restart syscall if EAGAIN was encountered.
///
/// @return Number of bytes read or libuv error code (< 0).
///
/// # Safety
/// `ret_eof` is writable; `iov` holds `iov_size` valid buffers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_readv(
    fd: c_int,
    ret_eof: *mut bool,
    iov: *mut iovec,
    iov_size: usize,
    non_blocking: bool,
) -> isize {
    // SAFETY: caller contract.
    unsafe { ret_eof.write(false) };
    let mut iov = iov;
    let mut iov_size = iov_size;
    let mut read_bytes: usize = 0;
    let mut toread: usize = 0;
    for i in 0..iov_size {
        // SAFETY: caller contract; i < iov_size.
        let len = unsafe { (*iov.wrapping_add(i)).iov_len };
        // Overflow, trying to read too much data
        debug_assert!(toread <= usize::MAX - len);
        toread = toread.wrapping_add(len);
    }
    // SAFETY: caller contract.
    while read_bytes < toread && iov_size != 0 && !unsafe { ret_eof.read() } {
        // SAFETY: caller contract; the remaining buffers.
        let mut cur_read_bytes = unsafe { nvim_sys::readv(fd, iov, iov_size as c_int) };
        if cur_read_bytes == 0 {
            // SAFETY: caller contract.
            unsafe { ret_eof.write(true) };
        }
        if cur_read_bytes > 0 {
            read_bytes += cur_read_bytes as usize;
            while iov_size != 0 && cur_read_bytes != 0 {
                // SAFETY: iov points at one of the remaining buffers.
                let v = unsafe { &mut *iov };
                if cur_read_bytes < v.iov_len as isize {
                    v.iov_len -= cur_read_bytes as usize;
                    v.iov_base = v
                        .iov_base
                        .cast::<c_char>()
                        .wrapping_offset(cur_read_bytes)
                        .cast();
                    cur_read_bytes = 0;
                } else {
                    cur_read_bytes -= v.iov_len as isize;
                    iov_size -= 1;
                    iov = iov.wrapping_add(1);
                }
            }
        } else if cur_read_bytes < 0 {
            // SAFETY: no preconditions.
            let error = unsafe { uv_translate_sys_error(errno()) };
            set_errno(0);
            if non_blocking && error == UV_EAGAIN {
                break;
            } else if error == UV_EINTR || error == UV_EAGAIN {
                continue;
            } else {
                return error as isize;
            }
        }
    }
    read_bytes as isize
}

/// Write to a file
///
/// @param[in]  fd  File descriptor to write to.
/// @param[in]  buf  Data to write. May be NULL if size is zero.
/// @param[in]  size  Amount of bytes to write.
/// @param[in]  non_blocking  Do not restart syscall if EAGAIN was encountered.
///
/// @return Number of bytes written or libuv error code (< 0).
///
/// # Safety
/// `buf` holds `size` bytes (or is NULL with size 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_write(
    fd: c_int,
    buf: *const c_char,
    size: usize,
    non_blocking: bool,
) -> isize {
    if buf.is_null() {
        debug_assert!(size == 0);
        return 0;
    }
    let mut written_bytes: usize = 0;
    while written_bytes != size {
        debug_assert!(size >= written_bytes);
        // SAFETY: caller contract; the rest of the data.
        let cur_written_bytes = unsafe {
            nvim_sys::write(
                fd,
                buf.wrapping_add(written_bytes).cast::<c_void>(),
                size - written_bytes,
            )
        };
        if cur_written_bytes > 0 {
            written_bytes += cur_written_bytes as usize;
        }
        if cur_written_bytes < 0 {
            // SAFETY: no preconditions.
            let error = unsafe { uv_translate_sys_error(errno()) };
            set_errno(0);
            if non_blocking && error == UV_EAGAIN {
                break;
            } else if error == UV_EINTR || error == UV_EAGAIN {
                continue;
            } else {
                return error as isize;
            }
        }
        if cur_written_bytes == 0 {
            return UV_UNKNOWN as isize;
        }
    }
    written_bytes as isize
}

/// Copies a file from `path` to `new_path`.
///
/// @see http://docs.libuv.org/en/v1.x/fs.html#c.uv_fs_copyfile
///
/// @param path Path of file to be copied
/// @param path_new Path of new file
/// @param flags Bitwise OR of flags defined in <uv.h>
/// @return 0 on success, or libuv error code on failure.
///
/// # Safety
/// Both paths are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_copy(
    path: *const c_char,
    new_path: *const c_char,
    flags: c_int,
) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe {
        uv_fs_copyfile(core::ptr::null_mut(), req, path, new_path, flags, None)
    })
}

/// Flushes file modifications to disk.
///
/// @param fd the file descriptor of the file to flush to disk.
///
/// @return 0 on success, or libuv error code on failure.
#[unsafe(no_mangle)]
pub extern "C" fn os_fsync(fd: c_int) -> c_int {
    // SAFETY: a synchronous call on any fd.
    let r = run_uv_fs(|req| unsafe { uv_fs_fsync(core::ptr::null_mut(), req, fd, None) });
    // SAFETY: a C global, main thread only.
    unsafe { g_stats.fsync += 1 };
    r
}

/// Get stat information for a file.
///
/// @return libuv return code, or -errno
///
/// # Safety
/// `name` is NULL or NUL-terminated; `statbuf` is writable.
unsafe fn os_stat(name: *const c_char, statbuf: *mut uv_stat_t) -> c_int {
    if name.is_null() {
        return UV_EINVAL;
    }
    // SAFETY: all-zero is a valid request.
    let mut request: uv_fs_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract; a synchronous call.
    let result = unsafe { uv_fs_stat(core::ptr::null_mut(), &mut request, name, None) };
    if result == K_LIBUV_SUCCESS {
        // SAFETY: caller contract.
        unsafe { statbuf.write(request.statbuf) };
    }
    // SAFETY: the request used above.
    unsafe { uv_fs_req_cleanup(&mut request) };
    result
}

/// Get the file permissions for a given file.
///
/// @return libuv error code on error.
///
/// # Safety
/// `name` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_getperm(name: *const c_char) -> i32 {
    // SAFETY: all-zero is a valid uv_stat_t.
    let mut statbuf: uv_stat_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract.
    let stat_result = unsafe { os_stat(name, &mut statbuf) };
    if stat_result == K_LIBUV_SUCCESS {
        return statbuf.st_mode as i32;
    }
    stat_result
}

/// Set the permission of a file.
///
/// @return `OK` for success, `FAIL` for failure.
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_setperm(name: *const c_char, perm: c_int) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    let r = run_uv_fs(|req| unsafe { uv_fs_chmod(core::ptr::null_mut(), req, name, perm, None) });
    if r == K_LIBUV_SUCCESS { OK } else { FAIL }
}

/// Set the permission of the file referred to by the open file descriptor.
///
/// @return `OK` for success, `FAIL` for failure.
#[unsafe(no_mangle)]
pub extern "C" fn os_fsetperm(fd: c_int, perm: c_int) -> c_int {
    // SAFETY: a synchronous call on any fd.
    let r = run_uv_fs(|req| unsafe { uv_fs_fchmod(core::ptr::null_mut(), req, fd, perm, None) });
    if r == K_LIBUV_SUCCESS { OK } else { FAIL }
}

/// Copy extended attributes from_file to to_file
///
/// # Safety
/// `from_file` is NULL or NUL-terminated; `to_file` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_copy_xattr(from_file: *const c_char, to_file: *const c_char) {
    use nvim_sys::{E2BIG, EACCES, ENOTSUP, EPERM, ERANGE, getxattr, listxattr, setxattr};
    if from_file.is_null() {
        return;
    }

    // get the length of the extended attributes
    // SAFETY: caller contract; a size query.
    let mut size = unsafe { listxattr(from_file, core::ptr::null_mut(), 0) };
    // not supported or no attributes to copy
    if size <= 0 {
        return;
    }
    // SAFETY: xmalloc returns `size` bytes or exits.
    let xattr_buf = unsafe { xmalloc(size as usize) }.cast::<c_char>();
    // SAFETY: a buffer of `size` bytes.
    size = unsafe { listxattr(from_file, xattr_buf, size as usize) };
    let tsize = size;

    set_errno(0);

    let mut max_vallen: isize = 0;
    let mut val: *mut c_char = core::ptr::null_mut();
    let mut errmsg: *const c_char = core::ptr::null();

    'error_exit: for round in 0..2 {
        let mut key = xattr_buf;
        if round == 1 {
            size = tsize;
        }

        while size > 0 {
            let vallen_max = if round != 0 { max_vallen as usize } else { 0 };
            // SAFETY: `key` is a NUL-terminated name in the list; `val` has
            // max_vallen + 1 bytes in round 1 (NULL with size 0 in round 0).
            let vallen = unsafe { getxattr(from_file, key, val.cast::<c_void>(), vallen_max) };
            // only set the attribute in the second round
            let set_ok = vallen >= 0
                && round != 0
                // SAFETY: caller contract; `vallen` bytes of `val`.
                && unsafe { setxattr(to_file, key, val.cast::<c_void>(), vallen as usize, 0) } == 0;
            if !set_ok && errno() != 0 {
                match errno() {
                    E2BIG => {
                        errmsg = c"E1508: Size of the extended attribute value is larger than the maximum size allowed".as_ptr();
                        break 'error_exit;
                    }
                    ENOTSUP | EACCES | EPERM => {}
                    ERANGE => {
                        errmsg = c"E1506: Buffer too small to copy xattr value or key".as_ptr();
                        break 'error_exit;
                    }
                    _ => {
                        errmsg =
                            c"E1509: Error occurred when reading or writing extended attribute"
                                .as_ptr();
                        break 'error_exit;
                    }
                }
            }

            if round == 0 && vallen > max_vallen {
                max_vallen = vallen;
            }

            // add one for terminating null
            // SAFETY: a NUL-terminated name in the list.
            let keylen = unsafe { CStr::from_ptr(key) }.count_bytes() as isize + 1;
            size -= keylen;
            key = key.wrapping_offset(keylen);
        }
        if round != 0 {
            break;
        }

        // SAFETY: xmalloc returns the bytes or exits.
        val = unsafe { xmalloc(max_vallen as usize + 1) }.cast::<c_char>();
    }
    // error_exit:
    // SAFETY: allocated above.
    unsafe { xfree(xattr_buf.cast::<c_void>()) };
    // SAFETY: NULL or allocated above.
    unsafe { xfree(val.cast::<c_void>()) };

    if !errmsg.is_null() {
        // SAFETY: a NUL-terminated message.
        unsafe { emsg(tr(errmsg)) };
    }
}

// Return a pointer to the ACL of file "fname" in allocated memory.
// Return NULL if the ACL is not available for whatever reason.
#[unsafe(no_mangle)]
pub extern "C" fn os_get_acl(_fname: *const c_char) -> nvim_sys::vim_acl_T {
    core::ptr::null_mut()
}

// Set the ACL of file "fname" to "acl" (unless it's NULL).
#[unsafe(no_mangle)]
pub extern "C" fn os_set_acl(_fname: *const c_char, _aclent: nvim_sys::vim_acl_T) {}

#[unsafe(no_mangle)]
pub extern "C" fn os_free_acl(_aclent: nvim_sys::vim_acl_T) {}

/// Checks if the current user owns a file.
///
/// Uses both uv_fs_stat() and uv_fs_lstat() via os_fileinfo() and
/// os_fileinfo_link() respectively for extra security.
///
/// # Safety
/// `fname` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_file_owned(fname: *const c_char) -> bool {
    // SAFETY: no preconditions.
    let uid = unsafe { getuid() };
    // SAFETY: all-zero is a valid FileInfo.
    let mut finfo: FileInfo = unsafe { core::mem::zeroed() };
    let file_owned =
        // SAFETY: caller contract.
        unsafe { os_fileinfo(fname, &mut finfo) } && finfo.stat.st_uid == u64::from(uid);
    let link_owned =
        // SAFETY: caller contract.
        unsafe { os_fileinfo_link(fname, &mut finfo) } && finfo.stat.st_uid == u64::from(uid);
    file_owned && link_owned
}

/// Changes the owner and group of a file, like chown(2).
///
/// @return 0 on success, or libuv error code on failure.
///
/// @note If `owner` or `group` is -1, then that ID is not changed.
///
/// # Safety
/// `path` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_chown(path: *const c_char, owner: uv_uid_t, group: uv_gid_t) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe { uv_fs_chown(core::ptr::null_mut(), req, path, owner, group, None) })
}

/// Changes the owner and group of the file referred to by the open file
/// descriptor, like fchown(2).
///
/// @return 0 on success, or libuv error code on failure.
///
/// @note If `owner` or `group` is -1, then that ID is not changed.
#[unsafe(no_mangle)]
pub extern "C" fn os_fchown(fd: c_int, owner: uv_uid_t, group: uv_gid_t) -> c_int {
    // SAFETY: a synchronous call on any fd.
    run_uv_fs(|req| unsafe { uv_fs_fchown(core::ptr::null_mut(), req, fd, owner, group, None) })
}

/// Check if a path exists.
///
/// @return `true` if `path` exists
///
/// # Safety
/// `path` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_path_exists(path: *const c_char) -> bool {
    // SAFETY: all-zero is a valid uv_stat_t.
    let mut statbuf: uv_stat_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract.
    unsafe { os_stat(path, &mut statbuf) == K_LIBUV_SUCCESS }
}

/// Sets file access and modification times.
///
/// @see POSIX utime(2)
///
/// @param path   File path.
/// @param atime  Last access time.
/// @param mtime  Last modification time.
///
/// @return 0 on success, or negative error code.
///
/// # Safety
/// `path` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_file_settime(path: *const c_char, atime: f64, mtime: f64) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe { uv_fs_utime(core::ptr::null_mut(), req, path, atime, mtime, None) })
}

/// Check if a file is readable.
///
/// @return true if `name` is readable, otherwise false.
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_file_is_readable(name: *const c_char) -> bool {
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe { uv_fs_access(core::ptr::null_mut(), req, name, R_OK, None) }) == 0
}

/// Check if a file is writable.
///
/// @return `0` if `name` is not writable,
/// @return `1` if `name` is writable,
/// @return `2` for a directory which we have rights to write into.
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_file_is_writable(name: *const c_char) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    let r = run_uv_fs(|req| unsafe { uv_fs_access(core::ptr::null_mut(), req, name, W_OK, None) });
    if r == 0 {
        // SAFETY: caller contract.
        return if unsafe { os_isdir(name) } { 2 } else { 1 };
    }
    0
}

/// Rename a file or directory.
///
/// @return `OK` for success, `FAIL` for failure.
///
/// # Safety
/// Both paths are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_rename(path: *const c_char, new_path: *const c_char) -> c_int {
    let r =
        // SAFETY: caller contract; a synchronous call.
        run_uv_fs(|req| unsafe { uv_fs_rename(core::ptr::null_mut(), req, path, new_path, None) });
    if r == K_LIBUV_SUCCESS { OK } else { FAIL }
}

/// Make a directory.
///
/// @return `0` for success, libuv error code for failure.
///
/// # Safety
/// `path` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_mkdir(path: *const c_char, mode: i32) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe { uv_fs_mkdir(core::ptr::null_mut(), req, path, mode, None) })
}

/// Make a directory, with higher levels when needed
///
/// @param[in]  dir  Directory to create.
/// @param[in]  mode  Permissions for the newly-created directory.
/// @param[out]  failed_dir  If it failed to create directory, then this
///                          argument is set to an allocated string containing
///                          the name of the directory which os_mkdir_recurse
///                          failed to create. I.e. it will contain dir or any
///                          of the higher level directories.
/// @param[out]  created     Set to the full name of the first created directory.
///                          It will be NULL until that happens.
///
/// @return `0` for success, libuv error code for failure.
///
/// # Safety
/// `dir` is NUL-terminated; `failed_dir` is writable; `created` is NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_mkdir_recurse(
    dir: *const c_char,
    mode: i32,
    failed_dir: *mut *mut c_char,
    created: *mut *mut c_char,
) -> c_int {
    // Get end of directory name in "dir".
    // We're done when it's "/" or "c:/".
    // SAFETY: caller contract.
    let dirlen = unsafe { CStr::from_ptr(dir) }.count_bytes();
    // SAFETY: `dirlen` bytes of `dir`; returns an allocated copy.
    let curdir = unsafe { xmemdupz(dir.cast::<c_void>(), dirlen) }.cast::<c_char>();
    // SAFETY: a NUL-terminated copy.
    let past_head = unsafe { get_past_head(curdir) };
    let mut e = curdir.wrapping_add(dirlen);
    let real_end = e;
    // SAFETY: inside the copy.
    let past_head_save = unsafe { past_head.read() };
    // SAFETY: the copy is NUL-terminated (shortened below, never extended).
    while !unsafe { os_isdir(curdir) } {
        // SAFETY: as above.
        e = unsafe { path_tail_with_sep(curdir) };
        if e <= past_head {
            // SAFETY: inside the copy.
            unsafe { past_head.write(0) };
            break;
        }
        // SAFETY: inside the copy.
        unsafe { e.write(0) };
    }
    while e != real_end {
        if e > past_head {
            // SAFETY: inside the copy (a NUL written above).
            unsafe { e.write(PATHSEP) };
        } else {
            // SAFETY: inside the copy.
            unsafe { past_head.write(past_head_save) };
        }
        // SAFETY: NUL-terminated at or before real_end.
        let component_len = unsafe { CStr::from_ptr(e) }.count_bytes();
        e = e.wrapping_add(component_len);
        if e == real_end
            // SAFETY: the component's bytes.
            && unsafe { memcnt(e.wrapping_sub(component_len).cast::<c_void>(), PATHSEP, component_len) }
                == component_len
        {
            // Path ends with something like "////". Ignore this.
            break;
        }
        // SAFETY: NUL-terminated.
        let ret = unsafe { os_mkdir(curdir, mode) };
        if ret != 0 {
            // SAFETY: caller contract; the caller takes the copy.
            unsafe { failed_dir.write(curdir) };
            return ret;
        // SAFETY: caller contract.
        } else if !created.is_null() && unsafe { created.read() }.is_null() {
            // SAFETY: NUL-terminated.
            let full = unsafe { FullName_save(curdir, false) };
            // SAFETY: caller contract; an allocated full name.
            unsafe { created.write(full) };
        }
    }
    // SAFETY: allocated above.
    unsafe { xfree(curdir.cast::<c_void>()) };
    0
}

/// Create the parent directory of a file if it does not exist
///
/// @param[in] fname Full path of the file name whose parent directories
///                  we want to create
/// @param[in] mode  Permissions for the newly-created directory.
///
/// @return `0` for success, libuv error code for failure.
///
/// # Safety
/// `fname` is a writable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_file_mkdir(fname: *mut c_char, mode: i32) -> c_int {
    // SAFETY: caller contract.
    if !unsafe { dir_of_file_exists(fname) } {
        // SAFETY: caller contract.
        let tail = unsafe { path_tail_with_sep(fname) };
        // SAFETY: a NUL-terminated tail.
        let tail_len = unsafe { CStr::from_ptr(tail) }.count_bytes();
        let last_char = tail.wrapping_add(tail_len).wrapping_sub(1);
        // SAFETY: the last byte of `fname` (C reads it the same way).
        let last = unsafe { last_char.read() } as u8;
        // SAFETY: no preconditions.
        if unsafe { nvim_sys::vim_ispathsep(c_int::from(last)) } {
            // SAFETY: a NUL-terminated message.
            unsafe { emsg(tr((&raw const e_noname).cast::<c_char>())) };
            return -1;
        }
        // SAFETY: inside `fname`.
        let c = unsafe { tail.read() };
        // SAFETY: as above.
        unsafe { tail.write(0) };
        let mut failed_dir: *mut c_char = core::ptr::null_mut();
        // SAFETY: NUL-terminated; `failed_dir` is set on failure.
        let r = unsafe { os_mkdir_recurse(fname, mode, &mut failed_dir, core::ptr::null_mut()) };
        if r < 0 {
            // SAFETY: a libuv error code.
            let msg = unsafe { uv_strerror(r) };
            // SAFETY: a format with two %s; NUL-terminated strings.
            unsafe { semsg(tr((&raw const e_mkdir).cast::<c_char>()), failed_dir, msg) };
            // SAFETY: allocated by os_mkdir_recurse.
            unsafe { xfree(failed_dir.cast::<c_void>()) };
        }
        // SAFETY: as above.
        unsafe { tail.write(c) };
        return r;
    }
    0
}

/// Create a unique temporary directory.
///
/// @param[in] templ Template of the path to the directory with XXXXXX
///                  which would be replaced by random chars.
/// @param[out] path Path to created directory for success, undefined for
///                  failure.
/// @return `0` for success, non-zero for failure.
///
/// # Safety
/// `templ` is NUL-terminated; `path` has room for TEMP_FILE_PATH_MAXLEN bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_mkdtemp(templ: *const c_char, path: *mut c_char) -> c_int {
    // SAFETY: all-zero is a valid request.
    let mut request: uv_fs_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract; a synchronous call.
    let result = unsafe { uv_fs_mkdtemp(core::ptr::null_mut(), &mut request, templ, None) };
    if result == K_LIBUV_SUCCESS {
        // SAFETY: caller contract; libuv's NUL-terminated path.
        unsafe { xstrlcpy(path, request.path, TEMP_FILE_PATH_MAXLEN) };
    }
    // SAFETY: the request used above.
    unsafe { uv_fs_req_cleanup(&mut request) };
    result
}

/// Remove a directory.
///
/// @return `0` for success, non-zero for failure.
///
/// # Safety
/// `path` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_rmdir(path: *const c_char) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe { uv_fs_rmdir(core::ptr::null_mut(), req, path, None) })
}

/// Opens a directory.
/// @param[out] dir   The Directory object.
/// @param      path  Path to the directory.
/// @returns true if dir contains one or more items, false if not or an error
///          occurred.
///
/// # Safety
/// `dir` is writable; `path` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_scandir(dir: *mut Directory, path: *const c_char) -> bool {
    // SAFETY: caller contract.
    let request = unsafe { &raw mut (*dir).request };
    // SAFETY: caller contract; a synchronous call.
    let r = unsafe { uv_fs_scandir(core::ptr::null_mut(), request, path, 0, None) };
    if r < 0 {
        // SAFETY: caller contract.
        unsafe { os_closedir(dir) };
    }
    r >= 0
}

/// Increments the directory pointer.
/// @param dir  The Directory object.
/// @returns a pointer to the next path in `dir` or `NULL`.
///
/// # Safety
/// `dir` was opened by os_scandir.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_scandir_next(dir: *mut Directory) -> *const c_char {
    // SAFETY: caller contract.
    let request = unsafe { &raw mut (*dir).request };
    // SAFETY: caller contract.
    let ent = unsafe { &raw mut (*dir).ent };
    // SAFETY: an open scandir request and its entry.
    let err = unsafe { uv_fs_scandir_next(request, ent.cast::<uv_dirent_t>()) };
    if err != UV_EOF {
        // SAFETY: as above.
        unsafe { (*ent).name }
    } else {
        core::ptr::null()
    }
}

/// Frees memory associated with `os_scandir()`.
/// @param dir  The directory.
///
/// # Safety
/// `dir` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_closedir(dir: *mut Directory) {
    // SAFETY: caller contract.
    let request = unsafe { &raw mut (*dir).request };
    // SAFETY: the directory's request.
    unsafe { uv_fs_req_cleanup(request) };
}

/// Remove a file.
///
/// @return `0` for success, non-zero for failure.
///
/// # Safety
/// `path` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_remove(path: *const c_char) -> c_int {
    // SAFETY: caller contract; a synchronous call.
    run_uv_fs(|req| unsafe { uv_fs_unlink(core::ptr::null_mut(), req, path, None) })
}

/// Get the file information for a given path
///
/// @param path Path to the file.
/// @param[out] file_info Pointer to a FileInfo to put the information in.
/// @return `true` on success, `false` for failure.
///
/// # Safety
/// `path` is NULL or NUL-terminated; `file_info` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo(path: *const c_char, file_info: *mut FileInfo) -> bool {
    // SAFETY: caller contract; all-zero is a valid FileInfo (CLEAR_POINTER).
    unsafe { file_info.write(zeroed_fileinfo()) };
    // SAFETY: caller contract.
    let stat = unsafe { &raw mut (*file_info).stat };
    // SAFETY: caller contract.
    unsafe { os_stat(path, stat) == K_LIBUV_SUCCESS }
}

/// Parses `path` into a `FileInfo` structure.
///
/// TODO(ntdiary): Could be extended for path.c cleanup and path normalization
/// logic. Eventually merge this with `os_fileinfo`
///
/// TODO(justinmk): return value is meaningless currently.
///
/// # Safety
/// `path` is NUL-terminated; `info` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo2(path: *const c_char, info: *mut FileInfo) -> bool {
    // SAFETY: caller contract; all-zero is a valid FileInfo (CLEAR_POINTER).
    unsafe { info.write(zeroed_fileinfo()) };
    // SAFETY: caller contract.
    if unsafe { path_with_url(path) } {
        return true;
    }
    // Preserves the leading two "/"; 3+ "///…" collapse to a single "/" (IEEE 1003.1).
    // Same rule applies to kPathUNC/kPathGeneric on Windows, but not to kPathDevice or
    // kPathDeviceUNC, where the leading "//" is significant.
    // SAFETY: caller contract.
    let p = unsafe { path_skip_sep(path, false) };
    let leading_slashes = p as usize - path as usize;
    // SAFETY: caller contract.
    let i = unsafe { &mut *info };
    i.type_ = PathType::kPathGeneric;
    i.rest_off = leading_slashes;
    i.root_off = if leading_slashes > 2 {
        leading_slashes - 1
    } else {
        0
    };
    i.prefix_off = i.root_off;
    true
}

/// Get the file information for a given path without following links
///
/// @param path Path to the file.
/// @param[out] file_info Pointer to a FileInfo to put the information in.
/// @return `true` on success, `false` for failure.
///
/// # Safety
/// `path` is NULL or NUL-terminated; `file_info` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_link(path: *const c_char, file_info: *mut FileInfo) -> bool {
    // SAFETY: caller contract; all-zero is a valid FileInfo (CLEAR_POINTER).
    unsafe { file_info.write(zeroed_fileinfo()) };
    if path.is_null() {
        return false;
    }
    // SAFETY: all-zero is a valid request.
    let mut request: uv_fs_t = unsafe { core::mem::zeroed() };
    let ok =
        // SAFETY: caller contract; a synchronous call.
        unsafe { uv_fs_lstat(core::ptr::null_mut(), &mut request, path, None) } == K_LIBUV_SUCCESS;
    if ok {
        // SAFETY: caller contract.
        unsafe { (*file_info).stat = request.statbuf };
    }
    // SAFETY: the request used above.
    unsafe { uv_fs_req_cleanup(&mut request) };
    ok
}

/// Get the file information for a given file descriptor
///
/// @param file_descriptor File descriptor of the file.
/// @param[out] file_info Pointer to a FileInfo to put the information in.
/// @return `true` on success, `false` for failure.
///
/// # Safety
/// `file_info` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_fd(file_descriptor: c_int, file_info: *mut FileInfo) -> bool {
    // SAFETY: all-zero is a valid request.
    let mut request: uv_fs_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract; all-zero is a valid FileInfo (CLEAR_POINTER).
    unsafe { file_info.write(zeroed_fileinfo()) };
    // SAFETY: a synchronous call on any fd.
    let ok = unsafe { uv_fs_fstat(core::ptr::null_mut(), &mut request, file_descriptor, None) }
        == K_LIBUV_SUCCESS;
    if ok {
        // SAFETY: caller contract.
        unsafe { (*file_info).stat = request.statbuf };
    }
    // SAFETY: the request used above.
    unsafe { uv_fs_req_cleanup(&mut request) };
    ok
}

/// Compare the inodes of two FileInfos
///
/// @return `true` if the two FileInfos represent the same file.
///
/// # Safety
/// Both are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_id_equal(
    file_info_1: *const FileInfo,
    file_info_2: *const FileInfo,
) -> bool {
    // SAFETY: caller contract.
    let a = unsafe { &(*file_info_1).stat };
    // SAFETY: caller contract.
    let b = unsafe { &(*file_info_2).stat };
    a.st_ino == b.st_ino && a.st_dev == b.st_dev
}

/// Get the `FileID` of a `FileInfo`
///
/// @param file_info Pointer to the `FileInfo`
/// @param[out] file_id Pointer to a `FileID`
///
/// # Safety
/// `file_info` is valid; `file_id` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_id(file_info: *const FileInfo, file_id: *mut FileID) {
    // SAFETY: caller contract.
    let s = unsafe { &(*file_info).stat };
    // SAFETY: caller contract.
    let id = unsafe { &mut *file_id };
    id.inode = s.st_ino;
    id.device_id = s.st_dev;
}

/// Get the inode of a `FileInfo`
///
/// @deprecated Use `FileID` instead, this function is only needed in memline.c
/// @param file_info Pointer to the `FileInfo`
/// @return the inode number
///
/// # Safety
/// `file_info` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_inode(file_info: *const FileInfo) -> u64 {
    // SAFETY: caller contract.
    unsafe { (*file_info).stat.st_ino }
}

/// Get the size of a file from a `FileInfo`.
///
/// @return filesize in bytes.
///
/// # Safety
/// `file_info` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_size(file_info: *const FileInfo) -> u64 {
    // SAFETY: caller contract.
    unsafe { (*file_info).stat.st_size }
}

/// Get the number of hardlinks from a `FileInfo`.
///
/// @return number of hardlinks.
///
/// # Safety
/// `file_info` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_hardlinks(file_info: *const FileInfo) -> u64 {
    // SAFETY: caller contract.
    unsafe { (*file_info).stat.st_nlink }
}

/// Get the blocksize from a `FileInfo`.
///
/// @return blocksize in bytes.
///
/// # Safety
/// `file_info` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileinfo_blocksize(file_info: *const FileInfo) -> u64 {
    // SAFETY: caller contract.
    unsafe { (*file_info).stat.st_blksize }
}

/// Get the `FileID` for a given path
///
/// @param path Path to the file.
/// @param[out] file_info Pointer to a `FileID` to fill in.
/// @return `true` on success, `false` for failure.
///
/// # Safety
/// `path` is NUL-terminated; `file_id` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileid(path: *const c_char, file_id: *mut FileID) -> bool {
    // SAFETY: all-zero is a valid uv_stat_t.
    let mut statbuf: uv_stat_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract.
    if unsafe { os_stat(path, &mut statbuf) } == K_LIBUV_SUCCESS {
        // SAFETY: caller contract.
        let id = unsafe { &mut *file_id };
        id.inode = statbuf.st_ino;
        id.device_id = statbuf.st_dev;
        return true;
    }
    false
}

/// Check if two `FileID`s are equal
///
/// @param file_id_1 Pointer to first `FileID`
/// @param file_id_2 Pointer to second `FileID`
/// @return `true` if the two `FileID`s represent te same file.
///
/// # Safety
/// Both are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_fileid_equal(
    file_id_1: *const FileID,
    file_id_2: *const FileID,
) -> bool {
    // SAFETY: caller contract.
    let a = unsafe { &*file_id_1 };
    // SAFETY: caller contract.
    let b = unsafe { &*file_id_2 };
    a.inode == b.inode && a.device_id == b.device_id
}

/// Return the canonicalized absolute pathname.
///
/// @param[in] name Filename to be canonicalized.
/// @param[out] buf Buffer to store the canonicalized values.
///                 If it is NULL, memory is allocated. In that case, the caller
///                 should deallocate this buffer.
/// @param[in] len  The length of the buffer.
///
/// @return pointer to the buf on success, or NULL.
///
/// # Safety
/// `name` is NUL-terminated; `buf` is NULL or has room for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_realpath(
    name: *const c_char,
    buf: *mut c_char,
    len: usize,
) -> *mut c_char {
    let mut buf = buf;
    // SAFETY: all-zero is a valid request.
    let mut request: uv_fs_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract; a synchronous call.
    let result = unsafe { uv_fs_realpath(core::ptr::null_mut(), &mut request, name, None) };
    if result == K_LIBUV_SUCCESS {
        if buf.is_null() {
            // SAFETY: xmalloc returns `len` bytes or exits.
            buf = unsafe { xmalloc(len) }.cast::<c_char>();
        }
        // SAFETY: `len` bytes; libuv's NUL-terminated result.
        unsafe { xstrlcpy(buf, request.ptr.cast::<c_char>(), len) };
    }
    // SAFETY: the request used above.
    unsafe { uv_fs_req_cleanup(&mut request) };
    if result == K_LIBUV_SUCCESS {
        buf
    } else {
        core::ptr::null_mut()
    }
}
