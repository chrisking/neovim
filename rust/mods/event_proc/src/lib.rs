//! Rust port of `src/nvim/event/proc.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/proc.rs.h (cbindgen).
//!
//! Child processes: spawning (through libuv_proc or pty_proc), the per-loop
//! list of children, stopping (SIGTERM/SIGHUP, then SIGKILL on a timer),
//! waiting, and closing handles once a child exits. `Proc` stays a C struct;
//! `LibuvProc`/`PtyProc` embed it as their first member.

use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use nvim_mod_event_libuv_proc::{libuv_proc_close, libuv_proc_spawn};
use nvim_mod_event_rstream::rstream_may_close;
use nvim_mod_event_stream::{stream_init, stream_may_close};
use nvim_mod_os_time::os_hrtime;
use nvim_sys::event::{
    create_event, loop_process_events, loop_process_events_until, proc_get_exepath,
};
use nvim_sys::{
    ARENA_BLOCK_SIZE, LibuvProc, Loop, MultiQueue, Proc, ProcType, PtyProc, RStream, SIGHUP,
    SIGINT, SIGKILL, SIGTERM, Stream, exiting, got_int, main_loop, multiqueue_empty,
    multiqueue_process_events, os_exit, os_proc_tree_kill, preserve_exit, pty_proc_close,
    pty_proc_close_master, pty_proc_flush_master, pty_proc_spawn, pty_proc_teardown,
    shell_free_argv, ui_client_channel_id, uv_close, uv_handle_t, uv_pipe_init,
    uv_recv_buffer_size, uv_stream_t, uv_timer_start, uv_timer_stop, uv_timer_t, uv_unref,
    uv_update_time,
};

/// Time for a process to exit cleanly before we send KILL.
/// For PTY processes SIGTERM is sent first (in case SIGHUP was not enough).
const KILL_TIMEOUT_MS: u64 = 2000;

static PROC_IS_TEARING_DOWN: AtomicBool = AtomicBool::new(false);

/// Delay exit until handles are closed, to avoid deadlocks
static EXIT_NEED_DELAY: AtomicI32 = AtomicI32::new(0);

/// `got_int`, read afresh (callbacks set it while events are processed).
fn got_int_now() -> bool {
    // SAFETY: a C global, only touched on the main thread.
    unsafe { (&raw const got_int).read_volatile() }
}

