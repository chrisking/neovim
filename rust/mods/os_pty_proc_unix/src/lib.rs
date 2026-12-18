//! Rust port of `src/nvim/os/pty_proc_unix.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/pty_proc_unix.rs.h (cbindgen).
//!
//! Pseudo-terminal jobs. Only the Linux parent side is here (plan Q13): it
//! opens the pty with forkpty(), sets up the master descriptor, and reaps
//! children on SIGCHLD. The forked child runs `pty_proc_init_child()`, which
//! stays in C (plan Q9) so no Rust code runs between fork() and exec().
//! `PtyProc` stays a C struct that embeds its `Proc` as the first member.
#![cfg(target_os = "linux")]

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_sys::event::proc_init;
use nvim_sys::{
    F_GETFL, F_SETFL, Loop, O_NONBLOCK, POLLIN, Proc, ProcType, PtyProc, SIGCHLD, SIGCONT, SIGKILL,
    TIOCSWINSZ, close, dup, fcntl, forkpty, ioctl, kill, killpg, os_set_cloexec, poll, pollfd,
    ptsname, pty_proc_init_child, termios, uv_disable_stdio_inheritance, uv_pipe_open, uv_pipe_t,
    uv_signal_start, uv_signal_stop, uv_signal_t, uv_strerror, waitpid, winsize,
};

/// The errno of the last failed libc call.
fn errno() -> c_int {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// strerror(errno) as text.
fn errno_str(err: c_int) -> String {
    std::io::Error::from_raw_os_error(err).to_string()
}

/// `termios_default` (function-local static in C), filled on first use.
struct TermiosDefault(UnsafeCell<termios>);
// SAFETY: only touched from the main thread, by pty_proc_spawn.
unsafe impl Sync for TermiosDefault {}
// SAFETY: all-zero is a valid termios (plain C data), as the C static is.
static TERMIOS_DEFAULT: TermiosDefault = TermiosDefault(UnsafeCell::new(unsafe {
    core::mem::MaybeUninit::zeroed().assume_init()
}));

/// @returns zero on success, or negative error code
///
/// # Safety
/// `ptyproc` was made by pty_proc_init and set up by proc_spawn.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_spawn(ptyproc: *mut PtyProc) -> c_int {
    // termios initialized at first use
    let termios_default = TERMIOS_DEFAULT.0.get();
    // SAFETY: main thread only (see TermiosDefault).
    if unsafe { (*termios_default).c_cflag } == 0 {
        // SAFETY: as above.
        init_termios(unsafe { &mut *termios_default });
    }

    let proc = ptyproc.cast::<Proc>();
    // SAFETY: caller contract.
    let p = unsafe { &mut *proc };
    debug_assert!(p.err.s.closed);
    // SAFETY: the process's loop, which outlives it.
    let l = unsafe { &mut *p.loop_ };
    // SAFETY: the loop's signal handle, initialized by loop_init.
    unsafe {
        uv_signal_start(
            &raw mut l.children_watcher,
            Some(chld_handler),
            SIGCHLD as c_int,
        )
    };
    // SAFETY: caller contract.
    let pp = unsafe { &mut *ptyproc };
    pp.winsize = winsize {
        ws_row: pp.height,
        ws_col: pp.width,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: no preconditions.
    unsafe { uv_disable_stdio_inheritance() };
    let mut master: c_int = 0;
    // SAFETY: an out fd, a NULL name, and termios/winsize that outlive the call.
    let pid = unsafe {
        forkpty(
            &mut master,
            core::ptr::null_mut(),
            termios_default,
            &raw mut pp.winsize,
        )
    };

    if pid < 0 {
        let err = errno();
        nvim_sys::elog!("pty_proc_spawn", "forkpty failed: {}", errno_str(err));
        return -err;
    } else if pid == 0 {
        // The child: C from here on (plan Q9).
        // SAFETY: the job, as set up by the parent before fork().
        unsafe { pty_proc_init_child(ptyproc) }; // never returns
    }

    let status = 'error: {
        // make sure the master file descriptor is non blocking
        // SAFETY: the master fd forkpty returned.
        let master_status_flags = unsafe { fcntl(master, F_GETFL as c_int) };
        if master_status_flags == -1 {
            let err = errno();
            nvim_sys::elog!(
                "pty_proc_spawn",
                "Failed to get master descriptor status flags: {}",
                errno_str(err)
            );
            break 'error -err;
        }
        // SAFETY: as above.
        if unsafe {
            fcntl(
                master,
                F_SETFL as c_int,
                master_status_flags | O_NONBLOCK as c_int,
            )
        } == -1
        {
            let err = errno();
            nvim_sys::elog!(
                "pty_proc_spawn",
                "Failed to make master descriptor non-blocking: {}",
                errno_str(err)
            );
            break 'error -err;
        }

        // Other jobs and providers should not get a copy of this file descriptor.
        // SAFETY: as above.
        if unsafe { os_set_cloexec(master) } == -1 {
            let err = errno();
            nvim_sys::elog!(
                "pty_proc_spawn",
                "Failed to set CLOEXEC on ptmx file descriptor"
            );
            break 'error -err;
        }

        // SAFETY: caller contract (not held across the calls above).
        let p = unsafe { &mut *proc };
        if !p.in_.closed {
            // The pipe member of the stdin stream's handle union.
            // SAFETY: an initialized pipe handle and an open fd.
            let status = unsafe { set_duplicating_descriptor(master, &raw mut p.in_.uv.pipe) };
            if status != 0 {
                break 'error status;
            }
        }
        if !p.out.s.closed {
            // The pipe member of the stdout stream's handle union.
            // SAFETY: as above.
            let status = unsafe { set_duplicating_descriptor(master, &raw mut p.out.s.uv.pipe) };
            if status != 0 {
                break 'error status;
            }
        }

        // SAFETY: caller contract.
        let pp = unsafe { &mut *ptyproc };
        pp.tty_fd = master;
        pp.proc_.pid = pid;
        return 0;
    };

    // error:
    // SAFETY: the master fd, not handed to any stream.
    unsafe { close(master) };
    // SAFETY: our own child.
    unsafe { kill(pid, SIGKILL as c_int) };
    // SAFETY: as above; the status is not needed.
    unsafe { waitpid(pid, core::ptr::null_mut(), 0) };
    status
}

