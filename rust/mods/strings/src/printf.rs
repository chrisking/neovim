//! The printf engine of `vim_snprintf()` & co. and Vimscript `printf()`
//! (strings.c `vim_vsnprintf_typval` and its statics; plan Q1 (b)).
//!
//! Stable Rust can neither define a C-variadic function nor read a `va_list`,
//! so the five exported variadics, `vim_vsnprintf` and `vim_vsnprintf_typval`
//! stay in the C boundary src/nvim/strings_printf_shim.c. The shim runs
//! `parse_fmt_types` once through [`vim_vsnprintf_parse_types`] (the
//! positional errors E1500-E1505 are given there). For a C `va_list` it then
//! asks [`vim_vsnprintf_arg_types`] which arguments the format reads, reads
//! exactly those with `va_arg` into a [`FmtArg`] array, and calls
//! [`vim_vsnprintf_args`] to format; for `printf()` it calls
//! [`vim_vsnprintf_args`] with the `typval_T` list. As in C, `ap_types` is a C
//! array grown with xcalloc()/xrealloc() and freed with one xfree() at the end
//! of every call, even when NULL: the unit tests log every allocator call.
//!
//! Which `va_arg`s C reads: without positional arguments the engine reads one
//! argument per `*` and per converting specifier, in order. With positional
//! arguments (`%1$d`) `skip_to_arg` reads every argument up to the highest
//! one used, each with the type `parse_fmt_types` recorded for it; that type
//! agrees with every use (E1502/E1504 otherwise), so reading argument `k` from
//! the array gives what C's `va_copy` and re-skip give. `skip_to_arg`'s
//! E1507 branch is unreachable once `parse_fmt_types` succeeded (every
//! position up to the number of positional arguments has a type, and every
//! positional read is at most that number), so it has no counterpart here.
//!
//! Floats are still formatted by libc `snprintf` (`%e`/`%f`/`%g` output and
//! the precision cap of `TMP_LEN - 10`, less `log10` of the value for `%f`),
//! as is `%p`. Integers are formatted in Rust, which prints them exactly as
//! `snprintf("%jd")`/`"%ju"`/`"%jo"`/`"%jx"`/`"%jX"`.

use crate::{byte, strlen, tr_ptr, vim_strchr};
use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr::null_mut;
use nvim_sys::ascii::ascii_isdigit;
use nvim_sys::{
    VarType, emsg, encode_tv2echo, float_T, gettext, log10, semsg, snprintf, tv_get_number_chk,
    tv_get_string_chk, typval_T, utf_ptr2cells, utfc_ptr2len, varnumber_T, xcalloc, xfree,
    xmemscan, xrealloc, xstrchrnul,
};

// --- types of format arguments (strings.c enum) ---
const TYPE_UNKNOWN: c_int = -1;
const TYPE_INT: c_int = 0;
const TYPE_LONGINT: c_int = 1;
const TYPE_LONGLONGINT: c_int = 2;
const TYPE_SIGNEDSIZET: c_int = 3;
const TYPE_UNSIGNEDINT: c_int = 4;
const TYPE_UNSIGNEDLONGINT: c_int = 5;
const TYPE_UNSIGNEDLONGLONGINT: c_int = 6;
const TYPE_SIZET: c_int = 7;
const TYPE_POINTER: c_int = 8;
const TYPE_PERCENT: c_int = 9;
const TYPE_CHAR: c_int = 10;
const TYPE_STRING: c_int = 11;
const TYPE_FLOAT: c_int = 12;

const OK: c_int = nvim_sys::OK as c_int;
const FAIL: c_int = nvim_sys::FAIL as c_int;
const NUL: c_char = 0;

/// 1 MiB: the largest width, precision or position.
const MAX_ALLOWED_STRING_WIDTH: u32 = 1_048_576;
/// temporary buffer for simple numeric->string conversion
/// (1e308 seems reasonable as the maximum printable)
const TMP_LEN: usize = 350;

/// One argument read from a C `va_list` by strings_printf_shim.c, as the
/// shim's `FmtArg` (nvim/strings_printf.h). The shim stores every integer
/// type widened into `i` (signed) or `u` (unsigned), strings and pointers in
/// `p`, doubles in `f`.
#[repr(C)]
#[derive(Clone, Copy)]
pub union FmtArg {
    pub i: i64,
    pub u: u64,
    pub p: *const c_void,
    pub f: f64,
}

const _: () = assert!(size_of::<FmtArg>() == 8 && align_of::<FmtArg>() == 8);

// The two entry points are for strings_printf_shim.c only: cbindgen leaves
// them out of strings.rs.h (rust/cbindgen.toml), nvim/strings_printf.h
// declares them, and abi-check compares that header with these prototypes.
nvim_sys::c_abi_entry!(
    "nvim/strings_printf.h",
    "int vim_vsnprintf_parse_types(const char *fmt, typval_T *tvs, const char ***ap_types, int *num_posarg)"
);
nvim_sys::c_abi_entry!(
    "nvim/strings_printf.h",
    "int vim_vsnprintf_arg_types(const char *fmt, const char **ap_types, int num_posarg, uint8_t *types, int cap)"
);
nvim_sys::c_abi_entry!(
    "nvim/strings_printf.h",
    "int vim_vsnprintf_args(char *str, size_t str_m, const char *fmt, int num_posarg, const FmtArg *args, const uint8_t *types, int nargs, typval_T *tvs)"
);

static E_CANNOT_MIX: &CStr = c"E1500: Cannot mix positional and non-positional arguments: %s";
static E_FMT_ARG_NR_UNUSED: &CStr = c"E1501: format argument %d unused in $-style format: %s";
static E_POSITIONAL_NUM_FIELD_SPEC_REUSED: &CStr =
    c"E1502: Positional argument %d used as field width reused as different type: %s/%s";
static E_POSITIONAL_NR_OUT_OF_BOUNDS: &CStr = c"E1503: Positional argument %d out of bounds: %s";
static E_POSITIONAL_ARG_NUM_TYPE_INCONSISTENT: &CStr =
    c"E1504: Positional argument %d type used inconsistently: %s/%s";
static E_INVALID_FORMAT_SPECIFIER: &CStr = c"E1505: Invalid format specifier: %s";
static E_PRINTF: &CStr = c"E766: Insufficient arguments for printf()";

/// `_(s)`
fn tr(s: &CStr) -> *const c_char {
    // SAFETY: `s` is NUL-terminated; gettext returns it or a translation.
    unsafe { gettext(s.as_ptr()) }
}

/// `*p` as a C `int` (a signed char).
///
/// # Safety
/// `p` is readable.
#[inline(always)]
unsafe fn at(p: *const c_char) -> c_int {
    // SAFETY: caller contract.
    c_int::from(unsafe { *p })
}

/// `xstrchrnul(p + 1, '%') - p`: the length of the plain text at `p`.
///
/// # Safety
/// `p` is inside a NUL-terminated string, before its NUL.
#[inline]
unsafe fn plain_len(p: *const c_char) -> usize {
    // SAFETY: caller contract: p + 1 is at most the NUL.
    let e = unsafe { xstrchrnul(p.wrapping_add(1), b'%' as c_char) };
    e as usize - p as usize
}

/// Types that can be used in a format string
///
/// # Safety
/// `type_` points into a NUL-terminated format.
unsafe fn format_typeof(mut type_: *const c_char) -> c_int {
    // allowed values: \0, h, l, L
    let mut length_modifier = 0u8;

    // parse 'h', 'l', 'll' and 'z' length modifiers
    // SAFETY: caller contract.
    let c = unsafe { byte(type_) };
    if c == b'h' || c == b'l' || c == b'z' {
        length_modifier = c;
        type_ = type_.wrapping_add(1);
        // SAFETY: caller contract (`c` was not the NUL).
        if length_modifier == b'l' && unsafe { byte(type_) } == b'l' {
            // double l = long long
            length_modifier = b'L';
            type_ = type_.wrapping_add(1);
        }
    }
    // SAFETY: caller contract.
    let mut fmt_spec = unsafe { byte(type_) };

    // common synonyms:
    match fmt_spec {
        b'i' => fmt_spec = b'd',
        b'*' => {
            fmt_spec = b'd';
            length_modifier = b'h';
        }
        b'D' => {
            fmt_spec = b'd';
            length_modifier = b'l';
        }
        b'U' => {
            fmt_spec = b'u';
            length_modifier = b'l';
        }
        b'O' => {
            fmt_spec = b'o';
            length_modifier = b'l';
        }
        _ => {}
    }

    // get parameter value, do initial processing
    match fmt_spec {
        // '%' and 'c' behave similar to 's' regarding flags and field widths
        b'%' => TYPE_PERCENT,
        b'c' => TYPE_CHAR,
        b's' | b'S' => TYPE_STRING,
        b'p' => TYPE_POINTER,
        b'b' | b'B' => TYPE_UNSIGNEDLONGLONGINT,
        b'd' => match length_modifier {
            // char and short arguments are passed as int.
            0 | b'h' => TYPE_INT,
            b'l' => TYPE_LONGINT,
            b'L' => TYPE_LONGLONGINT,
            _ => TYPE_SIGNEDSIZET, // 'z'
        },
        b'u' | b'o' | b'x' | b'X' => match length_modifier {
            0 | b'h' => TYPE_UNSIGNEDINT,
            b'l' => TYPE_UNSIGNEDLONGINT,
            b'L' => TYPE_UNSIGNEDLONGLONGINT,
            _ => TYPE_SIZET, // 'z'
        },
        b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => TYPE_FLOAT,
        _ => TYPE_UNKNOWN,
    }
}

