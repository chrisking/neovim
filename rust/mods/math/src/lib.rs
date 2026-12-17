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

// Extra checks at the Rust level. The oracle is test/unit/math_spec.lua (it calls
// these through the real C ABI); these pin the same edges without a C build.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify() {
        assert_eq!(xfpclassify(0.0), FP_ZERO);
        assert_eq!(xfpclassify(-0.0), FP_ZERO);
        assert_eq!(xfpclassify(f64::from_bits(1)), FP_SUBNORMAL);
        assert_eq!(xfpclassify(f64::MIN_POSITIVE), FP_NORMAL);
        assert_eq!(xfpclassify(f64::MAX), FP_NORMAL);
        assert_eq!(xfpclassify(f64::NEG_INFINITY), FP_INFINITE);
        assert_eq!(xfpclassify(f64::from_bits(0x7ff0_0000_0000_0001)), FP_NAN);
        assert_eq!((xisinf(f64::INFINITY), xisinf(f64::NAN)), (1, 0));
        assert_eq!((xisnan(f64::NAN), xisnan(f64::INFINITY)), (1, 0));
    }

    #[test]
    fn bits() {
        assert_eq!(xctz(0), 64);
        assert_eq!(xctz(1 << 63), 63);
        assert_eq!(xpopcount(u64::MAX), 64);
        assert_eq!(xpopcount(0), 0);
    }

    #[test]
    fn append_digit() {
        let mut v: c_int = 214_748_364;
        // SAFETY: `v` is a live local int.
        assert_eq!(unsafe { vim_append_digit_int(&raw mut v, 7) }, OK);
        assert_eq!(v, c_int::MAX);
        // SAFETY: as above.
        assert_eq!(unsafe { vim_append_digit_int(&raw mut v, 0) }, FAIL);
        assert_eq!(v, c_int::MAX);
    }

    #[test]
    fn trim() {
        assert_eq!(trim_to_int(i64::MAX), c_int::MAX);
        assert_eq!(trim_to_int(i64::MIN), c_int::MIN);
        assert_eq!(trim_to_int(-5), -5);
    }
}
