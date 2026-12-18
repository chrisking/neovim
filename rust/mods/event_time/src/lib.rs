//! Rust port of `src/nvim/event/time.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/time.rs.h (cbindgen).
//!
//! The uv_timer_t is embedded in the C `TimeWatcher` and must not move; libuv
//! hands it back to the callbacks, which recover the watcher from
//! `handle->data`. Expiry and close are delivered as events on
//! `watcher->events` (or run at once if it is NULL), as in C.

use core::ffi::c_void;
use nvim_sys::event::create_event;
use nvim_sys::{
    Loop, TimeWatcher, multiqueue_empty, time_cb, uv_close, uv_handle_t, uv_timer_init,
    uv_timer_start, uv_timer_stop, uv_timer_t, uv_update_time,
};

/// Initialize `watcher` on `loop_` with user `data`.
///
/// # Safety
/// `loop_` is an initialized Loop; `watcher` is writable and stays in place
/// until it is closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_watcher_init(
    loop_: *mut Loop,
    watcher: *mut TimeWatcher,
    data: *mut c_void,
) {
    // SAFETY: valid loop (caller contract), not otherwise referenced here.
    let lp = unsafe { &mut *loop_ };
    // SAFETY: writable watcher storage, not otherwise referenced here.
    let w = unsafe { &mut *watcher };
    // SAFETY: an initialized loop; `w.uv` stays in place until closed.
    unsafe { uv_timer_init(&raw mut lp.uv, &raw mut w.uv) };
    w.uv.data = watcher.cast::<c_void>();
    w.data = data;
    w.events = lp.fast_events;
    w.blockable = false;
}

/// Start `watcher`: `cb` after `timeout` ms, then every `repeat` ms.
///
/// # Safety
/// `watcher` was initialized with time_watcher_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_watcher_start(
    watcher: *mut TimeWatcher,
    cb: time_cb,
    timeout: u64,
    repeat: u64,
) {
    // SAFETY: valid watcher.
    let w = unsafe { &mut *watcher };
    w.cb = cb;
    // Count `timeout` starting now. If the loop was blocked, the cached time
    // would be stale.
    // SAFETY: the timer belongs to a live loop.
    unsafe { uv_update_time(w.uv.loop_) };
    // SAFETY: an initialized timer; the callback matches uv_timer_cb.
    unsafe { uv_timer_start(&raw mut w.uv, Some(time_watcher_cb), timeout, repeat) };
}

/// Stop `watcher`.
///
/// # Safety
/// `watcher` was initialized with time_watcher_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_watcher_stop(watcher: *mut TimeWatcher) {
    // SAFETY: an initialized timer.
    let w = unsafe { &mut *watcher };
    // SAFETY: an initialized handle.
    unsafe { uv_timer_stop(&raw mut w.uv) };
}

/// Close `watcher`; `cb` (may be NULL) is called once it is closed.
///
/// # Safety
/// `watcher` was initialized and is not closed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_watcher_close(watcher: *mut TimeWatcher, cb: time_cb) {
    // SAFETY: valid watcher.
    let w = unsafe { &mut *watcher };
    w.close_cb = cb;
    // SAFETY: an initialized, open handle; the callback matches uv_close_cb.
    unsafe { uv_close((&raw mut w.uv).cast::<uv_handle_t>(), Some(close_cb)) };
}

unsafe extern "C" fn time_event(argv: *mut *mut c_void) {
    // SAFETY: `argv` is a valid event argv; argv[0] is the watcher queued by time_watcher_cb.
    let watcher = unsafe { *argv }.cast::<TimeWatcher>();
    // SAFETY: the watcher stays valid until its close event has run.
    let w = unsafe { &*watcher };
    let (cb, data) = (w.cb, w.data);
    if let Some(cb) = cb {
        // SAFETY: the user callback with its watcher and data.
        unsafe { cb(watcher, data) };
    }
}

unsafe extern "C" fn time_watcher_cb(handle: *mut uv_timer_t) {
    // SAFETY: `data` was set to the watcher in time_watcher_init.
    let watcher = unsafe { (*handle).data }.cast::<TimeWatcher>();
    // SAFETY: valid watcher.
    let w = unsafe { &*watcher };
    let (blockable, events) = (w.blockable, w.events);
    // SAFETY: `events` is a valid queue when blockable timers are used.
    if blockable && !unsafe { multiqueue_empty(events) } {
        // the timer blocked and there already is an unprocessed event waiting
        return;
    }
    // SAFETY: the watcher outlives the event (it is closed through an event too).
    unsafe { create_event(events, time_event, &[watcher.cast::<c_void>()]) };
}

unsafe extern "C" fn close_event(argv: *mut *mut c_void) {
    // SAFETY: `argv` is a valid event argv; argv[0] is the watcher queued by close_cb.
    let watcher = unsafe { *argv }.cast::<TimeWatcher>();
    // SAFETY: valid until the user's close callback frees it.
    let w = unsafe { &*watcher };
    let (cb, data) = (w.close_cb, w.data);
    if let Some(cb) = cb {
        // SAFETY: the user's close callback.
        unsafe { cb(watcher, data) };
    }
}

unsafe extern "C" fn close_cb(handle: *mut uv_handle_t) {
    // SAFETY: `data` was set to the watcher in time_watcher_init.
    let watcher = unsafe { (*handle).data }.cast::<TimeWatcher>();
    // SAFETY: valid watcher.
    let w = unsafe { &*watcher };
    let (close, events) = (w.close_cb, w.events);
    if close.is_some() {
        // SAFETY: the watcher stays valid until close_event runs.
        unsafe { create_event(events, close_event, &[watcher.cast::<c_void>()]) };
    }
}