/// The name of the job's tty (ptsname of the master), or NULL.
///
/// # Safety
/// `ptyproc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_tty_name(ptyproc: *mut PtyProc) -> *const c_char {
    // SAFETY: caller contract.
    let fd = unsafe { (*ptyproc).tty_fd };
    // SAFETY: any fd; ptsname fails on a bad one.
    unsafe { ptsname(fd) }
}

/// Resize the job's terminal.
///
/// # Safety
/// `ptyproc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_resize(ptyproc: *mut PtyProc, width: u16, height: u16) {
    // SAFETY: caller contract.
    let pp = unsafe { &mut *ptyproc };
    pp.winsize = winsize {
        ws_row: height,
        ws_col: width,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCSWINSZ reads one winsize, which lives in the PtyProc.
    unsafe { ioctl(pp.tty_fd, TIOCSWINSZ as _, &raw const pp.winsize) };
}

/// Continue a suspended job.
///
/// # Safety
/// `ptyproc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_resume(ptyproc: *mut PtyProc) {
    // Send SIGCONT to the entire process group, as some shells (e.g. fish) don't
    // propagate SIGCONT to suspended child processes.
    // SAFETY: caller contract.
    let pid = unsafe { (*ptyproc).proc_.pid };
    // SAFETY: no memory is passed.
    unsafe { killpg(pid, SIGCONT as c_int) };
}

/// On Linux, libuv's polling (which uses epoll) doesn't flush PTY master's pending
/// work on kernel workqueue, so use an explicit poll() before that. #37982
/// Note that poll() only flushes pending work if no data is immediately available,
/// so this function is needed before every libuv poll in flush_stream().
///
/// # Safety
/// `ptyproc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_flush_master(ptyproc: *mut PtyProc) {
    let mut pfd = pollfd {
        // SAFETY: caller contract.
        fd: unsafe { (*ptyproc).tty_fd },
        events: POLLIN as _,
        revents: 0,
    };
    loop {
        // SAFETY: one pollfd.
        let n = unsafe { poll(&mut pfd, 1, 0) };
        if !(n < 0 && errno() == nvim_sys::EINTR as c_int) {
            break;
        }
    }
}

/// Close the master and run the process's close callback.
///
/// # Safety
/// `ptyproc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_close(ptyproc: *mut PtyProc) {
    // SAFETY: caller contract.
    unsafe { pty_proc_close_master(ptyproc) };
    let proc = ptyproc.cast::<Proc>();
    // SAFETY: caller contract.
    let cb = unsafe { (*proc).internal_close_cb };
    if let Some(cb) = cb {
        // SAFETY: the process's close callback.
        unsafe { cb(proc) };
    }
}

/// Close the master descriptor, if open.
///
/// # Safety
/// `ptyproc` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_close_master(ptyproc: *mut PtyProc) {
    // SAFETY: caller contract.
    let pp = unsafe { &mut *ptyproc };
    if pp.tty_fd >= 0 {
        // SAFETY: the job's own master fd.
        unsafe { close(pp.tty_fd) };
        pp.tty_fd = -1;
    }
}

