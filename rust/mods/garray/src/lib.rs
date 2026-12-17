//! Rust port of `src/nvim/garray.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/garray.rs.h (cbindgen).
//!
//! Growing arrays. `garray_T` stays a C type: garray.h's macros (`GA_APPEND`,
//! `GA_APPEND_VIA_PTR`, `GA_DEEP_CLEAR`, ...) read and write its fields directly,
//! so the layout and the meaning of every field are unchanged. `ga_data` is
//! always NULL or memory from `xmalloc()`/`xrealloc()`.
//!
//! Warnings go to the log through C's `logmsg()` with the same text; the line
//! number in a log entry is now the Rust line.

use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_sys::{
    LOGLVL_WRN, PathCmpFlags::kPathCmpLiteral, e_resulting_text_too_long, emsg, garray_T, gettext,
    logmsg, path_equal, sort_strings, xfree, xmallocz, xrealloc, xstrdup,
};

/// Clear an allocated growing array.
///
/// Frees the data and resets the length and capacity, but keeps the item size
/// and grow size.
///
/// # Safety
/// `gap` must point to a valid `garray_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_clear(gap: *mut garray_T) {
    // SAFETY: the caller guarantees `gap` is valid and not aliased during the call.
    let ga = unsafe { &mut *gap };
    // SAFETY: `ga_data` is NULL or owned memory from xmalloc()/xrealloc().
    unsafe { xfree(ga.ga_data) };
    ga.ga_data = core::ptr::null_mut();
    ga.ga_maxlen = 0;
    ga.ga_len = 0;
}

/// Clear a growing array that contains a list of strings (`char *` items, each
/// freed with `xfree()`).
///
/// # Safety
/// `gap` must point to a valid `garray_T` of `ga_len` owned string pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_clear_strings(gap: *mut garray_T) {
    // SAFETY: the caller guarantees `gap` is valid.
    let ga = unsafe { &*gap };
    if !ga.ga_data.is_null() {
        // SAFETY: the array holds `ga_len` string pointers (caller).
        let items = unsafe { items_mut::<*mut c_void>(ga) };
        for &item in items.iter() {
            // SAFETY: each item is an owned string, freed once.
            unsafe { xfree(item) };
        }
    }
    // SAFETY: as above.
    unsafe { ga_clear(gap) };
}

/// Initialize a growing array.
///
/// # Safety
/// `gap` must point to a writable `garray_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_init(gap: *mut garray_T, itemsize: c_int, growsize: c_int) {
    // SAFETY: the caller guarantees `gap` is writable and not aliased during the call.
    let ga = unsafe { &mut *gap };
    ga.ga_data = core::ptr::null_mut();
    ga.ga_maxlen = 0;
    ga.ga_len = 0;
    ga.ga_itemsize = itemsize;
    // SAFETY: as above.
    unsafe { ga_set_growsize(gap, growsize) };
}

/// A setter for the growsize that guarantees it will be at least 1.
///
/// # Safety
/// `gap` must point to a valid `garray_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_set_growsize(gap: *mut garray_T, growsize: c_int) {
    // SAFETY: the caller guarantees `gap` is valid and not aliased during the call.
    let ga = unsafe { &mut *gap };
    if growsize < 1 {
        let fmt = c"trying to set an invalid ga_growsize: %d";
        // SAFETY: valid strings, and the format takes one int.
        unsafe { warn(c"ga_set_growsize", fmt, growsize) };
        ga.ga_growsize = 1;
    } else {
        ga.ga_growsize = growsize;
    }
}

/// Make room in growing array "gap" for at least "n" items.
///
/// Grows by at least `ga_growsize` items and at least half the current length,
/// and zeroes the new memory.
///
/// # Safety
/// `gap` must point to a valid `garray_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_grow(gap: *mut garray_T, n: c_int) {
    // SAFETY: the caller guarantees `gap` is valid and not aliased during the call.
    let ga = unsafe { &mut *gap };
    if ga.ga_maxlen - ga.ga_len >= n {
        // the garray still has enough space, do nothing
        return;
    }

    if ga.ga_growsize < 1 {
        // SAFETY: valid strings, and the format takes one int.
        unsafe {
            warn(
                c"ga_grow",
                c"ga_growsize(%d) is less than 1",
                ga.ga_growsize,
            )
        };
    }

    // The garray grows by at least growsize. A linear growth is very
    // inefficient when the array grows big. This is a compromise between
    // allocating memory that won't be used and too many copy operations. A
    // factor of 1.5 seems reasonable.
    let n = n.max(ga.ga_growsize).max(ga.ga_len / 2);
    let new_maxlen = ga.ga_len.wrapping_add(n);
    // The C code converts to size_t before multiplying; so does this.
    let new_size = (ga.ga_itemsize as usize).wrapping_mul(new_maxlen as usize);
    let old_size = (ga.ga_itemsize as usize).wrapping_mul(ga.ga_maxlen as usize);

    // reallocate and clear the new memory
    // SAFETY: `ga_data` is NULL or from xmalloc()/xrealloc(); xrealloc() never
    // returns NULL (it exits Nvim when out of memory).
    let pp = unsafe { xrealloc(ga.ga_data, new_size) }.cast::<u8>();
    // SAFETY: the block has `new_size` bytes and is not shared.
    let block = unsafe { core::slice::from_raw_parts_mut(pp, new_size) };
    block[old_size..].fill(0);
    ga.ga_maxlen = new_maxlen;
    ga.ga_data = pp.cast();
}

