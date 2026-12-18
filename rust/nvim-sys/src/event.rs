//! Rust versions of the event-loop macros in event/multiqueue.h.

use crate::{
    Loop, MultiQueue, loop_poll_events, multiqueue_empty, multiqueue_process_events, uv_hrtime,
};

/// `LOOP_PROCESS_EVENTS(loop, multiqueue, timeout)`.
///
/// # Safety
/// `loop_` is a valid, initialized `Loop`; `mq` is NULL or a valid queue.
/// Arbitrary callbacks (C and Rust) run inside: the caller must not hold
/// references into C state across this call.
pub unsafe fn loop_process_events(loop_: *mut Loop, mq: *mut MultiQueue, timeout: i64) {
    // SAFETY: `mq` is non-null and valid here (caller contract).
    if !mq.is_null() && !unsafe { multiqueue_empty(mq) } {
        // SAFETY: as above.
        unsafe { multiqueue_process_events(mq) };
    } else {
        // SAFETY: `loop_` is valid (caller contract).
        unsafe { loop_poll_events(loop_, timeout) };
    }
}

/// `LOOP_PROCESS_EVENTS_UNTIL(loop, multiqueue, timeout, condition)`.
///
/// `cond` is evaluated before every round, as the C macro does; it must read
/// any global flag afresh (callbacks set them while events are processed).
/// A negative `timeout` waits without limit.
///
/// # Safety
/// As [`loop_process_events`].
pub unsafe fn loop_process_events_until(
    loop_: *mut Loop,
    mq: *mut MultiQueue,
    timeout: i64,
    mut cond: impl FnMut() -> bool,
) {
    let timeout_ms = timeout;
    let start = if timeout_ms >= 0 {
        // SAFETY: uv_hrtime has no preconditions.
        unsafe { uv_hrtime() }
    } else {
        0
    };
    let mut remaining = timeout_ms;
    let mut expired = false;
    while !cond() && !expired {
        // SAFETY: caller contract.
        unsafe { loop_process_events(loop_, mq, remaining) };
        if timeout_ms >= 0 {
            // SAFETY: uv_hrtime has no preconditions.
            let now = unsafe { uv_hrtime() };
            remaining = timeout_ms - (now.wrapping_sub(start) / 1_000_000) as i64;
            expired = remaining <= 0;
        }
    }
}
