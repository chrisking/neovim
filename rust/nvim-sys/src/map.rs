//! The map_defs.h `static inline` helpers and macros, for Rust (plan wave 3, Q7).
//!
//! C callers keep using the header versions; these are the same code, bit for bit.

use crate::String;

/// `MH_TOMBSTONE`: a deleted bucket, and the "not found" index.
pub const MH_TOMBSTONE: u32 = u32::MAX;

/// map_defs.h `hash_String`: `h * 31 + byte` over `s.size` bytes (wrapping).
///
/// # Safety
/// `s.data` must be readable for `s.size` bytes (it may be NULL when `s.size == 0`).
#[inline]
pub unsafe fn hash_string(s: String) -> u32 {
    let mut h: u32 = 0;
    for i in 0..s.size {
        // SAFETY: i < s.size, and the caller guarantees s.size readable bytes.
        let b = unsafe { *s.data.wrapping_add(i) } as u8;
        h = (h << 5).wrapping_sub(h).wrapping_add(u32::from(b));
    }
    h
}

/// map_defs.h `equal_String`: same size, and (if non-empty) the same bytes.
///
/// # Safety
/// Both strings must be readable for their `size` bytes.
#[inline]
pub unsafe fn equal_string(a: String, b: String) -> bool {
    if a.size != b.size {
        return false;
    }
    if a.size == 0 {
        return true;
    }
    // SAFETY: both are readable for a.size (== b.size) > 0 bytes, so neither
    // pointer is NULL.
    let x = unsafe { core::slice::from_raw_parts(a.data.cast::<u8>(), a.size) };
    // SAFETY: as above.
    let y = unsafe { core::slice::from_raw_parts(b.data.cast::<u8>(), b.size) };
    x == y
}
