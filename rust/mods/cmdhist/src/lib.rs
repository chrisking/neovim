//! Rust port of `src/nvim/cmdhist.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/cmdhist.rs.h (cbindgen).
//!
//! The history tables are the C ones, unchanged: per history type a circular
//! array of `histentry_T` allocated with `xmalloc`, the index of the newest
//! entry in `hisidx` and the newest entry number in `hisnum`. shada.c and
//! ex_getln.c read and write them through `get_histentry`, `get_hisidx`,
//! `hist_iter`, `hist_get_array`, ..., so the entry layout stays exactly as in
//! C: `hisstr` is an `xmalloc`ed string with the search separator stored in the
//! byte after its NUL (`hisstr[hisstrlen + 1]`). The statics are `static mut`
//! at a fixed address (plan Q8), touched from the main thread only.

use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr::null_mut;
use nvim_sys::{
    Columns, EvalFuncData, FAIL, HistoryType, IOSIZE, IObuff, OK, OptInt, RE_MAGIC, RE_STRING,
    VarType, check_secure, cmdmod, exarg_T, expand_T, get_cmdline_firstc, get_list_range, gettext,
    got_int, histentry_T, maptick, mb_string2cells, message_filtered, msg, msg_ext_set_kind,
    msg_outtrans, msg_putchar, msg_puts_title, os_time, p_hi, regmatch_T, semsg, strncasecmp,
    trunc_string, tv_get_number, tv_get_number_chk, tv_get_string_buf, tv_get_string_chk, typval_T,
    vim_regcomp, vim_regexec, vim_regfree, xfree, xmalloc, xstrlcpy, xstrnsave,
};

/// `HistoryType` as the C enum type (cbindgen renames it back).
type HistoryTypeT = HistoryType::Type;

const HIST_DEFAULT: HistoryTypeT = HistoryType::HIST_DEFAULT;
const HIST_INVALID: HistoryTypeT = HistoryType::HIST_INVALID;
const HIST_CMD: HistoryTypeT = HistoryType::HIST_CMD;
const HIST_SEARCH: HistoryTypeT = HistoryType::HIST_SEARCH;
const HIST_EXPR: HistoryTypeT = HistoryType::HIST_EXPR;
const HIST_INPUT: HistoryTypeT = HistoryType::HIST_INPUT;
const HIST_DEBUG: HistoryTypeT = HistoryType::HIST_DEBUG;

/// Number of history tables.
const HIST_COUNT: usize = nvim_sys::nvim_cmdhist_consts::NVIM_HIST_COUNT as usize;
const CMOD_KEEPPATTERNS: c_int = nvim_sys::nvim_cmdhist_consts::NVIM_CMOD_KEEPPATTERNS as c_int;
const NUMBUFLEN: usize = nvim_sys::nvim_cmdhist_consts::NVIM_NUMBUFLEN as usize;
const _: () = assert!(HIST_COUNT == HIST_DEBUG as usize + 1);

// The history state. Main thread only (plan Q8).
static mut HISTORY: [*mut histentry_T; HIST_COUNT] = [null_mut(); HIST_COUNT];
/// Last used entry.
static mut HISIDX: [c_int; HIST_COUNT] = [-1; HIST_COUNT];
/// Identifying (unique) number of newest history entry.
static mut HISNUM: [c_int; HIST_COUNT] = [0; HIST_COUNT];
/// Actual length of history tables.
static mut HISLEN: c_int = 0;
/// Last seen maptick.
static mut LAST_MAPTICK: c_int = -1;

/// Table of history names.
/// These names are used in :history and various hist...() functions.
/// It is sufficient to give the significant prefix of a history name.
const HISTORY_NAMES: [&CStr; 5] = [c"cmd", c"search", c"expr", c"input", c"debug"];

fn hislen() -> c_int {
    // SAFETY: a plain static; main thread only.
    unsafe { (&raw const HISLEN).read() }
}

/// `&history[t]`. Panics where C would index out of bounds.
fn table_p(t: c_int) -> *mut *mut histentry_T {
    assert!((t as usize) < HIST_COUNT);
    (&raw mut HISTORY)
        .cast::<*mut histentry_T>()
        .wrapping_add(t as usize)
}

/// `history[t]`
fn table(t: c_int) -> *mut histentry_T {
    // SAFETY: `table_p` is in bounds of the static; main thread only.
    unsafe { table_p(t).read() }
}

fn set_table(t: c_int, p: *mut histentry_T) {
    // SAFETY: as in `table`.
    unsafe { table_p(t).write(p) };
}

/// `&hisidx[t]`. Panics where C would index out of bounds.
fn hisidx_p(t: c_int) -> *mut c_int {
    assert!((t as usize) < HIST_COUNT);
    (&raw mut HISIDX).cast::<c_int>().wrapping_add(t as usize)
}

/// `&hisnum[t]`. Panics where C would index out of bounds.
fn hisnum_p(t: c_int) -> *mut c_int {
    assert!((t as usize) < HIST_COUNT);
    (&raw mut HISNUM).cast::<c_int>().wrapping_add(t as usize)
}

fn hisidx(t: c_int) -> c_int {
    // SAFETY: `hisidx_p` is in bounds of the static; main thread only.
    unsafe { hisidx_p(t).read() }
}

fn set_hisidx(t: c_int, v: c_int) {
    // SAFETY: as in `hisidx`.
    unsafe { hisidx_p(t).write(v) };
}

fn hisnum(t: c_int) -> c_int {
    // SAFETY: as in `hisidx`.
    unsafe { hisnum_p(t).read() }
}

fn set_hisnum(t: c_int, v: c_int) {
    // SAFETY: as in `hisidx`.
    unsafe { hisnum_p(t).write(v) };
}

