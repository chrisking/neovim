//! Rust port of `src/nvim/msgpack_rpc/packer.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/msgpack_rpc/packer.rs.h (cbindgen).
//!
//! Byte-for-byte the C encoder, including its size quirks (str8/bin8 only
//! below 255 bytes, uint64 from 0x10000000), with one deliberate fix: ext8
//! values carry their length byte (#23, foundry/DIVERGENCE.md).
//!
//! `PackerBuffer` stays a C struct whose `packer_flush` callback may move the
//! buffer, so no Rust reference to it is held across a flush. Every write
//! into a `PackerBuffer` is bounds-checked against `endptr`: where the C code
//! would write past the end (a caller breaking the MPACK_ITEM_SIZE contract),
//! this aborts instead of corrupting memory.

use core::ffi::{c_char, c_void};
use nvim_sys::{
    Array, Integer, LuaRef, MPACK_ITEM_SIZE, Object, ObjectType, PackerBuffer, String,
    api_free_luaref, handle_T, nlua_funcref_str, xfree, xmalloc, xrealloc,
};

/// Nvim's `String` and `ObjectType` under names cbindgen maps back to the C
/// names (rust/cbindgen.toml), because it would print `struct String` and
/// the enum module's `Type`.
type NvimString = String;
type ObjectTypeT = ObjectType::Type;

/// LUA_NOREF from lauxlib.h.
const LUA_NOREF: LuaRef = -2;
/// EXT_OBJECT_TYPE_SHIFT (api/private/defs.h).
const EXT_OBJECT_TYPE_SHIFT: ObjectType::Type = ObjectType::kObjectTypeBuffer;

/// Appends `bytes` at `*b` and advances it (the unchecked `mpack_w*`
/// helpers, for the `char **` entry points that know no buffer end).
///
/// # Safety
/// `b` is valid and `*b` has room for `bytes.len()` bytes.
unsafe fn w(b: *mut *mut c_char, bytes: &[u8]) {
    // SAFETY: `b` is valid (caller contract).
    let p = unsafe { &mut *b };
    // SAFETY: `*p` has room for `bytes.len()` bytes (caller contract).
    let dst = unsafe { core::slice::from_raw_parts_mut(p.cast::<u8>(), bytes.len()) };
    dst.copy_from_slice(bytes);
    // SAFETY: stays within (or one past) the room checked by the caller.
    *p = unsafe { p.add(bytes.len()) };
}

/// The unused tail `ptr..endptr` of `packer`.
///
/// # Safety
/// `packer` is a valid PackerBuffer; nothing else accesses its tail while
/// the slice lives (in particular, no flush).
unsafe fn free_space<'a>(packer: *mut PackerBuffer) -> &'a mut [u8] {
    // SAFETY: valid buffer (caller contract).
    let b = unsafe { &*packer };
    // SAFETY: ptr and endptr are in one allocation with ptr <= endptr.
    let len = unsafe { b.endptr.offset_from(b.ptr) } as usize;
    // SAFETY: ptr..endptr is writable memory of the buffer.
    unsafe { core::slice::from_raw_parts_mut(b.ptr.cast::<u8>(), len) }
}

/// Bytes left in `packer`.
///
/// # Safety
/// `packer` is a valid PackerBuffer.
unsafe fn remaining(packer: *mut PackerBuffer) -> usize {
    // SAFETY: caller contract; the slice is dropped at once.
    unsafe { free_space(packer) }.len()
}

/// Moves `packer.ptr` forward by `n`.
///
/// # Safety
/// `packer` is valid and `n <= remaining(packer)`.
unsafe fn advance(packer: *mut PackerBuffer, n: usize) {
    // SAFETY: valid buffer, no other reference held (caller contract).
    let b = unsafe { &mut *packer };
    // SAFETY: n <= remaining (caller contract).
    b.ptr = unsafe { b.ptr.add(n) };
}

