//! Rust port of `src/nvim/os/time.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/time.rs.h (cbindgen).
//!
//! `tz_cache` is read and written without a lock, exactly as in C, although
//! log.c reaches `os_localtime_r` from other threads (an existing race; plan
//! wave 2 (d): keep it, don't fix it silently). Only the UNIX branch of
//! `os_localtime_r` is ported (plan Q13).

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_uint};
use nvim_sys::event::loop_process_events_until;
use nvim_sys::{
    NS_PER_SEC, Timestamp, gettext, got_int, localtime_r, main_loop, os_getenv_noalloc,
    os_input_ready, strftime, strncmp, strptime, time, time_t, tm, tzset, uv_clock_gettime,
    uv_clock_id, uv_err_name, uv_hrtime, uv_now, uv_sleep, uv_timespec64_t, xstrlcat, xstrlcpy,
};

/// Gets a high-resolution (nanosecond), monotonically-increasing time relative
/// to an arbitrary time in the past.
#[unsafe(no_mangle)]
pub extern "C" fn os_hrtime() -> u64 {
    // SAFETY: uv_hrtime has no preconditions.
    unsafe { uv_hrtime() }
}

/// Obtain the current system time from a high-resolution real-time clock
/// source (nanoseconds since the UNIX epoch), or 0 on error.
#[unsafe(no_mangle)]
pub extern "C" fn os_realtime() -> i64 {
    let mut ts = uv_timespec64_t {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid, writable uv_timespec64_t.
    let error_number = unsafe { uv_clock_gettime(uv_clock_id::UV_CLOCK_REALTIME, &mut ts) };
    if error_number != 0 {
        // SAFETY: uv_err_name accepts any error code.
        let name = unsafe { uv_err_name(error_number) };
        // SAFETY: it returns a static (or leaked) NUL-terminated string.
        let name = unsafe { core::ffi::CStr::from_ptr(name) };
        nvim_sys::elog!(
            "os_realtime",
            "uv_clock_gettime failed: {} {}",
            error_number,
            name.to_string_lossy()
        );
        return 0;
    }
    ts.tv_sec
        .wrapping_mul(i64::from(NS_PER_SEC))
        .wrapping_add(i64::from(ts.tv_nsec))
}

/// Gets a millisecond-resolution, monotonically-increasing time, as cached by
/// the main loop (it changes only on the next loop tick).
#[unsafe(no_mangle)]
pub extern "C" fn os_now() -> u64 {
    let main = &raw const main_loop;
    // SAFETY: main_loop is defined in main.c; this only computes the address
    // of its `uv` field.
    let uv = unsafe { &raw const (*main).uv };
    // SAFETY: the loop is initialized before any caller runs; uv_now only
    // reads its cached time.
    unsafe { uv_now(uv) }
}

/// Sleeps for `ms` milliseconds, processing events.
///
/// @param ignoreinput If true, only SIGINT (CTRL-C) can interrupt.
#[unsafe(no_mangle)]
pub extern "C" fn os_delay(ms: u64, ignoreinput: bool) {
    nvim_sys::dlog!("os_delay", "{} ms", ms);
    let ms = ms.min(i32::MAX as u64);
    // The condition re-reads got_int / input state every round, as the C
    // macro does, because callbacks change them while events are processed.
    let cond = || {
        if ignoreinput {
            // SAFETY: got_int is a C global; a volatile read sees updates made
            // by callbacks during event processing.
            unsafe { core::ptr::read_volatile(&raw const got_int) }
        } else {
            // SAFETY: os_input_ready accepts NULL (use the main queue).
            unsafe { os_input_ready(core::ptr::null_mut()) }
        }
    };
    // SAFETY: main_loop is initialized before any caller runs; no Rust
    // references into C state are held across the call.
    unsafe {
        loop_process_events_until(&raw mut main_loop, core::ptr::null_mut(), ms as i64, cond)
    };
}

/// Sleeps for `ms` milliseconds without checking for events or interrupts.
#[unsafe(no_mangle)]
pub extern "C" fn os_sleep(ms: u64) {
    let ms = ms.min(u64::from(c_uint::MAX));
    // SAFETY: uv_sleep has no preconditions.
    unsafe { uv_sleep(ms as c_uint) };
}

/// Cache of the current timezone name as retrieved from TZ, or an empty
/// string where unset, up to 64 octets long including the trailing NUL.
struct TzCache(UnsafeCell<[c_char; 64]>);
// SAFETY: not actually synchronized, matching the C static (see the module
// docs): concurrent os_localtime_r calls race exactly as they do in C.
unsafe impl Sync for TzCache {}
static TZ_CACHE: TzCache = TzCache(UnsafeCell::new([0; 64]));

/// Portable version of POSIX localtime_r(). Returns NULL on error.
///
/// # Safety
/// `clock` and `result` are valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_localtime_r(clock: *const time_t, result: *mut tm) -> *mut tm {
    // Check whether TZ has changed since the last run and call tzset(3) if so:
    // POSIX doesn't require localtime_r() to do that, and we don't want to call
    // tzset() every time.
    // SAFETY: the name is a NUL-terminated literal.
    let mut tz: *const c_char = unsafe { os_getenv_noalloc(c"TZ".as_ptr()) };
    if tz.is_null() {
        tz = c"".as_ptr();
    }
    let cache = TZ_CACHE.0.get().cast::<c_char>();
    // SAFETY: both are NUL-terminated (`cache` always holds a NUL within its
    // 64 bytes); strncmp reads at most 63 bytes.
    if unsafe { strncmp(cache, tz, 63) } != 0 {
        // SAFETY: tzset has no preconditions.
        unsafe { tzset() };
        // SAFETY: `cache` has room for 64 bytes; `tz` is NUL-terminated.
        unsafe { xstrlcpy(cache, tz, 64) };
    }
    // SAFETY: valid pointers (caller contract).
    unsafe { localtime_r(clock, result) }
}

