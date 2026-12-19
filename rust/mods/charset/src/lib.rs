//! Rust port of `src/nvim/charset.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/charset.rs.h (cbindgen).
//!
//! Character classes ('iskeyword', 'isident', 'isfname' chartabs), printable
//! translation (`transchar*`, `transstr*`), case folding, the `skip*` scanners,
//! `getdigits*` and `vim_str2nr`.
//!
//! A chartab is 256 bits (`[u64; 4]`). The per-buffer one is `b_chartab` in
//! `buf_T`, which stays opaque to Rust: it and `b_p_isk`/`b_p_lisp` are
//! reached through their C offsets (nvim-sys wrapper.h). The 'isfname' and
//! 'isident' chartabs and `transchar`'s return buffer are `static mut` at a
//! fixed address (plan Q8), main thread only.
//!
//! These functions are hot (`vim_iswordc*`, `vim_isIDc`, `skipwhite`,
//! `transstr*`): the ASCII helpers are `#[inline]` Rust (nvim-sys `ascii`,
//! plan Q7), and the scanners walk raw pointers as C does, with no bounds
//! checks. The C `assert()`s are `assert!` (plan Q6). `getdigits_int`
//! (strict) still asserts on out-of-range numbers: its callers in usercmd.c and
//! optionstr.c reject those first (#28, foundry/DIVERGENCE.md).
//!
//! `rem_backslash`'s `BACKSLASH_IN_FILENAME` branch is Windows only and stays
//! in charset.c behind `#ifndef __linux__` with the rest of the C (plan Q15).

use core::ffi::{CStr, c_char, c_int, c_long, c_void};
use core::ptr::{self, null_mut};
use nvim_sys::ascii::{
    ascii_isalnum, ascii_isbdigit, ascii_isdigit, ascii_isodigit, ascii_iswhite, ascii_isxdigit,
};
use nvim_sys::{
    __errno_location, OptDyFlags, StringBuilder, abort, buf_T, curbuf, dy_escape_width, dy_flags,
    ga_grow, ga_init, garray_T, get_cursor_line_ptr, get_fileformat, intmax_t, mb_islower,
    mb_isupper, mb_ptr2char_adv, mb_tolower, nvim_charset_offsets, p_isf, p_isi, path_has_wildcard,
    skip_to_option_part, strtoimax, utf_char2bytes, utf_char2cells, utf_char2len, utf_class_tab,
    utf_printable, utf_ptr2char, utf_ptr2len, utf8len_tab, utfc_ptr2len, uvarnumber_T, varnumber_T,
    xmalloc, xrealloc, xstrchrnul,
};

/// `ssize_t` (cbindgen renames it, rust/cbindgen.toml).
type SsizeT = isize;

const OK: c_int = nvim_sys::OK as c_int;
const FAIL: c_int = nvim_sys::FAIL as c_int;
const NUL: c_char = 0;
const TAB: c_int = 9;
const NL: c_int = 10;
const CAR: c_int = 13;
const CTRL_V: c_char = 22;
const EOL_MAC: c_int = nvim_sys::EOL_MAC as c_int;
const ERANGE: c_int = nvim_sys::ERANGE as c_int;
/// keycodes.h K_SPECIAL, KS_SPECIAL, KS_ZERO
const K_SPECIAL: c_int = 0x80;
const KS_SPECIAL: c_int = 254;
const KS_ZERO: c_int = 255;

const UVARNUMBER_MAX: uvarnumber_T = uvarnumber_T::MAX;
const VARNUMBER_MAX: varnumber_T = varnumber_T::MAX;
const VARNUMBER_MIN: varnumber_T = varnumber_T::MIN;

// Flags for vim_str2nr() (ChStr2NrFlags in charset.h).
const STR2NR_BIN: c_int = 1 << 0;
const STR2NR_OCT: c_int = 1 << 1;
const STR2NR_HEX: c_int = 1 << 2;
const STR2NR_OOCT: c_int = 1 << 3;
const STR2NR_QUOTE: c_int = 1 << 4;
const STR2NR_FORCE: c_int = 1 << 7;

/// chartab for 'isfname'. Main thread only (plan Q8).
static mut ISF_CHARTAB: [u64; 4] = [0; 4];
/// chartab for 'isident'. Main thread only (plan Q8).
static mut ISI_CHARTAB: [u64; 4] = [0; 4];

/// `transchar`'s static return buffer (plan Q8). Does NOT work for multi-byte
/// characters, c must be <= 255.
static mut TRANSCHAR_CHARBUF: [u8; 11] = [0; 11];

// ---------------------------------------------------------------------------
// Small helpers (C macros and header inlines).

/// `SET_CHARTAB`
///
/// # Safety
/// `chartab` points to 4 `u64`s; `c` is 0..=255.
#[inline(always)]
unsafe fn set_chartab(chartab: *mut u64, c: c_int) {
    // SAFETY: caller contract: (c >> 6) is 0..=3.
    unsafe { *chartab.wrapping_add((c as u32 >> 6) as usize) |= 1u64 << (c & 0x3f) };
}

/// `RESET_CHARTAB`
///
/// # Safety
/// `chartab` points to 4 `u64`s; `c` is 0..=255.
#[inline(always)]
unsafe fn reset_chartab(chartab: *mut u64, c: c_int) {
    // SAFETY: caller contract: (c >> 6) is 0..=3.
    unsafe { *chartab.wrapping_add((c as u32 >> 6) as usize) &= !(1u64 << (c & 0x3f)) };
}

/// `GET_CHARTAB`
///
/// # Safety
/// `chartab` points to 4 `u64`s; `c` is 0..=255.
#[inline(always)]
unsafe fn get_chartab(chartab: *const u64, c: c_int) -> bool {
    // SAFETY: caller contract: (c >> 6) is 0..=3.
    unsafe { *chartab.wrapping_add((c as u32 >> 6) as usize) & (1u64 << (c & 0x3f)) != 0 }
}

/// `*p` with C's `int` conversion of a (signed) `char`.
///
/// # Safety
/// `p` is readable.
#[inline(always)]
unsafe fn at(p: *const c_char) -> c_int {
    // SAFETY: caller contract.
    c_int::from(unsafe { *p })
}

/// A field of the opaque `buf_T` at its C offset.
#[inline(always)]
fn buf_field<T>(buf: *const buf_T, off: u32) -> *mut T {
    buf.cast::<u8>()
        .wrapping_add(off as usize)
        .cast_mut()
        .cast::<T>()
}

/// `buf->b_chartab`
#[inline(always)]
fn b_chartab(buf: *const buf_T) -> *mut u64 {
    buf_field(buf, nvim_charset_offsets::NVIM_BUF_B_CHARTAB_OFFSET)
}

/// `strlen`
///
/// # Safety
/// `p` is a NUL-terminated string.
#[inline]
unsafe fn strlen(p: *const c_char) -> usize {
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(p) }.count_bytes()
}

/// `STRMOVE(d, s)`: `memmove(d, s, strlen(s) + 1)`
///
/// # Safety
/// `s` is a NUL-terminated string; `d` has room for it.
unsafe fn strmove(d: *mut c_char, s: *const c_char) {
    // SAFETY: caller contract.
    let n = unsafe { strlen(s) } + 1;
    // SAFETY: caller contract; memmove semantics (may overlap).
    unsafe { ptr::copy(s, d, n) };
}

/// mbyte.h `ascii2cells`
#[inline(always)]
fn ascii2cells(b: c_int) -> c_int {
    if b >= b' ' as c_int && b <= b'~' as c_int {
        1
    } else {
        // SAFETY: plain read of a C global, main thread only.
        unsafe { dy_escape_width }
    }
}

/// mbyte.h `MB_BYTE2LEN`
#[inline(always)]
fn mb_byte2len(b: u8) -> c_int {
    // SAFETY: utf8len_tab is an immutable 256-entry C table.
    c_int::from(unsafe { utf8len_tab[b as usize] })
}

/// Convert the lower 4 bits of byte "c" to its hex character
///
/// Lower case letters are used to avoid the confusion of <F1> being 0xf1 or
/// function key 1.
#[inline(always)]
fn nr2hex(n: u32) -> u8 {
    if (n & 0xf) <= 9 {
        (n & 0xf) as u8 + b'0'
    } else {
        (n & 0xf) as u8 - 10 + b'a'
    }
}

// ---------------------------------------------------------------------------
// Chartabs

