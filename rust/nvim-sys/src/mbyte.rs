//! Rust versions of the mbyte.h inlines and the UTF-8 decoding core of
//! mbyte.c, for Rust callers that must not pay an FFI hop per character
//! (plan Q7). The exported C functions (rust/mods/mbyte) are thin wrappers
//! around these, so C and Rust callers get the same results.
//!
//! All pointer functions follow the C contract: the bytes they read are
//! inside a NUL-terminated string (or inside the stated size), exactly as in
//! C. Like C, they do not reject overlong sequences (`C0 80` decodes to 0
//! with length 2), so they must not be replaced by `core::str` validation.

use crate::{CharInfo, StrCharInfo};
use core::ffi::{c_char, c_int};

/// `utf8len_tab`: byte length of a UTF-8 character from its first byte.
/// Bytes that are illegal as a first byte give 1, and so does NUL.
pub const UTF8LEN_TAB: [u8; 256] = {
    let mut t = [1u8; 256];
    let mut i = 0xC0;
    while i < 256 {
        t[i] = match i {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            0xF8..=0xFB => 5,
            0xFC..=0xFD => 6,
            _ => 1,
        };
        i += 1;
    }
    t
};

/// `utf8len_tab_zero`: like [`UTF8LEN_TAB`], but 0 for illegal lead bytes.
pub const UTF8LEN_TAB_ZERO: [u8; 256] = {
    let mut t = UTF8LEN_TAB;
    let mut i = 0x80;
    while i < 0xC0 {
        t[i] = 0;
        i += 1;
    }
    t[0xFE] = 0;
    t[0xFF] = 0;
    t
};

/// `MB_BYTE2LEN(b)`
#[inline(always)]
pub const fn byte2len(b: u8) -> c_int {
    UTF8LEN_TAB[b as usize] as c_int
}

/// `utf_is_trail_byte()`: 10xx.xxxx.
#[inline(always)]
pub const fn is_trail_byte(b: u8) -> bool {
    (b & 0xC0) == 0x80
}

/// `ascii2cells()`: cells of an ASCII byte, `dy_escape_width` for the
/// unprintable ones.
#[inline]
pub fn ascii2cells(b: c_int) -> c_int {
    if (b' ' as c_int..=b'~' as c_int).contains(&b) {
        1
    } else {
        // SAFETY: a plain int option global, written only on the main thread.
        unsafe { crate::dy_escape_width }
    }
}

/// `utf_ptr2CharInfo_impl()`: decode the multibyte sequence at `p` whose
/// length (from `utf8len_tab`) is `len` (0-6). ASCII (including NUL) and
/// illegal sequences give a negative value. The second byte is always read.
///
/// # Safety
/// `p` points to at least `max(len, 2)` readable bytes, or to a sequence that
/// is cut short by a byte that is not a trail byte (reading stops there).
#[inline]
pub unsafe fn ptr2char_impl(p: *const u8, len: usize) -> i32 {
    // Eight entries so that `len & 7` needs no bounds check; len is 0-6.
    const CORRECTIONS: [u32; 8] = [
        1 << 31,
        1 << 31,
        0u32.wrapping_sub(0x80 + (0xC0 << 6)),
        0u32.wrapping_sub(0x80 + (0x80 << 6) + (0xE0 << 12)),
        0u32.wrapping_sub(0x80 + (0x80 << 6) + (0x80 << 12) + (0xF0 << 18)),
        0u32.wrapping_sub(0x80 + (0x80 << 6) + (0x80 << 12) + (0x80 << 18) + (0xF8 << 24)),
        0u32.wrapping_sub(0x80 + (0x80 << 6) + (0x80 << 12) + (0x80 << 18) + (0x80 << 24)),
        0,
    ];
    debug_assert!(len <= 6);
    let corr = CORRECTIONS[len & 7];
    // SAFETY: caller contract: the first two bytes are readable.
    let b0 = unsafe { *p };
    // SAFETY: as above.
    let mut cur = unsafe { *p.wrapping_add(1) };
    let mut code_point = ((b0 as u32) << 6).wrapping_add(cur as u32);
    if !is_trail_byte(cur) {
        return -1;
    }
    let mut i = 2;
    while i < len {
        // SAFETY: byte i - 1 was a trail byte (not NUL) and i < len: inside
        // the sequence (caller contract).
        cur = unsafe { *p.wrapping_add(i) };
        code_point = (code_point << 6).wrapping_add(cur as u32);
        if !is_trail_byte(cur) {
            return -1;
        }
        i += 1;
    }
    code_point.wrapping_add(corr) as i32
}