/// Appends `bytes` to `packer` (bounds-checked).
///
/// # Safety
/// `packer` is a valid PackerBuffer.
unsafe fn put(packer: *mut PackerBuffer, bytes: &[u8]) {
    // SAFETY: valid buffer (caller contract); the slice ends before advance.
    let space = unsafe { free_space(packer) };
    // C writes past the end here; abort instead of corrupting memory.
    assert!(bytes.len() <= space.len(), "msgpack packer: buffer overrun");
    space[..bytes.len()].copy_from_slice(bytes);
    // SAFETY: checked just above.
    unsafe { advance(packer, bytes.len()) };
}

/// The bytes of `mpack_uint(val)` (packer.h): the smallest uint form.
fn uint_bytes(val: u32, out: &mut Vec<u8>) {
    if val > 0xffff {
        out.push(0xce);
        out.extend_from_slice(&val.to_be_bytes());
    } else if val > 0xff {
        out.push(0xcd);
        out.extend_from_slice(&(val as u16).to_be_bytes());
    } else if val > 0x7f {
        out.extend_from_slice(&[0xcc, val as u8]);
    } else {
        out.push(val as u8);
    }
}

/// `mpack_array`/`mpack_map` header bytes (packer.h).
fn container_header(fix: u8, w16: u8, w32: u8, len: u32, out: &mut Vec<u8>) {
    if len < 0x10 {
        out.push(fix | len as u8);
    } else if len < 0x10000 {
        out.push(w16);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(w32);
        out.extend_from_slice(&len.to_be_bytes());
    }
}

fn uint64_bytes(i: u64, out: &mut Vec<u8>) {
    if i > 0xfffffff {
        out.push(0xcf);
        out.extend_from_slice(&i.to_be_bytes());
    } else {
        uint_bytes(i as u32, out);
    }
}

fn integer_bytes(i: Integer, out: &mut Vec<u8>) {
    if i >= 0 {
        uint64_bytes(i as u64, out);
    } else if i < -0x8000_0000 {
        out.push(0xd3);
        out.extend_from_slice(&i.to_be_bytes());
    } else if i < -0x8000 {
        out.push(0xd2);
        out.extend_from_slice(&(i as u32).to_be_bytes());
    } else if i < -0x80 {
        out.push(0xd1);
        out.extend_from_slice(&(i as u16).to_be_bytes());
    } else if i < -0x20 {
        out.extend_from_slice(&[0xd0, i as u8]);
    } else {
        out.push(i as u8);
    }
}

/// Header of a str (`str = true`) or bin value of `len` bytes, or None if
/// the length does not fit (C aborts).
fn str_header(len: usize, str: bool, out: &mut Vec<u8>) -> Option<()> {
    if str && len < 32 {
        out.push(0xa0 | len as u8);
    } else if len < 0xff {
        out.extend_from_slice(&[if str { 0xd9 } else { 0xc4 }, len as u8]);
    } else if len < 0xffff {
        out.push(if str { 0xda } else { 0xc5 });
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else if len < 0xffff_ffff {
        out.push(if str { 0xdb } else { 0xc6 });
        out.extend_from_slice(&(len as u32).to_be_bytes());
    } else {
        return None;
    }
    Some(())
}

/// Header of an ext value with `len` payload bytes, or None if too long.
fn ext_header(len: usize, type_: i8, out: &mut Vec<u8>) -> Option<()> {
    if len == 1 {
        out.push(0xd4);
    } else if len == 2 {
        out.push(0xd5);
    } else if len <= 0xff {
        // ext8 has a one-byte length (the C code left it out: #23).
        out.extend_from_slice(&[0xc7, len as u8]);
    } else if len < 0xffff {
        out.push(0xc8);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else if len < 0xffff_ffff {
        out.push(0xc9);
        out.extend_from_slice(&(len as u32).to_be_bytes());
    } else {
        return None;
    }
    out.push(type_ as u8);
    Some(())
}

/// Bytes of a buffer/window/tabpage handle (`mpack_handle`).
fn handle_bytes(type_: ObjectType::Type, handle: handle_T, out: &mut Vec<u8>) {
    let exttype = type_.wrapping_sub(EXT_OBJECT_TYPE_SHIFT) as u8;
    if (-0x1f..=0x7f).contains(&handle) {
        out.extend_from_slice(&[0xd4, exttype, handle as u8]);
    } else {
        // we want to encode some small negative sentinel like -1. This is
        // handled above
        assert!(handle >= 0, "mpack_handle: negative handle");
        // FAIL: we cannot use fixext 4/8 due to a design error
        // (in theory fixext 2 for handle<=0xff but we don't gain much from it)
        let mut payload = Vec::with_capacity(MPACK_ITEM_SIZE as usize);
        uint_bytes(handle as u32, &mut payload);
        out.extend_from_slice(&[0xc7, payload.len() as u8, exttype]);
        out.extend_from_slice(&payload);
    }
}

/// Flushes `packer` if fewer than 2 * MPACK_ITEM_SIZE bytes are left.
///
/// # Safety
/// `packer` is a valid PackerBuffer with a valid `packer_flush`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_check_buffer(packer: *mut PackerBuffer) {
    // SAFETY: valid buffer (caller contract).
    if unsafe { remaining(packer) } < 2 * MPACK_ITEM_SIZE as usize {
        // SAFETY: valid buffer; the callback may move its memory, and no
        // reference into it is held here.
        let flush = unsafe { (*packer).packer_flush };
        if let Some(flush) = flush {
            // SAFETY: the buffer's own flush callback, given the buffer.
            unsafe { flush(packer) };
        }
    }
}

/// Packs an unsigned integer at `*ptr`.
///
/// # Safety
/// `*ptr` has room for 9 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_uint64(ptr: *mut *mut c_char, i: u64) {
    let mut b = Vec::with_capacity(9);
    uint64_bytes(i, &mut b);
    // SAFETY: caller contract.
    unsafe { w(ptr, &b) };
}

