//! Rust port of `src/nvim/event/rstream.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/rstream.rs.h (cbindgen).
//!
//! Reads from a `Stream` into one arena block (`ARENA_BLOCK_SIZE` bytes):
//! libuv reads for pipes, sockets and ttys, synchronous `uv_fs_read` from an
//! idle callback for regular files. Data is handed to `read_cb` from an
//! event on the stream's queue; a full buffer pauses reading until the
//! consumer makes room.

use core::ffi::{c_char, c_void};
use core::mem::MaybeUninit;
use nvim_mod_event_stream::{stream_close_handle, stream_init, stream_may_close};
use nvim_sys::event::create_event;
use nvim_sys::{
    ARENA_BLOCK_SIZE, Loop, RStream, Stream, alloc_block, free_block, stream_read_cb, uv_buf_t,
    uv_errno_t, uv_fs_read, uv_fs_req_cleanup, uv_fs_t, uv_handle_t, uv_handle_type, uv_idle_start,
    uv_idle_stop, uv_idle_t, uv_read_start, uv_read_stop, uv_stream_t,
};

const BLOCK: usize = ARENA_BLOCK_SIZE as usize;

/// Initialize `stream` for reading from file descriptor `fd`.
///
/// # Safety
/// As stream_init with `fd >= 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_init_fd(loop_: *mut Loop, stream: *mut RStream, fd: i32) {
    // SAFETY: caller contract.
    unsafe { stream_init(loop_, stream.cast::<Stream>(), fd, core::ptr::null_mut()) };
    // SAFETY: initialized just above.
    unsafe { rstream_init(stream) };
}

/// Initialize `stream` for reading from the libuv stream `uvstream`.
///
/// # Safety
/// As stream_init with a libuv stream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_init_stream(stream: *mut RStream, uvstream: *mut uv_stream_t) {
    // SAFETY: caller contract.
    unsafe { stream_init(core::ptr::null_mut(), stream.cast::<Stream>(), -1, uvstream) };
    // SAFETY: initialized just above.
    unsafe { rstream_init(stream) };
}

/// Set up the read side of an initialized `stream`.
///
/// # Safety
/// `stream` is a valid RStream whose `s` was set up by stream_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_init(stream: *mut RStream) {
    // SAFETY: alloc_block returns an ARENA_BLOCK_SIZE block or exits.
    let buffer = unsafe { alloc_block() }.cast::<c_char>();
    // SAFETY: valid stream.
    let r = unsafe { &mut *stream };
    r.read_cb = None;
    r.num_bytes = 0;
    r.buffer = buffer;
    r.read_pos = buffer;
    r.write_pos = buffer;
    r.s.close_cb = Some(rstream_close_cb);
    r.s.close_cb_data = stream.cast::<c_void>();
}

/// Start reading, without changing `want_read`.
///
/// # Safety
/// `stream` is a valid, initialized RStream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_start_inner(stream: *mut RStream) {
    // SAFETY: valid stream.
    let s = unsafe { &mut (*stream).s };
    if !s.uvstream.is_null() {
        // SAFETY: an initialized libuv stream whose data is this RStream.
        unsafe { uv_read_start(s.uvstream, Some(alloc_cb), Some(read_cb)) };
    } else {
        // A file stream: `idle` is the live member of the handle union.
        let idle = &raw mut s.uv.idle;
        // SAFETY: an initialized idle handle whose data is this RStream.
        unsafe { uv_idle_start(idle, Some(fread_idle_cb)) };
    }
}

/// Starts watching for events from a `Stream` instance.
///
/// @param stream The `Stream` instance
///
/// # Safety
/// `stream` is a valid, initialized RStream; `cb` accepts `data`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_start(
    stream: *mut RStream,
    cb: stream_read_cb,
    data: *mut c_void,
) {
    // SAFETY: valid stream.
    let r = unsafe { &mut *stream };
    r.read_cb = cb;
    r.s.cb_data = data;
    r.want_read = true;
    if !r.paused_full {
        // SAFETY: as above.
        unsafe { rstream_start_inner(stream) };
    }
}

/// Stops watching for events from a `Stream` instance.
///
/// @param stream The `Stream` instance
///
/// # Safety
/// `stream` is a valid, initialized RStream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_stop_inner(stream: *mut RStream) {
    // SAFETY: valid stream.
    let s = unsafe { &mut (*stream).s };
    if !s.uvstream.is_null() {
        // SAFETY: an initialized libuv stream.
        unsafe { uv_read_stop(s.uvstream) };
    } else {
        // A file stream: `idle` is the live member of the handle union.
        let idle = &raw mut s.uv.idle;
        // SAFETY: an initialized idle handle.
        unsafe { uv_idle_stop(idle) };
    }
}

/// Stops watching for events from a `Stream` instance.
///
/// @param stream The `Stream` instance
///
/// # Safety
/// `stream` is a valid, initialized RStream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_stop(stream: *mut RStream) {
    // SAFETY: caller contract.
    unsafe { rstream_stop_inner(stream) };
    // SAFETY: valid stream.
    unsafe { (*stream).want_read = false };
}