/// @returns zero on success, or negative error code
///
/// # Safety
/// `proc` was made by libuv_proc_init or pty_proc_init and is set up for spawning
/// (argv, env, ...). It stays in place until its close event has run.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn proc_spawn(proc: *mut Proc, in_: bool, out: bool, err: bool) -> c_int {
    // SAFETY: caller contract; not held across the calls below.
    let p = unsafe { &mut *proc };
    // forwarding stderr contradicts with processing it internally
    debug_assert!(!(err && p.fwd_err));

    // SAFETY: the process's loop, which outlives it.
    let uvloop = unsafe { &raw mut (*p.loop_).uv };
    if in_ {
        // SAFETY: the pipe member of the stdin stream's handle union, in place.
        unsafe { uv_pipe_init(uvloop, &raw mut p.in_.uv.pipe, 0) };
    } else {
        p.in_.closed = true;
    }

    if out {
        // SAFETY: as above, for stdout.
        unsafe { uv_pipe_init(uvloop, &raw mut p.out.s.uv.pipe, 0) };
    } else {
        p.out.s.closed = true;
    }

    if err {
        // SAFETY: as above, for stderr.
        unsafe { uv_pipe_init(uvloop, &raw mut p.err.s.uv.pipe, 0) };
    } else {
        p.err.s.closed = true;
    }

    // Flush coverage data before forking, to avoid "Merge mismatch" errors.
    nvim_sys::gcov_flush();

    let status = match p.type_ {
        // SAFETY: a Uv process is a LibuvProc.
        ProcType::kProcTypeUv => unsafe { libuv_proc_spawn(proc.cast::<LibuvProc>()) },
        // SAFETY: a Pty process is a PtyProc.
        ProcType::kProcTypePty => unsafe { pty_proc_spawn(proc.cast::<PtyProc>()) },
        t => unreachable!("proc_spawn: bad ProcType {t}"),
    };

    // SAFETY: caller contract (re-borrowed after the spawn calls).
    let p = unsafe { &mut *proc };
    if status != 0 {
        if in_ {
            // SAFETY: the pipe initialized above.
            unsafe { uv_close((&raw mut p.in_.uv.pipe).cast::<uv_handle_t>(), None) };
        }
        if out {
            // SAFETY: as above.
            unsafe { uv_close((&raw mut p.out.s.uv.pipe).cast::<uv_handle_t>(), None) };
        }
        if err {
            // SAFETY: as above.
            unsafe { uv_close((&raw mut p.err.s.uv.pipe).cast::<uv_handle_t>(), None) };
        }

        if p.type_ == ProcType::kProcTypeUv {
            let uvproc = proc.cast::<LibuvProc>();
            // SAFETY: a Uv process is a LibuvProc; its process handle.
            let h = unsafe { &raw mut (*uvproc).uv }.cast::<uv_handle_t>();
            // SAFETY: the process handle libuv_proc_spawn initialized.
            unsafe { uv_close(h, None) };
        } else {
            // SAFETY: caller contract.
            unsafe { proc_close(proc) };
        }
        // SAFETY: caller contract.
        unsafe { proc_free(proc) };
        // SAFETY: as above.
        unsafe { (*proc).status = -1 };
        return status;
    }

    if in_ {
        // SAFETY: the stream and its pipe, both in place in the Proc.
        unsafe {
            stream_init(
                core::ptr::null_mut(),
                &raw mut p.in_,
                -1,
                (&raw mut p.in_.uv.pipe).cast::<uv_stream_t>(),
            );
        }
        p.in_.internal_data = proc.cast::<c_void>();
        p.in_.internal_close_cb = Some(on_proc_stream_close);
        p.refcount += 1;
    }

    if out {
        // SAFETY: as above.
        unsafe {
            stream_init(
                core::ptr::null_mut(),
                &raw mut p.out.s,
                -1,
                (&raw mut p.out.s.uv.pipe).cast::<uv_stream_t>(),
            );
        }
        p.out.s.internal_data = proc.cast::<c_void>();
        p.out.s.internal_close_cb = Some(on_proc_stream_close);
        p.refcount += 1;
    }

    if err {
        // SAFETY: as above.
        unsafe {
            stream_init(
                core::ptr::null_mut(),
                &raw mut p.err.s,
                -1,
                (&raw mut p.err.s.uv.pipe).cast::<uv_stream_t>(),
            );
        }
        p.err.s.internal_data = proc.cast::<c_void>();
        p.err.s.internal_close_cb = Some(on_proc_stream_close);
        p.refcount += 1;
    }

    p.internal_exit_cb = Some(on_proc_exit);
    p.internal_close_cb = Some(decref);
    p.refcount += 1;
    // SAFETY: the process's loop.
    unsafe { children_push(p.loop_, proc) };
    if cfg!(debug_assertions) {
        // SAFETY: argv or exepath is set (caller contract).
        let exe = unsafe { proc_get_exepath(proc) };
        // SAFETY: a NUL-terminated path.
        let exe = unsafe { core::ffi::CStr::from_ptr(exe) };
        nvim_sys::dlog!(
            "proc_spawn",
            "new: pid={} exepath=[{}]",
            p.pid,
            exe.to_string_lossy()
        );
    }
    0
}

/// `kv_push(loop->children, proc)`: grow to 8, then double, as kvec does.
///
/// # Safety
/// `loop_` is a valid Loop.
unsafe fn children_push(loop_: *mut Loop, proc: *mut Proc) {
    // SAFETY: caller contract.
    let v = unsafe { &mut (*loop_).children };
    if v.size == v.capacity {
        v.capacity = if v.capacity != 0 { v.capacity << 1 } else { 8 };
        let bytes = core::mem::size_of::<*mut Proc>() * v.capacity;
        // SAFETY: the vector's own buffer (or NULL), grown with xrealloc as in C.
        v.items = unsafe { nvim_sys::xrealloc(v.items.cast::<c_void>(), bytes) }.cast();
    }
    // SAFETY: size < capacity after the growth above.
    unsafe { v.items.wrapping_add(v.size).write(proc) };
    v.size += 1;
}

