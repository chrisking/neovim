//! Rust port of `src/nvim/mbyte.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/mbyte.rs.h (cbindgen).
//!
//! Only the Linux code is here (plan Q15, `cfg(target_os = "linux")`):
//! mbyte.c keeps all of its code, including the MSWIN-only
//! `utf8_to_utf16`/`utf16_to_utf8`, behind `#ifndef __linux__`.
//!
//! The hot decoding core (`utf_ptr2char`, `utf_ptr2len`, the
//! `utf_ptr2CharInfo_impl` arithmetic, ...) lives in `nvim_sys::mbyte` as
//! `#[inline]` functions so other Rust crates can use it without an FFI hop
//! (plan Q7); the exported functions here call it. The mbyte.h inlines that
//! C callers use (`utf_ptr2CharInfo`, `utf_ClusterInfo`, ...) stay in the
//! header and call the exported functions below.
//!
//! `utf8len_tab` and `utf8len_tab_zero` are exported data that C reads
//! (MB_BYTE2LEN and the mbyte.h inlines): immutable statics in a read-only
//! section, as in C (plan Q2). `mb_unescape` returns a static buffer at a
//! fixed address (plan Q8). The setcellwidths() table is a pair of statics.
//! All of this state is used on the main thread only.
//!
//! utf8proc, iconv, the locale functions and the ctype/wctype case
//! functions are still the C libraries. `f_setcellwidths` sorts with libc
//! `qsort` and an `extern "C"` comparator (plan Q9).
#![cfg(target_os = "linux")]

use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr::{null, null_mut};
use nvim_sys::mbyte::{
    UTF8LEN_TAB, UTF8LEN_TAB_ZERO, ascii2cells, byte2len, char2bytes, char2len, is_trail_byte,
    prop_ambiguous_width, prop_boundclass, prop_category, prop_charwidth,
    prop_indic_conjunct_break, ptr2char, ptr2char_impl, ptr2char_info, ptr2len, ptr2len_len,
    ptr2str_char_info, ptr2str_char_info_len,
};
use nvim_sys::{
    __errno_location, CharBoundsOff, CharInfo, ClusterInfo, ConvFlags, E2BIG, EILSEQ, EINVAL,
    EvalFuncData, FAIL, GraphemeState, IOSIZE, IObuff, OK, StrCharInfo, VarType, WorkingStatus,
    beep_flush, buf_T, changed_window_setting_all, check_chars_options, cmp_flags, curbuf, curwin,
    e_listreq, emsg, expand_T, fenc_default, get_cursor_pos_ptr, gettext, iconv, iconv_close,
    iconv_open, iconv_t, isalnum, list_T, listitem_T, mark_mb_adjustpos, ml_get_buf, msg,
    nl_langinfo, nvim_list_offsets, nvim_mbyte_consts as mc, nvim_mbyte_offsets as mo,
    os_getenv_noalloc, p_ambw, p_emoji, p_enc, pos_T, qsort, redraw_all_later, semsg, setlocale,
    strcmp, strncasecmp, tolower, toupper, towlower, towupper, tv_check_for_string_arg,
    tv_get_string, tv_get_string_buf, tv_list_alloc, tv_list_alloc_ret, tv_list_append_list,
    tv_list_append_number, typval_T, utf8proc_category_t, utf8proc_decompose_char,
    utf8proc_get_property, utf8proc_grapheme_break, utf8proc_grapheme_break_stateful,
    utf8proc_option_t, utf8proc_property_t, utf8proc_tolower, utf8proc_toupper, varnumber_T,
    vim_isprintc, vim_iswordc_tab, vim_strchr, vimconv_T, win_T, xfree, xmalloc, xstrdup,
};

const NUL: u8 = 0;
const NL: u8 = b'\n';
const TAB: u8 = b'\t';
const K_SPECIAL: u8 = nvim_sys::K_SPECIAL as u8;
const KS_SPECIAL: u8 = nvim_sys::KS_SPECIAL as u8;
const KE_FILLER: u8 = mc::NVIM_MBYTE_KE_FILLER as u8;
const MB_MAXCHAR: c_int = mc::NVIM_MBYTE_MB_MAXCHAR as c_int;
const MAX_SCHAR_SIZE: c_int = mc::NVIM_MBYTE_MAX_SCHAR_SIZE as c_int;
const MAXCOL: usize = mc::NVIM_MBYTE_MAXCOL as usize;
const NUMBUFLEN: usize = mc::NVIM_MBYTE_NUMBUFLEN as usize;
const UPD_NOT_VALID: c_int = mc::NVIM_MBYTE_UPD_NOT_VALID as c_int;
const CMP_KEEPASCII: u32 = mc::NVIM_MBYTE_CMP_KEEPASCII;
const CMP_INTERNAL: u32 = mc::NVIM_MBYTE_CMP_INTERNAL;
const IOSIZE_: usize = IOSIZE as usize;

const ENC_8BIT: c_int = mc::NVIM_ENC_8BIT as c_int;
const ENC_DBCS: c_int = mc::NVIM_ENC_DBCS as c_int;
const ENC_UNICODE: c_int = mc::NVIM_ENC_UNICODE as c_int;
const ENC_ENDIAN_B: c_int = mc::NVIM_ENC_ENDIAN_B as c_int;
const ENC_ENDIAN_L: c_int = mc::NVIM_ENC_ENDIAN_L as c_int;
const ENC_2BYTE: c_int = mc::NVIM_ENC_2BYTE as c_int;
const ENC_4BYTE: c_int = mc::NVIM_ENC_4BYTE as c_int;
const ENC_2WORD: c_int = mc::NVIM_ENC_2WORD as c_int;
const ENC_LATIN1: c_int = mc::NVIM_ENC_LATIN1 as c_int;
const ENC_LATIN9: c_int = mc::NVIM_ENC_LATIN9 as c_int;
const ENC_MACROMAN: c_int = mc::NVIM_ENC_MACROMAN as c_int;

const CONV_NONE: c_int = ConvFlags::CONV_NONE as c_int;
const CONV_TO_UTF8: c_int = ConvFlags::CONV_TO_UTF8 as c_int;
const CONV_9_TO_UTF8: c_int = ConvFlags::CONV_9_TO_UTF8 as c_int;
const CONV_TO_LATIN1: c_int = ConvFlags::CONV_TO_LATIN1 as c_int;
const CONV_TO_LATIN9: c_int = ConvFlags::CONV_TO_LATIN9 as c_int;
const CONV_ICONV: c_int = ConvFlags::CONV_ICONV as c_int;

use nvim_sys::utf8proc_boundclass_t as bc;
use nvim_sys::utf8proc_indic_conjunct_break_t as icb;
const BC_OTHER: u32 = bc::UTF8PROC_BOUNDCLASS_OTHER;
const BC_CR: u32 = bc::UTF8PROC_BOUNDCLASS_CR;
const BC_CONTROL: u32 = bc::UTF8PROC_BOUNDCLASS_CONTROL;
const BC_PREPEND: u32 = bc::UTF8PROC_BOUNDCLASS_PREPEND;
const BC_SPACINGMARK: u32 = bc::UTF8PROC_BOUNDCLASS_SPACINGMARK;
const BC_REGIONAL_INDICATOR: u32 = bc::UTF8PROC_BOUNDCLASS_REGIONAL_INDICATOR;
const BC_EXTENDED_PICTOGRAPHIC: u32 = bc::UTF8PROC_BOUNDCLASS_EXTENDED_PICTOGRAPHIC;
const ICB_LINKER: u32 = icb::UTF8PROC_INDIC_CONJUNCT_BREAK_LINKER;
const ICB_CONSONANT: u32 = icb::UTF8PROC_INDIC_CONJUNCT_BREAK_CONSONANT;
const ICB_EXTEND: u32 = icb::UTF8PROC_INDIC_CONJUNCT_BREAK_EXTEND;

const E_LIST_ITEM_NR_IS_NOT_LIST: &CStr = c"E1109: List item %d is not a List";
const E_LIST_ITEM_NR_DOES_NOT_CONTAIN_3_NUMBERS: &CStr =
    c"E1110: List item %d does not contain 3 numbers";
const E_LIST_ITEM_NR_RANGE_INVALID: &CStr = c"E1111: List item %d range invalid";
const E_LIST_ITEM_NR_CELL_WIDTH_INVALID: &CStr = c"E1112: List item %d cell width invalid";
const E_OVERLAPPING_RANGES_FOR_NR: &CStr = c"E1113: Overlapping ranges for 0x%lx";
const E_ONLY_VALUES_OF_0X80_AND_HIGHER_SUPPORTED: &CStr =
    c"E1114: Only values of 0x80 and higher supported";

/// Byte length of a UTF-8 character from its first byte; 1 for NUL and for
/// bytes that are illegal as a first byte. Exported data (MB_BYTE2LEN).
#[unsafe(no_mangle)]
pub static utf8len_tab: [u8; 256] = UTF8LEN_TAB;

/// Like `utf8len_tab`, but 0 for illegal lead bytes. Exported data.
#[unsafe(no_mangle)]
pub static utf8len_tab_zero: [u8; 256] = UTF8LEN_TAB_ZERO;

// ---------------------------------------------------------------------------
// Small helpers. Each does one unsafe operation, so callers keep one unsafe
// operation per block.

/// `*p` as a byte.
///
/// # Safety
/// `p` points to a readable byte.
#[inline(always)]
unsafe fn at(p: *const u8) -> u8 {
    // SAFETY: caller contract.
    unsafe { *p }
}

/// `*p = v`
///
/// # Safety
/// `p` points to a writable byte.
#[inline(always)]
unsafe fn put(p: *mut u8, v: u8) {
    // SAFETY: caller contract.
    unsafe { *p = v };
}

/// `*p` for a C struct or scalar.
///
/// # Safety
/// `p` points to a readable, initialised `T`.
#[inline(always)]
unsafe fn rd<T: Copy>(p: *const T) -> T {
    // SAFETY: caller contract.
    unsafe { *p }
}

/// `*p = v` for a C struct or scalar.
///
/// # Safety
/// `p` points to a writable `T`.
#[inline(always)]
unsafe fn wr<T>(p: *mut T, v: T) {
    // SAFETY: caller contract.
    unsafe { p.write(v) };
}

/// Address difference `a - b` (C pointer subtraction on byte pointers).
#[inline(always)]
fn diff<T>(a: *const T, b: *const T) -> isize {
    (a as isize).wrapping_sub(b as isize)
}

/// A field of an opaque C struct.
fn field<T>(base: *const c_void, off: u32) -> *mut T {
    base.cast::<u8>()
        .wrapping_add(off as usize)
        .cast_mut()
        .cast::<T>()
}

/// `curbuf`
fn cur_buf() -> *mut buf_T {
    // SAFETY: a C global, set at startup; main thread only.
    unsafe { curbuf }
}

/// `curwin`
fn cur_win() -> *mut win_T {
    // SAFETY: a C global, set at startup; main thread only.
    unsafe { curwin }
}

/// `strlen()`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn cstrlen(s: *const u8) -> usize {
    let mut n = 0;
    // SAFETY: caller contract: every byte up to the NUL is readable.
    while unsafe { at(s.wrapping_add(n)) } != NUL {
        n += 1;
    }
    n
}

/// `STRMOVE(d, s)`: `memmove(d, s, strlen(s) + 1)`.
///
/// # Safety
/// `s` is NUL-terminated and `d` has room for it.
unsafe fn strmove(d: *mut u8, s: *const u8) {
    // SAFETY: caller contract.
    let n = unsafe { cstrlen(s) } + 1;
    // SAFETY: caller contract; the ranges may overlap (memmove semantics).
    unsafe { core::ptr::copy(s, d, n) };
}

/// `strncmp(a, lit, strlen(lit)) == 0` for a literal without NUL.
///
/// # Safety
/// `a` is NUL-terminated.
unsafe fn starts_with(a: *const u8, lit: &[u8]) -> bool {
    for (i, &c) in lit.iter().enumerate() {
        // SAFETY: the bytes before i matched non-NUL literal bytes, so byte i
        // is inside the string (at most its NUL).
        if unsafe { at(a.wrapping_add(i)) } != c {
            return false;
        }
    }
    true
}

/// `strcmp(a, b) == 0`
///
/// # Safety
/// `a` is NUL-terminated.
unsafe fn streq(a: *const u8, b: &CStr) -> bool {
    for (i, &c) in b.to_bytes_with_nul().iter().enumerate() {
        // SAFETY: the bytes before i matched non-NUL bytes of b.
        if unsafe { at(a.wrapping_add(i)) } != c {
            return false;
        }
    }
    true
}

/// `_(s)`
fn tr(s: &CStr) -> *const c_char {
    // SAFETY: gettext takes a NUL-terminated msgid and returns a string that
    // stays valid (the msgid itself or a catalog entry).
    unsafe { gettext(s.as_ptr()) }
}

/// `curbuf->b_chartab`
fn curbuf_chartab() -> *const u64 {
    field::<u64>(cur_buf().cast(), mo::NVIM_MBYTE_BUF_B_CHARTAB_OFFSET).cast_const()
}

/// `curbuf->b_p_fenc`
fn curbuf_fenc() -> *mut c_char {
    // SAFETY: curbuf is valid; b_p_fenc is a char pointer at this offset.
    unsafe {
        rd(field::<*mut c_char>(
            cur_buf().cast(),
            mo::NVIM_BUF_B_P_FENC_OFFSET,
        ))
    }
}

/// `&curwin->w_cursor`
fn curwin_cursor() -> *mut pos_T {
    field::<pos_T>(cur_win().cast(), mo::NVIM_WIN_W_CURSOR_OFFSET)
}

/// `errno`
fn errno() -> c_int {
    // SAFETY: __errno_location returns this thread's errno slot.
    let p = unsafe { __errno_location() };
    // SAFETY: as above.
    unsafe { rd(p) }
}

/// `utf8proc_get_property(c)`
#[inline]
fn get_property(c: i32) -> &'static utf8proc_property_t {
    // SAFETY: utf8proc returns a pointer into its static property table for
    // any code point (a default entry for invalid ones); never NULL.
    let p = unsafe { utf8proc_get_property(c) };
    // SAFETY: as above: static and never written.
    unsafe { &*p }
}

/// `arabic_combine()` (rust/mods/arabic, through its C symbol)
#[inline]
fn arabic_comb(one: c_int, two: c_int) -> bool {
    // SAFETY: a safe Rust function reached through its C prototype; it reads
    // two option globals on the main thread.
    unsafe { nvim_sys::arabic_combine(one, two) }
}

/// `vim_isprintc()` (charset)
#[inline]
fn isprintc(c: c_int) -> bool {
    // SAFETY: takes any int; reads 'display'-related globals.
    unsafe { vim_isprintc(c) }
}

// ---------------------------------------------------------------------------
// Encoding names

/// Canonical encoding names and their properties (`enc_canon_table`).
/// "iso-8859-n" is handled by enc_canonize() directly. The C table also has
/// a codepage column, which only MSWIN code reads.
static ENC_CANON_TABLE: [(&CStr, c_int); 60] = [
    (c"latin1", ENC_8BIT + ENC_LATIN1),
    (c"iso-8859-2", ENC_8BIT),
    (c"iso-8859-3", ENC_8BIT),
    (c"iso-8859-4", ENC_8BIT),
    (c"iso-8859-5", ENC_8BIT),
    (c"iso-8859-6", ENC_8BIT),
    (c"iso-8859-7", ENC_8BIT),
    (c"iso-8859-8", ENC_8BIT),
    (c"iso-8859-9", ENC_8BIT),
    (c"iso-8859-10", ENC_8BIT),
    (c"iso-8859-11", ENC_8BIT),
    (c"iso-8859-13", ENC_8BIT),
    (c"iso-8859-14", ENC_8BIT),
    (c"iso-8859-15", ENC_8BIT + ENC_LATIN9),
    (c"koi8-r", ENC_8BIT),
    (c"koi8-u", ENC_8BIT),
    (c"utf-8", ENC_UNICODE),
    (c"ucs-2", ENC_UNICODE + ENC_ENDIAN_B + ENC_2BYTE),
    (c"ucs-2le", ENC_UNICODE + ENC_ENDIAN_L + ENC_2BYTE),
    (c"utf-16", ENC_UNICODE + ENC_ENDIAN_B + ENC_2WORD),
    (c"utf-16be", ENC_UNICODE + ENC_ENDIAN_B + ENC_2WORD),
    (c"utf-16le", ENC_UNICODE + ENC_ENDIAN_L + ENC_2WORD),
    (c"ucs-4", ENC_UNICODE + ENC_ENDIAN_B + ENC_4BYTE),
    (c"ucs-4le", ENC_UNICODE + ENC_ENDIAN_L + ENC_4BYTE),
    // For debugging DBCS encoding on Unix.
    (c"debug", ENC_DBCS),
    (c"euc-jp", ENC_DBCS),
    (c"sjis", ENC_DBCS),
    (c"euc-kr", ENC_DBCS),
    (c"euc-cn", ENC_DBCS),
    (c"euc-tw", ENC_DBCS),
    (c"big5", ENC_DBCS),
    // MS-DOS and MS-Windows codepages are included here, so that they can be
    // used on Unix too.
    (c"cp437", ENC_8BIT),
    (c"cp737", ENC_8BIT),
    (c"cp775", ENC_8BIT),
    (c"cp850", ENC_8BIT),
    (c"cp852", ENC_8BIT),
    (c"cp855", ENC_8BIT),
    (c"cp857", ENC_8BIT),
    (c"cp860", ENC_8BIT),
    (c"cp861", ENC_8BIT),
    (c"cp862", ENC_8BIT),
    (c"cp863", ENC_8BIT),
    (c"cp865", ENC_8BIT),
    (c"cp866", ENC_8BIT),
    (c"cp869", ENC_8BIT),
    (c"cp874", ENC_8BIT),
    (c"cp932", ENC_DBCS),
    (c"cp936", ENC_DBCS),
    (c"cp949", ENC_DBCS),
    (c"cp950", ENC_DBCS),
    (c"cp1250", ENC_8BIT),
    (c"cp1251", ENC_8BIT),
    // cp1252 is considered to be equal to latin1
    (c"cp1253", ENC_8BIT),
    (c"cp1254", ENC_8BIT),
    (c"cp1255", ENC_8BIT),
    (c"cp1256", ENC_8BIT),
    (c"cp1257", ENC_8BIT),
    (c"cp1258", ENC_8BIT),
    (c"macroman", ENC_8BIT + ENC_MACROMAN),
    (c"hp-roman8", ENC_8BIT),
];

