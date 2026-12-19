//! Rust port of `src/nvim/fuzzy.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/fuzzy.rs.h (cbindgen).
//!
//! Fuzzy matching: `matchfuzzy()`/`matchfuzzypos()`, and the matcher used by
//! completion, `:buffer` and quickfix. The scoring is the fzy algorithm
//! (<https://github.com/jhawthorn/fzy>, MIT, Copyright (c) 2014 John Hawthorn),
//! extended by Vim for multibyte characters.
//!
//! Scores are `f64` with the same constants and the same operation order as
//! C, so they are bit for bit equal (no FMA on either side). Sorting stays
//! with libc `qsort` and `extern "C"` comparators (plan Q9), so ties come out
//! in the same order. The C `assert()`s are `assert!` (plan Q6).
//!
//! `list_T`, `dict_T`, `dictitem_T` and `buf_T` stay opaque to Rust; the
//! fields used here are reached through their C offsets (nvim-sys wrapper.h).

use core::ffi::{CStr, c_char, c_int, c_void};
use core::mem::MaybeUninit;
use core::ptr;
use nvim_sys::{
    Callback,
    CallbackType::kCallbackNone,
    Direction::FORWARD,
    EvalFuncData, FAIL,
    ListLenSpecials::{kListLenMayKnow, kListLenUnknown},
    VarLockStatus, VarType, buf_T, callback_call, callback_free, colnr_T, ctrl_x_mode_whole_line,
    curbuf, dict_T, dictitem_T, e_invarg2, e_invargNval, e_invargval, e_listarg, find_line_end,
    find_word_end, find_word_start, fuzmatch_str_T, ga_clear, ga_grow, ga_init, garray_T, gettext,
    linenr_T, list_T, listitem_T, mb_charlen, mb_islower, mb_isupper, mb_tolower, mb_toupper,
    ml_get_buf, ml_get_buf_len, nvim_dict_offsets, nvim_field_offsets, nvim_fuzzy_consts,
    nvim_list_offsets, p_ws, pos_T, qsort, semsg, skipwhite, strncmp,
    tv_check_for_nonnull_dict_arg, tv_clear, tv_dict_find, tv_dict_get_callback,
    tv_dict_get_string, tv_dict_has_key, tv_dict_unref, tv_get_number_chk, tv_get_string,
    tv_list_alloc, tv_list_alloc_ret, tv_list_append_list, tv_list_append_number,
    tv_list_append_tv, tv_list_find, typval_T, utf_ptr2char, utfc_ptr2len, vim_iswordc,
    vim_iswordp, xcalloc, xfree, xmalloc, xstrdup,
};

type ScoreT = f64;

const SCORE_MAX: ScoreT = f64::INFINITY;
const SCORE_MIN: ScoreT = f64::NEG_INFINITY;
const SCORE_SCALE: ScoreT = 1000.0;

/// FUZZY_MATCH_MAX_LEN (fuzzy.h): max characters that can be matched
const FUZZY_MATCH_MAX_LEN: c_int = nvim_fuzzy_consts::NVIM_FUZZY_MATCH_MAX_LEN;
/// FUZZY_SCORE_NONE (fuzzy.h): invalid fuzzy score
const FUZZY_SCORE_NONE: c_int = nvim_fuzzy_consts::NVIM_FUZZY_SCORE_NONE;
const MATCH_MAX_LEN: usize = FUZZY_MATCH_MAX_LEN as usize;

const SCORE_GAP_LEADING: ScoreT = -0.005;
const SCORE_GAP_TRAILING: ScoreT = -0.005;
const SCORE_GAP_INNER: ScoreT = -0.01;
const SCORE_MATCH_CONSECUTIVE: ScoreT = 1.0;
const SCORE_MATCH_SLASH: ScoreT = 0.9;
const SCORE_MATCH_WORD: ScoreT = 0.8;
const SCORE_MATCH_CAPITAL: ScoreT = 0.7;
const SCORE_MATCH_DOT: ScoreT = 0.6;

const NUL: c_char = 0;

