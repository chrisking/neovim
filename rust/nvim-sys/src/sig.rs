//! `signal()` with the SIG_IGN/SIG_DFL constants, which are casts of
//! integers to handler pointers in C (`((__sighandler_t) 1)`) and cannot
//! be expressed as Rust function pointers. Declared here, by hand, with the
//! handler as an integer (as the `libc` crate does); not exported to C.

use core::ffi::c_int;

/// `sighandler_t` as an integer.
pub type SigHandler = usize;

/// SIG_IGN (`(__sighandler_t) 1`).
pub const SIG_IGN: SigHandler = 1;

unsafe extern "C" {
    /// signal(2).
    pub fn signal(signum: c_int, handler: SigHandler) -> SigHandler;
}
