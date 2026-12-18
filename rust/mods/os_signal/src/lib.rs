//! Rust port of `src/nvim/os/signal.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/signal.rs.h (cbindgen).
//!
//! Nvim's signal watchers. The `SignalWatcher`s hold libuv handles, so they
//! live in statics that never move (zero-initialized, as C statics are);
//! everything here runs on the main thread. Only the POSIX code is ported
//! (plan Q13): on Linux every `#ifdef SIG...` branch is compiled.
//!
//! `deadly_signal` ends in `preserve_exit`, which does not return: no owned
//! Rust value is alive at that call.

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::sync::atomic::{AtomicBool, Ordering};
use nvim_mod_event_signal::{
    signal_watcher_close, signal_watcher_init, signal_watcher_start, signal_watcher_stop,
};
use nvim_sys::sig::{SIG_IGN, signal};
use nvim_sys::{
    IOSIZE, IObuff, SIG_SETMASK, SIGHUP, SIGINT, SIGPIPE, SIGPWR, SIGQUIT, SIGTERM, SIGTSTP,
    SIGUSR1, SIGWINCH, SignalWatcher, VimVarIndex, apply_autocmds, auto_event, autowrite_all,
    curbuf, main_loop, ml_sync_all, p_awa, preserve_exit, pthread_sigmask, set_vim_var_nr,
    sigemptyset, sigset_t, v_dying,
};

struct Watcher(UnsafeCell<SignalWatcher>);
// SAFETY: the watchers are only touched from the main thread, like the C
// statics; libuv keeps pointers to them, so they must not move.
unsafe impl Sync for Watcher {}

impl Watcher {
    const fn new() -> Self {
        // SAFETY: all-zero is a valid SignalWatcher (C zero-initializes statics).
        Watcher(UnsafeCell::new(unsafe { core::mem::zeroed() }))
    }
    fn get(&self) -> *mut SignalWatcher {
        self.0.get()
    }
}

static SPIPE: Watcher = Watcher::new();
static SHUP: Watcher = Watcher::new();
static SINT: Watcher = Watcher::new();
static SQUIT: Watcher = Watcher::new();
static STERM: Watcher = Watcher::new();
static SUSR1: Watcher = Watcher::new();
static SWINCH: Watcher = Watcher::new();
static STSTP: Watcher = Watcher::new();
static SPWR: Watcher = Watcher::new();

static REJECTING_DEADLY: AtomicBool = AtomicBool::new(false);

/// Unblock all signals and start the watchers.
#[unsafe(no_mangle)]
pub extern "C" fn signal_init() {
    // Ensure a clean slate by unblocking all signals. For example, if SIGCHLD is
    // blocked, libuv may hang after spawning a subprocess on Linux. #5230
    // SAFETY: all-zero is valid storage for sigemptyset to fill.
    let mut mask: sigset_t = unsafe { core::mem::zeroed() };
    // SAFETY: a local set.
    unsafe { sigemptyset(&mut mask) };
    // SAFETY: as above.
    if unsafe { pthread_sigmask(SIG_SETMASK as c_int, &mask, core::ptr::null_mut()) } != 0 {
        nvim_sys::elog!(
            "signal_init",
            "Could not unblock signals, nvim might behave strangely."
        );
    }

    for w in [
        &SPIPE, &SHUP, &SINT, &SQUIT, &STERM, &STSTP, &SPWR, &SUSR1, &SWINCH,
    ] {
        // SAFETY: the main loop; a static watcher that never moves.
        unsafe { signal_watcher_init(&raw mut main_loop, w.get(), core::ptr::null_mut()) };
    }
    signal_start();
}

/// During shutdown, we don't want the default actions of these signals.
///
/// Note: Windows still has the race. See 5a7113128201 for attempted fix.
fn signal_ignore_deadly() {
    for s in [SIGHUP, SIGINT, SIGTERM, SIGQUIT] {
        // SAFETY: ignoring a signal installs no Rust handler.
        unsafe { signal(s, SIG_IGN) };
    }
}

/// Stop and close the watchers, ignoring deadly signals from now on.
#[unsafe(no_mangle)]
pub extern "C" fn signal_teardown() {
    signal_stop();
    signal_ignore_deadly();
    for w in [
        &SPIPE, &SHUP, &SINT, &SQUIT, &STERM, &STSTP, &SPWR, &SUSR1, &SWINCH,
    ] {
        // SAFETY: a watcher set up by signal_init.
        unsafe { signal_watcher_close(w.get(), None) };
    }
}

/// Start watching every handled signal.
#[unsafe(no_mangle)]
pub extern "C" fn signal_start() {
    for (w, s) in [
        (&SPIPE, SIGPIPE),
        (&SHUP, SIGHUP),
        (&SINT, SIGINT),
        (&SQUIT, SIGQUIT),
        (&STERM, SIGTERM),
        (&STSTP, SIGTSTP),
        (&SPWR, SIGPWR),
        (&SUSR1, SIGUSR1),
        (&SWINCH, SIGWINCH),
    ] {
        // SAFETY: a watcher set up by signal_init.
        unsafe { signal_watcher_start(w.get(), Some(on_signal), s) };
    }
}

