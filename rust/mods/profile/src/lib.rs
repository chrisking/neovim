//! Rust port of `src/nvim/profile.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/profile.rs.h (cbindgen).
//!
//! `proftime_T` is a `uint64_t`, so the time arithmetic is plain integer
//! arithmetic with C's unsigned wraparound (`wrapping_*`). The report text is
//! written with libc `fprintf`/`snprintf` and the C format strings, so the
//! float output (`%10.6lf`, `%07.3lf`) is byte for byte what C wrote (plan
//! item 2). The function statics (`profile_msg`'s buffer, the wait times, the
//! `--startuptime` state) are `static mut`s at a fixed address (plan Q8), used
//! from the main thread only. The sort tables are ordered with libc `qsort`
//! and `extern "C"` comparators, so ties keep the C order (plan Q9).
//!
//! `ufunc_T`, `funccall_T`, `expand_T` and `exarg_T` stay opaque; their fields
//! are reached through the offsets in `nvim_profile_offsets` (wrapper.h).

use core::ffi::{CStr, c_char, c_int, c_ulong, c_void};
use core::ptr::{null, null_mut};
use nvim_mod_os_time::os_hrtime;
use nvim_sys::nvim_profile_offsets as O;
use nvim_sys::{
    _IOFBF, FILE, IOSIZE, IObuff, K_SPECIAL, NS_PER_SEC, PROF_NONE, PROF_PAUSED, PROF_YES,
    VimVarIndex, current_sctx, do_profiling, e_notopen, emsg, estack_T, ex_breakadd, exarg_T,
    exestack, expand_T, expand_env_save_opt, fclose, fopen, fprintf, func_tbl_get, funccall_T,
    ga_clear, ga_grow, ga_init, garray_T, get_current_funccal, get_scriptname, gettext,
    hash_removed, hashitem_T, nvim_expand_context, os_fopen, proftime_T, qsort, script_items,
    scriptitem_T, sctx_T, semsg, set_vim_var_nr, setvbuf, skiptowhite, skipwhite, snprintf, stderr,
    strcmp, strncmp, time_fd, ufunc_T, uv_err_name, vim_fgets, xcalloc, xfree, xmalloc,
};

/// Struct used in `sn_prl_ga` for every line of a script (`sn_prl_T`).
#[repr(C)]
struct SnPrl {
    /// nr of times line was executed
    snp_count: c_int,
    /// time spent in a line + children
    sn_prl_total: proftime_T,
    /// time spent in a line itself
    sn_prl_self: proftime_T,
}

// Statics of profile.c, at fixed addresses (plan Q8). Main thread only.
static mut PROF_WAIT_TIME: proftime_T = 0;
/// --startuptime buffer
static mut STARTUPTIME_BUF: *mut c_char = null_mut();
static mut PROFILE_FNAME: *mut c_char = null_mut();
/// `ex_profile`'s function-local `pause_time`.
static mut PAUSE_TIME: proftime_T = 0;
/// `profile_msg`'s static return buffer.
static mut PROFILE_MSG_BUF: [c_char; 50] = [0; 50];
/// `pexpand_what`: true for PEXP_FUNC (never set, as in C), false for PEXP_SUBCMD.
static mut PEXPAND_FUNC: bool = false;
static mut WAIT_TIME: proftime_T = 0;
/// globals for use in the startuptime related functionality (time_*).
static mut G_START_TIME: proftime_T = 0;
static mut G_PREV_TIME: proftime_T = 0;

/// `pexpand_cmds[]`, without its NULL terminator.
const PEXPAND_CMDS: [&CStr; 7] = [
    c"continue",
    c"dump",
    c"file",
    c"func",
    c"pause",
    c"start",
    c"stop",
];

const NUL: c_char = 0;
const NL: c_char = b'\n' as c_char;

// ---------------------------------------------------------------------------
// Field access helpers

/// Pointer to the field at byte offset `off` of the opaque struct at `base`.
fn field<B, T>(base: *mut B, off: u32) -> *mut T {
    base.cast::<u8>().wrapping_add(off as usize).cast::<T>()
}

/// Pointer to a `ufunc_T` field.
fn uf<T>(fp: *mut ufunc_T, off: O::Type) -> *mut T {
    field(fp, off)
}

/// Pointer to a `funccall_T` field.
fn fc<T>(fcp: *mut funccall_T, off: O::Type) -> *mut T {
    field(fcp, off)
}

/// `fp->uf_lines.ga_len`.
///
/// # Safety
/// `fp` is a live ufunc_T.
unsafe fn uf_lines_len(fp: *mut ufunc_T) -> c_int {
    let lines = uf::<garray_T>(fp, O::NVIM_UF_LINES_OFFSET);
    // SAFETY: live ufunc_T (caller).
    unsafe { (*lines).ga_len }
}

/// `FUNCLINE(fp, j)`.
///
/// # Safety
/// `fp` is a live ufunc_T and `0 <= j < uf_lines.ga_len`.
unsafe fn funcline(fp: *mut ufunc_T, j: c_int) -> *mut c_char {
    let lines = uf::<garray_T>(fp, O::NVIM_UF_LINES_OFFSET);
    // SAFETY: live ufunc_T (caller).
    let data = unsafe { (*lines).ga_data }.cast::<*mut c_char>();
    // SAFETY: `j` is in range (caller).
    unsafe { *data.wrapping_add(j as usize) }
}

/// `HI2UF(hi)`.
fn hi2uf(hi: &hashitem_T) -> *mut ufunc_T {
    hi.hi_key
        .cast::<u8>()
        .wrapping_sub(O::NVIM_UF_NAME_OFFSET as usize)
        .cast::<ufunc_T>()
}

/// `HASHITEM_EMPTY(hi)`.
fn hashitem_empty(hi: &hashitem_T) -> bool {
    hi.hi_key.is_null() || hi.hi_key == &raw mut hash_removed
}

/// `SCRIPT_ITEM(id)`.
///
/// # Safety
/// `1 <= id <= script_items.ga_len`.
unsafe fn script_item(id: c_int) -> *mut scriptitem_T {
    // SAFETY: script_items is a C global, main thread only.
    let data = unsafe { (&raw const script_items).read().ga_data }.cast::<*mut scriptitem_T>();
    // SAFETY: `id` is a valid script ID (caller).
    unsafe { *data.wrapping_add(id as usize - 1) }
}

/// `script_items.ga_len`.
fn script_items_len() -> c_int {
    // SAFETY: C global, main thread only.
    unsafe { (&raw const script_items).read().ga_len }
}

/// `current_sctx.sc_sid`.
fn current_sid() -> c_int {
    // SAFETY: C global, main thread only.
    unsafe { (&raw const current_sctx).read().sc_sid }
}

/// `SOURCING_LNUM`.
fn sourcing_lnum() -> c_int {
    // SAFETY: C global, main thread only.
    let es = unsafe { (&raw const exestack).read() };
    let top = es
        .ga_data
        .cast::<estack_T>()
        .wrapping_add(es.ga_len as usize - 1);
    // SAFETY: the execution stack always has at least one entry.
    unsafe { (*top).es_lnum }
}

/// `&PRL_ITEM(si, idx)`; valid to dereference when `idx < sn_prl_ga.ga_maxlen`.
fn prl_item(si: &scriptitem_T, idx: c_int) -> *mut SnPrl {
    si.sn_prl_ga
        .ga_data
        .cast::<SnPrl>()
        .wrapping_add(idx as usize)
}

fn get_do_profiling() -> c_int {
    // SAFETY: C global, main thread only.
    unsafe { (&raw const do_profiling).read() }
}

fn set_do_profiling(v: c_int) {
    // SAFETY: C global, main thread only.
    unsafe { (&raw mut do_profiling).write(v) }
}

fn time_fd_get() -> *mut FILE {
    // SAFETY: C global, main thread only.
    unsafe { (&raw const time_fd).read() }
}

fn time_fd_set(fd: *mut FILE) {
    // SAFETY: C global, main thread only.
    unsafe { (&raw mut time_fd).write(fd) }
}

/// `_(s)`
fn tr(s: &CStr) -> *const c_char {
    // SAFETY: `s` is NUL-terminated.
    unsafe { gettext(s.as_ptr()) }
}

/// `_(e_notopen)`
fn tr_notopen() -> *const c_char {
    // SAFETY: e_notopen is a NUL-terminated C array.
    unsafe { gettext((&raw const e_notopen).cast::<c_char>()) }
}