/// Set up `buf->b_chartab` from 'iskeyword' (and 'lisp').
///
/// # Safety
/// `buf` is a valid buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn buf_init_isk_chartab(buf: *mut buf_T) -> c_int {
    let chartab = b_chartab(buf);
    // SAFETY: b_chartab is a uint64_t[4] inside the valid buffer.
    let save_chartab = unsafe { chartab.cast::<[u64; 4]>().read() };
    // SAFETY: as above.
    unsafe { chartab.cast::<[u64; 4]>().write([0; 4]) };
    // SAFETY: b_p_lisp is an int field of the valid buffer.
    if unsafe { *buf_field::<c_int>(buf, nvim_charset_offsets::NVIM_BUF_B_P_LISP_OFFSET) } != 0 {
        // don't ask
        // SAFETY: chartab is 4 u64s; '-' < 256.
        unsafe { set_chartab(chartab, b'-' as c_int) };
    }
    let isk_field = buf_field::<*mut c_char>(buf, nvim_charset_offsets::NVIM_BUF_B_P_ISK_OFFSET);
    // SAFETY: b_p_isk is a char * field of the valid buffer.
    let isk = unsafe { *isk_field };
    // SAFETY: 'iskeyword' is a NUL-terminated option string; chartab as above.
    if unsafe { parse_isopt(isk, chartab) } == FAIL {
        // SAFETY: as above.
        unsafe { chartab.cast::<[u64; 4]>().write(save_chartab) };
        return FAIL;
    }
    OK
}

/// Set up the 'isfname' chartab.
///
/// # Safety
/// Main thread only; `p_isf` is a valid option string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn init_isf_chartab() -> c_int {
    let tab = &raw mut ISF_CHARTAB;
    // SAFETY: main thread only (plan Q8); no reference is held.
    let save_chartab = unsafe { *tab };
    // there is no need to worry
    // SAFETY: as above.
    unsafe { *tab = [0, 0, 0xFFFF_FFFF_0000_0000, 0xFFFF_FFFF_FFFF_FFFF] };
    // SAFETY: plain read of a C global.
    let isf = unsafe { p_isf };
    // SAFETY: 'isfname' is a NUL-terminated option string; tab is 4 u64s.
    if unsafe { parse_isopt(isf, tab.cast::<u64>()) } == FAIL {
        // SAFETY: as above.
        unsafe { *tab = save_chartab };
        return FAIL;
    }
    OK
}

/// Set up the 'isident' chartab.
///
/// # Safety
/// Main thread only; `p_isi` is a valid option string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn init_isi_chartab() -> c_int {
    let tab = &raw mut ISI_CHARTAB;
    // SAFETY: main thread only (plan Q8); no reference is held.
    let save_chartab = unsafe { *tab };
    // SAFETY: as above.
    unsafe { *tab = [0; 4] };
    // SAFETY: plain read of a C global.
    let isi = unsafe { p_isi };
    // SAFETY: 'isident' is a NUL-terminated option string; tab is 4 u64s.
    if unsafe { parse_isopt(isi, tab.cast::<u64>()) } == FAIL {
        // SAFETY: as above.
        unsafe { *tab = save_chartab };
        return FAIL;
    }
    OK
}

/// Checks the format for the option settings 'iskeyword', 'isident', 'isfname'
/// Returns FAIL if has an error, OK otherwise.
///
/// # Safety
/// `var` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_isopt(var: *mut c_char) -> c_int {
    // SAFETY: caller contract; a NULL chartab only checks.
    unsafe { parse_isopt(var, null_mut()) }
}

/// Parses the 'isident', 'iskeyword', 'isfname' options.
///
/// @param chartab  if NULL only check if option string is valid
///
/// # Safety
/// `var` is a NUL-terminated string; `chartab` is NULL or 4 `u64`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn parse_isopt(var: *const c_char, chartab: *mut u64) -> c_int {
    let mut p = var;

    // Each option is a list of characters, character numbers or ranges,
    // separated by commas, e.g.: "200-210,x,#-178,-"
    // Below, p stays inside the NUL-terminated string: it only moves past a
    // byte that was checked to be non-NUL, or by the parsers, which stop at NUL.
    // SAFETY: see above.
    while unsafe { *p } != NUL {
        let mut tilde = false;
        let mut do_isalpha = false;

        // SAFETY: see above; p[1] is read only after *p != NUL.
        if unsafe { *p } == b'^' as c_char && unsafe { *p.wrapping_add(1) } != NUL {
            tilde = true;
            p = p.wrapping_add(1);
        }

        let mut c: c_int;
        // SAFETY: see above.
        if ascii_isdigit(unsafe { at(p) }) {
            // SAFETY: p is a valid string pointer; getdigits only advances it.
            c = unsafe { getdigits_int((&raw mut p).cast::<*mut c_char>(), false, 0) };
        } else {
            // SAFETY: as above.
            c = unsafe { mb_ptr2char_adv(&raw mut p) };
        }
        let mut c2: c_int = -1;

        // SAFETY: see above.
        if unsafe { *p } == b'-' as c_char && unsafe { *p.wrapping_add(1) } != NUL {
            p = p.wrapping_add(1);

            // SAFETY: see above.
            if ascii_isdigit(unsafe { at(p) }) {
                // SAFETY: as above.
                c2 = unsafe { getdigits_int((&raw mut p).cast::<*mut c_char>(), false, 0) };
            } else {
                // SAFETY: as above.
                c2 = unsafe { mb_ptr2char_adv(&raw mut p) };
            }
        }

        // SAFETY: see above.
        let cur = unsafe { *p };
        if c <= 0
            || c >= 256
            || (c2 < c && c2 != -1)
            || c2 >= 256
            || !(cur == NUL || cur == b',' as c_char)
        {
            return FAIL;
        }

        let trail_comma = cur == b',' as c_char;
        // SAFETY: p is inside the string.
        p = unsafe { skip_to_option_part(p) };
        // SAFETY: see above.
        if trail_comma && unsafe { *p } == NUL {
            // Trailing comma is not allowed.
            return FAIL;
        }

        if chartab.is_null() {
            // only check!
            continue;
        }

        if c2 == -1 {
            // not a range
            // A single '@' (not "@-@"):
            // Decide on letters being ID/printable/keyword chars with
            // standard function isalpha(). This takes care of locale for
            // single-byte characters).
            if c == b'@' as c_int {
                do_isalpha = true;
                c = 1;
                c2 = 255;
            } else {
                c2 = c;
            }
        }

        while c <= c2 {
            // Use the MB_ functions here, because isalpha() doesn't
            // work properly when 'encoding' is "latin1" and the locale is
            // "C".
            // SAFETY: plain C predicates on a character value.
            if !do_isalpha || unsafe { mb_islower(c) } || unsafe { mb_isupper(c) } {
                if tilde {
                    // SAFETY: chartab is 4 u64s; 1 <= c <= 255.
                    unsafe { reset_chartab(chartab, c) };
                } else {
                    // SAFETY: as above.
                    unsafe { set_chartab(chartab, c) };
                }
            }
            c += 1;
        }
    }

    OK
}

// ---------------------------------------------------------------------------
// Translation to printable characters

/// Translate any special characters in buf[bufsize] in-place.
///
/// The result is a string with only printable characters, but if there is not
/// enough room, not all characters will be translated.
///
/// # Safety
/// `buf` is a NUL-terminated string in a buffer of `bufsize` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trans_characters(buf: *mut c_char, bufsize: c_int) {
    let mut buf = buf;
    // SAFETY: caller contract.
    let mut len = unsafe { strlen(buf) } as c_int; // length of string needing translation
    let mut room = bufsize - len; // room in buffer after string

    // SAFETY: buf stays inside the string (it advances by character lengths).
    while unsafe { *buf } != 0 {
        // Assume a multi-byte character doesn't need translation.
        // SAFETY: buf points into the string.
        let mut trs_len = unsafe { utfc_ptr2len(buf) }; // length of trs[]
        if trs_len > 1 {
            len -= trs_len;
        } else {
            // SAFETY: buf points into the string.
            let trs = transchar_byte(c_int::from(unsafe { *buf } as u8));
            // SAFETY: transchar_byte returns its NUL-terminated static buffer.
            trs_len = unsafe { strlen(trs) } as c_int;

            if trs_len > 1 {
                room -= trs_len - 1;
                if room <= 0 {
                    return;
                }
                // SAFETY: room > 0 means the buffer holds the shifted tail
                // (len bytes incl. the NUL); memmove semantics.
                unsafe {
                    ptr::copy(
                        buf.wrapping_add(1),
                        buf.wrapping_add(trs_len as usize),
                        len as usize,
                    )
                };
            }
            // SAFETY: trs is the static buffer, buf has room for trs_len bytes.
            unsafe { ptr::copy(trs, buf, trs_len as usize) };
            len -= 1;
        }
        buf = buf.wrapping_add(trs_len as usize);
    }
}

