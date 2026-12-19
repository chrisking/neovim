//! Rust port of `src/nvim/strings.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/strings.rs.h (cbindgen).
//!
//! String helpers (escaping, case conversion, comparison, `sort_strings`), the
//! 23 string eval functions (`f_byteidx` ... `f_trim`), the `keyvalue_T`
//! comparators, and the printf engine of `vim_snprintf()` and `printf()`
//! ([`printf`]; its variadic C entry points are in strings_printf_shim.c).
//!
//! `vim_stricmp`/`vim_strnicmp` are compiled only without `strcasecmp` (not on
//! Linux) and stay in strings.c behind `#ifndef __linux__` with the rest of the
//! C, as do the Windows branches of `vim_strsave_shellescape` (plan Q15).
//! `STRICMP`/`STRNICMP` are libc `strcasecmp`/`strncasecmp`, as on Linux in C.
//! `sort_strings` keeps libc `qsort` with an `extern "C"` comparator, so equal
//! strings are ordered as in C (plan Q9).

use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr::null_mut;
use nvim_sys::ascii::ascii_iswhite;
use nvim_sys::{
    CharInfo, ClusterInfo, EvalFuncData, StrCharInfo, VarType, csh_like_shell, emsg,
    encode_tv2string, find_cmdline_var, fish_like_shell, ga_append, ga_clear, ga_grow, ga_init,
    garray_T, gettext, keyvalue_T, linetabsize_col, mb_cptr2char_adv, mb_ptr2char_adv, mb_tolower,
    mb_toupper, qsort, rem_backslash, semsg, skipwhite, strcasecmp, strchr, strcmp, strncasecmp,
    strncmp, strncpy, strstr, transstr, tv_check_for_number_arg, tv_check_for_opt_bool_arg,
    tv_check_for_opt_number_arg, tv_check_for_opt_string_arg, tv_check_for_string_arg, tv_get_bool,
    tv_get_bool_chk, tv_get_number, tv_get_number_chk, tv_get_string, tv_get_string_buf_chk,
    tv_get_string_chk, tv_list_alloc_ret, tv_list_append_number, typval_T, utf_ClusterInfo_impl,
    utf_char2bytes, utf_char2cells, utf_char2len, utf_head_off, utf_ptr2CharInfo_impl,
    utf_ptr2char, utf_ptr2len, utf8len_tab, utfc_ptr2len, varnumber_T, vim_str2nr, xmalloc,
    xmallocz, xmemdupz, xrealloc,
};

const NUL: c_char = 0;
const CTRL_V: c_char = 22;
const FAIL: c_int = nvim_sys::FAIL as c_int;
const NUMBUFLEN: usize = nvim_sys::nvim_cmdhist_consts::NVIM_NUMBUFLEN as usize;
const MB_MAXBYTES: usize = nvim_sys::nvim_keycodes_consts::NVIM_MB_MAXBYTES as usize;

// Flags for vim_str2nr() (ChStr2NrFlags in charset.h).
const STR2NR_BIN: c_int = 1 << 0;
const STR2NR_OCT: c_int = 1 << 1;
const STR2NR_HEX: c_int = 1 << 2;
const STR2NR_OOCT: c_int = 1 << 3;
const STR2NR_QUOTE: c_int = 1 << 4;
const STR2NR_FORCE: c_int = 1 << 7;

// ---------------------------------------------------------------------------
// Small helpers (C macros and header inlines).

/// `*p` as an unsigned byte.
///
/// # Safety
/// `p` is readable.
#[inline(always)]
unsafe fn byte(p: *const c_char) -> u8 {
    // SAFETY: caller contract.
    unsafe { *p as u8 }
}

/// `strlen(s)`
///
/// # Safety
/// `s` is NUL-terminated.
#[inline]
unsafe fn strlen(s: *const c_char) -> usize {
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(s) }.count_bytes()
}

/// A C error-message array as a pointer.
macro_rules! cmsg {
    ($e:ident) => {
        (&raw const nvim_sys::$e).cast::<c_char>()
    };
}

pub mod printf;

/// `_(e)` for a C message.
///
/// # Safety
/// `e` is NUL-terminated.
unsafe fn tr_ptr(e: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    unsafe { gettext(e) }
}

/// ASCII lower-to-upper case of one byte, language independent.
#[inline(always)]
const fn toupper_ascii_byte(c: u8) -> u8 {
    if c < b'a' || c > b'z' { c } else { c - 0x20 }
}

/// `TOLOWER_ASC()` of a (signed) `char`, as an int.
#[inline(always)]
const fn tolower_asc(c: c_int) -> c_int {
    if c < b'A' as c_int || c > b'Z' as c_int {
        c
    } else {
        c + (b'a' - b'A') as c_int
    }
}

/// `utf_ptr2CharInfo()` (mbyte.h inline).
///
/// # Safety
/// `p` is a NUL-terminated string.
#[inline]
unsafe fn utf_ptr2char_info(p: *const c_char) -> CharInfo {
    // SAFETY: caller contract.
    let first = unsafe { byte(p) };
    if first < 0x80 {
        CharInfo {
            value: i32::from(first),
            len: 1,
        }
    } else {
        // SAFETY: utf8len_tab has 256 entries and is never written.
        let mut len = c_int::from(unsafe { utf8len_tab[usize::from(first)] });
        // SAFETY: `p` is NUL-terminated, so the decoder stops at the NUL.
        let code_point = unsafe { utf_ptr2CharInfo_impl(p.cast::<u8>(), len as usize) };
        if code_point < 0 {
            len = 1;
        }
        CharInfo {
            value: code_point,
            len,
        }
    }
}

/// `MB_PTR_ADV(p)`
///
/// # Safety
/// `p` points into a NUL-terminated string.
#[inline]
unsafe fn mb_ptr_adv(p: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    let l = unsafe { utfc_ptr2len(p) };
    p.wrapping_add(l as usize)
}

/// `MB_PTR_BACK(s, p)`
///
/// # Safety
/// `s <= p - 1` within one NUL-terminated string.
#[inline]
unsafe fn mb_ptr_back(s: *const c_char, p: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    let off = unsafe { utf_head_off(s, p.wrapping_sub(1)) };
    p.wrapping_sub(off as usize + 1)
}

// ---------------------------------------------------------------------------
// String helpers.

/// Copy up to `len` bytes of `string` into newly allocated memory and
/// terminate with a NUL. The allocated memory always has size `len + 1`, even
/// when `string` is shorter.
///
/// # Safety
/// `string` is readable up to `len` bytes or its NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstrnsave(string: *const c_char, len: usize) -> *mut c_char {
    debug_assert!(!string.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // SAFETY: xmallocz never returns NULL and has `len + 1` bytes.
    let dst = unsafe { xmallocz(len) }.cast::<c_char>();
    // SAFETY: `dst` has room for `len` bytes; caller contract for `string`.
    unsafe { strncpy(dst, string, len as _) }
}

/// Same as vim_strsave(), but any characters found in esc_chars are preceded
/// by a backslash.
///
/// # Safety
/// Both strings are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strsave_escaped(
    string: *const c_char,
    esc_chars: *const c_char,
) -> *mut c_char {
    // SAFETY: caller contract.
    unsafe { vim_strsave_escaped_ext(string, esc_chars, b'\\' as c_char, false) }
}

/// Same as vim_strsave_escaped(), but when "bsl" is true also escape
/// characters where rem_backslash() would remove the backslash.
/// Escape the characters with "cc".
///
/// The count and copy loops step over the same whole characters (plan (d)).
///
/// # Safety
/// Both strings are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strsave_escaped_ext(
    string: *const c_char,
    esc_chars: *const c_char,
    cc: c_char,
    bsl: bool,
) -> *mut c_char {
    debug_assert!(
        !string.is_null() && !esc_chars.is_null(),
        "FUNC_ATTR_NONNULL_ALL"
    );
    // `p` is inside `string`, NUL-terminated; `esc_chars` is NUL-terminated.
    let needs_escape = |p: *const c_char| -> bool {
        // SAFETY: see above.
        let c = unsafe { byte(p) };
        // SAFETY: see above.
        !unsafe { vim_strchr(esc_chars, c_int::from(c)) }.is_null()
            // SAFETY: see above.
            || (bsl && unsafe { rem_backslash(p) })
    };

    // First count the number of backslashes required.
    // Then allocate the memory and insert them.
    let mut length: usize = 1; // count the trailing NUL
    let mut p = string;
    // SAFETY: `p` stays inside the NUL-terminated `string`.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let l = unsafe { utfc_ptr2len(p) } as usize;
        if l > 1 {
            length += l; // count a multibyte char
            p = p.wrapping_add(l);
            continue;
        }
        if needs_escape(p) {
            length += 1; // count a backslash
        }
        length += 1; // count an ordinary char
        p = p.wrapping_add(1);
    }

    // SAFETY: xmalloc never returns NULL.
    let escaped_string = unsafe { xmalloc(length) }.cast::<c_char>();
    let mut p2 = escaped_string;
    let mut p = string;
    // SAFETY: as above.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let l = unsafe { utfc_ptr2len(p) } as usize;
        if l > 1 {
            // SAFETY: the count loop reserved `l` bytes for this character.
            unsafe { core::ptr::copy_nonoverlapping(p, p2, l) };
            p2 = p2.wrapping_add(l);
            p = p.wrapping_add(l); // skip multibyte char
            continue;
        }
        if needs_escape(p) {
            // SAFETY: counted above.
            unsafe { *p2 = cc };
            p2 = p2.wrapping_add(1);
        }
        // SAFETY: inside `string`.
        let c = unsafe { *p };
        // SAFETY: counted above.
        unsafe { *p2 = c };
        p2 = p2.wrapping_add(1);
        p = p.wrapping_add(1);
    }
    // SAFETY: the trailing NUL was counted.
    unsafe { *p2 = NUL };
    escaped_string
}

