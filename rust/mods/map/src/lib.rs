//! Rust port of `src/nvim/map.c` (plus the `map_key_impl.c.h` and
//! `map_value_impl.c.h` templates it instantiates). See foundry/RULES.md and the
//! map design note in foundry/plans/wave3.md.
//!
//! The hash maps and sets are open-addressing tables (from khash) whose
//! structs stay owned by C (`Set_T`, `Map_T_U` from map_defs.h, via bindgen).
//! Rust views them through the `#[repr(C)]` [`SetRaw`] and [`MapRaw`], which are
//! asserted at compile time to have the bindgen layout. The code is one generic
//! core over raw pointers ([`find_bucket`], [`get`], [`rehash`], [`put`],
//! [`delete`], [`map_ref`], [`map_put_ref`], [`map_del`]); the key types
//! implement [`MhKey`] with the C hash and equality functions, bit for bit, and
//! the value types implement [`MapValue`] with the C `value_init_*` constants.
//!
//! The C names (`mh_get_int`, `map_put_ref_uint64_t_ptr_t`, ...) are
//! monomorphic shims emitted by `mh_key_impl!` and `map_value_impl!`: one per
//! C function (98 in all), each a single call into the generic core. Their C
//! prototypes keep coming from the `MH_DECLS`/`KEY_DECLS`/`MAP_DECLS` macros in
//! map_defs.h (cbindgen does not expand macros, so map.rs.h only lists
//! mh_realloc, mh_clear and pmap_del2). Each shim is type-checked at compile
//! time against the bindgen declaration of its map_defs.h prototype, and
//! records its C prototype for foundry/bin/abi-check
//! ([`nvim_sys::c_abi_entry!`]).
//!
//! Only the Linux code is here (plan Q13, `cfg(target_os = "linux")`): on other
//! systems `hash_path_t`/`equal_path_t` case-fold and skip drive letters, and
//! map.c stays in C behind `#ifndef __linux__`.
#![cfg(target_os = "linux")]

use core::ffi::{c_char, c_int, c_void};
use core::mem::{align_of, offset_of, size_of};
use core::ptr;

use nvim_sys::map::MH_TOMBSTONE;
use nvim_sys::{
    ColorItem, ColorKey, HlAttrs, HlEntry, MAXPATHL, MHPutStatus, MTDamage, MTDamagePair,
    Map_cstr_t_ptr_t, Map_int_StcClick, MapHash, Set_int, StcClick, StcClicks, cstr_t, path_t,
    ptr_t,
};

type MHPutStatusT = MHPutStatus::Type;

/// `Set(T)`: `{ MapHash h; T *keys; }`.
#[repr(C)]
pub struct SetRaw<K> {
    pub h: MapHash,
    pub keys: *mut K,
}

/// `Map(T, U)`: `{ Set(T) set; U *values; }`.
#[repr(C)]
pub struct MapRaw<K, V> {
    pub set: SetRaw<K>,
    pub values: *mut V,
}

/// A key type: the C `hash_T` and `equal_T` of map.c / map_defs.h.
///
/// `cstr_t` and `path_t` are the same Rust type with different hashes, so the
/// key is named by a marker type and the stored type is [`MhKey::K`].
pub trait MhKey {
    type K: Copy;
    /// `hash_T(key)`.
    ///
    /// # Safety
    /// Pointer keys must point to what the C hash reads (a C string).
    unsafe fn hash(key: Self::K) -> u32;
    /// `equal_T(a, b)`.
    ///
    /// # Safety
    /// As [`MhKey::hash`], for both keys.
    unsafe fn equal(a: Self::K, b: Self::K) -> bool;
}

/// A value type: `value_init_U`, what a new or missing entry reads as.
pub trait MapValue: Copy {
    const INIT: Self;
}

/// map.c `hash_uint64_t`: `(uint32_t)(k >> 33 ^ k ^ k << 11)`.
#[inline]
fn hash_u64(k: u64) -> u32 {
    ((k >> 33) ^ k ^ (k << 11)) as u32
}

/// `int` keys: `hash_int(x)` is `(uint32_t)x`.
pub enum IntKey {}
impl MhKey for IntKey {
    type K = c_int;
    #[inline]
    unsafe fn hash(key: c_int) -> u32 {
        key as u32
    }
    #[inline]
    unsafe fn equal(a: c_int, b: c_int) -> bool {
        a == b
    }
}

/// `uint32_t` keys: the identity hash.
pub enum U32Key {}
impl MhKey for U32Key {
    type K = u32;
    #[inline]
    unsafe fn hash(key: u32) -> u32 {
        key
    }
    #[inline]
    unsafe fn equal(a: u32, b: u32) -> bool {
        a == b
    }
}

/// `uint64_t` keys.
pub enum U64Key {}
impl MhKey for U64Key {
    type K = u64;
    #[inline]
    unsafe fn hash(key: u64) -> u32 {
        hash_u64(key)
    }
    #[inline]
    unsafe fn equal(a: u64, b: u64) -> bool {
        a == b
    }
}

/// `int64_t` keys: hashed as `(uint64_t)key`.
pub enum I64Key {}
impl MhKey for I64Key {
    type K = i64;
    #[inline]
    unsafe fn hash(key: i64) -> u32 {
        hash_u64(key as u64)
    }
    #[inline]
    unsafe fn equal(a: i64, b: i64) -> bool {
        a == b
    }
}

/// `ptr_t` keys: the address as a `uint64_t` (`ARCH_64`).
pub enum PtrKey {}
impl MhKey for PtrKey {
    type K = ptr_t;
    #[inline]
    unsafe fn hash(key: ptr_t) -> u32 {
        hash_u64(key.addr() as u64)
    }
    #[inline]
    unsafe fn equal(a: ptr_t, b: ptr_t) -> bool {
        a.addr() as u64 == b.addr() as u64
    }
}