/// Find length of a string capable of holding s with all specials replaced
///
/// Assumes replacing special characters with printable ones just like
/// strtrans() does.
///
/// @return number of bytes needed to hold a translation of `s`, NUL byte not
///         included.
///
/// # Safety
/// `s` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn transstr_len(s: *const c_char, untab: bool) -> usize {
    let mut p = s;
    let mut len: usize = 0;

    // SAFETY: p advances through the string by character lengths, which stop
    // at its NUL.
    while unsafe { *p } != NUL {
        // SAFETY: p points into the string.
        let l = unsafe { utfc_ptr2len(p) } as usize;
        if l > 1 {
            // SAFETY: as above.
            if vim_isprintc(unsafe { utf_ptr2char(p) }) {
                len += l;
            } else {
                let mut off = 0;
                while off < l {
                    // SAFETY: off < l stays inside the character.
                    let c = unsafe { utf_ptr2char(p.wrapping_add(off)) };
                    let mut hexbuf = [0 as c_char; 9];
                    // SAFETY: hexbuf holds the 9 bytes transchar_hex may write.
                    len += unsafe { transchar_hex(hexbuf.as_mut_ptr(), c) };
                    // SAFETY: as above.
                    off += unsafe { utf_ptr2len(p.wrapping_add(off)) } as usize;
                }
            }
            p = p.wrapping_add(l);
        // SAFETY: p points into the string.
        } else if unsafe { at(p) } == TAB && !untab {
            len += 1;
            p = p.wrapping_add(1);
        } else {
            // Illegal byte sequence may occupy up to 4 characters.
            // SAFETY: p points into the string.
            let c = unsafe { *p } as u8;
            p = p.wrapping_add(1);
            len += if c < 0x80 {
                ascii2cells(c_int::from(c)) as usize
            } else {
                4
            };
        }
    }
    len
}

/// Replace special characters with printable ones
///
/// @param[in]  s  String to replace characters from.
/// @param[out]  buf  Buffer to which result should be saved.
/// @param[in]  len  Buffer length. Resulting string may not occupy more then
///                  len - 1 bytes (one for trailing NUL byte).
/// @param[in]  untab  remove tab characters
///
/// @return length of the resulting string, without the NUL byte.
///
/// # Safety
/// `s` is a NUL-terminated string (or has `slen` bytes); `buf` has `buflen`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn transstr_buf(
    s: *const c_char,
    slen: SsizeT,
    buf: *mut c_char,
    buflen: usize,
    untab: bool,
) -> usize {
    debug_assert!(!s.is_null() && !buf.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = s;
    let mut buf_p = buf;
    let buf_e = buf_p.wrapping_add(buflen).wrapping_sub(1);

    // p stays inside the string, as in transstr_len.
    while (slen < 0 || (p as isize - s as isize) < slen)
        // SAFETY: see above.
        && unsafe { *p } != NUL
        && buf_p < buf_e
    {
        // SAFETY: p points into the string.
        let l = unsafe { utfc_ptr2len(p) } as usize;
        if l > 1 {
            if buf_p.wrapping_add(l) > buf_e {
                break; // Exceeded `buf` size.
            }

            // SAFETY: as above.
            if vim_isprintc(unsafe { utf_ptr2char(p) }) {
                // SAFETY: buf_p + l <= buf_e is inside buf; memmove semantics.
                unsafe { ptr::copy(p, buf_p, l) };
                buf_p = buf_p.wrapping_add(l);
            } else {
                let mut off = 0;
                while off < l {
                    // SAFETY: off < l stays inside the character.
                    let c = unsafe { utf_ptr2char(p.wrapping_add(off)) };
                    let mut hexbuf = [0 as c_char; 9]; // <up to 6 bytes>NUL
                    // SAFETY: hexbuf holds the 9 bytes transchar_hex may write.
                    let hexlen = unsafe { transchar_hex(hexbuf.as_mut_ptr(), c) };
                    if buf_p.wrapping_add(hexlen) > buf_e {
                        break;
                    }
                    // SAFETY: buf_p + hexlen <= buf_e is inside buf.
                    unsafe { ptr::copy_nonoverlapping(hexbuf.as_ptr(), buf_p, hexlen) };
                    buf_p = buf_p.wrapping_add(hexlen);
                    // SAFETY: as above.
                    off += unsafe { utf_ptr2len(p.wrapping_add(off)) } as usize;
                }
            }
            p = p.wrapping_add(l);
        // SAFETY: p points into the string.
        } else if unsafe { at(p) } == TAB && !untab {
            // SAFETY: p points into the string.
            let ch = unsafe { *p };
            // SAFETY: buf_p < buf_e is inside buf.
            unsafe { *buf_p = ch };
            buf_p = buf_p.wrapping_add(1);
            p = p.wrapping_add(1);
        } else {
            // SAFETY: p points into the string.
            let tb = transchar_byte(c_int::from(unsafe { *p } as u8));
            p = p.wrapping_add(1);
            // SAFETY: tb is the NUL-terminated static buffer.
            let tb_len = unsafe { strlen(tb) };
            if buf_p.wrapping_add(tb_len) > buf_e {
                break; // Exceeded `buf` size.
            }
            // SAFETY: buf_p + tb_len <= buf_e is inside buf.
            unsafe { ptr::copy(tb, buf_p, tb_len) };
            buf_p = buf_p.wrapping_add(tb_len);
        }
    }
    // SAFETY: buf_p <= buf_e is inside buf (callers pass buflen >= 1, as in C).
    unsafe { *buf_p = NUL };
    assert!(buf_p <= buf_e);
    buf_p as usize - buf as usize
}

/// Copy string and replace special characters with printable characters
///
/// Works like `strtrans()` does, used for that and in some other places.
///
/// @return [allocated] translated string
///
/// # Safety
/// `s` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn transstr(s: *const c_char, untab: bool) -> *mut c_char {
    // Compute the length of the result, taking account of unprintable
    // multi-byte characters.
    // SAFETY: caller contract.
    let len = unsafe { transstr_len(s, untab) } + 1;
    // SAFETY: xmalloc never returns NULL.
    let buf = unsafe { xmalloc(len) }.cast::<c_char>();
    // SAFETY: buf holds len bytes, enough for the translation.
    unsafe { transstr_buf(s, -1, buf, len, untab) };
    buf
}

/// Append the translation of `s` to `str` (not counting the NUL).
///
/// # Safety
/// `str` is a valid StringBuilder; `s` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kv_transstr(
    str: *mut StringBuilder,
    s: *const c_char,
    untab: bool,
) -> usize {
    debug_assert!(!str.is_null()); // FUNC_ATTR_NONNULL_ARG(1)
    if s.is_null() {
        return 0;
    }

    // Compute the length of the result, taking account of unprintable
    // multi-byte characters.
    // SAFETY: caller contract.
    let len = unsafe { transstr_len(s, untab) };
    // SAFETY: caller contract: a valid kvec, not aliased during this call.
    let v = unsafe { &mut *str };
    // kv_ensure_space(*str, len + 1)
    assert!(len < usize::MAX - v.size); // (len + 1) <= SIZE_MAX - size
    if v.capacity < v.size + (len + 1) {
        // kv_roundup32
        let mut x = v.size + (len + 1);
        x -= 1;
        x |= x >> 1;
        x |= x >> 2;
        x |= x >> 4;
        x |= x >> 8;
        x |= x >> 16;
        x += 1;
        v.capacity = x;
        // SAFETY: the kvec's own allocation (or NULL); xrealloc never fails.
        v.items = unsafe { xrealloc(v.items.cast::<c_void>(), v.capacity) }.cast::<c_char>();
    }
    // SAFETY: items has room for len + 1 bytes after size.
    unsafe { transstr_buf(s, -1, v.items.wrapping_add(v.size), len + 1, untab) };
    v.size += len; // do not include NUL byte
    len
}