/// Stop reaping children on SIGCHLD.
///
/// # Safety
/// `loop_` is an initialized loop.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pty_proc_teardown(loop_: *mut Loop) {
    // SAFETY: caller contract.
    let watcher = unsafe { &raw mut (*loop_).children_watcher };
    // SAFETY: the loop's signal handle.
    unsafe { uv_signal_stop(watcher) };
}

/// The termios a new pty starts with (taken from pangoterm).
fn init_termios(t: &mut termios) {
    use nvim_sys::{
        BS0, CR0, CREAD, CS8, ECHO, ECHOCTL, ECHOE, ECHOK, ECHOKE, FF0, ICANON, ICRNL, IEXTEN,
        ISIG, IUTF8, IXON, NL0, ONLCR, OPOST, TAB0, VEOF, VEOL, VEOL2, VERASE, VINTR, VKILL,
        VLNEXT, VMIN, VQUIT, VREPRINT, VSTART, VSTOP, VSUSP, VT0, VTIME, VWERASE,
    };
    // The <termios.h> flag macros bind as i32; the fields are tcflag_t.
    let f = |x: i32| x.cast_unsigned();
    // Taken from pangoterm
    t.c_iflag = f(ICRNL | IXON);
    t.c_oflag = f(OPOST | ONLCR);
    t.c_oflag |= f(TAB0);
    t.c_cflag = f(CS8 | CREAD);
    t.c_lflag = f(ISIG | ICANON | IEXTEN | ECHO | ECHOE | ECHOK);

    // not using cfsetspeed, not available on all platforms
    // C passes the number 38400, not B38400. glibc rejects it (EINVAL) and the
    // speed stays 0, which `stty -a` in a job shows ("speed 0 baud"). Kept as
    // in C; the foundry/diffrun/os_pty_proc session pins it.
    const SPEED: nvim_sys::speed_t = 38400;
    // SAFETY: a valid termios.
    unsafe { nvim_sys::cfsetispeed(t, SPEED) };
    // SAFETY: as above.
    unsafe { nvim_sys::cfsetospeed(t, SPEED) };

    t.c_iflag |= f(IUTF8);
    t.c_oflag |= f(NL0);
    t.c_oflag |= f(CR0);
    t.c_oflag |= f(BS0);
    t.c_oflag |= f(VT0);
    t.c_oflag |= f(FF0);
    t.c_lflag |= f(ECHOCTL);
    t.c_lflag |= f(ECHOKE);

    /// _POSIX_VDISABLE ('\0' on Linux)
    const POSIX_VDISABLE: u8 = 0;
    let ctrl = |c: u8| 0x1f & c;
    let cc = &mut t.c_cc;
    cc[VINTR as usize] = ctrl(b'C');
    cc[VQUIT as usize] = ctrl(b'\\');
    cc[VERASE as usize] = 0x7f;
    cc[VKILL as usize] = ctrl(b'U');
    cc[VEOF as usize] = ctrl(b'D');
    cc[VEOL as usize] = POSIX_VDISABLE;
    cc[VEOL2 as usize] = POSIX_VDISABLE;
    cc[VSTART as usize] = ctrl(b'Q');
    cc[VSTOP as usize] = ctrl(b'S');
    cc[VSUSP as usize] = ctrl(b'Z');
    cc[VREPRINT as usize] = ctrl(b'R');
    cc[VWERASE as usize] = ctrl(b'W');
    cc[VLNEXT as usize] = ctrl(b'V');
    cc[VMIN as usize] = 1;
    cc[VTIME as usize] = 0;
}

/// Opens `pipe` on a CLOEXEC duplicate of `fd`.
/// @returns zero, or a negative error code (libuv convention)
///
/// # Safety
/// `pipe` is an initialized pipe handle; `fd` is open.
unsafe fn set_duplicating_descriptor(fd: c_int, pipe: *mut uv_pipe_t) -> c_int {
    // SAFETY: any fd.
    let fd_dup = unsafe { dup(fd) };
    if fd_dup < 0 {
        let err = errno();
        nvim_sys::elog!(
            "set_duplicating_descriptor",
            "Failed to dup descriptor {}: {}",
            fd,
            errno_str(err)
        );
        return -err;
    }

    let status = 'error: {
        // SAFETY: our fresh fd.
        if unsafe { os_set_cloexec(fd_dup) } == -1 {
            let err = errno();
            nvim_sys::elog!(
                "set_duplicating_descriptor",
                "Failed to set CLOEXEC on duplicate fd"
            );
            break 'error -err;
        }
        // SAFETY: caller contract; the fresh fd.
        let status = unsafe { uv_pipe_open(pipe, fd_dup) };
        if status != 0 {
            // SAFETY: a libuv error code.
            let msg = unsafe { uv_strerror(status) };
            // SAFETY: libuv returns a NUL-terminated string.
            let msg = unsafe { CStr::from_ptr(msg) };
            nvim_sys::elog!(
                "set_duplicating_descriptor",
                "Failed to set pipe to descriptor {}: {}",
                fd_dup,
                msg.to_string_lossy()
            );
            break 'error status;
        }
        return status;
    };

    // error:
    // SAFETY: our fresh fd, not handed to libuv.
    unsafe { close(fd_dup) };
    status
}