/// `fuzzyItem_T`: one matching list item. Only Rust and the qsort comparator
/// below look at it.
#[repr(C)]
struct FuzzyItem {
    /// used for stable sort
    idx: c_int,
    item: *mut listitem_T,
    score: c_int,
    lmatchpos: *mut list_T,
    pat: *mut c_char,
    itemstr: *mut c_char,
    itemstr_allocated: bool,
    startpos: c_int,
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
macro_rules! msg {
    ($e:ident) => {
        (&raw const $e).cast::<c_char>()
    };
}

/// ascii_iswhite (ascii_defs.h)
fn ascii_iswhite(c: c_int) -> bool {
    c == c_int::from(b' ') || c == c_int::from(b'\t')
}

/// ASCII_ISALNUM (macros_defs.h), with its `(unsigned)` casts.
fn ascii_isalnum(c: c_int) -> bool {
    let u = c as u32;
    (u32::from(b'A')..=u32::from(b'Z')).contains(&u)
        || (u32::from(b'a')..=u32::from(b'z')).contains(&u)
        || (c_int::from(b'0')..=c_int::from(b'9')).contains(&c)
}

/// `MAX()` (macros_defs.h): `a > b ? a : b`.
fn max_score(a: ScoreT, b: ScoreT) -> ScoreT {
    if a > b { a } else { b }
}

/// `idx1 == idx2 ? 0 : idx1 > idx2 ? 1 : -1`
fn cmp_idx(idx1: c_int, idx2: c_int) -> c_int {
    if idx1 == idx2 {
        0
    } else if idx1 > idx2 {
        1
    } else {
        -1
    }
}

/// MB_PTR_ADV (mbyte.h): the pointer advanced by one character.
///
/// # Safety
/// `p` points into a NUL-terminated string.
unsafe fn mb_ptr_adv(p: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    let len = unsafe { utfc_ptr2len(p) };
    p.wrapping_add(len as usize)
}

/// `*p`
///
/// # Safety
/// `p` points to a readable byte.
unsafe fn at(p: *const c_char) -> c_char {
    // SAFETY: caller contract.
    unsafe { p.read() }
}

/// A field of an opaque C struct, by its offset.
fn field<T>(base: *const c_void, off: u32) -> *mut T {
    base.cast::<u8>()
        .wrapping_add(off as usize)
        .cast_mut()
        .cast::<T>()
}

/// tv_list_len (eval/typval.h)
///
/// # Safety
/// `l` is NULL or a valid list.
unsafe fn tv_list_len(l: *const list_T) -> c_int {
    if l.is_null() {
        return 0;
    }
    let len = field::<c_int>(l.cast(), nvim_list_offsets::NVIM_LIST_LV_LEN_OFFSET);
    // SAFETY: caller contract; lv_len is an int at this offset.
    unsafe { len.read() }
}

/// tv_list_locked (eval/typval.h)
///
/// # Safety
/// `l` is NULL or a valid list.
unsafe fn tv_list_locked(l: *const list_T) -> VarLockStatus::Type {
    if l.is_null() {
        return VarLockStatus::VAR_FIXED;
    }
    let lock = field::<VarLockStatus::Type>(l.cast(), nvim_list_offsets::NVIM_LIST_LV_LOCK_OFFSET);
    // SAFETY: caller contract; lv_lock is a VarLockStatus at this offset.
    unsafe { lock.read() }
}

/// tv_list_set_lock (eval/typval.h)
///
/// # Safety
/// `l` is NULL or a valid list.
unsafe fn tv_list_set_lock(l: *mut list_T, lock: VarLockStatus::Type) {
    if l.is_null() {
        assert!(lock == VarLockStatus::VAR_FIXED);
        return;
    }
    let p = field::<VarLockStatus::Type>(l.cast(), nvim_list_offsets::NVIM_LIST_LV_LOCK_OFFSET);
    // SAFETY: caller contract; lv_lock is a VarLockStatus at this offset.
    unsafe { p.write(lock) };
}

/// `l->lv_first`
///
/// # Safety
/// `l` is a valid list.
unsafe fn tv_list_first(l: *const list_T) -> *mut listitem_T {
    let p = field::<*mut listitem_T>(l.cast(), nvim_list_offsets::NVIM_LIST_LV_FIRST_OFFSET);
    // SAFETY: caller contract; lv_first is a pointer at this offset.
    unsafe { p.read() }
}

/// TV_LIST_ITEM_TV(li)
fn list_item_tv(li: *const listitem_T) -> *mut typval_T {
    // SAFETY: only the address of a field is computed (`li` is an item).
    unsafe { (&raw const (*li).li_tv).cast_mut() }
}

/// `TV_LIST_ITEM_TV(li)->vval.v_list`
///
/// # Safety
/// `li` is a valid list item.
unsafe fn list_item_list(li: *const listitem_T) -> *mut list_T {
    // SAFETY: caller contract.
    let tv = unsafe { &(*li).li_tv };
    // SAFETY: every union member is a plain C value; the item holds a list.
    unsafe { tv.vval.v_list }
}

/// `&di->di_tv`
fn dictitem_tv(di: *const dictitem_T) -> *mut typval_T {
    field::<typval_T>(di.cast(), nvim_dict_offsets::NVIM_DICTITEM_DI_TV_OFFSET)
}

/// `buf->b_ml.ml_line_count`
///
/// # Safety
/// `buf` is a valid buffer.
unsafe fn ml_line_count(buf: *const buf_T) -> linenr_T {
    let p = field::<linenr_T>(
        buf.cast(),
        nvim_field_offsets::NVIM_BUF_B_ML_LINE_COUNT_OFFSET,
    );
    // SAFETY: caller contract; ml_line_count is a linenr_T at this offset.
    unsafe { p.read() }
}

/// equalpos (mark_defs.h)
fn equalpos(a: pos_T, b: pos_T) -> bool {
    a.lnum == b.lnum && a.col == b.col && a.coladd == b.coladd
}

/// CALLBACK_NONE
fn callback_none() -> Callback {
    // SAFETY: Callback is plain C data (a union of pointers and an integer
    // tag); all zeroes is `{ .type = kCallbackNone }`.
    let mut cb: Callback = unsafe { core::mem::zeroed() };
    cb.type_ = kCallbackNone;
    cb
}

/// A typval_T with `v_type = VAR_UNKNOWN`.
fn tv_unknown() -> typval_T {
    // SAFETY: typval_T is plain C data; all zeroes is VAR_UNKNOWN, unlocked.
    let mut tv: typval_T = unsafe { core::mem::zeroed() };
    tv.v_type = VarType::VAR_UNKNOWN;
    tv
}

/// fuzzy_match()
///
/// Returns true if `pat_arg` matches `str`. Also returns the match score in
/// `out_score` and the matching character positions in `matches`.
///
/// # Safety
/// `str` and `pat_arg` are NUL-terminated strings, `out_score` is writable and
/// `matches` has room for `max_matches` items (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fuzzy_match(
    str: *mut c_char,
    pat_arg: *const c_char,
    matchseq: bool,
    out_score: *mut c_int,
    matches: *mut u32,
    max_matches: c_int,
) -> bool {
    debug_assert!(!str.is_null() && !pat_arg.is_null());
    debug_assert!(!out_score.is_null() && !matches.is_null());
    let mut complete = false;
    let mut num_matches: c_int = 0;

    // SAFETY: caller contract.
    unsafe { out_score.write(0) };

    // SAFETY: `pat_arg` is NUL-terminated.
    let save_pat = unsafe { xstrdup(pat_arg) };
    let mut pat = save_pat;
    let mut p = pat;

    // Try matching each word in "pat_arg" in "str"
    loop {
        if matchseq {
            complete = true;
        } else {
            // Extract one word from the pattern (separated by space)
            // SAFETY: `p` points into the copy of the pattern.
            p = unsafe { skipwhite(p) };
            // SAFETY: as above.
            if unsafe { at(p) } == NUL {
                break;
            }
            pat = p;
            // SAFETY: as above, for each read and step.
            while unsafe { at(p) } != NUL && !ascii_iswhite(unsafe { utf_ptr2char(p) }) {
                // SAFETY: as above.
                p = unsafe { mb_ptr_adv(p) }.cast_mut();
            }
            // SAFETY: as above.
            if unsafe { at(p) } == NUL {
                // processed all the words
                complete = true;
            }
            // SAFETY: `p` is inside the (writable) copy.
            unsafe { p.write(NUL) };
        }
        // match_positions() always writes pat_chars entries,
        // so bail if they won't fit.
        // SAFETY: `pat` is NUL-terminated.
        let mut pat_chars = unsafe { mb_charlen(pat) };
        if pat_chars > max_matches {
            pat_chars = max_matches;
        }
        if num_matches > max_matches - pat_chars {
            num_matches = 0;
            // SAFETY: caller contract.
            unsafe { out_score.write(FUZZY_SCORE_NONE) };
            break;
        }

        let mut score = FUZZY_SCORE_NONE;
        // SAFETY: both strings are NUL-terminated.
        if unsafe { has_match(pat, str) } {
            let positions = matches.wrapping_add(num_matches as usize);
            // SAFETY: as above; `positions` has room for the pattern's
            // characters (checked just above).
            let fzy_score = unsafe { match_positions(pat, str, positions) };
            if fzy_score != SCORE_MIN {
                score = if fzy_score == SCORE_MAX {
                    c_int::MAX
                } else if fzy_score < 0.0 {
                    (fzy_score * SCORE_SCALE - 0.5).ceil() as c_int
                } else {
                    (fzy_score * SCORE_SCALE + 0.5).floor() as c_int
                };
            }
        }

        if score == FUZZY_SCORE_NONE {
            num_matches = 0;
            // SAFETY: caller contract.
            unsafe { out_score.write(FUZZY_SCORE_NONE) };
            break;
        }

        // SAFETY: caller contract.
        let cur = unsafe { out_score.read() };
        let new = if score > 0 && cur > c_int::MAX - score {
            c_int::MAX
        } else if score < 0 && cur < c_int::MIN + 1 - score {
            c_int::MIN + 1
        } else {
            cur + score
        };
        // SAFETY: caller contract.
        unsafe { out_score.write(new) };

        num_matches += pat_chars;

        if complete || num_matches >= max_matches {
            break;
        }

        // try matching the next word
        p = p.wrapping_add(1);
    }

    // SAFETY: allocated by xstrdup above.
    unsafe { xfree(save_pat.cast()) };
    num_matches != 0
}

/// Sort the fuzzy matches in the descending order of the match score.
/// For items with same score, retain the order using the index (stable sort)
///
/// # Safety
/// Called by qsort with two items of a `FuzzyItem` array whose `pat` and
/// `itemstr` are NUL-terminated strings.
unsafe extern "C" fn fuzzy_match_item_compare(s1: *const c_void, s2: *const c_void) -> c_int {
    debug_assert!(!s1.is_null() && !s2.is_null());
    // SAFETY: caller contract.
    let a = unsafe { &*s1.cast::<FuzzyItem>() };
    // SAFETY: caller contract.
    let b = unsafe { &*s2.cast::<FuzzyItem>() };
    let v1 = a.score;
    let v2 = b.score;

    if v1 == v2 {
        let pat = a.pat;
        // SAFETY: `pat` is NUL-terminated.
        let patlen = unsafe { CStr::from_ptr(pat) }.count_bytes();
        let startpos = a.startpos;
        let exact_match1 = startpos >= 0
            // SAFETY: both NUL-terminated; startpos is a character index of
            // a match, so it is inside `itemstr`.
            && unsafe { strncmp(pat, a.itemstr.wrapping_add(startpos as usize), patlen as u64) } == 0;
        let startpos = b.startpos;
        let exact_match2 = startpos >= 0
            // SAFETY: as above.
            && unsafe { strncmp(pat, b.itemstr.wrapping_add(startpos as usize), patlen as u64) } == 0;

        if exact_match1 == exact_match2 {
            cmp_idx(a.idx, b.idx)
        } else if exact_match2 {
            1
        } else {
            -1
        }
    } else if v1 > v2 {
        -1
    } else {
        1
    }
}