/// Convert the string "str[orglen]" to do ignore-case comparing.
/// Use the current locale.
///
/// When "buf" is NULL, return an allocated string.
/// Otherwise, put the result in buf, limited by buflen, and return buf.
///
/// # Safety
/// `str` has `orglen` bytes; `buf` is NULL or has `buflen` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn str_foldcase(
    str: *mut c_char,
    orglen: c_int,
    buf: *mut c_char,
    buflen: c_int,
) -> *mut c_char {
    let mut ga = garray_T {
        ga_len: 0,
        ga_maxlen: 0,
        ga_itemsize: 0,
        ga_growsize: 0,
        ga_data: null_mut(),
    };
    let mut len = orglen;

    // Copy "str" into "buf" or allocated memory, unmodified.
    if buf.is_null() {
        // SAFETY: a local garray.
        unsafe { ga_init(&mut ga, 1, 10) };

        // SAFETY: as above.
        unsafe { ga_grow(&mut ga, len + 1) };
        // SAFETY: ga_data holds len + 1 bytes; str holds len bytes.
        unsafe { ptr::copy(str, ga.ga_data.cast::<c_char>(), len as usize) };
        ga.ga_len = len;
    } else {
        if len >= buflen {
            // Ugly!
            len = buflen - 1;
        }
        // SAFETY: buf holds buflen > len bytes; str holds len bytes.
        unsafe { ptr::copy(str, buf, len as usize) };
    }

    // STR_PTR(i): the string being folded (ga_data may move on ga_grow).
    let str_ptr = |ga: &garray_T, i: c_int| -> *mut c_char {
        if buf.is_null() {
            ga.ga_data.cast::<c_char>().wrapping_add(i as usize)
        } else {
            buf.wrapping_add(i as usize)
        }
    };

    // SAFETY: index len is inside the copy (room for the NUL).
    unsafe { *str_ptr(&ga, len) = NUL };

    // Make each character lower case.
    let mut i: c_int = 0;
    // Below, i stays inside the NUL-terminated copy, and the buffer has room
    // for every change, as in C.
    // SAFETY: see above.
    while unsafe { *str_ptr(&ga, i) } != NUL {
        // SAFETY: see above.
        let c = unsafe { utf_ptr2char(str_ptr(&ga, i)) };
        // SAFETY: see above.
        let olen = unsafe { utf_ptr2len(str_ptr(&ga, i)) };
        // SAFETY: plain C function on a character value.
        let mut lc = unsafe { mb_tolower(c) };

        // Only replace the character when it is not an invalid
        // sequence (ASCII character or more than one byte) and
        // mb_tolower() doesn't return the original character.
        if (c < 0x80 || olen > 1) && c != lc {
            // SAFETY: plain C function on a character value.
            let mut nlen = unsafe { utf_char2len(lc) };

            // If the byte length changes need to shift the following
            // characters forward or backward.
            if olen != nlen {
                if nlen > olen {
                    if buf.is_null() {
                        // SAFETY: the local garray.
                        unsafe { ga_grow(&mut ga, nlen - olen + 1) };
                    } else if len + nlen - olen >= buflen {
                        // out of memory, keep old char
                        lc = c;
                        nlen = olen;
                    }
                }

                if olen != nlen {
                    if buf.is_null() {
                        // SAFETY: see above.
                        unsafe { strmove(str_ptr(&ga, i + nlen), str_ptr(&ga, i + olen)) };
                        ga.ga_len += nlen - olen;
                    } else {
                        let d = buf.wrapping_add((i + nlen) as usize);
                        let s = buf.wrapping_add((i + olen) as usize);
                        // SAFETY: see above.
                        unsafe { strmove(d, s) };
                        len += nlen - olen;
                    }
                }
            }
            // SAFETY: see above.
            unsafe { utf_char2bytes(lc, str_ptr(&ga, i)) };
        }

        // skip to next multi-byte char
        // SAFETY: see above.
        i += unsafe { utfc_ptr2len(str_ptr(&ga, i)) };
    }

    if buf.is_null() {
        return ga.ga_data.cast::<c_char>();
    }
    buf
}

/// Translate a character into a printable one, leaving printable ASCII intact
///
/// All unicode characters are considered non-printable in this function.
///
/// @return translated character into a static buffer.
#[unsafe(no_mangle)]
pub extern "C" fn transchar(c: c_int) -> *mut c_char {
    // SAFETY: plain read of a C global.
    let buf = unsafe { curbuf };
    // SAFETY: curbuf is always a valid buffer.
    unsafe { transchar_buf(buf, c) }
}

/// Like transchar(), with the 'fileformat' of `buf` (or none if NULL).
///
/// # Safety
/// `buf` is NULL or a valid buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn transchar_buf(buf: *const buf_T, c: c_int) -> *mut c_char {
    let charbuf = (&raw mut TRANSCHAR_CHARBUF).cast::<u8>();
    let mut c = c;
    let mut i = 0usize;
    if c < 0 {
        // IS_SPECIAL(c): special key code, display as ~@ char
        // SAFETY: the static buffer, main thread only (plan Q8).
        unsafe { *charbuf = b'~' };
        // SAFETY: as above.
        unsafe { *charbuf.wrapping_add(1) = b'@' };
        i = 2;
        // K_SECOND(c)
        c = if c == K_SPECIAL {
            KS_SPECIAL
        } else if c == 0 {
            KS_ZERO
        } else {
            c.wrapping_neg() & 0xff
        };
    }

    if c <= 0xFF && vim_isprintc(c) {
        // printable character
        // SAFETY: i + 1 < 11.
        unsafe { *charbuf.wrapping_add(i) = c as u8 };
        // SAFETY: as above.
        unsafe { *charbuf.wrapping_add(i + 1) = 0 };
    } else if c <= 0xFF {
        // SAFETY: room for 5 bytes after i; buf is a valid buffer or NULL.
        unsafe { transchar_nonprint(buf, charbuf.wrapping_add(i).cast::<c_char>(), c) };
    } else {
        // SAFETY: room for "<xxxxxx>" and the NUL after i.
        unsafe { transchar_hex(charbuf.wrapping_add(i).cast::<c_char>(), c) };
    }
    charbuf.cast::<c_char>()
}

/// Like transchar(), but called with a byte instead of a character.
///
/// Checks for an illegal UTF-8 byte.  Uses 'fileformat' of the current buffer.
///
/// @return pointer to translated character in transchar_charbuf.
#[unsafe(no_mangle)]
pub extern "C" fn transchar_byte(c: c_int) -> *mut c_char {
    // SAFETY: plain read of a C global.
    let buf = unsafe { curbuf };
    // SAFETY: curbuf is always a valid buffer.
    unsafe { transchar_byte_buf(buf, c) }
}

/// Like transchar_buf(), but called with a byte instead of a character.
///
/// Checks for an illegal UTF-8 byte.  Uses 'fileformat' of "buf", unless it is NULL.
///
/// @return pointer to translated character in transchar_charbuf.
///
/// # Safety
/// `buf` is NULL or a valid buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn transchar_byte_buf(buf: *const buf_T, c: c_int) -> *mut c_char {
    if c >= 0x80 {
        let charbuf = (&raw mut TRANSCHAR_CHARBUF).cast::<c_char>();
        // SAFETY: the static buffer has room; main thread only (plan Q8).
        unsafe { transchar_nonprint(buf, charbuf, c) };
        return charbuf;
    }
    // SAFETY: caller contract.
    unsafe { transchar_buf(buf, c) }
}