/// The loop's children as a slice (empty if none).
///
/// # Safety
/// `loop_` is valid, and the list is not changed while the slice lives.
unsafe fn children<'a>(loop_: *mut Loop) -> &'a mut [*mut Proc] {
    // SAFETY: caller contract.
    let v = unsafe { &(*loop_).children };
    if v.size == 0 {
        return &mut [];
    }
    // SAFETY: `items` holds `size` initialized pointers.
    unsafe { core::slice::from_raw_parts_mut(v.items, v.size) }
}

/// Stop or detach every child, then wait until all are gone.
///
/// # Safety
/// `loop_` is an initialized loop.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn proc_teardown(loop_: *mut Loop) {
    PROC_IS_TEARING_DOWN.store(true, Relaxed);
    let mut i = 0;
    loop {
        // SAFETY: caller contract; re-read, as proc_stop may run callbacks.
        let size = unsafe { (*loop_).children.size };
        if i >= size {
            break;
        }
        // SAFETY: i < size.
        let items = unsafe { (*loop_).children.items };
        // SAFETY: i < size.
        let proc = unsafe { items.wrapping_add(i).read() };
        i += 1;
        // SAFETY: a live child.
        let p = unsafe { &*proc };
        if p.detach || p.type_ == ProcType::kProcTypePty {
            // Close handles to process without killing it.
            // SAFETY: caller contract.
            let events = unsafe { (*loop_).events };
            // SAFETY: the loop's queue; the child lives until its close event.
            unsafe { create_event(events, proc_close_handles, &[proc.cast()]) };
        } else {
            // SAFETY: a live child.
            unsafe { proc_stop(proc) };
        }
    }

    // Wait until all children exit and all close events are processed.
    // SAFETY: caller contract.
    let events = unsafe { (*loop_).events };
    let done = move || {
        // SAFETY: the loop stays valid during the wait.
        let size = unsafe { (*loop_).children.size };
        // SAFETY: the loop's own queue.
        size == 0 && unsafe { multiqueue_empty(events) }
    };
    // SAFETY: caller contract; no references are held across the wait.
    unsafe { loop_process_events_until(loop_, events, -1, done) };
    // SAFETY: caller contract.
    unsafe { pty_proc_teardown(loop_) };
}

/// Close the process's stdin, stdout and stderr streams (if not yet closing).
///
/// # Safety
/// `proc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn proc_close_streams(proc: *mut Proc) {
    // SAFETY: caller contract.
    let in_ = unsafe { &raw mut (*proc).in_ };
    // SAFETY: caller contract.
    let out = unsafe { &raw mut (*proc).out };
    // SAFETY: caller contract.
    let err = unsafe { &raw mut (*proc).err };
    // SAFETY: each stream is in place in the Proc.
    unsafe { stream_may_close(in_) };
    // SAFETY: as above.
    unsafe { rstream_may_close(out) };
    // SAFETY: as above.
    unsafe { rstream_may_close(err) };
}