// ---------------------------------------------------------------------------
// proftime_T arithmetic

/// Gets the current time.
///
/// @return the current time
#[unsafe(no_mangle)]
pub extern "C" fn profile_start() -> proftime_T {
    os_hrtime()
}

/// Computes the time elapsed.
///
/// @return Elapsed time from `tm` until now.
#[unsafe(no_mangle)]
pub extern "C" fn profile_end(tm: proftime_T) -> proftime_T {
    profile_sub(os_hrtime(), tm)
}

/// Gets a string representing time `tm`.
///
/// @warning Do not modify or free this string, not multithread-safe.
///
/// @param tm Time
/// @return Static string representing `tm` in the form "seconds.microseconds".
#[unsafe(no_mangle)]
pub extern "C" fn profile_msg(tm: proftime_T) -> *const c_char {
    let buf = (&raw mut PROFILE_MSG_BUF).cast::<c_char>();
    let secs = profile_signed(tm) as f64 / NS_PER_SEC as f64;
    // SAFETY: the static buffer has 50 bytes; "%10.6lf" takes a double.
    unsafe { snprintf(buf, 50, c"%10.6lf".as_ptr(), secs) };
    buf
}

/// Gets the time `msec` into the future.
///
/// @param msec milliseconds, the maximum number of milliseconds is
///             (2^63 / 10^6) - 1 = 9.223372e+12.
/// @return if msec > 0, returns the time msec past now. Otherwise returns
///         the zero time.
#[unsafe(no_mangle)]
pub extern "C" fn profile_setlimit(msec: i64) -> proftime_T {
    if msec <= 0 {
        // no limit
        return profile_zero();
    }
    // C: msec <= (INT64_MAX / 1000000LL) - 1
    assert!(msec < i64::MAX / 1_000_000);
    let nsec = (msec as proftime_T).wrapping_mul(1_000_000);
    os_hrtime().wrapping_add(nsec)
}

/// Checks if current time has passed `tm`.
///
/// @return true if the current time is past `tm`, false if not or if the
///         timer was not set.
#[unsafe(no_mangle)]
pub extern "C" fn profile_passed_limit(tm: proftime_T) -> bool {
    if tm == 0 {
        // timer was not set
        return false;
    }
    profile_cmp(os_hrtime(), tm) < 0
}

/// Gets the zero time.
///
/// @return the zero time
#[unsafe(no_mangle)]
pub extern "C" fn profile_zero() -> proftime_T {
    0
}

/// Divides time `tm` by `count`.
///
/// @return 0 if count <= 0, otherwise tm / count
#[unsafe(no_mangle)]
pub extern "C" fn profile_divide(tm: proftime_T, count: c_int) -> proftime_T {
    if count <= 0 {
        return profile_zero();
    }
    // f64::round rounds half away from zero, as C's round().
    (tm as f64 / count as f64).round() as proftime_T
}

/// Adds time `tm2` to `tm1`.
///
/// @return `tm1` + `tm2`
#[unsafe(no_mangle)]
pub extern "C" fn profile_add(tm1: proftime_T, tm2: proftime_T) -> proftime_T {
    tm1.wrapping_add(tm2)
}

/// Subtracts time `tm2` from `tm1`.
///
/// Unsigned overflow (wraparound) occurs if `tm2` is greater than `tm1`.
/// Use `profile_signed()` to get the signed integer value.
///
/// @return `tm1` - `tm2`
#[unsafe(no_mangle)]
pub extern "C" fn profile_sub(tm1: proftime_T, tm2: proftime_T) -> proftime_T {
    tm1.wrapping_sub(tm2)
}

/// Adds the `self` time from the total time and the `children` time.
///
/// @return if `total` <= `children`, then self, otherwise `self` + `total` -
///         `children`
#[unsafe(no_mangle)]
pub extern "C" fn profile_self(
    self_: proftime_T,
    total: proftime_T,
    children: proftime_T,
) -> proftime_T {
    // check that the result won't be negative, which can happen with
    // recursive calls.
    if total <= children {
        return self_;
    }
    // add the total time to self and subtract the children's time from self
    profile_sub(profile_add(self_, total), children)
}

/// Gets the current waittime.
fn profile_get_wait() -> proftime_T {
    // SAFETY: module static, main thread only.
    unsafe { (&raw const PROF_WAIT_TIME).read() }
}

/// Sets the current waittime.
#[unsafe(no_mangle)]
pub extern "C" fn profile_set_wait(wait: proftime_T) {
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut PROF_WAIT_TIME).write(wait) }
}

/// Subtracts the passed waittime since `tm`.
///
/// @return `tma` - (waittime - `tm`)
#[unsafe(no_mangle)]
pub extern "C" fn profile_sub_wait(tm: proftime_T, tma: proftime_T) -> proftime_T {
    let tm3 = profile_sub(profile_get_wait(), tm);
    profile_sub(tma, tm3)
}

/// Converts time duration `tm` (`profile_sub` result) to a signed integer.
///
/// @return signed representation of the given time value
#[unsafe(no_mangle)]
pub extern "C" fn profile_signed(tm: proftime_T) -> i64 {
    // (tm > INT64_MAX) is >=150 years, so we can assume it was produced by
    // arithmetic of two proftime_T values.  For human-readable representation
    // (and Vim-compat) we want the difference after unsigned wraparound. #10452
    if tm <= i64::MAX as u64 {
        tm as i64
    } else {
        -((u64::MAX - tm) as i64)
    }
}

/// Compares profiling times.
///
/// Times `tm1` and `tm2` must be less than 150 years apart.
///
/// @return <0: `tm2` < `tm1`
///          0: `tm2` == `tm1`
///         >0: `tm2` > `tm1`
#[unsafe(no_mangle)]
pub extern "C" fn profile_cmp(tm1: proftime_T, tm2: proftime_T) -> c_int {
    if tm1 == tm2 {
        return 0;
    }
    if profile_signed(tm2.wrapping_sub(tm1)) < 0 {
        -1
    } else {
        1
    }
}

// ---------------------------------------------------------------------------
// :profile

/// Reset all profiling information.
///
/// # Safety
/// Main thread; `script_items` and the function table are consistent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn profile_reset() {
    // Reset sourced files.
    for id in 1..=script_items_len() {
        // SAFETY: `id` is a valid script ID.
        let si = unsafe { script_item(id) };
        // SAFETY: a live scriptitem_T, not aliased while we hold it.
        let si = unsafe { &mut *si };
        if si.sn_prof_on {
            si.sn_prof_on = false;
            si.sn_pr_force = false;
            si.sn_pr_child = profile_zero();
            si.sn_pr_nest = 0;
            si.sn_pr_count = 0;
            si.sn_pr_total = profile_zero();
            si.sn_pr_self = profile_zero();
            si.sn_pr_start = profile_zero();
            si.sn_pr_children = profile_zero();
            // SAFETY: an initialized garray (profile_init).
            unsafe { ga_clear(&raw mut si.sn_prl_ga) };
            si.sn_prl_start = profile_zero();
            si.sn_prl_children = profile_zero();
            si.sn_prl_wait = profile_zero();
            si.sn_prl_idx = -1;
            si.sn_prl_execed = 0;
        }
    }

    // Reset functions.
    // SAFETY: returns the global function table.
    let functbl = unsafe { func_tbl_get() };
    // SAFETY: live hashtab.
    let mut todo = unsafe { (*functbl).ht_used };
    // SAFETY: live hashtab.
    let mut hi = unsafe { (*functbl).ht_array };

    while todo > 0 {
        // SAFETY: `hi` is within ht_array while used items remain.
        let item = unsafe { &*hi };
        if !hashitem_empty(item) {
            todo -= 1;
            // SAFETY: a used item's key is the uf_name of a live ufunc_T.
            unsafe { reset_func(hi2uf(item)) };
        }
        hi = hi.wrapping_add(1);
    }

    // XFREE_CLEAR(profile_fname)
    // SAFETY: module static, main thread only.
    let fname = unsafe { (&raw const PROFILE_FNAME).read() };
    // SAFETY: NULL or allocated by expand_env_save_opt.
    unsafe { xfree(fname.cast::<c_void>()) };
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut PROFILE_FNAME).write(null_mut()) };
}