/// Convert non-printable characters to 2..4 printable ones
///
/// @warning Does not work for multi-byte characters, c must be <= 255.
///
/// @param[in]  buf  Required to check the file format
/// @param[out]  charbuf  Buffer to store result in, must be able to hold
///                       at least 5 bytes (conversion result + NUL).
/// @param[in]  c  Character to convert. NUL is assumed to be NL according to
///                `:h NL-used-for-NUL`.
///
/// # Safety
/// `buf` is NULL or a valid buffer; `charbuf` has room for the result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn transchar_nonprint(buf: *const buf_T, charbuf: *mut c_char, c: c_int) {
    let mut c = c;
    if c == NL {
        // we use newline in place of a NUL
        c = 0;
    // SAFETY: buf is a valid buffer when not NULL.
    } else if !buf.is_null() && c == CAR && unsafe { get_fileformat(buf) } == EOL_MAC {
        // we use CR in place of  NL in this case
        c = NL;
    }
    assert!(c <= 0xff);

    // SAFETY: plain read of a C global.
    if unsafe { dy_flags } & OptDyFlags::kOptDyFlagUhex != 0 || c > 0x7f {
        // 'display' has "uhex"
        // SAFETY: caller contract.
        unsafe { transchar_hex(charbuf, c) };
    } else {
        // 0x00 - 0x1f and 0x7f
        // SAFETY: caller contract: room for 3 bytes.
        unsafe { *charbuf = b'^' as c_char };
        // DEL displayed as ^?
        // SAFETY: as above.
        unsafe { *charbuf.wrapping_add(1) = (c ^ 0x40) as u8 as c_char };

        // SAFETY: as above.
        unsafe { *charbuf.wrapping_add(2) = NUL };
    }
}

/// Convert a non-printable character to hex C string like "<FFFF>"
///
/// @return Number of bytes stored in buffer, excluding trailing NUL byte.
///
/// # Safety
/// `buf` has room for the result (up to 9 bytes).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn transchar_hex(buf: *mut c_char, c: c_int) -> usize {
    debug_assert!(!buf.is_null()); // FUNC_ATTR_NONNULL_ALL
    let buf = buf.cast::<u8>();
    let u = c as u32;
    let mut i = 0usize;
    let mut put = |b: u8| {
        // SAFETY: caller contract: at most 9 bytes are written.
        unsafe { *buf.wrapping_add(i) = b };
        i += 1;
    };

    put(b'<');
    if c > 0xFF {
        if c > 0xFFFF {
            put(nr2hex(u >> 20));
            put(nr2hex(u >> 16));
        }
        put(nr2hex(u >> 12));
        put(nr2hex(u >> 8));
    }
    put(nr2hex(u >> 4));
    put(nr2hex(u));
    put(b'>');
    // SAFETY: as above.
    unsafe { *buf.wrapping_add(i) = 0 };
    i
}

/// Mirror text "str" for right-left displaying.
/// Only works for single-byte characters (e.g., numbers).
///
/// # Safety
/// `str` is a NUL-terminated string, or `end` points into it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_mirror_ascii(str: *mut c_char, end: *mut c_char) {
    let end = if end.is_null() {
        // SAFETY: caller contract.
        str.wrapping_add(unsafe { strlen(str) })
    } else {
        end
    };
    let mut p1 = str;
    let mut p2 = end.wrapping_sub(1);
    while p1 < p2 {
        // SAFETY: str <= p1 < p2 < end are inside the string.
        unsafe { ptr::swap(p1, p2) };
        p1 = p1.wrapping_add(1);
        p2 = p2.wrapping_sub(1);
    }
}

/// Return number of display cells occupied by character "c".
///
/// "c" can be a special key (negative number) in which case 3 or 4 is returned.
/// A TAB is counted as two cells: "^I" or four: "<09>".
#[unsafe(no_mangle)]
pub extern "C" fn char2cells(c: c_int) -> c_int {
    if c >= 0x80 {
        // UTF-8: above 0x80 need to check the value
        // SAFETY: plain C function on a character value.
        return unsafe { utf_char2cells(c) };
    }
    ascii2cells(c)
}

// ---------------------------------------------------------------------------
// Character classes

/// Checks that `c` is an identifier character, as decided by the 'isident' option.
/// Chars >= 256 never are.
///
/// (C name `vim_isIDc`; the Rust name is snake case.)
#[unsafe(export_name = "vim_isIDc")]
pub extern "C" fn vim_is_idc(c: c_int) -> bool {
    // SAFETY: the static chartab is 4 u64s; 0 < c < 256; main thread only.
    c > 0 && c < 0x100 && unsafe { get_chartab((&raw const ISI_CHARTAB).cast::<u64>(), c) }
}

/// Check that "c" is a keyword character:
/// Letters and characters from 'iskeyword' option for the current buffer.
/// For multi-byte characters mb_get_class() is used (builtin rules).
///
/// # Safety
/// `curbuf` is a valid buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_iswordc(c: c_int) -> bool {
    // SAFETY: plain read of a C global.
    let buf = unsafe { curbuf };
    // SAFETY: curbuf is always a valid buffer.
    unsafe { vim_iswordc_buf(c, buf) }
}

/// Check that "c" is a keyword character
/// Letters and characters from 'iskeyword' option for given buffer.
/// For multi-byte characters mb_get_class() is used (builtin rules).
///
/// # Safety
/// `chartab` points to 4 `u64`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_iswordc_tab(c: c_int, chartab: *const u64) -> bool {
    debug_assert!(!chartab.is_null()); // FUNC_ATTR_NONNULL_ALL
    if c >= 0x100 {
        // SAFETY: caller contract.
        unsafe { utf_class_tab(c, chartab) >= 2 }
    } else {
        // SAFETY: caller contract; 0 < c < 256.
        c > 0 && unsafe { get_chartab(chartab, c) }
    }
}

/// Check that "c" is a keyword character
/// Letters and characters from 'iskeyword' option for given buffer.
///
/// # Safety
/// `buf` is a valid buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_iswordc_buf(c: c_int, buf: *mut buf_T) -> bool {
    debug_assert!(!buf.is_null()); // FUNC_ATTR_NONNULL_ARG(2)
    // SAFETY: b_chartab of a valid buffer is 4 u64s.
    unsafe { vim_iswordc_tab(c, b_chartab(buf)) }
}

/// Just like vim_iswordc() but uses a pointer to the (multi-byte) character.
///
/// @return true if "p" points to a keyword character.
///
/// # Safety
/// `p` points to a character of a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_iswordp(p: *const c_char) -> bool {
    // SAFETY: plain read of a C global.
    let buf = unsafe { curbuf };
    // SAFETY: caller contract; curbuf is always valid.
    unsafe { vim_iswordp_buf(p, buf) }
}

/// Just like vim_iswordc_buf() but uses a pointer to the (multi-byte)
/// character.
///
/// @return true if "p" points to a keyword character.
///
/// # Safety
/// `p` points to a character of a NUL-terminated string; `buf` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_iswordp_buf(p: *const c_char, buf: *mut buf_T) -> bool {
    debug_assert!(!p.is_null() && !buf.is_null()); // FUNC_ATTR_NONNULL_ALL
    // SAFETY: caller contract.
    let b = unsafe { *p } as u8;
    let mut c = c_int::from(b);

    if mb_byte2len(b) > 1 {
        // SAFETY: caller contract.
        c = unsafe { utf_ptr2char(p) };
    }
    // SAFETY: caller contract.
    unsafe { vim_iswordc_buf(c, buf) }
}

/// Check that "c" is a valid file-name character as specified with the
/// 'isfname' option.
/// Assume characters above 0x100 are valid (multi-byte).
/// To be used for commands like "gf".
#[unsafe(no_mangle)]
pub extern "C" fn vim_isfilec(c: c_int) -> bool {
    // SAFETY: the static chartab is 4 u64s; 0 < c < 256; main thread only.
    c >= 0x100 || (c > 0 && unsafe { get_chartab((&raw const ISF_CHARTAB).cast::<u64>(), c) })
}

/// Check if "c" is a valid file-name character, including characters left
/// out of 'isfname' to make "gf" work, such as ',', ' ', '@', ':', etc.
#[unsafe(no_mangle)]
pub extern "C" fn vim_is_fname_char(c: c_int) -> bool {
    vim_isfilec(c)
        || c == b',' as c_int
        || c == b' ' as c_int
        || c == b'@' as c_int
        || c == b':' as c_int
}

/// Check that "c" is a valid file-name character or a wildcard character
/// Assume characters above 0x100 are valid (multi-byte).
/// Explicitly interpret ']' as a wildcard character as path_has_wildcard("]")
/// returns false.
#[unsafe(no_mangle)]
pub extern "C" fn vim_isfilec_or_wc(c: c_int) -> bool {
    let buf: [c_char; 2] = [c as c_char, NUL];
    // SAFETY: buf is a NUL-terminated local string.
    vim_isfilec(c) || c == b']' as c_int || unsafe { path_has_wildcard(buf.as_ptr(), true) }
}

/// Check that "c" is a printable character.
#[unsafe(no_mangle)]
pub extern "C" fn vim_isprintc(c: c_int) -> bool {
    if c >= 0x100 {
        // SAFETY: plain C function on a character value.
        return unsafe { utf_printable(c) };
    }
    c > 0 && ((c & 0x60) != 0 && c != 0x7f)
}

