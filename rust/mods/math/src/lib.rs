//! Rust port of `src/nvim/math.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/math.rs.h (cbindgen).

use core::ffi::{c_int, c_uint};
use nvim_sys::{FAIL, FP_INFINITE, FP_NAN, FP_NORMAL, FP_SUBNORMAL, FP_ZERO, OK};

/// Classify a double like `fpclassify()`, from its IEEE 754 bits.
///
/// Pure (C: `FUNC_ATTR_CONST`). Returns libc's `FP_*` values, taken from the C
/// headers through bindgen so they always match the platform.
#[unsafe(no_mangle)]
pub extern "C" fn xfpclassify(d: f64) -> c_int {
    let bits = d.to_bits();
    let exponent = (bits >> 52) & 0x7ff;
    let mantissa = bits & 0x000f_ffff_ffff_ffff;
    match (exponent, mantissa) {
        (0x000, 0) => FP_ZERO,
        (0x000, _) => FP_SUBNORMAL,
        (0x7ff, 0) => FP_INFINITE,
        (0x7ff, _) => FP_NAN,
        _ => FP_NORMAL,
    }
}

/// 1 if `d` is +/-infinity, else 0. Pure (C: `FUNC_ATTR_CONST`).
#[unsafe(no_mangle)]
pub extern "C" fn xisinf(d: f64) -> c_int {
    c_int::from(xfpclassify(d) == FP_INFINITE)
}

/// 1 if `d` is any NaN, else 0. Pure (C: `FUNC_ATTR_CONST`).
#[unsafe(no_mangle)]
pub extern "C" fn xisnan(d: f64) -> c_int {
    c_int::from(xfpclassify(d) == FP_NAN)
}

/// Count trailing zeroes at the end of bit field. Returns 64 for 0.
///
/// No C code calls this; it is kept because it is part of the original API and
/// the unit tests reach it through FFI.
#[unsafe(no_mangle)]
pub extern "C" fn xctz(x: u64) -> c_int {
    // trailing_zeros() is 64 for 0, which is the C special case. The value is at
    // most 64, so the cast is lossless.
    x.trailing_zeros() as c_int
}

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