/// The options of one matchfuzzy()/matchfuzzypos() call.
struct ListMatchOpts {
    /// For multi-word search strings, match all the words in sequence.
    matchseq: bool,
    /// NULL or the dict key that holds each item's text.
    key: *const c_char,
    /// The "text_cb" callback (kCallbackNone if not given).
    item_cb: *mut Callback,
    /// Also return the match positions and scores (matchfuzzypos()).
    retmatchpos: bool,
    /// The "limit" (0: no limit).
    max_matches: c_int,
}

/// Fuzzy search the string `str` in a list of `items` and return the matching
/// strings in `fmatchlist`.
/// If `matchseq` is true, then for multi-word search strings, match all the
/// words in sequence.
/// If `items` is a list of strings, then search for `str` in the list.
/// If `items` is a list of dicts, then either use `key` to lookup the string
/// for each item or use `item_cb` Funcref function to get the string.
/// If `retmatchpos` is true, then return a list of positions where `str`
/// matches for each item.
///
/// # Safety
/// `l` is a valid list, `str` NUL-terminated, `o.key` NULL or NUL-terminated,
/// `o.item_cb` and `fmatchlist` valid (FUNC_ATTR_NONNULL_ARG(2, 5, 7)).
unsafe fn fuzzy_match_in_list(
    l: *mut list_T,
    str: *mut c_char,
    o: &ListMatchOpts,
    fmatchlist: *mut list_T,
) {
    debug_assert!(!str.is_null() && !o.item_cb.is_null() && !fmatchlist.is_null());
    let ListMatchOpts {
        matchseq,
        key,
        item_cb,
        retmatchpos,
        max_matches,
    } = *o;
    // SAFETY: `l` is valid.
    let mut len = unsafe { tv_list_len(l) };
    if len == 0 {
        return;
    }
    if max_matches > 0 && len > max_matches {
        len = max_matches;
    }

    // SAFETY: plain allocation; all zeroes is a valid FuzzyItem.
    let items = unsafe { xcalloc(len as usize, size_of::<FuzzyItem>()) }.cast::<FuzzyItem>();
    let mut match_count: c_int = 0;
    let mut matches = [0u32; MATCH_MAX_LEN];

    // The "text_cb" callback must not change the List, it could free the
    // current item.  VAR_FIXED, so that :unlockvar can't undo it.
    // SAFETY: `l` is valid.
    let prev_lock = unsafe { tv_list_locked(l) };
    // SAFETY: as above.
    unsafe { tv_list_set_lock(l, VarLockStatus::VAR_FIXED) };

    // For all the string items in items, get the fuzzy matching score
    // (TV_LIST_ITER)
    let mut li = if l.is_null() {
        ptr::null_mut()
    } else {
        // SAFETY: `l` is valid.
        unsafe { tv_list_first(l) }
    };
    while !li.is_null() {
        if max_matches > 0 && match_count >= max_matches {
            break;
        }

        let mut itemstr: *mut c_char = ptr::null_mut();
        let mut itemstr_allocate = false;
        let mut rettv = tv_unknown();

        // SAFETY: `li` is an item of the locked list `l`.
        let tv = unsafe { &*list_item_tv(li) };
        let v_type = tv.v_type;
        if v_type == VarType::VAR_STRING {
            // list of strings
            // SAFETY: a string item.
            itemstr = unsafe { tv.vval.v_string };
        } else if v_type == VarType::VAR_DICT
            // SAFETY: `item_cb` is valid.
            && (!key.is_null() || unsafe { (*item_cb).type_ } != kCallbackNone)
        {
            // For a dict, either use the specified key to lookup the string or
            // use the specified callback function to get the string.
            // SAFETY: a dict item.
            let d = unsafe { tv.vval.v_dict };
            if !key.is_null() {
                // SAFETY: tv_dict_get_string accepts any dict pointer.
                itemstr = unsafe { tv_dict_get_string(d, key, false) };
            } else {
                // Invoke the supplied callback (if any) to get the dict item
                let rc = field::<c_int>(d.cast(), nvim_dict_offsets::NVIM_DICT_DV_REFCOUNT_OFFSET);
                // SAFETY: as in C, a dict item holds a non-NULL dict here;
                // dv_refcount is an int at this offset.
                let refcount = unsafe { rc.read() };
                // SAFETY: as above.
                unsafe { rc.write(refcount + 1) };
                let mut argv = [tv_unknown(), tv_unknown()];
                argv[0].v_type = VarType::VAR_DICT;
                argv[0].vval.v_dict = d;
                argv[1].v_type = VarType::VAR_UNKNOWN;
                // SAFETY: `item_cb` is valid; argv is VAR_UNKNOWN-terminated.
                if unsafe { callback_call(item_cb, 1, argv.as_mut_ptr(), &mut rettv) }
                    && rettv.v_type == VarType::VAR_STRING
                {
                    // SAFETY: a string result.
                    itemstr = unsafe { rettv.vval.v_string };
                    itemstr_allocate = true;
                }
                // SAFETY: the reference taken above.
                unsafe { tv_dict_unref(d) };
            }
        }

        let mut score: c_int = 0;
        if !itemstr.is_null()
            // SAFETY: both NUL-terminated; `matches` has FUZZY_MATCH_MAX_LEN items.
            && unsafe {
                fuzzy_match(
                    itemstr,
                    str,
                    matchseq,
                    &mut score,
                    matches.as_mut_ptr(),
                    FUZZY_MATCH_MAX_LEN,
                )
            }
        {
            let itemstr_copy = if itemstr_allocate {
                // SAFETY: NUL-terminated.
                unsafe { xstrdup(itemstr) }
            } else {
                itemstr
            };
            let mut match_positions: *mut list_T = ptr::null_mut();

            // Copy the list of matching positions in itemstr to a list, if
            // "retmatchpos" is set.
            if retmatchpos {
                // SAFETY: plain allocation.
                match_positions = unsafe { tv_list_alloc(kListLenMayKnow as isize) };
                // Fill position information
                let mut j = 0usize;
                let mut p = str.cast_const();
                // SAFETY: `p` walks the NUL-terminated pattern.
                while unsafe { at(p) } != NUL && j < MATCH_MAX_LEN {
                    // SAFETY: as above.
                    if !ascii_iswhite(unsafe { utf_ptr2char(p) }) || matchseq {
                        // SAFETY: a fresh list.
                        unsafe { tv_list_append_number(match_positions, i64::from(matches[j])) };
                        j += 1;
                    }
                    // SAFETY: as above.
                    p = unsafe { mb_ptr_adv(p) };
                }
            }
            // SAFETY: at most one item per list item and at most `len` of
            // them (limit), so the slot is inside `items`.
            let it = unsafe { &mut *items.wrapping_add(match_count as usize) };
            it.idx = match_count;
            it.item = li;
            it.score = score;
            it.pat = str;
            it.startpos = matches[0] as c_int;
            it.itemstr = itemstr_copy;
            it.itemstr_allocated = itemstr_allocate;
            it.lmatchpos = match_positions;

            match_count += 1;
        }
        // SAFETY: VAR_UNKNOWN or the callback's result.
        unsafe { tv_clear(&mut rettv) };
        // SAFETY: `li` is an item of the locked list.
        li = unsafe { (*li).li_next };
    }

    // SAFETY: `l` is valid.
    unsafe { tv_list_set_lock(l, prev_lock) };

    if match_count > 0 {
        // Sort the list by the descending order of the match score
        // SAFETY: `items[0..match_count]` are initialized FuzzyItems.
        unsafe {
            qsort(
                items.cast(),
                match_count as usize,
                size_of::<FuzzyItem>(),
                Some(fuzzy_match_item_compare),
            )
        };

        // For matchfuzzy(), return a list of matched strings.
        //          ['str1', 'str2', 'str3']
        // For matchfuzzypos(), return a list with three items.
        // The first item is a list of matched strings. The second item
        // is a list of lists where each list item is a list of matched
        // character positions. The third item is a list of matching scores.
        //      [['str1', 'str2', 'str3'], [[1, 3], [1, 3], [1, 3]]]
        let retlist = if retmatchpos {
            // SAFETY: `fmatchlist` is valid.
            let li = unsafe { tv_list_find(fmatchlist, 0) };
            // SAFETY: `li` is checked for NULL first.
            assert!(!li.is_null() && !unsafe { list_item_list(li) }.is_null());
            // SAFETY: as above.
            unsafe { list_item_list(li) }
        } else {
            fmatchlist
        };

        // SAFETY: `items[0..match_count]` are initialized; nothing else
        // refers to them.
        let found = unsafe { core::slice::from_raw_parts_mut(items, match_count as usize) };

        // Copy the matching strings to the return list
        for it in found.iter() {
            // SAFETY: `it.item` is an item of the input list, still alive.
            unsafe { tv_list_append_tv(retlist, list_item_tv(it.item)) };
        }

        // next copy the list of matching positions
        if retmatchpos {
            // SAFETY: `fmatchlist` is valid.
            let li = unsafe { tv_list_find(fmatchlist, -2) };
            // SAFETY: `li` is checked for NULL first.
            assert!(!li.is_null() && !unsafe { list_item_list(li) }.is_null());
            // SAFETY: as above.
            let retlist = unsafe { list_item_list(li) };

            for it in found.iter_mut() {
                assert!(!it.lmatchpos.is_null());
                // SAFETY: both lists are valid; the position list moves.
                unsafe { tv_list_append_list(retlist, it.lmatchpos) };
                it.lmatchpos = ptr::null_mut();
            }

            // copy the matching scores
            // SAFETY: `fmatchlist` is valid.
            let li = unsafe { tv_list_find(fmatchlist, -1) };
            // SAFETY: `li` is checked for NULL first.
            assert!(!li.is_null() && !unsafe { list_item_list(li) }.is_null());
            // SAFETY: as above.
            let retlist = unsafe { list_item_list(li) };
            for it in found.iter() {
                // SAFETY: a valid list.
                unsafe { tv_list_append_number(retlist, i64::from(it.score)) };
            }
        }
    }

    for i in 0..match_count as usize {
        // SAFETY: `items[0..match_count]` are initialized.
        let it = unsafe { &*items.wrapping_add(i) };
        if it.itemstr_allocated {
            // SAFETY: an xstrdup copy owned by this item.
            unsafe { xfree(it.itemstr.cast()) };
        }
        assert!(it.lmatchpos.is_null());
    }
    // SAFETY: allocated by xcalloc above.
    unsafe { xfree(items.cast()) };
}