const IDX_LATIN_1: c_int = 0;
const IDX_ISO_2: c_int = 1;
const IDX_ISO_3: c_int = 2;
const IDX_ISO_4: c_int = 3;
const IDX_ISO_5: c_int = 4;
const IDX_ISO_6: c_int = 5;
const IDX_ISO_7: c_int = 6;
const IDX_ISO_8: c_int = 7;
const IDX_ISO_9: c_int = 8;
const IDX_ISO_10: c_int = 9;
const IDX_ISO_11: c_int = 10;
const IDX_ISO_13: c_int = 11;
const IDX_ISO_14: c_int = 12;
const IDX_ISO_15: c_int = 13;
const IDX_UTF8: c_int = 16;
const IDX_UCS2: c_int = 17;
const IDX_UCS2LE: c_int = 18;
const IDX_UTF16: c_int = 19;
const IDX_UTF16BE: c_int = 20;
const IDX_UTF16LE: c_int = 21;
const IDX_UCS4: c_int = 22;
const IDX_UCS4LE: c_int = 23;
const IDX_EUC_JP: c_int = 25;
const IDX_SJIS: c_int = 26;
const IDX_EUC_KR: c_int = 27;
const IDX_EUC_CN: c_int = 28;
const IDX_EUC_TW: c_int = 29;
const IDX_BIG5: c_int = 30;
const IDX_CP932: c_int = 46;
const IDX_CP936: c_int = 47;
const IDX_CP949: c_int = 48;
const IDX_CP950: c_int = 49;
const IDX_MACROMAN: c_int = 58;
const IDX_COUNT: c_int = 60;

/// Aliases for encoding names (`enc_alias_table`), searched in order.
static ENC_ALIAS_TABLE: [(&CStr, c_int); 64] = [
    (c"ansi", IDX_LATIN_1),
    (c"iso-8859-1", IDX_LATIN_1),
    (c"iso-8859", IDX_LATIN_1),
    (c"latin2", IDX_ISO_2),
    (c"latin3", IDX_ISO_3),
    (c"latin4", IDX_ISO_4),
    (c"cyrillic", IDX_ISO_5),
    (c"arabic", IDX_ISO_6),
    (c"greek", IDX_ISO_7),
    (c"hebrew", IDX_ISO_8),
    (c"latin5", IDX_ISO_9),
    (c"turkish", IDX_ISO_9),
    (c"latin6", IDX_ISO_10),
    (c"nordic", IDX_ISO_10),
    (c"thai", IDX_ISO_11),
    (c"latin7", IDX_ISO_13),
    (c"latin8", IDX_ISO_14),
    (c"latin9", IDX_ISO_15),
    (c"utf8", IDX_UTF8),
    (c"unicode", IDX_UCS2),
    (c"ucs2", IDX_UCS2),
    (c"ucs2be", IDX_UCS2),
    (c"ucs-2be", IDX_UCS2),
    (c"ucs2le", IDX_UCS2LE),
    (c"utf16", IDX_UTF16),
    (c"utf16be", IDX_UTF16BE),
    (c"utf-16be", IDX_UTF16BE),
    (c"utf16le", IDX_UTF16LE),
    (c"ucs4", IDX_UCS4),
    (c"ucs4be", IDX_UCS4),
    (c"ucs-4be", IDX_UCS4),
    (c"ucs4le", IDX_UCS4LE),
    (c"utf32", IDX_UCS4),
    (c"utf-32", IDX_UCS4),
    (c"utf32be", IDX_UCS4),
    (c"utf-32be", IDX_UCS4),
    (c"utf32le", IDX_UCS4LE),
    (c"utf-32le", IDX_UCS4LE),
    (c"932", IDX_CP932),
    (c"949", IDX_CP949),
    (c"936", IDX_CP936),
    (c"gbk", IDX_CP936),
    (c"950", IDX_CP950),
    (c"eucjp", IDX_EUC_JP),
    (c"unix-jis", IDX_EUC_JP),
    (c"ujis", IDX_EUC_JP),
    (c"shift-jis", IDX_SJIS),
    (c"pck", IDX_SJIS),
    (c"euckr", IDX_EUC_KR),
    (c"5601", IDX_EUC_KR),
    (c"euccn", IDX_EUC_CN),
    (c"gb2312", IDX_EUC_CN),
    (c"euctw", IDX_EUC_TW),
    (c"japan", IDX_EUC_JP),
    (c"korea", IDX_EUC_KR),
    (c"prc", IDX_EUC_CN),
    (c"zh-cn", IDX_EUC_CN),
    (c"chinese", IDX_EUC_CN),
    (c"zh-tw", IDX_EUC_TW),
    (c"taiwan", IDX_EUC_TW),
    (c"cp950", IDX_BIG5),
    (c"950", IDX_BIG5),
    (c"mac", IDX_MACROMAN),
    (c"mac-roman", IDX_MACROMAN),
];

/// Find encoding "name" in the list of canonical encoding names.
/// Returns -1 if not found.
///
/// # Safety
/// `name` is NUL-terminated.
unsafe fn enc_canon_search(name: *const u8) -> c_int {
    for (i, (n, _)) in ENC_CANON_TABLE.iter().enumerate() {
        // SAFETY: caller contract.
        if unsafe { streq(name, n) } {
            return i as c_int;
        }
    }
    -1
}

/// Search for an encoding alias of "name". Returns -1 when not found.
///
/// # Safety
/// `name` is NUL-terminated.
unsafe fn enc_alias_search(name: *const u8) -> c_int {
    for (n, canon) in ENC_ALIAS_TABLE.iter() {
        // SAFETY: caller contract.
        if unsafe { streq(name, n) } {
            return *canon;
        }
    }
    -1
}

/// Find canonical encoding "name" in the list and return its properties.
/// Returns 0 if not found.
///
/// # Safety
/// `name` is NUL-terminated. C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn enc_canon_props(name: *const c_char) -> c_int {
    let name = name.cast::<u8>();
    // SAFETY: caller contract.
    let i = unsafe { enc_canon_search(name) };
    if i >= 0 {
        return ENC_CANON_TABLE[i as usize].1;
    }
    // SAFETY: caller contract.
    if unsafe { starts_with(name, b"2byte-") } {
        return ENC_DBCS;
    }
    // SAFETY: caller contract.
    if unsafe { starts_with(name, b"8bit-") } || unsafe { starts_with(name, b"iso-8859-") } {
        return ENC_8BIT;
    }
    0
}

/// Return the size of the BOM for the current buffer: 0 (no BOM), 2 (UCS-2
/// or UTF-16), 4 (UCS-4) or 3 (UTF-8).
///
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub extern "C" fn bomb_size() -> c_int {
    let buf: *const c_void = cur_buf().cast();
    // SAFETY: curbuf is valid; b_p_bomb and b_p_bin are ints.
    let bomb = unsafe { rd(field::<c_int>(buf, mo::NVIM_BUF_B_P_BOMB_OFFSET)) };
    // SAFETY: as above.
    let bin = unsafe {
        rd(field::<c_int>(
            buf,
            nvim_sys::nvim_field_offsets::NVIM_BUF_B_P_BIN_OFFSET,
        ))
    };
    let fenc = curbuf_fenc().cast::<u8>();
    let mut n = 0;
    if bomb != 0 && bin == 0 {
        // 'fileencoding' is a NUL-terminated option string.
        let starts = |lit: &[u8]| -> bool {
            // SAFETY: see above.
            unsafe { starts_with(fenc, lit) }
        };
        // SAFETY: see above.
        if unsafe { at(fenc) } == NUL || unsafe { streq(fenc, c"utf-8") } {
            n = 3;
        } else if starts(b"ucs-2") || starts(b"utf-16") {
            n = 2;
        } else if starts(b"ucs-4") {
            n = 4;
        }
    }
    n
}

/// Remove all BOM from "s" by moving remaining text.
///
/// # Safety
/// `s` is a writable NUL-terminated string. C: FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn remove_bom(s: *mut c_char) {
    debug_assert!(!s.is_null());
    let mut p = s.cast::<u8>();
    loop {
        // strchr(p, 0xef)
        loop {
            // SAFETY: p stays inside the NUL-terminated string.
            let c = unsafe { at(p) };
            if c == 0xEF {
                break;
            }
            if c == NUL {
                return;
            }
            p = p.wrapping_add(1);
        }
        // SAFETY: p[0] is 0xEF (not NUL), so p[1] is readable, and p[2] is
        // read only when p[1] is 0xBB (not NUL).
        if unsafe { at(p.wrapping_add(1)) } == 0xBB && unsafe { at(p.wrapping_add(2)) } == 0xBF {
            // SAFETY: p + 3 is inside the string; the move shortens it.
            unsafe { strmove(p, p.wrapping_add(3)) };
        } else {
            p = p.wrapping_add(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Character classes and cell widths

/// Get class of pointer: 0 for blank or NUL, 1 for punctuation, 2 for an
/// alphanumeric word character, >2 for other word characters, including
/// CJK and emoji.
///
/// # Safety
/// `p` points into a NUL-terminated string. C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_get_class(p: *const c_char) -> c_int {
    // SAFETY: caller contract; curbuf's chartab is a valid table.
    unsafe { mb_get_class_tab(p, curbuf_chartab()) }
}

/// # Safety
/// `p` points into a NUL-terminated string; `chartab` is a 256-bit table.
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_get_class_tab(p: *const c_char, chartab: *const u64) -> c_int {
    // SAFETY: caller contract.
    let b0 = unsafe { at(p.cast()) };
    if byte2len(b0) == 1 {
        if b0 == NUL || b0 == b' ' || b0 == TAB {
            return 0;
        }
        // SAFETY: chartab is a valid table (caller contract).
        if unsafe { vim_iswordc_tab(b0 as c_int, chartab) } {
            return 2;
        }
        return 1;
    }
    // SAFETY: caller contract.
    let c = unsafe { ptr2char(p) };
    // SAFETY: caller contract.
    unsafe { utf_class_tab(c, chartab) }
}

fn prop_is_emojilike(prop: &utf8proc_property_t) -> bool {
    let b = prop_boundclass(prop);
    b == BC_EXTENDED_PICTOGRAPHIC || b == BC_REGIONAL_INDICATOR
}

/// For UTF-8 character "c" return 2 for a double-width character, 1 for
/// others. Returns 4 or 6 for an unprintable character. Is only correct for
/// characters >= 0x80. When p_ambw is "double", return 2 for a character
/// with East Asian Width class 'A'(mbiguous).
///
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub extern "C" fn utf_char2cells(c: c_int) -> c_int {
    if c < 0x80 {
        return 1;
    }

    if !isprintc(c) {
        assert!(c <= 0xFFFF);
        // unprintable is displayed either as <xx> or <xxxx>
        return if c > 0xFF { 6 } else { 4 };
    }

    let n = cw_value(c);
    if n != 0 {
        return n;
    }

    let prop = get_property(c);
    if prop_charwidth(prop) == 2 {
        return 2;
    }
    // SAFETY: an option global, main thread.
    let ambw = unsafe { p_ambw };
    // SAFETY: 'ambiwidth' is a NUL-terminated option string.
    if unsafe { at(ambw.cast()) } == b'd' && prop_ambiguous_width(prop) {
        return 2;
    }

    // Characters below 1F000 may be considered single width traditionally,
    // making them double width causes problems.
    // SAFETY: an int option global, main thread.
    let emoji = unsafe { p_emoji };
    if emoji != 0 && c >= 0x1f000 && !prop_ambiguous_width(prop) && prop_is_emojilike(prop) {
        return 2;
    }

    1
}

/// `basechar_cells_impl()` (mbyte.h)
#[inline(always)]
fn basechar_cells(c: CharInfo) -> c_int {
    if c.value < 0 {
        4
    } else if c.value < 0x80 {
        ascii2cells(c.value)
    } else {
        utf_char2cells(c.value)
    }
}

/// `utf_iscomposing_first()` (mbyte.h)
#[inline(always)]
fn iscomposing_first(c: c_int) -> bool {
    // SAFETY: utf8proc_grapheme_break takes any code points.
    c >= 128 && !unsafe { utf8proc_grapheme_break(b' ' as i32, c) }
}

/// `dy_escape_width`
fn escape_width() -> c_int {
    // SAFETY: an int option global, main thread.
    unsafe { nvim_sys::dy_escape_width }
}

/// `utf_ClusterInfo()` (mbyte.h)
///
/// # Safety
/// `cur` describes a character in a NUL-terminated string.
#[inline(always)]
unsafe fn cluster_info(cur: StrCharInfo) -> ClusterInfo {
    // SAFETY: caller contract.
    if unsafe { at(cur.ptr.cast()) } == NUL {
        return ClusterInfo {
            next: cur,
            cells: escape_width(),
            first_compose: false,
        };
    }
    let next = cur.ptr.wrapping_add(cur.chr.len as usize);
    // SAFETY: cur is not NUL, so the byte after it is inside the string.
    let nb = unsafe { at(next.cast()) };
    if nb < 0x80 {
        return ClusterInfo {
            next: StrCharInfo {
                ptr: next,
                chr: CharInfo {
                    value: nb as i32,
                    len: 1,
                },
            },
            cells: basechar_cells(cur.chr),
            first_compose: iscomposing_first(cur.chr.value),
        };
    }
    let mut scratch = c_int::MAX;
    // SAFETY: caller contract; the next byte is >= 0x80.
    unsafe { utf_ClusterInfo_impl(cur, &mut scratch) }
}

/// `utf_ClusterInfo_len()` (mbyte.h)
///
/// # Safety
/// `cur` describes a character followed by `*size - cur.chr.len` readable
/// bytes.
#[inline(always)]
unsafe fn cluster_info_len(cur: StrCharInfo, size: &mut c_int) -> ClusterInfo {
    *size -= cur.chr.len;
    let nextptr = cur.ptr.wrapping_add(cur.chr.len as usize);
    let nextval = if *size == 0 {
        -1
    } else {
        // SAFETY: *size > 0 means the byte is inside the buffer.
        c_int::from(unsafe { at(nextptr.cast()) })
    };
    if nextval < 0x80 {
        return ClusterInfo {
            next: StrCharInfo {
                ptr: nextptr,
                chr: CharInfo {
                    value: nextval,
                    len: 1,
                },
            },
            cells: basechar_cells(cur.chr),
            first_compose: iscomposing_first(cur.chr.value),
        };
    }
    // SAFETY: caller contract.
    unsafe { utf_ClusterInfo_impl(cur, size) }
}

/// Return number of display cells occupied by character at "*p".
/// A TAB is counted as two cells: "^I" or four: "<09>".
///
/// # Safety
/// `p_in` points into a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptr2cells(p_in: *const c_char) -> c_int {
    // SAFETY: caller contract.
    let ci = unsafe { ptr2str_char_info(p_in) };
    // SAFETY: caller contract.
    unsafe { cluster_info(ci) }.cells
}

/// Return the number of display cells character at "*p" occupies. This
/// considers all ASCII bytes to have width "1".
///
/// # Safety
/// `p_in` points into a NUL-terminated string. C: FUNC_ATTR_PURE
/// FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_ptr2cells(p_in: *const c_char) -> c_int {
    debug_assert!(!p_in.is_null());
    // SAFETY: caller contract.
    if unsafe { at(p_in.cast()) } < 0x80 {
        return 1;
    }
    // SAFETY: caller contract.
    unsafe { ptr2cells(p_in) }
}

/// Convert a UTF-8 byte sequence to a character number. Doesn't handle
/// ascii! only multibyte and illegal sequences. ASCII (including NUL) are
/// treated like illegal sequences. Returns a negative value when the
/// sequence is illegal.
///
/// # Safety
/// `p` points to the sequence (see `nvim_sys::mbyte::ptr2char_impl`).
/// C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_ptr2CharInfo_impl(p: *const u8, len: usize) -> i32 {
    debug_assert!(!p.is_null());
    // SAFETY: caller contract.
    unsafe { ptr2char_impl(p, len) }
}

/// Calculate the number of cells occupied by string `str`.
///
/// # Safety
/// `str` is NUL-terminated. C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_string2cells(str: *const c_char) -> c_int {
    debug_assert!(!str.is_null());
    let mut clen: c_int = 0;
    // SAFETY: caller contract.
    let mut ci = unsafe { ptr2str_char_info(str) };
    // SAFETY: ci.ptr stays inside the string (the clusters end at the NUL).
    while unsafe { at(ci.ptr.cast()) } != NUL {
        // SAFETY: as above.
        let cli = unsafe { cluster_info(ci) };
        clen = clen.wrapping_add(cli.cells);
        ci = cli.next;
    }
    clen
}