/// # Safety
/// As for `format_typeof`.
unsafe fn format_typename(type_: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    match unsafe { format_typeof(type_) } {
        TYPE_INT => c"int".as_ptr(),
        TYPE_LONGINT => c"long int".as_ptr(),
        TYPE_LONGLONGINT => c"long long int".as_ptr(),
        TYPE_UNSIGNEDINT => c"unsigned int".as_ptr(),
        TYPE_SIGNEDSIZET => c"signed size_t".as_ptr(),
        TYPE_UNSIGNEDLONGINT => c"unsigned long int".as_ptr(),
        TYPE_UNSIGNEDLONGLONGINT => c"unsigned long long int".as_ptr(),
        TYPE_SIZET => c"size_t".as_ptr(),
        TYPE_POINTER => tr(c"pointer"),
        TYPE_PERCENT => tr(c"percent"),
        TYPE_CHAR => c"char".as_ptr(),
        TYPE_STRING => tr(c"string"),
        TYPE_FLOAT => c"float".as_ptr(),
        _ => tr(c"unknown"),
    }
}

/// strings.c's `ap_types`/`num_posarg` pair: the type of each positional
/// argument, in a C array allocated and grown with xcalloc()/xrealloc() as
/// `adjust_types` does (the unit tests log every allocator call), NULL while
/// there are none. Whoever ends the format call frees it with xfree(), as C.
struct ApTypes {
    ptr: *mut *const c_char,
    n: usize,
}

impl ApTypes {
    /// The recorded types (empty while `ptr` is NULL).
    fn as_slice(&self) -> &[*const c_char] {
        if self.ptr.is_null() {
            &[]
        } else {
            // SAFETY: `ptr` holds `n` initialized entries (adjust_types).
            unsafe { core::slice::from_raw_parts(self.ptr, self.n) }
        }
    }

    /// Like C `(*ap_types)[i] = t`; `i < n`.
    fn set(&mut self, i: usize, t: *const c_char) {
        assert!(i < self.n);
        // SAFETY: `ptr` holds `n > i` entries.
        unsafe { *self.ptr.wrapping_add(i) = t };
    }
}

/// Record that positional argument `arg` is used with `type_`.
///
/// # Safety
/// `type_` and the recorded types point into the NUL-terminated format.
unsafe fn adjust_types(ap_types: &mut ApTypes, arg: c_int, type_: *const c_char) -> c_int {
    if arg <= 0 {
        // SAFETY: the message takes one string; `type_` is NUL-terminated.
        unsafe { semsg(tr(E_INVALID_FORMAT_SPECIFIER), type_) };
        return FAIL;
    }
    let arg = arg as usize;

    if ap_types.ptr.is_null() || ap_types.n < arg {
        let size = size_of::<*const c_char>();
        let new_types: *mut *const c_char = if ap_types.ptr.is_null() {
            // SAFETY: xcalloc never returns NULL.
            unsafe { xcalloc(arg, size) }.cast()
        } else {
            // SAFETY: `ptr` came from xcalloc/xrealloc.
            unsafe { xrealloc(ap_types.ptr.cast(), arg * size) }.cast()
        };
        for idx in ap_types.n..arg {
            // SAFETY: `new_types` has room for `arg` entries.
            unsafe { *new_types.wrapping_add(idx) = core::ptr::null() };
        }
        ap_types.ptr = new_types;
        ap_types.n = arg;
    }

    let old = ap_types.as_slice()[arg - 1];
    if !old.is_null() {
        // SAFETY: caller contract.
        let old0 = unsafe { byte(old) };
        // SAFETY: caller contract.
        let new0 = unsafe { byte(type_) };
        if old0 == b'*' || new0 == b'*' {
            let pt = if new0 == b'*' { old } else { type_ };
            // SAFETY: caller contract.
            let pt0 = unsafe { byte(pt) };
            if pt0 != b'*' && pt0 != b'd' && pt0 != b'i' {
                // SAFETY: caller contract.
                let a = unsafe { format_typename(old) };
                // SAFETY: caller contract.
                let b = unsafe { format_typename(type_) };
                let m = tr(E_POSITIONAL_NUM_FIELD_SPEC_REUSED);
                // SAFETY: the message takes a number and two strings.
                unsafe { semsg(m, arg as c_int, a, b) };
                return FAIL;
            }
        } else {
            // SAFETY: caller contract.
            let new_ty = unsafe { format_typeof(type_) };
            // SAFETY: caller contract.
            let old_ty = unsafe { format_typeof(old) };
            if new_ty != old_ty {
                // SAFETY: caller contract.
                let a = unsafe { format_typename(type_) };
                // SAFETY: caller contract.
                let b = unsafe { format_typename(old) };
                let m = tr(E_POSITIONAL_ARG_NUM_TYPE_INCONSISTENT);
                // SAFETY: the message takes a number and two strings.
                unsafe { semsg(m, arg as c_int, a, b) };
                return FAIL;
            }
        }
    }

    ap_types.set(arg - 1, type_);
    OK
}

/// E1510 with the digits at `pstart`.
///
/// # Safety
/// `pstart` points into a NUL-terminated string.
unsafe fn format_overflow_error(pstart: *const c_char) {
    let mut p = pstart;
    // SAFETY: caller contract; stops at the NUL.
    while ascii_isdigit(unsafe { at(p) }) {
        p = p.wrapping_add(1);
    }
    // SAFETY: e_val_too_large_len is NUL-terminated.
    let m = unsafe { tr_ptr(cmsg!(e_val_too_large_len)) };
    let n = (p as usize - pstart as usize) as c_int;
    // SAFETY: the message takes "%.*s".
    unsafe { semsg(m, n, pstart) };
}

/// Read the digits at `*p` (the first one is taken as a digit even when it is
/// not, as in C).
///
/// # Safety
/// `*p` points into a NUL-terminated string, before its NUL.
unsafe fn get_unsigned_int(
    pstart: *const c_char,
    p: &mut *const c_char,
    uj: &mut u32,
    overflow_err: bool,
) -> c_int {
    // SAFETY: caller contract.
    *uj = (unsafe { at(*p) } - c_int::from(b'0')) as u32;
    *p = p.wrapping_add(1);

    // SAFETY: `*p` is at most the NUL.
    while ascii_isdigit(unsafe { at(*p) }) && *uj < MAX_ALLOWED_STRING_WIDTH {
        // SAFETY: as above.
        *uj = 10 * *uj + (unsafe { at(*p) } - c_int::from(b'0')) as u32;
        *p = p.wrapping_add(1);
    }

    if *uj > MAX_ALLOWED_STRING_WIDTH {
        if overflow_err {
            // SAFETY: caller contract.
            unsafe { format_overflow_error(pstart) };
            return FAIL;
        }
        *uj = MAX_ALLOWED_STRING_WIDTH;
    }

    OK
}

/// Does `tvs[idx]` exist (is not the VAR_UNKNOWN end)?
///
/// # Safety
/// `tvs` is a list ended by VAR_UNKNOWN and `idx` is at most its end.
unsafe fn tv_is_unknown(tvs: *const typval_T, idx: usize) -> bool {
    // SAFETY: caller contract.
    let t = unsafe { (*tvs.wrapping_add(idx)).v_type };
    t == VarType::VAR_UNKNOWN
}

/// Check positional arguments of `fmt` and record their types.
///
/// On error gives the message, frees `ap_types` (xfree, even when NULL, as C)
/// and returns FAIL.
///
/// # Safety
/// `fmt` is NULL or NUL-terminated; `tvs` is NULL or a list ended by
/// VAR_UNKNOWN.
unsafe fn parse_fmt_types(
    ap_types: &mut ApTypes,
    fmt: *const c_char,
    tvs: *const typval_T,
) -> c_int {
    if fmt.is_null() {
        return OK;
    }
    // SAFETY: caller contract.
    let r = unsafe { parse_fmt_types_inner(ap_types, fmt, tvs) };
    if r == FAIL {
        // SAFETY: NULL or allocated by adjust_types.
        unsafe { xfree(ap_types.ptr.cast()) };
        ap_types.ptr = null_mut();
        ap_types.n = 0;
    }
    r
}