fn last_maptick() -> c_int {
    // SAFETY: a plain static; main thread only.
    unsafe { (&raw const LAST_MAPTICK).read() }
}

fn set_last_maptick(v: c_int) {
    // SAFETY: a plain static; main thread only.
    unsafe { (&raw mut LAST_MAPTICK).write(v) };
}

fn maptick_now() -> c_int {
    // SAFETY: a C global; main thread only.
    unsafe { (&raw const maptick).read() }
}

fn got_int_now() -> bool {
    // SAFETY: a C global; main thread only.
    unsafe { (&raw const got_int).read() }
}

/// `&history[t][i]`, computed without a bounds check as in C. Callers only
/// dereference it for `0 <= i < hislen`.
fn entry(t: c_int, i: c_int) -> *mut histentry_T {
    table(t).wrapping_offset(i as isize)
}

/// `entry->hisstr`
///
/// # Safety
/// `e` points to a history entry.
unsafe fn hisstr(e: *const histentry_T) -> *mut c_char {
    // SAFETY: caller contract.
    unsafe { (*e).hisstr }
}

/// `entry->hisnum`
///
/// # Safety
/// `e` points to a history entry.
unsafe fn entry_hisnum(e: *const histentry_T) -> c_int {
    // SAFETY: caller contract.
    unsafe { (*e).hisnum }
}

/// `_(s)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn tr(s: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    unsafe { gettext(s) }
}

/// A C error-message array as a pointer.
macro_rules! cmsg {
    ($e:ident) => {
        (&raw const nvim_sys::$e).cast::<c_char>()
    };
}

/// `strlen(s)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn strlen(s: *const c_char) -> usize {
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(s) }.count_bytes()
}

/// Return the length of the history tables
#[unsafe(no_mangle)]
pub extern "C" fn get_hislen() -> c_int {
    hislen()
}

/// Return a pointer to a specified history table
#[unsafe(no_mangle)]
pub extern "C" fn get_histentry(hist_type: c_int) -> *mut histentry_T {
    table(hist_type)
}

/// Replace a history table.
///
/// # Safety
/// `entry` is NULL or an `xmalloc`ed table of `get_hislen()` entries, which
/// the history owns from now on.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_histentry(hist_type: c_int, entry: *mut histentry_T) {
    set_table(hist_type, entry);
}

/// The address of `hisidx[hist_type]`.
#[unsafe(no_mangle)]
pub extern "C" fn get_hisidx(hist_type: c_int) -> *mut c_int {
    hisidx_p(hist_type)
}

/// The address of `hisnum[hist_type]`.
#[unsafe(no_mangle)]
pub extern "C" fn get_hisnum(hist_type: c_int) -> *mut c_int {
    hisnum_p(hist_type)
}

/// Translate a history character to the associated type number
///
/// (FUNC_ATTR_CONST, FUNC_ATTR_WARN_UNUSED_RESULT)
#[unsafe(no_mangle)]
pub extern "C" fn hist_char2type(c: c_int) -> HistoryTypeT {
    const COLON: c_int = b':' as c_int;
    const EQUAL: c_int = b'=' as c_int;
    const AT: c_int = b'@' as c_int;
    const GT: c_int = b'>' as c_int;
    const SLASH: c_int = b'/' as c_int;
    const QUESTION: c_int = b'?' as c_int;
    match c {
        COLON => HIST_CMD,
        EQUAL => HIST_EXPR,
        AT => HIST_INPUT,
        GT => HIST_DEBUG,
        0 | SLASH | QUESTION => HIST_SEARCH,
        _ => HIST_INVALID,
    }
}

/// Function given to ExpandGeneric() to obtain the possible first
/// arguments of the ":history command.
///
/// # Safety
/// `xp` points to a valid `expand_T`; `idx >= 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_history_arg(xp: *mut expand_T, idx: c_int) -> *mut c_char {
    const SHORT_NAMES: &[u8] = b":=@>?/";
    let short_names_count = SHORT_NAMES.len() as c_int;
    let history_name_count = HISTORY_NAMES.len() as c_int;

    if idx < short_names_count {
        let off = nvim_sys::nvim_expand_offsets::NVIM_EXPAND_XP_BUF_OFFSET as usize;
        // SAFETY: `xp` is a valid expand_T; xp_buf is at `off`.
        let buf = unsafe { xp.cast::<c_char>().add(off) };
        // SAFETY: xp_buf has EXPAND_BUF_LEN (> 2) bytes.
        unsafe { buf.write(SHORT_NAMES[idx as usize] as c_char) };
        // SAFETY: as above.
        unsafe { buf.wrapping_add(1).write(0) };
        return buf;
    }
    if idx < short_names_count + history_name_count {
        return HISTORY_NAMES[(idx - short_names_count) as usize]
            .as_ptr()
            .cast_mut();
    }
    if idx == short_names_count + history_name_count {
        return c"all".as_ptr().cast_mut();
    }
    null_mut()
}