/// Save a copy of an unquoted string
///
/// Turns string like `a\bc"def\"ghi\\\n"jkl` into `a\bcdef"ghi\\njkl`, for use
/// in shell_build_argv: the only purpose of backslash is making next character
/// be treated literally inside the double quotes, if this character is
/// backslash or quote.
///
/// # Safety
/// `string` has `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strnsave_unquoted(
    string: *const c_char,
    length: usize,
) -> *mut c_char {
    debug_assert!(!string.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // SAFETY: caller contract.
    let s = unsafe { core::slice::from_raw_parts(string.cast::<u8>(), length) };
    let escape_cond = |i: usize, inquote: bool| {
        s[i] == b'\\' && inquote && i + 1 < length && matches!(s[i + 1], b'\\' | b'"')
    };

    let mut ret_length = 0usize;
    let mut inquote = false;
    let mut i = 0;
    while i < length {
        if s[i] == b'"' {
            inquote = !inquote;
        } else if escape_cond(i, inquote) {
            ret_length += 1;
            i += 1;
        } else {
            ret_length += 1;
        }
        i += 1;
    }

    // SAFETY: xmallocz never returns NULL and NUL-terminates.
    let ret = unsafe { xmallocz(ret_length) }.cast::<u8>();
    // SAFETY: `ret` has `ret_length` writable bytes before its NUL.
    let out = unsafe { core::slice::from_raw_parts_mut(ret, ret_length) };
    let mut rp = 0;
    inquote = false;
    i = 0;
    while i < length {
        if s[i] == b'"' {
            inquote = !inquote;
        } else if escape_cond(i, inquote) {
            i += 1;
            out[rp] = s[i];
            rp += 1;
        } else {
            out[rp] = s[i];
            rp += 1;
        }
        i += 1;
    }
    ret.cast()
}

/// Escape "string" for use as a shell argument with system().
/// This uses single quotes (the double-quote form is MS-Windows only and
/// stays in C, plan Q15).
/// Escape a newline, depending on the 'shell' option.
/// When "do_special" is true also replace "!", "%", "#" and things starting
/// with "<" like "<cfile>".
/// When "do_newline" is false do not escape newline unless it is csh shell.
///
/// The length count must match the copy loop exactly: a short count is a heap
/// overflow (plan (d)).
///
/// # Safety
/// `string` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strsave_shellescape(
    string: *const c_char,
    do_special: bool,
    do_newline: bool,
) -> *mut c_char {
    debug_assert!(!string.is_null(), "FUNC_ATTR_NONNULL_ALL");
    let mut l: usize = 0;

    // Only csh and similar shells expand '!' within single quotes.  For sh and
    // the like we must not put a backslash before it, it will be taken
    // literally.  If do_special is set the '!' will be escaped twice.
    // Csh also needs to have "\n" escaped twice when do_special is set.
    // SAFETY: reads 'shell'.
    let csh_like = unsafe { csh_like_shell() } != 0;

    // Fish shell uses '\' as an escape character within single quotes, so '\'
    // itself must be escaped to get a literal '\'.
    // SAFETY: reads 'shell'.
    let fish_like = unsafe { fish_like_shell() };

    // First count the number of extra bytes required.
    // SAFETY: caller contract.
    let mut length = unsafe { strlen(string) } + 3; // two quotes and a trailing NUL
    let mut p = string;
    // SAFETY: `p` stays inside the NUL-terminated `string` (find_cmdline_var
    // matches only bytes of the string, MB_PTR_ADV stops at its NUL).
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let c = unsafe { byte(p) };
        if c == b'\'' {
            length += 3; // ' => '\''
        }
        if (c == b'\n' && (csh_like || do_newline)) || (c == b'!' && (csh_like || do_special)) {
            length += 1; // insert backslash
            if csh_like && do_special {
                length += 1; // insert backslash
            }
        }
        // SAFETY: as above; `l` is writable.
        if do_special && unsafe { find_cmdline_var(p, &mut l) } >= 0 {
            length += 1; // insert backslash
            p = p.wrapping_add(l - 1);
        }
        // SAFETY: as above.
        if unsafe { *p } == b'\\' as c_char && fish_like {
            length += 1; // insert backslash
        }
        // SAFETY: as above.
        p = unsafe { mb_ptr_adv(p) };
    }

    // Allocate memory for the result and fill it.
    // SAFETY: xmalloc never returns NULL.
    let escaped_string = unsafe { xmalloc(length) }.cast::<c_char>();
    let mut d = escaped_string;
    let put = |d: &mut *mut c_char, c: u8| {
        // SAFETY: the count loop above reserved a byte for every write.
        unsafe { **d = c as c_char };
        *d = d.wrapping_add(1);
    };

    // add opening quote
    put(&mut d, b'\'');

    let mut p = string;
    // SAFETY: as for the count loop.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let c = unsafe { byte(p) };
        if c == b'\'' {
            put(&mut d, b'\'');
            put(&mut d, b'\\');
            put(&mut d, b'\'');
            put(&mut d, b'\'');
            p = p.wrapping_add(1);
            continue;
        }
        if (c == b'\n' && (csh_like || do_newline)) || (c == b'!' && (csh_like || do_special)) {
            put(&mut d, b'\\');
            if csh_like && do_special {
                put(&mut d, b'\\');
            }
            put(&mut d, c);
            p = p.wrapping_add(1);
            continue;
        }
        // SAFETY: as above; `l` is writable.
        if do_special && unsafe { find_cmdline_var(p, &mut l) } >= 0 {
            put(&mut d, b'\\'); // insert backslash
            // SAFETY: the variable's `l` bytes are in `string` and were counted.
            unsafe { core::ptr::copy_nonoverlapping(p, d, l) }; // copy the var
            d = d.wrapping_add(l);
            p = p.wrapping_add(l);
            continue;
        }
        if c == b'\\' && fish_like {
            put(&mut d, b'\\');
            put(&mut d, c);
            p = p.wrapping_add(1);
            continue;
        }

        // mb_copy_char(&p, &d)
        // SAFETY: as above.
        let n = unsafe { utfc_ptr2len(p) } as usize;
        // SAFETY: the character's bytes are in `string` and were counted.
        unsafe { core::ptr::copy(p, d, n) };
        d = d.wrapping_add(n);
        p = p.wrapping_add(n);
    }

    // add terminating quote and finish with a NUL
    put(&mut d, b'\'');
    put(&mut d, 0);
    escaped_string
}

/// Like vim_strsave(), but make all characters uppercase.
/// This uses ASCII lower-to-upper case translation, language independent.
///
/// # Safety
/// `string` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strsave_up(string: *const c_char) -> *mut c_char {
    debug_assert!(!string.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // SAFETY: caller contract.
    let n = unsafe { strlen(string) };
    // SAFETY: xmalloc never returns NULL.
    let p1 = unsafe { xmalloc(n + 1) }.cast::<c_char>();
    // SAFETY: `p1` has room for the string and its NUL.
    unsafe { vim_strcpy_up(p1, string) };
    p1
}

/// Like xstrnsave(), but make all characters uppercase.
/// This uses ASCII lower-to-upper case translation, language independent.
///
/// # Safety
/// `string` is readable up to `len` bytes or its NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strnsave_up(string: *const c_char, len: usize) -> *mut c_char {
    debug_assert!(!string.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // SAFETY: xmalloc never returns NULL.
    let p1 = unsafe { xmalloc(len.wrapping_add(1)) }.cast::<c_char>();
    // SAFETY: `p1` has room for `len` bytes and a NUL.
    unsafe { vim_strncpy_up(p1, string, len) };
    p1
}

/// ASCII lower-to-upper case translation, language independent.
///
/// # Safety
/// `p` is a writable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strup(mut p: *mut c_char) {
    debug_assert!(!p.is_null(), "FUNC_ATTR_NONNULL_ALL");
    loop {
        // SAFETY: caller contract.
        let c = unsafe { byte(p) };
        if c == 0 {
            break;
        }
        // SAFETY: caller contract.
        unsafe { *p = toupper_ascii_byte(c) as c_char };
        p = p.wrapping_add(1);
    }
}

/// strcpy plus vim_strup.
///
/// # Safety
/// `src` is NUL-terminated; `dst` has room for it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strcpy_up(mut dst: *mut c_char, mut src: *const c_char) {
    debug_assert!(!dst.is_null() && !src.is_null(), "FUNC_ATTR_NONNULL_ALL");
    loop {
        // SAFETY: caller contract.
        let c = unsafe { byte(src) };
        src = src.wrapping_add(1);
        if c == 0 {
            break;
        }
        // SAFETY: caller contract.
        unsafe { *dst = toupper_ascii_byte(c) as c_char };
        dst = dst.wrapping_add(1);
    }
    // SAFETY: caller contract.
    unsafe { *dst = NUL };
}

