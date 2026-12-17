//! Rust port of `src/nvim/hashtab.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/hashtab.rs.h (cbindgen).
//!
//! Handling of a hashtable with Vim-specific properties. Each item has a NUL
//! terminated string key, which appears only once in the table. Collisions are
//! resolved by open addressing with the Python dictionary probe sequence (Knuth
//! Vol. 3, Sec. 6.4): removed keys are marked with `HI_KEY_REMOVED` instead of
//! NULL so that probing continues past them. The table grows to keep at least
//! 1/3 of the slots empty and shrinks when it is less than 1/5 full.
//!
//! `hashtab_T` and `hashitem_T` stay C types: `HASHTAB_ITER` and many callers
//! read them directly. The slot layout is part of Neovim's behaviour (it is the
//! order in which Vimscript dicts iterate), so sizes, the hash function and the
//! probe sequence are exactly those of the C version.

use core::ffi::{c_char, c_int, c_uint};
use core::ptr::null_mut;
use nvim_sys::{FAIL, OK, gettext, hash_T, hashitem_T, hashtab_T, siemsg, xcalloc, xfree};

/// `HT_INIT_SIZE`: the length of `ht_smallarray`, the last field of
/// `hashtab_T`. (bindgen puts the C enum constant in an unnamed module.)
const SMALL: usize = (size_of::<hashtab_T>() - core::mem::offset_of!(hashtab_T, ht_smallarray))
    / size_of::<hashitem_T>();
const _: () = assert!(SMALL == 16);

/// Magic value for the algorithm that walks through the array.
const PERTURB_SHIFT: u32 = 5;

/// Magic byte used for hashitem `hi_key` value indicating a deleted item.
///
/// Only its address is used (`HI_KEY_REMOVED` in hashtab.h), so it stays an
/// exported C data symbol with this name.
#[unsafe(no_mangle)]
pub static mut hash_removed: c_char = 0;

/// `HI_KEY_REMOVED`.
fn key_removed() -> *mut c_char {
    &raw mut hash_removed
}

/// `HASHITEM_EMPTY()`.
fn item_empty(hi: &hashitem_T) -> bool {
    hi.hi_key.is_null() || hi.hi_key == key_removed()
}

/// The slots of `ht` (`ht_mask + 1` items).
///
/// # Safety
/// `ht` must be initialized, and nothing else may access its slots while the
/// slice is alive.
unsafe fn slots<'a>(ht: *const hashtab_T) -> &'a mut [hashitem_T] {
    // SAFETY: initialized table (caller).
    let array = unsafe { (*ht).ht_array };
    // SAFETY: as above.
    let mask = unsafe { (*ht).ht_mask };
    // SAFETY: `ht_array` holds `ht_mask + 1` items.
    unsafe { core::slice::from_raw_parts_mut(array, mask + 1) }
}

/// Initialize an empty hash table.
///
/// # Safety
/// `ht` must point to a writable `hashtab_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_init(ht: *mut hashtab_T) {
    let empty = hashitem_T {
        hi_hash: 0,
        hi_key: null_mut(),
    };
    // SAFETY: writable (caller). This zeroes all "ht_" entries and all the
    // "hi_key" in "ht_smallarray", like CLEAR_POINTER() did.
    unsafe {
        ht.write(hashtab_T {
            ht_mask: SMALL - 1,
            ht_used: 0,
            ht_filled: 0,
            ht_changed: 0,
            ht_locked: 0,
            ht_array: null_mut(),
            ht_smallarray: [empty; SMALL],
        })
    };
    // SAFETY: as above; the array is the table's own small array.
    let small = unsafe { (&raw mut (*ht).ht_smallarray).cast() };
    // SAFETY: as above.
    unsafe { (*ht).ht_array = small };
}

