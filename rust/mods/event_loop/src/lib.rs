//! Rust port of `src/nvim/event/loop.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/loop.rs.h (cbindgen).
//!
//! The event loop wrapper: a libuv loop plus the `events`, `fast_events` and
//! `thread_events` queues, the poll timer and the cross-thread async handle.

use core::ffi::c_void;
use nvim_mod_os_time::os_hrtime;
use nvim_sys::{
    Event, Loop, MultiQueue, NS_PER_SEC, log_uv_handles, multiqueue_free, multiqueue_move_events,
    multiqueue_new, multiqueue_new_child, multiqueue_process_events, multiqueue_purge_events,
    multiqueue_put_event, multiqueue_size, uv_async_init, uv_async_send, uv_async_t, uv_close,
    uv_errno_t, uv_handle_t, uv_is_closing, uv_loop_close, uv_loop_init, uv_mutex_destroy,
    uv_mutex_init, uv_mutex_lock, uv_mutex_unlock, uv_run, uv_run_mode, uv_signal_init, uv_stop,
    uv_timer_init, uv_timer_start, uv_timer_stop, uv_timer_t, uv_walk, xfree, xmalloc,
};

/// Set up `loop_` (its libuv loop, queues and handles). `data` is unused.
///
/// # Safety
/// `loop_` points to writable storage for a Loop that stays put.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_init(loop_: *mut Loop, _data: *mut c_void) {
    // SAFETY: caller contract.
    let l = unsafe { &mut *loop_ };
    // SAFETY: as above.
    unsafe { uv_loop_init(&raw mut l.uv) };
    l.recursive = 0;
    l.poll_time = os_hrtime();
    l.closing = false;
    l.uv.data = loop_.cast::<c_void>();
    // kv_init
    l.children.size = 0;
    l.children.capacity = 0;
    l.children.items = core::ptr::null_mut();
    // SAFETY: loop_on_put receives this loop as its data.
    l.events = unsafe { multiqueue_new(Some(loop_on_put), loop_.cast::<c_void>()) };
    // SAFETY: a live parent queue.
    l.fast_events = unsafe { multiqueue_new_child(l.events) };
    // SAFETY: a queue with no put callback.
    l.thread_events = unsafe { multiqueue_new(None, core::ptr::null_mut()) };
    // SAFETY: the loop's own mutex, initialized once.
    unsafe { uv_mutex_init(&raw mut l.mutex) };
    // SAFETY: handles of the loop initialized above.
    unsafe { uv_async_init(&raw mut l.uv, &raw mut l.async_, Some(async_cb)) };
    // SAFETY: as above.
    unsafe { uv_signal_init(&raw mut l.uv, &raw mut l.children_watcher) };
    // SAFETY: as above.
    unsafe { uv_timer_init(&raw mut l.uv, &raw mut l.children_kill_timer) };
    // SAFETY: as above.
    unsafe { uv_timer_init(&raw mut l.uv, &raw mut l.poll_timer) };
    // SAFETY: as above.
    unsafe { uv_timer_init(&raw mut l.uv, &raw mut l.exit_delay_timer) };
    // "timeout expired" flag
    // SAFETY: xmalloc returns storage for a bool or exits; freed by timer_close_cb.
    l.poll_timer.data = unsafe { xmalloc(core::mem::size_of::<bool>()) };
}

/// Process `Loop.uv` events with a timeout.
///
/// @param loop
/// @param ms  0: non-blocking poll.
///            > 0: timeout after `ms`.
///            < 0: wait forever.
/// @return  true if `ms` > 0 and was reached
unsafe fn loop_uv_run(loop_: *mut Loop, ms: i64) -> bool {
    // SAFETY: a live loop; the reference is not held across uv_run.
    let l = unsafe { &mut *loop_ };
    let was = l.recursive;
    l.recursive += 1;
    if was != 0 {
        std::process::abort(); // Should not re-enter uv_run
    }

    let mut mode = uv_run_mode::UV_RUN_ONCE;
    let timeout_expired = l.poll_timer.data.cast::<bool>();
    // SAFETY: the flag allocated in loop_init.
    unsafe { timeout_expired.write(false) };

    if ms > 0 {
        // This timer ensures UV_RUN_ONCE does not block indefinitely for I/O.
        // SAFETY: the loop's initialized poll timer.
        unsafe { uv_timer_start(&raw mut l.poll_timer, Some(timer_cb), ms as u64, ms as u64) };
    } else if ms == 0 {
        // For ms == 0, do a non-blocking event poll.
        mode = uv_run_mode::UV_RUN_NOWAIT;
    }

    // SAFETY: a live loop.
    let uv = unsafe { &raw mut (*loop_).uv };
    // SAFETY: not already running (checked above).
    unsafe { uv_run(uv, mode) };

    // SAFETY: a live loop; callbacks have returned.
    let l = unsafe { &mut *loop_ };
    if ms > 0 {
        // SAFETY: the loop's poll timer.
        unsafe { uv_timer_stop(&raw mut l.poll_timer) };
    }

    l.recursive -= 1; // Can re-enter uv_run now
    // SAFETY: the flag allocated in loop_init.
    unsafe { timeout_expired.read() }
}