/// The function part of `profile_reset`, for one function.
///
/// # Safety
/// `fp` is a live ufunc_T.
unsafe fn reset_func(fp: *mut ufunc_T) {
    // SAFETY: live ufunc_T (caller).
    if unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROF_INITIALIZED_OFFSET) } == 0 {
        return;
    }
    // SAFETY: live ufunc_T (caller), here and for each field access below.
    unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROFILING_OFFSET) = 0 };
    // SAFETY: as above.
    unsafe { *uf::<c_int>(fp, O::NVIM_UF_TM_COUNT_OFFSET) = 0 };
    // SAFETY: as above.
    unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_TOTAL_OFFSET) = profile_zero() };
    // SAFETY: as above.
    unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_SELF_OFFSET) = profile_zero() };
    // SAFETY: as above.
    unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_CHILDREN_OFFSET) = profile_zero() };

    // SAFETY: as above.
    let count = unsafe { *uf::<*mut c_int>(fp, O::NVIM_UF_TML_COUNT_OFFSET) };
    // SAFETY: as above.
    let total = unsafe { *uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_TOTAL_OFFSET) };
    // SAFETY: as above.
    let self_ = unsafe { *uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_SELF_OFFSET) };
    // SAFETY: as above.
    let len = unsafe { uf_lines_len(fp) };
    for i in 0..len.max(0) as usize {
        // SAFETY: the uf_tml_* arrays have one entry per line (func_do_profile).
        unsafe { *count.wrapping_add(i) = 0 };
        // SAFETY: as above.
        unsafe { *self_.wrapping_add(i) = 0 };
        // SAFETY: as above.
        unsafe { *total.wrapping_add(i) = 0 };
    }

    // SAFETY: live ufunc_T (caller), here and for each field write below.
    unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_START_OFFSET) = profile_zero() };
    // SAFETY: as above.
    unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_CHILDREN_OFFSET) = profile_zero() };
    // SAFETY: as above.
    unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_WAIT_OFFSET) = profile_zero() };
    // SAFETY: as above.
    unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_IDX_OFFSET) = -1 };
    // SAFETY: as above.
    unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_EXECED_OFFSET) = 0 };
}

/// ":profile cmd args"
///
/// # Safety
/// `eap` is a live exarg_T whose `arg` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ex_profile(eap: *mut exarg_T) {
    let argp =
        field::<exarg_T, *mut c_char>(eap, nvim_sys::nvim_exarg_offsets::NVIM_EXARG_ARG_OFFSET);
    // SAFETY: live exarg_T (caller).
    let arg = unsafe { *argp };
    // SAFETY: `arg` is NUL-terminated.
    let e = unsafe { skiptowhite(arg) };
    let len = (e as usize).wrapping_sub(arg as usize) as c_int;
    // SAFETY: `e` points into `arg`.
    let e = unsafe { skipwhite(e) };
    // SAFETY: skipwhite returns a pointer into `arg`, at worst its NUL.
    let e_first = unsafe { *e };

    let is = |name: &CStr| {
        // SAFETY: both NUL-terminated.
        unsafe { strcmp(arg, name.as_ptr()) == 0 }
    };

    // SAFETY: strncmp stops at the NUL of `arg`.
    if len == 5 && unsafe { strncmp(arg, c"start".as_ptr(), 5) } == 0 && e_first != NUL {
        // SAFETY: module static, main thread only.
        let old = unsafe { (&raw const PROFILE_FNAME).read() };
        // SAFETY: NULL or allocated by expand_env_save_opt.
        unsafe { xfree(old.cast::<c_void>()) };
        // SAFETY: `e` is NUL-terminated.
        let fname = unsafe { expand_env_save_opt(e, true, null_mut()) };
        // SAFETY: module static, main thread only.
        unsafe { (&raw mut PROFILE_FNAME).write(fname) };
        set_do_profiling(PROF_YES as c_int);
        profile_set_wait(profile_zero());
        // SAFETY: plain vim-var setter.
        unsafe { set_vim_var_nr(VimVarIndex::VV_PROFILING, 1) };
    } else if get_do_profiling() == PROF_NONE as c_int {
        // SAFETY: the translated message is NUL-terminated.
        unsafe { emsg(tr(c"E750: First use \":profile start {fname}\"")) };
    } else if is(c"stop") {
        // SAFETY: main thread.
        unsafe { profile_dump() };
        set_do_profiling(PROF_NONE as c_int);
        // SAFETY: plain vim-var setter.
        unsafe { set_vim_var_nr(VimVarIndex::VV_PROFILING, 0) };
        // SAFETY: main thread.
        unsafe { profile_reset() };
    } else if is(c"pause") {
        if get_do_profiling() == PROF_YES as c_int {
            // SAFETY: module static, main thread only.
            unsafe { (&raw mut PAUSE_TIME).write(profile_start()) };
        }
        set_do_profiling(PROF_PAUSED as c_int);
    } else if is(c"continue") {
        if get_do_profiling() == PROF_PAUSED as c_int {
            // SAFETY: module static, main thread only.
            let pause = profile_end(unsafe { (&raw const PAUSE_TIME).read() });
            // SAFETY: module static, main thread only.
            unsafe { (&raw mut PAUSE_TIME).write(pause) };
            profile_set_wait(profile_add(profile_get_wait(), pause));
        }
        set_do_profiling(PROF_YES as c_int);
    } else if is(c"dump") {
        // SAFETY: main thread.
        unsafe { profile_dump() };
    } else {
        // The rest is similar to ":breakadd".
        // SAFETY: live exarg_T (caller).
        unsafe { ex_breakadd(eap) };
    }
}

/// Function given to ExpandGeneric() to obtain the profile command
/// specific expansion.
///
/// # Safety
/// Main thread. `xp` is not used.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_profile_name(_xp: *mut expand_T, idx: c_int) -> *mut c_char {
    // SAFETY: module static, main thread only.
    if unsafe { (&raw const PEXPAND_FUNC).read() } {
        return null_mut();
    }
    // `pexpand_cmds[idx]`: the NULL terminator for idx == 7 (ExpandGeneric
    // stops there).
    match PEXPAND_CMDS.get(idx as usize) {
        Some(s) => s.as_ptr().cast_mut(),
        None => null_mut(),
    }
}

/// Handle command line completion for :profile command.
///
/// # Safety
/// `xp` is a live expand_T; `arg` is NUL-terminated and outlives the expansion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_context_in_profile_cmd(xp: *mut expand_T, arg: *const c_char) {
    let ctx = field::<expand_T, c_int>(xp, O::NVIM_XP_CONTEXT_OFFSET);
    let pat = field::<expand_T, *mut c_char>(xp, O::NVIM_XP_PATTERN_OFFSET);
    // Default: expand subcommands.
    // SAFETY: live expand_T (caller).
    unsafe { *ctx = nvim_expand_context::NVIM_EXPAND_PROFILE as c_int };
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut PEXPAND_FUNC).write(false) };
    // SAFETY: live expand_T (caller).
    unsafe { *pat = arg.cast_mut() };

    // SAFETY: `arg` is NUL-terminated.
    let end_subcmd = unsafe { skiptowhite(arg) };
    // SAFETY: skiptowhite returns a pointer into `arg`.
    if unsafe { *end_subcmd } == NUL {
        return;
    }
    let n = (end_subcmd as usize).wrapping_sub(arg as usize);

    // SAFETY: `arg` has `n` bytes before `end_subcmd`; strncmp stops at a NUL.
    let starts = |word: &CStr| unsafe { strncmp(arg, word.as_ptr(), n as c_ulong) } == 0;
    let context = if (n == 5 && starts(c"start")) || (n == 4 && starts(c"file")) {
        nvim_expand_context::NVIM_EXPAND_FILES
    } else if n == 4 && starts(c"func") {
        nvim_expand_context::NVIM_EXPAND_USER_FUNC
    } else {
        // SAFETY: live expand_T (caller).
        unsafe { *ctx = nvim_expand_context::NVIM_EXPAND_NOTHING as c_int };
        return;
    };
    // SAFETY: live expand_T (caller).
    unsafe { *ctx = context as c_int };
    // SAFETY: `end_subcmd` is NUL-terminated.
    let p = unsafe { skipwhite(end_subcmd) };
    // SAFETY: live expand_T (caller).
    unsafe { *pat = p };
}

/// Called when starting to wait for the user to type a character.
#[unsafe(no_mangle)]
pub extern "C" fn prof_input_start() {
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut WAIT_TIME).write(profile_start()) };
}