/// Get the number of cells occupied by string `str` with length `size`.
///
/// # Safety
/// `str` has `size` readable bytes. C: FUNC_ATTR_PURE
/// FUNC_ATTR_NONNULL_ARG(1).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_string2cells_len(str: *const c_char, size: usize) -> c_int {
    debug_assert!(!str.is_null());
    let mut clen: c_int = 0;
    let mut len = size as c_int;
    // SAFETY: caller contract.
    let mut ci = unsafe { ptr2str_char_info_len(str, len) };
    while len > 0 {
        // SAFETY: ci is inside the remaining len bytes.
        let cli = unsafe { cluster_info_len(ci, &mut len) };
        clen = clen.wrapping_add(cli.cells);
        ci = cli.next;
    }
    clen
}

/// Convert a UTF-8 byte sequence to a character number. If the sequence is
/// illegal or truncated by a NUL then the first byte is returned. For an
/// overlong sequence this may return zero.
///
/// # Safety
/// `p_in` points into a NUL-terminated string. C: FUNC_ATTR_PURE
/// FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_ptr2char(p_in: *const c_char) -> c_int {
    debug_assert!(!p_in.is_null());
    // SAFETY: caller contract.
    unsafe { ptr2char(p_in) }
}

/// Convert a UTF-8 byte sequence to a wide character, never reading beyond
/// the first "n" bytes of "s" (`utf_safe_read_char_adv`). Returns 0 at the
/// end, -1 (without advancing) for an illegal or incomplete sequence.
///
/// # Safety
/// `*s` has `*n` readable bytes.
unsafe fn utf_safe_read_char_adv(s: &mut *const u8, n: &mut usize) -> c_int {
    if *n == 0 {
        // end of buffer
        return 0;
    }

    // SAFETY: *n > 0.
    let b0 = unsafe { at(*s) };
    let k = UTF8LEN_TAB_ZERO[b0 as usize];

    if k == 1 {
        // ASCII character or NUL
        *n -= 1;
        *s = s.wrapping_add(1);
        return b0 as c_int;
    }

    if (k as usize) <= *n {
        // We have a multibyte sequence and it isn't truncated by buffer
        // limits so utf_ptr2char() is safe to use. Or the first byte is
        // illegal (k=0), and it's also safe to use utf_ptr2char().
        // SAFETY: as above.
        let c = unsafe { ptr2char((*s).cast()) };

        // On failure, utf_ptr2char() returns the first byte. U+00C3 (C3 83)
        // is the only character equal to its own first byte; k is 2 then, so
        // s[1] is readable.
        // SAFETY: see above.
        if c != b0 as c_int || (c == 0xC3 && unsafe { at(s.wrapping_add(1)) } == 0x83) {
            // byte sequence was successfully decoded
            *s = s.wrapping_add(k as usize);
            *n -= k as usize;
            return c;
        }
    }

    // byte sequence is incomplete or illegal
    -1
}

/// Get character at **pp and advance *pp to the next character.
/// Note: composing characters are skipped!
///
/// # Safety
/// `*pp` points into a NUL-terminated string. C: FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_ptr2char_adv(pp: *mut *const c_char) -> c_int {
    debug_assert!(!pp.is_null());
    // SAFETY: caller contract.
    let p = unsafe { rd(pp) };
    // SAFETY: caller contract.
    let c = unsafe { ptr2char(p) };
    // SAFETY: caller contract.
    let l = unsafe { utfc_ptr2len(p) };
    // SAFETY: caller contract.
    unsafe { wr(pp, p.wrapping_add(l as usize)) };
    c
}

/// Get character at **pp and advance *pp to the next character.
/// Note: composing characters are returned as separate characters.
///
/// # Safety
/// `*pp` points into a NUL-terminated string. C: FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_cptr2char_adv(pp: *mut *const c_char) -> c_int {
    debug_assert!(!pp.is_null());
    // SAFETY: caller contract.
    let p = unsafe { rd(pp) };
    // SAFETY: caller contract.
    let c = unsafe { ptr2char(p) };
    // SAFETY: caller contract.
    let l = unsafe { ptr2len(p) };
    // SAFETY: caller contract.
    unsafe { wr(pp, p.wrapping_add(l as usize)) };
    c
}

/// Check if the character pointed to by "p2" is a composing character when
/// it comes after "p1" (UAX#29 as implemented by utf8proc, except that ASCII
/// always begins a new cluster, plus 'arabicshape' ligatures).
///
/// # Safety
/// `p1` and `p2` point into NUL-terminated strings; `state` is NULL or
/// valid. C: FUNC_ATTR_NONNULL_ARG(1, 2).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_composinglike(
    p1: *const c_char,
    p2: *const c_char,
    state: *mut GraphemeState,
) -> bool {
    debug_assert!(!p1.is_null() && !p2.is_null());
    // SAFETY: caller contract.
    if unsafe { at(p2.cast()) } < 128 {
        return false;
    }
    // SAFETY: caller contract.
    let first = unsafe { ptr2char(p1) };
    // SAFETY: caller contract.
    let second = unsafe { ptr2char(p2) };
    // SAFETY: state is NULL or valid (caller contract).
    if !unsafe { utf8proc_grapheme_break_stateful(first, second, state) } {
        return true;
    }
    arabic_comb(first, second)
}

/// Same as utf_composinglike but operating on UCS-4 values.
///
/// # Safety
/// `state` is NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_iscomposing(c1: c_int, c2: c_int, state: *mut GraphemeState) -> bool {
    // SAFETY: caller contract.
    !unsafe { utf8proc_grapheme_break_stateful(c1, c2, state) } || arabic_comb(c1, c2)
}

/// Get the length of a UTF-8 byte sequence representing a single codepoint:
/// 0 for empty string and 1 for non-UTF-8 byte sequence.
///
/// # Safety
/// `p_in` points into a NUL-terminated string. C: FUNC_ATTR_PURE
/// FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_ptr2len(p_in: *const c_char) -> c_int {
    debug_assert!(!p_in.is_null());
    // SAFETY: caller contract.
    unsafe { ptr2len(p_in) }
}

/// Return length of UTF-8 character, obtained from the first byte. "b"
/// must be between 0 and 255! Returns 1 for an invalid first byte value.
///
/// C: FUNC_ATTR_PURE FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn utf_byte2len(b: c_int) -> c_int {
    debug_assert!((0..=255).contains(&b));
    byte2len(b as u8)
}

/// Get the length of UTF-8 byte sequence "p[size]". Does not include any
/// following composing characters. Returns 1 for "", for an illegal byte
/// sequence; a number > "size" for an incomplete byte sequence. Never
/// returns zero.
///
/// # Safety
/// `p` points to `min(size, len)` readable bytes (at least one).
/// C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_ptr2len_len(p: *const c_char, size: c_int) -> c_int {
    debug_assert!(!p.is_null());
    // SAFETY: caller contract.
    unsafe { ptr2len_len(p, size) }
}

/// Return the number of bytes occupied by a UTF-8 character in a string.
/// This includes following composing characters. Returns zero for NUL.
///
/// # Safety
/// `p` points into a NUL-terminated string. C: FUNC_ATTR_PURE
/// FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utfc_ptr2len(p: *const c_char) -> c_int {
    debug_assert!(!p.is_null());
    let p = p.cast::<u8>();
    // SAFETY: caller contract.
    let b0 = unsafe { at(p) };

    if b0 == NUL {
        return 0;
    }
    // SAFETY: b0 is not NUL, so p[1] is readable.
    if b0 < 0x80 && unsafe { at(p.wrapping_add(1)) } < 0x80 {
        // be quick for ASCII
        return 1;
    }

    // Skip over first UTF-8 char, stopping at a NUL byte.
    // SAFETY: caller contract.
    let mut len = unsafe { ptr2len(p.cast()) };

    // Check for illegal byte.
    if len == 1 && b0 >= 0x80 {
        return 1;
    }

    // Check for composing characters.
    let mut prevlen = 0;
    let mut state: GraphemeState = 0;
    loop {
        let q = p.wrapping_add(len as usize);
        let prev = p.wrapping_add(prevlen as usize);
        // SAFETY: q is at the start of a character or at the NUL.
        if unsafe { at(q) } < 0x80
            // SAFETY: as above; state is a local.
            || !unsafe { utf_composinglike(prev.cast(), q.cast(), &mut state) }
        {
            return len;
        }

        // Skip over composing char.
        prevlen = len;
        // SAFETY: q is not NUL (>= 0x80).
        len += unsafe { ptr2len(q.cast()) };
    }
}

/// Return the number of bytes the UTF-8 encoding of the character at
/// "p[size]" takes. This includes following composing characters. Returns 0
/// for an empty string, 1 for an illegal char or an incomplete sequence.
///
/// # Safety
/// `p` has `size` readable bytes. C: FUNC_ATTR_PURE
/// FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utfc_ptr2len_len(p: *const c_char, size: c_int) -> c_int {
    let p = p.cast::<u8>();
    if size < 1 {
        return 0;
    }
    // SAFETY: size >= 1.
    let b0 = unsafe { at(p) };
    if b0 == NUL {
        return 0;
    }
    // SAFETY: p[1] is read only when size > 1.
    if b0 < 0x80 && (size == 1 || unsafe { at(p.wrapping_add(1)) } < 0x80) {
        // be quick for ASCII
        return 1;
    }

    // Skip over first UTF-8 char, stopping at a NUL byte.
    // SAFETY: caller contract.
    let mut len = unsafe { ptr2len_len(p.cast(), size) };

    // Check for illegal byte and incomplete byte sequence.
    if (len == 1 && b0 >= 0x80) || len > size {
        return 1;
    }

    // Check for composing characters. We can only display a limited amount,
    // but skip all of them (otherwise the cursor would get stuck).
    let mut prevlen = 0;
    let mut state: GraphemeState = 0;
    while len < size {
        let q = p.wrapping_add(len as usize);
        // SAFETY: len < size.
        if unsafe { at(q) } < 0x80 {
            break;
        }

        // Next character length should not go beyond size to ensure that
        // utf_composinglike(...) does not read beyond size.
        // SAFETY: len < size.
        let len_next_char = unsafe { ptr2len_len(q.cast(), size - len) };
        if len_next_char > size - len {
            break;
        }

        let prev = p.wrapping_add(prevlen as usize);
        // SAFETY: both characters are inside size; state is a local.
        if !unsafe { utf_composinglike(prev.cast(), q.cast(), &mut state) } {
            break;
        }

        // Skip over composing char
        prevlen = len;
        len += len_next_char;
    }
    len
}

/// Determine how many bytes certain unicode codepoint will occupy.
///
/// C: FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn utf_char2len(c: c_int) -> c_int {
    char2len(c)
}

/// Convert Unicode character to UTF-8 string, without a NUL. `buf` must
/// have room for at least 6 bytes. Returns the number of bytes (1-6).
///
/// # Safety
/// `buf` has room for 6 bytes. C: FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_char2bytes(c: c_int, buf: *mut c_char) -> c_int {
    debug_assert!(!buf.is_null());
    let buf = buf.cast::<u8>();
    if c < 0x80 {
        // SAFETY: buf has room for at least one byte (caller contract).
        unsafe { put(buf, c as u8) };
        return 1;
    }
    let mut tmp = [0u8; 6];
    let n = char2bytes(c, &mut tmp);
    // Byte by byte: n is 2 to 6, and a memcpy call per character (which a
    // loop compiles to) costs more than the copy itself on this hot path.
    // SAFETY: n >= 2 here and buf has room for n bytes (caller contract).
    unsafe { put(buf, tmp[0]) };
    // SAFETY: as above.
    unsafe { put(buf.wrapping_add(1), tmp[1]) };
    if n > 2 {
        // SAFETY: n >= 3.
        unsafe { put(buf.wrapping_add(2), tmp[2]) };
    }
    if n > 3 {
        // SAFETY: n >= 4.
        unsafe { put(buf.wrapping_add(3), tmp[3]) };
    }
    if n > 4 {
        // SAFETY: n >= 5.
        unsafe { put(buf.wrapping_add(4), tmp[4]) };
    }
    if n > 5 {
        // SAFETY: n == 6.
        unsafe { put(buf.wrapping_add(5), tmp[5]) };
    }
    n
}

/// Return true if "c" is a legacy composing UTF-8 character (category Mn or
/// Me). Returns false for negative values.
///
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub extern "C" fn utf_iscomposing_legacy(c: c_int) -> bool {
    let cat = prop_category(get_property(c)) as u32;
    cat == utf8proc_category_t::UTF8PROC_CATEGORY_MN
        || cat == utf8proc_category_t::UTF8PROC_CATEGORY_ME
}

/// Checks that `c` is alphanumeric per Unicode (category L*, M*, N*).
///
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub extern "C" fn utf_isalnum(c: c_int) -> bool {
    let cat = prop_category(get_property(c)) as i32;
    cat >= utf8proc_category_t::UTF8PROC_CATEGORY_LU as i32
        && cat <= utf8proc_category_t::UTF8PROC_CATEGORY_NO as i32
}

/// Return true for characters that can be displayed in a normal way. Only
/// for characters of 0x100 and above!
///
/// C has an SSE2 version (eight int16 range compares, with `c != 0x70F`
/// outside 0x180B-0xFFFF) and a table version; both reject exactly these
/// code points, and so does this match.
///
/// C: FUNC_ATTR_CONST.
#[unsafe(no_mangle)]
pub extern "C" fn utf_printable(c: c_int) -> bool {
    // 0xd800-0xdfff is reserved for UTF-16, actually illegal.
    !matches!(
        c,
        0x070f
            | 0x180b..=0x180e
            | 0x200b..=0x200f
            | 0x202a..=0x202e
            | 0x2060..=0x206f
            | 0xd800..=0xdfff
            | 0xfeff
            | 0xfff9..=0xfffb
            | 0xfffe..=0xffff
    )
}

/// Get class of a Unicode character: 0 white space, 1 punctuation, 2 or
/// bigger some class of word character.
///
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub extern "C" fn utf_class(c: c_int) -> c_int {
    // SAFETY: curbuf's chartab is a valid 256-bit table.
    unsafe { utf_class_tab(c, curbuf_chartab()) }
}

/// Sorted list of non-overlapping intervals: (first, last, class).
static CLASSES: [(u32, u32, u32); 71] = [
    (0x037e, 0x037e, 1), // Greek question mark
    (0x0387, 0x0387, 1), // Greek ano teleia
    (0x055a, 0x055f, 1), // Armenian punctuation
    (0x0589, 0x0589, 1), // Armenian full stop
    (0x05be, 0x05be, 1),
    (0x05c0, 0x05c0, 1),
    (0x05c3, 0x05c3, 1),
    (0x05f3, 0x05f4, 1),
    (0x060c, 0x060c, 1),
    (0x061b, 0x061b, 1),
    (0x061f, 0x061f, 1),
    (0x066a, 0x066d, 1),
    (0x06d4, 0x06d4, 1),
    (0x0700, 0x070d, 1), // Syriac punctuation
    (0x0964, 0x0965, 1),
    (0x0970, 0x0970, 1),
    (0x0df4, 0x0df4, 1),
    (0x0e4f, 0x0e4f, 1),
    (0x0e5a, 0x0e5b, 1),
    (0x0f04, 0x0f12, 1),
    (0x0f3a, 0x0f3d, 1),
    (0x0f85, 0x0f85, 1),
    (0x104a, 0x104f, 1), // Myanmar punctuation
    (0x10fb, 0x10fb, 1), // Georgian punctuation
    (0x1361, 0x1368, 1), // Ethiopic punctuation
    (0x166d, 0x166e, 1), // Canadian Syl. punctuation
    (0x1680, 0x1680, 0),
    (0x169b, 0x169c, 1),
    (0x16eb, 0x16ed, 1),
    (0x1735, 0x1736, 1),
    (0x17d4, 0x17dc, 1), // Khmer punctuation
    (0x1800, 0x180a, 1), // Mongolian punctuation
    (0x2000, 0x200b, 0), // spaces
    (0x200c, 0x2027, 1), // punctuation and symbols
    (0x2028, 0x2029, 0),
    (0x202a, 0x202e, 1), // punctuation and symbols
    (0x202f, 0x202f, 0),
    (0x2030, 0x205e, 1), // punctuation and symbols
    (0x205f, 0x205f, 0),
    (0x2060, 0x206f, 1),      // punctuation and symbols
    (0x2070, 0x207f, 0x2070), // superscript
    (0x2080, 0x2094, 0x2080), // subscript
    (0x20a0, 0x27ff, 1),      // all kinds of symbols
    (0x2800, 0x28ff, 0x2800), // braille
    (0x2900, 0x2998, 1),      // arrows, brackets, etc.
    (0x29d8, 0x29db, 1),
    (0x29fc, 0x29fd, 1),
    (0x2e00, 0x2e7f, 1), // supplemental punctuation
    (0x3000, 0x3000, 0), // ideographic space
    (0x3001, 0x3020, 1), // ideographic punctuation
    (0x3030, 0x3030, 1),
    (0x303d, 0x303d, 1),
    (0x3040, 0x309f, 0x3040), // Hiragana
    (0x30a0, 0x30ff, 0x30a0), // Katakana
    (0x3300, 0x9fff, 0x4e00), // CJK Ideographs
    (0xac00, 0xd7a3, 0xac00), // Hangul Syllables
    (0xf900, 0xfaff, 0x4e00), // CJK Ideographs
    (0xfd3e, 0xfd3f, 1),
    (0xfe30, 0xfe6b, 1),        // punctuation forms
    (0xff00, 0xff0f, 1),        // half/fullwidth ASCII
    (0xff1a, 0xff20, 1),        // half/fullwidth ASCII
    (0xff3b, 0xff40, 1),        // half/fullwidth ASCII
    (0xff5b, 0xff65, 1),        // half/fullwidth ASCII
    (0x1d000, 0x1d24f, 1),      // Musical notation
    (0x1d400, 0x1d7ff, 1),      // Mathematical Alphanumeric Symbols
    (0x1f000, 0x1f2ff, 1),      // Game pieces; enclosed characters
    (0x1f300, 0x1f9ff, 1),      // Many symbol blocks
    (0x20000, 0x2a6df, 0x4e00), // CJK Ideographs
    (0x2a700, 0x2b73f, 0x4e00), // CJK Ideographs
    (0x2b740, 0x2b81f, 0x4e00), // CJK Ideographs
    (0x2f800, 0x2fa1f, 0x4e00), // CJK Ideographs
];