/// Free the array of a hash table without freeing contained values.
///
/// If "ht" is not freed (after calling this) then you should call hash_init()
/// right next!
///
/// # Safety
/// `ht` must be an initialized table.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_clear(ht: *mut hashtab_T) {
    // SAFETY: initialized (caller).
    let array = unsafe { (*ht).ht_array };
    // SAFETY: as above.
    let small = unsafe { (&raw mut (*ht).ht_smallarray).cast::<hashitem_T>() };
    if array != small {
        // SAFETY: a heap array from xcalloc(), freed once.
        unsafe { xfree(array.cast()) };
    }
}

/// Free the array of a hash table and all contained values.
///
/// `off` is the offset from the start of a value to its key (see `hashitem_T`).
///
/// # Safety
/// `ht` must be an initialized table whose keys sit `off` bytes into values
/// allocated with `xmalloc()`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_clear_all(ht: *mut hashtab_T, off: c_uint) {
    // SAFETY: initialized (caller).
    let mut todo = unsafe { (*ht).ht_used };
    // SAFETY: as above; no other access while iterating.
    for hi in unsafe { slots(ht) } {
        if todo == 0 {
            break;
        }
        if !item_empty(hi) {
            // SAFETY: the key is `off` bytes into its value (caller).
            let value = unsafe { hi.hi_key.sub(off as usize) };
            // SAFETY: the value came from xmalloc() and is freed once.
            unsafe { xfree(value.cast()) };
            todo -= 1;
        }
    }
    // SAFETY: as above.
    unsafe { hash_clear(ht) };
}

/// Find item for given "key" in hashtable "ht".
///
/// Returns the item for the key or, if it is not there, the empty item that
/// would be used for it. The pointer becomes invalid as soon as the hash table
/// is changed in any way.
///
/// # Safety
/// `ht` must be an initialized table; `key` a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_find(ht: *const hashtab_T, key: *const c_char) -> *mut hashitem_T {
    // SAFETY: NUL-terminated (caller).
    let len = unsafe { core::ffi::CStr::from_ptr(key) }.count_bytes();
    // SAFETY: as above.
    let hash = unsafe { hash_hash(key) };
    // SAFETY: as above.
    unsafe { hash_lookup(ht, key, len, hash) }
}

/// Like `hash_find()`, but key is not NUL-terminated.
///
/// # Safety
/// `ht` must be an initialized table; `key` must point to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_find_len(
    ht: *const hashtab_T,
    key: *const c_char,
    len: usize,
) -> *mut hashitem_T {
    // SAFETY: `key` holds `len` bytes (caller).
    let hash = unsafe { hash_hash_len(key, len) };
    // SAFETY: as above.
    unsafe { hash_lookup(ht, key, len, hash) }
}

/// Whether the NUL-terminated `hi_key` is exactly the `key_len` bytes of `key`
/// (C: `strncmp(hi_key, key, key_len) == 0 && hi_key[key_len] == NUL`).
///
/// For a `key` with a NUL inside it the C test could read past `hi_key`; here
/// such a key never matches.
///
/// # Safety
/// `hi_key` must be NUL-terminated; `key` must point to `key_len` bytes.
unsafe fn key_matches(hi_key: *const c_char, key: *const c_char, key_len: usize) -> bool {
    // SAFETY: `key` holds `key_len` bytes (caller).
    let key = unsafe { core::slice::from_raw_parts(key.cast::<u8>(), key_len) };
    // SAFETY: NUL-terminated (caller).
    let hi = unsafe { core::ffi::CStr::from_ptr(hi_key) }.to_bytes();
    hi == key
}