// Callbacks used by libuv

/// Free space at the end of the buffer.
fn rstream_space(r: &RStream) -> usize {
    // buffer + ARENA_BLOCK_SIZE - write_pos; write_pos stays in the block.
    BLOCK - (r.write_pos as usize - r.buffer as usize)
}

/// Called by libuv to allocate memory for reading.
unsafe extern "C" fn alloc_cb(handle: *mut uv_handle_t, _suggested: usize, buf: *mut uv_buf_t) {
    // SAFETY: the handle's data is its RStream.
    let data = unsafe { (*handle).data };
    // SAFETY: as above.
    let r = unsafe { &*data.cast::<RStream>() };
    let space = rstream_space(r);
    // SAFETY: libuv passes a writable uv_buf_t.
    unsafe {
        buf.write(uv_buf_t {
            base: r.write_pos,
            len: space,
        })
    };
}

/// Callback invoked by libuv after it copies the data into the buffer provided
/// by `alloc_cb`. This is also called on EOF or when `alloc_cb` returns a
/// 0-length buffer.
unsafe extern "C" fn read_cb(uvstream: *mut uv_stream_t, cnt: isize, _buf: *const uv_buf_t) {
    // SAFETY: the libuv stream's data is its RStream.
    let stream = unsafe { (*uvstream).data }.cast::<RStream>();

    if cnt <= 0 {
        // cnt == 0 means libuv asked for a buffer and decided it wasn't needed:
        // http://docs.libuv.org/en/latest/stream.html#c.uv_read_start.
        //
        // We don't need to do anything with the buffer because the next call
        // to `alloc_cb` will return the same unused pointer (`rbuffer_produced`
        // won't be called)
        // SAFETY: a live libuv stream.
        let ty = unsafe { (*uvstream).type_ };
        if cnt == uv_errno_t::UV_ENOBUFS as isize || cnt == 0 {
            return;
        } else if cnt == uv_errno_t::UV_EOF as isize && ty == uv_handle_type::UV_TTY {
            // The TTY driver might signal EOF without closing the stream
            // SAFETY: a live RStream.
            unsafe { invoke_read_cb(stream, true) };
        } else {
            #[cfg(debug_assertions)]
            {
                // SAFETY: a libuv error code; static strings.
                let name = unsafe { nvim_sys::uv_err_name(cnt as i32) };
                // SAFETY: as above.
                let msg = unsafe { nvim_sys::uv_strerror(cnt as i32) };
                // SAFETY: libuv returns NUL-terminated strings.
                let name = unsafe { core::ffi::CStr::from_ptr(name) };
                // SAFETY: as above.
                let msg = unsafe { core::ffi::CStr::from_ptr(msg) };
                nvim_sys::dlog!(
                    "read_cb",
                    "closing Stream ({:p}): {} ({})",
                    stream,
                    name.to_string_lossy(),
                    msg.to_string_lossy()
                );
            }
            // Read error or EOF, either way stop the stream and invoke the callback
            // with eof == true
            // SAFETY: a live libuv stream.
            unsafe { uv_read_stop(uvstream) };
            // SAFETY: a live RStream.
            unsafe { invoke_read_cb(stream, true) };
        }
        return;
    }

    // at this point we're sure that cnt is positive, no error occurred
    {
        // SAFETY: a live RStream; the reference ends before the callback.
        let r = unsafe { &mut *stream };
        let nread = cnt as usize;
        r.num_bytes += nread;
        r.write_pos = r.write_pos.wrapping_add(nread);
    }
    // SAFETY: a live RStream.
    unsafe { invoke_read_cb(stream, false) };
}

/// Called by the by the 'idle' handle to emulate a reading event
///
/// Idle callbacks are invoked once per event loop:
///  - to perform some very low priority activity.
///  - to keep the loop "alive" (so there is always an event to process)
unsafe extern "C" fn fread_idle_cb(handle: *mut uv_idle_t) {
    let mut req = MaybeUninit::<uv_fs_t>::uninit();
    // SAFETY: a live idle handle.
    let h = unsafe { &*handle };
    let (stream, loop_) = (h.data.cast::<RStream>(), h.loop_);
    let result = {
        // SAFETY: the idle handle's data is its RStream.
        let r = unsafe { &mut *stream };
        let space = rstream_space(r);
        r.uvbuf.base = r.write_pos;
        r.uvbuf.len = space;

        // Synchronous read
        // SAFETY: the stream's loop and fd; `uvbuf` covers the free space.
        unsafe { uv_fs_read(loop_, req.as_mut_ptr(), r.s.fd, &r.uvbuf, 1, r.s.fpos, None) };

        // SAFETY: uv_fs_read initialized the request.
        let result = unsafe { (*req.as_ptr()).result };
        // SAFETY: as above.
        unsafe { uv_fs_req_cleanup(req.as_mut_ptr()) };

        if result <= 0 {
            // A file stream: `idle` is the live member of the handle union.
            let idle = &raw mut r.s.uv.idle;
            // SAFETY: the running idle handle.
            unsafe { uv_idle_stop(idle) };
        } else {
            // no errors (req.result (ssize_t) is positive), it's safe to use.
            r.write_pos = r.write_pos.wrapping_add(result as usize);
            r.s.fpos += result as i64;
        }
        result
    };
    // SAFETY: a live RStream.
    unsafe { invoke_read_cb(stream, result <= 0) };
}