/// Do fuzzy matching. Returns the list of matched strings in `rettv`.
/// If `retmatchpos` is true, also returns the matching character positions.
///
/// # Safety
/// `argvars` holds the arguments of a Vimscript call (at least three
/// typvals, VAR_UNKNOWN after the last argument), `rettv` is writable
/// (FUNC_ATTR_NONNULL_ALL).
unsafe fn do_fuzzymatch(argvars: *const typval_T, rettv: *mut typval_T, retmatchpos: bool) {
    debug_assert!(!argvars.is_null() && !rettv.is_null());
    // SAFETY: caller contract: argvars[0..3] are readable.
    let args = unsafe { core::slice::from_raw_parts(argvars, 3) };

    // validate and get the arguments
    // SAFETY: every union member is a plain C value.
    if args[0].v_type != VarType::VAR_LIST || unsafe { args[0].vval.v_list }.is_null() {
        let name = if retmatchpos {
            c"matchfuzzypos()"
        } else {
            c"matchfuzzy()"
        };
        // SAFETY: an error message.
        let fmt = unsafe { tr(msg!(e_listarg)) };
        // SAFETY: a "%s" format and a string.
        unsafe { semsg(fmt, name.as_ptr()) };
        return;
    }
    // SAFETY: as above.
    if args[1].v_type != VarType::VAR_STRING || unsafe { args[1].vval.v_string }.is_null() {
        // SAFETY: an error message.
        let fmt = unsafe { tr(msg!(e_invarg2)) };
        // SAFETY: tv_get_string accepts any typval.
        let val = unsafe { tv_get_string(&args[1]) };
        // SAFETY: a "%s" format and a string.
        unsafe { semsg(fmt, val) };
        return;
    }

    let mut cb = callback_none();
    let mut key: *const c_char = ptr::null();
    let mut matchseq = false;
    let mut max_matches: c_int = 0;
    if args[2].v_type != VarType::VAR_UNKNOWN {
        // SAFETY: `argvars` is valid.
        if unsafe { tv_check_for_nonnull_dict_arg(argvars, 2) } == FAIL as c_int {
            return;
        }

        // To search a dict, either a callback function or a key can be
        // specified.
        // SAFETY: checked to be a non-NULL dict just above.
        let d: *mut dict_T = unsafe { args[2].vval.v_dict };
        // SAFETY: `d` is a valid dict; a NUL-terminated key.
        let di = unsafe { tv_dict_find(d, c"key".as_ptr(), -1) };
        if !di.is_null() {
            let tv = dictitem_tv(di);
            // SAFETY: `di` is an item of `d`.
            let tvr = unsafe { &*tv };
            let v_type = tvr.v_type;
            // SAFETY: union members are plain C values.
            let s = unsafe { tvr.vval.v_string };
            // SAFETY: `s` is a string when v_type is VAR_STRING and non-NULL.
            if v_type != VarType::VAR_STRING || s.is_null() || unsafe { at(s) } == NUL {
                // SAFETY: a valid typval.
                let val = unsafe { tv_get_string(tv) };
                // SAFETY: an error message.
                let fmt = unsafe { tr(msg!(e_invargNval)) };
                // SAFETY: a "%s: %s" format and two strings.
                unsafe { semsg(fmt, c"key".as_ptr(), val) };
                return;
            }
            // SAFETY: a valid typval.
            key = unsafe { tv_get_string(tv) };
        } else if !{
            // SAFETY: `d` is valid; `cb` is writable.
            unsafe { tv_dict_get_callback(d, c"text_cb".as_ptr(), -1, &mut cb) }
        } {
            // SAFETY: an error message.
            let fmt = unsafe { tr(msg!(e_invargval)) };
            // SAFETY: a "%s" format and a string.
            unsafe { semsg(fmt, c"text_cb".as_ptr()) };
            return;
        }

        // SAFETY: `d` is a valid dict; a NUL-terminated key.
        let di = unsafe { tv_dict_find(d, c"limit".as_ptr(), -1) };
        if !di.is_null() {
            let tv = dictitem_tv(di);
            // SAFETY: `di` is an item of `d`.
            if unsafe { (*tv).v_type } != VarType::VAR_NUMBER {
                // SAFETY: an error message.
                let fmt = unsafe { tr(msg!(e_invargval)) };
                // SAFETY: a "%s" format and a string.
                unsafe { semsg(fmt, c"limit".as_ptr()) };
                return;
            }
            // SAFETY: a valid typval. `as` truncates like C's (int) cast.
            max_matches = unsafe { tv_get_number_chk(tv, ptr::null_mut()) } as c_int;
        }

        // SAFETY: `d` is valid; a NUL-terminated key.
        if unsafe { tv_dict_has_key(d, c"matchseq".as_ptr()) } {
            matchseq = true;
        }
    }

    // get the fuzzy matches
    let len = if retmatchpos {
        3
    } else {
        kListLenUnknown as isize
    };
    // SAFETY: `rettv` is writable.
    let retlist = unsafe { tv_list_alloc_ret(rettv, len) };
    if retmatchpos {
        // For matchfuzzypos(), a list with three items are returned. First
        // item is a list of matching strings, the second item is a list of
        // lists with matching positions within each string and the third item
        // is the list of scores of the matches.
        for _ in 0..3 {
            // SAFETY: plain allocation.
            let l = unsafe { tv_list_alloc(kListLenUnknown as isize) };
            // SAFETY: valid lists.
            unsafe { tv_list_append_list(retlist, l) };
        }
    }

    // SAFETY: args[1] was checked to be a non-NULL string.
    let str = unsafe { tv_get_string(&args[1]) }.cast_mut();
    let opts = ListMatchOpts {
        matchseq,
        key,
        item_cb: &mut cb,
        retmatchpos,
        max_matches,
    };
    // SAFETY: union members are plain C values.
    let l = unsafe { args[0].vval.v_list };
    // SAFETY: `l` was checked to be a non-NULL list; `str` is only read.
    unsafe { fuzzy_match_in_list(l, str, &opts, retlist) };

    // SAFETY: `cb` is CALLBACK_NONE or set by tv_dict_get_callback.
    unsafe { callback_free(&mut cb) };
}