/// # Safety
/// `chartab` is a 256-bit table. C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_class_tab(c: c_int, chartab: *const u64) -> c_int {
    // First quick check for Latin1 characters, use 'iskeyword'.
    if c < 0x100 {
        if c == b' ' as c_int || c == TAB as c_int || c == NUL as c_int || c == 0xa0 {
            return 0; // blank
        }
        // SAFETY: caller contract.
        if unsafe { vim_iswordc_tab(c, chartab) } {
            return 2; // word character
        }
        return 1; // punctuation
    }

    // emoji
    if prop_is_emojilike(get_property(c)) {
        return 3;
    }

    // binary search in table
    let mut bot: c_int = 0;
    let mut top: c_int = CLASSES.len() as c_int - 1;
    while top >= bot {
        let mid = (bot + top) / 2;
        let (first, last, cls) = CLASSES[mid as usize];
        if last < c as u32 {
            bot = mid + 1;
        } else if first > c as u32 {
            top = mid - 1;
        } else {
            return cls as c_int;
        }
    }

    // most other characters are "word" characters
    2
}

/// # Safety
/// `p` points into a NUL-terminated string. C: FUNC_ATTR_PURE
/// FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_ambiguous_width(p: *const c_char) -> bool {
    let p = p.cast::<u8>();
    // be quick if there is nothing to print or ASCII-only
    // SAFETY: caller contract; p[1] only when p[0] is not NUL.
    if unsafe { at(p) } == NUL || unsafe { at(p.wrapping_add(1)) } == NUL {
        return false;
    }

    // SAFETY: caller contract.
    let info = unsafe { ptr2char_info(p.cast()) };
    if info.value >= 0x80 {
        let prop = get_property(info.value);
        if prop_ambiguous_width(prop) || prop_is_emojilike(prop) {
            return true;
        }
    }

    // check if second sequence is 0xFE0F VS-16 which can turn things into
    // emoji, safe with NUL (no second sequence). Compared byte by byte, so
    // nothing past a mismatch (or the NUL) is read.
    let q = p.wrapping_add(info.len as usize);
    for (i, &b) in [0xEFu8, 0xB8, 0x8F].iter().enumerate() {
        // SAFETY: the bytes before i matched non-NUL bytes.
        if unsafe { at(q.wrapping_add(i)) } != b {
            return false;
        }
    }
    true
}

/// Return the folded-case equivalent of "a", which is a UCS-4 character.
/// Uses full case folding.
///
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub extern "C" fn utf_fold(a: c_int) -> c_int {
    if a < 0x80 {
        // be fast for ASCII
        return if (0x41..=0x5a).contains(&a) {
            a + 32
        } else {
            a
        };
    }

    // utf8proc only does full case folding: keep ß (0xdf) and İ (0x130), as
    // the spell tests rely on it.
    if a == 0xdf || a == 0x130 {
        return a;
    }

    let mut result = [0i32; 1];
    // SAFETY: result has room for the 1 code point that bufsize allows;
    // last_boundclass may be NULL.
    let res = unsafe {
        utf8proc_decompose_char(
            a,
            result.as_mut_ptr(),
            1,
            utf8proc_option_t::UTF8PROC_CASEFOLD,
            null_mut(),
        )
    };
    if res == 1 { result[0] } else { a }
}

/// `cmp_flags` ('casemap')
fn casemap_flags() -> u32 {
    // SAFETY: a plain C global, main thread.
    unsafe { cmp_flags }
}

/// Return the upper-case equivalent of "a", which is a UCS-4 character.
/// Use simple case folding.
#[unsafe(no_mangle)]
pub extern "C" fn mb_toupper(a: c_int) -> c_int {
    let flags = casemap_flags();
    // If 'casemap' contains "keepascii" use ASCII style toupper().
    if a < 128 && (flags & CMP_KEEPASCII) != 0 {
        return if (b'a' as c_int..=b'z' as c_int).contains(&a) {
            a - 32
        } else {
            a
        };
    }

    if (flags & CMP_INTERNAL) == 0 {
        // SAFETY: towupper takes any wint_t.
        return unsafe { towupper(a as u32) } as c_int;
    }

    // For characters below 128 use locale sensitive toupper().
    if a < 128 {
        // SAFETY: glibc's toupper accepts -128..255 and EOF; other negative
        // values reach it exactly as in C.
        return unsafe { toupper(a) };
    }

    // SAFETY: utf8proc takes any code point.
    unsafe { utf8proc_toupper(a) }
}

#[unsafe(no_mangle)]
pub extern "C" fn mb_islower(a: c_int) -> bool {
    mb_toupper(a) != a
}

/// Return the lower-case equivalent of "a", which is a UCS-4 character.
/// Use simple case folding.
#[unsafe(no_mangle)]
pub extern "C" fn mb_tolower(a: c_int) -> c_int {
    let flags = casemap_flags();
    // If 'casemap' contains "keepascii" use ASCII style tolower().
    if a < 128 && (flags & CMP_KEEPASCII) != 0 {
        return if (b'A' as c_int..=b'Z' as c_int).contains(&a) {
            a + 32
        } else {
            a
        };
    }

    if (flags & CMP_INTERNAL) == 0 {
        // SAFETY: towlower takes any wint_t.
        return unsafe { towlower(a as u32) } as c_int;
    }

    // For characters below 128 use locale sensitive tolower().
    if a < 128 {
        // SAFETY: as in mb_toupper.
        return unsafe { tolower(a) };
    }

    // SAFETY: utf8proc takes any code point.
    unsafe { utf8proc_tolower(a) }
}

#[unsafe(no_mangle)]
pub extern "C" fn mb_isupper(a: c_int) -> bool {
    mb_tolower(a) != a
}

/// C: FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn mb_isalpha(a: c_int) -> bool {
    mb_islower(a) || mb_isupper(a)
}

/// # Safety
/// `s1` has `n1` and `s2` has `n2` readable bytes (or less, NUL-terminated).
/// C: FUNC_ATTR_PURE FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_strnicmp(
    s1: *const c_char,
    s2: *const c_char,
    n1: usize,
    n2: usize,
) -> c_int {
    let mut s1 = s1.cast::<u8>();
    let mut s2 = s2.cast::<u8>();
    let (mut n1, mut n2) = (n1, n2);
    let mut c1;
    let mut c2;
    let mut buffer = [0u8; 6];

    loop {
        // SAFETY: caller contract; the reads stay inside n1/n2.
        c1 = unsafe { utf_safe_read_char_adv(&mut s1, &mut n1) };
        // SAFETY: as above.
        c2 = unsafe { utf_safe_read_char_adv(&mut s2, &mut n2) };

        if c1 <= 0 || c2 <= 0 {
            break;
        }

        if c1 == c2 {
            continue;
        }

        let cdiff = utf_fold(c1) - utf_fold(c2);
        if cdiff != 0 {
            return cdiff;
        }
    }

    // some string ended or has an incomplete/illegal character sequence

    if c1 == 0 || c2 == 0 {
        // some string ended. shorter string is smaller
        if c1 == 0 && c2 == 0 {
            return 0;
        }
        return if c1 == 0 { -1 } else { 1 };
    }

    // Continue with bytewise comparison to produce some result that would
    // make comparison operations involving this function transitive. If only
    // one string had an error, compare with the folded version of the other
    // string; folding one character is enough.
    if c1 != -1 && c2 == -1 {
        n1 = char2bytes(utf_fold(c1), &mut buffer) as usize;
        s1 = buffer.as_ptr();
    } else if c2 != -1 && c1 == -1 {
        n2 = char2bytes(utf_fold(c2), &mut buffer) as usize;
        s2 = buffer.as_ptr();
    }

    while n1 > 0 && n2 > 0 {
        // SAFETY: n1/n2 > 0 bound the reads (buffer has n bytes when used).
        let b1 = unsafe { at(s1) };
        // SAFETY: as above.
        let b2 = unsafe { at(s2) };
        if b1 == NUL || b2 == NUL {
            break;
        }
        let cdiff = b1 as c_int - b2 as c_int;
        if cdiff != 0 {
            return cdiff;
        }

        s1 = s1.wrapping_add(1);
        s2 = s2.wrapping_add(1);
        n1 -= 1;
        n2 -= 1;
    }

    // SAFETY: as above.
    if n1 > 0 && unsafe { at(s1) } == NUL {
        n1 = 0;
    }
    // SAFETY: as above.
    if n2 > 0 && unsafe { at(s2) } == NUL {
        n2 = 0;
    }

    if n1 == 0 && n2 == 0 {
        return 0;
    }
    if n1 == 0 { -1 } else { 1 }
}

/// Code point at `q` (a sequence of `clen` bytes), or its first byte for an
/// invalid one: we only care whether the char fits in the BMP or not.
///
/// # Safety
/// `q` points to a readable byte, inside a string (C reads as utf_ptr2char).
unsafe fn char_or_byte(q: *const c_char, clen: usize) -> c_int {
    if clen > 1 {
        // SAFETY: caller contract.
        unsafe { ptr2char(q) }
    } else {
        // SAFETY: caller contract.
        unsafe { at(q.cast()) as c_int }
    }
}

/// Measure the length of a string in corresponding UTF-32 and UTF-16
/// units. Invalid UTF-8 bytes, or embedded surrogates, count as one code
/// point/unit each. The out parameters are incremented.
///
/// # Safety
/// `s` has `len` readable bytes; the out pointers are valid.
/// C: FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_utflen(
    s: *const c_char,
    len: usize,
    codepoints: *mut usize,
    codeunits: *mut usize,
) {
    debug_assert!(!s.is_null() && !codepoints.is_null() && !codeunits.is_null());
    let mut count: usize = 0;
    let mut extra: usize = 0;
    let mut i = 0;
    while i < len {
        let q = s.wrapping_add(i);
        // SAFETY: i < len.
        let clen = unsafe { ptr2len_len(q, (len - i) as c_int) } as usize;
        // NB: gets the byte value of invalid sequence bytes.
        // SAFETY: i < len.
        let c = unsafe { char_or_byte(q, clen) };
        count += 1;
        if c > 0xFFFF {
            extra += 1;
        }
        i += clen;
    }
    // SAFETY: caller contract.
    let cp = unsafe { rd(codepoints) };
    // SAFETY: caller contract.
    unsafe { wr(codepoints, cp + count) };
    // SAFETY: caller contract.
    let cu = unsafe { rd(codeunits) };
    // SAFETY: caller contract.
    unsafe { wr(codeunits, cu + count + extra) };
}

/// # Safety
/// `s` has `len` readable bytes. C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_utf_index_to_bytes(
    s: *const c_char,
    len: usize,
    index: usize,
    use_utf16_units: bool,
) -> isize {
    debug_assert!(!s.is_null());
    let mut count: usize = 0;
    if index == 0 {
        return 0;
    }
    let mut i = 0;
    while i < len {
        let q = s.wrapping_add(i);
        // SAFETY: i < len.
        let clen = unsafe { ptr2len_len(q, (len - i) as c_int) } as usize;
        // NB: gets the byte value of invalid sequence bytes.
        // SAFETY: i < len.
        let c = unsafe { char_or_byte(q, clen) };
        count += 1;
        if use_utf16_units && c > 0xFFFF {
            count += 1;
        }
        if count >= index {
            // "clen" can exceed the remaining bytes for an incomplete
            // sequence at the end of the string, so clamp to "len".
            return (i + clen).min(len) as isize;
        }
        i += clen;
    }
    -1
}

/// Version of strnicmp() that handles multi-byte characters.
///
/// # Safety
/// As `utf_strnicmp`. C: FUNC_ATTR_PURE FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_strnicmp(s1: *const c_char, s2: *const c_char, nn: usize) -> c_int {
    // SAFETY: caller contract.
    unsafe { utf_strnicmp(s1, s2, nn, nn) }
}

/// Compare strings case-insensitively.
///
/// # Safety
/// `s1`, `s2` are NUL-terminated. C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL
/// FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_stricmp(s1: *const c_char, s2: *const c_char) -> c_int {
    debug_assert!(!s1.is_null() && !s2.is_null());
    // SAFETY: caller contract.
    unsafe { mb_strnicmp(s1, s2, MAXCOL) }
}

/// "g8": show bytes of the UTF-8 char under the cursor.
///
/// # Safety
/// Main thread; curwin/curbuf are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn show_utf8() {
    // Get the byte length of the char under the cursor, including composing
    // characters.
    // SAFETY: the cursor line is a NUL-terminated string.
    let line = unsafe { get_cursor_pos_ptr() }.cast::<u8>();
    // SAFETY: as above.
    let len = unsafe { utfc_ptr2len(line.cast()) };
    if len == 0 {
        // SAFETY: a NUL-terminated literal.
        unsafe { msg(c"NUL".as_ptr(), 0) };
        return;
    }

    let iobuff = (&raw mut IObuff).cast::<u8>();
    let mut rlen: usize = 0;
    let mut clen = 0;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for i in 0..len as usize {
        if clen == 0 {
            // start of (composing) character, get its length
            if i > 0 {
                // STRCPY(IObuff + rlen, "+ "); rlen <= IOSIZE - 20 here.
                for (k, &b) in b"+ \0".iter().enumerate() {
                    // SAFETY: rlen + 3 < IOSIZE; main thread only.
                    unsafe { put(iobuff.wrapping_add(rlen + k), b) };
                }
                rlen += 2;
            }
            // SAFETY: i < len: inside the line.
            clen = unsafe { ptr2len(line.wrapping_add(i).cast()) };
        }
        assert!(IOSIZE_ > rlen);
        // snprintf(IObuff + rlen, IOSIZE - rlen, "%02x ", ...): at least 18
        // bytes are left, so it is never cut.
        // SAFETY: i < len.
        let b = unsafe { at(line.wrapping_add(i)) };
        let b = if b == NL { NUL } else { b }; // NUL is stored as NL
        for (k, &h) in [HEX[(b >> 4) as usize], HEX[(b & 0xF) as usize], b' ', NUL]
            .iter()
            .enumerate()
        {
            // SAFETY: rlen + 4 <= IOSIZE; main thread only.
            unsafe { put(iobuff.wrapping_add(rlen + k), h) };
        }
        clen -= 1;
        rlen += 3;
        if rlen > IOSIZE_ - 20 {
            break;
        }
    }

    // SAFETY: IObuff is NUL-terminated.
    unsafe { msg(iobuff.cast(), 0) };
}

/// True if boundclass `b` always starts a new cluster regardless of what's
/// before (false negatives are allowed).
fn always_break(b: u32) -> bool {
    b == BC_CONTROL
}

/// True if bc2 always starts a cluster after bc1 (false negatives are
/// allowed).
fn always_break_two(bc1: u32, bc2: u32, icb1: u32, icb2: u32) -> bool {
    // GB9c may join a consonant after a linker and intervening Extend
    // characters.
    let indic_context = icb2 == ICB_CONSONANT && (icb1 == ICB_LINKER || icb1 == ICB_EXTEND);
    // don't check for BOUNDCLASS_CONTROL for bc2 as it either has been
    // checked by "always_break" on first iteration or when it was bc1 in the
    // previous iteration
    (bc1 != BC_PREPEND && bc2 == BC_OTHER && !indic_context)
        || (BC_CR..=BC_CONTROL).contains(&bc1)
        || (bc2 == BC_EXTENDED_PICTOGRAPHIC && (bc1 == BC_OTHER || bc1 == BC_EXTENDED_PICTOGRAPHIC))
}