/// Initialize command line history.
/// Also used to re-allocate history tables when size changes.
#[unsafe(no_mangle)]
pub extern "C" fn init_history() {
    // SAFETY: an option variable; main thread only.
    let p_hi_v: OptInt = unsafe { (&raw const p_hi).read() };
    assert!(p_hi_v >= 0 && p_hi_v <= OptInt::from(c_int::MAX));
    let newlen = p_hi_v as c_int;
    let oldlen = hislen();

    if newlen == oldlen {
        // history length didn't change
        return;
    }

    // If history tables size changed, reallocate them.
    // Tables are circular arrays (current position marked by hisidx[type]).
    // On copying them to the new arrays, we take the chance to reorder them.
    for t in 0..HIST_COUNT as c_int {
        let temp: *mut histentry_T = if newlen > 0 {
            // SAFETY: xmalloc never returns NULL (it exits on OOM).
            unsafe { xmalloc(newlen as usize * size_of::<histentry_T>()) }.cast()
        } else {
            null_mut()
        };
        let old = table(t);

        let j = hisidx(t);
        if j >= 0 {
            // old array gets partitioned this way:
            // [0       , i1     ) --> newest entries to be deleted
            // [i1      , i1 + l1) --> newest entries to be copied
            // [i1 + l1 , i2     ) --> oldest entries to be deleted
            // [i2      , i2 + l2) --> oldest entries to be copied
            let l1 = (j + 1).min(newlen); // how many newest to copy
            let l2 = newlen.min(oldlen) - l1; // how many oldest to copy
            let i1 = j + 1 - l1; // copy newest from here
            let i2 = l1.max(oldlen - newlen + l1); // copy oldest from here

            // copy as much entries as they fit to new table, reordering them
            if newlen != 0 {
                // copy oldest entries
                // SAFETY: [i2, i2 + l2) is inside the old table of `oldlen`
                // entries, [0, l2) inside the new one of `newlen`.
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        old.wrapping_add(i2 as usize),
                        temp,
                        l2 as usize,
                    );
                };
                // copy newest entries
                // SAFETY: [i1, i1 + l1) is inside the old table, [l2, l2 + l1)
                // inside the new one (l1 + l2 <= newlen).
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        old.wrapping_add(i1 as usize),
                        temp.wrapping_add(l2 as usize),
                        l1 as usize,
                    );
                };
            }

            // delete entries that don't fit in newlen, if any
            for i in (0..i1).chain(i1 + l1..i2) {
                // SAFETY: `0 <= i < oldlen`: an entry of the old table.
                unsafe { hist_free_entry(old.wrapping_add(i as usize)) };
            }
        }

        // clear remaining space, if any
        let l3 = if j < 0 { 0 } else { newlen.min(oldlen) }; // number of copied entries
        if newlen > 0 {
            // SAFETY: [l3, newlen) is inside the new table.
            unsafe {
                temp.wrapping_add(l3 as usize)
                    .write_bytes(0, (newlen - l3) as usize);
            };
        }

        set_hisidx(t, l3 - 1);
        // SAFETY: the old table is NULL or xmalloc'ed; its entries were moved
        // or freed above.
        unsafe { xfree(old.cast::<c_void>()) };
        set_table(t, temp);
    }
    // SAFETY: a plain static; main thread only.
    unsafe { (&raw mut HISLEN).write(newlen) };
}

/// Free the strings of a history entry and clear it.
///
/// # Safety
/// `hisptr` points to a valid history entry.
unsafe fn hist_free_entry(hisptr: *mut histentry_T) {
    // SAFETY: caller contract.
    let e = unsafe { hisptr.read() };
    // SAFETY: NULL or xmalloc'ed.
    unsafe { xfree(e.hisstr.cast::<c_void>()) };
    // SAFETY: NULL or xmalloc'ed.
    unsafe { xfree(e.additional_data.cast::<c_void>()) };
    // SAFETY: caller contract.
    unsafe { clear_hist_entry(hisptr) };
}

/// `CLEAR_POINTER(hisptr)`
///
/// # Safety
/// `hisptr` points to a writable history entry.
unsafe fn clear_hist_entry(hisptr: *mut histentry_T) {
    // SAFETY: caller contract; all-zero is a valid (empty) entry.
    unsafe { hisptr.write_bytes(0, 1) };
}

/// `*dst = *src` for two entries of a table.
///
/// # Safety
/// Both point to history entries.
unsafe fn copy_entry(dst: *mut histentry_T, src: *const histentry_T) {
    // SAFETY: caller contract.
    let e = unsafe { src.read() };
    // SAFETY: caller contract.
    unsafe { dst.write(e) };
}

/// Check if command line 'str' is already in history.
/// If 'move_to_front' is true, matching entry is moved to end of history.
///
/// # Safety
/// `type_` is a valid history type, `str` is NUL-terminated.
unsafe fn in_history(type_: c_int, str: *const c_char, move_to_front: bool, sep: c_int) -> bool {
    let mut last_i = -1;

    if hisidx(type_) < 0 {
        return false;
    }
    // SAFETY: caller contract.
    let needle = unsafe { CStr::from_ptr(str) };
    let mut i = hisidx(type_);
    loop {
        // SAFETY: 0 <= i < hislen: an entry of the table.
        let e = unsafe { entry(type_, i).read() };
        let p = e.hisstr;
        if p.is_null() {
            return false;
        }

        // For search history, check that the separator character matches as
        // well.
        // SAFETY: a non-NULL hisstr is NUL-terminated.
        let same = needle == unsafe { CStr::from_ptr(p) };
        let sep_ok = || {
            // SAFETY: the separator is stored after the NUL (hisstr[len + 1]).
            sep == c_int::from(unsafe { p.wrapping_add(e.hisstrlen + 1).read() })
        };
        if same && (type_ != HIST_SEARCH || sep_ok()) {
            if !move_to_front {
                return true;
            }
            last_i = i;
            break;
        }
        i -= 1;
        if i < 0 {
            i = hislen() - 1;
        }
        if i == hisidx(type_) {
            break;
        }
    }

    if last_i < 0 {
        return false;
    }

    // SAFETY: `i` is an entry of the table.
    let saved = unsafe { entry(type_, i).read() };
    while i != hisidx(type_) {
        i += 1;
        if i >= hislen() {
            i = 0;
        }
        // SAFETY: both are entries of the table.
        unsafe { copy_entry(entry(type_, last_i), entry(type_, i)) };
        last_i = i;
    }
    // SAFETY: NULL or xmalloc'ed; the entry that held it is overwritten below.
    unsafe { xfree(saved.additional_data.cast::<c_void>()) };
    let n = hisnum(type_).wrapping_add(1);
    set_hisnum(type_, n);
    // SAFETY: no preconditions.
    let timestamp = unsafe { os_time() };
    let e = histentry_T {
        hisnum: n,
        hisstr: saved.hisstr,
        hisstrlen: saved.hisstrlen,
        timestamp,
        additional_data: null_mut(),
    };
    // SAFETY: `i` (== hisidx) is an entry of the table.
    unsafe { entry(type_, i).write(e) };
    true
}

