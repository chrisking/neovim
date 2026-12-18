//! Rust port of `src/nvim/os/fileio.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/fileio.rs.h (cbindgen).
//!
//! Buffered reading and writing of a file descriptor (`FileDescriptor` stays
//! a C struct; its buffer is an `alloc_block()` of ARENA_BLOCK_SIZE bytes).
//! The readv() path (HAVE_READV) is the one ported. The C asserts are kept
//! as `assert!`, since they are live in the RelWithDebInfo build.

use core::ffi::{c_char, c_int, c_void};
use nvim_sys::{
    ARENA_BLOCK_SIZE, FileDescriptor, FileOpenFlags, O_APPEND, O_CREAT, O_EXCL, O_NOFOLLOW,
    O_RDONLY, O_TRUNC, O_WRONLY, alloc_block, free_block, iovec, os_close, os_file_mkdir, os_fsync,
    os_open, os_open_stdin_fd, os_read, os_readv, os_write, uv_errno_t, uv_strerror,
};

const BLOCK: usize = ARENA_BLOCK_SIZE as usize;

/// Open file `fname` with `flags` (FileOpenFlags) and `mode` for new files.
/// Returns 0 or a libuv error code.
///
/// # Safety
/// `ret_fp` is writable; `fname` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_open(
    ret_fp: *mut FileDescriptor,
    fname: *const c_char,
    flags: c_int,
    mode: c_int,
) -> c_int {
    use FileOpenFlags::*;
    let has = |f: FileOpenFlags::Type| flags & f as c_int != 0;
    let create_only = has(kFileCreateOnly);
    let mut os_open_flags = 0;
    let mut flag = |f: FileOpenFlags::Type, fcntl: c_int, cond: bool| {
        if flags & f as c_int != 0 {
            os_open_flags |= fcntl;
            assert!(cond, "file_open: invalid flags {flags:#x}");
        }
    };
    // C tracks `wr` only for the read-only assert: read-only must not be
    // combined with any of the write flags checked before it.
    let any_write = has(kFileWriteOnly)
        || has(kFileCreateOnly)
        || has(kFileCreate)
        || has(kFileTruncate)
        || has(kFileAppend);
    flag(kFileWriteOnly, O_WRONLY, true);
    flag(kFileCreateOnly, O_CREAT | O_EXCL | O_WRONLY, true);
    flag(kFileCreate, O_CREAT | O_WRONLY, !create_only);
    flag(kFileTruncate, O_TRUNC | O_WRONLY, !create_only);
    flag(kFileAppend, O_APPEND | O_WRONLY, !create_only);
    flag(kFileReadOnly, O_RDONLY, !any_write);
    flag(kFileNoSymlink, O_NOFOLLOW, true);
    flag(kFileMkDir, O_CREAT | O_WRONLY, !create_only);

    if has(kFileMkDir) {
        // SAFETY: `fname` is NUL-terminated (os_file_mkdir does not write it).
        let mkdir_ret = unsafe { os_file_mkdir(fname.cast_mut(), 0o755) };
        if mkdir_ret < 0 {
            return mkdir_ret;
        }
    }

    // SAFETY: `fname` is NUL-terminated.
    let fd = unsafe { os_open(fname, os_open_flags, mode) };
    if fd < 0 {
        return fd;
    }
    // SAFETY: `ret_fp` is writable.
    unsafe { file_open_fd(ret_fp, fd, flags) }
}

/// Wrap file descriptor `fd` in `ret_fp`. Always returns 0.
///
/// # Safety
/// `ret_fp` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_open_fd(
    ret_fp: *mut FileDescriptor,
    fd: c_int,
    flags: c_int,
) -> c_int {
    use FileOpenFlags::*;
    let write_flags = kFileCreate | kFileCreateOnly | kFileTruncate | kFileAppend | kFileWriteOnly;
    let wr = flags & write_flags as c_int != 0;
    let non_blocking = flags & kFileNonBlocking as c_int != 0;
    // Non-blocking writes not supported currently.
    assert!(!wr || !non_blocking, "file_open_fd: non-blocking write");
    // SAFETY: alloc_block returns an ARENA_BLOCK_SIZE block or exits.
    let buffer = unsafe { alloc_block() }.cast::<c_char>();
    // SAFETY: `ret_fp` is writable (caller contract).
    unsafe {
        ret_fp.write(FileDescriptor {
            fd,
            buffer,
            read_pos: buffer,
            write_pos: buffer,
            wr,
            eof: false,
            non_blocking,
            bytes_read: 0,
        })
    };
    0
}

