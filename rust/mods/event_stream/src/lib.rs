//! Rust port of `src/nvim/event/stream.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/stream.rs.h (cbindgen).
//!
//! `Stream` stays a C struct (embedded in RStream, in processes and channels):
//! its libuv handle lives inside it and must not move, and the close callback
//! recovers the stream from `handle->data`. Only the non-Windows paths are
//! ported (plan Q13).

use core::ffi::{c_int, c_void};
use core::mem::MaybeUninit;
use nvim_sys::{
    Loop, Stream, exiting, uv_close, uv_guess_handle, uv_handle_t, uv_handle_type, uv_idle_init,
    uv_is_closing, uv_loop_close, uv_loop_init, uv_loop_t, uv_pipe_init, uv_pipe_open, uv_pipe_t,
    uv_run, uv_run_mode, uv_stream_get_write_queue_size, uv_stream_set_blocking, uv_stream_t,
};

/// Sets the stream associated with `fd` to "blocking" mode. 0 on success,
/// or a libuv error code.
#[unsafe(no_mangle)]
pub extern "C" fn stream_set_blocking(fd: c_int, blocking: bool) -> c_int {
    // Private loop to avoid conflict with existing watcher(s):
    //    uv__io_stop: Assertion `loop->watchers[w->fd] == w' failed.
    let mut lp = MaybeUninit::<uv_loop_t>::uninit();
    let mut stream = MaybeUninit::<uv_pipe_t>::uninit();
    let (lp, stream) = (lp.as_mut_ptr(), stream.as_mut_ptr());
    // SAFETY: `lp` is storage for a loop, initialized here.
    unsafe { uv_loop_init(lp) };
    // SAFETY: an initialized loop; `stream` is storage for a pipe handle.
    unsafe { uv_pipe_init(lp, stream, 0) };
    // SAFETY: an initialized pipe handle.
    unsafe { uv_pipe_open(stream, fd) };
    let retval =
        // SAFETY: the opened pipe handle.
        unsafe { uv_stream_set_blocking(stream.cast::<uv_stream_t>(), c_int::from(blocking)) };
    // SAFETY: an open handle of `lp`; both stay alive until uv_loop_close.
    unsafe { uv_close(stream.cast::<uv_handle_t>(), None) };
    // SAFETY: runs the close callback; not necessary, but couldn't hurt.
    unsafe { uv_run(lp, uv_run_mode::UV_RUN_NOWAIT) };
    // SAFETY: no handles are left open on `lp`.
    unsafe { uv_loop_close(lp) };
    retval
}

/// Initialize `stream` over file descriptor `fd` (on `loop_`), or over an
/// existing libuv stream `uvstream` (then `fd < 0` and `loop_` is NULL).
///
/// # Safety
/// `stream` is writable and stays in place until closed; `loop_` is an
/// initialized Loop when `fd >= 0`; `uvstream` is NULL or a valid stream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stream_init(
    loop_: *mut Loop,
    stream: *mut Stream,
    fd: c_int,
    uvstream: *mut uv_stream_t,
) {
    // The underlying stream is either a file or an existing uv stream.
    assert!(
        if uvstream.is_null() {
            fd >= 0 && !loop_.is_null()
        } else {
            fd < 0 && loop_.is_null()
        },
        "stream_init: bad arguments"
    );
    // SAFETY: writable stream storage, not otherwise referenced here.
    let s = unsafe { &mut *stream };
    s.uvstream = uvstream;

    if fd >= 0 {
        // SAFETY: valid loop when fd >= 0 (asserted above).
        let lp = unsafe { &raw mut (*loop_).uv };
        // SAFETY: any fd may be passed.
        let type_ = unsafe { uv_guess_handle(fd) };
        s.fd = fd;

        if type_ == uv_handle_type::UV_FILE {
            // Non-blocking file reads are simulated with an idle handle that
            // reads in chunks of the ring buffer size, giving time for other
            // events to be processed between reads.
            // SAFETY: the idle handle lives inside the stream, in place.
            unsafe { uv_idle_init(lp, &raw mut s.uv.idle) };
            s.uv.idle.data = stream.cast::<c_void>();
        } else {
            assert!(
                type_ == uv_handle_type::UV_NAMED_PIPE || type_ == uv_handle_type::UV_TTY,
                "stream_init: unsupported fd type"
            );
            // SAFETY: the pipe handle lives inside the stream, in place.
            unsafe { uv_pipe_init(lp, &raw mut s.uv.pipe, 0) };
            // SAFETY: the initialized pipe handle.
            unsafe { uv_pipe_open(&raw mut s.uv.pipe, fd) };
            s.uvstream = (&raw mut s.uv.pipe).cast::<uv_stream_t>();
        }
    }

    if !s.uvstream.is_null() {
        // SAFETY: a valid libuv stream.
        unsafe { (*s.uvstream).data = stream.cast::<c_void>() };
    }

    s.fpos = 0;
    s.internal_data = core::ptr::null_mut();
    s.curmem = 0;
    s.maxmem = 0;
    s.pending_reqs = 0;
    s.write_cb = None;
    s.close_cb = None;
    s.internal_close_cb = None;
    s.closed = false;
    s.events = core::ptr::null_mut();
}