/// strncpy (NUL-terminated) plus vim_strup.
///
/// # Safety
/// `src` is readable up to `n` bytes or its NUL; `dst` has room for those and
/// a NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strncpy_up(
    mut dst: *mut c_char,
    mut src: *const c_char,
    mut n: usize,
) {
    debug_assert!(!dst.is_null() && !src.is_null(), "FUNC_ATTR_NONNULL_ALL");
    while n != 0 {
        n -= 1;
        // SAFETY: caller contract.
        let c = unsafe { byte(src) };
        src = src.wrapping_add(1);
        if c == 0 {
            break;
        }
        // SAFETY: caller contract.
        unsafe { *dst = toupper_ascii_byte(c) as c_char };
        dst = dst.wrapping_add(1);
    }
    // SAFETY: caller contract.
    unsafe { *dst = NUL };
}

/// memcpy (does not NUL-terminate) plus vim_strup.
///
/// # Safety
/// `src` has `n` readable bytes, `dst` `n` writable ones.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_memcpy_up(dst: *mut c_char, src: *const c_char, n: usize) {
    debug_assert!(!dst.is_null() && !src.is_null(), "FUNC_ATTR_NONNULL_ALL");
    for i in 0..n {
        // SAFETY: caller contract.
        let c = unsafe { byte(src.wrapping_add(i)) };
        // SAFETY: caller contract.
        unsafe { *dst.wrapping_add(i) = toupper_ascii_byte(c) as c_char };
    }
}

/// Multi-byte uppercase `src` into `dst`. `dst` must have room for the result.
/// In the worst case, the uppercased form needs `strlen(src) * MB_MAXBYTES` bytes plus NUL.
///
/// @return number of bytes written to `dst`, not including the NUL terminator.
///
/// # Safety
/// `src` is NUL-terminated; `dst` has room for the result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mb_strup_buf(src: *const c_char, dst: *mut c_char) -> usize {
    debug_assert!(!src.is_null() && !dst.is_null(), "FUNC_ATTR_NONNULL_ALL");
    let mut i: usize = 0;
    let mut p = src;
    // SAFETY: `p` stays inside the NUL-terminated `src`.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let ci = unsafe { utf_ptr2char_info(p) };
        // SAFETY: as above.
        let c = if ci.value < 0 {
            // SAFETY: as above.
            c_int::from(unsafe { byte(p) })
        } else {
            ci.value
        };
        // SAFETY: no preconditions.
        let up = unsafe { mb_toupper(c) };
        // SAFETY: caller contract: `dst` has room.
        i += unsafe { utf_char2bytes(up, dst.wrapping_add(i)) } as usize;
        p = p.wrapping_add(ci.len as usize);
    }
    // SAFETY: caller contract.
    unsafe { *dst.wrapping_add(i) = NUL };
    i
}

/// Make given string all upper-case or all lower-case
///
/// Handles multi-byte characters as good as possible.
///
/// @return [allocated] upper-cased string.
///
/// # Safety
/// `orig` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strcase_save(orig: *const c_char, upper: bool) -> *mut c_char {
    debug_assert!(!orig.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // Calculate the initial length and allocate memory for the result
    // SAFETY: caller contract.
    let mut orig_len = unsafe { strlen(orig) };
    // +1 for the null terminator
    // SAFETY: xmalloc never returns NULL.
    let mut res = unsafe { xmalloc(orig_len + 1) }.cast::<c_char>();
    // Index in the result string
    let mut res_index: usize = 0;
    // Current position in the original string
    let mut p = orig;

    // SAFETY: `p` stays inside the NUL-terminated `orig`.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let char_info = unsafe { utf_ptr2char_info(p) };
        let c = if char_info.value < 0 {
            // SAFETY: as above.
            c_int::from(unsafe { byte(p) })
        } else {
            char_info.value
        };
        let newc = if upper {
            // SAFETY: no preconditions.
            unsafe { mb_toupper(c) }
        } else {
            // SAFETY: no preconditions.
            unsafe { mb_tolower(c) }
        };
        // SAFETY: no preconditions.
        let newl = unsafe { utf_char2len(newc) } as usize;

        // Check if there's enough space in the allocated memory
        if res_index + newl > orig_len {
            // Need more space: allocate extra space for the new character and the null terminator
            let new_size = res_index + newl + 1;
            // SAFETY: `res` came from xmalloc/xrealloc.
            res = unsafe { xrealloc(res.cast(), new_size) }.cast();
            // Adjust the original length to the new size, minus the null terminator
            orig_len = new_size - 1;
        }

        // Write the possibly new character into the result string
        // SAFETY: `res` has room for `newl` more bytes and a NUL.
        unsafe { utf_char2bytes(newc, res.wrapping_add(res_index)) };
        // Move the index in the result string
        res_index += newl;
        // Move to the next character in the original string
        p = p.wrapping_add(char_info.len as usize);
    }

    // Null-terminate the result string
    // SAFETY: `res` has `orig_len + 1 > res_index` bytes.
    unsafe { *res.wrapping_add(res_index) = NUL };
    res
}

/// delete spaces at the end of a string
///
/// # Safety
/// `ptr` is a writable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn del_trailing_spaces(ptr: *mut c_char) {
    debug_assert!(!ptr.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // SAFETY: caller contract.
    let mut q = ptr.wrapping_add(unsafe { strlen(ptr) });
    loop {
        q = q.wrapping_sub(1);
        if q <= ptr {
            break;
        }
        // SAFETY: ptr < q < ptr + strlen(ptr): inside the string.
        let c = unsafe { *q };
        // SAFETY: q - 1 >= ptr.
        let prev = unsafe { *q.wrapping_sub(1) };
        if !(ascii_iswhite(c_int::from(c)) && prev != b'\\' as c_char && prev != CTRL_V) {
            break;
        }
        // SAFETY: as above.
        unsafe { *q = NUL };
    }
}

/// Case-insensitive `strequal`.
///
/// # Safety
/// `a` and `b` are NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn striequal(a: *const c_char, b: *const c_char) -> bool {
    (a.is_null() && b.is_null())
        // SAFETY: both are non-NULL and NUL-terminated.
        || (!a.is_null() && !b.is_null() && unsafe { strcasecmp(a, b) } == 0)
}

/// Compare two ASCII strings, for length "len", ignoring case, ignoring locale.
///
/// @return 0 for match, < 0 for smaller, > 0 for bigger
///
/// # Safety
/// Both strings are readable up to `len` bytes or their NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strnicmp_asc(
    mut s1: *const c_char,
    mut s2: *const c_char,
    mut len: usize,
) -> c_int {
    let mut i: c_int = 0;
    while len > 0 {
        // SAFETY: caller contract.
        let c1 = c_int::from(unsafe { *s1 });
        // SAFETY: caller contract.
        let c2 = c_int::from(unsafe { *s2 });
        i = tolower_asc(c1) - tolower_asc(c2);
        if i != 0 {
            break; // this character is different
        }
        if c1 == 0 {
            break; // strings match until NUL
        }
        s1 = s1.wrapping_add(1);
        s2 = s2.wrapping_add(1);
        len -= 1;
    }
    i
}

/// strchr() version which handles multibyte strings
///
/// @return Pointer to the first byte of the found character in string or NULL
///         if it was not found or character is invalid. NUL character is never
///         found, use `strlen()` instead.
///
/// # Safety
/// `string` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strchr(string: *const c_char, c: c_int) -> *mut c_char {
    debug_assert!(!string.is_null(), "FUNC_ATTR_NONNULL_ALL");
    if c <= 0 {
        null_mut()
    } else if c < 0x80 {
        // SAFETY: caller contract.
        unsafe { strchr(string, c) }
    } else {
        let mut u8char = [0 as c_char; MB_MAXBYTES + 1];
        // SAFETY: `u8char` has room for any encoded character.
        let len = unsafe { utf_char2bytes(c, u8char.as_mut_ptr()) } as usize;
        u8char[len] = NUL;
        // SAFETY: both are NUL-terminated.
        unsafe { strstr(string, u8char.as_ptr()) }
    }
}

/// qsort comparator of `sort_strings` (plan Q9).
///
/// # Safety
/// Called by qsort with pointers to two `char *` elements.
unsafe extern "C" fn sort_compare(s1: *const c_void, s2: *const c_void) -> c_int {
    // SAFETY: caller contract.
    let a = unsafe { *s1.cast::<*const c_char>() };
    // SAFETY: caller contract.
    let b = unsafe { *s2.cast::<*const c_char>() };
    // SAFETY: the elements are NUL-terminated strings.
    unsafe { strcmp(a, b) }
}

/// Sort an array of strings.
///
/// # Safety
/// `files` has `count` NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sort_strings(files: *mut *mut c_char, count: c_int) {
    // SAFETY: caller contract; the comparator matches the element type.
    unsafe {
        qsort(
            files.cast(),
            count as usize,
            size_of::<*mut c_char>(),
            Some(sort_compare),
        );
    }
}