/// Processes one `Loop.uv` event (at most).
/// Processes all `Loop.fast_events` events.
/// Does NOT process `Loop.events`, that is an application-specific decision.
///
/// @param loop
/// @param ms  0: non-blocking poll (no-op if nested in uv_run(), e.g. an api-fast request).
///            > 0: timeout after `ms`.
///            < 0: wait forever.
/// @return  true if `ms` > 0 and was reached
///
/// # Safety
/// `loop_` is a live, initialized Loop.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_poll_events(loop_: *mut Loop, ms: i64) -> bool {
    // SAFETY: a live loop.
    if unsafe { (*loop_).recursive } != 0 && ms == 0 {
        return false; // The outer uv_run() polls after the current callback returns.
    }
    // SAFETY: as above.
    let timeout_expired = unsafe { loop_uv_run(loop_, ms) };
    // Before `fast_events`, else their breakchecks count the wait as time without polling.
    // Not uv_now(): timer_start(), etc. update it without polling.
    let now = os_hrtime();
    // SAFETY: a live loop.
    let l = unsafe { &mut *loop_ };
    l.poll_time = now;
    let fast = l.fast_events;
    // SAFETY: the loop's fast queue.
    unsafe { multiqueue_process_events(fast) };
    timeout_expired
}

/// Schedules a fast event from another thread.
///
/// @note Event is queued into `fast_events`, which is processed outside of the
///       primary `events` queue by loop_poll_events(). For `main_loop`, that
///       means `fast_events` is NOT processed in an "editor mode"
///       (VimState.execute), so redraw and other side effects are likely to be
///       skipped.
/// @see loop_schedule_deferred
///
/// # Safety
/// `loop_` is a live, initialized Loop (any thread).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_schedule_fast(loop_: *mut Loop, event: Event) {
    // Only raw places here: other threads use the loop concurrently.
    // SAFETY: a live loop's mutex.
    let mutex = unsafe { &raw mut (*loop_).mutex };
    // SAFETY: as above.
    unsafe { uv_mutex_lock(mutex) };
    // SAFETY: thread_events is only touched under the mutex.
    let thread_events = unsafe { (*loop_).thread_events };
    // SAFETY: as above.
    unsafe { multiqueue_put_event(thread_events, event) };
    // SAFETY: a live loop.
    let async_ = unsafe { &raw mut (*loop_).async_ };
    // SAFETY: uv_async_send is thread-safe.
    unsafe { uv_async_send(async_) };
    // SAFETY: locked above.
    unsafe { uv_mutex_unlock(mutex) };
}

/// Schedules an event from another thread. Unlike loop_schedule_fast(), the
/// event is forwarded to `Loop.events`, instead of being processed immediately.
///
/// @see loop_schedule_fast
///
/// # Safety
/// As loop_schedule_fast.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_schedule_deferred(loop_: *mut Loop, event: Event) {
    // SAFETY: xmalloc returns storage for an Event or exits.
    let eventp = unsafe { xmalloc(core::mem::size_of::<Event>()) }.cast::<Event>();
    // SAFETY: fresh storage; freed by loop_deferred_event.
    unsafe { eventp.write(event) };
    // SAFETY: all-zero is a valid Event (no handler, NULL argv).
    let mut ev: Event = unsafe { core::mem::zeroed() };
    ev.handler = Some(loop_deferred_event);
    ev.argv[0] = loop_.cast::<c_void>();
    ev.argv[1] = eventp.cast::<c_void>();
    // SAFETY: caller contract.
    unsafe { loop_schedule_fast(loop_, ev) };
}