/// Synchronously wait for a process to finish
///
/// @param process  Process instance
/// @param ms       Time in milliseconds to wait for the process.
///                 0 for no wait. -1 to wait until the process quits.
/// @return Exit code of the process. proc->status will have the same value.
///         -1 if the timeout expired while the process is still running.
///         -2 if the user interrupted the wait.
///
/// # Safety
/// `proc` was spawned; `events` is NULL or a valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn proc_wait(proc: *mut Proc, ms: c_int, events: *mut MultiQueue) -> c_int {
    // SAFETY: caller contract (read once, nothing held across the waits).
    let p = unsafe { &*proc };
    let (refcount, loop_, proc_events) = (p.refcount, p.loop_, p.events);
    if refcount == 0 {
        // SAFETY: caller contract.
        let status = unsafe { (*proc).status };
        // SAFETY: the process's loop and queue.
        unsafe { loop_process_events(loop_, proc_events, 0) };
        return status;
    }

    let events = if events.is_null() {
        proc_events
    } else {
        events
    };

    // Increase refcount to stop the exit callback from being called (and possibly
    // freed) before we have a chance to get the status.
    // SAFETY: caller contract.
    unsafe { (*proc).refcount += 1 };
    // SAFETY: the Proc stays valid while we hold a reference count.
    let refcount_is_1 = move || {
        // SAFETY: as above.
        let rc = unsafe { &raw const (*proc).refcount };
        // SAFETY: as above; read afresh, as callbacks change it.
        unsafe { rc.read_volatile() == 1 }
    };
    let until = move || {
        // Until...
        got_int_now()        // interrupted by the user
            || refcount_is_1() // job exited
    };
    // SAFETY: no references are held across the wait.
    unsafe { loop_process_events_until(loop_, events, i64::from(ms), until) };

    // Assume that a user hitting CTRL-C does not like the current job.  Kill it.
    if got_int_now() {
        // SAFETY: a C global, main thread only.
        unsafe { got_int = false };
        // SAFETY: caller contract.
        unsafe { proc_stop(proc) };
        if ms == -1 {
            // We can only return if all streams/handles are closed and the job
            // exited.
            // SAFETY: as above.
            unsafe { loop_process_events_until(loop_, events, -1, refcount_is_1) };
        } else {
            // SAFETY: as above.
            unsafe { loop_process_events(loop_, events, 0) };
        }

        // SAFETY: caller contract.
        let p = unsafe { &mut *proc };
        if !p.interrupt {
            // An `interrupt` child may handle SIGINT, keep its status (not -2).
            p.status = -2;
        }
    }

    if refcount_is_1() {
        // Job exited, free its resources.
        // SAFETY: we hold the last reference.
        unsafe { decref(proc) };
        // SAFETY: caller contract.
        let proc_events = unsafe { (*proc).events };
        if !proc_events.is_null() {
            // decref() created an exit event, process it now.
            // SAFETY: the process's queue.
            unsafe { multiqueue_process_events(proc_events) };
        }
    } else {
        // SAFETY: caller contract.
        unsafe { (*proc).refcount -= 1 };
    }

    // SAFETY: caller contract.
    unsafe { (*proc).status }
}

/// Ask a process to terminate and eventually kill if it doesn't respond
///
/// # Safety
/// `proc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn proc_stop(proc: *mut Proc) {
    // SAFETY: caller contract; not held across the calls below.
    let p = unsafe { &mut *proc };
    let exited = p.status >= 0;
    if exited || p.stopped_time != 0 {
        return;
    }
    p.stopped_time = os_hrtime();

    match p.type_ {
        ProcType::kProcTypeUv => {
            p.exit_signal = if p.interrupt {
                SIGINT as u8
            } else {
                SIGTERM as u8
            };
            // SAFETY: no memory is passed.
            unsafe { os_proc_tree_kill(p.pid, c_int::from(p.exit_signal)) };
        }
        ProcType::kProcTypePty => {
            // close all streams for pty processes to send SIGHUP to the process
            p.exit_signal = SIGHUP as u8;
            // SAFETY: caller contract.
            unsafe { proc_close_streams(proc) };
            // SAFETY: a Pty process is a PtyProc.
            unsafe { pty_proc_close_master(proc.cast::<PtyProc>()) };
        }
        _ => {}
    }

    // (Re)start timer to verify that stopped process(es) died.
    // SAFETY: caller contract.
    let l = unsafe { (*proc).loop_ };
    // SAFETY: the process's loop. See time_watcher_start().
    let uv = unsafe { &raw mut (*l).uv };
    // SAFETY: the process's loop.
    let timer = unsafe { &raw mut (*l).children_kill_timer };
    // SAFETY: the loop's uv loop.
    unsafe { uv_update_time(uv) };
    // SAFETY: the loop's kill timer, initialized by loop_init.
    unsafe {
        uv_timer_start(timer, Some(children_kill_cb), KILL_TIMEOUT_MS, 0);
    }
}

/// Frees process-owned resources.
///
/// # Safety
/// `proc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn proc_free(proc: *mut Proc) {
    // SAFETY: caller contract.
    let p = unsafe { &mut *proc };
    if !p.argv.is_null() {
        // SAFETY: argv was allocated by shell_build_argv (or likewise).
        unsafe { shell_free_argv(p.argv) };
        p.argv = core::ptr::null_mut();
    }
}