/// Close `stream` now, or once its pending requests finish.
///
/// # Safety
/// `stream` was initialized with stream_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stream_may_close(stream: *mut Stream) {
    // SAFETY: valid stream; the reference ends before stream_close_handle.
    let s = unsafe { &mut *stream };
    if s.closed {
        return;
    }
    nvim_sys::dlog!("stream_may_close", "closing Stream: {:p}", stream);
    s.closed = true;

    if s.pending_reqs == 0 {
        // SAFETY: valid stream.
        unsafe { stream_close_handle(stream) };
    } // Else: rstream.c:read_event() or wstream.c:write_cb() will call stream_close_handle().
}

/// Close the libuv handle of `stream` (calls before_close_cb first).
///
/// # Safety
/// `stream` was initialized with stream_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stream_close_handle(stream: *mut Stream) {
    // SAFETY: valid stream.
    let uvstream = unsafe { (*stream).uvstream };
    let handle: *mut uv_handle_t = if uvstream.is_null() {
        // SAFETY: a file stream uses the idle handle inside the stream.
        unsafe { (&raw mut (*stream).uv.idle).cast::<uv_handle_t>() }
    } else {
        // SAFETY: `exiting` is a main-thread C global.
        let exiting_now = unsafe { exiting };
        // Unwritten bytes are expected while exiting (force-closed streams).
        // SAFETY: a valid libuv stream.
        if !exiting_now && unsafe { uv_stream_get_write_queue_size(uvstream) } > 0 {
            nvim_sys::ilog!(
                "stream_close_handle",
                "closed Stream ({:p}) with {} unwritten bytes",
                stream,
                // SAFETY: as above.
                unsafe { uv_stream_get_write_queue_size(uvstream) }
            );
        }
        uvstream.cast::<uv_handle_t>()
    };

    // SAFETY: valid stream; the reference ends before the callback.
    let s = unsafe { &*stream };
    let (before, data) = (s.before_close_cb, s.close_cb_data);
    if let Some(before) = before {
        // SAFETY: valid stream; no reference is held across the callback.
        unsafe { (*stream).pending_reqs += 1 };
        // SAFETY: the stream's own callback.
        unsafe { before(stream, data) };
        // SAFETY: still valid (pending_reqs keeps it from being closed).
        unsafe { (*stream).pending_reqs -= 1 };
    }
    // SAFETY: an initialized handle.
    if unsafe { uv_is_closing(handle) } == 0 {
        // SAFETY: an open handle; the callback matches uv_close_cb.
        unsafe { uv_close(handle, Some(close_cb)) };
    }
}

unsafe extern "C" fn close_cb(handle: *mut uv_handle_t) {
    // SAFETY: libuv passes the closed handle.
    let stream = unsafe { (*handle).data }.cast::<Stream>();
    // Check if handle->data is NULL here, in case this callback is called
    // between the handle's initialization and stream_init().
    if stream.is_null() {
        return;
    }
    // SAFETY: a stream set up by stream_init; the reference ends before
    // the callback.
    let s = unsafe { &*stream };
    let (close, data) = (s.close_cb, s.close_cb_data);
    if let Some(close) = close {
        // SAFETY: the stream's close callback.
        unsafe { close(stream, data) };
    }
    // SAFETY: still valid: the close_cb above must not free a stream that
    // has an internal_close_cb (as in C, which reads it after the call).
    let s = unsafe { &*stream };
    let (internal, idata) = (s.internal_close_cb, s.internal_data);
    if let Some(internal) = internal {
        // SAFETY: the stream's internal close callback.
        unsafe { internal(stream, idata) };
    }
}