/// Return offset from "p" to the start of a character, including composing
/// characters. "base" must be the start of the string, which must be NUL
/// terminated. If "p" points to the NUL at the end of the string return 0.
/// Returns 0 when already at the first byte of a character.
///
/// # Safety
/// `p_in` points into the NUL-terminated string that starts at `base_in`.
/// C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ARG(2).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_head_off(base_in: *const c_char, p_in: *const c_char) -> c_int {
    debug_assert!(!p_in.is_null());
    let base = base_in.cast::<u8>();
    let p = p_in.cast::<u8>();
    // All reads below are between base and the NUL (caller contract).
    // SAFETY: caller contract.
    if unsafe { at(p) } < 0x80 {
        // be quick for ASCII
        return 0;
    }

    let mut start = p;

    // move start to the first byte of this codepoint
    // might stop on a continuation byte if overlong, handled by
    // utf_ptr2CharInfo_impl
    // SAFETY: start > base is checked before the read.
    while start > base && is_trail_byte(unsafe { at(start) }) && diff(p, start) < 6 {
        start = start.wrapping_sub(1);
    }

    // SAFETY: start is inside the string.
    let last_len = UTF8LEN_TAB[unsafe { at(start) } as usize];
    // SAFETY: start is a byte >= 0x80 inside the string, followed by at least
    // the NUL.
    let mut cur_code = unsafe { ptr2char_impl(start, last_len as usize) };
    if cur_code < 0 || diff(p, start) >= last_len as isize {
        return 0; // p must be part of an illegal sequence
    }
    let safe_end = start.wrapping_add(last_len as usize);

    let mut cur_prop = get_property(cur_code);
    if always_break(prop_boundclass(cur_prop)) || start == base {
        return diff(p, start) as c_int;
    }

    // backtrack to find the start of a cluster. we might go too far, checked
    // in the next loop
    let mut cur_pos = start;
    let p_start = start;

    loop {
        // SAFETY: start > base here, so start[-1] is inside the string.
        if unsafe { at(start.wrapping_sub(1)) } == NUL {
            break;
        }

        start = start.wrapping_sub(1);
        // SAFETY: as above.
        if unsafe { at(start) } < 0x80 {
            // stop on ascii, we are done
            break;
        }

        // SAFETY: start > base is checked before each read.
        while start > base && is_trail_byte(unsafe { at(start) }) && diff(cur_pos, start) < 6 {
            start = start.wrapping_sub(1);
        }

        // SAFETY: start is inside the string.
        let prev_len = UTF8LEN_TAB[unsafe { at(start) } as usize] as c_int;
        // SAFETY: start is a byte >= 0x80 followed by more of the string.
        let prev_code = unsafe { ptr2char_impl(start, prev_len as usize) };
        if prev_code < 0 || (prev_len as isize) < diff(cur_pos, start) {
            start = cur_pos; // start at valid sequence after invalid bytes
            break;
        }

        let prev_prop = get_property(prev_code);
        if always_break_two(
            prop_boundclass(prev_prop),
            prop_boundclass(cur_prop),
            prop_indic_conjunct_break(prev_prop),
            prop_indic_conjunct_break(cur_prop),
        ) && !arabic_comb(prev_code, cur_code)
        {
            start = cur_pos; // prev_code cannot be a part of this cluster
            break;
        } else if start == base {
            break;
        }
        cur_pos = start;
        cur_prop = prev_prop;
        cur_code = prev_code;
    }

    // hot path: we are already on the first codepoint of a sequence
    if start == p_start && last_len as isize > diff(p, start) {
        return diff(p, start) as c_int;
    }

    let mut q = start;
    while q < p {
        // don't need to find end of cluster. once we reached the codepoint of
        // p, we are done
        // SAFETY: q..safe_end is inside the string.
        let len = unsafe { utfc_ptr2len_len(q.cast(), diff(safe_end, q) as c_int) };

        if q.wrapping_add(len as usize) > p {
            return diff(p, q) as c_int;
        }

        q = q.wrapping_add(len as usize);
    }

    0
}

/// The cluster that starts at `base` (whose next byte is >= 0x80): its cell
/// width, and the character after it. `*max_len` limits the bytes read after
/// `base`'s first character and is decremented.
///
/// # Safety
/// `base` describes a character followed by `*max_len` readable bytes (or a
/// NUL-terminated string). Its next byte is >= 0x80 and `*max_len > 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_ClusterInfo_impl(
    base: StrCharInfo,
    max_len: *mut c_int,
) -> ClusterInfo {
    // SAFETY: caller contract.
    let max_len = unsafe { &mut *max_len };
    let mut cells = basechar_cells(base.chr);
    let first_compose = iscomposing_first(base.chr.value);

    let mut prev_code = base.chr.value;
    let mut next = base.ptr.wrapping_add(base.chr.len as usize).cast::<u8>();
    let mut state: GraphemeState = 0;
    // SAFETY: caller contract.
    assert!(unsafe { at(next) } >= 0x80 && *max_len > 0);
    let mut cluster_len = base.chr.len;

    // SAFETY: an int option global, main thread.
    let emoji = unsafe { p_emoji };
    let mut check_emoji =
        cells == 1 && emoji != 0 && prop_is_emojilike(get_property(base.chr.value));

    loop {
        // SAFETY: next is inside the buffer (*max_len > 0, or a NUL-terminated
        // string).
        let next_len = UTF8LEN_TAB[unsafe { at(next) } as usize];
        if next_len as c_int > *max_len {
            return ClusterInfo {
                next: StrCharInfo {
                    ptr: next.cast(),
                    chr: CharInfo { value: -1, len: 1 },
                },
                cells,
                first_compose,
            };
        }

        // SAFETY: next_len bytes are inside the buffer.
        let next_code = unsafe { ptr2char_impl(next, next_len as usize) };
        // SAFETY: state is a local.
        if next_code < 0 || !unsafe { utf_iscomposing(prev_code, next_code, &mut state) } {
            return ClusterInfo {
                next: StrCharInfo {
                    ptr: next.cast(),
                    chr: CharInfo {
                        value: next_code,
                        len: if next_code < 0 { 1 } else { next_len as c_int },
                    },
                },
                cells,
                first_compose,
            };
        }

        if check_emoji {
            if next_code == 0xFE0F {
                cells = 2;
            }
            check_emoji = false;
        }

        cluster_len += next_len as c_int;
        // A SpacingMark does not break the cluster (UAX#29 GB9a) but has
        // positive advance width (Unicode core spec D55), so it needs a cell
        // of its own; so do the halfwidth katakana voiced sound marks.
        // Too many places assume an ASCII lead byte is never double width.
        if cells == 1
            && (prop_boundclass(get_property(next_code)) == BC_SPACINGMARK
                || (next_code & !1) == 0xFF9E)
            && base.chr.len != 1
            && cluster_len < MAX_SCHAR_SIZE - 1 - first_compose as c_int
        {
            cells = 2;
        }

        prev_code = next_code;
        next = next.wrapping_add(next_len as usize);
        *max_len -= next_len as c_int;
        if *max_len > 0 {
            // SAFETY: *max_len > 0 means next is inside the buffer.
            let v = unsafe { at(next) };
            if v < 0x80 {
                return ClusterInfo {
                    next: StrCharInfo {
                        ptr: next.cast(),
                        chr: CharInfo {
                            value: v as i32,
                            len: 1,
                        },
                    },
                    cells,
                    first_compose,
                };
            }
        }
    }
}

/// Whether space is NOT allowed before/after 'c'.
///
/// C: FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn utf_eat_space(cc: c_int) -> bool {
    (0x2000..=0x206F).contains(&cc) // General punctuations
        || (0x2e00..=0x2e7f).contains(&cc) // Supplemental punctuations
        || (0x3000..=0x303f).contains(&cc) // CJK symbols and punctuations
        || (0xff01..=0xff0f).contains(&cc) // Full width ASCII punctuations
        || (0xff1a..=0xff20).contains(&cc) // ..
        || (0xff3b..=0xff40).contains(&cc) // ..
        || (0xff5b..=0xff65).contains(&cc) // ..
}

/// The binary search of utf_allow_break_before/after, kept as in C: it
/// moves `last` to `mid - 1` and checks only `table[first]` at the end.
fn not_in_punct_table(table: &[c_int], cc: c_int) -> bool {
    let mut first: c_int = 0;
    let mut last: c_int = table.len() as c_int - 1;

    while first < last {
        let mid = (first + last) / 2;

        if cc == table[mid as usize] {
            return false;
        } else if cc > table[mid as usize] {
            first = mid + 1;
        } else {
            last = mid - 1;
        }
    }

    cc != table[first as usize]
}

/// Whether line break is allowed before "cc".
///
/// C: FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn utf_allow_break_before(cc: c_int) -> bool {
    static BOL_PROHIBITION_PUNCT: [c_int; 43] = [
        b'!' as c_int,
        b'%' as c_int,
        b')' as c_int,
        b',' as c_int,
        b':' as c_int,
        b';' as c_int,
        b'>' as c_int,
        b'?' as c_int,
        b']' as c_int,
        b'}' as c_int,
        0x2019, // ’ right single quotation mark
        0x201d, // ” right double quotation mark
        0x2020, // † dagger
        0x2021, // ‡ double dagger
        0x2026, // … horizontal ellipsis
        0x2030, // ‰ per mille sign
        0x2031, // ‱ per the thousand sign
        0x203c, // ‼ double exclamation mark
        0x2047, // ⁇ double question mark
        0x2048, // ⁈ question exclamation mark
        0x2049, // ⁉ exclamation question mark
        0x2103, // ℃ degree celsius
        0x2109, // ℉ degree fahrenheit
        0x3001, // 、 ideographic comma
        0x3002, // 。 ideographic full stop
        0x3009, // 〉 right angle bracket
        0x300b, // 》 right double angle bracket
        0x300d, // 」 right corner bracket
        0x300f, // 』 right white corner bracket
        0x3011, // 】 right black lenticular bracket
        0x3015, // 〕 right tortoise shell bracket
        0x3017, // 〗 right white lenticular bracket
        0x3019, // 〙 right white tortoise shell bracket
        0x301b, // 〛 right white square bracket
        0xff01, // ！ fullwidth exclamation mark
        0xff09, // ） fullwidth right parenthesis
        0xff0c, // ， fullwidth comma
        0xff0e, // ． fullwidth full stop
        0xff1a, // ： fullwidth colon
        0xff1b, // ； fullwidth semicolon
        0xff1f, // ？ fullwidth question mark
        0xff3d, // ］ fullwidth right square bracket
        0xff5d, // ｝ fullwidth right curly bracket
    ];
    not_in_punct_table(&BOL_PROHIBITION_PUNCT, cc)
}

/// Whether line break is allowed after "cc".
///
/// C: FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn utf_allow_break_after(cc: c_int) -> bool {
    static EOL_PROHIBITION_PUNCT: [c_int; 19] = [
        b'(' as c_int,
        b'<' as c_int,
        b'[' as c_int,
        b'`' as c_int,
        b'{' as c_int,
        // 0x2014,  // — em dash
        0x2018, // ‘ left single quotation mark
        0x201c, // “ left double quotation mark
        // 0x2053,  // ～ swung dash
        0x3008, // 〈 left angle bracket
        0x300a, // 《 left double angle bracket
        0x300c, // 「 left corner bracket
        0x300e, // 『 left white corner bracket
        0x3010, // 【 left black lenticular bracket
        0x3014, // 〔 left tortoise shell bracket
        0x3016, // 〖 left white lenticular bracket
        0x3018, // 〘 left white tortoise shell bracket
        0x301a, // 〚 left white square bracket
        0xff08, // （ fullwidth left parenthesis
        0xff3b, // ［ fullwidth left square bracket
        0xff5b, // ｛ fullwidth left curly bracket
    ];
    not_in_punct_table(&EOL_PROHIBITION_PUNCT, cc)
}

/// Whether line break is allowed between "cc" and "ncc".
///
/// C: FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn utf_allow_break(cc: c_int, ncc: c_int) -> bool {
    // don't break between two-letter punctuations (em dash, horizontal
    // ellipsis)
    if cc == ncc && (cc == 0x2014 || cc == 0x2026) {
        return false;
    }
    utf_allow_break_after(cc) && utf_allow_break_before(ncc)
}

/// Copy a character, advancing the pointers.
///
/// # Safety
/// `*fp` points into a NUL-terminated string; `*tp` has room for the
/// character. C: FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_copy_char(fp: *mut *const c_char, tp: *mut *mut c_char) {
    debug_assert!(!fp.is_null() && !tp.is_null());
    // SAFETY: caller contract.
    let f = unsafe { rd(fp) };
    // SAFETY: caller contract.
    let t = unsafe { rd(tp) };
    // SAFETY: caller contract.
    let l = unsafe { utfc_ptr2len(f) } as usize;
    // SAFETY: caller contract; memmove semantics.
    unsafe { core::ptr::copy(f, t, l) };
    // SAFETY: caller contract.
    unsafe { wr(tp, t.wrapping_add(l)) };
    // SAFETY: caller contract.
    unsafe { wr(fp, f.wrapping_add(l)) };
}

/// Return the offset from "p" to the first byte of a character. When "p" is
/// at the start of a character 0 is returned, otherwise the offset to the
/// next character. Can start anywhere in a stream of bytes.
///
/// # Safety
/// As `utf_head_off`. C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ARG(2).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_off_next(base: *const c_char, p: *const c_char) -> c_int {
    // SAFETY: caller contract.
    let head_off = unsafe { utf_head_off(base, p) };

    if head_off == 0 {
        return 0;
    }

    // SAFETY: p - head_off is the start of the character, inside the string.
    unsafe { utfc_ptr2len(p.wrapping_sub(head_off as usize)) - head_off }
}

/// Returns the offset in bytes from "p_in" to the first and one-past-end
/// bytes of the codepoint it points to. "p_len" limits number of bytes
/// after "p_in". Counts individual codepoints of composed characters
/// separately.
///
/// # Safety
/// `base..p_in + p_len` is readable (or NUL-terminated).
/// C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_cp_bounds_len(
    base: *const c_char,
    p_in: *const c_char,
    p_len: c_int,
) -> CharBoundsOff {
    assert!(base <= p_in && p_len > 0);
    let b = base.cast::<u8>();
    let p = p_in.cast::<u8>();
    // SAFETY: caller contract (every read is inside base..p + p_len).
    if unsafe { at(p) } < 0x80 {
        // be quick for ASCII
        return CharBoundsOff {
            begin_off: 0,
            end_off: 1,
        };
    }

    let max_first_off = -((diff(p, b) as c_int).min(MB_MAXCHAR - 1));
    let mut first_off: c_int = 0;
    // SAFETY: first_off never goes below -(p - base).
    while is_trail_byte(unsafe { at(p.wrapping_offset(first_off as isize)) }) {
        if first_off == max_first_off {
            // failed to find first byte
            return CharBoundsOff {
                begin_off: 0,
                end_off: 1,
            };
        }
        first_off -= 1;
    }

    // SAFETY: as above.
    let lead = unsafe { at(p.wrapping_offset(first_off as isize)) };
    let max_end_off = UTF8LEN_TAB[lead as usize] as c_int + first_off;
    if max_end_off <= 0 || max_end_off > p_len {
        // illegal or incomplete sequence
        return CharBoundsOff {
            begin_off: 0,
            end_off: 1,
        };
    }

    for end_off in 1..max_end_off {
        // SAFETY: end_off < max_end_off <= p_len.
        if !is_trail_byte(unsafe { at(p.wrapping_add(end_off as usize)) }) {
            // not enough trail bytes
            return CharBoundsOff {
                begin_off: 0,
                end_off: 1,
            };
        }
    }

    CharBoundsOff {
        begin_off: (-first_off) as i8,
        end_off: max_end_off as i8,
    }
}

/// As `utf_cp_bounds_len` for a NUL-terminated stream.
///
/// # Safety
/// `p_in` points into the NUL-terminated string that starts at `base`.
/// C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_cp_bounds(base: *const c_char, p_in: *const c_char) -> CharBoundsOff {
    // SAFETY: caller contract.
    unsafe { utf_cp_bounds_len(base, p_in, c_int::MAX) }
}

/// A `vimconv_T` with no conversion (`MBYTE_NONE_CONV`).
fn none_conv() -> vimconv_T {
    vimconv_T {
        vc_type: CONV_NONE,
        vc_factor: 1,
        vc_fd: null_mut(),
        vc_fail: false,
    }
}

/// Find the next illegal byte sequence.
///
/// # Safety
/// Main thread; curwin/curbuf are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_find_illegal() {
    let cursor = curwin_cursor();
    // SAFETY: curwin is valid (main thread); likewise for every cursor
    // read and write below.
    let pos = unsafe { rd(cursor) };
    let mut vimconv = none_conv();
    let mut tofree: *mut c_char = null_mut();

    let fenc = curbuf_fenc();
    // SAFETY: 'fileencoding' is a NUL-terminated option string.
    if unsafe { enc_canon_props(fenc) } & ENC_8BIT != 0 {
        // 'encoding' is "utf-8" but we are editing a 8-bit encoded file,
        // possibly a utf-8 file with illegal bytes. Setup for conversion
        // from utf-8 to 'fileencoding'.
        // SAFETY: an option global, main thread.
        let enc = unsafe { p_enc };
        // SAFETY: p_enc and fenc are NUL-terminated option strings.
        unsafe { convert_setup(&mut vimconv, enc, fenc) };
    }

    // SAFETY: see above.
    let mut cur = unsafe { rd(cursor) };
    cur.coladd = 0;
    // SAFETY: see above.
    unsafe { wr(cursor, cur) };
    let found = 'outer: loop {
        // SAFETY: the cursor line is a NUL-terminated string.
        let mut p = unsafe { get_cursor_pos_ptr() };
        if vimconv.vc_type != CONV_NONE {
            // SAFETY: tofree is NULL or our allocation.
            unsafe { xfree(tofree.cast()) };
            // SAFETY: p is NUL-terminated; vimconv was set up.
            tofree = unsafe { string_convert(&vimconv, p, null_mut()) };
            if tofree.is_null() {
                break false;
            }
            p = tofree;
        }

        loop {
            // SAFETY: p walks a NUL-terminated string.
            let b = unsafe { at(p.cast()) };
            if b == NUL {
                break;
            }
            // Illegal means that there are not enough trail bytes (checked by
            // utf_ptr2len()) or too many of them (overlong sequence).
            // SAFETY: as above.
            let mut len = unsafe { ptr2len(p) };
            // SAFETY: as above (only read when b >= 0x80 and len != 1).
            if b >= 0x80 && (len == 1 || char2len(unsafe { ptr2char(p) }) != len) {
                if vimconv.vc_type == CONV_NONE {
                    // SAFETY: the line is unchanged; p is inside it.
                    let start = unsafe { get_cursor_pos_ptr() };
                    // SAFETY: see above.
                    let mut cur = unsafe { rd(cursor) };
                    cur.col += diff(p, start) as c_int;
                    // SAFETY: see above.
                    unsafe { wr(cursor, cur) };
                } else {
                    len = diff(p, tofree) as c_int;
                    // SAFETY: the cursor line is a NUL-terminated string.
                    let mut q = unsafe { get_cursor_pos_ptr() };
                    loop {
                        // SAFETY: q walks the cursor line.
                        if unsafe { at(q.cast()) } == NUL {
                            break;
                        }
                        let go = len > 0;
                        len -= 1;
                        if !go {
                            break;
                        }
                        // SAFETY: as above.
                        let l = unsafe { ptr2len(q) };
                        // SAFETY: see above.
                        let mut cur = unsafe { rd(cursor) };
                        cur.col += l;
                        // SAFETY: see above.
                        unsafe { wr(cursor, cur) };
                        q = q.wrapping_add(l as usize);
                    }
                }
                let curswant = field::<bool>(cur_win().cast(), mo::NVIM_WIN_W_SET_CURSWANT_OFFSET);
                // SAFETY: curwin is valid; w_set_curswant is a bool.
                unsafe { wr(curswant, true) };
                break 'outer true;
            }
            p = p.wrapping_add(len as usize);
        }
        let line_count = field::<i32>(
            cur_buf().cast(),
            nvim_sys::nvim_field_offsets::NVIM_BUF_B_ML_LINE_COUNT_OFFSET,
        );
        // SAFETY: curbuf is valid; b_ml.ml_line_count is a linenr_T.
        let line_count = unsafe { rd(line_count) };
        // SAFETY: see above.
        let mut cur = unsafe { rd(cursor) };
        if cur.lnum == line_count {
            break false;
        }
        cur.lnum += 1;
        cur.col = 0;
        // SAFETY: see above.
        unsafe { wr(cursor, cur) };
    };

    if !found {
        // didn't find it: don't move and beep
        // SAFETY: see above.
        unsafe { wr(cursor, pos) };
        // SAFETY: plain C call on the main thread.
        unsafe { beep_flush() };
    }

    // theend:
    // SAFETY: tofree is NULL or our allocation.
    unsafe { xfree(tofree.cast()) };
    // SAFETY: vimconv is ours; NULL names reset it.
    unsafe { convert_setup(&mut vimconv, null_mut(), null_mut()) };
}