/// Sends SIGKILL (or SIGTERM..SIGKILL for PTY jobs) to processes that did
/// not terminate after proc_stop().
unsafe extern "C" fn children_kill_cb(handle: *mut uv_timer_t) {
    // SAFETY: libuv passes the live timer handle.
    let uvloop = unsafe { (*handle).loop_ };
    // SAFETY: the uv loop's data is its Loop (loop_init).
    let l = unsafe { (*uvloop).data }.cast::<Loop>();

    // SAFETY: the loop; nothing below changes the list.
    for &proc in unsafe { children(l) }.iter() {
        // SAFETY: a live child.
        let p = unsafe { &mut *proc };
        let exited = p.status >= 0;
        if exited || p.stopped_time == 0 {
            continue;
        }
        let term_sent = p.stopped_time == u64::MAX;
        if (p.type_ != ProcType::kProcTypePty && !p.interrupt) || term_sent {
            p.exit_signal = SIGKILL as u8;
            // SAFETY: no memory is passed.
            unsafe { os_proc_tree_kill(p.pid, SIGKILL as c_int) };
        } else {
            p.exit_signal = SIGTERM as u8;
            // SAFETY: no memory is passed.
            unsafe { os_proc_tree_kill(p.pid, SIGTERM as c_int) };
            p.stopped_time = u64::MAX; // Flag: SIGTERM was sent.
            // Restart timer.
            // SAFETY: the process's loop.
            let timer = unsafe { &raw mut (*p.loop_).children_kill_timer };
            // SAFETY: the loop's kill timer.
            unsafe {
                uv_timer_start(timer, Some(children_kill_cb), KILL_TIMEOUT_MS, 0);
            }
        }
    }
}

unsafe extern "C" fn proc_close_event(argv: *mut *mut c_void) {
    // SAFETY: the event's first argument is the Proc.
    let proc = unsafe { argv.read() }.cast::<Proc>();
    // SAFETY: the Proc lives until its user frees it.
    let p = unsafe { &*proc };
    if let Some(cb) = p.cb {
        // User (hint: channel_job_start) is responsible for calling
        // proc_free().
        // SAFETY: the process's exit callback.
        unsafe { cb(proc, p.status, p.data) };
    } else {
        // SAFETY: as above.
        unsafe { proc_free(proc) };
    }
}

unsafe extern "C" fn decref(proc: *mut Proc) {
    // SAFETY: a live Proc.
    let p = unsafe { &mut *proc };
    p.refcount -= 1;
    if p.refcount != 0 {
        return;
    }

    let l = p.loop_;
    // SAFETY: the loop; the slice is dropped before the list shrinks.
    let list = unsafe { children(l) };
    let i = list.iter().position(|&c| c == proc);
    assert!(i.is_some(), "decref: process not in the loop's children"); // element found
    let i = i.unwrap_or_default();
    list.copy_within(i + 1.., i);
    // SAFETY: the loop.
    unsafe { (*l).children.size -= 1 };
    // SAFETY: the process's queue; the Proc lives until the event runs.
    unsafe { create_event(p.events, proc_close_event, &[proc.cast()]) };
}

/// # Safety
/// `proc` is valid.
unsafe fn proc_close(proc: *mut Proc) {
    // SAFETY: caller contract.
    let p = unsafe { &mut *proc };
    if PROC_IS_TEARING_DOWN.load(Relaxed)
        && p.closed
        && (p.detach || p.type_ == ProcType::kProcTypePty)
    {
        // If a detached/pty process dies while tearing down it might get closed twice.
        return;
    }
    assert!(!p.closed);
    p.closed = true;

    if p.detach && p.type_ == ProcType::kProcTypeUv {
        let uvproc = proc.cast::<LibuvProc>();
        // SAFETY: a Uv process is a LibuvProc.
        let h = unsafe { &raw mut (*uvproc).uv }.cast::<uv_handle_t>();
        // SAFETY: its process handle.
        unsafe { uv_unref(h) };
    }

    match p.type_ {
        // SAFETY: a Uv process is a LibuvProc.
        ProcType::kProcTypeUv => unsafe { libuv_proc_close(proc.cast::<LibuvProc>()) },
        // SAFETY: a Pty process is a PtyProc.
        ProcType::kProcTypePty => unsafe { pty_proc_close(proc.cast::<PtyProc>()) },
        _ => {}
    }
}