/// Return true if string "s" contains a non-ASCII character (128 or higher).
/// When "s" is NULL false is returned.
///
/// # Safety
/// `s` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn has_non_ascii(s: *const c_char) -> bool {
    if s.is_null() {
        return false;
    }
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(s) }
        .to_bytes()
        .iter()
        .any(|&b| b >= 128)
}

/// Return true if string "s" contains a non-ASCII character (128 or higher).
/// When "s" is NULL false is returned.
///
/// # Safety
/// `s` is NULL or has `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn has_non_ascii_len(s: *const c_char, len: usize) -> bool {
    if s.is_null() {
        return false;
    }
    // SAFETY: caller contract.
    unsafe { core::slice::from_raw_parts(s.cast::<u8>(), len) }
        .iter()
        .any(|&b| b >= 128)
}

/// Concatenate two strings and return the result in allocated memory.
///
/// # Safety
/// Both strings are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn concat_str(str1: *const c_char, str2: *const c_char) -> *mut c_char {
    debug_assert!(!str1.is_null() && !str2.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // SAFETY: caller contract.
    let l = unsafe { strlen(str1) };
    // SAFETY: caller contract.
    let l2 = unsafe { strlen(str2) };
    // SAFETY: xmalloc never returns NULL.
    let dest = unsafe { xmalloc(l + l2 + 1) }.cast::<c_char>();
    // SAFETY: `dest` has room for both strings and the NUL.
    unsafe { core::ptr::copy_nonoverlapping(str1, dest, l) };
    // SAFETY: as above (includes str2's NUL).
    unsafe { core::ptr::copy_nonoverlapping(str2, dest.wrapping_add(l), l2 + 1) };
    dest
}

/// Reverse text into allocated memory.
///
/// @return  the allocated string.
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reverse_text(s: *mut c_char) -> *mut c_char {
    debug_assert!(!s.is_null(), "FUNC_ATTR_NONNULL_ALL");
    // SAFETY: caller contract.
    let len = unsafe { strlen(s) };
    // SAFETY: xmalloc never returns NULL.
    let rev = unsafe { xmalloc(len + 1) }.cast::<c_char>();
    let mut s_i = 0usize;
    let mut rev_i = len;
    while s_i < len {
        // SAFETY: `s + s_i` is inside the string.
        let mb_len = unsafe { utfc_ptr2len(s.wrapping_add(s_i)) } as usize;
        rev_i = rev_i.wrapping_sub(mb_len);
        // SAFETY: utfc_ptr2len never passes the NUL, so the character fits
        // at rev_i.
        unsafe { core::ptr::copy(s.wrapping_add(s_i), rev.wrapping_add(rev_i), mb_len) };
        s_i += mb_len;
    }
    // SAFETY: `rev` has len + 1 bytes.
    unsafe { *rev.wrapping_add(len) = NUL };
    rev
}

/// Replace all occurrences of "what" with "rep" in "src". If no replacement happens then NULL is
/// returned otherwise return a newly allocated string.
///
/// @return [allocated] Copy of the string.
///
/// # Safety
/// The three strings are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strrep(
    mut src: *const c_char,
    what: *const c_char,
    rep: *const c_char,
) -> *mut c_char {
    let mut pos = src;
    // SAFETY: caller contract.
    let whatlen = unsafe { strlen(what) };

    // Count occurrences
    let mut count: usize = 0;
    loop {
        // SAFETY: `pos` is inside `src`, both NUL-terminated.
        pos = unsafe { strstr(pos, what) };
        if pos.is_null() {
            break;
        }
        count += 1;
        pos = pos.wrapping_add(whatlen);
    }

    if count == 0 {
        return null_mut();
    }

    // SAFETY: caller contract.
    let replen = unsafe { strlen(rep) };
    // SAFETY: caller contract.
    let srclen = unsafe { strlen(src) };
    // size_t arithmetic as in C: wraps when `rep` is shorter than `what`.
    let size = srclen
        .wrapping_add(count.wrapping_mul(replen.wrapping_sub(whatlen)))
        .wrapping_add(1);
    // SAFETY: xmalloc never returns NULL.
    let ret = unsafe { xmalloc(size) }.cast::<c_char>();
    let mut ptr = ret;
    loop {
        // SAFETY: as above.
        let pos = unsafe { strstr(src, what) };
        if pos.is_null() {
            break;
        }
        let idx = pos as usize - src as usize;
        // SAFETY: `ret` was sized for every copy.
        unsafe { core::ptr::copy_nonoverlapping(src, ptr, idx) };
        ptr = ptr.wrapping_add(idx);
        // SAFETY: as above.
        unsafe { core::ptr::copy_nonoverlapping(rep, ptr, replen + 1) };
        ptr = ptr.wrapping_add(replen);
        src = pos.wrapping_add(whatlen);
    }

    // Copy remaining
    // SAFETY: as above.
    let rest = unsafe { strlen(src) };
    // SAFETY: as above.
    unsafe { core::ptr::copy_nonoverlapping(src, ptr, rest + 1) };
    ret
}

// ---------------------------------------------------------------------------
// Eval functions.

/// `&argvars[n]`
fn arg(argvars: *mut typval_T, n: usize) -> *mut typval_T {
    argvars.wrapping_add(n)
}

/// `argvars[n].v_type`
///
/// # Safety
/// `argvars` has more than `n` entries.
unsafe fn arg_type(argvars: *mut typval_T, n: usize) -> VarType::Type {
    // SAFETY: caller contract.
    unsafe { (*arg(argvars, n)).v_type }
}

/// `argvars[n].v_type != VAR_UNKNOWN`
///
/// # Safety
/// `argvars` has more than `n` entries.
unsafe fn has_arg(argvars: *mut typval_T, n: usize) -> bool {
    // SAFETY: caller contract.
    let t = unsafe { arg_type(argvars, n) };
    t != VarType::VAR_UNKNOWN
}

/// `rettv->vval.v_number = n`
///
/// # Safety
/// `rettv` is writable.
unsafe fn set_number(rettv: *mut typval_T, n: varnumber_T) {
    // SAFETY: caller contract.
    let vval = unsafe { &mut (*rettv).vval };
    vval.v_number = n;
}

/// `rettv->v_type = VAR_STRING; rettv->vval.v_string = s`
///
/// # Safety
/// `rettv` is writable.
unsafe fn set_string(rettv: *mut typval_T, s: *mut c_char) {
    // SAFETY: caller contract.
    let tv = unsafe { &mut *rettv };
    tv.v_type = VarType::VAR_STRING;
    tv.vval.v_string = s;
}

/// `semsg(_(e_using_number_as_bool_nr), n)`
fn emsg_number_as_bool(n: varnumber_T) {
    // SAFETY: the message is NUL-terminated.
    let m = unsafe { tr_ptr(cmsg!(e_using_number_as_bool_nr)) };
    // SAFETY: "%d" with a varnumber_T, as in C.
    unsafe { semsg(m, n) };
}

/// `utf_ptr2len` or `utfc_ptr2len`
type Ptr2Len = unsafe extern "C" fn(*const c_char) -> c_int;

/// `*p` as a (signed) char, or the code point when the character is longer.
///
/// # Safety
/// `p` points into a NUL-terminated string.
unsafe fn char_or_byte(p: *const c_char, clen: c_int) -> c_int {
    if clen > 1 {
        // SAFETY: caller contract.
        unsafe { utf_ptr2char(p) }
    } else {
        // SAFETY: caller contract.
        c_int::from(unsafe { *p })
    }
}

/// Implementation of "byteidx()" and "byteidxcomp()" functions
///
/// # Safety
/// As for the eval functions.
unsafe fn byteidx_common(argvars: *mut typval_T, rettv: *mut typval_T, comp: bool) {
    // SAFETY: caller contract.
    unsafe { set_number(rettv, -1) };

    // SAFETY: argvars[0] and [1] exist.
    let str_ = unsafe { tv_get_string_chk(arg(argvars, 0)) };
    // SAFETY: as above.
    let mut idx = unsafe { tv_get_number_chk(arg(argvars, 1), null_mut()) };
    if str_.is_null() || idx < 0 {
        return;
    }

    let mut utf16idx: varnumber_T = 0;
    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 2) } {
        let mut error = false;
        // SAFETY: argvars[2] exists.
        utf16idx = unsafe { tv_get_bool_chk(arg(argvars, 2), &mut error) };
        if error {
            return;
        }
        if !(0..=1).contains(&utf16idx) {
            emsg_number_as_bool(utf16idx);
            return;
        }
    }

    let ptr2len: Ptr2Len = if comp { utf_ptr2len } else { utfc_ptr2len };

    let mut t = str_;
    while idx > 0 {
        // SAFETY: `t` stays inside the NUL-terminated string.
        if unsafe { *t } == NUL {
            // EOL reached.
            return;
        }
        if utf16idx != 0 {
            // SAFETY: as above.
            let clen = unsafe { ptr2len(t) };
            // SAFETY: as above.
            let c = unsafe { char_or_byte(t, clen) };
            if c > 0xFFFF {
                idx -= 1;
            }
            if idx > 0 {
                t = t.wrapping_add(clen as usize);
            }
        } else if idx > 0 {
            // SAFETY: as above.
            t = t.wrapping_add(unsafe { ptr2len(t) } as usize);
        }
        idx -= 1;
    }
    // SAFETY: caller contract.
    unsafe { set_number(rettv, (t as isize - str_ as isize) as varnumber_T) };
}

