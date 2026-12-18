//! Rust port of `src/nvim/event/libuv_proc.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/libuv_proc.rs.h (cbindgen).
//!
//! Spawning processes with uv_spawn. `LibuvProc` stays a C struct: it
//! embeds the `Proc` (whose streams hold libuv handles) and the
//! `uv_process_t`, and is "inherited" by pointer cast (`Proc *` <->
//! `LibuvProc *`). Only the non-Windows paths are ported (plan Q13).

use core::ffi::{c_int, c_void};
use nvim_sys::event::{proc_get_exepath, proc_init};
use nvim_sys::{
    LibuvProc, Loop, Proc, ProcType, close, os_free_fullenv, tv_dict_to_env,
    ui_client_forward_stdin, uv_close, uv_file, uv_handle_t, uv_pipe, uv_pipe_open, uv_pipe_t,
    uv_process_flags, uv_process_t, uv_spawn, uv_stdio_flags, uv_strerror,
};

/// UI_CLIENT_STDIN_FD (ui_client.h)
const UI_CLIENT_STDIN_FD: c_int = 3;
const _: () = assert!(UI_CLIENT_STDIN_FD == 3);
/// STDERR_FILENO
const STDERR_FILENO: c_int = 2;

/// Configures a stdio slot (`idx`) before spawning a process: connects the parent end to
/// `parent_pipe` and sets up the fd/pipe the child inherits. `child_readable` is true for the
/// child's stdin (the child reads), false for stdout/stderr (the child writes).
///
/// Records any fd the parent must close after spawn in `to_close[idx]`.
///
/// # Safety
/// `uvproc` is valid; `parent_pipe` is an initialized pipe handle.
unsafe fn libuv_proc_stdio(
    uvproc: *mut LibuvProc,
    idx: usize,
    parent_pipe: *mut uv_pipe_t,
    child_readable: bool,
    to_close: &mut [c_int; 3],
) {
    // Inherited-fd pipe: create a uv_pipe() pair, hand one end to child via UV_INHERIT_FD and keep
    // other for parent.
    //
    // On non-Windows uv_pipe() is preferred over UV_CREATE_PIPE: as of libuv 1.51, UV_CREATE_PIPE
    // uses socketpair() (behaves confusingly on Linux: breaks /proc/<pid>/fd/0, which the Linux
    // socket maintainer disowned).
    let child_flags: c_int = 0;
    let nonblock = uv_stdio_flags::UV_NONBLOCK_PIPE as c_int;
    // pipe_pair[0] is the read end, pipe_pair[1] the write end; the parent end is non-blocking.
    let mut pipe_pair: [uv_file; 2] = [0; 2];
    // SAFETY: two writable fds. (The result is ignored, as in C.)
    unsafe {
        uv_pipe(
            pipe_pair.as_mut_ptr(),
            if child_readable {
                child_flags
            } else {
                nonblock
            },
            if child_readable {
                nonblock
            } else {
                child_flags
            },
        )
    };

    // child_readable: child reads pipe_pair[0], parent writes pipe_pair[1].
    // else:           child writes pipe_pair[1], parent reads pipe_pair[0].
    let child_fd = if child_readable {
        pipe_pair[0]
    } else {
        pipe_pair[1]
    };
    let parent_fd = if child_readable {
        pipe_pair[1]
    } else {
        pipe_pair[0]
    };
    // SAFETY: caller contract.
    let slot = unsafe { &mut (*uvproc).uvstdio[idx] };
    slot.flags = uv_stdio_flags::UV_INHERIT_FD;
    slot.data.fd = child_fd;
    to_close[idx] = child_fd;
    // SAFETY: an initialized pipe handle and a fresh fd.
    unsafe { uv_pipe_open(parent_pipe, parent_fd) };
}