// ---------------------------------------------------------------------------
// Scanners

/// skipwhite: skip over ' ' and '\t'.
///
/// @return Pointer to character after the skipped whitespace.
///
/// # Safety
/// `p` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skipwhite(p: *const c_char) -> *mut c_char {
    debug_assert!(!p.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = p;
    // SAFETY: stops at the NUL.
    while ascii_iswhite(unsafe { at(p) }) {
        p = p.wrapping_add(1);
    }
    p.cast_mut()
}

/// Like `skipwhite`, but skip up to `len` characters.
///
/// @return Pointer to character after the skipped whitespace, or the `len`-th
///         character in the string.
///
/// # Safety
/// `p` is a NUL-terminated string or has `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skipwhite_len(p: *const c_char, len: usize) -> *mut c_char {
    debug_assert!(!p.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = p;
    let mut len = len;
    // SAFETY: stops at the NUL or after len bytes.
    while len > 0 && ascii_iswhite(unsafe { at(p) }) {
        p = p.wrapping_add(1);
        len -= 1;
    }
    p.cast_mut()
}

/// getwhitecols: return the number of whitespace
/// columns (bytes) at the start of the cursor line
///
/// # Safety
/// `curwin` and `curbuf` are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getwhitecols_curline() -> isize {
    // SAFETY: curwin and curbuf are valid.
    let line = unsafe { get_cursor_line_ptr() };
    // SAFETY: the cursor line is a NUL-terminated string.
    unsafe { getwhitecols(line) }
}

/// getwhitecols: return the number of whitespace
/// columns (bytes) at the start of a given line
///
/// # Safety
/// `p` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getwhitecols(p: *const c_char) -> isize {
    // SAFETY: caller contract.
    unsafe { skipwhite(p) as isize - p as isize }
}

/// Skip over digits
///
/// @return Pointer to the character after the skipped digits.
///
/// # Safety
/// `q` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skipdigits(q: *const c_char) -> *mut c_char {
    debug_assert!(!q.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = q;
    // SAFETY: stops at the NUL.
    while ascii_isdigit(unsafe { at(p) }) {
        // skip to next non-digit
        p = p.wrapping_add(1);
    }
    p.cast_mut()
}

/// skip over binary digits
///
/// @return Pointer to the character after the skipped digits.
///
/// # Safety
/// `q` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skipbin(q: *const c_char) -> *const c_char {
    debug_assert!(!q.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = q;
    // SAFETY: stops at the NUL.
    while ascii_isbdigit(unsafe { at(p) }) {
        // skip to next non-digit
        p = p.wrapping_add(1);
    }
    p
}

/// skip over digits and hex characters
///
/// @return Pointer to the character after the skipped digits and hex
///         characters.
///
/// # Safety
/// `q` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skiphex(q: *mut c_char) -> *mut c_char {
    let mut p = q;
    // SAFETY: stops at the NUL.
    while ascii_isxdigit(unsafe { at(p) }) {
        // skip to next non-digit
        p = p.wrapping_add(1);
    }
    p
}

/// skip to digit (or NUL after the string)
///
/// @return Pointer to the digit or (NUL after the string).
///
/// # Safety
/// `q` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skiptodigit(q: *mut c_char) -> *mut c_char {
    let mut p = q;
    loop {
        // SAFETY: stops at the NUL.
        let c = unsafe { at(p) };
        if c == 0 || ascii_isdigit(c) {
            break;
        }
        // skip to next digit
        p = p.wrapping_add(1);
    }
    p
}

/// skip to binary character (or NUL after the string)
///
/// @return Pointer to the binary character or (NUL after the string).
///
/// # Safety
/// `q` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skiptobin(q: *const c_char) -> *const c_char {
    debug_assert!(!q.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = q;
    loop {
        // SAFETY: stops at the NUL.
        let c = unsafe { at(p) };
        if c == 0 || ascii_isbdigit(c) {
            break;
        }
        // skip to next digit
        p = p.wrapping_add(1);
    }
    p
}

/// skip to hex character (or NUL after the string)
///
/// @return Pointer to the hex character or (NUL after the string).
///
/// # Safety
/// `q` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skiptohex(q: *mut c_char) -> *mut c_char {
    let mut p = q;
    loop {
        // SAFETY: stops at the NUL.
        let c = unsafe { at(p) };
        if c == 0 || ascii_isxdigit(c) {
            break;
        }
        // skip to next digit
        p = p.wrapping_add(1);
    }
    p
}

/// Skip over text until ' ' or '\t' or NUL
///
/// @return Pointer to the next whitespace or NUL character.
///
/// # Safety
/// `p` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skiptowhite(p: *const c_char) -> *mut c_char {
    debug_assert!(!p.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = p;
    loop {
        // SAFETY: stops at the NUL.
        let c = unsafe { *p };
        if c == b' ' as c_char || c == b'\t' as c_char || c == NUL {
            break;
        }
        p = p.wrapping_add(1);
    }
    p.cast_mut()
}

/// skiptowhite_esc: Like skiptowhite(), but also skip escaped chars
///
/// @return Pointer to the next whitespace character.
///
/// # Safety
/// `p` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skiptowhite_esc(p: *const c_char) -> *mut c_char {
    debug_assert!(!p.is_null()); // FUNC_ATTR_NONNULL_ALL
    let mut p = p;
    loop {
        // SAFETY: stops at the NUL.
        let c = unsafe { *p };
        if c == b' ' as c_char || c == b'\t' as c_char || c == NUL {
            break;
        }
        // SAFETY: *p != NUL, so p[1] is inside the string.
        if (c == b'\\' as c_char || c == CTRL_V) && unsafe { *p.wrapping_add(1) } != NUL {
            p = p.wrapping_add(1);
        }
        p = p.wrapping_add(1);
    }
    p.cast_mut()
}

/// Skip over text until '\n' or NUL.
///
/// @return Pointer to the next '\n' or NUL character.
///
/// # Safety
/// `p` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skip_to_newline(p: *const c_char) -> *mut c_char {
    debug_assert!(!p.is_null()); // FUNC_ATTR_NONNULL_ALL
    // SAFETY: caller contract.
    unsafe { xstrchrnul(p, NL as c_char) }
}

// ---------------------------------------------------------------------------
// Numbers

/// Gets a number from a string and skips over it, signalling overflow.
///
/// @param[out]  pp  A pointer to a pointer to char.
///                  It will be advanced past the read number.
/// @param[out]  nr  Number read from the string.
///
/// @return true on success, false on error/overflow
///
/// # Safety
/// `*pp` is a NUL-terminated string; `nr` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn try_getdigits(pp: *mut *mut c_char, nr: *mut intmax_t) -> bool {
    // SAFETY: returns the calling thread's errno.
    let errno = unsafe { __errno_location() };
    // SAFETY: as above.
    unsafe { *errno = 0 };
    // SAFETY: caller contract.
    let start = unsafe { *pp };
    // SAFETY: caller contract.
    let n = unsafe { strtoimax(start, pp, 10) };
    // SAFETY: caller contract.
    unsafe { *nr = n };
    // SAFETY: as above.
    !(unsafe { *errno } == ERANGE && (n == intmax_t::MIN || n == intmax_t::MAX))
}

/// Gets a number from a string and skips over it.
///
/// @param[out]  pp  Pointer to a pointer to char.
///                  It will be advanced past the read number.
/// @param strict    Abort on overflow.
/// @param def       Default value, if parsing fails or overflow occurs.
///
/// @return Number read from the string, or `def` on parse failure or overflow.
///
/// # Safety
/// `*pp` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getdigits(pp: *mut *mut c_char, strict: bool, def: intmax_t) -> intmax_t {
    let mut number: intmax_t = 0;
    // SAFETY: caller contract; number is a local.
    let ok = unsafe { try_getdigits(pp, &mut number) };
    if strict && !ok {
        // SAFETY: the C library's abort(), as C calls it.
        unsafe { abort() };
    }
    if ok { number } else { def }
}