/// Packs a signed integer at `*ptr`.
///
/// # Safety
/// `*ptr` has room for 9 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_integer(ptr: *mut *mut c_char, i: Integer) {
    let mut b = Vec::with_capacity(9);
    integer_bytes(i, &mut b);
    // SAFETY: caller contract.
    unsafe { w(ptr, &b) };
}

/// Packs a double at `*ptr`.
///
/// # Safety
/// `*ptr` has room for 9 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_float8(ptr: *mut *mut c_char, i: f64) {
    let mut b = [0u8; 9];
    b[0] = 0xcb;
    b[1..].copy_from_slice(&i.to_be_bytes());
    // SAFETY: caller contract.
    unsafe { w(ptr, &b) };
}

/// # Safety
/// `packer` is valid with room for a header; `data` holds `len` bytes.
unsafe fn str_or_bin(data: *const c_char, len: usize, str: bool, packer: *mut PackerBuffer) {
    let mut h = Vec::with_capacity(5);
    if str_header(len, str, &mut h).is_none() {
        std::process::abort();
    }
    // SAFETY: caller contract.
    unsafe { put(packer, &h) };
    // SAFETY: caller contract.
    unsafe { mpack_raw(data, len, packer) };
}

/// Packs `str` as a msgpack str.
///
/// # Safety
/// `packer` is a valid PackerBuffer; `str.data` holds `str.size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_str(str: NvimString, packer: *mut PackerBuffer) {
    // SAFETY: caller contract.
    unsafe { str_or_bin(str.data, str.size, true, packer) };
}

/// Packs `str` as msgpack bin.
///
/// # Safety
/// As [`mpack_str`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_bin(str: NvimString, packer: *mut PackerBuffer) {
    // SAFETY: caller contract.
    unsafe { str_or_bin(str.data, str.size, false, packer) };
}

/// Copies `len` raw bytes into `packer`, flushing as needed.
///
/// # Safety
/// `packer` is a valid PackerBuffer; `data` holds `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_raw(data: *const c_char, len: usize, packer: *mut PackerBuffer) {
    if len > 0 {
        // SAFETY: `data` holds `len` bytes (caller contract).
        let src = unsafe { core::slice::from_raw_parts(data.cast::<u8>(), len) };
        let mut pos = 0;
        while pos < len {
            // SAFETY: valid buffer; the slice ends before the flush below.
            let space = unsafe { free_space(packer) };
            let to_copy = (len - pos).min(space.len());
            space[..to_copy].copy_from_slice(&src[pos..pos + to_copy]);
            // SAFETY: to_copy <= remaining.
            unsafe { advance(packer, to_copy) };
            pos += to_copy;

            if pos < len {
                // SAFETY: valid buffer.
                let flush = unsafe { (*packer).packer_flush };
                if let Some(flush) = flush {
                    // SAFETY: the buffer's own callback; no references held.
                    unsafe { flush(packer) };
                }
            }
        }
    }
    // SAFETY: valid buffer.
    unsafe { mpack_check_buffer(packer) };
}