/// `cstr_t` keys: `h * 31 + byte` up to the NUL, compared with `strequal`.
pub enum CstrKey {}
impl MhKey for CstrKey {
    type K = cstr_t;
    #[inline]
    unsafe fn hash(s: cstr_t) -> u32 {
        let mut h: u32 = 0;
        let mut i = 0;
        loop {
            // SAFETY: s is a NUL-terminated string (caller), and i stops at its NUL.
            let c = unsafe { *s.wrapping_add(i) };
            if c == 0 {
                break;
            }
            h = (h << 5).wrapping_sub(h).wrapping_add(u32::from(c as u8));
            i += 1;
        }
        h
    }
    #[inline]
    unsafe fn equal(a: cstr_t, b: cstr_t) -> bool {
        // SAFETY: strequal accepts NULL or NUL-terminated strings (caller).
        unsafe { nvim_sys::strequal(a, b) }
    }
}

/// Unix `vim_ispathsep` (and `vim_ispathsep_nocolon`, which is the same there).
#[inline]
fn is_pathsep(c: c_char) -> bool {
    c as u8 == b'/'
}

/// `path_t` keys. Linux only (plan Q13): no drive letter, no case folding.
pub enum PathKey {}
impl MhKey for PathKey {
    type K = path_t;
    /// `hash_path_t`: hashes `path_fold_char` of each character, and ignores a
    /// single trailing separator (one that is not the first character and does
    /// not follow another separator), as `path_cmp` does.
    #[inline]
    unsafe fn hash(mut p: path_t) -> u32 {
        let mut h: u32 = 0;
        let start = p;
        let mut len: c_int = 0;
        loop {
            // SAFETY: p points into the NUL-terminated key (caller); the loop
            // stops at its NUL and advances one character at a time.
            let c0 = unsafe { *p };
            if c0 == 0 {
                break;
            }
            // SAFETY: p[0] is not NUL, so p[1] is still inside the string.
            let next_is_nul = unsafe { *p.wrapping_add(1) } == 0;
            if is_pathsep(c0) && next_is_nul && start != p {
                // SAFETY: p != start, so p[-1] is inside the string.
                let prev = unsafe { *p.wrapping_sub(1) };
                if !is_pathsep(prev) {
                    break;
                }
            }
            // SAFETY: p is a valid position in a NUL-terminated string, len a local.
            let c = unsafe { nvim_sys::path_fold_char(false, p, &raw mut len) };
            h = (h << 5).wrapping_sub(h).wrapping_add(c as u32);
            // len is the length of the character at p (>= 1, within the string).
            p = p.wrapping_add(len as usize);
        }
        h
    }
    /// `equal_path_t`: `path_cmp(false, a, b, MAXPATHL) == 0`.
    #[inline]
    unsafe fn equal(a: path_t, b: path_t) -> bool {
        if a == b {
            return true;
        }
        if a.is_null() || b.is_null() {
            return false;
        }
        // SAFETY: both are non-NULL NUL-terminated strings (caller).
        unsafe { nvim_sys::path_cmp(false, a, b, MAXPATHL as usize) == 0 }
    }
}

/// `String` keys: map_defs.h `hash_String`/`equal_String` (size, embedded NULs).
pub enum StringKey {}
impl MhKey for StringKey {
    type K = nvim_sys::String;
    #[inline]
    unsafe fn hash(key: nvim_sys::String) -> u32 {
        // SAFETY: key.data is readable for key.size bytes (caller).
        unsafe { nvim_sys::map::hash_string(key) }
    }
    #[inline]
    unsafe fn equal(a: nvim_sys::String, b: nvim_sys::String) -> bool {
        // SAFETY: both are readable for their size (caller).
        unsafe { nvim_sys::map::equal_string(a, b) }
    }
}

// HlEntry and ColorKey are hashed and compared as raw bytes over sizeof, as in
// C (`memcmp`). Reading the bytes of a Rust value is only sound if the struct
// has no padding: check that each size is the sum of its fields.
const _: () = assert!(size_of::<HlAttrs>() == size_of::<[i32; 8]>() + size_of::<[i16; 2]>());
const _: () = assert!(size_of::<HlEntry>() == size_of::<HlAttrs>() + size_of::<[c_int; 4]>());
const _: () = assert!(size_of::<ColorKey>() == size_of::<[c_int; 2]>());

/// Views a padding-free `#[repr(C)]` value as its bytes.
///
/// # Safety
/// `T` must have no padding bytes (checked above for the two key types).
#[inline]
unsafe fn bytes_of<T>(v: &T) -> &[u8] {
    // SAFETY: v is a valid T of size_of::<T>() initialised bytes (no padding).
    unsafe { core::slice::from_raw_parts(ptr::from_ref(v).cast::<u8>(), size_of::<T>()) }
}

/// map.c `hash_HlEntry`/`hash_ColorKey`: `h * 31 + byte` over the struct bytes.
#[inline]
fn hash_bytes(data: &[u8]) -> u32 {
    let mut h: u32 = 0;
    for &b in data {
        h = (h << 5).wrapping_sub(h).wrapping_add(u32::from(b));
    }
    h
}

/// `HlEntry` keys (raw bytes).
pub enum HlEntryKey {}
impl MhKey for HlEntryKey {
    type K = HlEntry;
    #[inline]
    unsafe fn hash(key: HlEntry) -> u32 {
        // SAFETY: HlEntry has no padding (asserted above).
        hash_bytes(unsafe { bytes_of(&key) })
    }
    #[inline]
    unsafe fn equal(a: HlEntry, b: HlEntry) -> bool {
        // SAFETY: HlEntry has no padding (asserted above).
        let a = unsafe { bytes_of(&a) };
        // SAFETY: as above.
        let b = unsafe { bytes_of(&b) };
        a == b
    }
}