/// Gets an int number from a string.
///
/// @see getdigits
///
/// # Safety
/// `*pp` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getdigits_int(pp: *mut *mut c_char, strict: bool, def: c_int) -> c_int {
    // SAFETY: caller contract.
    let number = unsafe { getdigits(pp, strict, intmax_t::from(def)) };
    let in_range = number >= intmax_t::from(c_int::MIN) && number <= intmax_t::from(c_int::MAX);
    if strict {
        // A live C assert (plan Q6); callers reject out-of-range input (#28).
        assert!(in_range);
    } else if !in_range {
        return def;
    }
    number as c_int
}

/// Gets a long number from a string.
///
/// @see getdigits
///
/// # Safety
/// `*pp` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getdigits_long(pp: *mut *mut c_char, strict: bool, def: c_long) -> c_long {
    // intmax_t and long are both 64 bits here, so C's range check is compiled
    // out (SIZEOF_INTMAX_T > SIZEOF_LONG is false).
    // SAFETY: caller contract.
    unsafe { getdigits(pp, strict, def) }
}

/// Gets a int32_t number from a string.
///
/// @see getdigits
///
/// # Safety
/// `*pp` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getdigits_int32(pp: *mut *mut c_char, strict: bool, def: i32) -> i32 {
    // SAFETY: caller contract.
    let number = unsafe { getdigits(pp, strict, intmax_t::from(def)) };
    let in_range = number >= intmax_t::from(i32::MIN) && number <= intmax_t::from(i32::MAX);
    if strict {
        // A live C assert (plan Q6).
        assert!(in_range);
    } else if !in_range {
        return def;
    }
    number as i32
}

/// Check that "lbuf" is empty or only contains blanks.
///
/// # Safety
/// `lbuf` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_isblankline(lbuf: *mut c_char) -> bool {
    // SAFETY: caller contract.
    let p = unsafe { skipwhite(lbuf) };
    // SAFETY: skipwhite stops inside the string.
    let c = unsafe { at(p) };
    c == 0 || c == CAR || c == NL
}

/// Where `vim_str2nr` parses the digits (the C goto labels).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Base {
    Bin,
    Oct,
    Dec,
    Hex,
}

/// `vim_str2nr`'s prefix detection: the base, the offset of the first digit
/// from `start` and the number type for `*prep`.
///
/// `ended(off)` is C's `STRING_ENDED(start + off)`; `byte(off)` reads
/// `start[off]` (only called where C reads it).
fn str2nr_prefix(
    what: c_int,
    mut ptr: isize,
    ended: &impl Fn(isize) -> bool,
    byte: &impl Fn(isize) -> c_int,
) -> (Base, isize, c_int) {
    if what & STR2NR_FORCE != 0 {
        // When forcing main consideration is skipping the prefix. Decimal numbers
        // have no prefixes to skip. pre is not set.
        let w = what & !(STR2NR_FORCE | STR2NR_QUOTE);
        let skip_prefix = |lower: u8, upper: u8, is_digit: fn(c_int) -> bool| {
            !ended(ptr + 2)
                && byte(ptr) == b'0' as c_int
                && (byte(ptr + 1) == lower as c_int || byte(ptr + 1) == upper as c_int)
                && is_digit(byte(ptr + 2))
        };
        let base = if w == STR2NR_HEX {
            if skip_prefix(b'x', b'X', ascii_isxdigit) {
                ptr += 2;
            }
            Base::Hex
        } else if w == STR2NR_BIN {
            if skip_prefix(b'b', b'B', ascii_isbdigit) {
                ptr += 2;
            }
            Base::Bin
        } else if w == STR2NR_OCT || w == STR2NR_OOCT || w == (STR2NR_OCT | STR2NR_OOCT) {
            // Make STR2NR_OOCT work the same as STR2NR_OCT when forcing.
            if skip_prefix(b'o', b'O', ascii_isodigit) {
                ptr += 2;
            }
            Base::Oct
        } else if w == 0 {
            Base::Dec
        } else {
            // SAFETY: the C library's abort(), as C calls it.
            unsafe { abort() }
        };
        return (base, ptr, 0);
    }

    if (what & (STR2NR_HEX | STR2NR_OCT | STR2NR_OOCT | STR2NR_BIN)) == 0
        || ended(ptr + 1)
        || byte(ptr) != b'0' as c_int
        || byte(ptr + 1) == b'8' as c_int
        || byte(ptr + 1) == b'9' as c_int
    {
        return (Base::Dec, ptr, 0);
    }

    let pre = c_int::from(byte(ptr + 1) as u8);
    // Detect hexadecimal: 0x or 0X followed by hex digit.
    if (what & STR2NR_HEX) != 0
        && !ended(ptr + 2)
        && (pre == b'X' as c_int || pre == b'x' as c_int)
        && ascii_isxdigit(byte(ptr + 2))
    {
        return (Base::Hex, ptr + 2, pre);
    }
    // Detect binary: 0b or 0B followed by 0 or 1.
    if (what & STR2NR_BIN) != 0
        && !ended(ptr + 2)
        && (pre == b'B' as c_int || pre == b'b' as c_int)
        && ascii_isbdigit(byte(ptr + 2))
    {
        return (Base::Bin, ptr + 2, pre);
    }
    // Detect octal: 0o or 0O followed by octal digits (without '8' or '9').
    if (what & STR2NR_OOCT) != 0
        && !ended(ptr + 2)
        && (pre == b'O' as c_int || pre == b'o' as c_int)
        && ascii_isodigit(byte(ptr + 2))
    {
        return (Base::Oct, ptr + 2, pre);
    }
    // Detect old octal format: 0 followed by octal digits.
    if (what & STR2NR_OCT) == 0 || !ascii_isodigit(byte(ptr + 1)) {
        return (Base::Dec, ptr, 0);
    }
    let mut i: isize = 2;
    while !ended(ptr + i) && ascii_isdigit(byte(ptr + i)) {
        if byte(ptr + i) > b'7' as c_int {
            return (Base::Dec, ptr, 0);
        }
        i += 1;
    }
    (Base::Oct, ptr, b'0' as c_int)
}

/// C's `PARSE_NUMBER(base, cond, conv)` from `vim_str2nr`: read digits of
/// base `BASE` from `start + ptr`, ignoring single quotes between digits with
/// STR2NR_QUOTE. Returns the value (saturated at UVARNUMBER_MAX, setting
/// `overflow`) and the offset after the digits.
#[inline(always)]
fn parse_number<const BASE: u64>(
    mut ptr: isize,
    what: c_int,
    ended: &impl Fn(isize) -> bool,
    byte: &impl Fn(isize) -> c_int,
    overflow: &mut bool,
) -> (uvarnumber_T, isize) {
    let cond = |c: c_int| match BASE {
        2 => ascii_isbdigit(c),
        8 => ascii_isodigit(c),
        10 => ascii_isdigit(c),
        _ => ascii_isxdigit(c),
    };
    let conv = |c: c_int| {
        if BASE == 16 {
            hex2nr(c)
        } else {
            c - b'0' as c_int
        }
    };
    let mut un: uvarnumber_T = 0;
    let after_prefix = ptr;
    while !ended(ptr) {
        if (what & STR2NR_QUOTE) != 0 && ptr > after_prefix && byte(ptr) == b'\'' as c_int {
            ptr += 1;
            if !ended(ptr) && cond(byte(ptr)) {
                continue;
            }
            ptr -= 1;
        }
        let c = byte(ptr);
        if !cond(c) {
            break;
        }
        let digit = conv(c) as uvarnumber_T;
        // avoid ubsan error for overflow
        if un < UVARNUMBER_MAX / BASE
            || (un == UVARNUMBER_MAX / BASE && (BASE != 10 || digit <= UVARNUMBER_MAX % 10))
        {
            un = BASE * un + digit;
        } else {
            un = UVARNUMBER_MAX;
            *overflow = true;
        }
        ptr += 1;
    }
    (un, ptr)
}