/// Convert history name to its HIST_ equivalent
///
/// Names are taken from the table above. When `name` is empty returns currently
/// active history or HIST_DEFAULT, depending on `return_default` argument.
///
/// @return Any value from HistoryType enum, including HIST_INVALID. May not
///         return HIST_DEFAULT unless return_default is true.
///
/// (FUNC_ATTR_PURE FUNC_ATTR_WARN_UNUSED_RESULT)
///
/// # Safety
/// `name` is NUL-terminated and at least `len` bytes long.
unsafe fn get_histtype(name: *const c_char, len: usize, return_default: bool) -> HistoryTypeT {
    // No argument: use current history.
    if len == 0 {
        return if return_default {
            HIST_DEFAULT
        } else {
            // SAFETY: no preconditions.
            hist_char2type(unsafe { get_cmdline_firstc() })
        };
    }

    for (i, hname) in HISTORY_NAMES.iter().enumerate() {
        // SAFETY: both are NUL-terminated.
        if unsafe { strncasecmp(name, hname.as_ptr(), len as _) } == 0 {
            return i as HistoryTypeT;
        }
    }

    // SAFETY: len >= 1.
    let c0 = unsafe { *name };
    // vim_strchr(":=@>?/", (uint8_t)name[0]) != NULL && len == 1
    if c0 != 0 && b":=@>?/".contains(&(c0 as u8)) && len == 1 {
        return hist_char2type(c_int::from(c0));
    }

    HIST_INVALID
}

/// `get_histtype(s, strlen(s), false)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn histtype_of(s: *const c_char) -> HistoryTypeT {
    // SAFETY: caller contract.
    let n = unsafe { strlen(s) };
    // SAFETY: `s` is NUL-terminated, `n` long.
    unsafe { get_histtype(s, n, false) }
}

/// Add the given string to the given history.  If the string is already in the
/// history then it is moved to the front.
///
/// @param histype  may be one of the HIST_ values.
/// @param in_map   consider maptick when inside a mapping
/// @param sep      separator character used (search hist)
///
/// # Safety
/// `new_entry` is NUL-terminated, `new_entrylen` long.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn add_to_history(
    histype: c_int,
    new_entry: *const c_char,
    new_entrylen: usize,
    in_map: bool,
    sep: c_int,
) {
    if hislen() == 0 || histype == HIST_INVALID {
        // no history
        return;
    }
    assert!(histype != HIST_DEFAULT);

    // SAFETY: a C global; main thread only.
    let cmdmod_p = &raw const cmdmod;
    // SAFETY: a C global; main thread only.
    let flags = unsafe { (*cmdmod_p).cmod_flags };
    if (flags & CMOD_KEEPPATTERNS) != 0 && histype == HIST_SEARCH {
        return;
    }

    // Searches inside the same mapping overwrite each other, so that only
    // the last line is kept.  Be careful not to remove a line that was moved
    // down, only lines that were added.
    if histype == HIST_SEARCH && in_map {
        if maptick_now() == last_maptick() && hisidx(HIST_SEARCH) >= 0 {
            // Current line is from the same mapping, remove it
            // SAFETY: hisidx is an entry of the table.
            unsafe { hist_free_entry(entry(HIST_SEARCH, hisidx(HIST_SEARCH))) };
            set_hisnum(histype, hisnum(histype).wrapping_sub(1));
            let mut idx = hisidx(HIST_SEARCH) - 1;
            if idx < 0 {
                idx = hislen() - 1;
            }
            set_hisidx(HIST_SEARCH, idx);
        }
        set_last_maptick(-1);
    }

    // SAFETY: `histype` is valid; `new_entry` is NUL-terminated.
    if unsafe { in_history(histype, new_entry, true, sep) } {
        return;
    }

    let mut idx = hisidx(histype) + 1;
    if idx == hislen() {
        idx = 0;
    }
    set_hisidx(histype, idx);
    let hisptr = entry(histype, idx);
    // SAFETY: `idx` is an entry of the table.
    unsafe { hist_free_entry(hisptr) };

    // Store the separator after the NUL of the string.
    // SAFETY: `new_entry` is NUL-terminated; xstrnsave stops at the NUL,
    // zero-pads and allocates new_entrylen + 3 bytes.
    let s = unsafe { xstrnsave(new_entry, new_entrylen + 2) };
    // SAFETY: no preconditions.
    let timestamp = unsafe { os_time() };
    // SAFETY: `s` has new_entrylen + 3 bytes.
    unsafe { s.wrapping_add(new_entrylen + 1).write(sep as c_char) };
    let n = hisnum(histype).wrapping_add(1);
    set_hisnum(histype, n);
    let e = histentry_T {
        hisnum: n,
        hisstr: s,
        hisstrlen: new_entrylen,
        timestamp,
        additional_data: null_mut(),
    };
    // SAFETY: `hisptr` is an entry of the table (cleared above).
    unsafe { hisptr.write(e) };
    if histype == HIST_SEARCH && in_map {
        set_last_maptick(maptick_now());
    }
}