/// Packs an ext value of `type` with `len` payload bytes from `buf`.
///
/// # Safety
/// As [`mpack_raw`]; the buffer has room for the header.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_ext(
    buf: *mut c_char,
    len: usize,
    type_: i8,
    packer: *mut PackerBuffer,
) {
    let mut h = Vec::with_capacity(6);
    if ext_header(len, type_, &mut h).is_none() {
        std::process::abort();
    }
    // SAFETY: caller contract.
    unsafe { put(packer, &h) };
    // SAFETY: caller contract.
    unsafe { mpack_raw(buf, len, packer) };
}

/// Packs a buffer/window/tabpage handle as ext.
///
/// # Safety
/// `packer` is a valid PackerBuffer with room for MPACK_ITEM_SIZE bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_handle(
    type_: ObjectTypeT,
    handle: handle_T,
    packer: *mut PackerBuffer,
) {
    let mut b = Vec::with_capacity(MPACK_ITEM_SIZE as usize);
    handle_bytes(type_, handle, &mut b);
    // SAFETY: caller contract.
    unsafe { put(packer, &b) };
}

/// Packs `obj`.
///
/// # Safety
/// `obj` is a valid Object tree; `packer` a valid PackerBuffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_object(obj: *mut Object, packer: *mut PackerBuffer) {
    // SAFETY: caller contract.
    unsafe { mpack_object_inner(obj, core::ptr::null_mut(), 0, packer) };
}

/// Packs the array `arr`.
///
/// # Safety
/// `arr` holds `size` valid Objects; `packer` is a valid PackerBuffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_object_array(arr: Array, packer: *mut PackerBuffer) {
    let mut h = Vec::with_capacity(5);
    container_header(0x90, 0xdc, 0xdd, arr.size as u32, &mut h);
    // SAFETY: valid buffer.
    unsafe { put(packer, &h) };
    if arr.size > 0 {
        let mut container = Object {
            type_: ObjectType::kObjectTypeArray,
            data: nvim_sys::object__bindgen_ty_1 { array: arr },
        };
        let container_ptr = if arr.size > 1 {
            &raw mut container
        } else {
            core::ptr::null_mut()
        };
        // SAFETY: `arr.items` has at least one item; `container` outlives the call.
        unsafe { mpack_object_inner(arr.items, container_ptr, 1, packer) };
    }
}