/// Called when finished waiting for the user to type a character.
#[unsafe(no_mangle)]
pub extern "C" fn prof_input_end() {
    // SAFETY: module static, main thread only.
    let w = profile_end(unsafe { (&raw const WAIT_TIME).read() });
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut WAIT_TIME).write(w) };
    profile_set_wait(profile_add(profile_get_wait(), w));
}

/// @return  true when a function defined in the current script should be
///          profiled.
///
/// # Safety
/// Main thread; `current_sctx.sc_sid`, when positive, is a valid script ID.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prof_def_func() -> bool {
    let sid = current_sid();
    if sid > 0 {
        // SAFETY: valid script ID (caller).
        let si = unsafe { script_item(sid) };
        // SAFETY: live scriptitem_T.
        return unsafe { (*si).sn_pr_force };
    }
    false
}

// ---------------------------------------------------------------------------
// Report

/// `fprintf(fd, s)` for a literal without conversions.
///
/// # Safety
/// `fd` is an open stream.
unsafe fn put(fd: *mut FILE, s: &CStr) {
    debug_assert!(!s.to_bytes().contains(&b'%'));
    // SAFETY: open stream (caller); the format has no conversions.
    unsafe { fprintf(fd, s.as_ptr()) };
}

/// Print the count and times for one function or function line.
///
/// @param prefer_self  when equal print only self time
///
/// # Safety
/// `fd` is an open stream.
unsafe fn prof_func_line(
    fd: *mut FILE,
    count: c_int,
    total: proftime_T,
    self_: proftime_T,
    prefer_self: bool,
) {
    if count > 0 {
        // SAFETY: open stream (caller); "%5d" takes an int.
        unsafe { fprintf(fd, c"%5d ".as_ptr(), count) };
        if prefer_self && total == self_ {
            // SAFETY: open stream (caller).
            unsafe { put(fd, c"           ") };
        } else {
            // SAFETY: open stream (caller); "%s" gets profile_msg's string.
            unsafe { fprintf(fd, c"%s ".as_ptr(), profile_msg(total)) };
        }
        if !prefer_self && total == self_ {
            // SAFETY: open stream (caller).
            unsafe { put(fd, c"           ") };
        } else {
            // SAFETY: open stream (caller); "%s" gets profile_msg's string.
            unsafe { fprintf(fd, c"%s ".as_ptr(), profile_msg(self_)) };
        }
    } else {
        // SAFETY: open stream (caller).
        unsafe { put(fd, c"                            ") };
    }
}

/// `fprintf(fd, plain, uf_name)`, or `fprintf(fd, snr, uf_name + 3)` when the
/// name starts with K_SPECIAL (a `<SNR>` function).
///
/// # Safety
/// `fd` is an open stream; `fp` is a live ufunc_T; `plain` and `snr` each
/// have exactly one `%s`.
unsafe fn put_func_name(fd: *mut FILE, fp: *mut ufunc_T, plain: &CStr, snr: &CStr) {
    let name = uf::<c_char>(fp, O::NVIM_UF_NAME_OFFSET);
    // SAFETY: uf_name is NUL-terminated, so byte 0 exists.
    if unsafe { *name } as u8 == K_SPECIAL as u8 {
        // SAFETY: open stream; a K_SPECIAL name has 3 header bytes, then the rest.
        unsafe { fprintf(fd, snr.as_ptr(), name.wrapping_add(3)) };
    } else {
        // SAFETY: open stream; uf_name is NUL-terminated.
        unsafe { fprintf(fd, plain.as_ptr(), name) };
    }
}

/// @param prefer_self  when equal print only self time
///
/// # Safety
/// `fd` is an open stream; `sorttab` has `st_len` live ufunc_T pointers.
unsafe fn prof_sort_list(
    fd: *mut FILE,
    sorttab: *mut *mut ufunc_T,
    st_len: c_int,
    title: &CStr,
    prefer_self: bool,
) {
    // SAFETY: open stream (caller); "%s" gets a C string.
    unsafe {
        fprintf(
            fd,
            c"FUNCTIONS SORTED ON %s TIME\n".as_ptr(),
            title.as_ptr(),
        )
    };
    // SAFETY: open stream (caller).
    unsafe { put(fd, c"count  total (s)   self (s)  function\n") };
    let mut i = 0;
    while i < 20 && i < st_len {
        // SAFETY: `i < st_len` (caller).
        let fp = unsafe { *sorttab.wrapping_add(i as usize) };
        // SAFETY: live ufunc_T (caller), for the three reads below.
        let count = unsafe { *uf::<c_int>(fp, O::NVIM_UF_TM_COUNT_OFFSET) };
        // SAFETY: as above.
        let total = unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_TOTAL_OFFSET) };
        // SAFETY: as above.
        let self_ = unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_SELF_OFFSET) };
        // SAFETY: open stream (caller).
        unsafe { prof_func_line(fd, count, total, self_, prefer_self) };
        // SAFETY: open stream, live ufunc_T (caller); one "%s" each.
        unsafe { put_func_name(fd, fp, c" %s()\n", c" <SNR>%s()\n") };
        i += 1;
    }
    // SAFETY: open stream (caller).
    unsafe { put(fd, c"\n") };
}

/// The `ufunc_T *` behind a qsort element pointer.
///
/// # Safety
/// `p` points to an element of a `ufunc_T *` array.
unsafe fn sort_elem(p: *const c_void) -> *mut ufunc_T {
    // SAFETY: caller contract.
    unsafe { *p.cast::<*mut ufunc_T>() }
}

/// Compare function for total time sorting.
unsafe extern "C" fn prof_total_cmp(s1: *const c_void, s2: *const c_void) -> c_int {
    // SAFETY: qsort passes pointers to elements of the `ufunc_T *` array.
    let p1 = unsafe { sort_elem(s1) };
    // SAFETY: as above.
    let p2 = unsafe { sort_elem(s2) };
    // SAFETY: live ufunc_T.
    let t1 = unsafe { *uf::<proftime_T>(p1, O::NVIM_UF_TM_TOTAL_OFFSET) };
    // SAFETY: live ufunc_T.
    let t2 = unsafe { *uf::<proftime_T>(p2, O::NVIM_UF_TM_TOTAL_OFFSET) };
    profile_cmp(t1, t2)
}

/// Compare function for self time sorting.
unsafe extern "C" fn prof_self_cmp(s1: *const c_void, s2: *const c_void) -> c_int {
    // SAFETY: qsort passes pointers to elements of the `ufunc_T *` array.
    let p1 = unsafe { sort_elem(s1) };
    // SAFETY: as above.
    let p2 = unsafe { sort_elem(s2) };
    // SAFETY: live ufunc_T.
    let t1 = unsafe { *uf::<proftime_T>(p1, O::NVIM_UF_TM_SELF_OFFSET) };
    // SAFETY: live ufunc_T.
    let t2 = unsafe { *uf::<proftime_T>(p2, O::NVIM_UF_TM_SELF_OFFSET) };
    profile_cmp(t1, t2)
}

/// Start profiling function "fp".
///
/// # Safety
/// `fp` is a live ufunc_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn func_do_profile(fp: *mut ufunc_T) {
    // SAFETY: live ufunc_T (caller).
    let mut len = unsafe { uf_lines_len(fp) };

    // SAFETY: live ufunc_T (caller).
    if unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROF_INITIALIZED_OFFSET) } == 0 {
        if len == 0 {
            len = 1; // avoid getting error for allocating zero bytes
        }
        // SAFETY: live ufunc_T (caller), here and for each field access below.
        unsafe { *uf::<c_int>(fp, O::NVIM_UF_TM_COUNT_OFFSET) = 0 };
        // SAFETY: as above.
        unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_SELF_OFFSET) = profile_zero() };
        // SAFETY: as above.
        unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_TOTAL_OFFSET) = profile_zero() };

        let count = uf::<*mut c_int>(fp, O::NVIM_UF_TML_COUNT_OFFSET);
        // SAFETY: as above.
        if unsafe { (*count).is_null() } {
            // SAFETY: plain allocation.
            let p = unsafe { xcalloc(len as usize, size_of::<c_int>()) };
            // SAFETY: as above.
            unsafe { *count = p.cast::<c_int>() };
        }
        let total = uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_TOTAL_OFFSET);
        // SAFETY: as above.
        if unsafe { (*total).is_null() } {
            // SAFETY: plain allocation.
            let p = unsafe { xcalloc(len as usize, size_of::<proftime_T>()) };
            // SAFETY: as above.
            unsafe { *total = p.cast::<proftime_T>() };
        }
        let self_ = uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_SELF_OFFSET);
        // SAFETY: as above.
        if unsafe { (*self_).is_null() } {
            // SAFETY: plain allocation.
            let p = unsafe { xcalloc(len as usize, size_of::<proftime_T>()) };
            // SAFETY: as above.
            unsafe { *self_ = p.cast::<proftime_T>() };
        }

        // SAFETY: as above.
        unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_IDX_OFFSET) = -1 };
        // SAFETY: as above.
        unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROF_INITIALIZED_OFFSET) = 1 };
    }

    // SAFETY: live ufunc_T (caller).
    unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROFILING_OFFSET) = 1 };
}