unsafe extern "C" fn loop_deferred_event(argv: *mut *mut c_void) {
    // SAFETY: argv holds the loop and the event from loop_schedule_deferred.
    let argv = unsafe { &*argv.cast::<[*mut c_void; 2]>() };
    let (loop_, eventp) = (argv[0], argv[1]);
    let (loop_, eventp) = (loop_.cast::<Loop>(), eventp.cast::<Event>());
    // SAFETY: the main thread's live loop.
    let events = unsafe { (*loop_).events };
    // SAFETY: the Event written in loop_schedule_deferred.
    let ev = unsafe { eventp.read() };
    // SAFETY: the loop's queue.
    unsafe { multiqueue_put_event(events, ev) };
    // SAFETY: xmalloc'd in loop_schedule_deferred.
    unsafe { xfree(eventp.cast::<c_void>()) };
}

/// Put callback of `Loop.events`: stop a running uv_run so the new event is
/// processed now, not after the next poll.
///
/// # Safety
/// `data` is a live Loop.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_on_put(_queue: *mut MultiQueue, data: *mut c_void) {
    let loop_ = data.cast::<Loop>();
    // Sometimes libuv will run pending callbacks (timer for example) before
    // blocking for a poll. If this happens and the callback pushes a event to one
    // of the queues, the event would only be processed after the poll
    // returns (user hits a key for example). To avoid this scenario, we call
    // uv_stop when a event is enqueued.
    // Only call uv_stop() when the loop is actually running, otherwise it will
    // instead make the next uv_run() stop immediately.
    // SAFETY: a live loop.
    if unsafe { (*loop_).recursive } != 0 {
        // SAFETY: as above.
        let uv = unsafe { &raw mut (*loop_).uv };
        // SAFETY: the running libuv loop.
        unsafe { uv_stop(uv) };
    }
}

unsafe extern "C" fn loop_walk_cb(handle: *mut uv_handle_t, _arg: *mut c_void) {
    // SAFETY: a handle of the loop being walked.
    if unsafe { uv_is_closing(handle) } == 0 {
        // SAFETY: as above, not yet closing.
        unsafe { uv_close(handle, None) };
    }
}

/// Closes `loop` and its handles, and frees its structures.
///
/// @param loop  Loop to destroy
/// @param wait  Wait briefly for handles to deref
///
/// @returns false if the loop could not be closed gracefully
///
/// # Safety
/// `loop_` is a live, initialized Loop, not running.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_close(loop_: *mut Loop, wait: bool) -> bool {
    let mut rv = true;
    // SAFETY: a live loop; not held across uv_run.
    let l = unsafe { &mut *loop_ };
    l.closing = true;
    // SAFETY: initialized in loop_init.
    unsafe { uv_mutex_destroy(&raw mut l.mutex) };
    // SAFETY: the loop's handles, open since loop_init.
    unsafe { uv_close((&raw mut l.children_watcher).cast::<uv_handle_t>(), None) };
    // SAFETY: as above.
    unsafe { uv_close((&raw mut l.children_kill_timer).cast::<uv_handle_t>(), None) };
    // SAFETY: as above; timer_close_cb frees the flag.
    unsafe {
        uv_close(
            (&raw mut l.poll_timer).cast::<uv_handle_t>(),
            Some(timer_close_cb),
        )
    };
    // SAFETY: as above.
    unsafe { uv_close((&raw mut l.exit_delay_timer).cast::<uv_handle_t>(), None) };
    // SAFETY: as above.
    unsafe { uv_close((&raw mut l.async_).cast::<uv_handle_t>(), None) };
    let start = if wait { os_hrtime() } else { 0 };
    let mut didstop = false;
    // SAFETY: a live loop.
    let uv = unsafe { &raw mut (*loop_).uv };
    loop {
        // Run the loop to tickle close-callbacks (which should then free memory).
        // Use UV_RUN_NOWAIT to avoid a hang. #11820
        let mode = if didstop {
            uv_run_mode::UV_RUN_DEFAULT
        } else {
            uv_run_mode::UV_RUN_NOWAIT
        };
        // SAFETY: the loop's libuv loop.
        unsafe { uv_run(uv, mode) };
        // SAFETY: as above.
        if unsafe { uv_loop_close(uv) } != uv_errno_t::UV_EBUSY || !wait {
            break;
        }
        let elapsed_s = (os_hrtime() - start) / NS_PER_SEC as u64;
        if elapsed_s >= 2 {
            // Some libuv resource was not correctly deref'd. Log and bail.
            rv = false;
            nvim_sys::elog!("loop_close", "uv_loop_close() hang?");
            // SAFETY: as above.
            unsafe { log_uv_handles(uv.cast::<c_void>()) };
            break;
        }
        if !nvim_sys::EXITFREE && !didstop {
            // Loop won’t block for I/O after this.
            // SAFETY: as above.
            unsafe { uv_stop(uv) };
            // XXX: Close all (lua/luv!) handles. But loop_walk_cb() does not call
            // resource-specific close-callbacks, so this leaks memory...
            // SAFETY: as above; loop_walk_cb only closes handles.
            unsafe { uv_walk(uv, Some(loop_walk_cb), core::ptr::null_mut()) };
            didstop = true;
        }
    }
    // SAFETY: a live loop, now closed.
    let l = unsafe { &mut *loop_ };
    // SAFETY: the loop's queues, freed once.
    unsafe { multiqueue_free(l.fast_events) };
    // SAFETY: as above.
    unsafe { multiqueue_free(l.thread_events) };
    // SAFETY: as above.
    unsafe { multiqueue_free(l.events) };
    // kv_destroy
    // SAFETY: xmalloc'd (or NULL) kvec storage.
    unsafe { xfree(l.children.items.cast::<c_void>()) };
    l.children.size = 0;
    l.children.capacity = 0;
    l.children.items = core::ptr::null_mut();
    rv
}