/// Packs `current`, then the rest of `container` from `container_idx`.
///
/// # Safety
/// `current` and `container` (NULL or an Array/Dict Object) are valid Object
/// trees; `packer` is a valid PackerBuffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpack_object_inner(
    current: *mut Object,
    container: *mut Object,
    container_idx: usize,
    packer: *mut PackerBuffer,
) {
    // The loop packs "current" and then fetches the next value from
    // "container". "stack" is only used for nested containers.
    let mut stack: Vec<(*mut Object, usize)> = Vec::new();
    let (mut current, mut container, mut container_idx) = (current, container, container_idx);
    let mut b = Vec::with_capacity(MPACK_ITEM_SIZE as usize);

    loop {
        // SAFETY: valid buffer.
        unsafe { mpack_check_buffer(packer) };
        // SAFETY: `current` points to a valid Object, not otherwise
        // referenced during this round.
        let obj = unsafe { &mut *current };
        let type_ = obj.type_;
        b.clear();
        match type_ {
            ObjectType::kObjectTypeLuaRef => {
                // Human-readable hint string (`:map`-style "<Lua …>" string).
                // SAFETY: a LuaRef object holds a luaref.
                let r = unsafe { obj.data.luaref };
                // SAFETY: a valid ref; NULL arena means xmalloc'd.
                let repr = unsafe { nlua_funcref_str(r, core::ptr::null_mut(), true) };
                // SAFETY: frees the ref the object owned.
                unsafe { api_free_luaref(r) };
                obj.data.luaref = LUA_NOREF;
                let size = if repr.is_null() {
                    0
                } else {
                    // SAFETY: a non-null repr is NUL-terminated.
                    unsafe { core::ffi::CStr::from_ptr(repr) }.to_bytes().len()
                };
                // SAFETY: `repr` holds `size` bytes.
                unsafe { mpack_str(String { data: repr, size }, packer) };
                // SAFETY: allocated by nlua_funcref_str.
                unsafe { xfree(repr.cast::<c_void>()) };
            }
            ObjectType::kObjectTypeUnset | ObjectType::kObjectTypeNil => {
                // SAFETY: valid buffer.
                unsafe { put(packer, &[0xc0]) };
            }
            ObjectType::kObjectTypeBoolean => {
                // SAFETY: a Boolean object.
                let v = unsafe { obj.data.boolean };
                // SAFETY: valid buffer.
                unsafe { put(packer, &[0xc2 | u8::from(v)]) };
            }
            ObjectType::kObjectTypeInteger => {
                // SAFETY: an Integer object.
                integer_bytes(unsafe { obj.data.integer }, &mut b);
                // SAFETY: valid buffer.
                unsafe { put(packer, &b) };
            }
            ObjectType::kObjectTypeFloat => {
                // SAFETY: a Float object.
                let f = unsafe { obj.data.floating };
                b.push(0xcb);
                b.extend_from_slice(&f.to_be_bytes());
                // SAFETY: valid buffer.
                unsafe { put(packer, &b) };
            }
            ObjectType::kObjectTypeString => {
                // SAFETY: a String object.
                let s = unsafe { obj.data.string };
                // SAFETY: valid string and buffer.
                unsafe { mpack_str(s, packer) };
            }
            ObjectType::kObjectTypeBuffer
            | ObjectType::kObjectTypeWindow
            | ObjectType::kObjectTypeTabpage => {
                // SAFETY: handles are stored in `integer`.
                let h = unsafe { obj.data.integer } as handle_T;
                // SAFETY: valid buffer.
                unsafe { mpack_handle(type_, h, packer) };
            }
            ObjectType::kObjectTypeDict | ObjectType::kObjectTypeArray => {
                let is_array = type_ == ObjectType::kObjectTypeArray;
                let current_size = if is_array {
                    // SAFETY: an Array object.
                    unsafe { obj.data.array.size }
                } else {
                    // SAFETY: a Dict object.
                    unsafe { obj.data.dict.size }
                };
                if is_array {
                    container_header(0x90, 0xdc, 0xdd, current_size as u32, &mut b);
                } else {
                    container_header(0x80, 0xde, 0xdf, current_size as u32, &mut b);
                }
                // SAFETY: valid buffer.
                unsafe { put(packer, &b) };
                if current_size > 0 {
                    if is_array && current_size == 1 {
                        // SAFETY: the array has one item.
                        current = unsafe { obj.data.array.items };
                        continue;
                    }
                    if !container.is_null() {
                        stack.push((container, container_idx));
                    }
                    container = current;
                    container_idx = 0;
                }
            }
            _ => {}
        }

        if container.is_null() {
            match stack.pop() {
                Some((c, i)) => {
                    container = c;
                    container_idx = i;
                }
                None => break,
            }
        }

        // SAFETY: `container` is a valid Array or Dict Object.
        let cont = unsafe { &*container };
        if cont.type_ == ObjectType::kObjectTypeArray {
            // SAFETY: an Array object.
            let arr = unsafe { cont.data.array };
            // SAFETY: container_idx < arr.size (the container is dropped once
            // its last item is taken).
            current = unsafe { arr.items.add(container_idx) };
            container_idx += 1;
            if container_idx >= arr.size {
                container = core::ptr::null_mut();
            }
        } else {
            // SAFETY: a Dict object.
            let dict = unsafe { cont.data.dict };
            // SAFETY: container_idx < dict.size, as for arrays.
            let it = unsafe { dict.items.add(container_idx) };
            container_idx += 1;
            // SAFETY: valid buffer.
            unsafe { mpack_check_buffer(packer) };
            // SAFETY: `it` is a valid key/value pair.
            let key = unsafe { (*it).key };
            // SAFETY: valid key string and buffer.
            unsafe { mpack_str(key, packer) };
            // SAFETY: `it` is valid; its value lives as long as the dict.
            current = unsafe { &raw mut (*it).value };
            if container_idx >= dict.size {
                container = core::ptr::null_mut();
            }
        }
    }
}