/// The current funccall and its function, if that function is being profiled.
///
/// # Safety
/// Main thread.
unsafe fn profiled_funccal() -> Option<(*mut funccall_T, *mut ufunc_T)> {
    // SAFETY: returns the current funccal or NULL.
    let fcp = unsafe { get_current_funccal() };
    if fcp.is_null() {
        return None;
    }
    // SAFETY: live funccall_T.
    let func = unsafe { *fc::<*mut ufunc_T>(fcp, O::NVIM_FC_FUNC_OFFSET) };
    // SAFETY: the fc_func of a live funccall is a live ufunc_T.
    if unsafe { *uf::<c_int>(func, O::NVIM_UF_PROFILING_OFFSET) } != 0 {
        Some((fcp, func))
    } else {
        None
    }
}

/// Prepare profiling for entering a child or something else that is not
/// counted for the script/function itself.
/// Should always be called in pair with prof_child_exit().
///
/// @param tm  place to store waittime
///
/// # Safety
/// Main thread; `tm` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prof_child_enter(tm: *mut proftime_T) {
    // SAFETY: main thread (caller).
    if let Some((fcp, _)) = unsafe { profiled_funccal() } {
        let child = fc::<proftime_T>(fcp, O::NVIM_FC_PROF_CHILD_OFFSET);
        // SAFETY: live funccall_T.
        unsafe { *child = profile_start() };
    }
    // SAFETY: `tm` is writable (caller).
    unsafe { script_prof_save(tm) };
}

/// `*p = profile_add(*p, t)`.
///
/// # Safety
/// `p` is valid for reads and writes.
unsafe fn add_to(p: *mut proftime_T, t: proftime_T) {
    // SAFETY: caller contract.
    let v = unsafe { *p };
    // SAFETY: caller contract.
    unsafe { *p = profile_add(v, t) };
}

/// Take care of time spent in a child.
/// Should always be called after prof_child_enter().
///
/// @param tm  where waittime was stored
///
/// # Safety
/// Main thread; `tm` is readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prof_child_exit(tm: *mut proftime_T) {
    // SAFETY: main thread (caller).
    if let Some((fcp, func)) = unsafe { profiled_funccal() } {
        let child = fc::<proftime_T>(fcp, O::NVIM_FC_PROF_CHILD_OFFSET);
        // SAFETY: live funccall_T.
        let c = profile_end(unsafe { *child });
        // don't count waiting time
        // SAFETY: `tm` is readable (caller).
        let c = profile_sub_wait(unsafe { *tm }, c);
        // SAFETY: live funccall_T.
        unsafe { *child = c };
        // SAFETY: live ufunc_T.
        unsafe { add_to(uf(func, O::NVIM_UF_TM_CHILDREN_OFFSET), c) };
        // SAFETY: live ufunc_T.
        unsafe { add_to(uf(func, O::NVIM_UF_TML_CHILDREN_OFFSET), c) };
    }
    // SAFETY: `tm` is readable (caller).
    unsafe { script_prof_restore(tm) };
}

/// Called when starting to read a function line.
/// "sourcing_lnum" must be correct!
/// When skipping lines it may not actually be executed, but we won't find out
/// until later and we need to store the time now.
///
/// # Safety
/// `cookie` is a live funccall_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn func_line_start(cookie: *mut c_void) {
    let fcp = cookie.cast::<funccall_T>();
    // SAFETY: live funccall_T (caller).
    let fp = unsafe { *fc::<*mut ufunc_T>(fcp, O::NVIM_FC_FUNC_OFFSET) };

    // SAFETY: fc_func is a live ufunc_T, here and for each field access below.
    let profiling = unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROFILING_OFFSET) } != 0;
    // SAFETY: as above.
    if profiling && sourcing_lnum() >= 1 && sourcing_lnum() <= unsafe { uf_lines_len(fp) } {
        let mut idx = sourcing_lnum() - 1;
        // Skip continuation lines.
        // SAFETY: as above; `idx` is a valid line index.
        while idx > 0 && unsafe { funcline(fp, idx) }.is_null() {
            idx -= 1;
        }
        // SAFETY: as above.
        unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_IDX_OFFSET) = idx };
        // SAFETY: as above.
        unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_EXECED_OFFSET) = 0 };
        // SAFETY: as above.
        unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_START_OFFSET) = profile_start() };
        // SAFETY: as above.
        unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_CHILDREN_OFFSET) = profile_zero() };
        // SAFETY: as above.
        unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_WAIT_OFFSET) = profile_get_wait() };
    }
}

/// The cookie's function when `fp->uf_profiling && fp->uf_tml_idx >= 0`.
///
/// # Safety
/// `cookie` is a live funccall_T.
unsafe fn timed_line_func(cookie: *mut c_void) -> Option<*mut ufunc_T> {
    let fcp = cookie.cast::<funccall_T>();
    // SAFETY: live funccall_T (caller).
    let fp = unsafe { *fc::<*mut ufunc_T>(fcp, O::NVIM_FC_FUNC_OFFSET) };
    // SAFETY: fc_func is a live ufunc_T.
    let profiling = unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROFILING_OFFSET) } != 0;
    // SAFETY: as above.
    if profiling && unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_IDX_OFFSET) } >= 0 {
        Some(fp)
    } else {
        None
    }
}

/// Called when actually executing a function line.
///
/// # Safety
/// `cookie` is a live funccall_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn func_line_exec(cookie: *mut c_void) {
    // SAFETY: live funccall_T (caller).
    if let Some(fp) = unsafe { timed_line_func(cookie) } {
        // SAFETY: live ufunc_T.
        unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_EXECED_OFFSET) = 1 };
    }
}

/// Called when done with a function line.
///
/// # Safety
/// `cookie` is a live funccall_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn func_line_end(cookie: *mut c_void) {
    // SAFETY: live funccall_T (caller).
    let Some(fp) = (unsafe { timed_line_func(cookie) }) else {
        return;
    };
    let idx = uf::<c_int>(fp, O::NVIM_UF_TML_IDX_OFFSET);
    // SAFETY: live ufunc_T, here and for each field access below.
    if unsafe { *uf::<c_int>(fp, O::NVIM_UF_TML_EXECED_OFFSET) } != 0 {
        // SAFETY: as above.
        let i = unsafe { *idx } as usize;
        // SAFETY: as above.
        let count = unsafe { *uf::<*mut c_int>(fp, O::NVIM_UF_TML_COUNT_OFFSET) };
        let count = count.wrapping_add(i);
        // SAFETY: `i` is a line index; the array has one entry per line.
        let n = unsafe { *count };
        // SAFETY: as above.
        unsafe { *count = n.wrapping_add(1) };
        let start = uf::<proftime_T>(fp, O::NVIM_UF_TML_START_OFFSET);
        // SAFETY: as above.
        let s = profile_end(unsafe { *start });
        // SAFETY: as above.
        let wait = unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_WAIT_OFFSET) };
        let s = profile_sub_wait(wait, s);
        // SAFETY: as above.
        unsafe { *start = s };
        // SAFETY: as above.
        let total = unsafe { *uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_TOTAL_OFFSET) };
        // SAFETY: `i` is a line index; the array has one entry per line.
        unsafe { add_to(total.wrapping_add(i), s) };
        // SAFETY: as above.
        let children = unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TML_CHILDREN_OFFSET) };
        // SAFETY: as above.
        let self_ = unsafe { *uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_SELF_OFFSET) };
        let self_ = self_.wrapping_add(i);
        // SAFETY: `i` is a line index; the array has one entry per line.
        let old = unsafe { *self_ };
        // SAFETY: as above.
        unsafe { *self_ = profile_self(old, s, children) };
    }
    // SAFETY: as above.
    unsafe { *idx = -1 };
}