/// Like `hash_find()`, but caller computes "hash".
///
/// # Safety
/// `ht` must be an initialized table; `key` must point to `key_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_lookup(
    ht: *const hashtab_T,
    key: *const c_char,
    key_len: usize,
    hash: hash_T,
) -> *mut hashitem_T {
    // SAFETY: initialized (caller); only raw pointers to slots leave this function.
    let slots = unsafe { slots(ht) };
    let mask = slots.len() - 1;
    let removed = key_removed();
    let matches = |hi: &hashitem_T| {
        hi.hi_hash == hash
            // SAFETY: every used slot's key is a NUL-terminated string (table
            // invariant), and `key` holds `key_len` bytes (caller).
            && unsafe { key_matches(hi.hi_key, key, key_len) }
    };

    // Quickly handle the most common situations:
    // - return if there is no item at all
    // - skip over a removed item
    // - return if the item matches
    let mut idx = hash & mask;
    let hi = &mut slots[idx];
    if hi.hi_key.is_null() {
        return hi;
    }
    let mut freeitem: Option<usize> = None;
    if hi.hi_key == removed {
        freeitem = Some(idx);
    } else if matches(hi) {
        return hi;
    }

    // Need to search through the table to find the key. The algorithm to step
    // through the table starts with large steps, gradually becoming smaller down
    // to (1/4 table size + 1). This means it goes through all table entries in
    // the end. When we run into a NULL key it's clear that the key isn't there.
    // Return the first available slot found (can be a slot of a removed item).
    let mut perturb = hash;
    loop {
        idx = idx.wrapping_mul(5).wrapping_add(perturb).wrapping_add(1);
        let i = idx & mask;
        let hi = &slots[i];
        if hi.hi_key.is_null() {
            return &mut slots[freeitem.unwrap_or(i)];
        }
        if hi.hi_key != removed && matches(hi) {
            return &mut slots[i];
        }
        if hi.hi_key == removed && freeitem.is_none() {
            freeitem = Some(i);
        }
        perturb >>= PERTURB_SHIFT;
    }
}

/// Print the efficiency of hashtable lookups. Only does something in a C build
/// with `HT_DEBUG`, which this port does not have.
#[unsafe(no_mangle)]
pub extern "C" fn hash_debug_results() {}

/// Add (empty) item for key `key` to hashtable `ht`.
///
/// `key` must be contained in the new item (see `hashitem_T`). Returns OK, or
/// FAIL (with an internal error) if the key is already present.
///
/// # Safety
/// `ht` must be an initialized table; `key` a NUL-terminated string that lives
/// as long as the item.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_add(ht: *mut hashtab_T, key: *mut c_char) -> c_int {
    // SAFETY: NUL-terminated (caller).
    let hash = unsafe { hash_hash(key) };
    // SAFETY: as above.
    let len = unsafe { core::ffi::CStr::from_ptr(key) }.count_bytes();
    // SAFETY: as above.
    let hi = unsafe { hash_lookup(ht, key, len, hash) };
    // SAFETY: a slot of the table.
    if !item_empty(unsafe { &*hi }) {
        let fmt = c"E685: Internal error: hash_add(): duplicate key \"%s\"";
        // SAFETY: a static message string.
        let msg = unsafe { gettext(fmt.as_ptr()) };
        // SAFETY: a format that takes one string, `key`.
        unsafe { siemsg(msg, key) };
        return FAIL as c_int;
    }
    // SAFETY: an empty slot from hash_lookup() for this key.
    unsafe { hash_add_item(ht, hi, key, hash) };
    OK as c_int
}

/// Add item `hi` for key `key` to hashtable `ht`.
///
/// `hi` must have been obtained through `hash_lookup()` and point to an empty
/// item; `hash` is the precomputed hash of `key`.
///
/// # Safety
/// As described; `ht` must be an initialized table.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_add_item(
    ht: *mut hashtab_T,
    hi: *mut hashitem_T,
    key: *mut c_char,
    hash: hash_T,
) {
    // SAFETY: initialized (caller).
    unsafe { (*ht).ht_used += 1 };
    // SAFETY: as above.
    unsafe { (*ht).ht_changed += 1 };
    // SAFETY: a slot of the table (caller).
    if unsafe { (*hi).hi_key }.is_null() {
        // SAFETY: as above.
        unsafe { (*ht).ht_filled += 1 };
    }
    // SAFETY: as above.
    unsafe {
        hi.write(hashitem_T {
            hi_hash: hash,
            hi_key: key,
        })
    };

    // When the space gets low may resize the array.
    // SAFETY: as above.
    unsafe { hash_may_resize(ht, 0) };
}