/// `ColorKey` keys (raw bytes).
pub enum ColorKeyKey {}
impl MhKey for ColorKeyKey {
    type K = ColorKey;
    #[inline]
    unsafe fn hash(key: ColorKey) -> u32 {
        // SAFETY: ColorKey has no padding (asserted above).
        hash_bytes(unsafe { bytes_of(&key) })
    }
    #[inline]
    unsafe fn equal(a: ColorKey, b: ColorKey) -> bool {
        // SAFETY: ColorKey has no padding (asserted above).
        let a = unsafe { bytes_of(&a) };
        // SAFETY: as above.
        let b = unsafe { bytes_of(&b) };
        a == b
    }
}

impl MapValue for c_int {
    const INIT: Self = 0;
}
impl MapValue for ptr_t {
    const INIT: Self = ptr::null_mut();
}
impl MapValue for u32 {
    const INIT: Self = 0;
}
impl MapValue for i64 {
    const INIT: Self = 0;
}
impl MapValue for nvim_sys::String {
    /// `STRING_INIT`.
    const INIT: Self = nvim_sys::String {
        data: ptr::null_mut(),
        size: 0,
    };
}
impl MapValue for ColorItem {
    /// `COLOR_ITEM_INITIALIZER`: the ids are -1.
    const INIT: Self = ColorItem {
        attr_id: -1,
        link_id: -1,
        version: -1,
        is_default: false,
        link_global: false,
    };
}
/// `MTDAMAGE_INIT`.
const MTDAMAGE_INIT: MTDamage = MTDamage {
    old: ptr::null_mut(),
    new: ptr::null_mut(),
    old_i: 0,
    new_i: 0,
};
impl MapValue for MTDamagePair {
    /// `MTDAMAGE_PAIR_INIT`.
    const INIT: Self = MTDamagePair {
        start: MTDAMAGE_INIT,
        end: MTDAMAGE_INIT,
    };
}
impl MapValue for StcClick {
    /// `{ 0 }`.
    const INIT: Self = StcClick {
        def: ptr::null_mut(),
        size: 0,
    };
}
/// `MAPHASH_INIT`.
const MAPHASH_INIT: MapHash = MapHash {
    n_buckets: 0,
    size: 0,
    n_occupied: 0,
    upper_bound: 0,
    n_keys: 0,
    keys_capacity: 0,
    hash: ptr::null_mut(),
};
impl MapValue for StcClicks {
    /// `{ 0 }`: an empty `Map(int, StcClick)`.
    const INIT: Self = Map_int_StcClick {
        set: Set_int {
            h: MAPHASH_INIT,
            keys: ptr::null_mut(),
        },
        values: ptr::null_mut(),
    };
}

/// `UPPER_FILL`.
const UPPER_FILL: f64 = 0.77;

/// Calls libc `abort()` where C does (internal inconsistency, RULES 4).
fn abort() -> ! {
    // SAFETY: abort takes no arguments and never returns.
    unsafe { nvim_sys::abort() }
}

/// Reads `p[i]`.
///
/// # Safety
/// `p` must be valid for reads of more than `i` elements.
#[inline]
unsafe fn rd<T: Copy>(p: *const T, i: u32) -> T {
    // SAFETY: p[i] is in bounds (caller).
    unsafe { *p.wrapping_add(i as usize) }
}

/// Writes `p[i] = v`.
///
/// # Safety
/// `p` must be valid for writes of more than `i` elements.
#[inline]
unsafe fn wr<T>(p: *mut T, i: u32, v: T) {
    // SAFETY: p[i] is in bounds (caller).
    unsafe { *p.wrapping_add(i as usize) = v }
}