/// Dump the profiling results for all functions in file "fd".
///
/// # Safety
/// `fd` is an open stream; main thread.
unsafe fn func_dump_profile(fd: *mut FILE) {
    // SAFETY: returns the global function table.
    let functbl = unsafe { func_tbl_get() };
    let mut st_len: c_int = 0;

    // SAFETY: live hashtab.
    let mut todo = unsafe { (*functbl).ht_used } as c_int;
    if todo == 0 {
        return; // nothing to dump
    }

    let size = size_of::<*mut ufunc_T>() * todo as usize;
    // SAFETY: plain allocation of `todo` pointers.
    let sorttab = unsafe { xmalloc(size) }.cast::<*mut ufunc_T>();

    // SAFETY: live hashtab.
    let mut hi = unsafe { (*functbl).ht_array };
    while todo > 0 {
        // SAFETY: `hi` is within ht_array while used items remain.
        let item = unsafe { &*hi };
        if !hashitem_empty(item) {
            todo -= 1;
            let fp = hi2uf(item);
            // SAFETY: a used item's key is the uf_name of a live ufunc_T.
            if unsafe { *uf::<c_int>(fp, O::NVIM_UF_PROF_INITIALIZED_OFFSET) } != 0 {
                // SAFETY: st_len < ht_used, the allocation's item count.
                unsafe { *sorttab.wrapping_add(st_len as usize) = fp };
                st_len += 1;
                // SAFETY: open stream (caller), live initialized ufunc_T.
                unsafe { dump_func(fd, fp) };
            }
        }
        hi = hi.wrapping_add(1);
    }

    if st_len > 0 {
        // SAFETY: `sorttab` holds `st_len` pointers; the comparator matches.
        unsafe {
            qsort(
                sorttab.cast::<c_void>(),
                st_len as usize,
                size_of::<*mut ufunc_T>(),
                Some(prof_total_cmp),
            )
        };
        // SAFETY: open stream (caller); `st_len` live entries.
        unsafe { prof_sort_list(fd, sorttab, st_len, c"TOTAL", false) };
        // SAFETY: as for the first qsort.
        unsafe {
            qsort(
                sorttab.cast::<c_void>(),
                st_len as usize,
                size_of::<*mut ufunc_T>(),
                Some(prof_self_cmp),
            )
        };
        // SAFETY: open stream (caller); `st_len` live entries.
        unsafe { prof_sort_list(fd, sorttab, st_len, c"SELF", true) };
    }

    // SAFETY: allocated above.
    unsafe { xfree(sorttab.cast::<c_void>()) };
}

/// One "FUNCTION" section of `func_dump_profile`.
///
/// # Safety
/// `fd` is an open stream; `fp` is a live, profile-initialized ufunc_T.
unsafe fn dump_func(fd: *mut FILE, fp: *mut ufunc_T) {
    // SAFETY: open stream, live ufunc_T (caller); one "%s" each.
    unsafe { put_func_name(fd, fp, c"FUNCTION  %s()\n", c"FUNCTION  <SNR>%s()\n") };
    // SAFETY: live ufunc_T (caller).
    let sctx: sctx_T = unsafe { *uf::<sctx_T>(fp, O::NVIM_UF_SCRIPT_CTX_OFFSET) };
    if sctx.sc_sid != 0 {
        let mut should_free = false;
        // SAFETY: by-value sctx; `should_free` is writable.
        let p = unsafe { get_scriptname(sctx, &raw mut should_free) };
        // SAFETY: open stream; "%s" a C string, "%d" the int32 linenr_T (PRIdLINENR).
        unsafe { fprintf(fd, c"    Defined: %s:%d\n".as_ptr(), p, sctx.sc_lnum) };
        if should_free {
            // SAFETY: allocated by get_scriptname.
            unsafe { xfree(p.cast::<c_void>()) };
        }
    }
    // SAFETY: live ufunc_T (caller).
    let count = unsafe { *uf::<c_int>(fp, O::NVIM_UF_TM_COUNT_OFFSET) };
    if count == 1 {
        // SAFETY: open stream (caller).
        unsafe { put(fd, c"Called 1 time\n") };
    } else {
        // SAFETY: open stream (caller); "%d" takes an int.
        unsafe { fprintf(fd, c"Called %d times\n".as_ptr(), count) };
    }
    // SAFETY: live ufunc_T (caller).
    let total = unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_TOTAL_OFFSET) };
    // SAFETY: live ufunc_T (caller).
    let self_ = unsafe { *uf::<proftime_T>(fp, O::NVIM_UF_TM_SELF_OFFSET) };
    // SAFETY: open stream (caller); "%s" gets profile_msg's string.
    unsafe { fprintf(fd, c"Total time: %s\n".as_ptr(), profile_msg(total)) };
    // SAFETY: as above.
    unsafe { fprintf(fd, c" Self time: %s\n".as_ptr(), profile_msg(self_)) };
    // SAFETY: open stream (caller).
    unsafe { put(fd, c"\n") };
    // SAFETY: open stream (caller).
    unsafe { put(fd, c"count  total (s)   self (s)\n") };

    // SAFETY: live ufunc_T (caller), for the three array pointers.
    let tml_count = unsafe { *uf::<*mut c_int>(fp, O::NVIM_UF_TML_COUNT_OFFSET) };
    // SAFETY: as above.
    let tml_total = unsafe { *uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_TOTAL_OFFSET) };
    // SAFETY: as above.
    let tml_self = unsafe { *uf::<*mut proftime_T>(fp, O::NVIM_UF_TML_SELF_OFFSET) };
    let mut i: c_int = 0;
    // SAFETY: live ufunc_T (caller).
    while i < unsafe { uf_lines_len(fp) } {
        // SAFETY: `i` is a line index.
        let line = unsafe { funcline(fp, i) };
        if !line.is_null() {
            let k = i as usize;
            // SAFETY: the uf_tml_* arrays have one entry per line.
            let c = unsafe { *tml_count.wrapping_add(k) };
            // SAFETY: as above.
            let t = unsafe { *tml_total.wrapping_add(k) };
            // SAFETY: as above.
            let s = unsafe { *tml_self.wrapping_add(k) };
            // SAFETY: open stream (caller).
            unsafe { prof_func_line(fd, c, t, s, true) };
            // SAFETY: open stream; the line is NUL-terminated.
            unsafe { fprintf(fd, c"%s\n".as_ptr(), line) };
        }
        i += 1;
    }
    // SAFETY: open stream (caller).
    unsafe { put(fd, c"\n") };
}

/// Start profiling a script.
///
/// # Safety
/// `si` is a live scriptitem_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn profile_init(si: *mut scriptitem_T) {
    // SAFETY: live scriptitem_T (caller).
    let si = unsafe { &mut *si };
    si.sn_pr_count = 0;
    si.sn_pr_total = profile_zero();
    si.sn_pr_self = profile_zero();

    // SAFETY: `sn_prl_ga` is writable.
    unsafe { ga_init(&raw mut si.sn_prl_ga, size_of::<SnPrl>() as c_int, 100) };
    si.sn_prl_idx = -1;
    si.sn_prof_on = true;
    si.sn_pr_nest = 0;
}

/// The current script's item, when `current_sctx.sc_sid` is a valid ID.
fn current_script_item() -> Option<*mut scriptitem_T> {
    let sid = current_sid();
    if sid <= 0 || sid > script_items_len() {
        return None;
    }
    // SAFETY: valid script ID.
    Some(unsafe { script_item(sid) })
}

/// Save time when starting to invoke another script or function.
///
/// @param tm  place to store wait time
///
/// # Safety
/// Main thread; `tm` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_prof_save(tm: *mut proftime_T) {
    if let Some(si) = current_script_item() {
        // SAFETY: live scriptitem_T.
        let si = unsafe { &mut *si };
        // `&&`: sn_pr_nest is incremented only when profiling is on.
        if si.sn_prof_on {
            let nest = si.sn_pr_nest;
            si.sn_pr_nest = nest.wrapping_add(1);
            if nest == 0 {
                si.sn_pr_child = profile_start();
            }
        }
    }
    // SAFETY: `tm` is writable (caller).
    unsafe { *tm = profile_get_wait() };
}

