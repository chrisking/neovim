//! Rust port of `src/nvim/map_glyph_cache.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/map_glyph_cache.rs.h (cbindgen), which
//! map_defs.h includes.
//!
//! A specialized `Set(glyph)` (`MH_DECLS(glyph, char, String)` in map_defs.h)
//! where interned strings are stored in a compact, NUL-separated char array.
//! `String` lookup keys don't need to be NUL terminated, but they must not
//! contain embedded NULs. Keys read from `set->keys` are always NUL
//! terminated, so the "index" of a key is its byte offset in keys[] (grid.c
//! stores it in every `schar_T`), and `strlen` gives it back. Offsets never
//! change on rehash: buckets store `offset + 1`. There is no delete.
//!
//! The bucket layer (`MapHash`, `mh_realloc`) is shared with map.c (C on
//! non-Linux, rust/mods/map on Linux), so `mh_realloc` is called by its C name.

use core::ffi::{CStr, c_char, c_void};
use core::ptr;

use nvim_sys::map::{MH_TOMBSTONE, equal_string, hash_string};
use nvim_sys::{MHPutStatus, MapHash, Set_glyph};

/// `String` (renamed for cbindgen, which must print `String`).
type NvimString = nvim_sys::String;
/// `MHPutStatus` (renamed for cbindgen).
type MHPutStatusT = MHPutStatus::Type;

/// Calls libc `abort()` where C does (RULES 4).
fn abort() -> ! {
    // SAFETY: abort takes no arguments and never returns.
    unsafe { nvim_sys::abort() }
}

/// Reads bucket `i`.
///
/// # Safety
/// `h.hash` must have more than `i` buckets.
#[inline]
unsafe fn bucket(h: &MapHash, i: u32) -> u32 {
    // SAFETY: bucket i is in bounds (caller).
    unsafe { *h.hash.wrapping_add(i as usize) }
}

/// Writes bucket `i`.
///
/// # Safety
/// As [`bucket`].
#[inline]
unsafe fn set_bucket(h: &mut MapHash, i: u32, v: u32) {
    // SAFETY: bucket i is in bounds (caller).
    unsafe { *h.hash.wrapping_add(i as usize) = v }
}

/// `cstr_as_string(&set->keys[k])`: the NUL-terminated key at byte offset `k`.
///
/// # Safety
/// `keys + k` must be the start of a NUL-terminated key.
#[inline]
unsafe fn key_at(keys: *mut c_char, k: u32) -> NvimString {
    let data = keys.wrapping_add(k as usize);
    // SAFETY: the key is NUL terminated (caller).
    let size = unsafe { CStr::from_ptr(data) }.count_bytes();
    NvimString { data, size }
}

/// # Safety
/// `set` must point to a valid glyph set with allocated buckets; `key.data`
/// must be readable for `key.size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mh_find_bucket_glyph(
    set: *mut Set_glyph,
    key: NvimString,
    put: bool,
) -> u32 {
    // SAFETY: set is valid (caller) and not written during this call.
    let set = unsafe { &*set };
    let h = &set.h;
    let mut step: u32 = 0;
    let mask = h.n_buckets.wrapping_sub(1);
    // SAFETY: key is readable (caller).
    let k = unsafe { hash_string(key) };
    let mut i = k & mask;
    let last = i;
    let mut site = if put { last } else { MH_TOMBSTONE };
    loop {
        // SAFETY: i <= mask < n_buckets.
        let b = unsafe { bucket(h, i) };
        if b == 0 {
            break;
        }
        if b == MH_TOMBSTONE {
            if site == last {
                site = i;
            }
        } else {
            // SAFETY: a used bucket holds a key offset + 1.
            let stored = unsafe { key_at(set.keys, b - 1) };
            // SAFETY: both strings are readable for their size.
            if unsafe { equal_string(stored, key) } {
                return i;
            }
        }
        step = step.wrapping_add(1);
        i = i.wrapping_add(step) & mask;
        if i == last {
            abort();
        }
    }
    if site == last {
        site = i;
    }
    site
}

/// @return index into set->keys if found, MH_TOMBSTONE otherwise
///
/// # Safety
/// As [`mh_find_bucket_glyph`], except that the buckets may be unallocated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mh_get_glyph(set: *mut Set_glyph, key: NvimString) -> u32 {
    // SAFETY: set is valid (caller).
    let h = unsafe { &(*set).h };
    if h.n_buckets == 0 {
        return MH_TOMBSTONE;
    }
    // SAFETY: set is valid and has buckets; key is readable (caller).
    let idx = unsafe { mh_find_bucket_glyph(set, key, false) };
    if idx != MH_TOMBSTONE {
        // SAFETY: idx is a used bucket.
        unsafe { bucket(h, idx) - 1 }
    } else {
        MH_TOMBSTONE
    }
}