/// The body of `parse_fmt_types` up to its `error:` label.
///
/// # Safety
/// As for `parse_fmt_types`, with a non-NULL `fmt`.
unsafe fn parse_fmt_types_inner(
    ap_types: &mut ApTypes,
    fmt: *const c_char,
    tvs: *const typval_T,
) -> c_int {
    let overflow_err = !tvs.is_null();
    let mut p = fmt;
    let mut any_pos = false;
    let mut any_arg = false;

    // CHECK_POS_ARG
    macro_rules! check_pos_arg {
        () => {
            if any_pos && any_arg {
                // SAFETY: the message takes one string; `fmt` is NUL-terminated.
                unsafe { semsg(tr(E_CANNOT_MIX), fmt) };
                return FAIL;
            }
        };
    }
    // semsg(_(e_invalid_format_specifier_str), fmt); goto error;
    macro_rules! invalid {
        () => {{
            // SAFETY: the message takes one string; `fmt` is NUL-terminated.
            unsafe { semsg(tr(E_INVALID_FORMAT_SPECIFIER), fmt) };
            return FAIL;
        }};
    }

    // All the pointer reads below are inside the NUL-terminated `fmt`: `p`
    // only moves past a byte that is not the NUL.
    // SAFETY: see above.
    while unsafe { *p } != NUL {
        // SAFETY: see above.
        if unsafe { byte(p) } != b'%' {
            // SAFETY: see above.
            p = p.wrapping_add(unsafe { plain_len(p) });
            continue;
        }
        // allowed values: \0, h, l, L
        let mut pos_arg: c_int = -1;
        let pstart = p.wrapping_add(1);

        p = p.wrapping_add(1); // skip '%'

        // First check to see if we find a positional
        // argument specifier
        let mut ptype = p;
        // SAFETY: see above.
        while ascii_isdigit(unsafe { at(ptype) }) {
            ptype = ptype.wrapping_add(1);
        }

        // SAFETY: see above.
        if unsafe { byte(ptype) } == b'$' {
            // SAFETY: see above.
            if unsafe { byte(p) } == b'0' {
                // 0 flag at the wrong place
                invalid!();
            }

            // Positional argument
            let mut uj = 0u32;
            // SAFETY: see above.
            if unsafe { get_unsigned_int(pstart, &mut p, &mut uj, overflow_err) } == FAIL {
                return FAIL;
            }

            pos_arg = uj as c_int;

            any_pos = true;
            check_pos_arg!();

            p = p.wrapping_add(1);
        }

        // parse flags
        // SAFETY: see above.
        while matches!(unsafe { byte(p) }, b'0' | b'-' | b'+' | b' ' | b'#' | b'\'') {
            p = p.wrapping_add(1);
        }
        // If the '0' and '-' flags both appear, the '0' flag should be
        // ignored.

        // parse field width
        let mut arg = p;
        // SAFETY: see above.
        if unsafe { byte(arg) } == b'*' {
            p = p.wrapping_add(1);

            // SAFETY: see above.
            if ascii_isdigit(unsafe { at(p) }) {
                // Positional argument field width
                let mut uj = 0u32;
                let digstart = arg.wrapping_add(1);
                // SAFETY: see above.
                if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL {
                    return FAIL;
                }

                // SAFETY: see above.
                if unsafe { byte(p) } != b'$' {
                    invalid!();
                }
                p = p.wrapping_add(1);
                any_pos = true;
                check_pos_arg!();

                // SAFETY: `arg` points into `fmt`.
                if unsafe { adjust_types(ap_types, uj as c_int, arg) } == FAIL {
                    return FAIL;
                }
            } else {
                any_arg = true;
                check_pos_arg!();
            }
        // SAFETY: see above.
        } else if ascii_isdigit(unsafe { at(p) }) {
            // size_t could be wider than unsigned int; make sure we treat
            // argument like common implementations do
            let digstart = p;
            let mut uj = 0u32;
            // SAFETY: see above.
            if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL {
                return FAIL;
            }

            // SAFETY: see above.
            if unsafe { byte(p) } == b'$' {
                invalid!();
            }
        }

        // parse precision
        // SAFETY: see above.
        if unsafe { byte(p) } == b'.' {
            p = p.wrapping_add(1);
            arg = p;

            // SAFETY: see above.
            if unsafe { byte(arg) } == b'*' {
                p = p.wrapping_add(1);

                // SAFETY: see above.
                if ascii_isdigit(unsafe { at(p) }) {
                    // Parse precision
                    let mut uj = 0u32;
                    let digstart = arg.wrapping_add(1);
                    // SAFETY: see above.
                    if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL
                    {
                        return FAIL;
                    }

                    // SAFETY: see above.
                    if unsafe { byte(p) } == b'$' {
                        any_pos = true;
                        check_pos_arg!();

                        p = p.wrapping_add(1);

                        // SAFETY: `arg` points into `fmt`.
                        if unsafe { adjust_types(ap_types, uj as c_int, arg) } == FAIL {
                            return FAIL;
                        }
                    } else {
                        invalid!();
                    }
                } else {
                    any_arg = true;
                    check_pos_arg!();
                }
            // SAFETY: see above.
            } else if ascii_isdigit(unsafe { at(p) }) {
                // size_t could be wider than unsigned int; make sure we
                // treat argument like common implementations do
                let digstart = p;
                let mut uj = 0u32;
                // SAFETY: see above.
                if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL {
                    return FAIL;
                }

                // SAFETY: see above.
                if unsafe { byte(p) } == b'$' {
                    invalid!();
                }
            }
        }

        if pos_arg != -1 {
            any_pos = true;
            check_pos_arg!();

            ptype = p;
        }

        // parse 'h', 'l', 'll' and 'z' length modifiers
        // SAFETY: see above.
        let c = unsafe { byte(p) };
        if c == b'h' || c == b'l' || c == b'z' {
            p = p.wrapping_add(1);
            // SAFETY: see above.
            if c == b'l' && unsafe { byte(p) } == b'l' {
                // double l = long long
                p = p.wrapping_add(1);
            }
        }

        // SAFETY: see above.
        match unsafe { byte(p) } {
            // Check for known format specifiers. % is special!
            b'i' | b'*' | b'd' | b'u' | b'o' | b'D' | b'U' | b'O' | b'x' | b'X' | b'b' | b'B'
            | b'c' | b's' | b'S' | b'p' | b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                if pos_arg != -1 {
                    // SAFETY: `ptype` points into `fmt`.
                    if unsafe { adjust_types(ap_types, pos_arg, ptype) } == FAIL {
                        return FAIL;
                    }
                } else {
                    any_arg = true;
                    check_pos_arg!();
                }
            }
            _ => {
                if pos_arg != -1 {
                    // SAFETY: the message takes one string.
                    unsafe { semsg(tr(E_CANNOT_MIX), fmt) };
                    return FAIL;
                }
            }
        }

        // SAFETY: see above.
        if unsafe { *p } != NUL {
            p = p.wrapping_add(1); // step over the just processed conversion specifier
        }
    }

    for (arg_idx, t) in ap_types.as_slice().iter().enumerate() {
        if t.is_null() {
            let m = tr(E_FMT_ARG_NR_UNUSED);
            // SAFETY: the message takes a number and a string.
            unsafe { semsg(m, arg_idx as c_int + 1, fmt) };
            return FAIL;
        }

        // SAFETY: the positions before `arg_idx` exist (checked by the
        // earlier iterations), so `arg_idx` is at most the end of `tvs`.
        if !tvs.is_null() && unsafe { tv_is_unknown(tvs, arg_idx) } {
            let m = tr(E_POSITIONAL_NR_OUT_OF_BOUNDS);
            // SAFETY: the message takes a number and a string.
            unsafe { semsg(m, arg_idx as c_int + 1, fmt) };
            return FAIL;
        }
    }

    OK
}

// ---------------------------------------------------------------------------
// The argument types of a C call.

/// Walk `fmt` as the engine does for a `va_list` and call `read(idx, type)`
/// for each argument it reads, `idx` being the argument number (from 1).
///
/// # Safety
/// `fmt` is NUL-terminated and `parse_fmt_types` accepted it.
unsafe fn walk_reads(fmt: *const c_char, mut read: impl FnMut(c_int, c_int)) {
    let mut p = fmt;
    let mut arg_idx: c_int = 1;
    let mut next = |arg_idx: &mut c_int, ty: c_int| {
        read(*arg_idx, ty);
        *arg_idx += 1;
    };

    // All the pointer reads below are inside the NUL-terminated `fmt`: `p`
    // only moves past a byte that is not the NUL (the `p++` over a '$' after
    // positional digits is over a '$', parse_fmt_types made sure of it).
    // SAFETY: see above.
    while unsafe { *p } != NUL {
        // SAFETY: see above.
        if unsafe { byte(p) } != b'%' {
            // SAFETY: see above.
            p = p.wrapping_add(unsafe { plain_len(p) });
            continue;
        }
        let mut pos_arg: c_int = -1;
        let mut length_modifier = 0u8;
        p = p.wrapping_add(1); // skip '%'

        let mut ptype = p;
        // SAFETY: see above.
        while ascii_isdigit(unsafe { at(ptype) }) {
            ptype = ptype.wrapping_add(1);
        }
        // SAFETY: see above.
        if unsafe { byte(ptype) } == b'$' {
            let mut uj = 0u32;
            // SAFETY: see above; no error without overflow_err.
            unsafe { get_unsigned_int(p, &mut p, &mut uj, false) };
            pos_arg = uj as c_int;
            p = p.wrapping_add(1);
        }

        // parse flags
        // SAFETY: see above.
        while matches!(unsafe { byte(p) }, b'0' | b'-' | b'+' | b' ' | b'#' | b'\'') {
            p = p.wrapping_add(1);
        }

        // parse field width
        // SAFETY: see above.
        if unsafe { byte(p) } == b'*' {
            p = p.wrapping_add(1);
            // SAFETY: see above.
            if ascii_isdigit(unsafe { at(p) }) {
                let mut uj = 0u32;
                // SAFETY: see above.
                unsafe { get_unsigned_int(p, &mut p, &mut uj, false) };
                arg_idx = uj as c_int;
                p = p.wrapping_add(1);
            }
            next(&mut arg_idx, TYPE_INT);
        // SAFETY: see above.
        } else if ascii_isdigit(unsafe { at(p) }) {
            let mut uj = 0u32;
            // SAFETY: see above.
            unsafe { get_unsigned_int(p, &mut p, &mut uj, false) };
        }

        // parse precision
        // SAFETY: see above.
        if unsafe { byte(p) } == b'.' {
            p = p.wrapping_add(1);
            // SAFETY: see above.
            if ascii_isdigit(unsafe { at(p) }) {
                let mut uj = 0u32;
                // SAFETY: see above.
                unsafe { get_unsigned_int(p, &mut p, &mut uj, false) };
            // SAFETY: see above.
            } else if unsafe { byte(p) } == b'*' {
                p = p.wrapping_add(1);
                // SAFETY: see above.
                if ascii_isdigit(unsafe { at(p) }) {
                    let mut uj = 0u32;
                    // SAFETY: see above.
                    unsafe { get_unsigned_int(p, &mut p, &mut uj, false) };
                    arg_idx = uj as c_int;
                    p = p.wrapping_add(1);
                }
                next(&mut arg_idx, TYPE_INT);
            }
        }

        // parse 'h', 'l', 'll' and 'z' length modifiers
        // SAFETY: see above.
        let c = unsafe { byte(p) };
        if c == b'h' || c == b'l' || c == b'z' {
            length_modifier = c;
            p = p.wrapping_add(1);
            // SAFETY: see above.
            if c == b'l' && unsafe { byte(p) } == b'l' {
                length_modifier = b'L';
                p = p.wrapping_add(1);
            }
        }

        // SAFETY: see above.
        let mut fmt_spec = unsafe { byte(p) };
        match fmt_spec {
            b'i' => fmt_spec = b'd',
            b'D' => {
                fmt_spec = b'd';
                length_modifier = b'l';
            }
            b'U' => {
                fmt_spec = b'u';
                length_modifier = b'l';
            }
            b'O' => {
                fmt_spec = b'o';
                length_modifier = b'l';
            }
            _ => {}
        }

        if pos_arg != -1 {
            arg_idx = pos_arg;
        }

        let ty = match fmt_spec {
            b'c' => TYPE_CHAR,
            b's' | b'S' => TYPE_STRING,
            b'p' => TYPE_POINTER,
            b'b' | b'B' => TYPE_UNSIGNEDLONGLONGINT,
            b'd' => match length_modifier {
                0 | b'h' => TYPE_INT,
                b'l' => TYPE_LONGINT,
                b'L' => TYPE_LONGLONGINT,
                _ => TYPE_SIGNEDSIZET,
            },
            b'u' | b'o' | b'x' | b'X' => match length_modifier {
                0 | b'h' => TYPE_UNSIGNEDINT,
                b'l' => TYPE_UNSIGNEDLONGINT,
                b'L' => TYPE_UNSIGNEDLONGLONGINT,
                _ => TYPE_SIZET,
            },
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => TYPE_FLOAT,
            _ => TYPE_UNKNOWN, // '%' and unknown conversions read nothing
        };
        if ty != TYPE_UNKNOWN {
            next(&mut arg_idx, ty);
        }

        // SAFETY: see above.
        if unsafe { *p } != NUL {
            p = p.wrapping_add(1);
        }
    }
}