/// @returns zero on success, or negative error code
///
/// # Safety
/// `uvproc` was made by libuv_proc_init and set up by proc_spawn.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libuv_proc_spawn(uvproc: *mut LibuvProc) -> c_int {
    let proc = uvproc.cast::<Proc>();
    // SAFETY: caller contract; not held across uv_spawn.
    let u = unsafe { &mut *uvproc };
    // SAFETY: caller contract.
    u.uvopts.file = unsafe { proc_get_exepath(proc) };
    u.uvopts.args = u.proc_.argv;
    u.uvopts.flags = uv_process_flags::UV_PROCESS_WINDOWS_HIDE;
    // Always setsid() on unix-likes. #8107
    u.uvopts.flags |= uv_process_flags::UV_PROCESS_DETACHED;
    u.uvopts.exit_cb = Some(exit_cb);
    u.uvopts.cwd = u.proc_.cwd;

    u.uvopts.stdio = u.uvstdio.as_mut_ptr();
    u.uvopts.stdio_count = 3;
    u.uvstdio[0].flags = uv_stdio_flags::UV_IGNORE;
    u.uvstdio[1].flags = uv_stdio_flags::UV_IGNORE;
    u.uvstdio[2].flags = uv_stdio_flags::UV_IGNORE;

    // SAFETY: a global set at startup, main thread only.
    if unsafe { ui_client_forward_stdin } {
        u.uvopts.stdio_count = 4;
        u.uvstdio[3].data.fd = 0;
        u.uvstdio[3].flags = uv_stdio_flags::UV_INHERIT_FD;
    }
    u.uv.data = proc.cast::<c_void>();

    u.uvopts.env = if u.proc_.env.is_null() {
        core::ptr::null_mut()
    } else {
        // SAFETY: the job's env dict.
        unsafe { tv_dict_to_env(u.proc_.env) }
    };

    let mut to_close: [c_int; 3] = [-1, -1, -1];

    if !u.proc_.in_.closed {
        // The pipe member of the stdin stream's handle union.
        let pipe = &raw mut u.proc_.in_.uv.pipe;
        // SAFETY: as above.
        unsafe { libuv_proc_stdio(uvproc, 0, pipe, true, &mut to_close) };
    }

    // SAFETY: caller contract, re-borrowed after the calls above.
    let u = unsafe { &mut *uvproc };
    if !u.proc_.out.s.closed {
        // The pipe member of the stdout stream's handle union.
        let pipe = &raw mut u.proc_.out.s.uv.pipe;
        // SAFETY: as above.
        unsafe { libuv_proc_stdio(uvproc, 1, pipe, false, &mut to_close) };
    }

    // SAFETY: as above.
    let u = unsafe { &mut *uvproc };
    if !u.proc_.err.s.closed {
        // The pipe member of the stderr stream's handle union.
        let pipe = &raw mut u.proc_.err.s.uv.pipe;
        // SAFETY: as above.
        unsafe { libuv_proc_stdio(uvproc, 2, pipe, false, &mut to_close) };
    } else if u.proc_.fwd_err {
        u.uvstdio[2].flags = uv_stdio_flags::UV_INHERIT_FD;
        u.uvstdio[2].data.fd = STDERR_FILENO;
    }

    // SAFETY: as above.
    let u = unsafe { &mut *uvproc };
    // SAFETY: the process's loop.
    let uvloop = unsafe { &raw mut (*u.proc_.loop_).uv };
    // SAFETY: the handle and options inside the LibuvProc, which stays put.
    let status = unsafe { uv_spawn(uvloop, &mut u.uv, &u.uvopts) };
    if status != 0 {
        if cfg!(debug_assertions) {
            // SAFETY: NUL-terminated.
            let file = unsafe { core::ffi::CStr::from_ptr(u.uvopts.file) };
            // SAFETY: a libuv error code.
            let msg = unsafe { uv_strerror(status) };
            // SAFETY: libuv returns a NUL-terminated string.
            let msg = unsafe { core::ffi::CStr::from_ptr(msg) };
            nvim_sys::ilog!(
                "libuv_proc_spawn",
                "uv_spawn({}) failed: {}",
                file.to_string_lossy(),
                msg.to_string_lossy()
            );
        }
        if !u.uvopts.env.is_null() {
            // SAFETY: built by tv_dict_to_env above.
            unsafe { os_free_fullenv(u.uvopts.env) };
        }
    } else {
        u.proc_.pid = u.uv.pid;
    }

    // exit:
    for fd in to_close {
        if fd > -1 {
            // SAFETY: the child's end, which the parent no longer needs.
            unsafe { close(fd) };
        }
    }
    status
}

/// Close the process handle; `internal_close_cb` runs once it is closed.
///
/// # Safety
/// `uvproc` was spawned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libuv_proc_close(uvproc: *mut LibuvProc) {
    // SAFETY: caller contract.
    let h = unsafe { &raw mut (*uvproc).uv }.cast::<uv_handle_t>();
    // SAFETY: the open process handle.
    unsafe { uv_close(h, Some(close_cb)) };
}

unsafe extern "C" fn close_cb(handle: *mut uv_handle_t) {
    // SAFETY: the handle's data is its Proc (libuv_proc_spawn).
    let proc = unsafe { (*handle).data }.cast::<Proc>();
    // SAFETY: a live Proc.
    let cb = unsafe { (*proc).internal_close_cb };
    if let Some(cb) = cb {
        // SAFETY: the process's close callback.
        unsafe { cb(proc) };
    }
    let uvproc = proc.cast::<LibuvProc>();
    // SAFETY: the Proc is the first member of its LibuvProc.
    let env = unsafe { (*uvproc).uvopts.env };
    if !env.is_null() {
        // SAFETY: built by tv_dict_to_env.
        unsafe { os_free_fullenv(env) };
    }
}

unsafe extern "C" fn exit_cb(handle: *mut uv_process_t, status: i64, term_signal: c_int) {
    // SAFETY: the handle's data is its Proc.
    let proc = unsafe { (*handle).data }.cast::<Proc>();
    // SAFETY: a live Proc.
    let p = unsafe { &mut *proc };
    p.status = if term_signal != 0 {
        128 + term_signal
    } else {
        status as c_int
    };
    let cb = p.internal_exit_cb;
    // SAFETY: set by proc_spawn.
    unsafe { cb.expect("process without internal_exit_cb")(proc) };
}

/// A LibuvProc for `loop_`, with `proc_init` defaults.
#[unsafe(no_mangle)]
pub extern "C" fn libuv_proc_init(loop_: *mut Loop, data: *mut c_void) -> LibuvProc {
    // SAFETY: all-zero is a valid LibuvProc, as C's initializer leaves the
    // other members zero.
    let mut rv: LibuvProc = unsafe { core::mem::zeroed() };
    rv.proc_ = proc_init(loop_, ProcType::kProcTypeUv, data);
    rv
}

const _: () = assert!(core::mem::offset_of!(LibuvProc, proc_) == 0);