/// # Safety
/// `set` must point to a valid glyph set with allocated, empty buckets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mh_rehash_glyph(set: *mut Set_glyph) {
    // assume the format of set->keys, i e NUL terminated strings
    let mut k: u32 = 0;
    // SAFETY: set is valid (caller); n_keys is re-read every time, as in C.
    while k < unsafe { (*set).h.n_keys } {
        // SAFETY: set is valid.
        let keys = unsafe { (*set).keys };
        // SAFETY: k is the offset of a stored key.
        let key = unsafe { key_at(keys, k) };
        // SAFETY: set is valid and has buckets.
        let idx = unsafe { mh_find_bucket_glyph(set, key, true) };
        // SAFETY: set is valid; no other reference to it is live.
        let h = unsafe { &mut (*set).h };
        // there must be tombstones when we do a rehash
        // SAFETY: with put = true, idx is a bucket index.
        if unsafe { bucket(h, idx) } != 0 {
            abort();
        }
        // SAFETY: as above.
        unsafe { set_bucket(h, idx, k + 1) };
        k = k.wrapping_add(key.size as u32 + 1);
    }
    // SAFETY: set is valid; no other reference to it is live.
    let h = unsafe { &mut (*set).h };
    h.size = h.n_keys;
    h.n_occupied = h.n_keys;
}

/// # Safety
/// `set` must point to a valid glyph set, `new` to writable memory; `key.data`
/// must be readable for `key.size` bytes and have no NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mh_put_glyph(
    set: *mut Set_glyph,
    key: NvimString,
    new: *mut MHPutStatusT,
) -> u32 {
    // SAFETY: set is valid (caller).
    let h = unsafe { &raw mut (*set).h };
    // Might rehash ahead of time if "key" already existed. But it was
    // going to happen soon anyway.
    // SAFETY: h is valid; no other reference to it is live.
    let hr = unsafe { &*h };
    let (n_occupied, upper_bound, n_buckets) = (hr.n_occupied, hr.upper_bound, hr.n_buckets);
    if n_occupied >= upper_bound {
        // SAFETY: h is valid and its hash is NULL or allocated.
        unsafe { nvim_sys::mh_realloc(h, n_buckets.wrapping_add(1)) };
        // SAFETY: set is valid, with empty buckets.
        unsafe { mh_rehash_glyph(set) };
    }

    // SAFETY: set is valid and has buckets; key is readable (caller).
    let idx = unsafe { mh_find_bucket_glyph(set, key, true) };

    // SAFETY: set is valid (caller) and nothing else refers to it from here on.
    let set = unsafe { &mut *set };
    // SAFETY: new is writable (caller).
    let new = unsafe { &mut *new };
    let h = &mut set.h;
    // SAFETY: with put = true, idx is a bucket index.
    let b = unsafe { bucket(h, idx) };
    if b.wrapping_add(1) <= 1 {
        h.size = h.size.wrapping_add(1);
        h.n_occupied = h.n_occupied.wrapping_add(1);

        let size = key.size as u32 + 1; // NUL takes space
        let pos = h.n_keys;
        h.n_keys = h.n_keys.wrapping_add(size);
        if h.n_keys > h.keys_capacity {
            h.keys_capacity = h.keys_capacity.wrapping_mul(2).max(64);
            let old = set.keys.cast::<c_void>();
            // SAFETY: keys is NULL or an xmalloc'd block.
            let keys = unsafe { nvim_sys::xrealloc(old, h.keys_capacity as usize) };
            set.keys = keys.cast::<c_char>();
            *new = MHPutStatus::kMHNewKeyRealloc;
        } else {
            *new = MHPutStatus::kMHNewKeyDidFit;
        }
        let dst = set.keys.wrapping_add(pos as usize);
        if key.size > 0 {
            // SAFETY: keys has room for pos + key.size + 1 bytes (one doubling
            // is enough for the short glyph keys, as in C); key.data is
            // readable for key.size bytes and does not overlap keys[].
            unsafe { ptr::copy_nonoverlapping(key.data, dst, key.size) };
        }
        // SAFETY: as above.
        unsafe { *dst.wrapping_add(key.size) = 0 };
        // SAFETY: idx is a bucket index.
        unsafe { set_bucket(&mut set.h, idx, pos + 1) };
        pos
    } else {
        *new = MHPutStatus::kMHExisting;
        let pos = b - 1;
        // SAFETY: pos is the offset of a stored key.
        let stored = unsafe { key_at(set.keys, pos) };
        // SAFETY: both strings are readable for their size.
        assert!(unsafe { equal_string(stored, key) });
        pos
    }
}

// map_defs.h declares these four with MH_DECLS(glyph, char, String); abi-check
// compares the table of map_defs.h prototypes (see rust/mods/map) with it.
nvim_sys::c_abi_entry!(
    "nvim/map_defs.h",
    "uint32_t mh_find_bucket_glyph(Set_glyph *set, String key, bool put)"
);
nvim_sys::c_abi_entry!(
    "nvim/map_defs.h",
    "uint32_t mh_get_glyph(Set_glyph *set, String key)"
);
nvim_sys::c_abi_entry!("nvim/map_defs.h", "void mh_rehash_glyph(Set_glyph *set)");
nvim_sys::c_abi_entry!(
    "nvim/map_defs.h",
    "uint32_t mh_put_glyph(Set_glyph *set, String key, MHPutStatus *new)"
);