/// Flush output stream.
///
/// @param proc     Process, for which an output stream should be flushed.
/// @param stream   Stream to flush.
///
/// # Safety
/// `proc` is valid; `stream` is NULL or one of its streams.
unsafe fn flush_stream(proc: *mut Proc, stream: *mut RStream) {
    // SAFETY: caller contract.
    if stream.is_null() || unsafe { (*stream).s.closed } {
        return;
    }
    // SAFETY: caller contract.
    let is_pty = unsafe { (*proc).type_ } == ProcType::kProcTypePty;

    let mut max_bytes = usize::MAX;
    // Don't limit remaining data size of PTY master unless when tearing down, as it may
    // have more remaining data than system buffer size (at least on Linux). #3030
    if !is_pty || PROC_IS_TEARING_DOWN.load(Relaxed) {
        // Maximal remaining data size of terminated process is system buffer size.
        // Also helps with a child process that keeps the output streams open. If it
        // keeps sending data, we only accept as much data as the system buffer size.
        // Otherwise this would block cleanup/teardown.
        let mut system_buffer_size: c_int = 0;
        // All members of the stream->s.uv union share the same address.
        // SAFETY: caller contract.
        let h = unsafe { &raw mut (*stream).s.uv }.cast::<uv_handle_t>();
        // SAFETY: the stream's handle; one writable int.
        let err = unsafe { uv_recv_buffer_size(h, &mut system_buffer_size) };
        if err != 0 {
            system_buffer_size = ARENA_BLOCK_SIZE as c_int;
        }
        // SAFETY: caller contract.
        let num_bytes = unsafe { (*stream).num_bytes };
        max_bytes = num_bytes.wrapping_add(system_buffer_size as usize);
    }

    // Read remaining data.
    loop {
        // SAFETY: caller contract; re-read each round, as callbacks change it.
        let s = unsafe { &*stream };
        let (closed, num_bytes) = (s.s.closed, s.num_bytes);
        if closed || num_bytes >= max_bytes || got_int_now() {
            break;
        }
        // Remember number of bytes before polling.

        // SAFETY: caller contract.
        if is_pty && !unsafe { (*stream).did_eof } {
            // SAFETY: a Pty process is a PtyProc.
            unsafe { pty_proc_flush_master(proc.cast::<PtyProc>()) };
        }
        // Poll for data and process the generated events.
        // SAFETY: caller contract.
        let l = unsafe { (*proc).loop_ };
        // SAFETY: the process's loop; nothing is held across the poll.
        unsafe { nvim_sys::loop_poll_events(l, 0) };
        // SAFETY: caller contract.
        let events = unsafe { (*stream).s.events };
        if !events.is_null() {
            // SAFETY: the stream's queue.
            unsafe { multiqueue_process_events(events) };
        }

        // Stream can be closed if it is empty.
        // SAFETY: caller contract.
        let s = unsafe { &*stream };
        if num_bytes == s.num_bytes {
            if let Some(read_cb) = s.read_cb
                && !s.did_eof
            {
                // Stream callback could miss EOF handling if a child keeps the stream
                // open. But only send EOF if we haven't already.
                let (buffer, cb_data) = (s.buffer, s.s.cb_data);
                // SAFETY: the stream's read callback with its buffer and data.
                unsafe { read_cb(stream, buffer, 0, cb_data, true) };
            }
            break;
        }
    }
}

unsafe extern "C" fn proc_close_handles(argv: *mut *mut c_void) {
    // SAFETY: the event's first argument is the Proc.
    let proc = unsafe { argv.read() }.cast::<Proc>();

    EXIT_NEED_DELAY.fetch_add(1, Relaxed);
    // SAFETY: a live Proc.
    let out = unsafe { &raw mut (*proc).out };
    // SAFETY: a live Proc.
    let err = unsafe { &raw mut (*proc).err };
    // SAFETY: the Proc and its own streams.
    unsafe { flush_stream(proc, out) };
    // SAFETY: as above.
    unsafe { flush_stream(proc, err) };

    // SAFETY: as above.
    unsafe { proc_close_streams(proc) };
    // SAFETY: as above.
    unsafe { proc_close(proc) };
    EXIT_NEED_DELAY.fetch_sub(1, Relaxed);
}

