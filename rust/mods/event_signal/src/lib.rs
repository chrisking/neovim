//! Rust port of `src/nvim/event/signal.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/signal.rs.h (cbindgen).
//!
//! The uv_signal_t is embedded in the C `SignalWatcher` and must not move;
//! the callbacks recover the watcher from `handle->data`. A signal is
//! delivered as an event on `watcher->events` (or at once if NULL); the close
//! callback runs directly from libuv, as in C.

use core::ffi::{c_int, c_void};
use nvim_sys::event::create_event;
use nvim_sys::{
    Loop, SignalWatcher, signal_cb, signal_close_cb, uv_close, uv_handle_t, uv_signal_init,
    uv_signal_start, uv_signal_stop, uv_signal_t,
};

/// Initialize `watcher` on `loop_` with user `data`.
///
/// # Safety
/// `loop_` is an initialized Loop; `watcher` is writable and stays in place
/// until it is closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signal_watcher_init(
    loop_: *mut Loop,
    watcher: *mut SignalWatcher,
    data: *mut c_void,
) {
    // SAFETY: valid loop (caller contract), not otherwise referenced here.
    let lp = unsafe { &mut *loop_ };
    // SAFETY: writable watcher storage, not otherwise referenced here.
    let w = unsafe { &mut *watcher };
    // SAFETY: an initialized loop; `w.uv` stays in place until closed.
    unsafe { uv_signal_init(&raw mut lp.uv, &raw mut w.uv) };
    w.uv.data = watcher.cast::<c_void>();
    w.data = data;
    w.cb = None;
    w.events = lp.fast_events;
}

/// Start watching `signum`, calling `cb`.
///
/// # Safety
/// `watcher` was initialized with signal_watcher_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signal_watcher_start(
    watcher: *mut SignalWatcher,
    cb: signal_cb,
    signum: c_int,
) {
    // SAFETY: valid watcher.
    let w = unsafe { &mut *watcher };
    w.cb = cb;
    // SAFETY: an initialized handle; the callback matches uv_signal_cb.
    unsafe { uv_signal_start(&raw mut w.uv, Some(signal_watcher_cb), signum) };
}

/// Stop `watcher`.
///
/// # Safety
/// `watcher` was initialized with signal_watcher_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signal_watcher_stop(watcher: *mut SignalWatcher) {
    // SAFETY: an initialized handle.
    let w = unsafe { &mut *watcher };
    // SAFETY: an initialized handle.
    unsafe { uv_signal_stop(&raw mut w.uv) };
}

/// Close `watcher`; `cb` (may be NULL) is called once it is closed.
///
/// # Safety
/// `watcher` was initialized and is not closed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signal_watcher_close(watcher: *mut SignalWatcher, cb: signal_close_cb) {
    // SAFETY: valid watcher.
    let w = unsafe { &mut *watcher };
    w.close_cb = cb;
    // SAFETY: an initialized, open handle; the callback matches uv_close_cb.
    unsafe { uv_close((&raw mut w.uv).cast::<uv_handle_t>(), Some(close_cb)) };
}

unsafe extern "C" fn signal_event(argv: *mut *mut c_void) {
    // SAFETY: `argv` is a valid event argv; argv[0] is the watcher queued by signal_watcher_cb.
    let watcher = unsafe { *argv }.cast::<SignalWatcher>();
    // SAFETY: the watcher is valid while it is open.
    let w = unsafe { &*watcher };
    let (cb, signum, data) = (w.cb, w.uv.signum, w.data);
    if let Some(cb) = cb {
        // SAFETY: the user callback.
        unsafe { cb(watcher, signum, data) };
    }
}

unsafe extern "C" fn signal_watcher_cb(handle: *mut uv_signal_t, _signum: c_int) {
    // SAFETY: `data` was set to the watcher in signal_watcher_init.
    let watcher = unsafe { (*handle).data }.cast::<SignalWatcher>();
    // SAFETY: valid watcher.
    let w = unsafe { &*watcher };
    let events = w.events;
    // SAFETY: the watcher outlives the queued event.
    unsafe { create_event(events, signal_event, &[watcher.cast::<c_void>()]) };
}

unsafe extern "C" fn close_cb(handle: *mut uv_handle_t) {
    // SAFETY: `data` was set to the watcher in signal_watcher_init.
    let watcher = unsafe { (*handle).data }.cast::<SignalWatcher>();
    // SAFETY: valid watcher.
    let w = unsafe { &*watcher };
    let (cb, data) = (w.close_cb, w.data);
    if let Some(cb) = cb {
        // SAFETY: the user's close callback.
        unsafe { cb(watcher, data) };
    }
}
