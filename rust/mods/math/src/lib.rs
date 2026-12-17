//! Rust port of `src/nvim/math.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/math.rs.h (cbindgen).

use core::ffi::{c_int, c_uint};
use nvim_sys::{FAIL, OK};

/// Count number of set bits in bit field.
#[unsafe(no_mangle)]
pub extern "C" fn xpopcount(x: u64) -> c_uint {
    x.count_ones()
}

/// For overflow detection, add a digit safely to an int value.
///
/// Returns `OK` and stores `*value * 10 + digit`, or returns `FAIL` and leaves
/// `*value` unchanged if the result would not fit in an int.
///
/// # Safety
///
/// `value` must point to a valid, writable `int` (the same contract as the C version).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_append_digit_int(value: *mut c_int, digit: c_int) -> c_int {
    // SAFETY: the caller guarantees `value` points to a valid int.
    let x = unsafe { *value };
    // Same arithmetic as C. For digits 0..=9 nothing here can overflow; the
    // wrapping ops only keep an out-of-contract digit from aborting.
    if x > c_int::MAX.wrapping_sub(digit) / 10 {
        return FAIL;
    }
    // SAFETY: the caller guarantees `value` points to a valid, writable int.
    unsafe { *value = x.wrapping_mul(10).wrapping_add(digit) };
    OK
}

/// Return something that fits into an int.
#[unsafe(no_mangle)]
pub extern "C" fn trim_to_int(x: i64) -> c_int {
    // The clamp makes the cast lossless.
    x.clamp(c_int::MIN.into(), c_int::MAX.into()) as c_int
}