/// Returns true if string "s" is a valid utf-8 string. When "end" is NULL
/// stop at the first NUL. Otherwise stop at "end".
///
/// # Safety
/// `s` is NUL-terminated, or `end` is not NULL and `s..end` is readable.
/// C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ARG(1).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn utf_valid_string(s: *const c_char, end: *const c_char) -> bool {
    debug_assert!(!s.is_null());
    let mut p = s.cast::<u8>();
    let end = end.cast::<u8>();

    // The reads stay before end or the NUL (a trail byte check stops at the
    // NUL), as in C.
    loop {
        if end.is_null() {
            // SAFETY: see above.
            if unsafe { at(p) } == NUL {
                break;
            }
        } else if p >= end {
            break;
        }
        // SAFETY: see above.
        let mut l = UTF8LEN_TAB_ZERO[unsafe { at(p) } as usize];
        if l == 0 {
            return false; // invalid lead byte
        }
        if !end.is_null() && p.wrapping_add(l as usize) > end {
            return false; // incomplete byte sequence
        }
        p = p.wrapping_add(1);
        loop {
            l -= 1;
            if l == 0 {
                break;
            }
            // SAFETY: see above.
            let b = unsafe { at(p) };
            p = p.wrapping_add(1);
            if !is_trail_byte(b) {
                return false; // invalid trail byte
            }
        }
    }
    true
}

/// If the cursor moves on an trail byte, set the cursor on the lead byte.
/// Thus it moves left if necessary.
///
/// # Safety
/// Main thread; curwin/curbuf are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_adjust_cursor() {
    // SAFETY: curbuf and curwin's cursor are valid.
    unsafe { mark_mb_adjustpos(cur_buf(), curwin_cursor()) };
}

/// Checks and adjusts cursor column. Not mode-dependent.
///
/// # Safety
/// `win_` is a valid `win_T *`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_check_adjust_col(win_: *mut c_void) {
    let cursor = field::<pos_T>(win_, mo::NVIM_WIN_W_CURSOR_OFFSET);
    // SAFETY: win is valid (caller contract), likewise below.
    let mut cur = unsafe { rd(cursor) };
    let oldcol = cur.col;

    // Column 0 is always valid.
    if oldcol == 0 {
        return;
    }
    let w_buffer = field::<*mut buf_T>(
        win_,
        nvim_sys::nvim_digraph_offsets::NVIM_WIN_W_BUFFER_OFFSET,
    );
    // SAFETY: see above.
    let buf = unsafe { rd(w_buffer) };
    // SAFETY: the cursor line exists in the window's buffer.
    let p = unsafe { ml_get_buf(buf, cur.lnum) }.cast::<u8>();
    // SAFETY: lines are NUL-terminated.
    let len = unsafe { cstrlen(p) } as c_int;

    // Empty line or invalid column?
    if len == 0 || oldcol < 0 {
        cur.col = 0;
    } else {
        // Cursor column too big for line?
        if oldcol > len {
            cur.col = len - 1;
        }
        // Move the cursor to the head byte.
        // SAFETY: col is inside the line.
        cur.col -= unsafe { utf_head_off(p.cast(), p.wrapping_add(cur.col as usize).cast()) };
    }
    // SAFETY: see above.
    unsafe { wr(cursor, cur) };

    // Reset `coladd` when the cursor would be on the right half of a
    // double-wide character.
    let q = p.wrapping_add(cur.col as usize);
    // SAFETY: q is inside the line (at most its NUL).
    if cur.coladd == 1 && unsafe { at(q) } != TAB && isprintc(unsafe { ptr2char(q.cast()) })
        // SAFETY: as above.
        && unsafe { ptr2cells(q.cast()) } > 1
    {
        cur.coladd = 0;
        // SAFETY: see above.
        unsafe { wr(cursor, cur) };
    }
}

/// Returns a pointer to the character before "*p", if there is one.
///
/// # Safety
/// `p` points into the NUL-terminated string that starts at `line`.
/// C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_prevptr(line: *mut c_char, p: *mut c_char) -> *mut c_char {
    let mut p = p;
    if p > line {
        // MB_PTR_BACK(line, p)
        // SAFETY: p - 1 is inside the string.
        let off = unsafe { utf_head_off(line, p.wrapping_sub(1)) };
        p = p.wrapping_sub(off as usize + 1);
    }
    p
}

/// Return the character length of "str". Each multi-byte character (with
/// following composing characters) counts as one.
///
/// # Safety
/// `str` is NULL or NUL-terminated. C: FUNC_ATTR_PURE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_charlen(str: *const c_char) -> c_int {
    let mut p = str;
    if p.is_null() {
        return 0;
    }
    let mut count: c_int = 0;
    // SAFETY: p walks the NUL-terminated string.
    while unsafe { at(p.cast()) } != NUL {
        // SAFETY: as above.
        p = p.wrapping_add(unsafe { utfc_ptr2len(p) } as usize);
        count += 1;
    }
    count
}

/// Like mb_charlen() but for a string with specified length.
///
/// # Safety
/// `str` is NUL-terminated. C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_charlen_len(str: *const c_char, len: c_int) -> c_int {
    debug_assert!(!str.is_null());
    let mut p = str;
    let end = str.wrapping_offset(len as isize);
    let mut count: c_int = 0;
    // SAFETY: p walks the NUL-terminated string.
    while unsafe { at(p.cast()) } != NUL && p < end {
        // SAFETY: as above.
        p = p.wrapping_add(unsafe { utfc_ptr2len(p) } as usize);
        count += 1;
    }
    count
}

/// `mb_unescape`'s static return buffer (plan Q8).
static mut MB_UNESCAPE_BUF: [u8; 6] = [0; 6];

/// Try to unescape a multibyte character (used for the rhs and lhs of the
/// mappings). Returns the unescaped character in a static buffer, always one
/// and the same, and advances `*pp`; NULL if no multibyte character was
/// found.
///
/// # Safety
/// `*pp` points into a NUL-terminated string; main thread.
/// C: FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_unescape(pp: *mut *const c_char) -> *const c_char {
    debug_assert!(!pp.is_null());
    let buf = (&raw mut MB_UNESCAPE_BUF).cast::<u8>();
    let mut buf_idx: usize = 0;
    // SAFETY: caller contract.
    let str = unsafe { rd(pp) }.cast::<u8>();
    // The reads stay inside the NUL-terminated string (str[i + 2] is read
    // only when str[i + 1] is KS_SPECIAL, not NUL). The buffer writes stay
    // below index 5: buf_idx < 4 before each write pair.
    let s = |i: usize| -> u8 {
        // SAFETY: see above.
        unsafe { at(str.wrapping_add(i)) }
    };
    let w = |i: usize, v: u8| {
        // SAFETY: see above; the static buffer is used on the main thread.
        unsafe { put(buf.wrapping_add(i), v) };
    };

    // Must translate K_SPECIAL KS_SPECIAL KE_FILLER to K_SPECIAL.
    // Maximum length of a utf-8 character is 4 bytes.
    let mut str_idx: usize = 0;
    while s(str_idx) != NUL && buf_idx < 4 {
        if s(str_idx) == K_SPECIAL && s(str_idx + 1) == KS_SPECIAL && s(str_idx + 2) == KE_FILLER {
            w(buf_idx, K_SPECIAL);
            buf_idx += 1;
            str_idx += 2;
        } else if s(str_idx) == K_SPECIAL {
            break; // A special key can't be a multibyte char.
        } else {
            w(buf_idx, s(str_idx));
            buf_idx += 1;
        }
        w(buf_idx, NUL);

        // Return a multi-byte character if it's found. An illegal sequence
        // will result in a 1 here.
        // SAFETY: buf is NUL-terminated.
        if unsafe { ptr2len(buf.cast()) } > 1 {
            // SAFETY: caller contract.
            unsafe { wr(pp, str.wrapping_add(str_idx + 1).cast()) };
            return buf.cast();
        }

        // Bail out quickly for ASCII.
        // SAFETY: buf[0] was written.
        if unsafe { at(buf) } < 128 {
            break;
        }
        str_idx += 1;
    }
    null()
}

/// Skip the Vim specific head of a 'encoding' name.
///
/// # Safety
/// `p` is NUL-terminated. C: FUNC_ATTR_PURE FUNC_ATTR_NONNULL_ALL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn enc_skip(p: *mut c_char) -> *mut c_char {
    debug_assert!(!p.is_null());
    // SAFETY: caller contract.
    if unsafe { starts_with(p.cast(), b"2byte-") } {
        return p.wrapping_add(6);
    }
    // SAFETY: caller contract.
    if unsafe { starts_with(p.cast(), b"8bit-") } {
        return p.wrapping_add(5);
    }
    p
}

/// Find the canonical name for encoding "enc". When the name isn't
/// recognized, returns "enc" itself, but with all lower case characters and
/// '_' replaced with '-'. Returns an allocated string.
///
/// # Safety
/// `enc` is NUL-terminated. C: FUNC_ATTR_NONNULL_ALL FUNC_ATTR_NONNULL_RET.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn enc_canonize(enc: *mut c_char) -> *mut c_char {
    debug_assert!(!enc.is_null());
    let enc = enc.cast::<u8>();
    // SAFETY: caller contract.
    if unsafe { streq(enc, c"default") } {
        // Use the default encoding as found by set_init_1().
        // SAFETY: a C global, main thread.
        let dflt = unsafe { fenc_default };
        // SAFETY: fenc_default is a NUL-terminated string set at startup.
        return unsafe { xstrdup(dflt) };
    }

    // copy "enc" to allocated memory, with room for two '-'
    // SAFETY: caller contract.
    let n = unsafe { cstrlen(enc) };
    // SAFETY: xmalloc never returns NULL.
    let r = unsafe { xmalloc(n + 3) }.cast::<u8>();
    // Make it all lower case and replace '_' with '-'.
    for i in 0..n {
        // SAFETY: i < n inside enc.
        let c = unsafe { at(enc.wrapping_add(i)) };
        // SAFETY: r has n + 3 bytes.
        unsafe {
            put(
                r.wrapping_add(i),
                if c == b'_' {
                    b'-'
                } else {
                    c.to_ascii_lowercase()
                },
            )
        };
    }
    // SAFETY: r has n + 3 bytes.
    unsafe { put(r.wrapping_add(n), NUL) };

    // Skip "2byte-" and "8bit-".
    // SAFETY: r is NUL-terminated.
    let p = unsafe { enc_skip(r.cast()) }.cast::<u8>();

    // Below, p points into r, which is NUL-terminated and has two spare
    // bytes for the inserted '-'.

    // Change "microsoft-cp" to "cp". Used in some spell files.
    // SAFETY: see above.
    if unsafe { starts_with(p, b"microsoft-cp") } {
        // SAFETY: see above.
        unsafe { strmove(p, p.wrapping_add(10)) };
    }

    // "iso8859" -> "iso-8859"
    // SAFETY: see above.
    if unsafe { starts_with(p, b"iso8859") } {
        // SAFETY: see above.
        unsafe { strmove(p.wrapping_add(4), p.wrapping_add(3)) };
        // SAFETY: see above.
        unsafe { put(p.wrapping_add(3), b'-') };
    }

    // "iso-8859n" -> "iso-8859-n"
    // SAFETY: see above; p[8] is read only after "iso-8859" matched.
    if unsafe { starts_with(p, b"iso-8859") } && unsafe { at(p.wrapping_add(8)) }.is_ascii_digit() {
        // SAFETY: see above.
        unsafe { strmove(p.wrapping_add(9), p.wrapping_add(8)) };
        // SAFETY: see above.
        unsafe { put(p.wrapping_add(8), b'-') };
    }

    // "latin-N" -> "latinN"
    // SAFETY: see above.
    if unsafe { starts_with(p, b"latin-") } {
        // SAFETY: see above.
        unsafe { strmove(p.wrapping_add(5), p.wrapping_add(6)) };
    }

    // SAFETY: p is NUL-terminated.
    if unsafe { enc_canon_search(p) } >= 0 {
        // canonical name can be used unmodified
        if p != r {
            // SAFETY: p is inside r.
            unsafe { strmove(r, p) };
        }
        return r.cast();
    }
    // SAFETY: p is NUL-terminated.
    let i = unsafe { enc_alias_search(p) };
    if i >= 0 {
        // alias recognized, get canonical name
        // SAFETY: r is ours.
        unsafe { xfree(r.cast()) };
        // SAFETY: the table name is NUL-terminated.
        return unsafe { xstrdup(ENC_CANON_TABLE[i as usize].0.as_ptr()) };
    }
    r.cast()
}

/// Get the canonicalized encoding of the current locale. Returns an
/// allocated string when successful, NULL when not.
///
/// # Safety
/// Main thread (setlocale/nl_langinfo/getenv results are used at once).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn enc_locale() -> *mut c_char {
    let mut buf = [0u8; 50];

    // nl_langinfo, setlocale and os_getenv_noalloc return NULL or a
    // NUL-terminated string.
    // SAFETY: see above.
    let mut s = unsafe { nl_langinfo(mc::NVIM_MBYTE_CODESET as _) }.cast_const();
    // SAFETY: see above.
    if s.is_null() || unsafe { at(s.cast()) } == NUL {
        // SAFETY: see above.
        s = unsafe { setlocale(nvim_sys::LC_CTYPE as c_int, null()) }.cast_const();
        // SAFETY: see above.
        if s.is_null() || unsafe { at(s.cast()) } == NUL {
            // SAFETY: see above.
            s = unsafe { os_getenv_noalloc(c"LC_ALL".as_ptr()) };
            if !s.is_null() {
                // SAFETY: see above.
                s = unsafe { os_getenv_noalloc(c"LC_CTYPE".as_ptr()) };
                if !s.is_null() {
                    // SAFETY: see above.
                    s = unsafe { os_getenv_noalloc(c"LANG".as_ptr()) };
                }
            }
        }
    }

    if s.is_null() {
        return null_mut();
    }

    // The most generic locale format is:
    // language[_territory][.codeset][@modifier][+special][,[sponsor][_revision]]
    // If there is a '.' remove the part before it. If there is something
    // after the codeset, remove it. Make the name lowercase and replace '_'
    // with '-'. Exception: "ja_JP.EUC" == "euc-jp", "zh_CN.EUC" = "euc-cn",
    // "ko_KR.EUC" == "euc-kr"
    // SAFETY: s is NUL-terminated.
    let p = unsafe { vim_strchr(s, b'.' as c_int) }
        .cast::<u8>()
        .cast_const();
    let su = s.cast::<u8>();
    let mut copy = true;
    if !p.is_null() {
        // p points at the '.' inside s: p[1..4] are read by strncasecmp
        // (which stops at a NUL), p[4] only after "EUC" matched, and
        // p[-3..-1] only when p > s + 2.
        let pb = |i: isize| -> u8 {
            // SAFETY: see above.
            unsafe { at(p.wrapping_offset(i)) }
        };
        let euc = p > su.wrapping_add(2)
            // SAFETY: see above.
            && unsafe { strncasecmp(p.wrapping_add(1).cast(), c"EUC".as_ptr(), 3) } == 0
            // SAFETY: isalnum takes an unsigned char value.
            && unsafe { isalnum(c_int::from(pb(4))) } == 0
            && pb(4) != b'-'
            && pb(-3) == b'_';
        if euc {
            // Copy "XY.EUC" to "euc-XY" to buf[10].
            buf[..4].copy_from_slice(b"euc-");
            let x = pb(-2);
            let y = pb(-1);
            buf[4] = if x.is_ascii_alphanumeric() {
                x.to_ascii_lowercase()
            } else {
                0
            };
            buf[5] = if y.is_ascii_alphanumeric() {
                y.to_ascii_lowercase()
            } else {
                0
            };
            buf[6] = NUL;
            copy = false;
        } else {
            s = p.wrapping_add(1).cast();
        }
    }
    if copy {
        // enc_locale_copy_enc:
        let su = s.cast::<u8>();
        let mut i = 0;
        while i < buf.len() - 1 {
            // SAFETY: s is NUL-terminated and i stops at its NUL.
            let c = unsafe { at(su.wrapping_add(i)) };
            if c == NUL {
                break;
            }
            if c == b'_' || c == b'-' {
                buf[i] = b'-';
            } else if c.is_ascii_alphanumeric() {
                buf[i] = c.to_ascii_lowercase();
            } else {
                break;
            }
            i += 1;
        }
        buf[i] = NUL;
    }

    // SAFETY: buf is NUL-terminated.
    unsafe { enc_canonize(buf.as_mut_ptr().cast()) }
}