/// Opens standard input as a FileDescriptor.
///
/// # Safety
/// `fp` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_open_stdin(fp: *mut FileDescriptor) -> c_int {
    use FileOpenFlags::*;
    // SAFETY: no preconditions.
    let fd = unsafe { os_open_stdin_fd() };
    // SAFETY: `fp` is writable.
    let error = unsafe { file_open_fd(fp, fd, (kFileReadOnly | kFileNonBlocking) as c_int) };
    if error != 0 {
        // SAFETY: os_strerror (= uv_strerror) accepts any error code.
        let msg = unsafe { uv_strerror(error) };
        // SAFETY: it returns a NUL-terminated string.
        let msg = unsafe { core::ffi::CStr::from_ptr(msg) };
        nvim_sys::elog!(
            "file_open_stdin",
            "failed to open stdin: {}",
            msg.to_string_lossy()
        );
    }
    error
}

/// Opens the `len` bytes at `data` for reading (not owned).
///
/// # Safety
/// `ret_fp` is writable; `data` holds `len` bytes for as long as it is read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_open_buffer(
    ret_fp: *mut FileDescriptor,
    data: *mut c_char,
    len: usize,
) {
    // SAFETY: `ret_fp` is writable; `data + len` is the end of the data.
    unsafe {
        ret_fp.write(FileDescriptor {
            fd: -1,
            buffer: core::ptr::null_mut(), // we don't take ownership
            read_pos: data,
            write_pos: data.wrapping_add(len),
            wr: false,
            eof: true,
            non_blocking: false,
            bytes_read: 0,
        })
    };
}

/// Close file and free its buffer. Idempotent. Returns 0 or an error code.
///
/// # Safety
/// `fp` is a FileDescriptor from file_open*.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_close(fp: *mut FileDescriptor, do_fsync: bool) -> c_int {
    // SAFETY: valid descriptor (caller contract).
    if unsafe { (*fp).fd } < 0 {
        return 0;
    }
    let flush_error = if do_fsync {
        // SAFETY: valid descriptor.
        unsafe { file_fsync(fp) }
    } else {
        // SAFETY: valid descriptor.
        unsafe { file_flush(fp) }
    };
    // SAFETY: valid descriptor, no other reference during this function.
    let f = unsafe { &mut *fp };
    // SAFETY: an open fd owned by `fp`.
    let close_error = unsafe { os_close(f.fd) };
    f.fd = -1; // No-op if called again.
    // SAFETY: the buffer came from alloc_block (or is NULL).
    unsafe { free_block(f.buffer.cast::<c_void>()) };
    if close_error != 0 {
        return close_error;
    }
    flush_error
}

/// Flush file modifications to disk and run fsync(). 0 or an error code.
///
/// # Safety
/// `fp` is a valid FileDescriptor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_fsync(fp: *mut FileDescriptor) -> c_int {
    // SAFETY: valid descriptor.
    if !unsafe { (*fp).wr } {
        return 0;
    }
    // SAFETY: valid descriptor.
    let flush_error = unsafe { file_flush(fp) };
    if flush_error != 0 {
        return flush_error;
    }
    // SAFETY: valid descriptor.
    let fd = unsafe { (*fp).fd };
    // SAFETY: an open fd.
    let fsync_error = unsafe { os_fsync(fd) };
    // fsync not supported on this storage.
    if fsync_error != uv_errno_t::UV_EINVAL
        && fsync_error != uv_errno_t::UV_EROFS
        && fsync_error != uv_errno_t::UV_ENOTSUP
    {
        return fsync_error;
    }
    0
}

