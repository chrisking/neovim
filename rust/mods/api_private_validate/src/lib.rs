//! Rust port of `src/nvim/api/private/validate.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/api/private/validate.rs.h (cbindgen).
//!
//! The messages are still formatted by C's `api_set_error()` (printf-style), with
//! the same format strings as the C code, so the text is byte-for-byte the same.
//! The `VALIDATE*` macros stay in validate.h and call these functions.

use core::ffi::{CStr, c_char, c_longlong};
use nvim_sys::{
    Array, Error, ErrorType::kErrorTypeValidation, ObjectType, api_set_error, api_typename,
};

/// Whether the NUL-terminated string `s` contains a space (C: `strchr(s, ' ')`).
///
/// A name with a space is a description and is shown without quotes; a name
/// without one is a parameter name and is shown in quotes.
///
/// # Safety
/// `s` must point to a NUL-terminated string.
unsafe fn has_space(s: *const c_char) -> bool {
    // SAFETY: the caller guarantees `s` is a valid NUL-terminated string.
    let s = unsafe { CStr::from_ptr(s) };
    s.to_bytes().contains(&b' ')
}

/// Picks the message format: `desc` if `name` contains a space, else `param`.
///
/// # Safety
/// `name` must point to a NUL-terminated string.
unsafe fn pick(name: *const c_char, desc: &'static CStr, param: &'static CStr) -> *const c_char {
    // SAFETY: forwarded from the caller.
    if unsafe { has_space(name) } {
        desc.as_ptr()
    } else {
        param.as_ptr()
    }
}

/// Creates "Invalid …" message and sets it on `err`.
///
/// `val_s == NULL` means the value is the number `val_n`; `val_s == ""` means
/// there is no value to show.
///
/// # Safety
/// `err` must be a valid `Error`; `name` and (if not NULL) `val_s` must be
/// NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn api_err_invalid(
    err: *mut Error,
    name: *const c_char,
    val_s: *const c_char,
    val_n: i64,
    quote_val: bool,
) {
    // SAFETY: the caller guarantees `name` is a NUL-terminated string.
    let has_space = unsafe { has_space(name) };

    if val_s.is_null() {
        // Number value. `%lld` with a `long long` prints the same as C's PRId64.
        let fmt = if has_space {
            c"Invalid %s: %lld"
        } else {
            c"Invalid '%s': %lld"
        };
        let n: c_longlong = val_n;
        // SAFETY: valid `err`; the format takes a string (`name`) and a long long.
        unsafe { api_set_error(err, kErrorTypeValidation, fmt.as_ptr(), name, n) };
        return;
    }

    // SAFETY: `val_s` is not NULL, so it points to at least its NUL terminator.
    let first = unsafe { *val_s };
    if first == 0 {
        // No value.
        let fmt = if has_space {
            c"Invalid %s"
        } else {
            c"Invalid '%s'"
        };
        // SAFETY: valid `err`, and a format that takes exactly one string, `name`.
        unsafe { api_set_error(err, kErrorTypeValidation, fmt.as_ptr(), name) };
        return;
    }

    // String value.
    let fmt = match (has_space, quote_val) {
        (true, true) => c"Invalid %s: '%s'",
        (true, false) => c"Invalid %s: %s",
        (false, true) => c"Invalid '%s': '%s'",
        (false, false) => c"Invalid '%s': %s",
    };
    // SAFETY: valid `err`; the format takes two strings, `name` and `val_s`.
    unsafe { api_set_error(err, kErrorTypeValidation, fmt.as_ptr(), name, val_s) };
}

