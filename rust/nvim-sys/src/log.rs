//! Logging from Rust through C's `logmsg()` (plan wave 2, Q1/Q2).
//!
//! The message is formatted in Rust and passed as `"%s"`, so no C variadic
//! formatting happens on Rust data. The C function name is given explicitly,
//! so log lines keep the name the C code logged; the line number is the Rust
//! one.

use core::ffi::{CStr, c_int};

/// Writes one log entry at `level` (`LOGLVL_*`) for C function `func`.
/// Returns what `logmsg()` returns (false if the entry was skipped).
pub fn logmsg_str(level: c_int, func: &CStr, line: u32, eol: bool, msg: &str) -> bool {
    // A NUL inside the message would end the C string early: drop it.
    let mut bytes: Vec<u8> = msg.bytes().filter(|&b| b != 0).collect();
    bytes.push(0);
    let line = c_int::try_from(line).unwrap_or(c_int::MAX);
    // SAFETY: "%s" takes one NUL-terminated string, `bytes` is NUL-terminated
    // and has no interior NUL; `func` is a valid C string; the context
    // argument may be NULL.
    unsafe {
        crate::logmsg(
            level,
            core::ptr::null(),
            func.as_ptr(),
            line,
            eol,
            c"%s".as_ptr(),
            bytes.as_ptr(),
        )
    }
}

/// `ELOG(...)` for Rust: `elog!("c_function_name", "fmt", args...)`.
#[macro_export]
macro_rules! elog {
    ($func:literal, $($arg:tt)*) => {
        $crate::log::logmsg_str(
            $crate::LOGLVL_ERR as ::core::ffi::c_int,
            ::core::ffi::CStr::from_bytes_with_nul(concat!($func, "\0").as_bytes()).unwrap(),
            line!(),
            true,
            &::std::format!($($arg)*),
        )
    };
}

/// `WLOG(...)` for Rust: always compiled in, like ELOG.
#[macro_export]
macro_rules! wlog {
    ($func:literal, $($arg:tt)*) => {
        $crate::log::logmsg_str(
            $crate::LOGLVL_WRN as ::core::ffi::c_int,
            ::core::ffi::CStr::from_bytes_with_nul(concat!($func, "\0").as_bytes()).unwrap(),
            line!(),
            true,
            &::std::format!($($arg)*),
        )
    };
}

/// `DLOG(...)` for Rust. Like C, it is compiled in only for Debug builds
/// (CMake's Debug config builds Rust with the dev profile).
#[macro_export]
macro_rules! dlog {
    ($func:literal, $($arg:tt)*) => {
        if cfg!(debug_assertions) {
            $crate::log::logmsg_str(
                $crate::LOGLVL_DBG as ::core::ffi::c_int,
                ::core::ffi::CStr::from_bytes_with_nul(concat!($func, "\0").as_bytes()).unwrap(),
                line!(),
                true,
                &::std::format!($($arg)*),
            );
        }
    };
}

/// `ILOG(...)` for Rust. Like C, compiled in only for Debug builds.
#[macro_export]
macro_rules! ilog {
    ($func:literal, $($arg:tt)*) => {
        if cfg!(debug_assertions) {
            $crate::log::logmsg_str(
                $crate::LOGLVL_INF as ::core::ffi::c_int,
                ::core::ffi::CStr::from_bytes_with_nul(concat!($func, "\0").as_bytes()).unwrap(),
                line!(),
                true,
                &::std::format!($($arg)*),
            );
        }
    };
}