/// "byteidx()" function
///
/// # Safety
/// Called by the evaluator: `argvars` holds the arguments (ended by
/// VAR_UNKNOWN), `rettv` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_byteidx(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { byteidx_common(argvars, rettv, false) };
}

/// "byteidxcomp()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_byteidxcomp(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { byteidx_common(argvars, rettv, true) };
}

/// "charidx()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_charidx(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { set_number(rettv, -1) };

    // The checks: argvars ends with VAR_UNKNOWN; each check only looks at an
    // index when the earlier ones exist.
    // SAFETY: see above.
    if unsafe { tv_check_for_string_arg(argvars, 0) } == FAIL
        // SAFETY: see above.
        || unsafe { tv_check_for_number_arg(argvars, 1) } == FAIL
        // SAFETY: see above.
        || unsafe { tv_check_for_opt_bool_arg(argvars, 2) } == FAIL
        // SAFETY: see above.
        || (unsafe { has_arg(argvars, 2) }
            // SAFETY: see above.
            && unsafe { tv_check_for_opt_bool_arg(argvars, 3) } == FAIL)
    {
        return;
    }

    // SAFETY: argvars[0] and [1] exist.
    let str_ = unsafe { tv_get_string_chk(arg(argvars, 0)) };
    // SAFETY: as above.
    let mut idx = unsafe { tv_get_number_chk(arg(argvars, 1), null_mut()) };
    if str_.is_null() || idx < 0 {
        return;
    }

    let mut countcc: varnumber_T = 0;
    let mut utf16idx: varnumber_T = 0;
    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 2) } {
        // SAFETY: argvars[2] exists.
        countcc = unsafe { tv_get_bool(arg(argvars, 2)) };
        // SAFETY: argvars ends with VAR_UNKNOWN after [2].
        if unsafe { has_arg(argvars, 3) } {
            // SAFETY: argvars[3] exists.
            utf16idx = unsafe { tv_get_bool(arg(argvars, 3)) };
        }
    }

    let ptr2len: Ptr2Len = if countcc != 0 {
        utf_ptr2len
    } else {
        utfc_ptr2len
    };

    let end = str_.wrapping_offset(idx as isize);
    let mut p = str_;
    let mut len: c_int = 0;
    loop {
        let more = if utf16idx != 0 { idx >= 0 } else { p <= end };
        if !more {
            break;
        }
        // SAFETY: `p` stays inside the NUL-terminated string.
        if unsafe { *p } == NUL {
            // If the index is exactly the number of bytes or utf-16 code units
            // in the string then return the length of the string in characters.
            let at_end = if utf16idx != 0 { idx == 0 } else { p == end };
            if at_end {
                // SAFETY: caller contract.
                unsafe { set_number(rettv, varnumber_T::from(len)) };
            }
            return;
        }
        if utf16idx != 0 {
            idx -= 1;
            // SAFETY: as above.
            let clen = unsafe { ptr2len(p) };
            // SAFETY: as above.
            let c = unsafe { char_or_byte(p, clen) };
            if c > 0xFFFF {
                idx -= 1;
            }
        }
        // SAFETY: as above.
        p = p.wrapping_add(unsafe { ptr2len(p) } as usize);
        len += 1;
    }

    let n = if len > 0 {
        varnumber_T::from(len - 1)
    } else {
        0
    };
    // SAFETY: caller contract.
    unsafe { set_number(rettv, n) };
}

/// "str2list()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_str2list(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { tv_list_alloc_ret(rettv, nvim_sys::ListLenSpecials::kListLenUnknown as _) };
    // SAFETY: argvars[0] exists.
    let mut p = unsafe { tv_get_string(arg(argvars, 0)) };

    // SAFETY: `p` stays inside the NUL-terminated string.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let c = unsafe { utf_ptr2char(p) };
        // SAFETY: caller contract.
        let vval = unsafe { &(*rettv).vval };
        // SAFETY: tv_list_alloc_ret set the list.
        let l = unsafe { vval.v_list };
        // SAFETY: `l` is the new list.
        unsafe { tv_list_append_number(l, varnumber_T::from(c)) };
        // SAFETY: as above.
        p = p.wrapping_add(unsafe { utf_ptr2len(p) } as usize);
    }
}

/// "str2nr()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_str2nr(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    let mut base: c_int = 10;
    let mut what: c_int = 0;

    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 1) } {
        // SAFETY: argvars[1] exists.
        base = unsafe { tv_get_number(arg(argvars, 1)) } as c_int;
        if base != 2 && base != 8 && base != 10 && base != 16 {
            // SAFETY: e_invarg is NUL-terminated.
            let m = unsafe { tr_ptr(cmsg!(e_invarg)) };
            // SAFETY: as above.
            unsafe { emsg(m) };
            return;
        }
        // SAFETY: argvars ends with VAR_UNKNOWN after [1]; [2] exists then.
        if unsafe { has_arg(argvars, 2) } && unsafe { tv_get_bool(arg(argvars, 2)) } != 0 {
            what |= STR2NR_QUOTE;
        }
    }

    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: the result is NUL-terminated.
    let mut p = unsafe { skipwhite(s) };
    // SAFETY: as above.
    let c = unsafe { *p };
    let isneg = c == b'-' as c_char;
    if c == b'+' as c_char || c == b'-' as c_char {
        // SAFETY: as above.
        p = unsafe { skipwhite(p.wrapping_add(1)) };
    }
    match base {
        2 => what |= STR2NR_BIN | STR2NR_FORCE,
        8 => what |= STR2NR_OCT | STR2NR_OOCT | STR2NR_FORCE,
        16 => what |= STR2NR_HEX | STR2NR_FORCE,
        _ => {}
    }
    let mut n: varnumber_T = 0;
    // SAFETY: `p` is NUL-terminated; `n` is writable.
    unsafe {
        vim_str2nr(
            p,
            null_mut(),
            null_mut(),
            what,
            &mut n,
            null_mut(),
            0,
            false,
            null_mut(),
        );
    }
    // Text after the number is silently ignored.
    // SAFETY: caller contract.
    unsafe { set_number(rettv, if isneg { n.wrapping_neg() } else { n }) };
}

/// "strgetchar()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strgetchar(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { set_number(rettv, -1) };

    // SAFETY: argvars[0] exists.
    let str_ = unsafe { tv_get_string_chk(arg(argvars, 0)) };
    if str_.is_null() {
        return;
    }
    let mut error = false;
    // SAFETY: argvars[1] exists.
    let mut charidx = unsafe { tv_get_number_chk(arg(argvars, 1), &mut error) };
    if error {
        return;
    }

    // SAFETY: NUL-terminated.
    let len = unsafe { strlen(str_) };
    let mut byteidx: usize = 0;

    while charidx >= 0 && byteidx < len {
        if charidx == 0 {
            // SAFETY: byteidx < len.
            let c = unsafe { utf_ptr2char(str_.wrapping_add(byteidx)) };
            // SAFETY: caller contract.
            unsafe { set_number(rettv, varnumber_T::from(c)) };
            break;
        }
        charidx -= 1;
        // SAFETY: byteidx < len.
        byteidx += unsafe { utf_ptr2len(str_.wrapping_add(byteidx)) } as usize;
    }
}

/// "stridx()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_stridx(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { set_number(rettv, -1) };

    let mut buf = [0 as c_char; NUMBUFLEN];
    // SAFETY: argvars[1] exists.
    let needle = unsafe { tv_get_string_chk(arg(argvars, 1)) };
    // SAFETY: argvars[0] exists; `buf` has NUMBUFLEN bytes.
    let mut haystack = unsafe { tv_get_string_buf_chk(arg(argvars, 0), buf.as_mut_ptr()) };
    let haystack_start = haystack;
    if needle.is_null() || haystack.is_null() {
        return; // Type error; errmsg already given.
    }

    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 2) } {
        let mut error = false;
        // SAFETY: argvars[2] exists.
        let start_idx = unsafe { tv_get_number_chk(arg(argvars, 2), &mut error) } as isize;
        // SAFETY: NUL-terminated.
        if error || start_idx >= unsafe { strlen(haystack) } as isize {
            return;
        }
        if start_idx >= 0 {
            haystack = haystack.wrapping_offset(start_idx);
        }
    }

    // SAFETY: both NUL-terminated.
    let pos = unsafe { strstr(haystack, needle) };
    if !pos.is_null() {
        let n = (pos as isize - haystack_start as isize) as varnumber_T;
        // SAFETY: caller contract.
        unsafe { set_number(rettv, n) };
    }
}

/// "string()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_string(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { encode_tv2string(arg(argvars, 0), null_mut()) };
    // SAFETY: caller contract.
    unsafe { set_string(rettv, s) };
}

/// "strlen()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strlen(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: the result is NUL-terminated.
    let n = unsafe { strlen(s) };
    // SAFETY: caller contract.
    unsafe { set_number(rettv, n as varnumber_T) };
}