/// Flush file modifications to disk. 0 or an error code.
///
/// # Safety
/// `fp` is a valid FileDescriptor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_flush(fp: *mut FileDescriptor) -> c_int {
    // SAFETY: valid descriptor, not otherwise referenced here.
    let f = unsafe { &mut *fp };
    if !f.wr {
        return 0;
    }
    // SAFETY: read_pos <= write_pos within the buffer.
    let to_write = unsafe { f.write_pos.offset_from(f.read_pos) };
    if to_write == 0 {
        return 0;
    }
    // SAFETY: read_pos holds `to_write` bytes.
    let wres = unsafe { os_write(f.fd, f.read_pos, to_write as usize, f.non_blocking) };
    f.read_pos = f.buffer;
    f.write_pos = f.buffer;
    if wres != to_write {
        return if wres >= 0 {
            uv_errno_t::UV_EIO
        } else {
            wres as c_int
        };
    }
    0
}

/// Read up to `size` bytes into `ret_buf`: the number read, or an error
/// code (< 0).
///
/// # Safety
/// `fp` is a valid read-mode FileDescriptor; `ret_buf` holds `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_read(
    fp: *mut FileDescriptor,
    ret_buf: *mut c_char,
    size: usize,
) -> isize {
    // SAFETY: valid descriptor, not otherwise referenced in this function.
    let f = unsafe { &mut *fp };
    assert!(!f.wr, "file_read on a write-mode file");
    // SAFETY: read_pos <= write_pos in one buffer.
    let buffered = unsafe { f.write_pos.offset_from(f.read_pos) } as usize;
    let from_buffer = buffered.min(size);
    // SAFETY: both hold at least `from_buffer` bytes; they don't overlap.
    unsafe { core::ptr::copy_nonoverlapping(f.read_pos, ret_buf, from_buffer) };

    // SAFETY: within `ret_buf`.
    let mut buf = unsafe { ret_buf.add(from_buffer) };
    let mut read_remaining = size - from_buffer;
    if read_remaining == 0 {
        f.bytes_read += from_buffer as u64;
        // SAFETY: within the buffered data.
        f.read_pos = unsafe { f.read_pos.add(from_buffer) };
        return from_buffer as isize;
    }

    // at this point, we have consumed all of an existing buffer. restart from
    // the beginning
    f.read_pos = f.buffer;
    f.write_pos = f.buffer;

    let mut called_read = false;
    while read_remaining > 0 {
        // Allow only at most one os_read[v] call.
        if f.eof || (called_read && f.non_blocking) {
            break;
        }
        // Use readv() to fill both the target buffer and fp's buffer at once.
        let mut iov = [
            iovec {
                iov_base: buf.cast::<c_void>(),
                iov_len: read_remaining,
            },
            iovec {
                iov_base: f.write_pos.cast::<c_void>(),
                iov_len: BLOCK,
            },
        ];
        // SAFETY: both iovecs describe writable memory (the caller's buffer
        // and fp's ARENA_BLOCK_SIZE block, empty at this point).
        let r_ret = unsafe {
            os_readv(
                f.fd,
                &mut f.eof,
                iov.as_mut_ptr(),
                iov.len(),
                f.non_blocking,
            )
        };
        if r_ret > 0 {
            let r = r_ret as usize;
            if r > read_remaining {
                // SAFETY: the extra bytes landed in fp's block.
                f.write_pos = unsafe { f.write_pos.add(r - read_remaining) };
                read_remaining = 0;
            } else {
                // SAFETY: within `ret_buf`.
                buf = unsafe { buf.add(r) };
                read_remaining -= r;
            }
        } else if r_ret < 0 {
            return r_ret;
        }
        called_read = true;
    }

    f.bytes_read += (size - read_remaining) as u64;
    (size - read_remaining) as isize
}

/// Already buffered `size` bytes, in place, or NULL if not available. The
/// pointer is invalid after the next file_read.
///
/// # Safety
/// `fp` is a valid FileDescriptor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_try_read_buffered(
    fp: *mut FileDescriptor,
    size: usize,
) -> *mut c_char {
    // SAFETY: valid descriptor.
    let f = unsafe { &mut *fp };
    // SAFETY: read_pos <= write_pos in one buffer.
    if unsafe { f.write_pos.offset_from(f.read_pos) } as usize >= size {
        let ret = f.read_pos;
        // SAFETY: within the buffered data.
        f.read_pos = unsafe { f.read_pos.add(size) };
        f.bytes_read += size as u64;
        return ret;
    }
    core::ptr::null_mut()
}

