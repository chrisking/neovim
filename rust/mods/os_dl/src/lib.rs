//! Rust port of `src/nvim/os/dl.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/dl.rs.h (cbindgen).

use core::ffi::{c_char, c_int, c_void};
use core::mem::MaybeUninit;
use nvim_sys::{gettext, semsg, uv_dlclose, uv_dlerror, uv_dlopen, uv_dlsym, uv_lib_t, xstrdup};

type StrStrFn = unsafe extern "C" fn(*const c_char) -> *const c_char;
type StrIntFn = unsafe extern "C" fn(*const c_char) -> c_int;
type IntStrFn = unsafe extern "C" fn(c_int) -> *const c_char;
type IntIntFn = unsafe extern "C" fn(c_int) -> c_int;

/// Reports the libuv dl error as `dlerror = "<msg>"` and closes the library.
///
/// # Safety
/// `lib` must have been passed to `uv_dlopen`.
unsafe fn fail(lib: *mut uv_lib_t) -> bool {
    // SAFETY: a static NUL-terminated literal; gettext returns a
    // NUL-terminated string that stays valid.
    let fmt = unsafe { gettext(c"dlerror = \"%s\"".as_ptr()) };
    // SAFETY: `lib` went through uv_dlopen, so uv_dlerror returns its
    // NUL-terminated error message (valid until uv_dlclose below).
    let err = unsafe { uv_dlerror(lib) };
    // SAFETY: `fmt` has one %s, matched by the NUL-terminated `err`.
    unsafe { semsg(fmt, err) };
    // SAFETY: `lib` went through uv_dlopen and is not used afterwards.
    unsafe { uv_dlclose(lib) };
    false
}

/// os_libcall - call a function in a dynamic loadable library
///
/// @param libname the name of the library to load (e.g.: libsomething.so)
/// @param funcname the name of the library function (e.g.: myfunc)
/// @param argv the input string, NULL when using `argi`
/// @param argi the input integer, not used when using `argv` != NULL
/// @param[out] str_out an allocated output string, caller must free if
///             not NULL. NULL when using `int_out`.
/// @param[out] int_out the output integer param
/// @return true on success, false on failure
///
/// # Safety
/// `libname`, `funcname` and `argv` are NULL or NUL-terminated strings. When
/// `str_out` is NULL, `int_out` must be valid for a write. The library
/// function must really have the signature the arguments select (as in C,
/// nothing checks this).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_libcall(
    libname: *const c_char,
    funcname: *const c_char,
    argv: *const c_char,
    argi: c_int,
    str_out: *mut *mut c_char,
    int_out: *mut c_int,
) -> bool {
    if libname.is_null() || funcname.is_null() {
        return false;
    }

    let mut lib = MaybeUninit::<uv_lib_t>::uninit();
    let lib = lib.as_mut_ptr();

    // open the dynamic loadable library
    // SAFETY: `libname` is a NUL-terminated string and `lib` points to
    // writable storage for a uv_lib_t, which uv_dlopen initializes.
    if unsafe { uv_dlopen(libname, lib) } != 0 {
        // SAFETY: `lib` was passed to uv_dlopen.
        return unsafe { fail(lib) };
    }

    // find and load the requested function in the library
    let mut sym: *mut c_void = core::ptr::null_mut();
    // SAFETY: `lib` is open, `funcname` is NUL-terminated, `sym` is writable.
    if unsafe { uv_dlsym(lib, funcname, &mut sym) } != 0 || sym.is_null() {
        // A NULL symbol would be a call through a null pointer in C (UB); it
        // is reported like a failed lookup instead.
        // SAFETY: `lib` was passed to uv_dlopen.
        return unsafe { fail(lib) };
    }

    // call the library and save the result
    // TODO(aktau): catch signals and use jmp (if available) to handle
    // exceptions. So for now we only support those libraries that are well-behaved.
    if !str_out.is_null() {
        let res = if !argv.is_null() {
            // SAFETY: `sym` is a non-null code address from dlsym; the caller
            // promises it is a `const char *(const char *)` function.
            let f = unsafe { core::mem::transmute::<*mut c_void, StrStrFn>(sym) };
            // SAFETY: `argv` is a NUL-terminated string (caller contract).
            unsafe { f(argv) }
        } else {
            // SAFETY: as above, for `const char *(int)`.
            let f = unsafe { core::mem::transmute::<*mut c_void, IntStrFn>(sym) };
            // SAFETY: plain int argument.
            unsafe { f(argi) }
        };
        // assume that ptr values of NULL, 1 or -1 are illegal
        let bad = res.is_null() || res as isize == 1 || res as isize == -1;
        let out = if bad {
            core::ptr::null_mut()
        } else {
            // SAFETY: a legal `res` is a NUL-terminated string returned by
            // the library.
            unsafe { xstrdup(res) }
        };
        // SAFETY: `str_out` is non-null and writable (caller contract).
        unsafe { *str_out = out };
    } else {
        let r = if !argv.is_null() {
            // SAFETY: as above, for `int (const char *)`.
            let f = unsafe { core::mem::transmute::<*mut c_void, StrIntFn>(sym) };
            // SAFETY: `argv` is a NUL-terminated string (caller contract).
            unsafe { f(argv) }
        } else {
            // SAFETY: as above, for `int (int)`.
            let f = unsafe { core::mem::transmute::<*mut c_void, IntIntFn>(sym) };
            // SAFETY: plain int argument.
            unsafe { f(argi) }
        };
        // SAFETY: with `str_out` NULL, `int_out` is writable (caller contract).
        unsafe { *int_out = r };
    }

    // free the library
    // SAFETY: `lib` is open and is not used afterwards.
    unsafe { uv_dlclose(lib) };

    true
}