/// Stop watching signals.
#[unsafe(no_mangle)]
pub extern "C" fn signal_stop() {
    for w in [
        &SPIPE, &SHUP, &SINT, &SQUIT, &STERM, &STSTP, &SPWR, &SUSR1, &SWINCH,
    ] {
        // SAFETY: a watcher set up by signal_init.
        unsafe { signal_watcher_stop(w.get()) };
    }
}

/// Ignore SIGHUP/SIGINT/SIGTERM/SIGQUIT events until signal_accept_deadly().
#[unsafe(no_mangle)]
pub extern "C" fn signal_reject_deadly() {
    REJECTING_DEADLY.store(true, Ordering::Relaxed);
}

/// Handle deadly signals again.
#[unsafe(no_mangle)]
pub extern "C" fn signal_accept_deadly() {
    REJECTING_DEADLY.store(false, Ordering::Relaxed);
}

fn signal_name(signum: c_int) -> &'static CStr {
    match signum {
        SIGPWR => c"SIGPWR",
        SIGPIPE => c"SIGPIPE",
        SIGTERM => c"SIGTERM",
        SIGTSTP => c"SIGTSTP",
        SIGQUIT => c"SIGQUIT",
        SIGHUP => c"SIGHUP",
        SIGINT => c"SIGINT",
        SIGUSR1 => c"SIGUSR1",
        SIGWINCH => c"SIGWINCH",
        _ => c"Unknown",
    }
}

// This function handles deadly signals.
// It tries to preserve any swap files and exit properly.
// (partly from Elvis).
// NOTE: this is scheduled on the event loop, not called directly from a signal handler.
fn deadly_signal(signum: c_int) -> ! {
    // Set the v:dying variable.
    // SAFETY: a valid v: variable.
    unsafe { set_vim_var_nr(VimVarIndex::VV_DYING, 1) };
    // SAFETY: the global, main thread only.
    unsafe { v_dying = 1 };

    let name = signal_name(signum);
    nvim_sys::ilog!(
        "deadly_signal",
        "got signal {} ({})",
        signum,
        name.to_string_lossy()
    );

    {
        let msg = format!("Nvim: Caught deadly signal '{}'\n", name.to_string_lossy());
        let io = (&raw mut IObuff).cast::<c_char>();
        let n = msg.len().min(IOSIZE as usize - 1);
        // SAFETY: IObuff holds IOSIZE bytes; n < IOSIZE.
        unsafe { core::ptr::copy_nonoverlapping(msg.as_ptr().cast::<c_char>(), io, n) };
        // SAFETY: as above.
        unsafe { io.wrapping_add(n).write(0) };
    }

    // SAFETY: the option global, main thread only.
    if unsafe { p_awa } != 0 && signum != SIGTERM && signum != SIGINT {
        // SAFETY: main thread.
        unsafe { autowrite_all() };
    }

    // Preserve files and exit.
    // SAFETY: IObuff is NUL-terminated; nothing owned is alive here.
    unsafe { preserve_exit((&raw const IObuff).cast::<c_char>()) }
}

/// `apply_autocmds(EVENT_SIGNAL, name, curbuf->b_fname, true, curbuf)`
fn signal_autocmd(name: &CStr) {
    // SAFETY: the current buffer, main thread only.
    let buf = unsafe { curbuf };
    let off = nvim_sys::nvim_field_offsets::NVIM_BUF_B_FNAME_OFFSET as usize;
    // SAFETY: `b_fname` (a `char *`) of the live current buffer, at the
    // offset the C compiler computed (nvim-sys wrapper.h).
    let fname = unsafe {
        buf.cast::<u8>()
            .wrapping_add(off)
            .cast::<*mut c_char>()
            .read()
    };
    // SAFETY: apply_autocmds does not modify the pattern.
    unsafe {
        apply_autocmds(
            auto_event::EVENT_SIGNAL,
            name.as_ptr().cast_mut(),
            fname,
            true,
            buf,
        )
    };
}

unsafe extern "C" fn on_signal(_handle: *mut SignalWatcher, signum: c_int, _data: *mut c_void) {
    assert!(signum >= 0);
    match signum {
        SIGPWR => {
            // Signal of a power failure (eg batteries low), flush the swap files to be safe
            // SAFETY: main thread.
            unsafe { ml_sync_all(0, 0, true) };
        }
        SIGPIPE => {
            // Ignore
        }
        SIGTSTP => {
            // SAFETY: the option global, main thread only.
            if unsafe { p_awa } != 0 {
                // SAFETY: main thread.
                unsafe { autowrite_all() };
            }
        }
        SIGHUP | SIGINT | SIGTERM | SIGQUIT => {
            if !REJECTING_DEADLY.load(Ordering::Relaxed) {
                deadly_signal(signum);
            }
        }
        SIGUSR1 => signal_autocmd(c"SIGUSR1"),
        SIGWINCH => signal_autocmd(c"SIGWINCH"),
        _ => {
            nvim_sys::elog!("on_signal", "invalid signal: {}", signum);
        }
    }
}