/// Get identifier of newest history entry.
///
/// @param histype  may be one of the HIST_ values.
fn get_history_idx(histype: c_int) -> c_int {
    if hislen() == 0 || histype < 0 || histype >= HIST_COUNT as c_int || hisidx(histype) < 0 {
        return -1;
    }

    // SAFETY: hisidx is an entry of the table.
    unsafe { entry_hisnum(entry(histype, hisidx(histype))) }
}

/// Calculate history index from a number:
///
/// @param num      > 0: seen as identifying number of a history entry
///                 < 0: relative position in history wrt newest entry
/// @param histype  may be one of the HIST_ values.
fn calc_hist_idx(histype: c_int, num: c_int) -> c_int {
    if hislen() == 0 || histype < 0 || histype >= HIST_COUNT as c_int {
        return -1;
    }
    let mut i = hisidx(histype);
    if i < 0 || num == 0 {
        return -1;
    }

    let len = hislen();
    if num > 0 {
        let mut wrapped = false;
        // SAFETY: 0 <= i < hislen: an entry of the table.
        while unsafe { entry_hisnum(entry(histype, i)) } > num {
            i -= 1;
            if i < 0 {
                if wrapped {
                    break;
                }
                i += len;
                wrapped = true;
            }
        }
        if i >= 0 {
            // SAFETY: 0 <= i < hislen: an entry of the table.
            let e = unsafe { entry(histype, i).read() };
            if e.hisnum == num && !e.hisstr.is_null() {
                return i;
            }
        }
    } else if num >= -len {
        // `-num <= hislen`, written without negating INT_MIN.
        i += num + 1;
        if i < 0 {
            i += len;
        }
        // SAFETY: 0 <= i < hislen: an entry of the table.
        if !unsafe { hisstr(entry(histype, i)) }.is_null() {
            return i;
        }
    }
    -1
}

/// Clear all entries in a history
///
/// @param[in]  histype  One of the HIST_ values.
///
/// @return OK if there was something to clean and histype was one of HIST_
///         values, FAIL otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn clr_history(histype: c_int) -> c_int {
    if hislen() != 0 && histype >= 0 && histype < HIST_COUNT as c_int {
        for i in 0..hislen() {
            // SAFETY: an entry of the table.
            unsafe { hist_free_entry(entry(histype, i)) };
        }
        set_hisidx(histype, -1); // mark history as cleared
        set_hisnum(histype, 0); // reset identifier counter
        return OK as c_int;
    }
    FAIL as c_int
}

/// Remove all entries matching {str} from a history.
///
/// @param histype  may be one of the HIST_ values.
///
/// # Safety
/// `str` is NUL-terminated.
unsafe fn del_history_entry(histype: c_int, str: *mut c_char) -> bool {
    if hislen() == 0
        || histype < 0
        || histype >= HIST_COUNT as c_int
        // SAFETY: caller contract.
        || unsafe { *str } == 0
        || hisidx(histype) < 0
    {
        return false;
    }

    let idx = hisidx(histype);
    // SAFETY: all-zero is a valid regmatch_T (C leaves the rest uninitialized).
    let mut regmatch: regmatch_T = unsafe { core::mem::zeroed() };
    // SAFETY: `str` is NUL-terminated.
    regmatch.regprog = unsafe { vim_regcomp(str, (RE_MAGIC + RE_STRING) as c_int) };
    if regmatch.regprog.is_null() {
        return false;
    }

    regmatch.rm_ic = false; // always match case

    let len = hislen();
    let mut found = false;
    let mut i = idx;
    let mut last = idx;
    loop {
        let hisptr = entry(histype, i);
        // SAFETY: 0 <= i < hislen: an entry of the table.
        let s = unsafe { hisstr(hisptr) };
        if s.is_null() {
            break;
        }
        // SAFETY: `regmatch` holds a compiled program; `s` is NUL-terminated.
        if unsafe { vim_regexec(&mut regmatch, s, 0) } {
            found = true;
            // SAFETY: an entry of the table.
            unsafe { hist_free_entry(hisptr) };
        } else {
            if i != last {
                // SAFETY: both are entries of the table.
                unsafe { copy_entry(entry(histype, last), hisptr) };
                // SAFETY: an entry of the table.
                unsafe { clear_hist_entry(hisptr) };
            }
            last -= 1;
            if last < 0 {
                last += len;
            }
        }
        i -= 1;
        if i < 0 {
            i += len;
        }
        if i == idx {
            break;
        }
    }

    // SAFETY: `idx` is an entry of the table.
    if unsafe { hisstr(entry(histype, idx)) }.is_null() {
        set_hisidx(histype, -1);
    }

    // SAFETY: the program from vim_regcomp (possibly replaced by vim_regexec).
    unsafe { vim_regfree(regmatch.regprog) };
    found
}

/// Remove an indexed entry from a history.
///
/// @param histype  may be one of the HIST_ values.
fn del_history_idx(histype: c_int, idx: c_int) -> bool {
    let mut i = calc_hist_idx(histype, idx);
    if i < 0 {
        return false;
    }
    let idx = hisidx(histype);
    // SAFETY: `i` is an entry of the table.
    unsafe { hist_free_entry(entry(histype, i)) };

    // When deleting the last added search string in a mapping, reset
    // last_maptick, so that the last added search string isn't deleted again.
    if histype == HIST_SEARCH && maptick_now() == last_maptick() && i == idx {
        set_last_maptick(-1);
    }

    let len = hislen();
    while i != idx {
        let j = (i + 1) % len;
        // SAFETY: both are entries of the table.
        unsafe { copy_entry(entry(histype, i), entry(histype, j)) };
        i = j;
    }
    // SAFETY: `idx` is an entry of the table.
    unsafe { clear_hist_entry(entry(histype, idx)) };
    i -= 1;
    if i < 0 {
        i += len;
    }
    set_hisidx(histype, i);
    true
}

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