/// strings.c `parse_fmt_types`: check the positional arguments of `fmt` and
/// record their types in `*ap_types` (`*num_posarg` of them), allocated with
/// xcalloc()/xrealloc() as in C. Returns OK, or FAIL after giving the error
/// and freeing `*ap_types` (C then returns 0). After OK the caller passes the
/// array on and frees it with xfree() when the format call ends, even when it
/// is NULL, as C's `error:` label does. Called by strings_printf_shim.c.
///
/// # Safety
/// `fmt` is NULL or NUL-terminated; `tvs` is NULL or a list ended by
/// VAR_UNKNOWN; `*ap_types` is NULL and `*num_posarg` 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_vsnprintf_parse_types(
    fmt: *const c_char,
    tvs: *mut typval_T,
    ap_types: *mut *mut *const c_char,
    num_posarg: *mut c_int,
) -> c_int {
    let mut ap = ApTypes {
        ptr: null_mut(),
        n: 0,
    };
    // SAFETY: caller contract.
    let r = unsafe { parse_fmt_types(&mut ap, fmt, tvs) };
    // SAFETY: caller contract: both are writable.
    unsafe { *ap_types = ap.ptr };
    // SAFETY: as above.
    unsafe { *num_posarg = ap.n as c_int };
    r
}

/// The argument types `vim_vsnprintf_typval` reads from a C `va_list` for
/// `fmt`, in `va_list` order: TYPE_INT (0) ... TYPE_FLOAT (12) as in strings.c.
/// `ap_types` and `num_posarg` are what [`vim_vsnprintf_parse_types`] gave
/// for `fmt`. Allocates nothing through the nvim allocator.
///
/// Writes at most `cap` types to `types` and returns how many there are.
/// Called by strings_printf_shim.c.
///
/// # Safety
/// `fmt` is NULL or NUL-terminated and accepted by
/// `vim_vsnprintf_parse_types`, which gave `ap_types` and `num_posarg`;
/// `types` has room for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_vsnprintf_arg_types(
    fmt: *const c_char,
    ap_types: *mut *const c_char,
    num_posarg: c_int,
    types: *mut u8,
    cap: c_int,
) -> c_int {
    if fmt.is_null() {
        return 0;
    }
    let ap = ApTypes {
        ptr: ap_types,
        n: num_posarg.max(0) as usize,
    };
    let ap_types = ap.as_slice();
    let mut out: Vec<u8> = Vec::new();
    if ap_types.is_empty() {
        // Sequential: one argument per read, in order.
        // SAFETY: caller contract; parse_fmt_types accepted `fmt`.
        unsafe {
            walk_reads(fmt, |idx, ty| {
                assert!(
                    idx as usize == out.len() + 1,
                    "printf scan: non-sequential read"
                );
                out.push(ty as u8);
            });
        }
    } else {
        // Positional: skip_to_arg reads every argument up to the highest one
        // read, each with its recorded type.
        let mut maxread: usize = 0;
        let check = |idx: c_int, ty: c_int| {
            let i = idx as usize;
            assert!(
                idx >= 1 && i <= ap_types.len(),
                "printf scan: position out of range"
            );
            // SAFETY: recorded types point into `fmt`.
            let rec = unsafe { format_typeof(ap_types[i - 1]) };
            assert!(
                class(rec) == class(ty),
                "printf scan: argument {i} used as another type"
            );
            maxread = maxread.max(i);
        };
        // SAFETY: as above.
        unsafe { walk_reads(fmt, check) };
        for t in &ap_types[..maxread] {
            // SAFETY: recorded types point into `fmt`.
            out.push(unsafe { format_typeof(*t) } as u8);
        }
    }
    let n = out.len().min(cap.max(0) as usize);
    // SAFETY: caller contract: `types` has room for `cap >= n` bytes.
    unsafe { core::ptr::copy_nonoverlapping(out.as_ptr(), types, n) };
    out.len() as c_int
}

// ---------------------------------------------------------------------------
// The formatter.

/// Where the values come from.
enum Src<'a> {
    /// printf(): the Vimscript arguments, ended by VAR_UNKNOWN.
    Tv(*mut typval_T),
    /// A C call: the arguments the shim read, with their types.
    Va(&'a [FmtArg], &'a [u8]),
}

/// Get number argument from idxp entry in tvs
///
/// Will give an error message for Vimscript entry with invalid type or for insufficient entries.
///
/// # Safety
/// `tvs` is a list ended by VAR_UNKNOWN and `*idxp - 1` is at most its end.
unsafe fn tv_nr(tvs: *mut typval_T, idxp: &mut c_int) -> varnumber_T {
    let idx = (*idxp - 1) as usize;
    let mut n: varnumber_T = 0;

    // SAFETY: caller contract.
    if unsafe { tv_is_unknown(tvs, idx) } {
        // SAFETY: the message is NUL-terminated.
        unsafe { emsg(tr(E_PRINTF)) };
    } else {
        *idxp += 1;
        let mut err = false;
        // SAFETY: tvs[idx] exists.
        n = unsafe { tv_get_number_chk(tvs.wrapping_add(idx), &mut err) };
        if err {
            n = 0;
        }
    }
    n
}

/// Get string argument from idxp entry in tvs
///
/// # Safety
/// As for `tv_nr`.
unsafe fn tv_str(tvs: *mut typval_T, idxp: &mut c_int, tofree: &mut *mut c_char) -> *const c_char {
    let idx = (*idxp - 1) as usize;
    let mut s: *const c_char = core::ptr::null();

    // SAFETY: caller contract.
    if unsafe { tv_is_unknown(tvs, idx) } {
        // SAFETY: the message is NUL-terminated.
        unsafe { emsg(tr(E_PRINTF)) };
    } else {
        *idxp += 1;
        let tv = tvs.wrapping_add(idx);
        // SAFETY: tvs[idx] exists.
        let t = unsafe { (*tv).v_type };
        if t == VarType::VAR_STRING || t == VarType::VAR_NUMBER {
            // SAFETY: as above.
            s = unsafe { tv_get_string_chk(tv) };
            *tofree = null_mut();
        } else {
            // SAFETY: as above.
            *tofree = unsafe { encode_tv2echo(tv, null_mut()) };
            s = *tofree;
        }
    }
    s
}

/// Get pointer argument from the next entry in tvs
///
/// # Safety
/// As for `tv_nr`.
unsafe fn tv_ptr(tvs: *mut typval_T, idxp: &mut c_int) -> *const c_void {
    let idx = (*idxp - 1) as usize;
    // SAFETY: caller contract.
    if unsafe { tv_is_unknown(tvs, idx) } {
        // SAFETY: the message is NUL-terminated.
        unsafe { emsg(tr(E_PRINTF)) };
        return core::ptr::null();
    }
    *idxp += 1;
    // Strings, Dictionaries, Lists, Blobs and Partials are pointers at the
    // same place of the union (static assertion in C).
    // SAFETY: tvs[idx] exists.
    let vval = unsafe { &(*tvs.wrapping_add(idx)).vval };
    // SAFETY: every member is plain data; this reads its first 8 bytes.
    unsafe { vval.v_string }.cast_const().cast()
}