/// `my_iconv_open`'s `iconv_working` (main thread only).
static mut ICONV_WORKING: WorkingStatus::Type = WorkingStatus::kUnknown;

/// `(iconv_t)-1`
const ICONV_FAILED: iconv_t = usize::MAX as iconv_t;

/// Call iconv_open() with a check if iconv() works properly (there are
/// broken versions). Returns (void *)-1 if failed.
///
/// # Safety
/// `to` and `from` are NUL-terminated; main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn my_iconv_open(to: *mut c_char, from: *mut c_char) -> *mut c_void {
    const ICONV_TESTLEN: usize = 400;
    let mut tobuf = [0u8; ICONV_TESTLEN];

    // SAFETY: main thread only (every ICONV_WORKING access below).
    if unsafe { ICONV_WORKING } == WorkingStatus::kBroken {
        return ICONV_FAILED; // detected a broken iconv() previously
    }
    // SAFETY: the names are NUL-terminated (caller contract).
    let to = unsafe { enc_skip(to) };
    // SAFETY: as above.
    let from = unsafe { enc_skip(from) };
    // SAFETY: as above.
    let mut fd: iconv_t = unsafe { iconv_open(to, from) };

    // SAFETY: see above.
    if fd != ICONV_FAILED && unsafe { ICONV_WORKING } == WorkingStatus::kUnknown {
        // Do a dummy iconv() call to check if it actually works. There is a
        // version of iconv() on Linux that is broken. The symptoms are that
        // after outputting the initial shift state the "to" pointer is NULL
        // and conversion stops for no apparent reason after about 8160
        // characters.
        let mut p = tobuf.as_mut_ptr().cast::<c_char>();
        let mut tolen = ICONV_TESTLEN;
        // SAFETY: fd is open; a NULL input resets the shift state into tobuf.
        unsafe { iconv(fd, null_mut(), null_mut(), &mut p, &mut tolen) };
        if p.is_null() {
            // SAFETY: see above.
            unsafe { ICONV_WORKING = WorkingStatus::kBroken };
            // SAFETY: fd is open.
            unsafe { iconv_close(fd) };
            fd = ICONV_FAILED;
        } else {
            // SAFETY: see above.
            unsafe { ICONV_WORKING = WorkingStatus::kWorking };
        }
    }

    fd
}

/// Convert the string "str[slen]" with iconv(). If "unconvlenp" is not NULL
/// handle the string ending in an incomplete sequence and set "*unconvlenp"
/// to the length of it. Returns the converted string in allocated memory,
/// NULL for an error. If resultlenp is not NULL, sets it to the result
/// length in bytes.
///
/// # Safety
/// `vcp` has an open iconv descriptor; `str` has `slen` readable bytes; the
/// out pointers are NULL or valid.
unsafe fn iconv_string(
    vcp: &vimconv_T,
    str: *const c_char,
    slen: usize,
    unconvlenp: *mut usize,
    resultlenp: *mut usize,
) -> *mut c_char {
    let mut to: *mut c_char;
    let mut len: usize = 0;
    let mut done: usize = 0;
    let mut result: *mut c_char = null_mut();

    let mut from = str.cast_mut();
    let mut fromlen = slen;
    loop {
        if len == 0 || errno() == E2BIG as c_int {
            // Allocate enough room for most conversions. When re-allocating
            // increase the buffer size.
            len = len + fromlen * 2 + 40;
            // SAFETY: xmalloc never returns NULL.
            let p = unsafe { xmalloc(len) }.cast::<c_char>();
            if done > 0 {
                // SAFETY: done <= old length < len.
                unsafe { core::ptr::copy_nonoverlapping(result, p, done) };
            }
            // SAFETY: result is NULL or ours.
            unsafe { xfree(result.cast()) };
            result = p;
        }

        to = result.wrapping_add(done);
        let mut tolen = len - done - 2;
        // SAFETY: from has fromlen bytes; to has tolen (+2 spare) bytes. iconv
        // only reads through `from`.
        let r = unsafe { iconv(vcp.vc_fd, &mut from, &mut fromlen, &mut to, &mut tolen) };
        if r != usize::MAX {
            // Finished, append a NUL.
            // SAFETY: to is inside result (2 bytes were held back).
            unsafe { put(to.cast(), NUL) };
            break;
        }

        // C checks both ICONV_EINVAL and EINVAL (and the same for EILSEQ);
        // with the system iconv they are the same errno values.
        let e = errno();
        if !vcp.vc_fail && !unconvlenp.is_null() && e == EINVAL as c_int {
            // Handle an incomplete sequence at the end.
            // SAFETY: as above.
            unsafe { put(to.cast(), NUL) };
            // SAFETY: unconvlenp is valid.
            unsafe { wr(unconvlenp, fromlen) };
            break;
        } else if !vcp.vc_fail && (e == EILSEQ as c_int || e == EINVAL as c_int) {
            // Can't convert: insert a '?' and skip a character. This assumes
            // conversion from 'encoding' to something else. In other
            // situations we don't know what to skip anyway.
            // SAFETY: the 2 held-back bytes leave room for "??".
            unsafe { put(to.cast(), b'?') };
            to = to.wrapping_add(1);
            // SAFETY: from is inside the input (iconv stopped at it).
            if unsafe { utf_ptr2cells(from) } > 1 {
                // SAFETY: as above.
                unsafe { put(to.cast(), b'?') };
                to = to.wrapping_add(1);
            }
            // SAFETY: from has fromlen bytes.
            let l = unsafe { utfc_ptr2len_len(from, fromlen as c_int) };
            from = from.wrapping_add(l as usize);
            fromlen = fromlen.wrapping_sub(l as usize);
        } else if e != E2BIG as c_int {
            // conversion failed
            // SAFETY: result is ours.
            unsafe { xfree(result.cast()) };
            result = null_mut();
            break;
        }
        // Not enough room or skipping illegal sequence.
        done = diff(to, result) as usize;
    }

    if !resultlenp.is_null() && !result.is_null() {
        // SAFETY: resultlenp is valid (caller contract).
        unsafe { wr(resultlenp, diff(to, result) as usize) };
    }
    result
}

/// iconv() function
///
/// # Safety
/// Called by the eval dispatcher with three arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_iconv(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // The dispatcher passes valid argvars[0..3] and rettv.
    let mut vimconv = none_conv();

    // SAFETY: see above.
    let rettv = unsafe { &mut *rettv };
    rettv.v_type = VarType::VAR_STRING;
    rettv.vval.v_string = null_mut();

    // SAFETY: see above.
    let str = unsafe { tv_get_string(argvars) };
    let mut buf1 = [0 as c_char; NUMBUFLEN];
    // SAFETY: see above; buf1 has NUMBUFLEN bytes.
    let from = unsafe { tv_get_string_buf(argvars.wrapping_add(1), buf1.as_mut_ptr()) };
    // SAFETY: from is NUL-terminated.
    let from = unsafe { enc_skip(from.cast_mut()) };
    // SAFETY: as above.
    let from = unsafe { enc_canonize(from) };
    let mut buf2 = [0 as c_char; NUMBUFLEN];
    // SAFETY: see above.
    let to = unsafe { tv_get_string_buf(argvars.wrapping_add(2), buf2.as_mut_ptr()) };
    // SAFETY: to is NUL-terminated.
    let to = unsafe { enc_skip(to.cast_mut()) };
    // SAFETY: as above.
    let to = unsafe { enc_canonize(to) };
    vimconv.vc_type = CONV_NONE;
    // SAFETY: the names are NUL-terminated.
    unsafe { convert_setup(&mut vimconv, from, to) };

    // If the encodings are equal, no conversion needed.
    let res = if vimconv.vc_type == CONV_NONE {
        // SAFETY: str is NUL-terminated.
        unsafe { xstrdup(str) }
    } else {
        // SAFETY: str is NUL-terminated; vimconv is set up.
        unsafe { string_convert(&vimconv, str.cast_mut(), null_mut()) }
    };
    rettv.vval.v_string = res;

    // SAFETY: vimconv is ours.
    unsafe { convert_setup(&mut vimconv, null_mut(), null_mut()) };
    // SAFETY: from is ours.
    unsafe { xfree(from.cast()) };
    // SAFETY: to is ours.
    unsafe { xfree(to.cast()) };
}

/// Setup "vcp" for conversion from "from" to "to". The names must have been
/// made canonical with enc_canonize(). Afterwards invoke with "from" and
/// "to" equal to NULL to cleanup. Returns FAIL when conversion is not
/// supported, OK otherwise.
///
/// # Safety
/// `vcp` is valid; the names are NULL or NUL-terminated.
/// C: FUNC_ATTR_NONNULL_ARG(1).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn convert_setup(
    vcp: *mut vimconv_T,
    from: *mut c_char,
    to: *mut c_char,
) -> c_int {
    // SAFETY: caller contract.
    unsafe { convert_setup_ext(vcp, from, true, to, true) }
}

/// As convert_setup(), but only when from_unicode_is_utf8 is true will all
/// "from" unicode charsets be considered utf-8. Same for "to".
///
/// # Safety
/// As `convert_setup`. C: FUNC_ATTR_NONNULL_ARG(1).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn convert_setup_ext(
    vcp: *mut vimconv_T,
    from: *mut c_char,
    from_unicode_is_utf8: bool,
    to: *mut c_char,
    to_unicode_is_utf8: bool,
) -> c_int {
    debug_assert!(!vcp.is_null());
    // SAFETY: caller contract.
    let vcp = unsafe { &mut *vcp };

    // Reset to no conversion.
    if vcp.vc_type == CONV_ICONV && vcp.vc_fd != ICONV_FAILED {
        // SAFETY: an open descriptor from my_iconv_open.
        unsafe { iconv_close(vcp.vc_fd) };
    }
    *vcp = none_conv();

    // No conversion when one of the names is empty or they are equal.
    // The names are NULL or NUL-terminated (caller contract).
    if from.is_null()
        // SAFETY: see above.
        || unsafe { at(from.cast()) } == NUL
        || to.is_null()
        // SAFETY: see above.
        || unsafe { at(to.cast()) } == NUL
        // SAFETY: see above.
        || unsafe { strcmp(from, to) } == 0
    {
        return OK as c_int;
    }

    // SAFETY: see above.
    let from_prop = unsafe { enc_canon_props(from) };
    // SAFETY: see above.
    let to_prop = unsafe { enc_canon_props(to) };
    let from_is_utf8 = if from_unicode_is_utf8 {
        from_prop & ENC_UNICODE != 0
    } else {
        from_prop == ENC_UNICODE
    };
    let to_is_utf8 = if to_unicode_is_utf8 {
        to_prop & ENC_UNICODE != 0
    } else {
        to_prop == ENC_UNICODE
    };

    if (from_prop & ENC_LATIN1) != 0 && to_is_utf8 {
        // Internal latin1 -> utf-8 conversion.
        vcp.vc_type = CONV_TO_UTF8;
        vcp.vc_factor = 2; // up to twice as long
    } else if (from_prop & ENC_LATIN9) != 0 && to_is_utf8 {
        // Internal latin9 -> utf-8 conversion.
        vcp.vc_type = CONV_9_TO_UTF8;
        vcp.vc_factor = 3; // up to three as long (euro sign)
    } else if from_is_utf8 && (to_prop & ENC_LATIN1) != 0 {
        // Internal utf-8 -> latin1 conversion.
        vcp.vc_type = CONV_TO_LATIN1;
    } else if from_is_utf8 && (to_prop & ENC_LATIN9) != 0 {
        // Internal utf-8 -> latin9 conversion.
        vcp.vc_type = CONV_TO_LATIN9;
    } else {
        // Use iconv() for conversion.
        let utf8 = c"utf-8".as_ptr().cast_mut();
        let t = if to_is_utf8 { utf8 } else { to };
        let f = if from_is_utf8 { utf8 } else { from };
        // SAFETY: the names are NUL-terminated; my_iconv_open only reads
        // them.
        vcp.vc_fd = unsafe { my_iconv_open(t, f) };
        if vcp.vc_fd != ICONV_FAILED {
            vcp.vc_type = CONV_ICONV;
            vcp.vc_factor = 4; // could be longer too...
        }
    }
    if vcp.vc_type == CONV_NONE {
        return FAIL as c_int;
    }

    OK as c_int
}

/// Convert text "ptr[*lenp]" according to "vcp". Returns the result in
/// allocated memory and sets "*lenp". When "lenp" is NULL, use NUL
/// terminated strings. Illegal chars are often changed to "?", unless
/// vcp->vc_fail is set. When something goes wrong, NULL is returned and
/// "*lenp" is unchanged.
///
/// # Safety
/// As `string_convert_ext`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn string_convert(
    vcp: *const vimconv_T,
    ptr: *mut c_char,
    lenp: *mut usize,
) -> *mut c_char {
    // SAFETY: caller contract.
    unsafe { string_convert_ext(vcp, ptr, lenp, null_mut()) }
}

/// Output cursor for string_convert_ext's internal conversions.
struct Out {
    d: *mut u8,
}

impl Out {
    /// `*d++ = b`
    ///
    /// # Safety
    /// `d` is inside the allocation, with room for the byte.
    #[inline(always)]
    unsafe fn push(&mut self, b: u8) {
        // SAFETY: caller contract.
        unsafe { put(self.d, b) };
        self.d = self.d.wrapping_add(1);
    }
}

/// Like string_convert(), but when "unconvlenp" is not NULL and there is an
/// incomplete sequence at the end it is not converted and "*unconvlenp" is
/// set to the number of remaining bytes.
///
/// # Safety
/// `vcp` is valid; `ptr` has `*lenp` readable bytes (NUL-terminated when
/// `lenp` is NULL); the out pointers are NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn string_convert_ext(
    vcp: *const vimconv_T,
    ptr: *mut c_char,
    lenp: *mut usize,
    unconvlenp: *mut usize,
) -> *mut c_char {
    // SAFETY: caller contract.
    let vcp = unsafe { &*vcp };
    let src = ptr.cast::<u8>();
    let mut retval: *mut u8 = null_mut();

    let len = if lenp.is_null() {
        // SAFETY: caller contract.
        unsafe { cstrlen(src) }
    } else {
        // SAFETY: caller contract.
        unsafe { rd(lenp) }
    };
    if len == 0 {
        // SAFETY: a NUL-terminated literal.
        return unsafe { xstrdup(c"".as_ptr()) };
    }
    // Byte i of the input; i < len.
    let byte = |i: usize| -> u8 {
        // SAFETY: caller contract: the input has len bytes.
        unsafe { at(src.wrapping_add(i)) }
    };
    // Every output below stays inside its allocation: the sizes are those of
    // C (2 or 3 bytes per input byte, or 1, plus the NUL).

    match vcp.vc_type {
        CONV_TO_UTF8 => {
            // latin1 to utf-8 conversion
            // SAFETY: xmalloc never returns NULL.
            retval = unsafe { xmalloc(len * 2 + 1) }.cast();
            let mut d = Out { d: retval };
            for i in 0..len {
                let c = byte(i);
                if c < 0x80 {
                    // SAFETY: see above.
                    unsafe { d.push(c) };
                } else {
                    // SAFETY: see above.
                    unsafe { d.push(0xC0 + (c >> 6)) };
                    // SAFETY: see above.
                    unsafe { d.push(0x80 + (c & 0x3F)) };
                }
            }
            // SAFETY: see above.
            unsafe { put(d.d, NUL) };
            if !lenp.is_null() {
                // SAFETY: lenp is valid.
                unsafe { wr(lenp, diff(d.d, retval) as usize) };
            }
        }

        CONV_9_TO_UTF8 => {
            // latin9 to utf-8 conversion
            // SAFETY: xmalloc never returns NULL.
            retval = unsafe { xmalloc(len * 3 + 1) }.cast();
            let mut d = retval;
            for i in 0..len {
                let c = match byte(i) {
                    0xa4 => 0x20ac, // euro
                    0xa6 => 0x0160, // S hat
                    0xa8 => 0x0161, // S -hat
                    0xb4 => 0x017d, // Z hat
                    0xb8 => 0x017e, // Z -hat
                    0xbc => 0x0152, // OE
                    0xbd => 0x0153, // oe
                    0xbe => 0x0178, // Y
                    c => c as c_int,
                };
                // SAFETY: see above (at most 3 bytes).
                d = d.wrapping_add(unsafe { utf_char2bytes(c, d.cast()) } as usize);
            }
            // SAFETY: see above.
            unsafe { put(d, NUL) };
            if !lenp.is_null() {
                // SAFETY: lenp is valid.
                unsafe { wr(lenp, diff(d, retval) as usize) };
            }
        }

        CONV_TO_LATIN1 | CONV_TO_LATIN9 => {
            // utf-8 to latin1 / latin9 conversion
            // SAFETY: xmalloc never returns NULL.
            retval = unsafe { xmalloc(len + 1) }.cast();
            let mut d = Out { d: retval };
            let mut i = 0;
            while i < len {
                let q = src.wrapping_add(i);
                // SAFETY: i < len.
                let l = unsafe { ptr2len_len(q.cast(), (len - i) as c_int) };
                if l == 0 {
                    // SAFETY: see above.
                    unsafe { d.push(NUL) };
                } else if l == 1 {
                    let b = byte(i);
                    let l_w = UTF8LEN_TAB_ZERO[b as usize];

                    if l_w == 0 {
                        // Illegal utf-8 byte cannot be converted
                        // SAFETY: retval is ours.
                        unsafe { xfree(retval.cast()) };
                        return null_mut();
                    }
                    if !unconvlenp.is_null() && l_w as usize > len - i {
                        // Incomplete sequence at the end.
                        // SAFETY: unconvlenp is valid.
                        unsafe { wr(unconvlenp, len - i) };
                        break;
                    }
                    // SAFETY: see above.
                    unsafe { d.push(b) };
                } else {
                    // SAFETY: q starts a multibyte sequence (read as C does).
                    let mut c = unsafe { ptr2char(q.cast()) };
                    if vcp.vc_type == CONV_TO_LATIN9 {
                        c = match c {
                            0x20ac => 0xa4, // euro
                            0x0160 => 0xa6, // S hat
                            0x0161 => 0xa8, // S -hat
                            0x017d => 0xb4, // Z hat
                            0x017e => 0xb8, // Z -hat
                            0x0152 => 0xbc, // OE
                            0x0153 => 0xbd, // oe
                            0x0178 => 0xbe, // Y
                            // not in latin9
                            0xa4 | 0xa6 | 0xa8 | 0xb4 | 0xb8 | 0xbc | 0xbd | 0xbe => 0x100,
                            c => c,
                        };
                    }
                    if !utf_iscomposing_legacy(c) {
                        // skip composing chars
                        if c < 0x100 {
                            // SAFETY: see above.
                            unsafe { d.push(c as u8) };
                        } else if vcp.vc_fail {
                            // SAFETY: retval is ours.
                            unsafe { xfree(retval.cast()) };
                            return null_mut();
                        } else {
                            // SAFETY: see above (a double-width character
                            // has 3+ input bytes).
                            unsafe { d.push(0xbf) };
                            if utf_char2cells(c) > 1 {
                                // SAFETY: see above.
                                unsafe { d.push(b'?') };
                            }
                        }
                    }
                    i = i.wrapping_add(l as usize - 1);
                }
                i = i.wrapping_add(1);
            }
            // SAFETY: see above.
            unsafe { put(d.d, NUL) };
            if !lenp.is_null() {
                // SAFETY: lenp is valid.
                unsafe { wr(lenp, diff(d.d, retval) as usize) };
            }
        }

        CONV_ICONV => {
            // conversion with vcp->vc_fd
            // SAFETY: caller contract; vc_fd is open for CONV_ICONV.
            retval = unsafe { iconv_string(vcp, ptr, len, unconvlenp, lenp) }.cast();
        }

        _ => {}
    }

    retval.cast()
}