/// Remove item `hi` from hashtable `ht`. The caller frees the item itself.
///
/// # Safety
/// `ht` must be an initialized table and `hi` one of its used slots.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_remove(ht: *mut hashtab_T, hi: *mut hashitem_T) {
    // SAFETY: initialized (caller).
    unsafe { (*ht).ht_used -= 1 };
    // SAFETY: as above.
    unsafe { (*ht).ht_changed += 1 };
    // SAFETY: a slot of the table (caller).
    unsafe { (*hi).hi_key = key_removed() };
    // SAFETY: as above.
    unsafe { hash_may_resize(ht, 0) };
}

/// Lock hashtable (prevent changes in ht_array). Don't use this when items are
/// to be added! Must call `hash_unlock()` later.
///
/// # Safety
/// `ht` must be an initialized table.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_lock(ht: *mut hashtab_T) {
    // SAFETY: initialized (caller).
    unsafe { (*ht).ht_locked += 1 };
}

/// Unlock hashtable (allow changes in ht_array again). The table is resized
/// (shrunk) when necessary. This must balance a call to `hash_lock()`.
///
/// # Safety
/// `ht` must be an initialized table.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_unlock(ht: *mut hashtab_T) {
    // SAFETY: initialized (caller).
    unsafe { (*ht).ht_locked -= 1 };
    // SAFETY: as above.
    unsafe { hash_may_resize(ht, 0) };
}

/// Resize hashtable (new size can be given or automatically computed).
///
/// `minitems`: minimum number of items the new table should hold. If zero,
/// the new size depends on the items in use: shrink when there is too much
/// empty space, grow when there is not enough. (Every caller passes 0.)
///
/// # Safety
/// `ht` must be an initialized table.
unsafe fn hash_may_resize(ht: *mut hashtab_T, minitems: usize) {
    // SAFETY: initialized (caller).
    let t = unsafe { &mut *ht };
    // Don't resize a locked table.
    if t.ht_locked > 0 {
        return;
    }
    let small: *mut hashitem_T = (&raw mut t.ht_smallarray).cast();
    let oldsize = t.ht_mask + 1;
    let minsize = if minitems == 0 {
        // Return quickly for small tables with at least two NULL items.
        // NULL items are required for the lookup to decide a key isn't there.
        if t.ht_filled < SMALL - 1 && t.ht_array == small {
            return;
        }
        // Grow or refill the array when it's more than 2/3 full (including
        // removed items, so that they get cleaned up). Shrink the array when
        // it's less than 1/5 full. When growing it is at least 1/4 full (avoids
        // repeated grow-shrink operations).
        if t.ht_filled * 3 < oldsize * 2 && t.ht_used > oldsize / 5 {
            return;
        }
        if t.ht_used > 1000 {
            t.ht_used * 2 // it's big, don't make too much room
        } else {
            t.ht_used * 4 // make plenty of room
        }
    } else {
        // Use specified size; the array is up to 2/3 full.
        (minitems.max(t.ht_used) * 3).div_ceil(2)
    };

    let mut newsize = SMALL;
    while newsize < minsize {
        // make sure it's always a power of 2
        newsize <<= 1;
        assert!(newsize != 0);
    }

    let newarray_is_small = newsize == SMALL;
    if !newarray_is_small && newsize == oldsize && t.ht_filled * 3 < oldsize * 2 {
        // The hashtab is already at the desired size, and there are not too
        // many removed items, bail out.
        return;
    }

    // Make sure that the old and new arrays do not overlap, so that copying is
    // possible. (C copied the small array only when it is reused; copying it
    // whenever it is the old array gives the same result and keeps `oldarray`
    // apart from `*ht`.)
    let used = t.ht_used;
    let old_is_small = t.ht_array == small;
    let temparray = t.ht_smallarray;
    let oldarray: &[hashitem_T] = if old_is_small {
        &temparray
    } else {
        // SAFETY: a heap array of `oldsize` items, separate from `*ht`.
        unsafe { core::slice::from_raw_parts(t.ht_array, oldsize) }
    };
    let newarray: *mut hashitem_T = if newarray_is_small {
        t.ht_smallarray = [hashitem_T {
            hi_hash: 0,
            hi_key: null_mut(),
        }; SMALL];
        small
    } else {
        // SAFETY: xcalloc() never returns NULL and zeroes the items.
        unsafe { xcalloc(newsize, size_of::<hashitem_T>()) }.cast()
    };
    // SAFETY: `newarray` holds `newsize` items and does not overlap `oldarray`.
    let new = unsafe { core::slice::from_raw_parts_mut(newarray, newsize) };

    // Move all the items from the old array to the new one, placing them in
    // the right spot. The new array won't have any removed items, thus this is
    // also a cleanup action.
    let newmask = newsize - 1;
    let mut todo = used;
    for olditem in oldarray {
        if todo == 0 {
            break;
        }
        if item_empty(olditem) {
            continue;
        }
        // The algorithm to find the spot to add the item is identical to the
        // algorithm to find an item in hash_lookup(). But we only need to search
        // for a NULL key, thus it's simpler.
        let mut newi = olditem.hi_hash & newmask;
        if !new[newi].hi_key.is_null() {
            let mut perturb = olditem.hi_hash;
            loop {
                newi = newi.wrapping_mul(5).wrapping_add(perturb).wrapping_add(1);
                if new[newi & newmask].hi_key.is_null() {
                    newi &= newmask;
                    break;
                }
                perturb >>= PERTURB_SHIFT;
            }
        }
        new[newi] = *olditem;
        todo -= 1;
    }
    if !old_is_small {
        // SAFETY: the old heap array, not used after this.
        unsafe { xfree(t.ht_array.cast()) };
    }
    t.ht_array = newarray;
    t.ht_mask = newmask;
    t.ht_filled = t.ht_used;
    t.ht_changed += 1;
}