// The <sys/wait.h> status macros (glibc encoding).
const fn wifstopped(s: c_int) -> bool {
    s & 0xff == 0x7f
}
const fn wifcontinued(s: c_int) -> bool {
    s == 0xffff
}
const fn wifexited(s: c_int) -> bool {
    s & 0x7f == 0
}
const fn wexitstatus(s: c_int) -> c_int {
    (s & 0xff00) >> 8
}
const fn wtermsig(s: c_int) -> c_int {
    s & 0x7f
}
const fn wifsignaled(s: c_int) -> bool {
    (((s & 0x7f) + 1) as i8 >> 1) > 0
}

/// SIGCHLD: reap (or note stop/continue of) every child of the loop.
unsafe extern "C" fn chld_handler(handle: *mut uv_signal_t, _signum: c_int) {
    // SAFETY: libuv passes the live signal handle.
    let uvloop = unsafe { (*handle).loop_ };
    // SAFETY: the uv loop's data is its Loop (loop_init).
    let l = unsafe { (*uvloop).data }.cast::<Loop>();

    let mut i = 0;
    loop {
        // SAFETY: the Loop; re-read each time, as callbacks may change the list.
        let children = unsafe { &(*l).children };
        if i >= children.size {
            break;
        }
        // SAFETY: i < size.
        let proc = unsafe { children.items.wrapping_add(i).read() };
        i += 1;
        // SAFETY: a live child Proc.
        let pid = unsafe { (*proc).pid };
        let mut stat: c_int = 0;
        let rpid = loop {
            // SAFETY: a writable status; any pid.
            let r = unsafe {
                waitpid(
                    pid,
                    &mut stat,
                    (nvim_sys::WNOHANG | nvim_sys::WUNTRACED | nvim_sys::WCONTINUED) as c_int,
                )
            };
            if !(r < 0 && errno() == nvim_sys::EINTR as c_int) {
                break r;
            }
        };

        if rpid <= 0 {
            continue;
        }

        // SAFETY: a live child Proc.
        let p = unsafe { &mut *proc };
        if wifstopped(stat) {
            // SAFETY: the job's state callback (set by proc_spawn).
            unsafe { p.state_cb.expect("process without state_cb")(proc, true, p.data) };
            continue;
        }
        if wifcontinued(stat) {
            // SAFETY: as above.
            unsafe { p.state_cb.expect("process without state_cb")(proc, false, p.data) };
            continue;
        }

        if wifexited(stat) {
            p.status = wexitstatus(stat);
        } else if wifsignaled(stat) {
            p.status = 128 + wtermsig(stat);
        }
        // SAFETY: set by proc_spawn.
        unsafe {
            p.internal_exit_cb
                .expect("process without internal_exit_cb")(proc)
        };
    }
}

/// A PtyProc for `loop_`, with an 80x24 size and no tty yet.
#[unsafe(no_mangle)]
pub extern "C" fn pty_proc_init(loop_: *mut Loop, data: *mut c_void) -> PtyProc {
    // SAFETY: all-zero is a valid PtyProc, as C's `{ 0 }` initializer.
    let mut rv: PtyProc = unsafe { core::mem::zeroed() };
    rv.proc_ = proc_init(loop_, ProcType::kProcTypePty, data);
    rv.width = 80;
    rv.height = 24;
    rv.tty_fd = -1;
    rv
}

const _: () = assert!(core::mem::offset_of!(PtyProc, proc_) == 0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_status_macros() {
        // exit(3)
        let s = 3 << 8;
        assert!(wifexited(s) && !wifsignaled(s) && !wifstopped(s) && !wifcontinued(s));
        assert_eq!(wexitstatus(s), 3);
        // killed by SIGKILL (9), with and without a core dump
        for s in [9, 9 | 0x80] {
            assert!(!wifexited(s) && wifsignaled(s) && !wifstopped(s));
            assert_eq!(wtermsig(s), 9);
        }
        // stopped by SIGTSTP (20)
        let s = (20 << 8) | 0x7f;
        assert!(wifstopped(s) && !wifexited(s) && !wifsignaled(s));
        // continued
        assert!(wifcontinued(0xffff) && !wifexited(0xffff) && !wifsignaled(0xffff));
    }
}
