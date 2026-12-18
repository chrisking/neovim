//! Rust port of `src/nvim/event/wstream.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/wstream.rs.h (cbindgen).
//!
//! Writes to a `Stream`: synchronous uv_fs_write for files, queued uv_write
//! requests otherwise. `WBuffer` (a refcounted, finalizer-freed buffer) and
//! `Stream` stay C structs; the per-request `WRequest` is private to this
//! file and allocated with xmalloc as before.

use core::ffi::{c_char, c_int, c_void};
use core::mem::MaybeUninit;
use nvim_mod_event_stream::{stream_close_handle, stream_init};
use nvim_sys::{
    Loop, Stream, WBuffer, stream_write_cb, uv_buf_t, uv_errno_t, uv_fs_req_cleanup, uv_fs_t,
    uv_fs_write, uv_stream_t, uv_write, uv_write_t, wbuffer_data_finalizer, xfree, xmalloc,
};

/// 1024 * 1024 * 2000 bytes, as in C.
const DEFAULT_MAXMEM: usize = 1024 * 1024 * 2000;

/// One queued write.
#[repr(C)]
struct WRequest {
    stream: *mut Stream,
    buffer: *mut WBuffer,
    uv_req: uv_write_t,
}

/// Initialize `stream` for writing to file descriptor `fd`.
///
/// # Safety
/// As stream_init with `fd >= 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wstream_init_fd(
    loop_: *mut Loop,
    stream: *mut Stream,
    fd: c_int,
    maxmem: usize,
) {
    // SAFETY: caller contract.
    unsafe { stream_init(loop_, stream, fd, core::ptr::null_mut()) };
    // SAFETY: initialized just above.
    unsafe { wstream_init(stream, maxmem) };
}

/// Initialize `stream` for writing to the libuv stream `uvstream`.
///
/// # Safety
/// As stream_init with a libuv stream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wstream_init_stream(
    stream: *mut Stream,
    uvstream: *mut uv_stream_t,
    maxmem: usize,
) {
    // SAFETY: caller contract.
    unsafe { stream_init(core::ptr::null_mut(), stream, -1, uvstream) };
    // SAFETY: initialized just above.
    unsafe { wstream_init(stream, maxmem) };
}

/// Set the write memory limit of `stream` (0: the default).
///
/// # Safety
/// `stream` is a valid Stream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wstream_init(stream: *mut Stream, maxmem: usize) {
    // SAFETY: valid stream.
    let s = unsafe { &mut *stream };
    s.maxmem = if maxmem != 0 { maxmem } else { DEFAULT_MAXMEM };
}

/// Sets the callback for completed write requests (in flight ones too).
///
/// # Safety
/// `stream` is a valid Stream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wstream_set_write_cb(
    stream: *mut Stream,
    cb: stream_write_cb,
    data: *mut c_void,
) {
    // SAFETY: valid stream.
    let s = unsafe { &mut *stream };
    s.write_cb = cb;
    s.cb_data = data;
}

/// Queues `buffer` for writing to `stream`: 0, or a libuv error code (then
/// the buffer reference is released and no write callback will fire). Fails
/// if the stream already holds more than `maxmem` unwritten bytes.
///
/// # Safety
/// `stream` is a valid, open write Stream; `buffer` is a valid WBuffer whose
/// reference passes to this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wstream_write(stream: *mut Stream, buffer: *mut WBuffer) -> c_int {
    // SAFETY: valid stream; the reference is not used across callbacks.
    let s = unsafe { &mut *stream };
    assert!(
        s.maxmem != 0,
        "wstream_write: stream not initialized for writing"
    );
    // This should not be called after a stream was freed
    assert!(!s.closed, "wstream_write on a closed stream");

    // SAFETY: valid buffer.
    let (data, size) = {
        // SAFETY: valid buffer.
        let b = unsafe { &*buffer };
        (b.data, b.size)
    };
    let uvbuf = uv_buf_t {
        base: data,
        len: size,
    };

    if s.uvstream.is_null() {
        // Synchronous write
        let mut req = MaybeUninit::<uv_fs_t>::uninit();
        // SAFETY: a file stream uses the `idle` member of the handle union.
        let loop_ = unsafe { s.uv.idle.loop_ };
        // SAFETY: the stream's live loop; the request is filled in
        // synchronously (no callback).
        let err = unsafe { uv_fs_write(loop_, req.as_mut_ptr(), s.fd, &uvbuf, 1, s.fpos, None) };
        // SAFETY: uv_fs_write initialized the request.
        let result = unsafe { (*req.as_ptr()).result };
        // SAFETY: as above.
        unsafe { uv_fs_req_cleanup(req.as_mut_ptr()) };

        // SAFETY: the caller's reference to `buffer`.
        unsafe { wstream_release_wbuffer(buffer) };

        assert!(s.write_cb.is_none(), "file streams have no write callback");

        s.fpos += result.max(0) as i64;
        return if result > 0 {
            0
        } else if err != 0 {
            err
        } else {
            uv_errno_t::UV_UNKNOWN
        };
    }

    let err = if s.curmem > s.maxmem {
        uv_errno_t::UV_ENOMEM
    } else {
        s.curmem += size;

        // SAFETY: xmalloc returns storage for a WRequest or exits.
        let req = unsafe { xmalloc(core::mem::size_of::<WRequest>()) }.cast::<WRequest>();
        // SAFETY: all-zero is a valid uv_write_t (plain C data); C leaves it
        // for uv_write to fill in.
        let uv_req: uv_write_t = unsafe { core::mem::zeroed() };
        // SAFETY: `req` is fresh, suitably aligned storage (xmalloc).
        unsafe {
            req.write(WRequest {
                stream,
                buffer,
                uv_req,
            })
        };
        // SAFETY: initialized just above.
        let r = unsafe { &mut *req };
        r.uv_req.data = req.cast::<c_void>();
        let uv_req = &raw mut r.uv_req;
        // SAFETY: an open libuv stream; `req` stays alive until write_cb.
        let err = unsafe { uv_write(uv_req, s.uvstream, &uvbuf, 1, Some(write_cb)) };
        if err == 0 {
            s.pending_reqs += 1;
            return 0;
        }
        // SAFETY: not queued, so ours to free.
        unsafe { xfree(req.cast::<c_void>()) };
        err
    };

    // SAFETY: the caller's reference to `buffer`.
    unsafe { wstream_release_wbuffer(buffer) };
    assert!(err != 0);
    err
}