/// A growable PackerBuffer in xmalloc'd memory (see packer_take_string).
#[unsafe(no_mangle)]
pub extern "C" fn packer_string_buffer() -> PackerBuffer {
    let initial_size = 64; // must be larger than SHADA_MPACK_FREE_SPACE
    // SAFETY: xmalloc returns at least `initial_size` bytes or exits.
    let alloc = unsafe { xmalloc(initial_size) }.cast::<c_char>();
    PackerBuffer {
        startptr: alloc,
        ptr: alloc,
        // SAFETY: one past the end of the allocation.
        endptr: unsafe { alloc.add(initial_size) },
        anydata: core::ptr::null_mut(),
        anyint: 0,
        packer_flush: Some(flush_string_buffer),
    }
}

/// Doubles the capacity of a string buffer.
unsafe extern "C" fn flush_string_buffer(buffer: *mut PackerBuffer) {
    // SAFETY: a valid buffer from packer_string_buffer, not otherwise
    // referenced during the flush.
    let b = unsafe { &mut *buffer };
    // SAFETY: start <= ptr <= end within one xmalloc'd block.
    let current_capacity = unsafe { b.endptr.offset_from(b.startptr) } as usize;
    let new_capacity = 2 * current_capacity;
    // SAFETY: as above.
    let len = unsafe { b.ptr.offset_from(b.startptr) } as usize;
    // SAFETY: startptr is xmalloc'd; xrealloc returns new_capacity bytes or exits.
    b.startptr = unsafe { xrealloc(b.startptr.cast::<c_void>(), new_capacity) }.cast::<c_char>();
    // SAFETY: len <= new_capacity, inside the new block.
    b.ptr = unsafe { b.startptr.add(len) };
    // SAFETY: one past the end of the new block.
    b.endptr = unsafe { b.startptr.add(new_capacity) };
}

/// The packed bytes; can only be used with a buffer from
/// `packer_string_buffer`.
///
/// # Safety
/// `buffer` is a valid PackerBuffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn packer_take_string(buffer: *mut PackerBuffer) -> NvimString {
    // SAFETY: valid buffer.
    let b = unsafe { &*buffer };
    // SAFETY: ptr and startptr are in the same allocation.
    let size = unsafe { b.ptr.offset_from(b.startptr) } as usize;
    String {
        data: b.startptr,
        size,
    }
}

#[cfg(test)]
mod tests {
    //! Round trips through an independent msgpack decoder. The ext cases
    //! cover every length 0..=300 and random lengths up to 70000, so a
    //! header that leaves out a length (#23) cannot pass.
    use super::*;
    use std::alloc::{Layout, alloc, dealloc, realloc};