/// `utf_ptr2CharInfo()`
///
/// # Safety
/// `p` points into a NUL-terminated string.
#[inline(always)]
pub unsafe fn ptr2char_info(p: *const c_char) -> CharInfo {
    // SAFETY: caller contract.
    let first = unsafe { *p.cast::<u8>() };
    if first < 0x80 {
        CharInfo {
            value: first as i32,
            len: 1,
        }
    } else {
        let mut len = byte2len(first);
        // SAFETY: a lead byte >= 0x80 is followed by at least the NUL.
        let code_point = unsafe { ptr2char_impl(p.cast(), len as usize) };
        if code_point < 0 {
            len = 1;
        }
        CharInfo {
            value: code_point,
            len,
        }
    }
}

/// `utf_ptr2StrCharInfo()`
///
/// # Safety
/// `p` points into a NUL-terminated string.
#[inline(always)]
pub unsafe fn ptr2str_char_info(p: *const c_char) -> StrCharInfo {
    // SAFETY: caller contract.
    let chr = unsafe { ptr2char_info(p) };
    StrCharInfo { ptr: p, chr }
}

/// `utf_ptr2CharInfo_len()`
///
/// # Safety
/// `p` points to `size` readable bytes (when `size > 0`).
#[inline(always)]
pub unsafe fn ptr2char_info_len(p: *const c_char, size: c_int) -> CharInfo {
    assert!(size >= 0);
    if size == 0 {
        return CharInfo { value: -1, len: 1 };
    }
    // SAFETY: size > 0.
    let first = unsafe { *p.cast::<u8>() };
    if first < 0x80 {
        CharInfo {
            value: first as i32,
            len: 1,
        }
    } else {
        let mut len = byte2len(first);
        if len > size {
            return CharInfo { value: -1, len: 1 };
        }
        // SAFETY: the len bytes are inside size. For a stray byte (table
        // length 1) the next byte is read too, exactly as in C.
        let code_point = unsafe { ptr2char_impl(p.cast(), len as usize) };
        if code_point < 0 {
            len = 1;
        }
        CharInfo {
            value: code_point,
            len,
        }
    }
}

/// `utf_ptr2StrCharInfo_len()`
///
/// # Safety
/// As [`ptr2char_info_len`].
#[inline(always)]
pub unsafe fn ptr2str_char_info_len(p: *const c_char, size: c_int) -> StrCharInfo {
    // SAFETY: caller contract.
    let chr = unsafe { ptr2char_info_len(p, size) };
    StrCharInfo { ptr: p, chr }
}