/// Convert a string into a long and/or unsigned long, taking care of
/// hexadecimal, octal and binary numbers.  Accepts a '-' sign.
/// If "prep" is not NULL, returns a flag to indicate the type of the number:
///   0      decimal
///   '0'    octal
///   'O'    octal
///   'o'    octal
///   'B'    bin
///   'b'    bin
///   'X'    hex
///   'x'    hex
/// If "len" is not NULL, the length of the number in characters is returned.
/// If "nptr" is not NULL, the signed result is returned in it.
/// If "unptr" is not NULL, the unsigned result is returned in it.
/// If "what" contains STR2NR_BIN recognize binary numbers.
/// If "what" contains STR2NR_OCT recognize octal numbers.
/// If "what" contains STR2NR_HEX recognize hex numbers.
/// If "what" contains STR2NR_FORCE always assume bin/oct/hex.
/// If "what" contains STR2NR_QUOTE ignore embedded single quotes
/// If maxlen > 0, check at a maximum maxlen chars.
/// If strict is true, check the number strictly. return *len = 0 if fail.
/// If overflow is not NULL, it is set to true for overflow.
///
/// # Safety
/// `start` is a NUL-terminated string (or has `maxlen` bytes); the out
/// pointers are NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_str2nr(
    start: *const c_char,
    prep: *mut c_int,
    len: *mut c_int,
    what: c_int,
    nptr: *mut varnumber_T,
    unptr: *mut uvarnumber_T,
    maxlen: c_int,
    strict: bool,
    overflow: *mut bool,
) {
    debug_assert!(!start.is_null()); // FUNC_ATTR_NONNULL_ARG(1)
    // STRING_ENDED(start + off)
    let ended = |off: isize| -> bool { !(maxlen == 0 || (off as c_int) < maxlen) };
    // start[off]: read only where C reads it, after STRING_ENDED or a
    // non-NUL byte was checked, so inside the string.
    // SAFETY: see above.
    let byte = |off: isize| -> c_int { unsafe { at(start.wrapping_offset(off)) } };

    let negative = byte(0) == b'-' as c_int;

    if !len.is_null() {
        // SAFETY: caller contract.
        unsafe { *len = 0 };
    }

    let (base, ptr, pre) = str2nr_prefix(what, isize::from(negative), &ended, &byte);

    // Do the conversion manually to avoid sscanf() quirks.
    // PARSE_NUMBER(base, cond, conv), one copy per base.
    let mut ovf = false;
    let (un, ptr) = match base {
        Base::Bin => parse_number::<2>(ptr, what, &ended, &byte, &mut ovf),
        Base::Oct => parse_number::<8>(ptr, what, &ended, &byte, &mut ovf),
        Base::Dec => parse_number::<10>(ptr, what, &ended, &byte, &mut ovf),
        Base::Hex => parse_number::<16>(ptr, what, &ended, &byte, &mut ovf),
    };
    let mut un = un;
    if ovf && !overflow.is_null() {
        // SAFETY: caller contract.
        unsafe { *overflow = true };
    }

    // Check for an alphanumeric character immediately following, that is
    // most likely a typo.
    if strict && ptr != maxlen as isize && ascii_isalnum(byte(ptr)) {
        return;
    }

    if !prep.is_null() {
        // SAFETY: caller contract.
        unsafe { *prep = pre };
    }

    if !len.is_null() {
        // SAFETY: caller contract.
        unsafe { *len = ptr as c_int };
    }

    if !nptr.is_null() {
        let value = if negative {
            // account for leading '-' for decimal numbers
            // avoid ubsan error for overflow
            if un > VARNUMBER_MAX as uvarnumber_T {
                if !overflow.is_null() {
                    // SAFETY: caller contract.
                    unsafe { *overflow = true };
                }
                VARNUMBER_MIN
            } else {
                -(un as varnumber_T)
            }
        } else {
            if un > VARNUMBER_MAX as uvarnumber_T {
                un = VARNUMBER_MAX as uvarnumber_T;
                if !overflow.is_null() {
                    // SAFETY: caller contract.
                    unsafe { *overflow = true };
                }
            }
            un as varnumber_T
        };
        // SAFETY: caller contract.
        unsafe { *nptr = value };
    }

    if !unptr.is_null() {
        // SAFETY: caller contract.
        unsafe { *unptr = un };
    }
}

/// Return the value of a single hex character.
/// Only valid when the argument is '0' - '9', 'A' - 'F' or 'a' - 'f'.
#[unsafe(no_mangle)]
pub extern "C" fn hex2nr(c: c_int) -> c_int {
    if c >= b'a' as c_int && c <= b'f' as c_int {
        return c - b'a' as c_int + 10;
    }

    if c >= b'A' as c_int && c <= b'F' as c_int {
        return c - b'A' as c_int + 10;
    }
    c - b'0' as c_int
}

/// Convert two hex characters to a byte.
///
/// @return  -1 if one of the characters is not hex.
///
/// # Safety
/// `p` has two readable bytes (or a non-hex first byte).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hexhex2nr(p: *const c_char) -> c_int {
    // SAFETY: caller contract; p[1] is read only when p[0] is a hex digit.
    if !ascii_isxdigit(unsafe { at(p) }) || !ascii_isxdigit(unsafe { at(p.wrapping_add(1)) }) {
        return -1;
    }
    // SAFETY: as above.
    (hex2nr(unsafe { at(p) }) << 4) + hex2nr(unsafe { at(p.wrapping_add(1)) })
}

/// Check that "str" starts with a backslash that should be removed.
/// '$' is a valid file name character, we don't remove the backslash before
/// it.  This means it is not possible to use an environment variable after a
/// backslash.  Although "\ name" is valid, the backslash in "Program\ files"
/// must be removed.  Assume a file name doesn't start with a space.
/// (The BACKSLASH_IN_FILENAME rule is Windows only and stays in charset.c.)
///
/// # Safety
/// `str` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rem_backslash(str: *const c_char) -> bool {
    debug_assert!(!str.is_null()); // FUNC_ATTR_NONNULL_ALL
    // SAFETY: str[1] is read only when str[0] is a backslash (not NUL).
    (unsafe { *str }) == b'\\' as c_char && (unsafe { *str.wrapping_add(1) }) != NUL
}

/// Halve the number of backslashes in a file name argument.
///
/// # Safety
/// `p` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn backslash_halve(p: *mut c_char) {
    let mut p = p;
    // Below, p stays inside the string: it moves by 1 over a non-NUL byte, or
    // by 2 over a backslash and the non-NUL byte after it.
    // SAFETY: see above.
    while unsafe { *p } != NUL
        // SAFETY: see above.
        && !unsafe { rem_backslash(p) }
    {
        p = p.wrapping_add(1);
    }
    // SAFETY: see above.
    if unsafe { *p } != NUL {
        let mut dst = p;
        // C jumps into the loop body at the backslash found above.
        let mut first = true;
        // SAFETY: see above.
        while first || unsafe { *p } != NUL {
            // SAFETY: see above.
            if first || unsafe { rem_backslash(p) } {
                first = false;
                // SAFETY: p[1] is the non-NUL byte after the backslash.
                let ch = unsafe { *p.wrapping_add(1) };
                // SAFETY: dst <= p, inside the string.
                unsafe { *dst = ch };
                dst = dst.wrapping_add(1);
                p = p.wrapping_add(2);
            } else {
                // SAFETY: see above.
                let ch = unsafe { *p };
                // SAFETY: dst <= p, inside the string.
                unsafe { *dst = ch };
                dst = dst.wrapping_add(1);
                p = p.wrapping_add(1);
            }
        }
        // SAFETY: dst <= p, inside the string.
        unsafe { *dst = NUL };
    }
}

/// backslash_halve() plus save the result in allocated memory.
///
/// @return String with the number of backslashes halved.
///
/// # Safety
/// `p` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn backslash_halve_save(p: *const c_char) -> *mut c_char {
    debug_assert!(!p.is_null()); // FUNC_ATTR_NONNULL_ALL
    // SAFETY: caller contract.
    let n = unsafe { strlen(p) } + 1;
    // SAFETY: xmalloc never returns NULL.
    let res = unsafe { xmalloc(n) }.cast::<c_char>();
    let mut dst = res;
    let mut p = p;
    // Below, p moves through the string as in backslash_halve; dst writes at
    // most strlen(p) + 1 bytes.
    // SAFETY: see above.
    while unsafe { *p } != NUL {
        // SAFETY: see above.
        if unsafe { rem_backslash(p) } {
            // SAFETY: see above.
            let ch = unsafe { *p.wrapping_add(1) };
            // SAFETY: see above.
            unsafe { *dst = ch };
            dst = dst.wrapping_add(1);
            p = p.wrapping_add(2);
        } else {
            // SAFETY: see above.
            let ch = unsafe { *p };
            // SAFETY: see above.
            unsafe { *dst = ch };
            dst = dst.wrapping_add(1);
            p = p.wrapping_add(1);
        }
    }
    // SAFETY: see above.
    unsafe { *dst = NUL };
    res
}