/// Sort "gap" and remove duplicate entries. "gap" is expected to contain a
/// list of file names in allocated memory.
///
/// # Safety
/// `gap` must point to a valid `garray_T` of `ga_len` owned string pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_remove_duplicate_strings(gap: *mut garray_T) {
    // SAFETY: the caller guarantees `gap` is valid and not aliased during the call.
    let ga = unsafe { &mut *gap };
    let fnames = ga.ga_data.cast::<*mut c_char>();

    // sort the growing array, which puts duplicates next to each other
    // SAFETY: `fnames` holds `ga_len` strings.
    unsafe { sort_strings(fnames, ga.ga_len) };

    // loop over the growing array in reverse
    let mut i = ga.ga_len - 1;
    while i > 0 {
        // SAFETY: the array holds `ga_len` string pointers (caller).
        let names = unsafe { items_mut::<*mut c_char>(ga) };
        let (prev, cur) = (names[i as usize - 1], names[i as usize]);
        // SAFETY: both are valid NUL-terminated strings.
        if unsafe { path_equal(prev, cur, kPathCmpLiteral) } {
            // SAFETY: an owned string, removed from the array right after.
            unsafe { xfree(cur.cast()) };
            // close the gap (move all strings one slot lower)
            names.copy_within(i as usize + 1.., i as usize);
            ga.ga_len -= 1;
        }
        i -= 1;
    }
}

/// For a growing array that contains a list of strings: concatenate all the
/// strings with "sep" as separator.
///
/// Returns a new string from `xmalloc()`; "" for an empty array.
///
/// # Safety
/// `gap` must point to a valid `garray_T` of `ga_len` strings; `sep` must be a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_concat_strings(
    gap: *const garray_T,
    sep: *const c_char,
) -> *mut c_char {
    // SAFETY: the caller guarantees `gap` is valid.
    let ga = unsafe { &*gap };
    if ga.ga_len == 0 {
        // SAFETY: a static NUL-terminated string.
        return unsafe { xstrdup(c"".as_ptr()) };
    }
    // SAFETY: the array holds `ga_len` string pointers (caller).
    let items = unsafe { items_mut::<*const c_char>(ga) };
    // SAFETY: `sep` is a NUL-terminated string (caller).
    let sep = unsafe { CStr::from_ptr(sep) }.to_bytes();
    let parts: Vec<&[u8]> = items
        .iter()
        // SAFETY: each item is a NUL-terminated string (caller).
        .map(|&s| unsafe { CStr::from_ptr(s) }.to_bytes())
        .collect();
    // add some space for the (num - 1) separators
    let len = parts.iter().map(|p| p.len()).sum::<usize>() + (parts.len() - 1) * sep.len();

    // SAFETY: xmallocz() never returns NULL and NUL-terminates at `len`.
    let ret = unsafe { xmallocz(len) }.cast::<u8>();
    // SAFETY: `ret` has `len` bytes before the NUL and is not shared.
    let out = unsafe { core::slice::from_raw_parts_mut(ret, len) };
    let mut at = 0;
    for (k, part) in parts.iter().enumerate() {
        if k > 0 {
            out[at..at + sep.len()].copy_from_slice(sep);
            at += sep.len();
        }
        out[at..at + part.len()].copy_from_slice(part);
        at += part.len();
    }
    ret.cast()
}

/// Concatenate a string to a growarray which contains characters.
/// When "s" is NULL does not do anything.
///
/// WARNING:
/// - Does NOT copy the NUL at the end!
/// - The parameter may not overlap with the growing array
///
/// # Safety
/// `gap` must point to a valid byte `garray_T`; `s` must be NULL or a
/// NUL-terminated string outside the array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_concat(gap: *mut garray_T, s: *const c_char) {
    if s.is_null() {
        return;
    }
    // SAFETY: `s` is a NUL-terminated string (caller).
    let len = unsafe { CStr::from_ptr(s) }.count_bytes();
    // SAFETY: forwarded from the caller.
    unsafe { ga_concat_len(gap, s, len) };
}