/// Creates "Invalid …: expected …" message and sets it on `err`.
///
/// # Safety
/// `err` must be a valid `Error`; `name`, `expected` and (if not NULL) `actual`
/// must be NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn api_err_exp(
    err: *mut Error,
    name: *const c_char,
    expected: *const c_char,
    actual: *const c_char,
) {
    if actual.is_null() {
        // SAFETY: the caller guarantees `name` is a NUL-terminated string.
        let fmt = unsafe {
            pick(
                name,
                c"Invalid %s: expected %s",
                c"Invalid '%s': expected %s",
            )
        };
        // SAFETY: valid `err`; the format takes two strings, `name` and `expected`.
        unsafe { api_set_error(err, kErrorTypeValidation, fmt, name, expected) };
        return;
    }

    // SAFETY: the caller guarantees `name` is a NUL-terminated string.
    let fmt = unsafe {
        pick(
            name,
            c"Invalid %s: expected %s, got %s",
            c"Invalid '%s': expected %s, got %s",
        )
    };
    // SAFETY: valid `err`; the format takes three strings.
    unsafe { api_set_error(err, kErrorTypeValidation, fmt, name, expected, actual) };
}

/// Creates "Required: …" message and sets it on `err`.
///
/// # Safety
/// `err` must be a valid `Error`; `name` must be a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn api_err_required(err: *mut Error, name: *const c_char) {
    // SAFETY: the caller guarantees `name` is a NUL-terminated string.
    let fmt = unsafe { pick(name, c"Required: %s", c"Required: '%s'") };
    // SAFETY: valid `err`; the format takes one string, `name`.
    unsafe { api_set_error(err, kErrorTypeValidation, fmt, name) };
}

/// Creates "Conflict: … not allowed with …" message and sets it on `err`.
///
/// Only `name2` decides the quoting of the second name; `name` is always quoted.
///
/// # Safety
/// `err` must be a valid `Error`; `name` and `name2` must be NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn api_err_conflict(
    err: *mut Error,
    name: *const c_char,
    name2: *const c_char,
) {
    // SAFETY: the caller guarantees `name2` is a NUL-terminated string.
    let fmt = unsafe {
        pick(
            name2,
            c"Conflict: '%s' not allowed with %s",
            c"Conflict: '%s' not allowed with '%s'",
        )
    };
    // SAFETY: valid `err`; the format takes two strings, `name` and `name2`.
    unsafe { api_set_error(err, kErrorTypeValidation, fmt, name, name2) };
}

/// Checks that every item of `arr` is a String and, if `disallow_nl`, that none
/// contains a newline.
///
/// Returns false and sets `err` at the first bad item; returns true otherwise.
///
/// # Safety
/// `arr.items` must point to `arr.size` valid Objects (or `arr.size` must be 0);
/// `name` must be a NUL-terminated string; `err` must be a valid `Error`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_string_array(
    arr: Array,
    name: *mut c_char,
    disallow_nl: bool,
    err: *mut Error,
) -> bool {
    // An empty Array may have NULL `items`, which a slice must not hold.
    if arr.size == 0 {
        return true;
    }
    // SAFETY: the caller guarantees `arr.items` holds `arr.size` items, and it is
    // not NULL because `arr.size > 0`.
    let items = unsafe { core::slice::from_raw_parts(arr.items, arr.size) };
    for item in items {
        if item.type_ != ObjectType::kObjectTypeString {
            // SAFETY: `api_typename` accepts any ObjectType and returns a static string.
            let actual = unsafe { api_typename(item.type_) };
            let fmt = c"Invalid '%s' item: expected String, got %s";
            // SAFETY: valid `err`; the format takes two strings, `name` and `actual`.
            unsafe { api_set_error(err, kErrorTypeValidation, fmt.as_ptr(), name, actual) };
            return false;
        }
        // Disallow newlines in the middle of the line.
        if disallow_nl {
            // SAFETY: the type is String, so `string` is the active union field.
            let s = unsafe { item.data.string };
            // memchr() over 0 bytes reads nothing, and `data` may then be NULL.
            if s.size > 0 {
                // SAFETY: a String's `data` holds `size` bytes; `size > 0`, so it is not NULL.
                let bytes = unsafe { core::slice::from_raw_parts(s.data.cast::<u8>(), s.size) };
                if bytes.contains(&b'\n') {
                    let fmt = c"'%s' item contains newlines";
                    // SAFETY: valid `err`; the format takes one string, `name`.
                    unsafe { api_set_error(err, kErrorTypeValidation, fmt.as_ptr(), name) };
                    return false;
                }
            }
        }
    }
    true
}