/// `rettv->vval.v_number = n`
///
/// # Safety
/// `rettv` is writable.
unsafe fn set_number(rettv: *mut typval_T, n: i64) {
    // SAFETY: caller contract.
    let vval = unsafe { &mut (*rettv).vval };
    vval.v_number = n;
}

/// `rettv->vval.v_string = s`
///
/// # Safety
/// `rettv` is writable.
unsafe fn set_string(rettv: *mut typval_T, s: *mut c_char) {
    // SAFETY: caller contract.
    let vval = unsafe { &mut (*rettv).vval };
    vval.v_string = s;
}

/// "histadd()" function
///
/// # Safety
/// Called by the evaluator: `argvars` holds the arguments (ended by
/// VAR_UNKNOWN), `rettv` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_histadd(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { set_number(rettv, 0) };
    // SAFETY: no preconditions.
    if unsafe { check_secure() } {
        return;
    }
    // SAFETY: argvars[0] exists (histadd takes 2 arguments).
    let s = unsafe { tv_get_string_chk(arg(argvars, 0)) }; // NULL on type error
    let histype = if s.is_null() {
        HIST_INVALID
    } else {
        // SAFETY: a non-NULL result is NUL-terminated.
        unsafe { histtype_of(s) }
    };
    if histype == HIST_INVALID {
        return;
    }

    let mut buf = [0 as c_char; NUMBUFLEN];
    // SAFETY: argvars[1] exists; `buf` has NUMBUFLEN bytes.
    let s = unsafe { tv_get_string_buf(arg(argvars, 1), buf.as_mut_ptr()) };
    // SAFETY: the result is NUL-terminated.
    if unsafe { *s } == 0 {
        return;
    }

    init_history();
    // SAFETY: `s` is NUL-terminated.
    let n = unsafe { strlen(s) };
    // SAFETY: `s` is NUL-terminated, `n` long.
    unsafe { add_to_history(histype, s, n, false, 0) };
    // SAFETY: caller contract.
    unsafe { set_number(rettv, 1) };
}

/// "histdel()" function
///
/// # Safety
/// As for `f_histadd`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_histdel(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string_chk(arg(argvars, 0)) }; // NULL on type error
    let n: c_int = if s.is_null() {
        0
    // SAFETY: argvars[1] exists (VAR_UNKNOWN when not given).
    } else if unsafe { arg_type(argvars, 1) } == VarType::VAR_UNKNOWN {
        // only one argument: clear entire history
        // SAFETY: `s` is NUL-terminated.
        clr_history(unsafe { histtype_of(s) })
    // SAFETY: as above.
    } else if unsafe { arg_type(argvars, 1) } == VarType::VAR_NUMBER {
        // index given: remove that entry
        // SAFETY: `s` is NUL-terminated.
        let t = unsafe { histtype_of(s) };
        // SAFETY: argvars[1] is a valid typval.
        let num = unsafe { tv_get_number(arg(argvars, 1)) } as c_int;
        c_int::from(del_history_idx(t, num))
    } else {
        // string given: remove all matching entries
        let mut buf = [0 as c_char; NUMBUFLEN];
        // SAFETY: `s` is NUL-terminated.
        let t = unsafe { histtype_of(s) };
        // SAFETY: argvars[1] is a valid typval; `buf` has NUMBUFLEN bytes.
        let pat = unsafe { tv_get_string_buf(arg(argvars, 1), buf.as_mut_ptr()) };
        // SAFETY: `pat` is NUL-terminated.
        c_int::from(unsafe { del_history_entry(t, pat.cast_mut()) })
    };
    // SAFETY: caller contract.
    unsafe { set_number(rettv, n.into()) };
}

/// "histget()" function
///
/// # Safety
/// As for `f_histadd`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_histget(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let s = unsafe { tv_get_string_chk(arg(argvars, 0)) }; // NULL on type error
    if s.is_null() {
        // SAFETY: caller contract.
        unsafe { set_string(rettv, null_mut()) };
    } else {
        // SAFETY: `s` is NUL-terminated.
        let type_ = unsafe { histtype_of(s) };
        // SAFETY: argvars[1] exists (VAR_UNKNOWN when not given).
        let idx = if unsafe { arg_type(argvars, 1) } == VarType::VAR_UNKNOWN {
            get_history_idx(type_)
        } else {
            // SAFETY: argvars[1] is a valid typval. -1 on type error.
            unsafe { tv_get_number_chk(arg(argvars, 1), null_mut()) as c_int }
        };
        let idx = calc_hist_idx(type_, idx);
        let v = if idx < 0 {
            // SAFETY: a NUL-terminated literal.
            unsafe { xstrnsave(c"".as_ptr(), 0) }
        } else {
            // SAFETY: `idx` is an entry of the table, with a non-NULL hisstr.
            let e = unsafe { entry(type_, idx).read() };
            // SAFETY: hisstr holds hisstrlen bytes before its NUL.
            unsafe { xstrnsave(e.hisstr, e.hisstrlen) }
        };
        // SAFETY: caller contract.
        unsafe { set_string(rettv, v) };
    }
    // SAFETY: caller contract.
    unsafe { (*rettv).v_type = VarType::VAR_STRING };
}