/// A WBuffer for `size` bytes at `data`, freed (with `cb(data)`) once its
/// `refcount` references are released.
///
/// # Safety
/// `data` holds `size` bytes until `cb` frees it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wstream_new_buffer(
    data: *mut c_char,
    size: usize,
    refcount: usize,
    cb: wbuffer_data_finalizer,
) -> *mut WBuffer {
    // SAFETY: xmalloc returns storage for a WBuffer or exits.
    let rv = unsafe { xmalloc(core::mem::size_of::<WBuffer>()) }.cast::<WBuffer>();
    // SAFETY: fresh storage.
    unsafe {
        rv.write(WBuffer {
            size,
            refcount,
            data,
            cb,
        })
    };
    rv
}

unsafe extern "C" fn write_cb(req: *mut uv_write_t, status: c_int) {
    // SAFETY: `data` was set to the WRequest in wstream_write.
    let data = unsafe { (*req).data }.cast::<WRequest>();
    let (stream, buffer) = {
        // SAFETY: a live WRequest.
        let r = unsafe { &*data };
        (r.stream, r.buffer)
    };

    // SAFETY: the buffer is live until released below.
    let size = unsafe { (*buffer).size };
    // SAFETY: the stream outlives its pending requests.
    unsafe { (*stream).curmem -= size };

    // SAFETY: this request's reference.
    unsafe { wstream_release_wbuffer(buffer) };

    let (cb, cb_data) = {
        // SAFETY: valid stream; the reference ends before the callback.
        let s = unsafe { &*stream };
        (s.write_cb, s.cb_data)
    };
    if let Some(cb) = cb {
        // SAFETY: the stream's write callback.
        unsafe { cb(stream, cb_data, status) };
    }

    // SAFETY: still valid: pending_reqs > 0 keeps the stream open.
    unsafe { (*stream).pending_reqs -= 1 };

    let (closed, pending) = {
        // SAFETY: valid stream.
        let s = unsafe { &*stream };
        (s.closed, s.pending_reqs)
    };
    if closed && pending == 0 {
        // Last pending write; free the stream.
        // SAFETY: a closed stream with no pending requests.
        unsafe { stream_close_handle(stream) };
    }

    // SAFETY: xmalloc'd in wstream_write; libuv is done with it.
    unsafe { xfree(data.cast::<c_void>()) };
}

/// Release one reference to `buffer`; frees it (and its data, via its
/// finalizer) when the last one goes.
///
/// # Safety
/// `buffer` is a valid WBuffer with a reference held by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wstream_release_wbuffer(buffer: *mut WBuffer) {
    // SAFETY: valid buffer.
    let b = unsafe { &mut *buffer };
    b.refcount -= 1;
    if b.refcount == 0 {
        if let Some(cb) = b.cb {
            // SAFETY: the buffer's finalizer for its own data.
            unsafe { cb(b.data.cast::<c_void>()) };
        }
        // SAFETY: xmalloc'd by wstream_new_buffer.
        unsafe { xfree(buffer.cast::<c_void>()) };
    }
}
