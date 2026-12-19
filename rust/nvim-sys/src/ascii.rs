//! The `static inline` helpers of ascii_defs.h and the ASCII macros of
//! macros_defs.h, re-implemented for Rust (wave 3 plan Q7): bindgen cannot
//! import them, and an FFI call per character would be needless overhead.
//!
//! They take `c_int` like the C ones. A C `char` argument is sign-extended
//! (`c_int::from(*p)`), so bytes >= 0x80 are negative and match nothing, as
//! in C.

use core::ffi::c_int;

/// `ascii_iswhite`: space or tab.
#[inline(always)]
pub const fn ascii_iswhite(c: c_int) -> bool {
    c == b' ' as c_int || c == b'\t' as c_int
}

/// `ascii_iswhite_or_nul`: space, tab or NUL.
#[inline(always)]
pub const fn ascii_iswhite_or_nul(c: c_int) -> bool {
    ascii_iswhite(c) || c == 0
}

/// `ascii_iswhite_nl_or_nul`: space, tab, newline or NUL.
#[inline(always)]
pub const fn ascii_iswhite_nl_or_nul(c: c_int) -> bool {
    ascii_iswhite(c) || c == b'\n' as c_int || c == 0
}

/// `ascii_isdigit`: 0-9.
#[inline(always)]
pub const fn ascii_isdigit(c: c_int) -> bool {
    c >= b'0' as c_int && c <= b'9' as c_int
}

/// `ascii_isxdigit`: 0-9, a-f, A-F.
#[inline(always)]
pub const fn ascii_isxdigit(c: c_int) -> bool {
    (c >= b'0' as c_int && c <= b'9' as c_int)
        || (c >= b'a' as c_int && c <= b'f' as c_int)
        || (c >= b'A' as c_int && c <= b'F' as c_int)
}

/// `ascii_isident`: alphanumeric or underscore.
#[inline(always)]
pub const fn ascii_isident(c: c_int) -> bool {
    ascii_isalnum(c) || c == b'_' as c_int
}

/// `ascii_isbdigit`: 0 or 1.
#[inline(always)]
pub const fn ascii_isbdigit(c: c_int) -> bool {
    c == b'0' as c_int || c == b'1' as c_int
}

/// `ascii_isodigit`: 0-7.
#[inline(always)]
pub const fn ascii_isodigit(c: c_int) -> bool {
    c >= b'0' as c_int && c <= b'7' as c_int
}

/// `ascii_isspace`: \t, \n, \v, \f, \r or space.
#[inline(always)]
pub const fn ascii_isspace(c: c_int) -> bool {
    (c >= 9 && c <= 13) || c == b' ' as c_int
}

/// `ASCII_ISLOWER` (macros_defs.h): compares `(unsigned)c`.
#[inline(always)]
pub const fn ascii_islower(c: c_int) -> bool {
    (c as u32) >= b'a' as u32 && (c as u32) <= b'z' as u32
}

/// `ASCII_ISUPPER` (macros_defs.h): compares `(unsigned)c`.
#[inline(always)]
pub const fn ascii_isupper(c: c_int) -> bool {
    (c as u32) >= b'A' as u32 && (c as u32) <= b'Z' as u32
}

/// `ASCII_ISALPHA` (macros_defs.h).
#[inline(always)]
pub const fn ascii_isalpha(c: c_int) -> bool {
    ascii_isupper(c) || ascii_islower(c)
}

/// `ASCII_ISALNUM` (macros_defs.h).
#[inline(always)]
pub const fn ascii_isalnum(c: c_int) -> bool {
    ascii_isalpha(c) || ascii_isdigit(c)
}