/// `mb_ptr2char_adv` or `mb_cptr2char_adv`
type Ptr2CharAdv = unsafe extern "C" fn(*mut *const c_char) -> c_int;

/// # Safety
/// As for the eval functions.
unsafe fn strchar_common(argvars: *mut typval_T, rettv: *mut typval_T, skipcc: bool) {
    // SAFETY: argvars[0] exists.
    let mut s = unsafe { tv_get_string(arg(argvars, 0)) };
    let mut len: varnumber_T = 0;
    let func_mb_ptr2char_adv: Ptr2CharAdv = if skipcc {
        mb_ptr2char_adv
    } else {
        mb_cptr2char_adv
    };
    // SAFETY: `s` stays inside the NUL-terminated string.
    while unsafe { *s } != NUL {
        // SAFETY: as above.
        unsafe { func_mb_ptr2char_adv(&mut s) };
        len += 1;
    }
    // SAFETY: caller contract.
    unsafe { set_number(rettv, len) };
}

/// "strcharlen()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strcharlen(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { strchar_common(argvars, rettv, true) };
}

/// "strchars()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strchars(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    let mut skipcc: varnumber_T = 0;

    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 1) } {
        let mut error = false;
        // SAFETY: argvars[1] exists.
        skipcc = unsafe { tv_get_bool_chk(arg(argvars, 1), &mut error) };
        if error {
            return;
        }
        if !(0..=1).contains(&skipcc) {
            emsg_number_as_bool(skipcc);
            return;
        }
    }

    // SAFETY: caller contract.
    unsafe { strchar_common(argvars, rettv, skipcc != 0) };
}

/// "strutf16len()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strutf16len(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { set_number(rettv, -1) };

    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { tv_check_for_string_arg(argvars, 0) } == FAIL
        // SAFETY: as above.
        || unsafe { tv_check_for_opt_bool_arg(argvars, 1) } == FAIL
    {
        return;
    }

    let mut countcc: varnumber_T = 0;
    // SAFETY: as above.
    if unsafe { has_arg(argvars, 1) } {
        // SAFETY: argvars[1] exists.
        countcc = unsafe { tv_get_bool(arg(argvars, 1)) };
    }

    // SAFETY: argvars[0] exists.
    let mut s = unsafe { tv_get_string(arg(argvars, 0)) };
    let mut len: varnumber_T = 0;
    let func_mb_ptr2char_adv: Ptr2CharAdv = if countcc != 0 {
        mb_cptr2char_adv
    } else {
        mb_ptr2char_adv
    };
    // SAFETY: `s` stays inside the NUL-terminated string.
    while unsafe { *s } != NUL {
        // SAFETY: as above.
        let ch = unsafe { func_mb_ptr2char_adv(&mut s) };
        if ch > 0xFFFF {
            len += 1;
        }
        len += 1;
    }
    // SAFETY: caller contract.
    unsafe { set_number(rettv, len) };
}

/// "strdisplaywidth()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strdisplaywidth(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string(arg(argvars, 0)) };
    let mut col: c_int = 0;

    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 1) } {
        // SAFETY: argvars[1] exists.
        col = unsafe { tv_get_number(arg(argvars, 1)) } as c_int;
    }

    // SAFETY: `s` is NUL-terminated (linetabsize_col does not write to it).
    let w = unsafe { linetabsize_col(col, s.cast_mut()) };
    // SAFETY: caller contract.
    unsafe { set_number(rettv, varnumber_T::from(w.wrapping_sub(col))) };
}

/// "strwidth()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strwidth(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    let mut ret: varnumber_T = 0;
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: NUL-terminated.
    let chr = unsafe { utf_ptr2char_info(s) };
    let mut ci = StrCharInfo { ptr: s, chr };
    // SAFETY: `ci.ptr` stays inside the NUL-terminated string.
    while unsafe { *ci.ptr } != NUL {
        // utf_ClusterInfo(ci), inline as in mbyte.h; only the cells of a
        // non-ASCII base character are used.
        let next = ci.ptr.wrapping_add(ci.chr.len as usize);
        // SAFETY: `next` is at most the NUL.
        let nb = unsafe { byte(next) };
        let (cells, next_ci) = if nb < 0x80 {
            let cells = if ci.chr.value < 0x80 {
                0 // not used
            } else {
                // SAFETY: no preconditions.
                unsafe { utf_char2cells(ci.chr.value) }
            };
            let chr = CharInfo {
                value: i32::from(nb),
                len: 1,
            };
            (cells, StrCharInfo { ptr: next, chr })
        } else {
            let mut scratch = c_int::MAX;
            // SAFETY: `ci` describes a character of the NUL-terminated string.
            let cli: ClusterInfo = unsafe { utf_ClusterInfo_impl(ci, &mut scratch) };
            (cli.cells, cli.next)
        };
        // "A Tab character is counted as one cell"
        ret += if ci.chr.value < 0x80 {
            1
        } else {
            varnumber_T::from(cells)
        };
        ci = next_ci;
    }
    // SAFETY: caller contract.
    unsafe { set_number(rettv, ret) };
}

/// `utfc_ptr2len` when `skipcc`, else `utf_ptr2len`.
///
/// # Safety
/// `p` points into a NUL-terminated string.
unsafe fn char_len(p: *const c_char, skipcc: bool) -> c_int {
    if skipcc {
        // SAFETY: caller contract.
        unsafe { utfc_ptr2len(p) }
    } else {
        // SAFETY: caller contract.
        unsafe { utf_ptr2len(p) }
    }
}

/// "strcharpart()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strcharpart(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let p = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: NUL-terminated.
    let slen = unsafe { strlen(p) };

    let mut nbyte: c_int = 0;
    let mut skipcc: varnumber_T = 0;
    let mut error = false;
    // SAFETY: argvars[1] exists.
    let mut nchar = unsafe { tv_get_number_chk(arg(argvars, 1), &mut error) };
    if !error {
        // SAFETY: argvars ends with VAR_UNKNOWN; [3] is looked at only when
        // [2] exists.
        if unsafe { has_arg(argvars, 2) } && unsafe { has_arg(argvars, 3) } {
            // SAFETY: argvars[3] exists.
            skipcc = unsafe { tv_get_bool_chk(arg(argvars, 3), &mut error) };
            if error {
                return;
            }
            if !(0..=1).contains(&skipcc) {
                emsg_number_as_bool(skipcc);
                return;
            }
        }

        if nchar > 0 {
            while nchar > 0 && (nbyte as usize) < slen {
                // SAFETY: nbyte < slen: inside the string.
                let l = unsafe { char_len(p.wrapping_add(nbyte as usize), skipcc != 0) };
                nbyte = nbyte.wrapping_add(l);
                nchar -= 1;
            }
        } else {
            nbyte = nchar as c_int;
        }
    }
    let mut len: c_int = 0;
    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 2) } {
        // SAFETY: argvars[2] exists.
        let mut charlen = unsafe { tv_get_number(arg(argvars, 2)) } as c_int;
        while charlen > 0 && nbyte.wrapping_add(len) < slen as c_int {
            let off = nbyte.wrapping_add(len);

            if off < 0 {
                len += 1;
            } else {
                // SAFETY: 0 <= off < slen: inside the string.
                let l = unsafe { char_len(p.wrapping_add(off as usize), skipcc != 0) };
                len = len.wrapping_add(l);
            }
            charlen -= 1;
        }
    } else {
        len = (slen as c_int).wrapping_sub(nbyte); // default: all bytes that are available.
    }

    // Only return the overlap between the specified part and the actual
    // string.
    if nbyte < 0 {
        len = len.wrapping_add(nbyte);
        nbyte = 0;
    } else if nbyte as usize > slen {
        nbyte = slen as c_int;
    }
    if len < 0 {
        len = 0;
    } else if nbyte.wrapping_add(len) > slen as c_int {
        len = slen as c_int - nbyte;
    }

    // SAFETY: nbyte + len <= slen.
    let s = unsafe { xmemdupz(p.wrapping_add(nbyte as usize).cast(), len as usize) };
    // SAFETY: caller contract.
    unsafe { set_string(rettv, s.cast()) };
}

/// "strpart()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strpart(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    let mut error = false;

    // SAFETY: argvars[0] exists.
    let p = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: NUL-terminated.
    let slen = unsafe { strlen(p) } as varnumber_T;

    // SAFETY: argvars[1] exists.
    let mut n = unsafe { tv_get_number_chk(arg(argvars, 1), &mut error) };
    let mut len: varnumber_T = if error {
        0
    // SAFETY: argvars ends with VAR_UNKNOWN.
    } else if unsafe { has_arg(argvars, 2) } {
        // SAFETY: argvars[2] exists.
        unsafe { tv_get_number(arg(argvars, 2)) }
    } else {
        slen.wrapping_sub(n) // Default len: all bytes that are available.
    };

    // Only return the overlap between the specified part and the actual
    // string.
    if n < 0 {
        len = len.wrapping_add(n);
        n = 0;
    } else if n > slen {
        n = slen;
    }
    if len < 0 {
        len = 0;
    } else if n.wrapping_add(len) > slen {
        len = slen - n;
    }

    // SAFETY: argvars ends with VAR_UNKNOWN; [3] is looked at only when [2]
    // exists.
    if unsafe { has_arg(argvars, 2) } && unsafe { has_arg(argvars, 3) } {
        // length in characters
        let mut off: i64 = n;
        while off < slen && len > 0 {
            // SAFETY: off < slen: inside the string.
            off += i64::from(unsafe { utfc_ptr2len(p.wrapping_add(off as usize)) });
            len -= 1;
        }
        len = off - n;
    }

    // SAFETY: n + len <= slen.
    let s = unsafe { xmemdupz(p.wrapping_add(n as usize).cast(), len as usize) };
    // SAFETY: caller contract.
    unsafe { set_string(rettv, s.cast()) };
}