/// "matchfuzzy()" function
///
/// # Safety
/// Called by the Vimscript evaluator with valid `argvars` and `rettv`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_matchfuzzy(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { do_fuzzymatch(argvars, rettv, false) };
}

/// "matchfuzzypos()" function
///
/// # Safety
/// Called by the Vimscript evaluator with valid `argvars` and `rettv`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_matchfuzzypos(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    unsafe { do_fuzzymatch(argvars, rettv, true) };
}

/// Same as fuzzy_match_item_compare() except for use with a string match
///
/// # Safety
/// Called by qsort with two items of a `fuzmatch_str_T` array.
unsafe extern "C" fn fuzzy_match_str_compare(s1: *const c_void, s2: *const c_void) -> c_int {
    debug_assert!(!s1.is_null() && !s2.is_null());
    // SAFETY: caller contract.
    let a = unsafe { &*s1.cast::<fuzmatch_str_T>() };
    // SAFETY: caller contract.
    let b = unsafe { &*s2.cast::<fuzmatch_str_T>() };
    let (v1, v2) = (a.score, b.score);

    if v1 == v2 {
        cmp_idx(a.idx, b.idx)
    } else if v1 > v2 {
        -1
    } else {
        1
    }
}

/// Sort fuzzy matches by score
///
/// # Safety
/// `fm[0..sz]` are valid items (FUNC_ATTR_NONNULL_ALL).
unsafe fn fuzzy_match_str_sort(fm: *mut fuzmatch_str_T, sz: c_int) {
    debug_assert!(!fm.is_null());
    // Sort the list by the descending order of the match score
    // SAFETY: caller contract.
    unsafe {
        qsort(
            fm.cast(),
            sz as usize,
            size_of::<fuzmatch_str_T>(),
            Some(fuzzy_match_str_compare),
        )
    };
}

/// Same as fuzzy_match_item_compare() except for use with a function name
/// string match. <SNR> functions should be sorted to the end.
///
/// # Safety
/// Called by qsort with two items of a `fuzmatch_str_T` array whose `str`
/// are NUL-terminated.
unsafe extern "C" fn fuzzy_match_func_compare(s1: *const c_void, s2: *const c_void) -> c_int {
    debug_assert!(!s1.is_null() && !s2.is_null());
    // SAFETY: caller contract.
    let a = unsafe { &*s1.cast::<fuzmatch_str_T>() };
    // SAFETY: caller contract.
    let b = unsafe { &*s2.cast::<fuzmatch_str_T>() };
    let (v1, v2) = (a.score, b.score);
    let lt = b'<' as c_char;
    // SAFETY: both strings are NUL-terminated (at least one byte).
    let c1 = unsafe { at(a.str_) };
    // SAFETY: as above.
    let c2 = unsafe { at(b.str_) };

    if c1 != lt && c2 == lt {
        return -1;
    }
    if c1 == lt && c2 != lt {
        return 1;
    }
    if v1 == v2 {
        return cmp_idx(a.idx, b.idx);
    }
    if v1 > v2 { -1 } else { 1 }
}

/// Sort fuzzy matches of function names by score.
/// <SNR> functions should be sorted to the end.
///
/// # Safety
/// `fm[0..sz]` are valid items (FUNC_ATTR_NONNULL_ALL).
unsafe fn fuzzy_match_func_sort(fm: *mut fuzmatch_str_T, sz: c_int) {
    debug_assert!(!fm.is_null());
    // Sort the list by the descending order of the match score
    // SAFETY: caller contract.
    unsafe {
        qsort(
            fm.cast(),
            sz as usize,
            size_of::<fuzmatch_str_T>(),
            Some(fuzzy_match_func_compare),
        )
    };
}

/// Fuzzy match `pat` in `str`.
/// Returns 0 if there is no match. Otherwise, returns the match score.
///
/// # Safety
/// `str` and `pat` are NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
#[must_use] // FUNC_ATTR_WARN_UNUSED_RESULT
pub unsafe extern "C" fn fuzzy_match_str(str: *mut c_char, pat: *const c_char) -> c_int {
    if str.is_null() || pat.is_null() {
        return 0;
    }

    let mut score = FUZZY_SCORE_NONE;
    let mut matchpos = [0u32; MATCH_MAX_LEN];
    // SAFETY: both NUL-terminated; `matchpos` has MATCH_MAX_LEN items.
    unsafe {
        fuzzy_match(
            str,
            pat,
            true,
            &mut score,
            matchpos.as_mut_ptr(),
            MATCH_MAX_LEN as c_int,
        )
    };

    score
}

/// Fuzzy match the position of string `pat` in string `str`.
/// Returns a dynamic array of matching positions. If there is no match,
/// returns NULL.
///
/// # Safety
/// `str` and `pat` are NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fuzzy_match_str_with_pos(
    str: *mut c_char,
    pat: *const c_char,
) -> *mut garray_T {
    if str.is_null() || pat.is_null() {
        return ptr::null_mut();
    }

    // SAFETY: plain allocation.
    let match_positions = unsafe { xmalloc(size_of::<garray_T>()) }.cast::<garray_T>();
    // SAFETY: writable storage for a garray_T.
    unsafe { ga_init(match_positions, size_of::<u32>() as c_int, 10) };

    let mut score = FUZZY_SCORE_NONE;
    let mut matches = [0u32; MATCH_MAX_LEN];
    // SAFETY: both NUL-terminated; `matches` has FUZZY_MATCH_MAX_LEN items.
    let matched = unsafe {
        fuzzy_match(
            str,
            pat,
            false,
            &mut score,
            matches.as_mut_ptr(),
            FUZZY_MATCH_MAX_LEN,
        )
    };
    if !matched || score == FUZZY_SCORE_NONE {
        // SAFETY: the garray initialized above.
        unsafe { ga_clear(match_positions) };
        // SAFETY: allocated by xmalloc above.
        unsafe { xfree(match_positions.cast()) };
        return ptr::null_mut();
    }

    let mut j = 0usize;
    let mut p = pat;
    // SAFETY: `p` walks the NUL-terminated pattern.
    while unsafe { at(p) } != NUL {
        // SAFETY: as above.
        if !ascii_iswhite(unsafe { utf_ptr2char(p) }) {
            // GA_APPEND(uint32_t, match_positions, matches[j])
            // SAFETY: an initialized garray of uint32_t.
            unsafe { ga_grow(match_positions, 1) };
            // SAFETY: as above, nothing else refers to it.
            let ga = unsafe { &mut *match_positions };
            let slot = ga.ga_data.cast::<u32>().wrapping_add(ga.ga_len as usize);
            // SAFETY: ga_grow made room for one more item at ga_len.
            unsafe { slot.write(matches[j]) };
            ga.ga_len += 1;
            j += 1;
        }
        // SAFETY: as above.
        p = unsafe { mb_ptr_adv(p) };
    }

    match_positions
}