    /// xorshift64*: deterministic, no dependencies.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    /// A PackerBuffer that grows like flush_string_buffer, with Rust's
    /// allocator (the test binary has no xmalloc).
    struct TestBuf(PackerBuffer);
    const START: usize = 32;
    unsafe extern "C" fn grow(b: *mut PackerBuffer) {
        // SAFETY: only called on a TestBuf's PackerBuffer.
        let b = unsafe { &mut *b };
        // SAFETY: start <= ptr <= end in one allocation.
        let cap = unsafe { b.endptr.offset_from(b.startptr) } as usize;
        // SAFETY: as above.
        let len = unsafe { b.ptr.offset_from(b.startptr) } as usize;
        let layout = Layout::array::<u8>(cap).unwrap();
        // SAFETY: allocated with `layout` by TestBuf::new or an earlier grow.
        let p = unsafe { realloc(b.startptr.cast::<u8>(), layout, 2 * cap) }.cast::<c_char>();
        assert!(!p.is_null());
        b.startptr = p;
        // SAFETY: inside the new block.
        b.ptr = unsafe { p.add(len) };
        // SAFETY: one past the end of the new block.
        b.endptr = unsafe { p.add(2 * cap) };
    }
    impl TestBuf {
        fn new() -> Self {
            // SAFETY: non-zero size.
            let p = unsafe { alloc(Layout::array::<u8>(START).unwrap()) }.cast::<c_char>();
            assert!(!p.is_null());
            TestBuf(PackerBuffer {
                startptr: p,
                ptr: p,
                // SAFETY: one past the end.
                endptr: unsafe { p.add(START) },
                anydata: core::ptr::null_mut(),
                anyint: 0,
                packer_flush: Some(grow),
            })
        }
        fn bytes(&self) -> Vec<u8> {
            // SAFETY: start..ptr is the written part.
            let n = unsafe { self.0.ptr.offset_from(self.0.startptr) } as usize;
            // SAFETY: as above.
            unsafe { core::slice::from_raw_parts(self.0.startptr.cast::<u8>(), n) }.to_vec()
        }
    }
    impl Drop for TestBuf {
        fn drop(&mut self) {
            // SAFETY: start..end is the current allocation.
            let cap = unsafe { self.0.endptr.offset_from(self.0.startptr) } as usize;
            // SAFETY: allocated with this layout.
            unsafe {
                dealloc(
                    self.0.startptr.cast::<u8>(),
                    Layout::array::<u8>(cap).unwrap(),
                )
            };
        }
    }

    #[derive(Debug, PartialEq)]
    enum V {
        Int(i128),
        Str(Vec<u8>),
        Bin(Vec<u8>),
        Ext(i8, Vec<u8>),
    }