/// "strridx()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strridx(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    let mut buf = [0 as c_char; NUMBUFLEN];
    // SAFETY: argvars[1] exists.
    let needle = unsafe { tv_get_string_chk(arg(argvars, 1)) };
    // SAFETY: argvars[0] exists; `buf` has NUMBUFLEN bytes.
    let haystack = unsafe { tv_get_string_buf_chk(arg(argvars, 0), buf.as_mut_ptr()) };

    // SAFETY: caller contract.
    unsafe { set_number(rettv, -1) };
    if needle.is_null() || haystack.is_null() {
        return; // Type error; errmsg already given.
    }

    // SAFETY: NUL-terminated.
    let haystack_len = unsafe { strlen(haystack) };
    // SAFETY: argvars ends with VAR_UNKNOWN.
    let end_idx: isize = if unsafe { has_arg(argvars, 2) } {
        // Third argument: upper limit for index.
        // SAFETY: argvars[2] exists.
        let e = unsafe { tv_get_number_chk(arg(argvars, 2), null_mut()) } as isize;
        if e < 0 {
            return; // Can never find a match.
        }
        e
    } else {
        haystack_len as isize
    };

    let limit = haystack.wrapping_offset(end_idx);
    let mut lastmatch: *const c_char = core::ptr::null();
    // SAFETY: NUL-terminated.
    if unsafe { *needle } == NUL {
        // Empty string matches past the end.
        lastmatch = limit;
    } else {
        let mut rest = haystack;
        // SAFETY: `rest` stays inside the NUL-terminated haystack.
        while unsafe { *rest } != NUL {
            // SAFETY: as above.
            rest = unsafe { strstr(rest, needle) };
            if rest.is_null() || rest > limit {
                break;
            }
            lastmatch = rest;
            rest = rest.wrapping_add(1);
        }
    }

    if !lastmatch.is_null() {
        let n = (lastmatch as isize).wrapping_sub(haystack as isize) as varnumber_T;
        // SAFETY: caller contract.
        unsafe { set_number(rettv, n) };
    }
}

/// "strtrans()" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_strtrans(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: the result is NUL-terminated.
    let s = unsafe { transstr(s, true) };
    // SAFETY: caller contract.
    unsafe { set_string(rettv, s) };
}

/// "utf16idx()" function
///
/// Converts a byte or character offset in a string to the corresponding UTF-16
/// code unit offset.
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_utf16idx(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { set_number(rettv, -1) };

    // The checks: argvars ends with VAR_UNKNOWN; each check only looks at an
    // index when the earlier ones exist.
    // SAFETY: see above.
    if unsafe { tv_check_for_string_arg(argvars, 0) } == FAIL
        // SAFETY: see above.
        || unsafe { tv_check_for_opt_number_arg(argvars, 1) } == FAIL
        // SAFETY: see above.
        || unsafe { tv_check_for_opt_bool_arg(argvars, 2) } == FAIL
        // SAFETY: see above.
        || (unsafe { has_arg(argvars, 2) }
            // SAFETY: see above.
            && unsafe { tv_check_for_opt_bool_arg(argvars, 3) } == FAIL)
    {
        return;
    }

    // SAFETY: argvars[0] and [1] exist.
    let str_ = unsafe { tv_get_string_chk(arg(argvars, 0)) };
    // SAFETY: as above.
    let mut idx = unsafe { tv_get_number_chk(arg(argvars, 1), null_mut()) };
    if str_.is_null() || idx < 0 {
        return;
    }

    let mut countcc: varnumber_T = 0;
    let mut charidx: varnumber_T = 0;
    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { has_arg(argvars, 2) } {
        // SAFETY: argvars[2] exists.
        countcc = unsafe { tv_get_bool(arg(argvars, 2)) };
        // SAFETY: argvars ends with VAR_UNKNOWN after [2].
        if unsafe { has_arg(argvars, 3) } {
            // SAFETY: argvars[3] exists.
            charidx = unsafe { tv_get_bool(arg(argvars, 3)) };
        }
    }

    let ptr2len: Ptr2Len = if countcc != 0 {
        utf_ptr2len
    } else {
        utfc_ptr2len
    };

    let end = str_.wrapping_offset(idx as isize);
    let mut p = str_;
    let mut len: c_int = 0;
    let mut utf16idx: c_int = 0;
    loop {
        let more = if charidx != 0 { idx >= 0 } else { p <= end };
        if !more {
            break;
        }
        // SAFETY: `p` stays inside the NUL-terminated string.
        if unsafe { *p } == NUL {
            // If the index is exactly the number of bytes or characters in the
            // string then return the length of the string in utf-16 code units.
            let at_end = if charidx != 0 { idx == 0 } else { p == end };
            if at_end {
                // SAFETY: caller contract.
                unsafe { set_number(rettv, varnumber_T::from(len)) };
            }
            return;
        }
        utf16idx = len;
        // SAFETY: as above.
        let clen = unsafe { ptr2len(p) };
        // SAFETY: as above.
        let c = unsafe { char_or_byte(p, clen) };
        if c > 0xFFFF {
            len += 1;
        }
        p = p.wrapping_add(clen as usize);
        if charidx != 0 {
            idx -= 1;
        }
        len += 1;
    }

    // SAFETY: caller contract.
    unsafe { set_number(rettv, varnumber_T::from(utf16idx)) };
}

/// "tolower(string)" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_tolower(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: the result is NUL-terminated.
    let s = unsafe { strcase_save(s, false) };
    // SAFETY: caller contract.
    unsafe { set_string(rettv, s) };
}

/// "toupper(string)" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_toupper(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: the result is NUL-terminated.
    let s = unsafe { strcase_save(s, true) };
    // SAFETY: caller contract.
    unsafe { set_string(rettv, s) };
}

/// The body of `f_tr` up to its `goto error`: appends the translation of
/// `in_str` to `ga`. Returns false where C jumps to `error`.
///
/// # Safety
/// The three strings are NUL-terminated and `ga` is initialised for bytes.
unsafe fn tr_translate(
    mut in_str: *const c_char,
    fromstr: *const c_char,
    tostr: *const c_char,
    ga: &mut garray_T,
) -> bool {
    // fromstr and tostr have to contain the same number of chars.
    let mut first = true;
    // All the loops: every pointer walks one of the three NUL-terminated
    // strings and stops at its NUL.
    // SAFETY: see above.
    while unsafe { *in_str } != NUL {
        let mut cpstr = in_str;
        // SAFETY: see above.
        let inlen = unsafe { utfc_ptr2len(in_str) };
        let mut cplen = inlen;
        let mut idx: c_int = 0;
        let mut p = fromstr;
        // SAFETY: see above.
        while unsafe { *p } != NUL {
            // SAFETY: see above.
            let fromlen = unsafe { utfc_ptr2len(p) };
            // SAFETY: see above (strncmp stops at a NUL).
            if fromlen == inlen && unsafe { strncmp(in_str, p, inlen as _) } == 0 {
                p = tostr;
                // SAFETY: see above.
                while unsafe { *p } != NUL {
                    // SAFETY: see above.
                    let tolen = unsafe { utfc_ptr2len(p) };
                    let hit = idx == 0;
                    idx -= 1;
                    if hit {
                        cplen = tolen;
                        cpstr = p;
                        break;
                    }
                    p = p.wrapping_add(tolen as usize);
                }
                // SAFETY: see above.
                if unsafe { *p } == NUL {
                    // tostr is shorter than fromstr.
                    return false;
                }
                break;
            }
            idx += 1;
            p = p.wrapping_add(fromlen as usize);
        }

        if first && cpstr == in_str {
            // Check that fromstr and tostr have the same number of
            // (multi-byte) characters.  Done only once when a character
            // of in_str doesn't appear in fromstr.
            first = false;
            let mut p = tostr;
            // SAFETY: see above.
            while unsafe { *p } != NUL {
                // SAFETY: see above.
                let tolen = unsafe { utfc_ptr2len(p) };
                idx -= 1;
                p = p.wrapping_add(tolen as usize);
            }
            if idx != 0 {
                return false;
            }
        }

        // SAFETY: `ga` is initialised.
        unsafe { ga_grow(ga, cplen) };
        let dst = ga.ga_data.cast::<c_char>().wrapping_add(ga.ga_len as usize);
        // SAFETY: ga_grow made room for `cplen` bytes; `cpstr` has them.
        unsafe { core::ptr::copy(cpstr, dst, cplen as usize) };
        ga.ga_len += cplen;

        in_str = in_str.wrapping_add(inlen as usize);
    }
    true
}