/// `mh_find_bucket_T`: the bucket to get or put `key`. `set->h.hash` must
/// already be allocated.
///
/// Returns the bucket index, or `MH_TOMBSTONE` if not found and `put` is false.
/// When not found and `put` is true, the bucket is empty or deleted and is the
/// place to put the key; otherwise `hash[rv] - 1` is the index into keys[].
///
/// # Safety
/// `set` must be a valid set with allocated buckets, and `key` a valid key.
#[inline]
pub unsafe fn find_bucket<T: MhKey>(set: &SetRaw<T::K>, key: T::K, put: bool) -> u32 {
    let h = &set.h;
    let mut step: u32 = 0;
    let mask = h.n_buckets.wrapping_sub(1);
    // SAFETY: the key is valid for its hash (caller).
    let k = unsafe { T::hash(key) };
    let mut i = k & mask;
    let last = i;
    let mut site = if put { last } else { MH_TOMBSTONE };
    loop {
        // SAFETY: i <= mask < n_buckets.
        let b = unsafe { rd(h.hash, i) };
        if b == 0 {
            break;
        }
        if b == MH_TOMBSTONE {
            if site == last {
                site = i;
            }
        } else {
            // SAFETY: a used bucket holds keys[] index + 1, below n_keys.
            let stored = unsafe { rd(set.keys, b - 1) };
            // SAFETY: stored keys and the query key are valid keys (caller).
            if unsafe { T::equal(stored, key) } {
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

/// `mh_get_T`: the index into keys[] if found, `MH_TOMBSTONE` otherwise.
///
/// # Safety
/// `set` must be a valid set, and `key` a valid key.
#[inline]
pub unsafe fn get<T: MhKey>(set: &SetRaw<T::K>, key: T::K) -> u32 {
    if set.h.n_buckets == 0 {
        return MH_TOMBSTONE;
    }
    // SAFETY: set is valid and has buckets (caller).
    let idx = unsafe { find_bucket::<T>(set, key, false) };
    if idx != MH_TOMBSTONE {
        // SAFETY: idx is a used bucket returned by find_bucket.
        unsafe { rd(set.h.hash, idx) - 1 }
    } else {
        MH_TOMBSTONE
    }
}

/// `mh_rehash_T`: rebuilds the buckets from keys[]. `set->h.hash` must be
/// allocated and empty.
///
/// # Safety
/// `set` must be a valid set.
#[inline]
pub unsafe fn rehash<T: MhKey>(set: &mut SetRaw<T::K>) {
    let mut k: u32 = 0;
    while k < set.h.n_keys {
        // SAFETY: k < n_keys, so keys[k] is a stored key.
        let key = unsafe { rd(set.keys, k) };
        // SAFETY: set is valid and has buckets.
        let idx = unsafe { find_bucket::<T>(set, key, true) };
        // there must be tombstones when we do a rehash
        // SAFETY: with put = true, find_bucket returns a bucket index.
        if unsafe { rd(set.h.hash, idx) } != 0 {
            abort();
        }
        // SAFETY: as above.
        unsafe { wr(set.h.hash, idx, k + 1) };
        k += 1;
    }
    set.h.size = set.h.n_keys;
    set.h.n_occupied = set.h.n_keys;
}

/// `mh_put_T`: puts a key, or finds the existing one. Allocates or grows the
/// buckets and keys[] as needed. `*new` tells whether the key was already
/// there and, if not, whether keys[] was reallocated.
///
/// Returns the keys[] index.
///
/// # Safety
/// `set` must be a valid set, and `key` a valid key.
#[inline]
pub unsafe fn put<T: MhKey>(set: &mut SetRaw<T::K>, key: T::K, new: &mut MHPutStatusT) -> u32 {
    // Might rehash ahead of time if "key" already existed. But it was
    // going to happen soon anyway.
    if set.h.n_occupied >= set.h.upper_bound {
        // If we likely were to resize soon, do it now to avoid extra rehash
        // TODO(bfredl): we never shrink. but maybe that's fine
        if f64::from(set.h.size) >= f64::from(set.h.upper_bound) * 0.9 {
            // SAFETY: set.h is a valid MapHash whose hash is NULL or allocated.
            unsafe { mh_realloc(&raw mut set.h, set.h.n_buckets.wrapping_add(1)) };
        } else {
            // Just a lot of tombstones from deleted items, start all over again
            // SAFETY: the bucket array holds n_buckets u32s.
            unsafe { ptr::write_bytes(set.h.hash, 0, set.h.n_buckets as usize) };
            set.h.size = 0;
            set.h.n_occupied = 0;
        }
        // SAFETY: set is valid, with empty buckets.
        unsafe { rehash::<T>(set) };
    }

    // SAFETY: set is valid and has buckets.
    let idx = unsafe { find_bucket::<T>(set, key, true) };
    // SAFETY: with put = true, idx is a bucket index.
    let b = unsafe { rd(set.h.hash, idx) };

    if b.wrapping_add(1) <= 1 {
        set.h.size = set.h.size.wrapping_add(1);
        if b == 0 {
            set.h.n_occupied = set.h.n_occupied.wrapping_add(1);
        }

        let pos = set.h.n_keys;
        set.h.n_keys = pos.wrapping_add(1);
        if pos >= set.h.keys_capacity {
            set.h.keys_capacity = set.h.keys_capacity.wrapping_mul(2).max(8);
            let bytes = set.h.keys_capacity as usize * size_of::<T::K>();
            // SAFETY: keys is NULL or an xmalloc'd block.
            let keys = unsafe { nvim_sys::xrealloc(set.keys.cast::<c_void>(), bytes) };
            set.keys = keys.cast::<T::K>();
            *new = MHPutStatus::kMHNewKeyRealloc;
        } else {
            *new = MHPutStatus::kMHNewKeyDidFit;
        }
        // SAFETY: pos < keys_capacity.
        unsafe { wr(set.keys, pos, key) };
        // SAFETY: idx is a bucket index.
        unsafe { wr(set.h.hash, idx, pos + 1) };
        pos
    } else {
        *new = MHPutStatus::kMHExisting;
        let pos = b - 1;
        // SAFETY: pos is a stored key index.
        let stored = unsafe { rd(set.keys, pos) };
        // SAFETY: both keys are valid (caller).
        if !unsafe { T::equal(stored, key) } {
            abort();
        }
        pos
    }
}

/// `mh_delete_T`: deletes `*key` if found. `*key` becomes the key that was in
/// the set. The last key moves into the hole (swap-with-last), so keys[] stays
/// dense.
///
/// Returns the index the key had in keys[], or `MH_TOMBSTONE` if not found.
///
/// # Safety
/// `set` must be a valid set, and `key` a valid key.
#[inline]
pub unsafe fn delete<T: MhKey>(set: &mut SetRaw<T::K>, key: &mut T::K) -> u32 {
    if set.h.size == 0 {
        return MH_TOMBSTONE;
    }
    // SAFETY: set is valid and has buckets (size > 0).
    let idx = unsafe { find_bucket::<T>(set, *key, false) };
    if idx == MH_TOMBSTONE {
        return MH_TOMBSTONE;
    }
    // SAFETY: idx is a used bucket.
    let k = unsafe { rd(set.h.hash, idx) } - 1;
    // SAFETY: as above.
    unsafe { wr(set.h.hash, idx, MH_TOMBSTONE) };

    set.h.n_keys = set.h.n_keys.wrapping_sub(1);
    let last = set.h.n_keys;
    // SAFETY: k is a stored key index.
    *key = unsafe { rd(set.keys, k) };
    set.h.size = set.h.size.wrapping_sub(1);
    if last != k {
        // SAFETY: last was the index of the last stored key.
        let moved = unsafe { rd(set.keys, last) };
        // SAFETY: set is valid and has buckets.
        let idx2 = unsafe { find_bucket::<T>(set, moved, false) };
        // C reads hash[idx2] even when idx2 is MH_TOMBSTONE (out of bounds); the
        // set is inconsistent then, so abort without reading it.
        // SAFETY: idx2 is a bucket index when it is not MH_TOMBSTONE.
        if idx2 == MH_TOMBSTONE || unsafe { rd(set.h.hash, idx2) } != last + 1 {
            abort();
        }
        // SAFETY: idx2 is a used bucket.
        unsafe { wr(set.h.hash, idx2, k + 1) };
        // SAFETY: k is a stored key index.
        unsafe { wr(set.keys, k, moved) };
    }
    k
}

/// `map_ref_T_U`: a pointer to the value of `key`, or NULL if it is missing.
///
/// # Safety
/// `map` must be a valid map, `key` a valid key; `key_alloc` is NULL or writable.
#[inline]
pub unsafe fn map_ref<T: MhKey, V>(
    map: &mut MapRaw<T::K, V>,
    key: T::K,
    key_alloc: *mut *mut T::K,
) -> *mut V {
    // SAFETY: map is valid (caller).
    let k = unsafe { get::<T>(&map.set, key) };
    if k == MH_TOMBSTONE {
        return ptr::null_mut();
    }
    if !key_alloc.is_null() {
        // SAFETY: key_alloc is writable (caller).
        unsafe { *key_alloc = map.set.keys.wrapping_add(k as usize) };
    }
    map.values.wrapping_add(k as usize)
}

/// `map_put_ref_T_U`: a pointer to the value of `key`, inserting it (with
/// `value_init_U`) if it is missing.
///
/// # Safety
/// `map` must be a valid map, `key` a valid key; `key_alloc` and `new_item`
/// are NULL or writable.
#[inline]
pub unsafe fn map_put_ref<T: MhKey, V: MapValue>(
    map: &mut MapRaw<T::K, V>,
    key: T::K,
    key_alloc: *mut *mut T::K,
    new_item: *mut bool,
) -> *mut V {
    let mut status: MHPutStatusT = MHPutStatus::kMHExisting;
    // SAFETY: map is valid (caller).
    let k = unsafe { put::<T>(&mut map.set, key, &mut status) };
    if status != MHPutStatus::kMHExisting {
        if status == MHPutStatus::kMHNewKeyRealloc {
            let bytes = map.set.h.keys_capacity as usize * size_of::<V>();
            // SAFETY: values is NULL or an xmalloc'd block.
            let values = unsafe { nvim_sys::xrealloc(map.values.cast::<c_void>(), bytes) };
            map.values = values.cast::<V>();
        }
        // SAFETY: k < keys_capacity.
        unsafe { wr(map.values, k, V::INIT) };
    }
    if !new_item.is_null() {
        // SAFETY: new_item is writable (caller).
        unsafe { *new_item = status != MHPutStatus::kMHExisting };
    }
    if !key_alloc.is_null() {
        // SAFETY: key_alloc is writable (caller).
        unsafe { *key_alloc = map.set.keys.wrapping_add(k as usize) };
    }
    map.values.wrapping_add(k as usize)
}

/// `map_del_T_U`: deletes `key` and returns its value (`value_init_U` if it was
/// missing). The stored key goes to `*key_alloc`. The last value moves into
/// the hole, as the key does.
///
/// # Safety
/// `map` must be a valid map, `key` a valid key; `key_alloc` is NULL or writable.
#[inline]
pub unsafe fn map_del<T: MhKey, V: MapValue>(
    map: &mut MapRaw<T::K, V>,
    mut key: T::K,
    key_alloc: *mut T::K,
) -> V {
    // SAFETY: map is valid (caller).
    let k = unsafe { delete::<T>(&mut map.set, &mut key) };
    if k == MH_TOMBSTONE {
        return V::INIT;
    }

    if !key_alloc.is_null() {
        // SAFETY: key_alloc is writable (caller).
        unsafe { *key_alloc = key };
    }
    // SAFETY: k was a stored value index.
    let rv = unsafe { rd(map.values, k) };
    let n_keys = map.set.h.n_keys;
    if k != n_keys {
        // SAFETY: n_keys is the old last index, still inside the values array.
        let moved = unsafe { rd(map.values, n_keys) };
        // SAFETY: k is inside the values array.
        unsafe { wr(map.values, k, moved) };
    }
    rv
}

/// h->hash must either be NULL or an already valid pointer
///
/// # Safety
/// `h` must point to a valid `MapHash`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mh_realloc(h: *mut MapHash, n_min_buckets: u32) {
    // SAFETY: h is valid (caller) and not otherwise referenced during this call.
    let h = unsafe { &mut *h };
    // SAFETY: hash is NULL or xmalloc'd (caller).
    unsafe { nvim_sys::xfree(h.hash.cast::<c_void>()) };
    let mut n_buckets = if n_min_buckets < 16 {
        16
    } else {
        n_min_buckets
    };
    // roundup32
    n_buckets = n_buckets.wrapping_sub(1);
    n_buckets |= n_buckets >> 1;
    n_buckets |= n_buckets >> 2;
    n_buckets |= n_buckets >> 4;
    n_buckets |= n_buckets >> 8;
    n_buckets |= n_buckets >> 16;
    n_buckets = n_buckets.wrapping_add(1);
    // sets all buckets to EMPTY
    // SAFETY: xcalloc returns zeroed memory for n_buckets u32s (or exits).
    h.hash = unsafe { nvim_sys::xcalloc(n_buckets as usize, size_of::<u32>()) }.cast::<u32>();
    h.size = 0;
    h.n_occupied = 0;
    h.n_buckets = n_buckets;
    h.upper_bound = (f64::from(n_buckets) * UPPER_FILL + 0.5) as u32;
}

/// # Safety
/// `h` must point to a valid `MapHash`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mh_clear(h: *mut MapHash) {
    // SAFETY: h is valid (caller) and not otherwise referenced during this call.
    let h = unsafe { &mut *h };
    if !h.hash.is_null() {
        // SAFETY: the bucket array holds n_buckets u32s.
        unsafe { ptr::write_bytes(h.hash, 0, h.n_buckets as usize) };
        h.size = 0;
        h.n_occupied = 0;
        h.n_keys = 0;
    }
}

/// Deletes a key:value pair from a string:pointer map, and frees the
/// storage of both key and value.
///
/// # Safety
/// `map` must point to a valid map whose keys and values were xmalloc'd.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pmap_del2(map: *mut Map_cstr_t_ptr_t, key: *const c_char) {
    let mut key_alloc: cstr_t = ptr::null();
    // SAFETY: Map_cstr_t_ptr_t has the MapRaw layout (asserted below); map is
    // valid (caller) and not otherwise referenced during this call.
    let map = unsafe { &mut *map.cast::<MapRaw<cstr_t, ptr_t>>() };
    // SAFETY: key is a NUL-terminated string (caller).
    let val = unsafe { map_del::<CstrKey, ptr_t>(map, key, &raw mut key_alloc) };
    // SAFETY: the key was allocated with xmalloc (caller); NULL is fine.
    unsafe { nvim_sys::xfree(key_alloc.cast_mut().cast::<c_void>()) };
    // SAFETY: the value was allocated with xmalloc (caller); NULL is fine.
    unsafe { nvim_sys::xfree(val) };
}

nvim_sys::c_abi_entry!(
    "nvim/map_defs.h",
    "void mh_realloc(MapHash *h, uint32_t n_min_buckets)"
);
nvim_sys::c_abi_entry!("nvim/map_defs.h", "void mh_clear(MapHash *h)");
nvim_sys::c_abi_entry!(
    "nvim/map_defs.h",
    "void pmap_del2(Map_cstr_t_ptr_t *map, const char *key)"
);

/// Layer 1 shims for key type `$T` (C name), marker `$M` and bindgen set type
/// `$S`: the five `KEY_DECLS(T)` functions, with their C names. Each one is
/// checked against the bindgen declaration of its map_defs.h prototype, and
/// recorded for abi-check.
macro_rules! mh_key_impl {
    ($T:ident, $M:ty, $S:ident;
     $find:ident, $get:ident, $rehash:ident, $put:ident, $delete:ident) => {
        const _: () = {
            type R = SetRaw<<$M as MhKey>::K>;
            assert!(size_of::<R>() == size_of::<nvim_sys::$S>());
            assert!(align_of::<R>() == align_of::<nvim_sys::$S>());
            assert!(offset_of!(R, h) == offset_of!(nvim_sys::$S, h));
            assert!(offset_of!(R, keys) == offset_of!(nvim_sys::$S, keys));
        };

        /// # Safety
        /// `set` must point to a valid set with allocated buckets.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $find(
            set: *mut nvim_sys::$S,
            key: <$M as MhKey>::K,
            put: bool,
        ) -> u32 {
            // SAFETY: Set_T has the SetRaw layout (asserted); set is valid (caller).
            let set = unsafe { &*set.cast::<SetRaw<<$M as MhKey>::K>>() };
            // SAFETY: set has buckets and key is valid (caller).
            unsafe { find_bucket::<$M>(set, key, put) }
        }

        /// # Safety
        /// `set` must point to a valid set.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $get(set: *mut nvim_sys::$S, key: <$M as MhKey>::K) -> u32 {
            // SAFETY: as in the find_bucket shim.
            let set = unsafe { &*set.cast::<SetRaw<<$M as MhKey>::K>>() };
            // SAFETY: key is valid (caller).
            unsafe { get::<$M>(set, key) }
        }

        /// # Safety
        /// `set` must point to a valid set with allocated, empty buckets.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $rehash(set: *mut nvim_sys::$S) {
            // SAFETY: as in the find_bucket shim; nothing else refers to the set.
            let set = unsafe { &mut *set.cast::<SetRaw<<$M as MhKey>::K>>() };
            // SAFETY: the buckets are allocated and empty (caller).
            unsafe { rehash::<$M>(set) }
        }

        /// # Safety
        /// `set` must point to a valid set, `new` to writable memory.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $put(
            set: *mut nvim_sys::$S,
            key: <$M as MhKey>::K,
            new: *mut MHPutStatusT,
        ) -> u32 {
            // SAFETY: as in the rehash shim.
            let set = unsafe { &mut *set.cast::<SetRaw<<$M as MhKey>::K>>() };
            // SAFETY: new is writable (caller).
            let new = unsafe { &mut *new };
            // SAFETY: key is valid (caller).
            unsafe { put::<$M>(set, key, new) }
        }

        /// # Safety
        /// `set` must point to a valid set, `key` to a valid writable key.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $delete(
            set: *mut nvim_sys::$S,
            key: *mut <$M as MhKey>::K,
        ) -> u32 {
            // SAFETY: as in the rehash shim.
            let set = unsafe { &mut *set.cast::<SetRaw<<$M as MhKey>::K>>() };
            // SAFETY: key is a valid, writable key (caller).
            let key = unsafe { &mut *key };
            // SAFETY: key is valid.
            unsafe { delete::<$M>(set, key) }
        }

        const _: unsafe extern "C" fn(*mut nvim_sys::$S, <$M as MhKey>::K, bool) -> u32 =
            nvim_sys::$find;
        const _: unsafe extern "C" fn(*mut nvim_sys::$S, <$M as MhKey>::K) -> u32 = nvim_sys::$get;
        const _: unsafe extern "C" fn(*mut nvim_sys::$S) = nvim_sys::$rehash;
        const _: unsafe extern "C" fn(
            *mut nvim_sys::$S,
            <$M as MhKey>::K,
            *mut MHPutStatusT,
        ) -> u32 = nvim_sys::$put;
        const _: unsafe extern "C" fn(*mut nvim_sys::$S, *mut <$M as MhKey>::K) -> u32 =
            nvim_sys::$delete;

        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!(
                "uint32_t ",
                stringify!($find),
                "(",
                stringify!($S),
                " *set, ",
                stringify!($T),
                " key, bool put)"
            )
        );
        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!(
                "uint32_t ",
                stringify!($get),
                "(",
                stringify!($S),
                " *set, ",
                stringify!($T),
                " key)"
            )
        );
        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!("void ", stringify!($rehash), "(", stringify!($S), " *set)")
        );
        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!(
                "uint32_t ",
                stringify!($put),
                "(",
                stringify!($S),
                " *set, ",
                stringify!($T),
                " key, MHPutStatus *new)"
            )
        );
        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!(
                "uint32_t ",
                stringify!($delete),
                "(",
                stringify!($S),
                " *set, ",
                stringify!($T),
                " *key)"
            )
        );
    };
}