    /// Decodes one value at `*i`, independent of the encoder above.
    fn decode(d: &[u8], i: &mut usize) -> V {
        let take = |i: &mut usize, n: usize| -> Vec<u8> {
            let v = d[*i..*i + n].to_vec();
            *i += n;
            v
        };
        let be = |b: &[u8]| b.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x));
        let t = d[*i];
        *i += 1;
        match t {
            0x00..=0x7f => V::Int(i128::from(t)),
            0xe0..=0xff => V::Int(i128::from(t as i8)),
            0xcc..=0xcf => {
                let n = 1 << (t - 0xcc);
                V::Int(i128::from(be(&take(i, n))))
            }
            0xd0..=0xd3 => {
                let n = 1 << (t - 0xd0);
                let u = be(&take(i, n));
                let shift = 64 - 8 * n as u32;
                V::Int(i128::from(((u << shift) as i64) >> shift))
            }
            0xa0..=0xbf => V::Str(take(i, usize::from(t - 0xa0))),
            0xd9 | 0xda | 0xdb | 0xc4 | 0xc5 | 0xc6 => {
                let n = match t {
                    0xd9 | 0xc4 => 1,
                    0xda | 0xc5 => 2,
                    _ => 4,
                };
                let len = be(&take(i, n)) as usize;
                let data = take(i, len);
                if t >= 0xd9 {
                    V::Str(data)
                } else {
                    V::Bin(data)
                }
            }
            0xd4..=0xd8 | 0xc7..=0xc9 => {
                let len = match t {
                    0xd4..=0xd8 => 1usize << (t - 0xd4),
                    0xc7 => be(&take(i, 1)) as usize,
                    0xc8 => be(&take(i, 2)) as usize,
                    _ => be(&take(i, 4)) as usize,
                };
                let ty = take(i, 1)[0] as i8;
                V::Ext(ty, take(i, len))
            }
            _ => panic!("unexpected msgpack byte {t:#x}"),
        }
    }

    fn payload(rng: &mut Rng, len: usize) -> Vec<u8> {
        (0..len).map(|_| rng.next() as u8).collect()
    }

    #[test]
    fn ext_round_trips_at_every_small_length_and_random_large_ones() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let mut lens: Vec<usize> = (0..=300).collect();
        lens.extend((0..200).map(|_| rng.below(70_000) as usize));
        lens.extend([0xfffe, 0xffff, 0x10000]);
        let mut buf = TestBuf::new();
        let mut want = Vec::new();
        for &len in &lens {
            let ty = rng.next() as i8;
            let mut data = payload(&mut rng, len);
            // SAFETY: `data` holds `len` bytes; the buffer is valid.
            unsafe { mpack_ext(data.as_mut_ptr().cast::<c_char>(), len, ty, &mut buf.0) };
            want.push(V::Ext(ty, data));
        }
        let bytes = buf.bytes();
        let mut i = 0;
        for w in &want {
            assert_eq!(&decode(&bytes, &mut i), w);
        }
        assert_eq!(i, bytes.len(), "trailing bytes");
    }

    #[test]
    fn ext8_has_its_length_byte() {
        let mut buf = TestBuf::new();
        let mut abc = *b"abc";
        // SAFETY: 3 bytes; valid buffer.
        unsafe { mpack_ext(abc.as_mut_ptr().cast::<c_char>(), 3, 5, &mut buf.0) };
        assert_eq!(buf.bytes(), [0xc7, 3, 5, b'a', b'b', b'c']);
    }

    #[test]
    fn str_bin_and_integers_round_trip() {
        let mut rng = Rng(42);
        let mut buf = TestBuf::new();
        let mut want = Vec::new();
        let mut ints: Vec<i64> = vec![
            0,
            1,
            0x7f,
            0x80,
            0xff,
            0x100,
            0xffff,
            0x10000,
            0xfff_ffff,
            0x1000_0000,
            0xffff_ffff,
            i64::MAX,
            -1,
            -0x20,
            -0x21,
            -0x80,
            -0x81,
            -0x8000,
            -0x8001,
            -0x8000_0000,
            -0x8000_0001,
            i64::MIN,
        ];
        ints.extend((0..2000).map(|_| (rng.next() as i64) >> rng.below(64)));
        for &n in &ints {
            // SAFETY: mpack_check_buffer keeps 2 * MPACK_ITEM_SIZE free.
            unsafe { mpack_check_buffer(&mut buf.0) };
            // SAFETY: room for 9 bytes, as above.
            unsafe { mpack_integer(&mut buf.0.ptr, n) };
            want.push(V::Int(i128::from(n)));
        }
        let mut lens: Vec<usize> = (0..=300).collect();
        lens.extend([0xfffe, 0xffff, 0x10000]);
        for &len in &lens {
            let data = payload(&mut rng, len);
            let s = NvimString {
                data: data.as_ptr().cast_mut().cast::<c_char>(),
                size: len,
            };
            // SAFETY: `data` holds `len` bytes; valid buffer.
            unsafe { mpack_str(s, &mut buf.0) };
            // SAFETY: as above.
            unsafe { mpack_bin(s, &mut buf.0) };
            want.push(V::Str(data.clone()));
            want.push(V::Bin(data));
        }
        let bytes = buf.bytes();
        let mut i = 0;
        for w in &want {
            assert_eq!(&decode(&bytes, &mut i), w);
        }
        assert_eq!(i, bytes.len());
    }

    #[test]
    fn size_quirks_match_c() {
        // str8/bin8 only below 255 bytes; uint64 from 0x10000000.
        let mut h = Vec::new();
        str_header(255, true, &mut h);
        assert_eq!(h, [0xda, 0, 255]);
        h.clear();
        str_header(255, false, &mut h);
        assert_eq!(h, [0xc5, 0, 255]);
        h.clear();
        uint64_bytes(0x1000_0000, &mut h);
        assert_eq!(h, [0xcf, 0, 0, 0, 0, 0x10, 0, 0, 0]);
        h.clear();
        handle_bytes(ObjectType::kObjectTypeWindow, 1000, &mut h);
        assert_eq!(h, [0xc7, 3, 1, 0xcd, 0x03, 0xe8]);
        h.clear();
        handle_bytes(ObjectType::kObjectTypeBuffer, -1, &mut h);
        assert_eq!(h, [0xd4, 0, 0xff]);
    }
}