/// Drop pending `thread_events` and `fast_events`.
///
/// # Safety
/// `loop_` is a live, initialized Loop.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_purge(loop_: *mut Loop) {
    // SAFETY: a live loop's mutex.
    let mutex = unsafe { &raw mut (*loop_).mutex };
    // SAFETY: as above.
    unsafe { uv_mutex_lock(mutex) };
    // SAFETY: the queues, under the mutex.
    let (te, fe) = {
        // SAFETY: as above.
        let l = unsafe { &*loop_ };
        (l.thread_events, l.fast_events)
    };
    // SAFETY: as above.
    unsafe { multiqueue_purge_events(te) };
    // SAFETY: as above.
    unsafe { multiqueue_purge_events(fe) };
    // SAFETY: locked above.
    unsafe { uv_mutex_unlock(mutex) };
}

/// Number of events waiting in `thread_events`.
///
/// # Safety
/// `loop_` is a live, initialized Loop.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loop_size(loop_: *mut Loop) -> usize {
    // SAFETY: a live loop's mutex.
    let mutex = unsafe { &raw mut (*loop_).mutex };
    // SAFETY: as above.
    unsafe { uv_mutex_lock(mutex) };
    // SAFETY: the queue, under the mutex.
    let te = unsafe { (*loop_).thread_events };
    // SAFETY: as above.
    let rv = unsafe { multiqueue_size(te) };
    // SAFETY: locked above.
    unsafe { uv_mutex_unlock(mutex) };
    rv
}

unsafe extern "C" fn async_cb(handle: *mut uv_async_t) {
    // SAFETY: the async handle's loop has its Loop as data.
    let uv = unsafe { (*handle).loop_ };
    // SAFETY: as above.
    let l = unsafe { (*uv).data }.cast::<Loop>();
    // SAFETY: a live loop's mutex.
    let mutex = unsafe { &raw mut (*l).mutex };
    // SAFETY: as above.
    unsafe { uv_mutex_lock(mutex) };
    // Flush thread_events to fast_events for processing on main loop.
    // SAFETY: the queues, under the mutex.
    let (fe, te) = {
        // SAFETY: as above.
        let r = unsafe { &*l };
        (r.fast_events, r.thread_events)
    };
    // SAFETY: as above.
    unsafe { multiqueue_move_events(fe, te) };
    // SAFETY: locked above.
    unsafe { uv_mutex_unlock(mutex) };
}

unsafe extern "C" fn timer_cb(handle: *mut uv_timer_t) {
    // SAFETY: the poll timer's data is the flag from loop_init.
    let timeout_expired = unsafe { (*handle).data }.cast::<bool>();
    // SAFETY: as above.
    unsafe { timeout_expired.write(true) };
}

unsafe extern "C" fn timer_close_cb(handle: *mut uv_handle_t) {
    // SAFETY: the poll timer, closing.
    let data = unsafe { (*handle).data };
    // SAFETY: xmalloc'd in loop_init.
    unsafe { xfree(data) };
}