unsafe extern "C" fn read_event(argv: *mut *mut c_void) {
    // SAFETY: argv[0] is the RStream passed to create_event.
    let stream = unsafe { *argv }.cast::<RStream>();
    // SAFETY: a live RStream (pending_reqs keeps it open).
    let r = unsafe { &mut *stream };
    r.pending_read = false;
    if let Some(cb) = r.read_cb {
        // SAFETY: a live RStream.
        let available = unsafe { rstream_available(stream) };
        let (read_pos, cb_data, did_eof) = (r.read_pos, r.s.cb_data, r.did_eof);
        // SAFETY: the stream's read callback; `available` bytes at read_pos.
        let consumed = unsafe { cb(stream, read_pos, available, cb_data, did_eof) };
        assert!(consumed <= available);
        // SAFETY: a live RStream.
        unsafe { rstream_consume(stream, consumed) };
    }
    // SAFETY: a live RStream; re-borrowed after the callback.
    let s = unsafe { &mut (*stream).s };
    s.pending_reqs -= 1;
    if s.closed && s.pending_reqs == 0 {
        // Last pending read; free the stream.
        // SAFETY: a closed stream with no pending requests.
        unsafe { stream_close_handle(s) };
    }
}

/// Number of unconsumed bytes in the buffer.
///
/// # Safety
/// `stream` is a valid, initialized RStream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_available(stream: *mut RStream) -> usize {
    // SAFETY: valid stream.
    let r = unsafe { &*stream };
    r.write_pos as usize - r.read_pos as usize
}

/// Mark `consumed` bytes as read; moves the rest to the start of the buffer
/// and resumes a reader paused on a full buffer.
///
/// # Safety
/// `stream` is a valid, initialized RStream; `consumed` at most
/// rstream_available.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_consume(stream: *mut RStream, consumed: usize) {
    // SAFETY: valid stream.
    let r = unsafe { &mut *stream };
    r.read_pos = r.read_pos.wrapping_add(consumed);
    let remaining = r.write_pos as usize - r.read_pos as usize;
    if remaining > 0 && r.read_pos > r.buffer {
        // SAFETY: both ranges lie in the stream's block; copy handles overlap.
        unsafe { core::ptr::copy(r.read_pos, r.buffer, remaining) };
        r.read_pos = r.buffer;
        r.write_pos = r.buffer.wrapping_add(remaining);
    } else if remaining == 0 {
        r.read_pos = r.buffer;
        r.write_pos = r.buffer;
    }

    if r.want_read && r.paused_full && rstream_space(r) != 0 {
        assert!(r.read_cb.is_some());
        r.paused_full = false;
        // SAFETY: valid stream.
        unsafe { rstream_start_inner(stream) };
    }
}

unsafe fn invoke_read_cb(stream: *mut RStream, eof: bool) {
    // SAFETY: a live RStream.
    let r = unsafe { &mut *stream };
    r.did_eof |= eof;

    if rstream_space(r) == 0 {
        // SAFETY: as above.
        unsafe { rstream_stop_inner(stream) };
        // SAFETY: as above; re-borrowed after the call.
        unsafe { (*stream).paused_full = true };
    }

    // SAFETY: as above.
    let r = unsafe { &mut *stream };
    // we cannot use pending_reqs as a socket can have both pending reads and writes
    if r.pending_read {
        return;
    }

    // Don't let the stream be closed before the event is processed.
    r.s.pending_reqs += 1;
    r.pending_read = true;
    let events = r.s.events;
    // SAFETY: the stream's queue (or NULL: run now); argv[0] is the stream.
    unsafe { create_event(events, read_event, &[stream.cast::<c_void>()]) };
}

unsafe extern "C" fn rstream_close_cb(s: *mut Stream, data: *mut c_void) {
    let stream = data.cast::<RStream>();
    assert!(!stream.is_null() && s == stream.cast::<Stream>());
    // SAFETY: the RStream being closed.
    let buffer = unsafe { (*stream).buffer };
    if !buffer.is_null() {
        // SAFETY: allocated by alloc_block in rstream_init.
        unsafe { free_block(buffer.cast::<c_void>()) };
    }
}

/// Close `stream` once its pending requests are done.
///
/// # Safety
/// As stream_may_close.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rstream_may_close(stream: *mut RStream) {
    // SAFETY: caller contract.
    unsafe { stream_may_close(stream.cast::<Stream>()) };
}

// `s` is the first member, so an RStream pointer is also its Stream pointer.
const _: () = assert!(core::mem::offset_of!(RStream, s) == 0);