/// Count time spent in children after invoking another script or function.
///
/// # Safety
/// Main thread; `tm` is readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_prof_restore(tm: *const proftime_T) {
    let Some(si) = current_script_item() else {
        return;
    };
    // SAFETY: live scriptitem_T.
    let si = unsafe { &mut *si };
    // `&&`: sn_pr_nest is decremented only when profiling is on.
    if !si.sn_prof_on {
        return;
    }
    si.sn_pr_nest = si.sn_pr_nest.wrapping_sub(1);
    if si.sn_pr_nest == 0 {
        si.sn_pr_child = profile_end(si.sn_pr_child);
        // don't count wait time
        // SAFETY: `tm` is readable (caller).
        si.sn_pr_child = profile_sub_wait(unsafe { *tm }, si.sn_pr_child);
        si.sn_pr_children = profile_add(si.sn_pr_children, si.sn_pr_child);
        si.sn_prl_children = profile_add(si.sn_prl_children, si.sn_pr_child);
    }
}

/// Dump the profiling results for all scripts in file "fd".
///
/// # Safety
/// `fd` is an open stream; main thread.
unsafe fn script_dump_profile(fd: *mut FILE) {
    let iobuff = (&raw mut IObuff).cast::<c_char>();
    let iosize = IOSIZE as usize;
    for id in 1..=script_items_len() {
        // SAFETY: valid script ID.
        let si = unsafe { script_item(id) };
        // SAFETY: live scriptitem_T.
        let si = unsafe { &*si };
        if !si.sn_prof_on {
            continue;
        }
        // SAFETY: open stream (caller); sn_name is NUL-terminated.
        unsafe { fprintf(fd, c"SCRIPT  %s\n".as_ptr(), si.sn_name) };
        if si.sn_pr_count == 1 {
            // SAFETY: open stream (caller).
            unsafe { put(fd, c"Sourced 1 time\n") };
        } else {
            // SAFETY: open stream (caller); "%d" takes an int.
            unsafe { fprintf(fd, c"Sourced %d times\n".as_ptr(), si.sn_pr_count) };
        }
        let total = profile_msg(si.sn_pr_total);
        // SAFETY: open stream (caller); "%s" gets profile_msg's string.
        unsafe { fprintf(fd, c"Total time: %s\n".as_ptr(), total) };
        let self_ = profile_msg(si.sn_pr_self);
        // SAFETY: as above.
        unsafe { fprintf(fd, c" Self time: %s\n".as_ptr(), self_) };
        // SAFETY: open stream (caller).
        unsafe { put(fd, c"\n") };
        // SAFETY: open stream (caller).
        unsafe { put(fd, c"count  total (s)   self (s)\n") };

        // SAFETY: sn_name is NUL-terminated.
        let sfd = unsafe { os_fopen(si.sn_name, c"r".as_ptr()) };
        if sfd.is_null() {
            // SAFETY: open stream (caller).
            unsafe { put(fd, c"Cannot open file!\n") };
        } else {
            // Keep going till the end of file, so that trailing
            // continuation lines are listed.
            let mut i: c_int = 0;
            loop {
                // SAFETY: IObuff has IOSIZE bytes; `sfd` is open.
                if unsafe { vim_fgets(iobuff, IOSIZE as c_int, sfd) } {
                    break;
                }
                // SAFETY: IObuff has IOSIZE bytes and `n < IOSIZE`.
                let at = |n: usize| unsafe { *iobuff.wrapping_add(n) };
                // When a line has been truncated, append NL, taking care
                // of multi-byte characters .
                if at(iosize - 2) != NUL && at(iosize - 2) != NL {
                    let mut n = iosize - 2;
                    // Move to the first byte of this char.
                    // utf_head_off() doesn't work, because it checks
                    // for a truncated character.
                    while n > 0 && (at(n) as u8 & 0xc0) == 0x80 {
                        n -= 1;
                    }
                    // SAFETY: n + 1 < IOSIZE.
                    unsafe { *iobuff.wrapping_add(n) = NL };
                    // SAFETY: as above.
                    unsafe { *iobuff.wrapping_add(n + 1) = NUL };
                }
                let pp = if i < si.sn_prl_ga.ga_len {
                    // SAFETY: items below ga_len are initialized (script_line_start).
                    Some(unsafe { &*prl_item(si, i) })
                } else {
                    None
                };
                match pp {
                    Some(pp) if pp.snp_count > 0 => {
                        // SAFETY: open stream (caller); "%5d" takes an int.
                        unsafe { fprintf(fd, c"%5d ".as_ptr(), pp.snp_count) };
                        if pp.sn_prl_total == pp.sn_prl_self {
                            // SAFETY: open stream (caller).
                            unsafe { put(fd, c"           ") };
                        } else {
                            let s = profile_msg(pp.sn_prl_total);
                            // SAFETY: open stream (caller); "%s" a C string.
                            unsafe { fprintf(fd, c"%s ".as_ptr(), s) };
                        }
                        let s = profile_msg(pp.sn_prl_self);
                        // SAFETY: open stream (caller); "%s" a C string.
                        unsafe { fprintf(fd, c"%s ".as_ptr(), s) };
                    }
                    _ => {
                        // SAFETY: open stream (caller).
                        unsafe { put(fd, c"                            ") };
                    }
                }
                // SAFETY: open stream (caller); IObuff is NUL-terminated.
                unsafe { fprintf(fd, c"%s".as_ptr(), iobuff) };
                i += 1;
            }
            // SAFETY: opened above.
            unsafe { fclose(sfd) };
        }
        // SAFETY: open stream (caller).
        unsafe { put(fd, c"\n") };
    }
}

/// Dump the profiling info.
///
/// # Safety
/// Main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn profile_dump() {
    // SAFETY: module static, main thread only.
    let fname = unsafe { (&raw const PROFILE_FNAME).read() };
    if fname.is_null() {
        return;
    }

    // SAFETY: `fname` is NUL-terminated.
    let fd = unsafe { os_fopen(fname, c"w".as_ptr()) };
    if fd.is_null() {
        // SAFETY: e_notopen takes one "%s".
        unsafe { semsg(tr_notopen(), fname) };
    } else {
        // SAFETY: `fd` is open; main thread.
        unsafe { script_dump_profile(fd) };
        // SAFETY: as above.
        unsafe { func_dump_profile(fd) };
        // SAFETY: opened above.
        unsafe { fclose(fd) };
    }
}

/// Called when starting to read a script line.
/// "sourcing_lnum" must be correct!
/// When skipping lines it may not actually be executed, but we won't find out
/// until later and we need to store the time now.
///
/// # Safety
/// Main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_line_start() {
    let Some(si) = current_script_item() else {
        return;
    };
    // SAFETY: live scriptitem_T.
    let si = unsafe { &mut *si };
    if si.sn_prof_on && sourcing_lnum() >= 1 {
        // Grow the array before starting the timer, so that the time spent
        // here isn't counted.
        // SAFETY: initialized garray (profile_init).
        unsafe { ga_grow(&raw mut si.sn_prl_ga, sourcing_lnum() - si.sn_prl_ga.ga_len) };
        si.sn_prl_idx = sourcing_lnum() - 1;
        while si.sn_prl_ga.ga_len <= si.sn_prl_idx && si.sn_prl_ga.ga_len < si.sn_prl_ga.ga_maxlen {
            // Zero counters for a line that was not used before.
            let pp = prl_item(si, si.sn_prl_ga.ga_len);
            // SAFETY: ga_len < ga_maxlen, so the item is allocated.
            let pp = unsafe { &mut *pp };
            pp.snp_count = 0;
            pp.sn_prl_total = profile_zero();
            pp.sn_prl_self = profile_zero();
            si.sn_prl_ga.ga_len += 1;
        }
        si.sn_prl_execed = 0;
        si.sn_prl_start = profile_start();
        si.sn_prl_children = profile_zero();
        si.sn_prl_wait = profile_get_wait();
    }
}

/// Called when actually executing a function line.
///
/// # Safety
/// Main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_line_exec() {
    let Some(si) = current_script_item() else {
        return;
    };
    // SAFETY: live scriptitem_T.
    let si = unsafe { &mut *si };
    if si.sn_prof_on && si.sn_prl_idx >= 0 {
        si.sn_prl_execed = 1;
    }
}