/// Gets the current Unix timestamp and adjusts it to local time.
///
/// # Safety
/// `result` is a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_localtime(result: *mut tm) -> *mut tm {
    // SAFETY: time accepts NULL.
    let rawtime = unsafe { time(core::ptr::null_mut()) };
    // SAFETY: `rawtime` is a local; `result` is valid (caller contract).
    unsafe { os_localtime_r(&rawtime, result) }
}

/// Portable version of POSIX ctime_r(): `clock` as human-readable local time
/// in `result` (`result_len` bytes), with a trailing newline if asked.
///
/// # Safety
/// `clock` is valid; `result` is writable for `result_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_ctime_r(
    clock: *const time_t,
    result: *mut c_char,
    result_len: usize,
    add_newline: bool,
) -> *mut c_char {
    let mut clock_local = core::mem::MaybeUninit::<tm>::uninit();
    // SAFETY: `clock` is valid; `clock_local` is writable storage for a tm.
    let clock_local_ptr = unsafe { os_localtime_r(clock, clock_local.as_mut_ptr()) };
    let n = result_len.wrapping_sub(1);
    let invalid = || {
        // SAFETY: a static NUL-terminated literal.
        let msg = unsafe { gettext(c"(Invalid)".as_ptr()) };
        // SAFETY: `result` is writable for `result_len` bytes (caller).
        unsafe { xstrlcpy(result, msg, n) };
    };
    if clock_local_ptr.is_null() {
        invalid();
    } else {
        // SAFETY: a static NUL-terminated literal.
        let fmt = unsafe { gettext(c"%a %b %d %H:%M:%S %Y".as_ptr()) };
        // SAFETY: `result` is writable for `n` bytes; `fmt` is a format
        // string; `clock_local_ptr` points to the tm filled above.
        if unsafe { strftime(result, n, fmt, clock_local_ptr) } == 0 {
            // The contents are undefined when strftime returns 0.
            invalid();
        }
    }
    if add_newline {
        // SAFETY: `result` is NUL-terminated and `result_len` bytes long.
        unsafe { xstrlcat(result, c"\n".as_ptr(), result_len) };
    }
    result
}

/// Gets the current Unix timestamp as human-readable local time.
///
/// # Safety
/// `result` is writable for `result_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_ctime(
    result: *mut c_char,
    result_len: usize,
    add_newline: bool,
) -> *mut c_char {
    // SAFETY: time accepts NULL.
    let rawtime = unsafe { time(core::ptr::null_mut()) };
    // SAFETY: `rawtime` is a local; `result` as the caller promises.
    unsafe { os_ctime_r(&rawtime, result, result_len, add_newline) }
}

/// Portable version of POSIX strptime(): pointer to the first unprocessed
/// character, or NULL.
///
/// # Safety
/// `str` and `format` are NUL-terminated; `tm` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_strptime(
    str: *const c_char,
    format: *const c_char,
    tm: *mut tm,
) -> *mut c_char {
    // SAFETY: caller contract.
    unsafe { strptime(str, format, tm) }
}

/// Obtains the current Unix timestamp (seconds since the epoch).
#[unsafe(no_mangle)]
pub extern "C" fn os_time() -> Timestamp {
    // SAFETY: time accepts NULL.
    unsafe { time(core::ptr::null_mut()) as Timestamp }
}