/// "histnr()" function
///
/// # Safety
/// As for `f_histadd`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_histnr(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: argvars[0] exists.
    let histname = unsafe { tv_get_string_chk(arg(argvars, 0)) };
    let i = if histname.is_null() {
        HIST_INVALID
    } else {
        // SAFETY: `histname` is NUL-terminated.
        unsafe { histtype_of(histname) }
    };
    let v = if i != HIST_INVALID {
        get_history_idx(i)
    } else {
        HIST_INVALID
    };
    // SAFETY: caller contract.
    unsafe { set_number(rettv, v.into()) };
}

/// `*p` as a byte.
///
/// # Safety
/// `p` is readable.
unsafe fn byte_at(p: *const c_char) -> u8 {
    // SAFETY: caller contract.
    unsafe { *p as u8 }
}

/// `snprintf(IObuff, IOSIZE, "%s", bytes)` for short `bytes`; returns the length.
fn iobuff_put(bytes: &[u8]) -> usize {
    assert!(bytes.len() < IOSIZE as usize);
    let iobuff = (&raw mut IObuff).cast::<u8>();
    // SAFETY: IObuff has IOSIZE bytes, more than `bytes` plus a NUL; main thread only.
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), iobuff, bytes.len()) };
    // SAFETY: as above.
    unsafe { iobuff.wrapping_add(bytes.len()).write(0) };
    bytes.len()
}

/// `hist[(hislen + n + idx + 1) % hislen].hisnum` for `-hislen <= n < 0`.
fn relative_hisnum(t: c_int, n: c_int, idx: c_int) -> c_int {
    let len = hislen();
    if n < -len {
        // `-n > hislen`, written without negating INT_MIN.
        return 0;
    }
    // SAFETY: the index is in [0, hislen): an entry of the table.
    unsafe { entry_hisnum(entry(t, (len + n + idx + 1) % len)) }
}

/// :history command - print a history
///
/// # Safety
/// `eap` is a valid `exarg_T` whose `arg` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ex_history(eap: *mut exarg_T) {
    let mut histype1: c_int = HIST_CMD;
    let mut histype2: c_int = HIST_CMD;
    let mut hisidx1: c_int = 1;
    let mut hisidx2: c_int = -1;
    let off = nvim_sys::nvim_exarg_offsets::NVIM_EXARG_ARG_OFFSET as usize;
    // SAFETY: `eap` is valid; `arg` is the `char *` at `off`.
    let arg: *mut c_char = unsafe { eap.wrapping_byte_add(off).cast::<*mut c_char>().read() };

    // SAFETY: a NUL-terminated literal.
    unsafe { msg_ext_set_kind(c"list_cmd".as_ptr()) };
    if hislen() == 0 {
        // SAFETY: a NUL-terminated literal.
        let m = unsafe { tr(c"'history' option is zero".as_ptr()) };
        // SAFETY: `m` is NUL-terminated.
        unsafe { msg(m, 0) };
        return;
    }

    let mut end: *mut c_char;
    // SAFETY: `arg` is NUL-terminated.
    let a0 = unsafe { byte_at(arg) };
    if !(a0.is_ascii_digit() || a0 == b'-' || a0 == b',') {
        end = arg;
        loop {
            // SAFETY: `end` is at or before the NUL of `arg`.
            let c = unsafe { byte_at(end) };
            if !(c.is_ascii_alphabetic() || (c != 0 && b":=@>/?".contains(&c))) {
                break;
            }
            end = end.wrapping_add(1);
        }
        // SAFETY: `end` is inside `arg`, at or after it.
        let n = unsafe { end.offset_from(arg) } as usize;
        // SAFETY: `arg` is NUL-terminated and at least `n` bytes long.
        histype1 = unsafe { get_histtype(arg, n, false) };
        if histype1 == HIST_INVALID {
            // SAFETY: both NUL-terminated.
            if unsafe { strncasecmp(arg, c"all".as_ptr(), n as _) } == 0 {
                histype1 = 0;
                histype2 = HIST_COUNT as c_int - 1;
            } else {
                // SAFETY: a C error message.
                let m = unsafe { tr(cmsg!(e_trailing_arg)) };
                // SAFETY: the format takes one string; `arg` is NUL-terminated.
                unsafe { semsg(m, arg) };
                return;
            }
        } else {
            histype2 = histype1;
        }
    } else {
        end = arg;
    }
    // SAFETY: `end` points into `arg`; the outputs are valid ints.
    let ok = unsafe { get_list_range(&mut end, &mut hisidx1, &mut hisidx2) } != 0;
    // SAFETY: `end` points into `arg`, at or before its NUL.
    let at_end = unsafe { byte_at(end) };
    if !ok || at_end != 0 {
        if at_end != 0 {
            // SAFETY: a C error message.
            let m = unsafe { tr(cmsg!(e_trailing_arg)) };
            // SAFETY: the format takes one string; `end` is NUL-terminated.
            unsafe { semsg(m, end) };
        } else {
            // SAFETY: a C error message.
            let m = unsafe { tr(cmsg!(e_val_too_large)) };
            // SAFETY: as above, with `arg`.
            unsafe { semsg(m, arg) };
        }
        return;
    }

    let iobuff = (&raw mut IObuff).cast::<c_char>();
    let iosize = IOSIZE as usize;
    let len = hislen();
    while !got_int_now() && histype1 <= histype2 {
        assert!((histype1 as usize) < HISTORY_NAMES.len());
        // vim_snprintf(IObuff, IOSIZE, "\n      #  %s history", history_names[histype1])
        let mut title = b"\n      #  ".to_vec();
        title.extend_from_slice(HISTORY_NAMES[histype1 as usize].to_bytes());
        title.extend_from_slice(b" history");
        iobuff_put(&title);
        // SAFETY: IObuff is NUL-terminated.
        unsafe { msg_puts_title(iobuff) };
        let idx = hisidx(histype1);
        let mut j = hisidx1;
        let mut k = hisidx2;
        if j < 0 {
            j = relative_hisnum(histype1, j, idx);
        }
        if k < 0 {
            k = relative_hisnum(histype1, k, idx);
        }
        if idx >= 0 && j <= k {
            let mut i = idx + 1;
            while !got_int_now() {
                if i == len {
                    i = 0;
                }
                // SAFETY: 0 <= i < hislen: an entry of the table.
                let e = unsafe { entry(histype1, i).read() };
                let (s, num) = (e.hisstr, e.hisnum);
                // SAFETY: a non-NULL hisstr is NUL-terminated.
                if !s.is_null() && num >= j && num <= k && !unsafe { message_filtered(s) } {
                    // SAFETY: no preconditions.
                    unsafe { msg_putchar(c_int::from(b'\n')) };
                    // snprintf(IObuff, IOSIZE, "%c%6d  ", i == idx ? '>' : ' ', hisnum)
                    let head = format!("{}{num:6}  ", if i == idx { '>' } else { ' ' });
                    let hl = iobuff_put(head.as_bytes());
                    // SAFETY: a C global; main thread only.
                    let columns = unsafe { (&raw const Columns).read() };
                    let dst = iobuff.wrapping_add(hl);
                    // SAFETY: `s` is NUL-terminated.
                    if unsafe { mb_string2cells(s) } > columns - 10 {
                        // SAFETY: `dst` has IOSIZE - hl bytes.
                        unsafe { trunc_string(s, dst, columns - 10, (iosize - hl) as c_int) };
                    } else {
                        // SAFETY: as above.
                        unsafe { xstrlcpy(dst, s, iosize - hl) };
                    }
                    // SAFETY: IObuff is NUL-terminated.
                    unsafe { msg_outtrans(iobuff, 0, false) };
                }
                if i == idx {
                    break;
                }
                i += 1;
            }
        }
        histype1 += 1;
    }
}