/// Layer 2 shims for `Map(T, U)`: key `$T` (C name) with marker `$M`, value
/// `$U` (C name) with Rust type `$V`, bindgen map type `$MT`: the three
/// `MAP_DECLS(T, U)` functions, checked and recorded as in `mh_key_impl!`.
macro_rules! map_value_impl {
    ($T:ident, $M:ty, $U:ident, $V:ty, $MT:ident; $ref_:ident, $put_ref:ident, $del:ident) => {
        const _: () = {
            type R = MapRaw<<$M as MhKey>::K, $V>;
            assert!(size_of::<R>() == size_of::<nvim_sys::$MT>());
            assert!(align_of::<R>() == align_of::<nvim_sys::$MT>());
            assert!(offset_of!(R, set) == offset_of!(nvim_sys::$MT, set));
            assert!(offset_of!(R, values) == offset_of!(nvim_sys::$MT, values));
        };

        /// # Safety
        /// `map` must point to a valid map; `key_alloc` is NULL or writable.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $ref_(
            map: *mut nvim_sys::$MT,
            key: <$M as MhKey>::K,
            key_alloc: *mut *mut <$M as MhKey>::K,
        ) -> *mut $V {
            // SAFETY: Map_T_U has the MapRaw layout (asserted); map is valid
            // (caller) and nothing else refers to it during the call.
            let map = unsafe { &mut *map.cast::<MapRaw<<$M as MhKey>::K, $V>>() };
            // SAFETY: key is valid; key_alloc is NULL or writable (caller).
            unsafe { map_ref::<$M, $V>(map, key, key_alloc) }
        }

        /// # Safety
        /// `map` must point to a valid map; `key_alloc` and `new_item` are NULL
        /// or writable.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $put_ref(
            map: *mut nvim_sys::$MT,
            key: <$M as MhKey>::K,
            key_alloc: *mut *mut <$M as MhKey>::K,
            new_item: *mut bool,
        ) -> *mut $V {
            // SAFETY: as in the map_ref shim.
            let map = unsafe { &mut *map.cast::<MapRaw<<$M as MhKey>::K, $V>>() };
            // SAFETY: key is valid; key_alloc and new_item are NULL or writable.
            unsafe { map_put_ref::<$M, $V>(map, key, key_alloc, new_item) }
        }

        /// # Safety
        /// `map` must point to a valid map; `key_alloc` is NULL or writable.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $del(
            map: *mut nvim_sys::$MT,
            key: <$M as MhKey>::K,
            key_alloc: *mut <$M as MhKey>::K,
        ) -> $V {
            // SAFETY: as in the map_ref shim.
            let map = unsafe { &mut *map.cast::<MapRaw<<$M as MhKey>::K, $V>>() };
            // SAFETY: key is valid; key_alloc is NULL or writable (caller).
            unsafe { map_del::<$M, $V>(map, key, key_alloc) }
        }

        const _: unsafe extern "C" fn(
            *mut nvim_sys::$MT,
            <$M as MhKey>::K,
            *mut *mut <$M as MhKey>::K,
        ) -> *mut $V = nvim_sys::$ref_;
        const _: unsafe extern "C" fn(
            *mut nvim_sys::$MT,
            <$M as MhKey>::K,
            *mut *mut <$M as MhKey>::K,
            *mut bool,
        ) -> *mut $V = nvim_sys::$put_ref;
        const _: unsafe extern "C" fn(
            *mut nvim_sys::$MT,
            <$M as MhKey>::K,
            *mut <$M as MhKey>::K,
        ) -> $V = nvim_sys::$del;

        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!(
                stringify!($U),
                " *",
                stringify!($ref_),
                "(",
                stringify!($MT),
                " *map, ",
                stringify!($T),
                " key, ",
                stringify!($T),
                " **key_alloc)"
            )
        );
        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!(
                stringify!($U),
                " *",
                stringify!($put_ref),
                "(",
                stringify!($MT),
                " *map, ",
                stringify!($T),
                " key, ",
                stringify!($T),
                " **key_alloc, bool *new_item)"
            )
        );
        nvim_sys::c_abi_entry!(
            "nvim/map_defs.h",
            concat!(
                stringify!($U),
                " ",
                stringify!($del),
                "(",
                stringify!($MT),
                " *map, ",
                stringify!($T),
                " key, ",
                stringify!($T),
                " *key_alloc)"
            )
        );
    };
}