/// `utf_ptr2char()`: the code point at `p`, or the first byte for an illegal
/// sequence. Overlong sequences are not rejected.
///
/// # Safety
/// `p` points into a NUL-terminated string.
#[inline]
pub unsafe fn ptr2char(p: *const c_char) -> c_int {
    let p = p.cast::<u8>();
    // SAFETY: caller contract.
    let v0 = unsafe { *p } as u32;
    if v0 < 0x80 {
        return v0 as c_int;
    }
    let len = UTF8LEN_TAB[v0 as usize];
    if len < 2 {
        return v0 as c_int;
    }
    const fn s(sh: u32) -> u32 {
        0x80u32 << sh
    }
    // Each byte is read only after the previous one was a trail byte, so the
    // NUL stops the reads.
    // SAFETY: v0 is not NUL.
    let v1 = unsafe { *p.wrapping_add(1) } as u32;
    if !is_trail_byte(v1 as u8) {
        return v0 as c_int;
    }
    if len == 2 {
        return ((v0 << 6) + v1).wrapping_sub((0xC0 << 6) + s(0)) as c_int;
    }
    // SAFETY: v1 is a trail byte, not NUL.
    let v2 = unsafe { *p.wrapping_add(2) } as u32;
    if !is_trail_byte(v2 as u8) {
        return v0 as c_int;
    }
    if len == 3 {
        return ((v0 << 12) + (v1 << 6) + v2).wrapping_sub((0xE0 << 12) + s(6) + s(0)) as c_int;
    }
    // SAFETY: v2 is a trail byte, not NUL.
    let v3 = unsafe { *p.wrapping_add(3) } as u32;
    if !is_trail_byte(v3 as u8) {
        return v0 as c_int;
    }
    if len == 4 {
        return ((v0 << 18) + (v1 << 12) + (v2 << 6) + v3)
            .wrapping_sub((0xF0 << 18) + s(12) + s(6) + s(0)) as c_int;
    }
    // SAFETY: v3 is a trail byte, not NUL.
    let v4 = unsafe { *p.wrapping_add(4) } as u32;
    if !is_trail_byte(v4 as u8) {
        return v0 as c_int;
    }
    if len == 5 {
        return (v0 << 24)
            .wrapping_add((v1 << 18) + (v2 << 12) + (v3 << 6) + v4)
            .wrapping_sub((0xF8 << 24) + s(18) + s(12) + s(6) + s(0)) as c_int;
    }
    // SAFETY: v4 is a trail byte, not NUL.
    let v5 = unsafe { *p.wrapping_add(5) } as u32;
    if !is_trail_byte(v5 as u8) {
        return v0 as c_int;
    }
    // len == 6
    (v0 << 30)
        .wrapping_add((v1 << 24) + (v2 << 18) + (v3 << 12) + (v4 << 6) + v5)
        .wrapping_sub(s(24) + s(18) + s(12) + s(6) + s(0)) as c_int
}

/// `utf_ptr2len()`: length of the code point at `p`, 0 for NUL, 1 for an
/// illegal sequence.
///
/// # Safety
/// `p` points into a NUL-terminated string.
#[inline]
pub unsafe fn ptr2len(p: *const c_char) -> c_int {
    let p = p.cast::<u8>();
    // SAFETY: caller contract.
    let b0 = unsafe { *p };
    if b0 == 0 {
        return 0;
    }
    let len = byte2len(b0);
    let mut i = 1;
    while i < len {
        // SAFETY: bytes 1..i were trail bytes (not NUL).
        if !is_trail_byte(unsafe { *p.wrapping_add(i as usize) }) {
            return 1;
        }
        i += 1;
    }
    len
}

/// `utf_ptr2len_len()`: like [`ptr2len`] for `p[size]`; returns 1 for "",
/// and a number > `size` for an incomplete sequence.
///
/// # Safety
/// `p` points to at least one readable byte and `min(size, len)` bytes.
#[inline]
pub unsafe fn ptr2len_len(p: *const c_char, size: c_int) -> c_int {
    let p = p.cast::<u8>();
    // SAFETY: caller contract.
    let len = byte2len(unsafe { *p });
    if len == 1 {
        return 1;
    }
    let m = if len > size { size } else { len };
    let mut i = 1;
    while i < m {
        // SAFETY: i < m <= size.
        if !is_trail_byte(unsafe { *p.wrapping_add(i as usize) }) {
            return 1;
        }
        i += 1;
    }
    len
}

/// `utf_char2len()`
#[inline]
pub const fn char2len(c: c_int) -> c_int {
    if c < 0x80 {
        1
    } else if c < 0x800 {
        2
    } else if c < 0x10000 {
        3
    } else if c < 0x200000 {
        4
    } else if c < 0x4000000 {
        5
    } else {
        6
    }
}