/// Get float argument from idxp entry in tvs
///
/// # Safety
/// As for `tv_nr`.
unsafe fn tv_float(tvs: *mut typval_T, idxp: &mut c_int) -> float_T {
    let idx = (*idxp - 1) as usize;
    let mut f: float_T = 0.0;

    // SAFETY: caller contract.
    if unsafe { tv_is_unknown(tvs, idx) } {
        // SAFETY: the message is NUL-terminated.
        unsafe { emsg(tr(E_PRINTF)) };
    } else {
        *idxp += 1;
        // SAFETY: tvs[idx] exists.
        let tv = unsafe { &*tvs.wrapping_add(idx) };
        if tv.v_type == VarType::VAR_FLOAT {
            // SAFETY: a Float.
            f = unsafe { tv.vval.v_float };
        } else if tv.v_type == VarType::VAR_NUMBER {
            // SAFETY: a Number.
            f = unsafe { tv.vval.v_number } as float_T;
        } else {
            // SAFETY: the message is NUL-terminated.
            unsafe { emsg(tr(c"E807: Expected Float argument for printf()")) };
        }
    }
    f
}

/// The va_list side of `skip_to_arg` + `va_arg`: argument `*arg_idx` (from 1).
fn va_next(args: &[FmtArg], types: &[u8], arg_idx: &mut c_int, want: c_int) -> FmtArg {
    let i = *arg_idx;
    assert!(
        i >= 1 && i as usize <= args.len(),
        "vim_vsnprintf: argument {i} was not read"
    );
    let got = c_int::from(types[i as usize - 1]);
    // The union member the shim filled must be the one read here.
    assert!(
        class(got) == class(want),
        "vim_vsnprintf: argument {i} read as another type"
    );
    *arg_idx = i + 1;
    args[i as usize - 1]
}

/// The `FmtArg` member a type is stored in.
const fn class(t: c_int) -> u8 {
    match t {
        TYPE_INT | TYPE_LONGINT | TYPE_LONGLONGINT | TYPE_SIGNEDSIZET | TYPE_CHAR => 0,
        TYPE_UNSIGNEDINT | TYPE_UNSIGNEDLONGINT | TYPE_UNSIGNEDLONGLONGINT | TYPE_SIZET => 1,
        TYPE_POINTER | TYPE_STRING => 2,
        _ => 3,
    }
}

/// Return the representation of infinity for printf() function:
/// "-inf", "inf", "+inf", " inf", "-INF", "INF", "+INF" or " INF".
fn infinity_str(
    positive: bool,
    fmt_spec: u8,
    force_sign: c_int,
    space_for_positive: c_int,
) -> &'static CStr {
    const TABLE: [&CStr; 8] = [
        c"-inf", c"inf", c"+inf", c" inf", c"-INF", c"INF", c"+INF", c" INF",
    ];
    let mut idx = c_int::from(positive) * (1 + force_sign + force_sign * space_for_positive);
    if fmt_spec.is_ascii_uppercase() {
        idx += 4;
    }
    TABLE[idx as usize]
}

/// `STRMOVE(d, s)`: memmove including the NUL.
///
/// # Safety
/// `s` is NUL-terminated and `d` has room for it.
unsafe fn strmove(d: *mut c_char, s: *const c_char) {
    // SAFETY: caller contract.
    let n = unsafe { strlen(s) } + 1;
    // SAFETY: caller contract.
    unsafe { core::ptr::copy(s, d, n) };
}

/// The output of the engine: writes what fits in `str[0..str_m]` and counts
/// everything.
struct Out {
    str_: *mut c_char,
    str_m: usize,
    str_l: usize,
    str_avail: bool,
}

impl Out {
    /// Append `n` bytes from `src`.
    ///
    /// # Safety
    /// `src` has `n` readable bytes; `str_` has `str_m` writable bytes.
    unsafe fn copy(&mut self, src: *const c_char, n: usize) {
        if self.str_avail {
            let avail = self.str_m - self.str_l;
            // SAFETY: caller contract; at most `avail` bytes after str_l.
            unsafe { core::ptr::copy(src, self.str_.wrapping_add(self.str_l), n.min(avail)) };
            self.str_avail = n < avail;
        }
        assert!(n <= usize::MAX - self.str_l);
        self.str_l += n;
    }

    /// Append `n` copies of `c`.
    ///
    /// # Safety
    /// `str_` has `str_m` writable bytes.
    unsafe fn fill(&mut self, c: u8, n: usize) {
        if self.str_avail {
            let avail = self.str_m - self.str_l;
            // SAFETY: caller contract; at most `avail` bytes after str_l.
            unsafe { core::ptr::write_bytes(self.str_.wrapping_add(self.str_l), c, n.min(avail)) };
            self.str_avail = n < avail;
        }
        assert!(n <= usize::MAX - self.str_l);
        self.str_l += n;
    }
}

/// Format an integer the way snprintf "%jd", "%ju", "%jo", "%jx" or "%jX"
/// does, into `buf`; returns the length.
fn fmt_int(buf: &mut [u8], spec: u8, arg: i64, uarg: u64) -> usize {
    use core::fmt::Write;
    struct W<'a>(&'a mut [u8], usize);
    impl Write for W<'_> {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let b = s.as_bytes();
            self.0[self.1..self.1 + b.len()].copy_from_slice(b);
            self.1 += b.len();
            Ok(())
        }
    }
    let mut w = W(buf, 0);
    let _ = match spec {
        b'd' => write!(w, "{arg}"),
        b'o' => write!(w, "{uarg:o}"),
        b'x' => write!(w, "{uarg:x}"),
        b'X' => write!(w, "{uarg:X}"),
        _ => write!(w, "{uarg}"),
    };
    w.1
}

/// Write formatted value to the string (strings.c `vim_vsnprintf_typval`).
///
/// # Safety
/// `str_` has `str_m` writable bytes (may be NULL when `str_m` is 0); `fmt`
/// is NULL or NUL-terminated; for `Src::Tv` the list ends with VAR_UNKNOWN;
/// for `Src::Va` the arguments are those `vim_vsnprintf_arg_types` asked
/// for; `parse_fmt_types` accepted `fmt` and found `num_posarg` positional
/// arguments.
unsafe fn vsnprintf_impl(
    str_: *mut c_char,
    str_m: usize,
    fmt: *const c_char,
    num_posarg: usize,
    src: Src,
) -> c_int {
    let tvs: *mut typval_T = match src {
        Src::Tv(t) => t,
        Src::Va(..) => null_mut(),
    };

    let mut out = Out {
        str_,
        str_m,
        str_l: 0,
        str_avail: 0 < str_m,
    };
    let mut arg_idx: c_int = 1;
    let p0: *const c_char = if fmt.is_null() { c"".as_ptr() } else { fmt };
    // SAFETY: caller contract.
    let ok = unsafe { format_loop(&mut out, p0, &src, &mut arg_idx) };

    if ok {
        if str_m > 0 {
            // make sure the string is nul-terminated even at the expense of
            // overwriting the last character (shouldn't happen, but just in case)
            let i = if out.str_l < str_m {
                out.str_l
            } else {
                str_m - 1
            };
            // SAFETY: i < str_m.
            unsafe { *str_.wrapping_add(i) = NUL };
        }

        let last = if num_posarg != 0 {
            num_posarg
        } else {
            (arg_idx - 1) as usize
        };
        // SAFETY: every index up to `last` was checked or read, so it is at
        // most the VAR_UNKNOWN end.
        if !tvs.is_null() && !unsafe { tv_is_unknown(tvs, last) } {
            // SAFETY: the message is NUL-terminated.
            unsafe { emsg(tr(c"E767: Too many arguments to printf()")) };
        }
    }

    // return the number of characters formatted (excluding trailing nul
    // character); that is, the number of characters that would have been
    // written to the buffer if it were large enough.
    out.str_l as c_int
}