/// This function splits the line pointed to by `*ptr` into words and performs
/// a fuzzy match for the pattern `pat` on each word. It iterates through the
/// line, moving `*ptr` to the start of each word during the process.
///
/// If a match is found:
/// - `*ptr` points to the start of the matched word.
/// - `*len` is set to the length of the matched word.
/// - `*score` contains the match score.
///
/// If no match is found, `*ptr` is updated to the end of the line.
///
/// # Safety
/// `ptr` is valid and `*ptr` NULL or a writable NUL-terminated line, `pat`
/// NULL or NUL-terminated, `len` and `score` writable, `current_pos` NULL or
/// valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fuzzy_match_str_in_line(
    ptr: *mut *mut c_char,
    pat: *mut c_char,
    len: *mut c_int,
    current_pos: *mut pos_T,
    score: *mut c_int,
) -> bool {
    // SAFETY: `ptr` is valid.
    let mut str = unsafe { ptr.read() };
    let str_begin = str;
    let mut found = false;

    if str.is_null() || pat.is_null() {
        return found;
    }
    // SAFETY: `str` is NUL-terminated.
    let line_end = unsafe { find_line_end(str) };

    while str < line_end {
        // Skip non-word characters
        // SAFETY: `str` points into the line.
        let start = unsafe { find_word_start(str) };
        // SAFETY: as above.
        if unsafe { at(start) } == NUL {
            break;
        }
        // SAFETY: as above.
        let end = unsafe { find_word_end(start) };

        // Extract the word from start to end
        // SAFETY: `end` points into the (writable) line.
        let save_end = unsafe { at(end) };
        // SAFETY: as above.
        unsafe { end.write(NUL) };

        // Perform fuzzy match
        // SAFETY: `start` is now a NUL-terminated word.
        let s = unsafe { fuzzy_match_str(start, pat) };
        // SAFETY: `score` is writable.
        unsafe { score.write(s) };
        // SAFETY: restores the byte saved above.
        unsafe { end.write(save_end) };

        if s != FUZZY_SCORE_NONE {
            // SAFETY: both pointers are in the line.
            let word_len = unsafe { end.offset_from(start) };
            // SAFETY: `len` is writable.
            unsafe { len.write(word_len as c_int) };
            found = true;
            // SAFETY: `ptr` is valid.
            unsafe { ptr.write(start) };
            if !current_pos.is_null() {
                // SAFETY: both pointers are in the line.
                let off = unsafe { end.offset_from(str_begin) };
                // SAFETY: `current_pos` is valid.
                unsafe { (*current_pos).col += off as colnr_T };
            }
            break;
        }

        // Move to the end of the current word for the next iteration
        str = end;
        // Ensure we continue searching after the current word
        // SAFETY: `str` walks the NUL-terminated line.
        while unsafe { at(str) } != NUL && !unsafe { vim_iswordp(str) } {
            // SAFETY: as above.
            str = unsafe { mb_ptr_adv(str) }.cast_mut();
        }
    }

    if !found {
        // SAFETY: `ptr` is valid.
        unsafe { ptr.write(line_end) };
    }

    found
}

/// Search for the next fuzzy match in the specified buffer.
/// This function attempts to find the next occurrence of the given pattern
/// in the buffer, starting from the current position. It handles line wrapping
/// and direction of search.
///
/// Return true if a match is found, otherwise false.
///
/// # Safety
/// `buf` is a valid buffer, `pos` and `start_pos` valid positions, `pattern`
/// NUL-terminated, `len`, `ptr` and `score` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn search_for_fuzzy_match(
    buf: *mut buf_T,
    pos: *mut pos_T,
    pattern: *mut c_char,
    dir: c_int,
    start_pos: *mut pos_T,
    len: *mut c_int,
    ptr: *mut *mut c_char,
    score: *mut c_int,
) -> bool {
    // SAFETY: `pos` is valid.
    let mut current_pos = unsafe { pos.read() };
    let mut found_new_match = false;
    let mut looped_around = false;

    // SAFETY: no preconditions.
    let whole_line = unsafe { ctrl_x_mode_whole_line() };

    // SAFETY: reading the C global's value.
    let circly_end = if buf == unsafe { curbuf } {
        // SAFETY: `start_pos` is valid.
        unsafe { start_pos.read() }
    } else {
        pos_T {
            // SAFETY: `buf` is valid.
            lnum: unsafe { ml_line_count(buf) },
            col: 0,
            coladd: 0,
        }
    };

    // SAFETY: `start_pos` is valid.
    let start_lnum = unsafe { (*start_pos).lnum };
    // SAFETY: `pos` is valid.
    if whole_line && start_lnum != unsafe { (*pos).lnum } {
        current_pos.lnum += dir;
    }

    loop {
        // Check if looped around and back to start position
        if looped_around
            && (if whole_line {
                current_pos.lnum == circly_end.lnum
            } else {
                equalpos(current_pos, circly_end)
            })
        {
            break;
        }

        // Ensure current_pos is valid
        // SAFETY: `buf` is valid.
        if current_pos.lnum >= 1 && current_pos.lnum <= unsafe { ml_line_count(buf) } {
            // Get the current line buffer
            // SAFETY: `buf` is valid and the line number in range.
            let mut line = unsafe { ml_get_buf(buf, current_pos.lnum) };
            if !whole_line {
                line = line.wrapping_add(current_pos.col as usize);
            }
            // SAFETY: `ptr` is writable.
            unsafe { ptr.write(line) };

            // If ptr is end of line is reached, move to next line
            // or previous line based on direction
            // SAFETY: `line` points into the buffer line (col is inside it).
            if !line.is_null() && unsafe { at(line) } != NUL {
                if !whole_line {
                    // Try to find a fuzzy match in the current line starting
                    // from current position
                    // SAFETY: `ptr` holds the line; the other pointers are
                    // valid (caller contract).
                    found_new_match = unsafe {
                        fuzzy_match_str_in_line(ptr, pattern, len, &mut current_pos, score)
                    };
                    if found_new_match {
                        // SAFETY: `pos` is valid.
                        unsafe { pos.write(current_pos) };
                        break;
                    } else if looped_around && current_pos.lnum == circly_end.lnum {
                        break;
                    }
                } else {
                    // SAFETY: `line` is NUL-terminated.
                    let p = unsafe { skipwhite(line) };
                    // SAFETY: as above.
                    if unsafe { fuzzy_match_str(p, pattern) } != FUZZY_SCORE_NONE {
                        found_new_match = true;
                        // SAFETY: `pos` is writable.
                        unsafe { pos.write(current_pos) };
                        // SAFETY: `ptr` is writable.
                        unsafe { ptr.write(p) };
                        // SAFETY: `buf` is valid, the line number in range.
                        let line_len = unsafe { ml_get_buf_len(buf, current_pos.lnum) };
                        // SAFETY: `p` points into `line`.
                        let skipped = unsafe { p.offset_from(line) } as c_int;
                        // SAFETY: `len` is writable.
                        unsafe { len.write(line_len - skipped) };
                        break;
                    }
                }
            }
        }

        // Move to the next line or previous line based on direction
        if dir == FORWARD {
            current_pos.lnum += 1;
            // SAFETY: `buf` is valid.
            if current_pos.lnum > unsafe { ml_line_count(buf) } {
                // SAFETY: reading the option value.
                if unsafe { p_ws } != 0 {
                    current_pos.lnum = 1;
                    looped_around = true;
                } else {
                    break;
                }
            }
        } else {
            current_pos.lnum -= 1;
            if current_pos.lnum < 1 {
                // SAFETY: reading the option value.
                if unsafe { p_ws } != 0 {
                    // SAFETY: `buf` is valid.
                    current_pos.lnum = unsafe { ml_line_count(buf) };
                    looped_around = true;
                } else {
                    break;
                }
            }
        }
        current_pos.col = 0;
    }

    found_new_match
}