/// Table set by setcellwidths().
#[repr(C)]
#[derive(Clone, Copy)]
struct CwInterval {
    first: i64,
    last: i64,
    width: c_char,
}

/// The setcellwidths() table (`cw_table`, `cw_table_size`); main thread
/// only.
static mut CW_TABLE: *mut CwInterval = null_mut();
static mut CW_TABLE_SIZE: usize = 0;

/// `(cw_table, cw_table_size)`
fn cw_table() -> (*mut CwInterval, usize) {
    // SAFETY: main thread only.
    let t = unsafe { CW_TABLE };
    // SAFETY: main thread only.
    let n = unsafe { CW_TABLE_SIZE };
    (t, n)
}

/// Set the setcellwidths() table.
fn set_cw_table(t: *mut CwInterval, n: usize) {
    // SAFETY: main thread only.
    unsafe { CW_TABLE = t };
    // SAFETY: main thread only.
    unsafe { CW_TABLE_SIZE = n };
}

/// Return the value of the cellwidth table for the character `c`: 1 or 2
/// when `c` is in the cellwidth table, 0 if not.
fn cw_value(c: c_int) -> c_int {
    let (table, size) = cw_table();
    if table.is_null() {
        return 0;
    }
    // SAFETY: a non-NULL table has CW_TABLE_SIZE >= 1 initialised entries
    // and is not changed while this runs.
    let table = unsafe { core::slice::from_raw_parts(table, size) };

    // first quick check for Latin1 etc. characters
    if (c as i64) < table[0].first {
        return 0;
    }

    // binary search in table
    let mut bot: c_int = 0;
    let mut top: c_int = size as c_int - 1;
    while top >= bot {
        let mid = (bot + top) / 2;
        let e = &table[mid as usize];
        if e.last < c as i64 {
            bot = mid + 1;
        } else if e.first > c as i64 {
            top = mid - 1;
        } else {
            return e.width as c_int;
        }
    }
    0
}

/// `tv_list_first(l)`
///
/// # Safety
/// `l` is NULL or a valid list.
unsafe fn tv_list_first(l: *const list_T) -> *mut listitem_T {
    if l.is_null() {
        return null_mut();
    }
    // SAFETY: caller contract; lv_first is a pointer at this offset.
    unsafe {
        rd(field::<*mut listitem_T>(
            l.cast(),
            nvim_list_offsets::NVIM_LIST_LV_FIRST_OFFSET,
        ))
    }
}

/// `tv_list_len(l)`
///
/// # Safety
/// `l` is NULL or a valid list.
unsafe fn tv_list_len(l: *const list_T) -> c_int {
    if l.is_null() {
        return 0;
    }
    // SAFETY: caller contract; lv_len is an int at this offset.
    unsafe {
        rd(field::<c_int>(
            l.cast(),
            nvim_list_offsets::NVIM_LIST_LV_LEN_OFFSET,
        ))
    }
}

/// `TV_LIST_ITEM_TV(li)->vval.v_number` of a number item.
///
/// # Safety
/// `li` is a valid item holding a VAR_NUMBER.
unsafe fn item_number(li: *const listitem_T) -> varnumber_T {
    // SAFETY: caller contract.
    let item = unsafe { rd(li) };
    // SAFETY: v_number is the active member (caller contract).
    unsafe { item.li_tv.vval.v_number }
}

/// `TV_LIST_ITEM_NEXT(l, li)`
///
/// # Safety
/// `li` is a valid item.
unsafe fn item_next(li: *const listitem_T) -> *mut listitem_T {
    // SAFETY: caller contract.
    unsafe { rd(li) }.li_next
}

/// qsort comparator on the first number of two lists (`tv_nr_compare`).
unsafe extern "C" fn tv_nr_compare(a1: *const c_void, a2: *const c_void) -> c_int {
    // qsort passes pointers to two `const list_T *` elements, each a list
    // that f_setcellwidths checked holds three numbers.
    // SAFETY: see above.
    let l1 = unsafe { rd(a1.cast::<*const list_T>()) };
    // SAFETY: see above.
    let l2 = unsafe { rd(a2.cast::<*const list_T>()) };
    // SAFETY: see above.
    let li1 = unsafe { tv_list_first(l1) };
    // SAFETY: see above.
    let li2 = unsafe { tv_list_first(l2) };
    // SAFETY: see above.
    let n1 = unsafe { item_number(li1) };
    // SAFETY: see above.
    let n2 = unsafe { item_number(li2) };
    if n1 == n2 {
        0
    } else if n1 > n2 {
        1
    } else {
        -1
    }
}

/// `semsg(_(fmt), item)` then free `ptrs` (an f_setcellwidths error).
fn cw_error(fmt: &CStr, item: c_int, ptrs: *mut *const list_T) {
    // SAFETY: a C format with one int conversion.
    unsafe { semsg(tr(fmt), item) };
    // SAFETY: ptrs is f_setcellwidths' allocation.
    unsafe { xfree(ptrs.cast()) };
}

/// "setcellwidths()" function
///
/// # Safety
/// Called by the eval dispatcher; main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_setcellwidths(
    argvars: *mut typval_T,
    _rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: the dispatcher passes a valid argvars[0].
    let arg = unsafe { rd(argvars) };
    let l: *const list_T = if arg.v_type == VarType::VAR_LIST {
        // SAFETY: v_list is the active member for VAR_LIST.
        unsafe { arg.vval.v_list }
    } else {
        null_mut()
    };
    if l.is_null() {
        // SAFETY: e_listreq is a NUL-terminated C global.
        let m = unsafe { gettext((&raw const e_listreq).cast()) };
        // SAFETY: m is a NUL-terminated message.
        unsafe { emsg(m) };
        return;
    }

    let mut table: *mut CwInterval = null_mut();
    // SAFETY: l is a valid list.
    let table_size = unsafe { tv_list_len(l) } as usize;
    if table_size != 0 {
        // Note: use list_T instead of listitem_T so that TV_LIST_ITEM_NEXT
        // can be used properly below.
        let n = size_of::<*const list_T>() * table_size;
        // SAFETY: xmalloc never returns NULL.
        let ptrs = unsafe { xmalloc(n) }.cast::<*const list_T>();

        // Check that all entries are a list with three numbers, the range is
        // valid and the cell width is valid. The list and its items are
        // valid while we read them.
        let mut item: c_int = 0;
        // SAFETY: see above.
        let mut li = unsafe { tv_list_first(l) };
        while !li.is_null() {
            // SAFETY: see above.
            let li_tv = unsafe { rd(li) }.li_tv;

            let li_l: *const list_T = if li_tv.v_type == VarType::VAR_LIST {
                // SAFETY: v_list is the active member for VAR_LIST.
                unsafe { li_tv.vval.v_list }
            } else {
                null_mut()
            };
            if li_l.is_null() {
                cw_error(E_LIST_ITEM_NR_IS_NOT_LIST, item, ptrs);
                return;
            }

            // SAFETY: item < table_size (one slot per list item).
            unsafe { wr(ptrs.wrapping_add(item as usize), li_l) };
            // SAFETY: see above.
            let mut lili = unsafe { tv_list_first(li_l) };
            let mut i = 0;
            let mut n1: varnumber_T = 0;
            while !lili.is_null() {
                // SAFETY: see above.
                let lili_tv = unsafe { rd(lili) }.li_tv;
                if lili_tv.v_type != VarType::VAR_NUMBER {
                    break;
                }
                // SAFETY: v_number is the active member for VAR_NUMBER.
                let v = unsafe { lili_tv.vval.v_number };
                if i == 0 {
                    n1 = v;
                    if n1 < 0x80 {
                        // SAFETY: a NUL-terminated message.
                        unsafe { emsg(tr(E_ONLY_VALUES_OF_0X80_AND_HIGHER_SUPPORTED)) };
                        // SAFETY: ptrs is ours.
                        unsafe { xfree(ptrs.cast()) };
                        return;
                    }
                } else if i == 1 && v < n1 {
                    cw_error(E_LIST_ITEM_NR_RANGE_INVALID, item, ptrs);
                    return;
                } else if i == 2 && !(1..=2).contains(&v) {
                    cw_error(E_LIST_ITEM_NR_CELL_WIDTH_INVALID, item, ptrs);
                    return;
                }
                // SAFETY: see above.
                lili = unsafe { item_next(lili) };
                i += 1;
            }

            if i != 3 {
                cw_error(E_LIST_ITEM_NR_DOES_NOT_CONTAIN_3_NUMBERS, item, ptrs);
                return;
            }

            item += 1;
            // SAFETY: see above.
            li = unsafe { item_next(li) };
        }

        // Sort the list on the first number.
        // SAFETY: ptrs holds table_size list pointers; the comparator reads
        // them as checked above.
        unsafe {
            qsort(
                ptrs.cast(),
                table_size,
                size_of::<*const list_T>(),
                Some(tv_nr_compare),
            )
        };

        // SAFETY: xmalloc never returns NULL.
        table = unsafe { xmalloc(size_of::<CwInterval>() * table_size) }.cast();

        // Store the items in the new table. Every list was checked to hold
        // three numbers; table has table_size entries and the entries before
        // item are written.
        for item in 0..table_size {
            // SAFETY: see above.
            let li_l = unsafe { rd(ptrs.wrapping_add(item)) };
            // SAFETY: see above.
            let mut lili = unsafe { tv_list_first(li_l) };
            // SAFETY: see above.
            let n1 = unsafe { item_number(lili) };
            if item > 0 {
                // SAFETY: see above.
                let prev = unsafe { rd(table.wrapping_add(item - 1)) };
                if n1 <= prev.last {
                    // SAFETY: a C format with one unsigned long conversion.
                    unsafe { semsg(tr(E_OVERLAPPING_RANGES_FOR_NR), n1 as usize) };
                    // SAFETY: ptrs is ours.
                    unsafe { xfree(ptrs.cast()) };
                    // SAFETY: table is ours.
                    unsafe { xfree(table.cast()) };
                    return;
                }
            }
            let first = n1;
            // SAFETY: see above.
            lili = unsafe { item_next(lili) };
            // SAFETY: see above.
            let last = unsafe { item_number(lili) };
            // SAFETY: see above.
            lili = unsafe { item_next(lili) };
            // SAFETY: see above.
            let width = unsafe { item_number(lili) } as c_char;
            // SAFETY: see above.
            unsafe { wr(table.wrapping_add(item), CwInterval { first, last, width }) };
        }

        // SAFETY: ptrs is ours.
        unsafe { xfree(ptrs.cast()) };
    }

    // update:
    let (cw_table_save, cw_table_size_save) = cw_table();
    set_cw_table(table, table_size);

    // Check that the new value does not conflict with 'listchars' or
    // 'fillchars'.
    // SAFETY: plain C call; it reads the new table through utf_char2cells.
    let error = unsafe { check_chars_options() };
    if !error.is_null() {
        // SAFETY: error is a NUL-terminated message.
        let m = unsafe { gettext(error) };
        // SAFETY: as above.
        unsafe { emsg(m) };
        set_cw_table(cw_table_save, cw_table_size_save);
        // SAFETY: table is ours (NULL when clearing).
        unsafe { xfree(table.cast()) };
        return;
    }

    // SAFETY: the old table is ours.
    unsafe { xfree(cw_table_save.cast()) };
    // SAFETY: plain C call on the main thread.
    unsafe { changed_window_setting_all() };
    // SAFETY: plain C call on the main thread.
    unsafe { redraw_all_later(UPD_NOT_VALID) };
}

/// "getcellwidths()" function
///
/// # Safety
/// Called by the eval dispatcher; main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_getcellwidths(
    _argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    let (table, size) = cw_table();
    // SAFETY: rettv is valid (dispatcher).
    unsafe { tv_list_alloc_ret(rettv, size as isize) };
    // SAFETY: tv_list_alloc_ret set a list.
    let rl = unsafe { rd(rettv) };
    // SAFETY: v_list is the active member now.
    let rl = unsafe { rl.vval.v_list };

    for i in 0..size {
        // SAFETY: table has size entries.
        let e = unsafe { rd(table.wrapping_add(i)) };
        // SAFETY: plain allocation.
        let entry = unsafe { tv_list_alloc(3) };
        // SAFETY: entry is a valid list (likewise below).
        unsafe { tv_list_append_number(entry, e.first as varnumber_T) };
        // SAFETY: see above.
        unsafe { tv_list_append_number(entry, e.last as varnumber_T) };
        // SAFETY: see above.
        unsafe { tv_list_append_number(entry, e.width as varnumber_T) };

        // SAFETY: rl and entry are valid lists.
        unsafe { tv_list_append_list(rl, entry) };
    }
}

/// "charclass()" function
///
/// # Safety
/// Called by the eval dispatcher.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_charclass(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // argvars and rettv are valid (dispatcher).
    // SAFETY: see above.
    if unsafe { tv_check_for_string_arg(argvars, 0) } == FAIL as c_int {
        return;
    }
    // SAFETY: see above.
    let arg = unsafe { rd(argvars) };
    // SAFETY: v_string is the active member after the string check.
    let s = unsafe { arg.vval.v_string };
    if s.is_null() {
        return;
    }
    // SAFETY: s is NUL-terminated.
    let cls = unsafe { mb_get_class(s) };
    // SAFETY: see above.
    let rettv = unsafe { &mut *rettv };
    rettv.vval.v_number = cls as varnumber_T;
}

/// Function given to ExpandGeneric() to obtain the possible arguments of the
/// encoding options.
///
/// C: FUNC_ATTR_PURE (xp unused).
#[unsafe(no_mangle)]
pub extern "C" fn get_encoding_name(_xp: *mut expand_T, idx: c_int) -> *mut c_char {
    if !(0..IDX_COUNT).contains(&idx) {
        return null_mut();
    }
    ENC_CANON_TABLE[idx as usize].0.as_ptr().cast_mut()
}

/// Compare strings; `ic`: ignore case. Returns 0 if s1 == s2, <0 if s1 < s2,
/// >0 if s1 > s2.
///
/// # Safety
/// `s1`, `s2` are NUL-terminated. C: FUNC_ATTR_NONNULL_ALL FUNC_ATTR_PURE
/// FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_strcmp_ic(ic: bool, s1: *const c_char, s2: *const c_char) -> c_int {
    debug_assert!(!s1.is_null() && !s2.is_null());
    if ic {
        // SAFETY: caller contract.
        unsafe { mb_stricmp(s1, s2) }
    } else {
        // SAFETY: caller contract.
        unsafe { strcmp(s1, s2) }
    }
}