/// The main loop of `vim_vsnprintf_typval`. Returns false where C jumps to
/// `error` (only with `Src::Tv`: E1510).
///
/// # Safety
/// As for `vsnprintf_impl`, `p` being the (non-NULL) format.
unsafe fn format_loop(out: &mut Out, mut p: *const c_char, src: &Src, arg_idx: &mut c_int) -> bool {
    let (tvs, args, types): (*mut typval_T, &[FmtArg], &[u8]) = match *src {
        Src::Tv(t) => (t, &[], &[]),
        Src::Va(a, t) => (null_mut(), a, t),
    };
    let overflow_err = !tvs.is_null();

    // All the reads of `p` (and `ptype`) are inside the NUL-terminated format:
    // `p` only moves past a byte that is not the NUL.
    // SAFETY: see above.
    while unsafe { *p } != NUL {
        // SAFETY: see above.
        if unsafe { byte(p) } != b'%' {
            // copy up to the next '%' or NUL without any changes
            // SAFETY: see above.
            let n = unsafe { plain_len(p) };
            // SAFETY: `p` has `n` bytes.
            unsafe { out.copy(p, n) };
            p = p.wrapping_add(n);
            continue;
        }

        let mut min_field_width: usize = 0;
        let mut precision: usize = 0;
        let mut zero_padding = false;
        let mut precision_specified = false;
        let mut justify_left = false;
        let mut alternate_form = false;
        let mut force_sign = false;

        // if both ' ' and '+' flags appear, ' ' flag should be ignored
        let mut space_for_positive: c_int = 1;

        // allowed values: \0, h, l, 2 (for ll), z, L
        let mut length_modifier = 0u8;

        // temporary buffer for simple numeric->string conversion
        let mut tmp = [0 as c_char; TMP_LEN];

        // string address in case of string argument
        let mut str_arg: *const c_char;

        // natural field width of arg without padding and sign
        let mut str_arg_l: usize;

        // unsigned char argument value (only defined for c conversion);
        // standard explicitly states the char argument for the c
        // conversion is unsigned
        let mut uchar_arg = [0u8; 1];

        // number of zeros to be inserted for numeric conversions as
        // required by the precision or minimal field width
        let mut number_of_zeros_to_pad: usize = 0;

        // index into tmp where zero padding is to be inserted
        let mut zero_padding_insertion_ind: usize = 0;

        // buffer for 's' and 'S' specs
        let mut tofree: *mut c_char = null_mut();

        // variable for positional arg
        let mut pos_arg: c_int = -1;

        p = p.wrapping_add(1); // skip '%'

        // First check to see if we find a positional
        // argument specifier
        let mut ptype = p;
        // SAFETY: see above.
        while ascii_isdigit(unsafe { at(ptype) }) {
            ptype = ptype.wrapping_add(1);
        }

        // SAFETY: see above.
        if unsafe { byte(ptype) } == b'$' {
            // Positional argument
            let digstart = p;
            let mut uj = 0u32;
            // SAFETY: see above.
            if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL {
                return false;
            }
            pos_arg = uj as c_int;
            p = p.wrapping_add(1);
        }

        // parse flags
        loop {
            // SAFETY: see above.
            match unsafe { byte(p) } {
                b'0' => zero_padding = true,
                b'-' => justify_left = true,
                // if both '0' and '-' flags appear, '0' should be ignored
                b'+' => {
                    force_sign = true;
                    space_for_positive = 0;
                }
                b' ' => force_sign = true,
                // if both ' ' and '+' flags appear, ' ' should be ignored
                b'#' => alternate_form = true,
                b'\'' => {}
                _ => break,
            }
            p = p.wrapping_add(1);
        }

        // An int read for `*`: (int)tv_nr() or va_arg(ap, int).
        let read_int = |arg_idx: &mut c_int| -> c_int {
            if tvs.is_null() {
                // SAFETY: the shim stored an int widened to `i`.
                unsafe { va_next(args, types, arg_idx, TYPE_INT).i as c_int }
            } else {
                // SAFETY: caller contract.
                unsafe { tv_nr(tvs, arg_idx) as c_int }
            }
        };

        // parse field width
        // SAFETY: see above.
        if unsafe { byte(p) } == b'*' {
            let digstart = p.wrapping_add(1);

            p = p.wrapping_add(1);

            // SAFETY: see above.
            if ascii_isdigit(unsafe { at(p) }) {
                // Positional argument field width
                let mut uj = 0u32;
                // SAFETY: see above.
                if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL {
                    return false;
                }
                *arg_idx = uj as c_int;
                p = p.wrapping_add(1);
            }

            let mut j = read_int(arg_idx);

            // A negative width means left-justify; the same limit applies (#35).
            const MAX_W: c_int = MAX_ALLOWED_STRING_WIDTH as c_int;
            if !(-MAX_W..=MAX_W).contains(&j) {
                if overflow_err {
                    // SAFETY: `digstart` points into the format.
                    unsafe { format_overflow_error(digstart) };
                    return false;
                }
                j = if j > 0 { MAX_W } else { -MAX_W };
            }

            if j >= 0 {
                min_field_width = j as usize;
            } else {
                min_field_width = j.wrapping_neg() as isize as usize;
                justify_left = true;
            }
        // SAFETY: see above.
        } else if ascii_isdigit(unsafe { at(p) }) {
            // size_t could be wider than unsigned int; make sure we treat
            // argument like common implementations do
            let digstart = p;
            let mut uj = 0u32;
            // SAFETY: see above.
            if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL {
                return false;
            }
            min_field_width = uj as usize;
        }

        // parse precision
        // SAFETY: see above.
        if unsafe { byte(p) } == b'.' {
            p = p.wrapping_add(1);
            precision_specified = true;

            // SAFETY: see above.
            if ascii_isdigit(unsafe { at(p) }) {
                // size_t could be wider than unsigned int; make sure we
                // treat argument like common implementations do
                let digstart = p;
                let mut uj = 0u32;
                // SAFETY: see above.
                if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL {
                    return false;
                }
                precision = uj as usize;
            // SAFETY: see above.
            } else if unsafe { byte(p) } == b'*' {
                let digstart = p;

                p = p.wrapping_add(1);

                // SAFETY: see above.
                if ascii_isdigit(unsafe { at(p) }) {
                    // positional argument
                    let mut uj = 0u32;
                    // SAFETY: see above.
                    if unsafe { get_unsigned_int(digstart, &mut p, &mut uj, overflow_err) } == FAIL
                    {
                        return false;
                    }
                    *arg_idx = uj as c_int;
                    p = p.wrapping_add(1);
                }

                let mut j = read_int(arg_idx);

                if j > MAX_ALLOWED_STRING_WIDTH as c_int {
                    if overflow_err {
                        // SAFETY: `digstart` points into the format.
                        unsafe { format_overflow_error(digstart) };
                        return false;
                    }
                    j = MAX_ALLOWED_STRING_WIDTH as c_int;
                }

                if j >= 0 {
                    precision = j as usize;
                } else {
                    precision_specified = false;
                    precision = 0;
                }
            }
        }

        // parse 'h', 'l', 'll' and 'z' length modifiers
        // SAFETY: see above.
        let c = unsafe { byte(p) };
        if c == b'h' || c == b'l' || c == b'z' {
            length_modifier = c;
            p = p.wrapping_add(1);
            // SAFETY: see above.
            if length_modifier == b'l' && unsafe { byte(p) } == b'l' {
                // double l = long long
                length_modifier = b'L';
                p = p.wrapping_add(1);
            }
        }

        // SAFETY: see above.
        let mut fmt_spec = unsafe { byte(p) };

        // common synonyms
        match fmt_spec {
            b'i' => fmt_spec = b'd',
            b'D' => {
                fmt_spec = b'd';
                length_modifier = b'l';
            }
            b'U' => {
                fmt_spec = b'u';
                length_modifier = b'l';
            }
            b'O' => {
                fmt_spec = b'o';
                length_modifier = b'l';
            }
            _ => {}
        }

        if matches!(fmt_spec, b'd' | b'u' | b'o' | b'x' | b'X')
            && !tvs.is_null()
            && length_modifier == 0
        {
            length_modifier = b'L';
        }

        if pos_arg != -1 {
            *arg_idx = pos_arg;
        }

        // get parameter value, do initial processing
        match fmt_spec {
            // '%' and 'c' behave similar to 's' regarding flags and field widths
            b'%' | b'c' | b's' | b'S' => {
                str_arg_l = 1;
                match fmt_spec {
                    b'%' => str_arg = p,
                    b'c' => {
                        let j = read_int(arg_idx);
                        // standard demands unsigned char
                        uchar_arg[0] = j as u8;
                        str_arg = uchar_arg.as_ptr().cast();
                    }
                    _ => {
                        // 's' and 'S'
                        str_arg = if tvs.is_null() {
                            let a = va_next(args, types, arg_idx, TYPE_STRING);
                            // SAFETY: the shim stored a `const char *`.
                            unsafe { a.p }.cast()
                        } else {
                            // SAFETY: caller contract.
                            unsafe { tv_str(tvs, arg_idx, &mut tofree) }
                        };

                        if str_arg.is_null() {
                            // (the ASAN report for a C caller's NULL is in the shim)
                            str_arg = c"[NULL]".as_ptr();
                            str_arg_l = 6;
                        } else if !precision_specified {
                            // make sure not to address string beyond the specified
                            // precision
                            // SAFETY: a non-NULL argument is NUL-terminated.
                            str_arg_l = unsafe { strlen(str_arg) };
                        } else if precision == 0 {
                            // truncate string if necessary as requested by precision
                            str_arg_l = 0;
                        } else {
                            // memchr on HP does not like n > 2^31
                            let n = precision.min(0x7fff_ffff);
                            // SAFETY: stops at the NUL or after `n` bytes.
                            let e = unsafe { xmemscan(str_arg.cast(), 0, n) };
                            str_arg_l = e as usize - str_arg as usize;
                        }
                        if fmt_spec == b'S' {
                            let mut i: usize = 0;
                            let mut p1 = str_arg;
                            // SAFETY: `p1` stays inside the NUL-terminated argument.
                            while unsafe { *p1 } != NUL {
                                // SAFETY: as above.
                                let cell = unsafe { utf_ptr2cells(p1) } as usize;
                                if precision_specified && i + cell > precision {
                                    break;
                                }
                                i += cell;
                                // SAFETY: as above.
                                p1 = p1.wrapping_add(unsafe { utfc_ptr2len(p1) } as usize);
                            }

                            str_arg_l = p1 as usize - str_arg as usize;
                            if min_field_width != 0 {
                                min_field_width =
                                    min_field_width.wrapping_add(str_arg_l.wrapping_sub(i));
                            }
                        }
                    }
                }
            }

            b'd' | b'u' | b'b' | b'B' | b'o' | b'x' | b'X' | b'p' => {
                // u, b, B, o, x, X and p conversion specifiers imply
                // the value is unsigned; d implies a signed value

                // 0 if numeric argument is zero (or if pointer is NULL for 'p'),
                // +1 if greater than zero (or non NULL for 'p'),
                // -1 if negative (unsigned argument is never negative)
                let mut arg_sign: c_int = 0;

                let mut arg: i64 = 0;
                let mut uarg: u64 = 0;

                // only defined for p conversion
                let mut ptr_arg: *const c_void = core::ptr::null();

                // A Number read: tv_nr() or va_arg of type `ty`.
                let read_nr = |arg_idx: &mut c_int, ty: c_int| -> FmtArg {
                    if tvs.is_null() {
                        va_next(args, types, arg_idx, ty)
                    } else {
                        // SAFETY: caller contract.
                        let i = unsafe { tv_nr(tvs, arg_idx) };
                        FmtArg { i }
                    }
                };

                if fmt_spec == b'p' {
                    ptr_arg = if tvs.is_null() {
                        // SAFETY: the shim stored a `void *`.
                        unsafe { va_next(args, types, arg_idx, TYPE_POINTER).p }
                    } else {
                        // SAFETY: caller contract.
                        unsafe { tv_ptr(tvs, arg_idx) }
                    };
                    if !ptr_arg.is_null() {
                        arg_sign = 1;
                    }
                } else if fmt_spec == b'b' || fmt_spec == b'B' {
                    // SAFETY: an unsigned long long (or a Number) as 64 bits.
                    uarg = unsafe { read_nr(arg_idx, TYPE_UNSIGNEDLONGLONGINT).u };
                    arg_sign = c_int::from(uarg != 0);
                } else if fmt_spec == b'd' {
                    // signed
                    // SAFETY (each read): the shim stored the integer widened
                    // to `i`, or tv_nr() returned a Number.
                    arg = match length_modifier {
                        // SAFETY: see above.
                        0 => i64::from(unsafe { read_nr(arg_idx, TYPE_INT).i } as c_int),
                        // char and short arguments are passed as int16_t
                        // SAFETY: see above.
                        b'h' => i64::from(unsafe { read_nr(arg_idx, TYPE_INT).i } as c_int as i16),
                        // SAFETY: see above.
                        b'l' => unsafe { read_nr(arg_idx, TYPE_LONGINT).i },
                        // SAFETY: see above.
                        b'L' => unsafe { read_nr(arg_idx, TYPE_LONGLONGINT).i },
                        // 'z': implementation-defined, usually ptrdiff_t
                        // SAFETY: see above.
                        _ => unsafe { read_nr(arg_idx, TYPE_SIGNEDSIZET).i },
                    };
                    arg_sign = match arg.cmp(&0) {
                        core::cmp::Ordering::Greater => 1,
                        core::cmp::Ordering::Less => -1,
                        core::cmp::Ordering::Equal => 0,
                    };
                } else {
                    // unsigned
                    // SAFETY (each read): the shim stored the integer widened
                    // to `u`, or tv_nr() returned a Number (same bits).
                    uarg = match length_modifier {
                        0 => {
                            // SAFETY: see above.
                            let u = unsafe { read_nr(arg_idx, TYPE_UNSIGNEDINT).u };
                            u64::from(u as u32)
                        }
                        b'h' => {
                            // SAFETY: see above.
                            let u = unsafe { read_nr(arg_idx, TYPE_UNSIGNEDINT).u };
                            u64::from(u as u32 as u16)
                        }
                        // SAFETY: see above.
                        b'l' => unsafe { read_nr(arg_idx, TYPE_UNSIGNEDLONGINT).u },
                        // SAFETY: see above.
                        b'L' => unsafe { read_nr(arg_idx, TYPE_UNSIGNEDLONGLONGINT).u },
                        // SAFETY: see above.
                        _ => unsafe { read_nr(arg_idx, TYPE_SIZET).u },
                    };
                    arg_sign = c_int::from(uarg != 0);
                }

                str_arg = tmp.as_ptr();
                str_arg_l = 0;

                // For d, i, u, o, x, and X conversions, if precision is specified,
                // '0' flag should be ignored. This is so with Solaris 2.6, Digital
                // UNIX 4.0, HPUX 10, Linux, FreeBSD, NetBSD; but not with Perl.
                if precision_specified {
                    zero_padding = false;
                }

                if fmt_spec == b'd' {
                    if force_sign && arg_sign >= 0 {
                        tmp[str_arg_l] =
                            if space_for_positive != 0 { b' ' } else { b'+' } as c_char;
                        str_arg_l += 1;
                    }
                    // leave negative numbers for snprintf to handle, to
                    // avoid handling tricky cases like (short int)-32768
                } else if alternate_form
                    && arg_sign != 0
                    && matches!(fmt_spec, b'x' | b'X' | b'b' | b'B')
                {
                    tmp[str_arg_l] = b'0' as c_char;
                    tmp[str_arg_l + 1] = fmt_spec as c_char;
                    str_arg_l += 2;
                    // alternate form should have no effect for p * conversion, but ...
                }

                zero_padding_insertion_ind = str_arg_l;
                if !precision_specified {
                    precision = 1; // default precision is 1
                }
                if precision == 0 && arg_sign == 0 {
                    // when zero value is formatted with an explicit precision 0,
                    // resulting formatted string is empty (d, i, u, b, B, o, x, X, p)
                } else {
                    match fmt_spec {
                        b'p' => {
                            // pointer
                            // SAFETY: `tmp` has TMP_LEN - str_arg_l bytes left.
                            let n = unsafe {
                                snprintf(
                                    tmp.as_mut_ptr().wrapping_add(str_arg_l),
                                    (TMP_LEN - str_arg_l) as _,
                                    c"%p".as_ptr(),
                                    ptr_arg,
                                )
                            };
                            str_arg_l += n as usize;
                        }
                        b'b' | b'B' => {
                            // binary
                            let mut bits = u64::BITS as usize;
                            while bits > 0 {
                                if (uarg >> (bits - 1)) & 0x1 != 0 {
                                    break;
                                }
                                bits -= 1;
                            }
                            while bits > 0 {
                                bits -= 1;
                                tmp[str_arg_l] = if (uarg >> bits) & 0x1 != 0 {
                                    b'1'
                                } else {
                                    b'0'
                                } as c_char;
                                str_arg_l += 1;
                            }
                        }
                        _ => {
                            // signed, or unsigned with the matching conversion
                            // SAFETY: c_char and u8 have the same layout.
                            let t = unsafe {
                                core::slice::from_raw_parts_mut(
                                    tmp.as_mut_ptr().cast::<u8>(),
                                    TMP_LEN,
                                )
                            };
                            str_arg_l +=
                                fmt_int(&mut t[str_arg_l..TMP_LEN - 1], fmt_spec, arg, uarg);
                        }
                    }
                    assert!(str_arg_l < TMP_LEN);

                    // include the optional minus sign and possible "0x" in the region
                    // before the zero padding insertion point
                    if zero_padding_insertion_ind < str_arg_l
                        && tmp[zero_padding_insertion_ind] == b'-' as c_char
                    {
                        zero_padding_insertion_ind += 1;
                    }
                    if zero_padding_insertion_ind + 1 < str_arg_l
                        && tmp[zero_padding_insertion_ind] == b'0' as c_char
                        && matches!(
                            tmp[zero_padding_insertion_ind + 1] as u8,
                            b'x' | b'X' | b'b' | b'B'
                        )
                    {
                        zero_padding_insertion_ind += 2;
                    }
                }

                {
                    let num_of_digits = str_arg_l - zero_padding_insertion_ind;

                    if alternate_form
                        && fmt_spec == b'o'
                        // unless zero is already the first character
                        && !(zero_padding_insertion_ind < str_arg_l
                            && tmp[zero_padding_insertion_ind] == b'0' as c_char)
                    {
                        // assure leading zero for alternate-form octal numbers
                        if !precision_specified || precision < num_of_digits + 1 {
                            // precision is increased to force the first character to be
                            // zero, except if a zero value is formatted with an explicit
                            // precision of zero
                            precision = num_of_digits + 1;
                        }
                    }
                    // zero padding to specified precision?
                    if num_of_digits < precision {
                        number_of_zeros_to_pad = precision - num_of_digits;
                    }
                }
                // zero padding to specified minimal field width?
                if !justify_left && zero_padding {
                    let n =
                        min_field_width.wrapping_sub(str_arg_l + number_of_zeros_to_pad) as c_int;
                    if n > 0 {
                        number_of_zeros_to_pad += n as usize;
                    }
                }
            }

            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                // floating point
                let mut format = [0 as c_char; 40];
                let mut remove_trailing_zeroes = false;

                let f: f64 = if tvs.is_null() {
                    // SAFETY: the shim stored a double.
                    unsafe { va_next(args, types, arg_idx, TYPE_FLOAT).f }
                } else {
                    // SAFETY: caller contract.
                    unsafe { tv_float(tvs, arg_idx) }
                };

                let abs_f = if f < 0.0 { -f } else { f };

                if fmt_spec == b'g' || fmt_spec == b'G' {
                    // can't use %g directly, cause it prints "1.0" as "1"
                    if (0.001..10_000_000.0).contains(&abs_f) || abs_f == 0.0 {
                        fmt_spec = if fmt_spec.is_ascii_uppercase() {
                            b'F'
                        } else {
                            b'f'
                        };
                    } else {
                        fmt_spec = if fmt_spec == b'g' { b'e' } else { b'E' };
                    }
                    remove_trailing_zeroes = true;
                }

                if f.is_infinite() || (matches!(fmt_spec, b'f' | b'F') && abs_f > 1.0e307) {
                    let s = infinity_str(
                        f > 0.0,
                        fmt_spec,
                        c_int::from(force_sign),
                        space_for_positive,
                    );
                    let b = s.to_bytes_with_nul();
                    for (d, &c) in tmp.iter_mut().zip(b) {
                        *d = c as c_char;
                    }
                    str_arg_l = b.len() - 1;
                    zero_padding = false;
                } else if f.is_nan() {
                    // Not a number: nan or NAN
                    let s: &[u8; 4] = if fmt_spec.is_ascii_uppercase() {
                        b"NAN\0"
                    } else {
                        b"nan\0"
                    };
                    for (d, &c) in tmp.iter_mut().zip(s) {
                        *d = c as c_char;
                    }
                    str_arg_l = 3;
                    zero_padding = false;
                } else {
                    // Regular float number
                    format[0] = b'%' as c_char;
                    let mut l: usize = 1;
                    if force_sign {
                        format[l] = if space_for_positive != 0 { b' ' } else { b'+' } as c_char;
                        l += 1;
                    }
                    if precision_specified {
                        let mut max_prec = TMP_LEN - 10;

                        // make sure we don't get more digits than we have room for
                        if matches!(fmt_spec, b'f' | b'F') && abs_f > 1.0 {
                            // SAFETY: libm, no preconditions.
                            max_prec -= unsafe { log10(abs_f) } as usize;
                        }
                        if precision > max_prec {
                            precision = max_prec;
                        }
                        // SAFETY: `format` has 40 - l bytes left.
                        let n = unsafe {
                            snprintf(
                                format.as_mut_ptr().wrapping_add(l),
                                (format.len() - l) as _,
                                c".%d".as_ptr(),
                                precision as c_int,
                            )
                        };
                        l += n as usize;
                    }

                    assert!(l + 1 < format.len());
                    format[l] = (if fmt_spec == b'F' { b'f' } else { fmt_spec }) as c_char;
                    format[l + 1] = NUL;

                    // SAFETY: `format` is a valid float format and `tmp` has TMP_LEN bytes.
                    let n = unsafe { snprintf(tmp.as_mut_ptr(), TMP_LEN as _, format.as_ptr(), f) };
                    str_arg_l = n as usize;
                    assert!(str_arg_l < TMP_LEN);

                    let tb = tmp.as_mut_ptr();
                    if remove_trailing_zeroes {
                        let mut tp: *mut c_char;

                        // using %g or %G: remove superfluous zeroes
                        if fmt_spec == b'f' || fmt_spec == b'F' {
                            tp = tb.wrapping_add(str_arg_l).wrapping_sub(1);
                        } else {
                            let e = c_int::from(if fmt_spec == b'e' { b'e' } else { b'E' });
                            // SAFETY: `tmp` is NUL-terminated.
                            tp = unsafe { vim_strchr(tb, e) };
                            if !tp.is_null() {
                                // remove superfluous '+' and leading zeroes from exponent
                                // SAFETY: tp[1] is at most the NUL.
                                if unsafe { byte(tp.wrapping_add(1)) } == b'+' {
                                    // change "1.0e+07" to "1.0e07"
                                    // SAFETY: inside `tmp`.
                                    unsafe { strmove(tp.wrapping_add(1), tp.wrapping_add(2)) };
                                    str_arg_l -= 1;
                                }
                                // SAFETY: as above.
                                let i = if unsafe { byte(tp.wrapping_add(1)) } == b'-' {
                                    2
                                } else {
                                    1
                                };
                                // SAFETY: inside the NUL-terminated `tmp`.
                                while unsafe { byte(tp.wrapping_add(i)) } == b'0' {
                                    // change "1.0e07" to "1.0e7"
                                    // SAFETY: as above.
                                    unsafe { strmove(tp.wrapping_add(i), tp.wrapping_add(i + 1)) };
                                    str_arg_l -= 1;
                                }
                                tp = tp.wrapping_sub(1);
                            }
                        }

                        if !tp.is_null() && !precision_specified {
                            // remove trailing zeroes, but keep the one just after a dot
                            while tp > tb.wrapping_add(2)
                                // SAFETY: tmp < tp - 1 < tp inside `tmp`.
                                && unsafe { byte(tp) } == b'0'
                                // SAFETY: as above.
                                && unsafe { byte(tp.wrapping_sub(1)) } != b'.'
                            {
                                // SAFETY: as above.
                                unsafe { strmove(tp, tp.wrapping_add(1)) };
                                tp = tp.wrapping_sub(1);
                                str_arg_l -= 1;
                            }
                        }
                    } else {
                        // Be consistent: some printf("%e") use 1.0e+12 and some
                        // 1.0e+012; remove one zero in the last case.
                        let e = c_int::from(if fmt_spec == b'e' { b'e' } else { b'E' });
                        // SAFETY: `tmp` is NUL-terminated.
                        let tp = unsafe { vim_strchr(tb, e) };
                        // SAFETY (the reads): each one is at most the NUL, as
                        // the && stops at the first one that is not a match.
                        if !tp.is_null()
                            // SAFETY: see above.
                            && matches!(unsafe { byte(tp.wrapping_add(1)) }, b'+' | b'-')
                            // SAFETY: see above.
                            && unsafe { byte(tp.wrapping_add(2)) } == b'0'
                            // SAFETY: see above.
                            && ascii_isdigit(unsafe { at(tp.wrapping_add(3)) })
                            // SAFETY: see above.
                            && ascii_isdigit(unsafe { at(tp.wrapping_add(4)) })
                        {
                            // SAFETY: inside `tmp`.
                            unsafe { strmove(tp.wrapping_add(2), tp.wrapping_add(3)) };
                            str_arg_l -= 1;
                        }
                    }
                }
                if zero_padding
                    && min_field_width > str_arg_l
                    && (tmp[0] == b'-' as c_char || force_sign)
                {
                    // Padding 0's should be inserted after the sign.
                    number_of_zeros_to_pad = min_field_width - str_arg_l;
                    zero_padding_insertion_ind = 1;
                }
                str_arg = tmp.as_ptr();
            }

            _ => {
                // unrecognized conversion specifier, keep format string as-is
                zero_padding = false; // turn zero padding off for non-numeric conversion
                justify_left = true;
                min_field_width = 0; // reset flags

                // discard the unrecognized conversion, just keep
                // the unrecognized conversion character
                str_arg = p;
                str_arg_l = 0;
                // SAFETY: see above.
                if unsafe { *p } != NUL {
                    str_arg_l += 1; // include invalid conversion specifier
                }
                // unchanged if not at end-of-string
            }
        }

        // SAFETY: see above.
        if unsafe { *p } != NUL {
            p = p.wrapping_add(1); // step over the just processed conversion specifier
        }

        // insert padding to the left as requested by min_field_width;
        // this does not include the zero padding in case of numerical conversions
        if !justify_left {
            assert!(str_arg_l <= usize::MAX - number_of_zeros_to_pad);
            if min_field_width > str_arg_l + number_of_zeros_to_pad {
                // left padding with blank or zero
                let pn = min_field_width - (str_arg_l + number_of_zeros_to_pad);
                // SAFETY: caller contract for the output buffer.
                unsafe { out.fill(if zero_padding { b'0' } else { b' ' }, pn) };
            }
        }

        // zero padding as requested by the precision or by the minimal
        // field width for numeric conversions required?
        if number_of_zeros_to_pad == 0 {
            // will not copy first part of numeric right now,
            // force it to be copied later in its entirety
            zero_padding_insertion_ind = 0;
        } else {
            // insert first part of numerics (sign or '0x') before zero padding
            if zero_padding_insertion_ind > 0 {
                // SAFETY: `str_arg` has str_arg_l >= zero_padding_insertion_ind bytes.
                unsafe { out.copy(str_arg, zero_padding_insertion_ind) };
            }

            // insert zero padding as requested by precision or min field width
            // SAFETY: caller contract for the output buffer.
            unsafe { out.fill(b'0', number_of_zeros_to_pad) };
        }

        // insert formatted string
        // (or as-is conversion specifier for unknown conversions)
        if str_arg_l > zero_padding_insertion_ind {
            let sn = str_arg_l - zero_padding_insertion_ind;
            // SAFETY: `str_arg` has `str_arg_l` bytes.
            unsafe { out.copy(str_arg.wrapping_add(zero_padding_insertion_ind), sn) };
        }

        // insert right padding
        if justify_left {
            assert!(str_arg_l <= usize::MAX - number_of_zeros_to_pad);
            if min_field_width > str_arg_l + number_of_zeros_to_pad {
                // right blank padding to the field width
                let pn = min_field_width - (str_arg_l + number_of_zeros_to_pad);
                // SAFETY: caller contract for the output buffer.
                unsafe { out.fill(b' ', pn) };
            }
        }

        // SAFETY: NULL or allocated by encode_tv2echo.
        unsafe { xfree(tofree.cast()) };
    }
    true
}