/// Free an array of fuzzy string matches `fuzmatch[count]`.
///
/// # Safety
/// `fuzmatch` is NULL or an xmalloc'd array of `count` items whose `str` are
/// NULL or xmalloc'd.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fuzmatch_str_free(fuzmatch: *mut fuzmatch_str_T, count: c_int) {
    if fuzmatch.is_null() {
        return;
    }
    let mut i = 0;
    while i < count {
        // SAFETY: caller contract.
        let s = unsafe { (*fuzmatch.wrapping_add(i as usize)).str_ };
        // SAFETY: caller contract.
        unsafe { xfree(s.cast()) };
        i += 1;
    }
    // SAFETY: caller contract.
    unsafe { xfree(fuzmatch.cast()) };
}

/// Copy a list of fuzzy matches into a string list after sorting the matches by
/// the fuzzy score. Frees the memory allocated for `fuzmatch`.
///
/// # Safety
/// `fuzmatch` is NULL or an xmalloc'd array of `count` valid items, `matches`
/// is writable (FUNC_ATTR_NONNULL_ARG(2)).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fuzzymatches_to_strmatches(
    fuzmatch: *mut fuzmatch_str_T,
    matches: *mut *mut *mut c_char,
    count: c_int,
    funcsort: bool,
) {
    debug_assert!(!matches.is_null());
    if count > 0 {
        // SAFETY: plain allocation.
        let out = unsafe { xmalloc(count as usize * size_of::<*mut c_char>()) };
        let out = out.cast::<*mut c_char>();
        // SAFETY: `matches` is writable.
        unsafe { matches.write(out) };

        // Sort the list by the descending order of the match score
        if funcsort {
            // SAFETY: caller contract.
            unsafe { fuzzy_match_func_sort(fuzmatch, count) };
        } else {
            // SAFETY: caller contract.
            unsafe { fuzzy_match_str_sort(fuzmatch, count) };
        }

        for i in 0..count as usize {
            // SAFETY: `fuzmatch[i]` is valid.
            let s = unsafe { (*fuzmatch.wrapping_add(i)).str_ };
            // SAFETY: `out` has `count` slots.
            unsafe { out.wrapping_add(i).write(s) };
        }
    }

    // theend:
    // SAFETY: caller contract.
    unsafe { xfree(fuzmatch.cast()) };
}

// Fuzzy match algorithm ported from https://github.com/jhawthorn/fzy.
// This implementation extends the original by supporting multibyte characters.

/// Whether every character of `needle` is in `haystack`, in order (the C
/// function returns OK or FAIL).
///
/// # Safety
/// Both are NULL or NUL-terminated.
unsafe fn has_match(needle: *const c_char, haystack: *const c_char) -> bool {
    // SAFETY: `needle` is NUL-terminated when not NULL.
    if needle.is_null() || haystack.is_null() || unsafe { at(needle) } == NUL {
        return false;
    }

    let mut n_ptr = needle;
    let mut h_ptr = haystack;

    // SAFETY: the pointers walk their NUL-terminated strings by characters.
    while unsafe { at(n_ptr) } != NUL {
        // SAFETY: as above.
        let n_char = unsafe { utf_ptr2char(n_ptr) };
        // SAFETY: no preconditions.
        let n_upper = unsafe { mb_toupper(n_char) };
        let mut found = false;

        // SAFETY: as above.
        while unsafe { at(h_ptr) } != NUL {
            // SAFETY: as above.
            let h_char = unsafe { utf_ptr2char(h_ptr) };
            if h_char == n_char || h_char == n_upper {
                found = true;
                // SAFETY: as above.
                h_ptr = unsafe { mb_ptr_adv(h_ptr) };
                break;
            }
            // SAFETY: as above.
            h_ptr = unsafe { mb_ptr_adv(h_ptr) };
        }

        if !found {
            return false;
        }

        // SAFETY: as above.
        n_ptr = unsafe { mb_ptr_adv(n_ptr) };
    }

    true
}

/// `match_struct`. Only the first `needle_len`/`haystack_len` items of each
/// array are written (and read), as in C.
struct MatchStruct {
    needle_len: usize,
    haystack_len: usize,
    /// stores codepoints
    lower_needle: [MaybeUninit<c_int>; MATCH_MAX_LEN],
    /// stores codepoints
    lower_haystack: [MaybeUninit<c_int>; MATCH_MAX_LEN],
    match_bonus: [MaybeUninit<ScoreT>; MATCH_MAX_LEN],
}

/// The initialized parts of a MatchStruct.
struct MatchView<'a> {
    lower_needle: &'a [c_int],
    lower_haystack: &'a [c_int],
    match_bonus: &'a [ScoreT],
}

impl MatchStruct {
    fn view(&self) -> MatchView<'_> {
        // SAFETY: setup_match_struct wrote items [0, needle_len).
        let lower_needle = unsafe {
            core::slice::from_raw_parts(self.lower_needle.as_ptr().cast(), self.needle_len)
        };
        // SAFETY: setup_match_struct wrote items [0, haystack_len).
        let lower_haystack = unsafe {
            core::slice::from_raw_parts(self.lower_haystack.as_ptr().cast(), self.haystack_len)
        };
        // SAFETY: as above.
        let match_bonus = unsafe {
            core::slice::from_raw_parts(self.match_bonus.as_ptr().cast(), self.haystack_len)
        };
        MatchView {
            lower_needle,
            lower_haystack,
            match_bonus,
        }
    }
}

/// IS_WORD_SEP
fn is_word_sep(c: c_int) -> bool {
    c == c_int::from(b'-') || c == c_int::from(b'_') || c == c_int::from(b' ')
}

/// IS_PATH_SEP
fn is_path_sep(c: c_int) -> bool {
    c == c_int::from(b'/')
}

/// IS_DOT
fn is_dot(c: c_int) -> bool {
    c == c_int::from(b'.')
}

fn compute_bonus_codepoint(last_c: c_int, c: c_int) -> ScoreT {
    // SAFETY: no preconditions (reads the 'iskeyword' table).
    if ascii_isalnum(c) || unsafe { vim_iswordc(c) } {
        if is_path_sep(last_c) {
            return SCORE_MATCH_SLASH;
        }
        if is_word_sep(last_c) {
            return SCORE_MATCH_WORD;
        }
        if is_dot(last_c) {
            return SCORE_MATCH_DOT;
        }
        // SAFETY: no preconditions.
        if unsafe { mb_isupper(c) } && unsafe { mb_islower(last_c) } {
            return SCORE_MATCH_CAPITAL;
        }
    }
    0.0
}

/// # Safety
/// Both are NUL-terminated.
unsafe fn setup_match_struct(m: &mut MatchStruct, needle: *const c_char, haystack: *const c_char) {
    let mut i = 0;
    let mut p = needle;
    // SAFETY: `p` walks the NUL-terminated needle by characters.
    while unsafe { at(p) } != NUL && i < MATCH_MAX_LEN {
        // SAFETY: as above.
        let c = unsafe { utf_ptr2char(p) };
        // SAFETY: no preconditions.
        m.lower_needle[i].write(unsafe { mb_tolower(c) });
        i += 1;
        // SAFETY: as above.
        p = unsafe { mb_ptr_adv(p) };
    }
    m.needle_len = i;

    i = 0;
    p = haystack;
    let mut prev_c = c_int::from(b'/');
    // SAFETY: `p` walks the NUL-terminated haystack by characters.
    while unsafe { at(p) } != NUL && i < MATCH_MAX_LEN {
        // SAFETY: as above.
        let c = unsafe { utf_ptr2char(p) };
        // SAFETY: no preconditions.
        m.lower_haystack[i].write(unsafe { mb_tolower(c) });
        m.match_bonus[i].write(compute_bonus_codepoint(prev_c, c));
        prev_c = c;
        // SAFETY: as above.
        p = unsafe { mb_ptr_adv(p) };
        i += 1;
    }
    m.haystack_len = i;
}