/// Bytes free in fp's block (`file_space`, fileio.h).
fn file_space(f: &FileDescriptor) -> usize {
    // SAFETY: the block at `buffer` is ARENA_BLOCK_SIZE bytes.
    let end = unsafe { f.buffer.add(BLOCK) };
    // SAFETY: write_pos is within that block.
    unsafe { end.offset_from(f.write_pos) as usize }
}

/// Write `size` bytes from `buf`: the number written or an error (< 0).
///
/// # Safety
/// `fp` is a valid write-mode FileDescriptor; `buf` holds `size` bytes (may
/// be NULL if `size` is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_write(
    fp: *mut FileDescriptor,
    buf: *const c_char,
    size: usize,
) -> isize {
    // SAFETY: valid descriptor.
    assert!(unsafe { (*fp).wr }, "file_write on a read-mode file");
    // includes the trivial case of size==0
    // SAFETY: valid descriptor; the reference ends before file_flush.
    if size < file_space(unsafe { &*fp }) {
        // SAFETY: `size` bytes fit in the block.
        unsafe { append(fp, buf, size) };
        return size as isize;
    }

    // SAFETY: valid descriptor.
    let status = unsafe { file_flush(fp) };
    if status < 0 {
        return status as isize;
    }

    if size < BLOCK {
        // SAFETY: the block is empty after the flush and `size` fits.
        unsafe { append(fp, buf, size) };
        return size as isize;
    }

    // SAFETY: valid descriptor.
    let f = unsafe { &*fp };
    let (fd, non_blocking) = (f.fd, f.non_blocking);
    // SAFETY: `buf` holds `size` bytes.
    let wres = unsafe { os_write(fd, buf, size, non_blocking) };
    if wres != size as isize && wres >= 0 {
        uv_errno_t::UV_EIO as isize
    } else {
        wres
    }
}

/// Copies `size` bytes to fp's write position.
///
/// # Safety
/// They fit in fp's block; `buf` holds `size` bytes (or `size` is 0).
unsafe fn append(fp: *mut FileDescriptor, buf: *const c_char, size: usize) {
    if size == 0 {
        return;
    }
    // SAFETY: valid descriptor (caller contract).
    let f = unsafe { &mut *fp };
    // SAFETY: room checked by the caller; distinct buffers.
    unsafe { core::ptr::copy_nonoverlapping(buf, f.write_pos, size) };
    // SAFETY: still within the block.
    f.write_pos = unsafe { f.write_pos.add(size) };
}

/// Skip `size` bytes (reads and discards them): the number skipped, or an
/// error code (< 0).
///
/// # Safety
/// `fp` is a valid read-mode FileDescriptor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn file_skip(fp: *mut FileDescriptor, size: usize) -> isize {
    // SAFETY: valid descriptor, not otherwise referenced here.
    let f = unsafe { &mut *fp };
    assert!(!f.wr, "file_skip on a write-mode file");
    // SAFETY: read_pos <= write_pos in one buffer.
    let buffered = unsafe { f.write_pos.offset_from(f.read_pos) } as usize;
    let from_buffer = buffered.min(size);
    let mut skip_remaining = size - from_buffer;
    if skip_remaining == 0 {
        // SAFETY: within the buffered data.
        f.read_pos = unsafe { f.read_pos.add(from_buffer) };
        f.bytes_read += from_buffer as u64;
        return from_buffer as isize;
    }

    f.read_pos = f.buffer;
    f.write_pos = f.buffer;
    let mut called_read = false;
    while skip_remaining > 0 {
        // Allow only at most one os_read[v] call.
        if f.eof || (called_read && f.non_blocking) {
            break;
        }
        // SAFETY: fp's block holds ARENA_BLOCK_SIZE writable bytes.
        let r_ret = unsafe { os_read(f.fd, &mut f.eof, f.buffer, BLOCK, f.non_blocking) };
        if r_ret < 0 {
            return r_ret;
        } else if r_ret as usize > skip_remaining {
            // SAFETY: both offsets are within the bytes just read.
            f.read_pos = unsafe { f.buffer.add(skip_remaining) };
            // SAFETY: as above.
            f.write_pos = unsafe { f.buffer.add(r_ret as usize) };
            f.bytes_read += size as u64;
            return size as isize;
        }
        skip_remaining -= r_ret as usize;
        called_read = true;
    }

    f.bytes_read += (size - skip_remaining) as u64;
    (size - skip_remaining) as isize
}