// The instantiations of map.c, in its order.
mh_key_impl!(int, IntKey, Set_int;
    mh_find_bucket_int, mh_get_int, mh_rehash_int, mh_put_int, mh_delete_int);
map_value_impl!(int, IntKey, ptr_t, ptr_t, Map_int_ptr_t;
    map_ref_int_ptr_t, map_put_ref_int_ptr_t, map_del_int_ptr_t);
map_value_impl!(int, IntKey, String, nvim_sys::String, Map_int_String;
    map_ref_int_String, map_put_ref_int_String, map_del_int_String);
map_value_impl!(int, IntKey, StcClick, StcClick, Map_int_StcClick;
    map_ref_int_StcClick, map_put_ref_int_StcClick, map_del_int_StcClick);
map_value_impl!(int, IntKey, StcClicks, StcClicks, Map_int_StcClicks;
    map_ref_int_StcClicks, map_put_ref_int_StcClicks, map_del_int_StcClicks);

mh_key_impl!(ptr_t, PtrKey, Set_ptr_t;
    mh_find_bucket_ptr_t, mh_get_ptr_t, mh_rehash_ptr_t, mh_put_ptr_t, mh_delete_ptr_t);
map_value_impl!(ptr_t, PtrKey, ptr_t, ptr_t, Map_ptr_t_ptr_t;
    map_ref_ptr_t_ptr_t, map_put_ref_ptr_t_ptr_t, map_del_ptr_t_ptr_t);