/// Compute row `row` of D and M. `last` is the previous row; None for row 0,
/// where C passes row 0 itself and never uses the values it reads from it.
fn match_row(
    m: &MatchView<'_>,
    row: usize,
    curr_d: &mut [MaybeUninit<ScoreT>],
    curr_m: &mut [MaybeUninit<ScoreT>],
    last: Option<(&[ScoreT], &[ScoreT])>,
) {
    let n = m.lower_needle.len();
    let i = row;

    // Every slice re-cut to the haystack length, so the loop below needs no
    // bounds checks.
    let lower_haystack = m.lower_haystack;
    let len = lower_haystack.len();
    let match_bonus = &m.match_bonus[..len];
    let curr_d = &mut curr_d[..len];
    let curr_m = &mut curr_m[..len];
    let last = last.map(|(d, mm)| (&d[..len], &mm[..len]));
    let needle_c = m.lower_needle[i];

    let mut prev_score = SCORE_MIN;
    let gap_score = if i == n - 1 {
        SCORE_GAP_TRAILING
    } else {
        SCORE_GAP_INNER
    };

    // These will not be used with this value, but not all compilers see it
    let mut prev_m = SCORE_MIN;
    let mut prev_d = SCORE_MIN;

    for (j, &hay) in lower_haystack.iter().enumerate() {
        if needle_c == hay {
            let mut score = SCORE_MIN;
            if i == 0 {
                score = (j as c_int as ScoreT * SCORE_GAP_LEADING) + match_bonus[j];
            } else if j != 0 {
                // i > 0 && j > 0
                score = max_score(
                    prev_m + match_bonus[j],
                    // consecutive match, doesn't stack with match_bonus
                    prev_d + SCORE_MATCH_CONSECUTIVE,
                );
            }
            if let Some((last_d, last_m)) = last {
                prev_d = last_d[j];
                prev_m = last_m[j];
            }
            curr_d[j].write(score);
            prev_score = max_score(score, prev_score + gap_score);
            curr_m[j].write(prev_score);
        } else {
            if let Some((last_d, last_m)) = last {
                prev_d = last_d[j];
                prev_m = last_m[j];
            }
            curr_d[j].write(SCORE_MIN);
            prev_score += gap_score;
            curr_m[j].write(prev_score);
        }
    }
}

/// The first `m` items of a D or M row that match_row has filled.
///
/// # Safety
/// `row` points to at least `m` initialized scores that stay alive and
/// unmodified while the slice is used.
unsafe fn filled<'a>(row: *const ScoreT, m: usize) -> &'a [ScoreT] {
    // SAFETY: caller contract.
    unsafe { core::slice::from_raw_parts(row, m) }
}

/// # Safety
/// `needle` and `haystack` are NULL or NUL-terminated; `positions` is NULL or
/// has room for one item per needle character (at most MATCH_MAX_LEN).
unsafe fn match_positions(
    needle: *const c_char,
    haystack: *const c_char,
    positions: *mut u32,
) -> ScoreT {
    // SAFETY: `needle` is NUL-terminated when not NULL.
    if needle.is_null() || haystack.is_null() || unsafe { at(needle) } == NUL {
        return SCORE_MIN;
    }

    let mut ms = MatchStruct {
        needle_len: 0,
        haystack_len: 0,
        lower_needle: [MaybeUninit::uninit(); MATCH_MAX_LEN],
        lower_haystack: [MaybeUninit::uninit(); MATCH_MAX_LEN],
        match_bonus: [MaybeUninit::uninit(); MATCH_MAX_LEN],
    };
    // SAFETY: both NUL-terminated.
    unsafe { setup_match_struct(&mut ms, needle, haystack) };
    let mv = ms.view();

    let n = ms.needle_len;
    let m = ms.haystack_len;

    if m > MATCH_MAX_LEN || n > m {
        // Unreasonably large candidate: return no score
        return SCORE_MIN;
    } else if n == m {
        // Since this method can only be called with a haystack which
        // matches needle. If the lengths of the strings are equal the
        // strings themselves must also be equal (ignoring case).
        // After truncation to MATCH_MAX_LEN n == m can also happen for
        // unequal strings, so check before taking the shortcut.
        if mv.lower_needle == mv.lower_haystack {
            if !positions.is_null() {
                for i in 0..n {
                    // SAFETY: `positions` has room for n items.
                    unsafe { positions.wrapping_add(i).write(i as u32) };
                }
            }
            return SCORE_MAX;
        }
    }

    // ensure n * MATCH_MAX_LEN * 2 won't overflow
    if n > (usize::MAX / size_of::<ScoreT>()) / MATCH_MAX_LEN / 2 {
        return SCORE_MIN;
    }

    // Allocate for both D and M matrices in one contiguous block
    // SAFETY: plain allocation (xmalloc does not return on failure).
    let block = unsafe { xmalloc(size_of::<ScoreT>() * MATCH_MAX_LEN * n * 2) };
    let block = block.cast::<ScoreT>();

    // D[][] Stores the best score for this position ending with a match.
    // M[][] Stores the best possible score at this position.
    let d_row = |i: usize| block.wrapping_add(i * MATCH_MAX_LEN);
    let m_row = |i: usize| block.wrapping_add(MATCH_MAX_LEN * n + i * MATCH_MAX_LEN);

    for i in 0..n {
        // SAFETY: rows i of D and M are disjoint parts of `block` with
        // MATCH_MAX_LEN >= m items each; MaybeUninit needs no initialization.
        let curr_d = unsafe { core::slice::from_raw_parts_mut(d_row(i).cast(), m) };
        // SAFETY: as above.
        let curr_m = unsafe { core::slice::from_raw_parts_mut(m_row(i).cast(), m) };
        let last = if i == 0 {
            None
        } else {
            // SAFETY: match_row filled row i - 1 in the previous round.
            let last_d = unsafe { filled(d_row(i - 1), m) };
            // SAFETY: as above.
            let last_m = unsafe { filled(m_row(i - 1), m) };
            Some((last_d, last_m))
        };
        match_row(&mv, i, curr_d, curr_m, last);
    }

    // backtrace to find the positions of optimal matching
    if !positions.is_null() {
        let mut match_required = false;
        let mut j = m as isize - 1;
        for i in (0..n).rev() {
            // SAFETY: every row was filled above.
            let d_i = unsafe { filled(d_row(i), m) };
            // SAFETY: as above.
            let m_i = unsafe { filled(m_row(i), m) };
            while j >= 0 {
                let ju = j as usize;
                // There may be multiple paths which result in
                // the optimal weight.
                //
                // For simplicity, we will pick the first one
                // we encounter, the latest in the candidate
                // string.
                if d_i[ju] != SCORE_MIN && (match_required || d_i[ju] == m_i[ju]) {
                    // If this score was determined using
                    // SCORE_MATCH_CONSECUTIVE, the
                    // previous character MUST be a match
                    match_required = i != 0 && ju != 0 && {
                        // SAFETY: as above.
                        let d_prev = unsafe { filled(d_row(i - 1), m) };
                        m_i[ju] == d_prev[ju - 1] + SCORE_MATCH_CONSECUTIVE
                    };
                    // SAFETY: `positions` has room for n items.
                    unsafe { positions.wrapping_add(i).write(ju as u32) };
                    j -= 1;
                    break;
                }
                j -= 1;
            }
        }
    }

    // SAFETY: as above.
    let result = unsafe { filled(m_row(n - 1), m) }[m - 1];

    // SAFETY: allocated by xmalloc above; no slice of it is used after this.
    unsafe { xfree(block.cast()) };
    result
}
