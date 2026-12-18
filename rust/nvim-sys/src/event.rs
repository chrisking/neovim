//! Rust versions of the event-loop macros in event/multiqueue.h.

use crate::{
    Event, Loop, MultiQueue, loop_poll_events, multiqueue_empty, multiqueue_process_events,
    multiqueue_put_event, uv_hrtime,
};
use core::ffi::c_void;

/// An event handler (`argv_callback`).
pub type ArgvHandler = unsafe extern "C" fn(argv: *mut *mut c_void);

/// `CREATE_EVENT(multiqueue, handler, args...)`: queue the event on `mq`, or
/// run the handler at once if `mq` is NULL.
///
/// # Safety
/// `mq` is NULL or a valid queue; `handler` may be called with `args` (here
/// or later, from the queue), so they must stay valid until it runs.
pub unsafe fn create_event(mq: *mut MultiQueue, handler: ArgvHandler, args: &[*mut c_void]) {
    // SAFETY: Event is a C struct of a nullable fn pointer and raw pointers,
    // for which all zero bits is a valid (empty) value.
    let mut event: Event = unsafe { core::mem::zeroed() };
    event.argv[..args.len()].copy_from_slice(args);
    if mq.is_null() {
        // SAFETY: caller contract; `event.argv` outlives the call.
        unsafe { handler(event.argv.as_mut_ptr()) };
    } else {
        event.handler = Some(handler);
        // SAFETY: `mq` is a valid queue (caller contract).
        unsafe { multiqueue_put_event(mq, event) };
    }
}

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

/// `proc_init()` (static inline in event/proc.h): a Proc with C's designated
/// initializer values; every other field is zero, as in the compound literal.
pub fn proc_init(
    loop_: *mut crate::Loop,
    type_: crate::ProcType::Type,
    data: *mut c_void,
) -> crate::Proc {
    // SAFETY: all-zero is a valid Proc (plain C data), as the compound
    // literal leaves unnamed fields zero.
    let mut p: crate::Proc = unsafe { core::mem::zeroed() };
    p.type_ = type_;
    p.data = data;
    p.loop_ = loop_;
    p.status = -1;
    p.out.s.fd = 1; // STDOUT_FILENO
    p.err.s.fd = 2; // STDERR_FILENO
    p
}

/// `proc_get_exepath()` (static inline in event/proc.h).
///
/// # Safety
/// `proc` is valid; `argv` is set when `exepath` is not.
pub unsafe fn proc_get_exepath(proc: *const crate::Proc) -> *const core::ffi::c_char {
    // SAFETY: caller contract.
    let p = unsafe { &*proc };
    if p.exepath.is_null() {
        // SAFETY: caller contract.
        unsafe { *p.argv }
    } else {
        p.exepath
    }
}