/// Called when done with a function line.
///
/// # Safety
/// Main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_line_end() {
    let Some(si) = current_script_item() else {
        return;
    };
    // SAFETY: live scriptitem_T.
    let si = unsafe { &mut *si };
    if si.sn_prof_on && si.sn_prl_idx >= 0 && si.sn_prl_idx < si.sn_prl_ga.ga_len {
        if si.sn_prl_execed != 0 {
            let pp = prl_item(si, si.sn_prl_idx);
            // SAFETY: sn_prl_idx < ga_len, so the item is initialized.
            let pp = unsafe { &mut *pp };
            pp.snp_count = pp.snp_count.wrapping_add(1);
            si.sn_prl_start = profile_end(si.sn_prl_start);
            si.sn_prl_start = profile_sub_wait(si.sn_prl_wait, si.sn_prl_start);
            pp.sn_prl_total = profile_add(pp.sn_prl_total, si.sn_prl_start);
            pp.sn_prl_self = profile_self(pp.sn_prl_self, si.sn_prl_start, si.sn_prl_children);
        }
        si.sn_prl_idx = -1;
    }
}

// ---------------------------------------------------------------------------
// --startuptime

fn g_prev_time() -> proftime_T {
    // SAFETY: module static, main thread only.
    unsafe { (&raw const G_PREV_TIME).read() }
}

fn set_g_prev_time(t: proftime_T) {
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut G_PREV_TIME).write(t) }
}

/// Saves the previous time before doing something that could nest.
///
/// After calling this function, the static global `g_prev_time` will
/// contain the current time.
///
/// @param[out] rel to the time elapsed so far
/// @param[out] start the current time
///
/// # Safety
/// `rel` and `start` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_push(rel: *mut proftime_T, start: *mut proftime_T) {
    let now = profile_start();

    // subtract the previous time from now, store it in `rel`
    // SAFETY: writable (caller).
    unsafe { *rel = profile_sub(now, g_prev_time()) };
    // SAFETY: writable (caller).
    unsafe { *start = now };

    // reset global `g_prev_time` for the next call
    set_g_prev_time(now);
}

/// Computes the prev time after doing something that could nest.
///
/// Subtracts `tp` from the static global `g_prev_time`.
///
/// @param tp the time to subtract
#[unsafe(no_mangle)]
pub extern "C" fn time_pop(tp: proftime_T) {
    set_g_prev_time(g_prev_time().wrapping_sub(tp));
}

/// Prints the difference between `then` and `now`.
///
/// the format is "msec.usec".
///
/// # Safety
/// `time_fd` is open.
unsafe fn time_diff(then: proftime_T, now: proftime_T) {
    let diff = profile_sub(now, then);
    // SAFETY: open stream (caller); "%07.3lf" takes a double.
    unsafe { fprintf(time_fd_get(), c"%07.3lf".as_ptr(), diff as f64 / 1.0E6) };
}

/// Initializes the startuptime code.
///
/// Must be called once before calling other startuptime code (such as
/// time_{push,pop,msg,...}).
///
/// @param message the message that will be displayed
///
/// # Safety
/// `message` is NUL-terminated; main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_start(message: *const c_char) {
    let fd = time_fd_get();
    if fd.is_null() {
        return;
    }

    // initialize the global variables
    let now = profile_start();
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut G_START_TIME).write(now) };
    set_g_prev_time(now);

    // SAFETY: open stream, here and for the two writes below.
    unsafe { put(fd, c"\ntimes in msec\n") };
    // SAFETY: as above.
    unsafe { put(fd, c" clock   self+sourced   self:  sourced script\n") };
    // SAFETY: as above.
    unsafe { put(fd, c" clock   elapsed:              other lines\n\n") };

    // SAFETY: `message` is NUL-terminated (caller).
    unsafe { time_msg(message, null()) };
}

/// Prints out timing info.
///
/// @warning don't forget to call `time_start()` once before calling this.
///
/// @param mesg the message to display next to the timing information
/// @param start only for do_source: start time
///
/// # Safety
/// `mesg` is NUL-terminated; `start` is NULL or readable; main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_msg(mesg: *const c_char, start: *const proftime_T) {
    let fd = time_fd_get();
    if fd.is_null() {
        return;
    }

    // print out the difference between `start` (init earlier) and `now`
    let now = profile_start();
    // SAFETY: module static, main thread only.
    let g_start = unsafe { (&raw const G_START_TIME).read() };
    // SAFETY: time_fd is open.
    unsafe { time_diff(g_start, now) };

    // if `start` was supplied, print the diff between `start` and `now`
    if !start.is_null() {
        // SAFETY: open stream.
        unsafe { put(fd, c"  ") };
        // SAFETY: `start` is readable (caller).
        let start = unsafe { *start };
        // SAFETY: time_fd is open.
        unsafe { time_diff(start, now) };
    }

    // print the difference between the global `g_prev_time` and `now`
    // SAFETY: open stream.
    unsafe { put(fd, c"  ") };
    // SAFETY: time_fd is open.
    unsafe { time_diff(g_prev_time(), now) };

    // reset `g_prev_time` and print the message
    set_g_prev_time(now);
    // SAFETY: open stream; `mesg` is NUL-terminated (caller).
    unsafe { fprintf(fd, c": %s\n".as_ptr(), mesg) };
}

/// Initializes the `time_fd` stream for the --startuptime report.
///
/// @param fname startuptime report file path
/// @param proc_name name of the current Nvim process to write in the report.
///
/// # Safety
/// `fname` and `proc_name` are NUL-terminated; main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_init(fname: *const c_char, proc_name: *const c_char) {
    let bufsize: usize = 8192; // Big enough for the entire --startuptime report.
    // SAFETY: `fname` is NUL-terminated (caller).
    let fd = unsafe { fopen(fname, c"a".as_ptr()) };
    time_fd_set(fd);
    // SAFETY: libc global.
    let err = unsafe { (&raw const stderr).read() };
    if fd.is_null() {
        // SAFETY: e_notopen takes one "%s".
        unsafe { fprintf(err, tr_notopen(), fname) };
        return;
    }
    // SAFETY: plain allocation.
    let buf = unsafe { xmalloc(size_of::<c_char>() * (bufsize + 1)) }.cast::<c_char>();
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut STARTUPTIME_BUF).write(buf) };
    // The startuptime file is (potentially) written by multiple Nvim processes concurrently. So each
    // report is buffered, and flushed to disk (`time_finish`) once after startup. `_IOFBF` mode
    // ensures the buffer is not auto-flushed ("controlled buffering").
    // SAFETY: `fd` is open and unused; `buf` has bufsize + 1 bytes and lives until time_finish.
    let r = unsafe { setvbuf(fd, buf, _IOFBF as c_int, bufsize + 1) };
    if r != 0 {
        // SAFETY: allocated above.
        unsafe { xfree(buf.cast::<c_void>()) };
        // SAFETY: module static, main thread only.
        unsafe { (&raw mut STARTUPTIME_BUF).write(null_mut()) };
        // SAFETY: opened above.
        unsafe { fclose(fd) };
        time_fd_set(null_mut());
        // SAFETY: uv_err_name returns a string for any code.
        let name = unsafe { uv_err_name(r) };
        // SAFETY: "%d" an int, "%s" a C string.
        unsafe { fprintf(err, c"time_init: setvbuf failed: %d %s".as_ptr(), r, name) };
        return;
    }
    // SAFETY: open stream; `proc_name` is NUL-terminated (caller).
    unsafe {
        fprintf(
            fd,
            c"--- Startup times for process: %s ---\n".as_ptr(),
            proc_name,
        )
    };
}

/// Flushes the startuptimes to disk for the current process
///
/// # Safety
/// Main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_finish() {
    if time_fd_get().is_null() {
        return;
    }
    // SAFETY: module static, main thread only.
    let buf = unsafe { (&raw const STARTUPTIME_BUF).read() };
    assert!(!buf.is_null());
    // TIME_MSG("--- NVIM STARTED ---\n")
    if !time_fd_get().is_null() {
        // SAFETY: literal message; main thread.
        unsafe { time_msg(c"--- NVIM STARTED ---\n".as_ptr(), null()) };
    }

    // flush buffer to disk
    // SAFETY: open stream.
    unsafe { fclose(time_fd_get()) };
    time_fd_set(null_mut());

    // SAFETY: allocated by time_init; the stream that used it is closed.
    unsafe { xfree(buf.cast::<c_void>()) };
    // SAFETY: module static, main thread only.
    unsafe { (&raw mut STARTUPTIME_BUF).write(null_mut()) };
}