mh_key_impl!(cstr_t, CstrKey, Set_cstr_t;
    mh_find_bucket_cstr_t, mh_get_cstr_t, mh_rehash_cstr_t, mh_put_cstr_t, mh_delete_cstr_t);
map_value_impl!(cstr_t, CstrKey, ptr_t, ptr_t, Map_cstr_t_ptr_t;
    map_ref_cstr_t_ptr_t, map_put_ref_cstr_t_ptr_t, map_del_cstr_t_ptr_t);
map_value_impl!(cstr_t, CstrKey, int, c_int, Map_cstr_t_int;
    map_ref_cstr_t_int, map_put_ref_cstr_t_int, map_del_cstr_t_int);

mh_key_impl!(path_t, PathKey, Set_path_t;
    mh_find_bucket_path_t, mh_get_path_t, mh_rehash_path_t, mh_put_path_t, mh_delete_path_t);

mh_key_impl!(String, StringKey, Set_String;
    mh_find_bucket_String, mh_get_String, mh_rehash_String, mh_put_String, mh_delete_String);
map_value_impl!(String, StringKey, int, c_int, Map_String_int;
    map_ref_String_int, map_put_ref_String_int, map_del_String_int);

mh_key_impl!(uint32_t, U32Key, Set_uint32_t;
    mh_find_bucket_uint32_t, mh_get_uint32_t, mh_rehash_uint32_t, mh_put_uint32_t,
    mh_delete_uint32_t);