/// Iterate over history items
///
/// @warning No history-editing functions must be run while iteration is in
///          progress.
///
/// @param[in]   iter          Pointer to the last history entry.
/// @param[in]   history_type  Type of the history (HIST_*). Ignored if iter
///                            parameter is not NULL.
/// @param[in]   zero          If true then zero (but not free) returned items.
///
///                            @warning When using this parameter user is
///                                     responsible for calling clr_history()
///                                     itself after iteration is over. If
///                                     clr_history() is not called behaviour is
///                                     undefined. No functions that work with
///                                     history must be called during iteration
///                                     in this case.
/// @param[out]  hist          Next history entry.
///
/// @return Pointer used in next iteration or NULL to indicate that iteration
///         was finished.
///
/// (FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_ARG(4))
///
/// # Safety
/// `hist` is writable; `iter` is NULL or a value returned by the previous
/// call for the same history type.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hist_iter(
    iter: *const c_void,
    history_type: u8,
    zero: bool,
    hist: *mut histentry_T,
) -> *const c_void {
    debug_assert!(!hist.is_null());
    // SAFETY: caller contract; all-zero is `(histentry_T) { .hisstr = NULL }`.
    unsafe { hist.write_bytes(0, 1) };
    let t = c_int::from(history_type);
    if hisidx(t) == -1 {
        return core::ptr::null();
    }
    let hstart = entry(t, 0);
    let hlast = entry(t, hisidx(t));
    let hend = entry(t, hislen() - 1);
    let hiter: *mut histentry_T = if iter.is_null() {
        let mut hfirst = hlast;
        loop {
            hfirst = hfirst.wrapping_add(1);
            if hfirst > hend {
                hfirst = hstart;
            }
            // SAFETY: `hfirst` is in [hstart, hend]: an entry of the table.
            if !unsafe { hisstr(hfirst) }.is_null() || hfirst == hlast {
                break;
            }
        }
        hfirst
    } else {
        iter.cast_mut().cast()
    };
    if hiter.is_null() {
        return core::ptr::null();
    }
    // SAFETY: `hiter` is an entry of the table; `hist` is writable.
    unsafe { copy_entry(hist, hiter) };
    if zero {
        // SAFETY: `hiter` is an entry of the table.
        unsafe { clear_hist_entry(hiter) };
    }
    if hiter == hlast {
        return core::ptr::null();
    }
    let next = hiter.wrapping_add(1);
    (if next > hend { hstart } else { next })
        .cast_const()
        .cast()
}

/// Get array of history items
///
/// @param[in]   history_type  Type of the history to get array for.
/// @param[out]  new_hisidx    Location where last index in the new array should
///                            be saved.
/// @param[out]  new_hisnum    Location where last history number in the new
///                            history should be saved.
///
/// @return Pointer to the array or NULL.
///
/// (FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_ALL)
///
/// # Safety
/// `new_hisidx` and `new_hisnum` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hist_get_array(
    history_type: u8,
    new_hisidx: *mut *mut c_int,
    new_hisnum: *mut *mut c_int,
) -> *mut histentry_T {
    debug_assert!(!new_hisidx.is_null() && !new_hisnum.is_null());
    init_history();
    let t = c_int::from(history_type);
    // SAFETY: caller contract.
    unsafe { new_hisidx.write(hisidx_p(t)) };
    // SAFETY: caller contract.
    unsafe { new_hisnum.write(hisnum_p(t)) };
    table(t)
}