/// `&main_loop.exit_delay_timer`.
fn exit_delay_timer() -> *mut uv_timer_t {
    let ml = &raw mut main_loop;
    ml.cast::<u8>()
        .wrapping_add(core::mem::offset_of!(Loop, exit_delay_timer))
        .cast::<uv_timer_t>()
}

unsafe extern "C" fn exit_delay_cb(_handle: *mut uv_timer_t) {
    let timer = exit_delay_timer();
    // SAFETY: main_loop is initialized; main thread only.
    unsafe { uv_timer_stop(timer) };
    // SAFETY: as above.
    let fast_events = unsafe { main_loop.fast_events };
    // SAFETY: as above.
    let data = unsafe { (*timer).data };
    // SAFETY: main_loop's fast queue; the argument is a status, not a pointer.
    unsafe { create_event(fast_events, exit_event, &[data]) };
}

unsafe extern "C" fn exit_event(argv: *mut *mut c_void) {
    // SAFETY: the event's first argument, an int stored as a pointer.
    let arg = unsafe { argv.read() };
    let status = arg as isize as c_int;
    if EXIT_NEED_DELAY.load(Relaxed) != 0 {
        // SAFETY: main_loop is initialized; main thread only.
        unsafe { main_loop.exit_delay_timer.data = arg };
        // SAFETY: as above; the exit-delay timer.
        let timer = exit_delay_timer();
        // SAFETY: as above.
        unsafe {
            uv_timer_start(timer, Some(exit_delay_cb), 0, 0);
        }
        return;
    }

    // SAFETY: C globals, main thread only.
    if !unsafe { exiting } {
        // SAFETY: as above.
        if unsafe { ui_client_channel_id } != 0 {
            // SAFETY: no Rust resources are live (plan Q8).
            unsafe { os_exit(status) };
        } else {
            debug_assert!(status == 0); // Called from rpc_close(), which passes 0 as status.
            // SAFETY: as above.
            unsafe { preserve_exit(core::ptr::null()) };
        }
    }
}

/// Performs self-exit because the primary RPC channel was closed.
#[unsafe(no_mangle)]
pub extern "C" fn exit_on_closed_chan(status: c_int) {
    nvim_sys::dlog!(
        "exit_on_closed_chan",
        "self-exit triggered by closed RPC channel..."
    );
    // SAFETY: main_loop is initialized; main thread only.
    let fast_events = unsafe { main_loop.fast_events };
    // SAFETY: main_loop's fast queue; the argument is a status, not a pointer.
    unsafe { create_event(fast_events, exit_event, &[status as isize as *mut c_void]) };
}

unsafe extern "C" fn on_proc_exit(proc: *mut Proc) {
    // SAFETY: a live Proc.
    let p = unsafe { &*proc };
    let l = p.loop_;
    // C's format is "status=%d" PRIu64, so the line ends in "lu".
    nvim_sys::ilog!(
        "on_proc_exit",
        "child exited: pid={} status={}lu",
        p.pid,
        p.status
    );

    // Process has terminated, but there could still be data to be read from the
    // OS. We are still in the libuv loop, so we cannot call code that polls for
    // more data directly. Instead delay the reading after the libuv loop by
    // queueing proc_close_handles() as an event.
    let queue = if p.events.is_null() {
        // SAFETY: the process's loop.
        unsafe { (*l).events }
    } else {
        p.events
    };
    // SAFETY: a valid queue; the Proc lives until its close event.
    unsafe { create_event(queue, proc_close_handles, &[proc.cast()]) };
}

unsafe extern "C" fn on_proc_stream_close(_stream: *mut Stream, data: *mut c_void) {
    // SAFETY: the stream's internal_data is its Proc (proc_spawn).
    unsafe { decref(data.cast::<Proc>()) };
}