map_value_impl!(uint32_t, U32Key, ptr_t, ptr_t, Map_uint32_t_ptr_t;
    map_ref_uint32_t_ptr_t, map_put_ref_uint32_t_ptr_t, map_del_uint32_t_ptr_t);
map_value_impl!(uint32_t, U32Key, uint32_t, u32, Map_uint32_t_uint32_t;
    map_ref_uint32_t_uint32_t, map_put_ref_uint32_t_uint32_t, map_del_uint32_t_uint32_t);

mh_key_impl!(uint64_t, U64Key, Set_uint64_t;
    mh_find_bucket_uint64_t, mh_get_uint64_t, mh_rehash_uint64_t, mh_put_uint64_t,
    mh_delete_uint64_t);
map_value_impl!(uint64_t, U64Key, ptr_t, ptr_t, Map_uint64_t_ptr_t;
    map_ref_uint64_t_ptr_t, map_put_ref_uint64_t_ptr_t, map_del_uint64_t_ptr_t);
map_value_impl!(uint64_t, U64Key, int, c_int, Map_uint64_t_int;
    map_ref_uint64_t_int, map_put_ref_uint64_t_int, map_del_uint64_t_int);
map_value_impl!(uint64_t, U64Key, MTDamagePair, MTDamagePair, Map_uint64_t_MTDamagePair;
    map_ref_uint64_t_MTDamagePair, map_put_ref_uint64_t_MTDamagePair,
    map_del_uint64_t_MTDamagePair);

mh_key_impl!(int64_t, I64Key, Set_int64_t;
    mh_find_bucket_int64_t, mh_get_int64_t, mh_rehash_int64_t, mh_put_int64_t,
    mh_delete_int64_t);
map_value_impl!(int64_t, I64Key, ptr_t, ptr_t, Map_int64_t_ptr_t;
    map_ref_int64_t_ptr_t, map_put_ref_int64_t_ptr_t, map_del_int64_t_ptr_t);
map_value_impl!(int64_t, I64Key, int64_t, i64, Map_int64_t_int64_t;
    map_ref_int64_t_int64_t, map_put_ref_int64_t_int64_t, map_del_int64_t_int64_t);

mh_key_impl!(HlEntry, HlEntryKey, Set_HlEntry;
    mh_find_bucket_HlEntry, mh_get_HlEntry, mh_rehash_HlEntry, mh_put_HlEntry,
    mh_delete_HlEntry);

mh_key_impl!(ColorKey, ColorKeyKey, Set_ColorKey;
    mh_find_bucket_ColorKey, mh_get_ColorKey, mh_rehash_ColorKey, mh_put_ColorKey,
    mh_delete_ColorKey);
map_value_impl!(ColorKey, ColorKeyKey, ColorItem, ColorItem, Map_ColorKey_ColorItem;
    map_ref_ColorKey_ColorItem, map_put_ref_ColorKey_ColorItem, map_del_ColorKey_ColorItem);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes() {
        assert_eq!(hash_u64(0), 0);
        assert_eq!(hash_u64(1), 1 ^ (1 << 11));
        assert_eq!(
            hash_u64(1 << 40),
            ((1u64 << 7) ^ (1 << 40) ^ (1 << 51)) as u32
        );
        // SAFETY: a NUL-terminated literal.
        let h = unsafe { CstrKey::hash(c"ab".as_ptr()) };
        assert_eq!(h, 97 * 31 + 98);
        assert_eq!(hash_bytes(&[1, 2]), 33);
    }
}