/// "tr(string, fromstr, tostr)" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_tr(argvars: *mut typval_T, rettv: *mut typval_T, _fptr: EvalFuncData) {
    let mut buf = [0 as c_char; NUMBUFLEN];
    let mut buf2 = [0 as c_char; NUMBUFLEN];

    // SAFETY: argvars[0] exists.
    let in_str = unsafe { tv_get_string(arg(argvars, 0)) };
    // SAFETY: argvars[1] exists; `buf` has NUMBUFLEN bytes.
    let fromstr = unsafe { tv_get_string_buf_chk(arg(argvars, 1), buf.as_mut_ptr()) };
    // SAFETY: argvars[2] exists; `buf2` has NUMBUFLEN bytes.
    let tostr = unsafe { tv_get_string_buf_chk(arg(argvars, 2), buf2.as_mut_ptr()) };

    // Default return value: empty string.
    // SAFETY: caller contract.
    unsafe { set_string(rettv, null_mut()) };
    if fromstr.is_null() || tostr.is_null() {
        return; // Type error; errmsg already given.
    }
    // SAFETY: an all-zero garray_T is valid; ga_init sets it up.
    let mut ga: garray_T = unsafe { core::mem::zeroed() };
    // SAFETY: `ga` is writable.
    unsafe { ga_init(&mut ga, size_of::<c_char>() as c_int, 80) };

    // SAFETY: the three strings are NUL-terminated; `ga` holds bytes.
    if unsafe { tr_translate(in_str, fromstr, tostr, &mut ga) } {
        // add a terminating NUL
        // SAFETY: `ga` is initialised.
        unsafe { ga_append(&mut ga, 0) };
        // SAFETY: caller contract.
        unsafe { set_string(rettv, ga.ga_data.cast()) };
        return;
    }
    // SAFETY: e_invarg2 is NUL-terminated.
    let m = unsafe { tr_ptr(cmsg!(e_invarg2)) };
    // SAFETY: e_invarg2 takes one string.
    unsafe { semsg(m, fromstr) };
    // SAFETY: `ga` is initialised.
    unsafe { ga_clear(&mut ga) };
}

/// Is `c1` one of the characters of `mask`? (f_trim)
///
/// # Safety
/// `mask` is NUL-terminated.
unsafe fn in_mask(mask: *const c_char, c1: c_int) -> bool {
    let mut p = mask;
    // SAFETY: `p` stays inside `mask`.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        if c1 == unsafe { utf_ptr2char(p) } {
            return true;
        }
        // SAFETY: as above.
        p = unsafe { mb_ptr_adv(p) };
    }
    false
}

/// "trim({expr})" function
///
/// # Safety
/// As for `f_byteidx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_trim(argvars: *mut typval_T, rettv: *mut typval_T, _fptr: EvalFuncData) {
    let mut buf1 = [0 as c_char; NUMBUFLEN];
    let mut buf2 = [0 as c_char; NUMBUFLEN];
    // SAFETY: argvars[0] exists; `buf1` has NUMBUFLEN bytes.
    let mut head = unsafe { tv_get_string_buf_chk(arg(argvars, 0), buf1.as_mut_ptr()) };
    let mut mask: *const c_char = core::ptr::null();
    let mut dir: c_int = 0;

    // SAFETY: caller contract.
    unsafe { set_string(rettv, null_mut()) };
    if head.is_null() {
        return;
    }

    // SAFETY: argvars ends with VAR_UNKNOWN.
    if unsafe { tv_check_for_opt_string_arg(argvars, 1) } == FAIL {
        return;
    }

    // SAFETY: as above.
    if unsafe { arg_type(argvars, 1) } == VarType::VAR_STRING {
        // SAFETY: argvars[1] is a String; `buf2` has NUMBUFLEN bytes.
        mask = unsafe { tv_get_string_buf_chk(arg(argvars, 1), buf2.as_mut_ptr()) };
        // SAFETY: a String gives a NUL-terminated result.
        if unsafe { *mask } == NUL {
            mask = core::ptr::null();
        }

        // SAFETY: argvars ends with VAR_UNKNOWN after [1].
        if unsafe { has_arg(argvars, 2) } {
            let mut error = false;
            // leading or trailing characters to trim
            // SAFETY: argvars[2] exists.
            dir = unsafe { tv_get_number_chk(arg(argvars, 2), &mut error) } as c_int;
            if error {
                return;
            }
            if !(0..=2).contains(&dir) {
                // SAFETY: argvars[2] exists; the result is NUL-terminated.
                let s = unsafe { tv_get_string(arg(argvars, 2)) };
                // SAFETY: e_invarg2 is NUL-terminated.
                let m = unsafe { tr_ptr(cmsg!(e_invarg2)) };
                // SAFETY: e_invarg2 takes one string.
                unsafe { semsg(m, s) };
                return;
            }
        }
    }

    // `mask` is NULL or NUL-terminated.
    let trims = |c1: c_int| -> bool {
        if mask.is_null() {
            !(c1 > b' ' as c_int && c1 != 0xa0)
        } else {
            // SAFETY: see above.
            unsafe { in_mask(mask, c1) }
        }
    };

    if dir == 0 || dir == 1 {
        // Trim leading characters
        // SAFETY: `head` stays inside the NUL-terminated string.
        while unsafe { *head } != NUL {
            // SAFETY: as above.
            let c1 = unsafe { utf_ptr2char(head) };
            if !trims(c1) {
                break;
            }
            // SAFETY: as above.
            head = unsafe { mb_ptr_adv(head) };
        }
    }

    // SAFETY: as above.
    let mut tail = head.wrapping_add(unsafe { strlen(head) });
    if dir == 0 || dir == 2 {
        // Trim trailing characters
        while tail > head {
            // SAFETY: head <= tail - 1, inside the string.
            let prev = unsafe { mb_ptr_back(head, tail) };
            // SAFETY: as above.
            let c1 = unsafe { utf_ptr2char(prev) };
            if !trims(c1) {
                break;
            }
            tail = prev;
        }
    }
    // SAFETY: head <= tail inside the string.
    let s = unsafe { xstrnsave(head, tail as usize - head as usize) };
    // SAFETY: caller contract.
    unsafe { set_string(rettv, s) };
}

// ---------------------------------------------------------------------------
// keyvalue_T comparators (qsort/bsearch callbacks, plan Q9).

/// compare two keyvalue_T structs by case sensitive value
///
/// # Safety
/// `a` and `b` point to `keyvalue_T`s with NUL-terminated values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cmp_keyvalue_value(a: *const c_void, b: *const c_void) -> c_int {
    // SAFETY: caller contract.
    let kv1 = unsafe { &*a.cast::<keyvalue_T>() };
    // SAFETY: caller contract.
    let kv2 = unsafe { &*b.cast::<keyvalue_T>() };
    // SAFETY: caller contract.
    unsafe { strcmp(kv1.value, kv2.value) }
}

/// compare two keyvalue_T structs by value with length
///
/// # Safety
/// As for `cmp_keyvalue_value`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cmp_keyvalue_value_n(a: *const c_void, b: *const c_void) -> c_int {
    // SAFETY: caller contract.
    let kv1 = unsafe { &*a.cast::<keyvalue_T>() };
    // SAFETY: caller contract.
    let kv2 = unsafe { &*b.cast::<keyvalue_T>() };
    // SAFETY: caller contract (strncmp stops at a NUL).
    unsafe { strncmp(kv1.value, kv2.value, kv1.length.max(kv2.length) as _) }
}

/// compare two keyvalue_T structs by case insensitive value
///
/// # Safety
/// As for `cmp_keyvalue_value`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cmp_keyvalue_value_i(a: *const c_void, b: *const c_void) -> c_int {
    // SAFETY: caller contract.
    let kv1 = unsafe { &*a.cast::<keyvalue_T>() };
    // SAFETY: caller contract.
    let kv2 = unsafe { &*b.cast::<keyvalue_T>() };
    // SAFETY: caller contract.
    unsafe { strcasecmp(kv1.value, kv2.value) }
}

/// compare two keyvalue_T structs by case insensitive value with length
///
/// # Safety
/// As for `cmp_keyvalue_value`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cmp_keyvalue_value_ni(a: *const c_void, b: *const c_void) -> c_int {
    // SAFETY: caller contract.
    let kv1 = unsafe { &*a.cast::<keyvalue_T>() };
    // SAFETY: caller contract.
    let kv2 = unsafe { &*b.cast::<keyvalue_T>() };
    // SAFETY: caller contract (strncasecmp stops at a NUL).
    unsafe { strncasecmp(kv1.value, kv2.value, kv1.length.max(kv2.length) as _) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_case() {
        assert_eq!(toupper_ascii_byte(b'a'), b'A');
        assert_eq!(toupper_ascii_byte(b'{'), b'{');
        assert_eq!(toupper_ascii_byte(0xe9), 0xe9);
        assert_eq!(tolower_asc(c_int::from(b'Z')), c_int::from(b'z'));
        assert_eq!(tolower_asc(-23), -23);
    }
}