/// Get the hash number for a NUL-terminated key: `hash * 101 + byte` over the
/// bytes, starting from the first byte.
///
/// # Safety
/// `key` must be a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_hash(key: *const c_char) -> hash_T {
    // SAFETY: NUL-terminated (caller).
    let bytes = unsafe { core::ffi::CStr::from_ptr(key) }.to_bytes();
    hash_bytes(bytes)
}

/// Get the hash number for a key that is not NUL-terminated.
///
/// # Safety
/// `key` must point to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hash_hash_len(key: *const c_char, len: usize) -> hash_T {
    if len == 0 {
        return 0;
    }
    // SAFETY: `key` holds `len > 0` bytes (caller).
    let bytes = unsafe { core::slice::from_raw_parts(key.cast::<u8>(), len) };
    hash_bytes(bytes)
}

/// A simplistic algorithm that appears to do very well (suggested by George
/// Reilly). 0 for no bytes.
fn hash_bytes(bytes: &[u8]) -> hash_T {
    let Some((&first, rest)) = bytes.split_first() else {
        return 0;
    };
    rest.iter().fold(hash_T::from(first), |hash, &b| {
        hash.wrapping_mul(101).wrapping_add(hash_T::from(b))
    })
}

/// `HI_KEY_REMOVED`, for tests: LuaJIT's FFI cannot take the address of a global.
#[unsafe(no_mangle)]
pub extern "C" fn _hash_key_removed() -> *const c_char {
    key_removed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_values() {
        assert_eq!(hash_bytes(b""), 0);
        assert_eq!(hash_bytes(b"a"), 97);
        assert_eq!(hash_bytes(b"ab"), 9895);
        assert_eq!(hash_bytes(b"abc"), 999494);
        assert_eq!(hash_bytes(b"hello world"), 15158221009488680268);
    }
}