/// Format `fmt` into `str` (at most `str_m` bytes with the NUL), as
/// `vim_vsnprintf_typval` after `parse_fmt_types`: with `tvs` (printf()) when
/// it is not NULL, else with the `nargs` arguments in `args` that
/// strings_printf_shim.c read for `vim_vsnprintf_arg_types(fmt)`, whose types
/// are in `types`. `num_posarg` is what `vim_vsnprintf_parse_types` gave; the
/// caller frees its `ap_types` afterwards.
///
/// @return the number of bytes, excluding the NUL, that the full result has.
///
/// # Safety
/// `str` has `str_m` writable bytes (it may be NULL when `str_m` is 0); `fmt`
/// is NULL or NUL-terminated and accepted by `vim_vsnprintf_parse_types`;
/// `tvs` is NULL or a list ended by VAR_UNKNOWN; otherwise `args` and
/// `types` have `nargs` entries as described.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_vsnprintf_args(
    str_: *mut c_char,
    str_m: usize,
    fmt: *const c_char,
    num_posarg: c_int,
    args: *const FmtArg,
    types: *const u8,
    nargs: c_int,
    tvs: *mut typval_T,
) -> c_int {
    let num_posarg = num_posarg.max(0) as usize;
    if !tvs.is_null() {
        // SAFETY: caller contract.
        return unsafe { vsnprintf_impl(str_, str_m, fmt, num_posarg, Src::Tv(tvs)) };
    }
    let n = nargs.max(0) as usize;
    let (a, t): (&[FmtArg], &[u8]) = if n == 0 {
        (&[], &[])
    } else {
        // SAFETY: caller contract: `args` holds `nargs` values.
        let a = unsafe { core::slice::from_raw_parts(args, n) };
        // SAFETY: caller contract: `types` holds `nargs` types.
        let t = unsafe { core::slice::from_raw_parts(types, n) };
        (a, t)
    };
    // SAFETY: caller contract.
    unsafe { vsnprintf_impl(str_, str_m, fmt, num_posarg, Src::Va(a, t)) }
}
