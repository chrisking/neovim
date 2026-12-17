//! Rust port of `src/nvim/math.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/math.rs.h (cbindgen).

use core::ffi::c_int;

/// Return something that fits into an int.
#[unsafe(no_mangle)]
pub extern "C" fn trim_to_int(x: i64) -> c_int {
    // The clamp makes the cast lossless.
    x.clamp(c_int::MIN.into(), c_int::MAX.into()) as c_int
}