/// `utf_char2bytes()`: encode `c` into `buf` (no NUL); returns 1-6.
#[inline]
pub fn char2bytes(c: c_int, buf: &mut [u8; 6]) -> c_int {
    let u = c as u32;
    if c < 0x80 {
        buf[0] = c as u8;
        1
    } else if c < 0x800 {
        buf[0] = (0xC0 + (u >> 6)) as u8;
        buf[1] = (0x80 + (u & 0x3F)) as u8;
        2
    } else if c < 0x10000 {
        buf[0] = (0xE0 + (u >> 12)) as u8;
        buf[1] = (0x80 + ((u >> 6) & 0x3F)) as u8;
        buf[2] = (0x80 + (u & 0x3F)) as u8;
        3
    } else if c < 0x200000 {
        buf[0] = (0xF0 + (u >> 18)) as u8;
        buf[1] = (0x80 + ((u >> 12) & 0x3F)) as u8;
        buf[2] = (0x80 + ((u >> 6) & 0x3F)) as u8;
        buf[3] = (0x80 + (u & 0x3F)) as u8;
        4
    } else if c < 0x4000000 {
        buf[0] = (0xF8 + (u >> 24)) as u8;
        buf[1] = (0x80 + ((u >> 18) & 0x3F)) as u8;
        buf[2] = (0x80 + ((u >> 12) & 0x3F)) as u8;
        buf[3] = (0x80 + ((u >> 6) & 0x3F)) as u8;
        buf[4] = (0x80 + (u & 0x3F)) as u8;
        5
    } else {
        buf[0] = (0xFCu32.wrapping_add(u >> 30)) as u8;
        buf[1] = (0x80 + ((u >> 24) & 0x3F)) as u8;
        buf[2] = (0x80 + ((u >> 18) & 0x3F)) as u8;
        buf[3] = (0x80 + ((u >> 12) & 0x3F)) as u8;
        buf[4] = (0x80 + ((u >> 6) & 0x3F)) as u8;
        buf[5] = (0x80 + (u & 0x3F)) as u8;
        6
    }
}

// utf8proc_property_t is opaque to bindgen (its bitfields would need
// bindgen's bitfield helpers). Its layout, for the fields mbyte reads: the
// int16 `category` at offset 0, nine 16-bit fields up to
// `titlecase_seqindex` at offset 16, then one 32-bit bitfield unit at offset
// 18 (SysV x86-64 ABI, little endian): comb_index:10, comb_length:5,
// comb_issecond:1, bidi_mirrored:1, comp_exclusion:1, ignorable:1,
// control_boundary:1, charwidth:2, ambiguous_width:1, pad:1, boundclass:6,
// indic_conjunct_break:2. So byte 20 holds charwidth (bits 4-5) and
// ambiguous_width (bit 6), byte 21 boundclass (bits 0-5) and
// indic_conjunct_break (bits 6-7). The C compiler checks size and offset.
const _: () = {
    use crate::nvim_mbyte_offsets as o;
    assert!(o::NVIM_UTF8PROC_PROP_SIZE == 24);
    assert!(o::NVIM_UTF8PROC_PROP_TITLECASE_OFFSET == 16);
    assert!(core::mem::size_of::<crate::utf8proc_property_t>() == 24);
};

/// The word that holds bytes 20-23 of a utf8proc property.
#[inline(always)]
fn prop_word5(p: &crate::utf8proc_property_t) -> u32 {
    p.0[5]
}

/// `prop->category`
#[inline]
pub fn prop_category(p: &crate::utf8proc_property_t) -> i16 {
    p.0[0] as u16 as i16
}

/// `prop->charwidth`
#[inline]
pub fn prop_charwidth(p: &crate::utf8proc_property_t) -> u32 {
    (prop_word5(p) >> 4) & 0x3
}

/// `prop->ambiguous_width`
#[inline]
pub fn prop_ambiguous_width(p: &crate::utf8proc_property_t) -> bool {
    (prop_word5(p) >> 6) & 0x1 != 0
}

/// `prop->boundclass`
#[inline]
pub fn prop_boundclass(p: &crate::utf8proc_property_t) -> u32 {
    (prop_word5(p) >> 8) & 0x3F
}

/// `prop->indic_conjunct_break`
#[inline]
pub fn prop_indic_conjunct_break(p: &crate::utf8proc_property_t) -> u32 {
    (prop_word5(p) >> 14) & 0x3
}