/// Concatenate a string to a growarray which contains characters.
///
/// Gives E1240 and changes nothing if the result would hold more than INT_MAX
/// bytes.
///
/// # Safety
/// `gap` must point to a valid byte `garray_T`; `s` must point to `len` bytes
/// outside the array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_concat_len(gap: *mut garray_T, s: *const c_char, len: usize) {
    if len == 0 {
        return;
    }
    // SAFETY: the caller guarantees `gap` is valid.
    let cur_len = unsafe { (*gap).ga_len };
    if len > (c_int::MAX - cur_len) as usize {
        // SAFETY: a static message string from errors.h.
        let msg = unsafe { gettext(e_resulting_text_too_long.as_ptr()) };
        // SAFETY: `msg` is a NUL-terminated string.
        unsafe { emsg(msg) };
        return;
    }
    // SAFETY: as above; `len` fits in an int (checked).
    unsafe { ga_grow(gap, len as c_int) };
    // SAFETY: valid, and not aliased during the call.
    let ga = unsafe { &mut *gap };
    let at = ga.ga_len as usize;
    // SAFETY: ga_grow() made room for `len` more bytes after `ga_len`.
    let data = unsafe { core::slice::from_raw_parts_mut(ga.ga_data.cast::<u8>(), at + len) };
    // SAFETY: `s` holds `len` bytes (caller) and does not overlap the array.
    let src = unsafe { core::slice::from_raw_parts(s.cast::<u8>(), len) };
    data[at..].copy_from_slice(src);
    ga.ga_len += len as c_int;
}

/// Append one byte to a growarray which contains bytes.
///
/// # Safety
/// `gap` must point to a valid byte `garray_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_append(gap: *mut garray_T, c: u8) {
    // GA_APPEND(uint8_t, gap, c): no item size check, unlike ga_append_via_ptr().
    // SAFETY: forwarded from the caller.
    unsafe { ga_grow(gap, 1) };
    // SAFETY: valid, and not aliased during the call.
    let ga = unsafe { &mut *gap };
    let at = ga.ga_len as usize;
    // SAFETY: ga_grow() made room for one more byte at `ga_len`.
    let data = unsafe { core::slice::from_raw_parts_mut(ga.ga_data.cast::<u8>(), at + 1) };
    data[at] = c;
    ga.ga_len += 1;
}

/// Makes room for one more item, counts it, and returns a pointer to it.
///
/// # Safety
/// `gap` must point to a valid `garray_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ga_append_via_ptr(gap: *mut garray_T, item_size: usize) -> *mut c_void {
    // SAFETY: the caller guarantees `gap` is valid.
    let itemsize = unsafe { (*gap).ga_itemsize };
    if item_size as c_int != itemsize {
        let fmt = c"wrong item size (%zu), should be %d";
        // SAFETY: valid strings, and the format takes a size_t and an int.
        unsafe { warn(c"ga_append_via_ptr", fmt, (item_size, itemsize)) };
    }
    // SAFETY: as above.
    unsafe { ga_grow(gap, 1) };
    // SAFETY: valid, and not aliased during the call.
    let ga = unsafe { &mut *gap };
    let at = item_size * ga.ga_len as usize;
    ga.ga_len += 1;
    // SAFETY: ga_grow() made room for one more item.
    unsafe { ga.ga_data.cast::<u8>().add(at) }.cast()
}

/// The first `ga_len` items of a garray of `T`s.
///
/// # Safety
/// `ga_data` must hold `ga_len` items of type `T` (or `ga_len` must be 0), and
/// nothing else may access them while the slice is alive.
unsafe fn items_mut<'a, T>(ga: &garray_T) -> &'a mut [T] {
    if ga.ga_len <= 0 || ga.ga_data.is_null() {
        return &mut [];
    }
    // SAFETY: forwarded from the caller.
    unsafe { core::slice::from_raw_parts_mut(ga.ga_data.cast::<T>(), ga.ga_len as usize) }
}

/// Arguments for a warning's printf-style format.
trait WarnArgs {
    /// # Safety
    /// `fmt` must take exactly these arguments.
    unsafe fn log(self, func: &CStr, line: c_int, fmt: &CStr);
}

impl WarnArgs for c_int {
    unsafe fn log(self, func: &CStr, line: c_int, fmt: &CStr) {
        // SAFETY: valid strings; the format takes one int (caller).
        unsafe {
            logmsg(
                LOGLVL_WRN,
                core::ptr::null(),
                func.as_ptr(),
                line,
                true,
                fmt.as_ptr(),
                self,
            )
        };
    }
}

impl WarnArgs for (usize, c_int) {
    unsafe fn log(self, func: &CStr, line: c_int, fmt: &CStr) {
        let (a, b) = self;
        // SAFETY: valid strings; the format takes a size_t and an int (caller).
        unsafe {
            logmsg(
                LOGLVL_WRN,
                core::ptr::null(),
                func.as_ptr(),
                line,
                true,
                fmt.as_ptr(),
                a,
                b,
            )
        };
    }
}

/// `WLOG(fmt, args)` from `func`.
///
/// # Safety
/// `fmt` must take exactly `args`.
#[track_caller]
unsafe fn warn(func: &CStr, fmt: &CStr, args: impl WarnArgs) {
    let line = core::panic::Location::caller().line() as c_int;
    // SAFETY: forwarded from the caller.
    unsafe { args.log(func, line, fmt) };
}
