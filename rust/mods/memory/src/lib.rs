//! Rust port of `src/nvim/memory.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/memory.rs.h (cbindgen); memory.h restates
//! their `FUNC_ATTR_*` attributes, which cbindgen cannot emit (plan Q13).
//!
//! The allocator for everything. `xmalloc`, `xcalloc` and `xrealloc` retry once
//! after `try_to_free_memory` and then call `preserve_exit(e_outofmem)`, which
//! does not return: no owned Rust value is alive at that call. Zero sizes ask
//! libc for one byte, as in C.
//!
//! Under C's `UNIT_TESTING` (every LuaJIT build) memory.c sent its `malloc`,
//! `calloc`, `realloc` and `free` calls through the writable function pointers
//! `mem_malloc`, `mem_calloc`, `mem_realloc` and `mem_free`, so unit tests can
//! swap them (test/unit/testutil.lua `alloc_log_new`). They stay exported data
//! here, with the same size and class, and every allocation goes through them
//! with one indirect call, as in C (plan Q2). Without `UNIT_TESTING` the libc
//! functions are called directly, as in C.
//!
//! The arena reuse list (`arena_reuse_blk`, at most `REUSE_MAX` blocks) and the
//! recursion guard of `try_to_free_memory` are statics at a fixed address,
//! main thread only and unsynchronised, as in C (plan Q14). Worker threads (Lua
//! `vim.uv` threads) reach this module only through `arena_try_alloc(NULL, ..)`
//! and the plain allocation functions, which touch the list only on out of
//! memory (`try_to_free_memory`), as in C.
//!
//! `free_all_mem` (EXITFREE) stays in C, in the boundary file
//! src/nvim/memory_exitfree.c (plan Q3). It calls `arena_free_reuse_blks`,
//! which was static in C and is exported for it.
//!
//! C `assert()`s are `assert!` (plan Q6); `FUNC_ATTR_NONNULL*` contracts are
//! `debug_assert!`s (RULES §2), so release calls are as thin as in C (Q7).

use core::ffi::{c_char, c_int, c_void};
use core::ptr::null_mut;
use nvim_sys::{
    ARENA_BLOCK_SIZE as ARENA_BLOCK_SIZE_C, Arena, ArenaMem, MergeSortCompareFunc,
    MergeSortGetFunc, MergeSortSetFunc, arena_alloc_count, clear_sb_text, consumed_blk,
    did_outofmem_msg, emsg_silent, gettext, mf_release_all, preserve_exit, semsg, strchr, strcmp,
    strncmp, time_t,
};

/// libc, declared with `size_t` as `usize` (bindgen's glibc prototypes use
/// `c_ulong`, which the Rust runtime's own `malloc` and `realloc` symbols
/// would flag as a mismatch). Not exported: cbindgen must not copy them.
/// cbindgen:ignore
mod libc {
    use core::ffi::{c_int, c_void};
    unsafe extern "C" {
        pub fn malloc(size: usize) -> *mut c_void;
        pub fn calloc(count: usize, size: usize) -> *mut c_void;
        pub fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
        pub fn free(ptr: *mut c_void);
        pub fn memchr(s: *const c_void, c: c_int, n: usize) -> *mut c_void;
    }
}
use libc::{calloc, free, malloc, memchr, realloc};

const NUL: c_char = 0;
/// `ARENA_BLOCK_SIZE` (memory_defs.h).
const ARENA_BLOCK_SIZE: usize = ARENA_BLOCK_SIZE_C as usize;
/// `sizeof(struct consumed_blk)`.
const CONSUMED_BLK_SIZE: usize = size_of::<consumed_blk>();
/// `ARENA_ALIGN`: `MAX(sizeof(void *), sizeof(double))`.
const ARENA_ALIGN: u64 = if size_of::<*mut c_void>() > size_of::<f64>() {
    size_of::<*mut c_void>() as u64
} else {
    size_of::<f64>() as u64
};
/// Most blocks kept on the reuse list.
const REUSE_MAX: usize = 4;

// ---------------------------------------------------------------------------
// The allocator hooks (plan Q2)

nvim_sys::if_unit_testing! {
    /// When unit testing: pointer to the `malloc()` function, may be altered.
    #[unsafe(no_mangle)]
    pub static mut mem_malloc: nvim_sys::MemMalloc = Some(malloc);
    /// When unit testing: pointer to the `free()` function, may be altered.
    #[unsafe(no_mangle)]
    pub static mut mem_free: nvim_sys::MemFree = Some(free);
    /// When unit testing: pointer to the `calloc()` function, may be altered.
    #[unsafe(no_mangle)]
    pub static mut mem_calloc: nvim_sys::MemCalloc = Some(calloc);
    /// When unit testing: pointer to the `realloc()` function, may be altered.
    #[unsafe(no_mangle)]
    pub static mut mem_realloc: nvim_sys::MemRealloc = Some(realloc);

    /// memory.c's `malloc(size)`: `mem_malloc(size)`.
    ///
    /// # Safety
    /// As libc `malloc`.
    #[inline(always)]
    unsafe fn c_malloc(size: usize) -> *mut c_void {
        // SAFETY: the hooks are only written by unit tests, main thread only.
        let f = unsafe { (&raw const mem_malloc).read() };
        // SAFETY: C calls the hook without a NULL check; it is never NULL.
        let f = unsafe { f.unwrap_unchecked() };
        // SAFETY: the hook has malloc's contract.
        unsafe { f(size) }
    }

    /// memory.c's `calloc(count, size)`: `mem_calloc(count, size)`.
    ///
    /// # Safety
    /// As libc `calloc`.
    #[inline(always)]
    unsafe fn c_calloc(count: usize, size: usize) -> *mut c_void {
        // SAFETY: the hooks are only written by unit tests, main thread only.
        let f = unsafe { (&raw const mem_calloc).read() };
        // SAFETY: C calls the hook without a NULL check; it is never NULL.
        let f = unsafe { f.unwrap_unchecked() };
        // SAFETY: the hook has calloc's contract.
        unsafe { f(count, size) }
    }

    /// memory.c's `realloc(ptr, size)`: `mem_realloc(ptr, size)`.
    ///
    /// # Safety
    /// As libc `realloc`.
    #[inline(always)]
    unsafe fn c_realloc(ptr: *mut c_void, size: usize) -> *mut c_void {
        // SAFETY: the hooks are only written by unit tests, main thread only.
        let f = unsafe { (&raw const mem_realloc).read() };
        // SAFETY: C calls the hook without a NULL check; it is never NULL.
        let f = unsafe { f.unwrap_unchecked() };
        // SAFETY: the hook has realloc's contract.
        unsafe { f(ptr, size) }
    }

    /// memory.c's `free(ptr)`: `mem_free(ptr)`.
    ///
    /// # Safety
    /// As libc `free`.
    #[inline(always)]
    unsafe fn c_free(ptr: *mut c_void) {
        // SAFETY: the hooks are only written by unit tests, main thread only.
        let f = unsafe { (&raw const mem_free).read() };
        // SAFETY: C calls the hook without a NULL check; it is never NULL.
        let f = unsafe { f.unwrap_unchecked() };
        // SAFETY: the hook has free's contract.
        unsafe { f(ptr) }
    }
}

nvim_sys::if_not_unit_testing! {
    /// memory.c's `malloc(size)`.
    ///
    /// # Safety
    /// As libc `malloc`.
    #[inline(always)]
    unsafe fn c_malloc(size: usize) -> *mut c_void {
        // SAFETY: the caller keeps malloc's contract.
        unsafe { malloc(size) }
    }

    /// memory.c's `calloc(count, size)`.
    ///
    /// # Safety
    /// As libc `calloc`.
    #[inline(always)]
    unsafe fn c_calloc(count: usize, size: usize) -> *mut c_void {
        // SAFETY: the caller keeps calloc's contract.
        unsafe { calloc(count, size) }
    }

    /// memory.c's `realloc(ptr, size)`.
    ///
    /// # Safety
    /// As libc `realloc`.
    #[inline(always)]
    unsafe fn c_realloc(ptr: *mut c_void, size: usize) -> *mut c_void {
        // SAFETY: the caller keeps realloc's contract.
        unsafe { realloc(ptr, size) }
    }

    /// memory.c's `free(ptr)`.
    ///
    /// # Safety
    /// As libc `free`.
    #[inline(always)]
    unsafe fn c_free(ptr: *mut c_void) {
        // SAFETY: the caller keeps free's contract.
        unsafe { free(ptr) }
    }
}

// ---------------------------------------------------------------------------
// Out of memory

/// `trying_to_free` of `try_to_free_memory()`. Main thread only, as in C.
static mut TRYING_TO_FREE: bool = false;

/// `_(s)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn tr(s: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    unsafe { gettext(s) }
}

/// Try to free memory. Used when trying to recover from out of memory errors.
/// @see {xmalloc}
#[cold]
fn try_to_free_memory() {
    // avoid recursive calls
    // SAFETY: main thread only, as in C.
    if unsafe { (&raw const TRYING_TO_FREE).read() } {
        return;
    }
    // SAFETY: as above.
    unsafe { (&raw mut TRYING_TO_FREE).write(true) };

    // free any scrollback text
    // SAFETY: a C function with no pointer arguments.
    unsafe { clear_sb_text(true) };
    // Try to save all buffers and release as many blocks as possible
    // SAFETY: a C function with no arguments.
    unsafe { mf_release_all() };

    // SAFETY: the reuse list holds only blocks this module allocated.
    unsafe { arena_free_reuse_blks() };

    // SAFETY: main thread only, as in C.
    unsafe { (&raw mut TRYING_TO_FREE).write(false) };
}

/// Avoid repeating the error message many times (they take 1 second each).
/// `did_outofmem_msg` is reset when a character is read.
#[cold]
fn do_outofmem_msg(size: usize) {
    // SAFETY: a C global, main thread only.
    if unsafe { (&raw const did_outofmem_msg).read() } {
        return;
    }

    // Don't hide this message
    // SAFETY: a C global, main thread only.
    unsafe { (&raw mut emsg_silent).write(0) };

    // Must come first to avoid coming back here when printing the error
    // message fails, e.g. when setting v:errmsg.
    // SAFETY: a C global, main thread only.
    unsafe { (&raw mut did_outofmem_msg).write(true) };

    // "%" PRIu64 is "%lu" on x86-64 Linux; gettext's catalogs expand <PRIu64>
    // to the same text.
    // SAFETY: a NUL-terminated message.
    let fmt = unsafe { tr(c"E342: Out of memory!  (allocating %lu bytes)".as_ptr()) };
    // SAFETY: the format consumes exactly the one u64 argument.
    unsafe { semsg(fmt, size as u64) };
}

/// `preserve_exit(e_outofmem)`.
#[cold]
fn exit_outofmem() -> ! {
    // SAFETY: e_outofmem is a NUL-terminated C array; nothing owned is alive.
    unsafe { preserve_exit((&raw const nvim_sys::e_outofmem).cast::<c_char>()) }
}

// ---------------------------------------------------------------------------
// Allocation

/// `try_malloc()`, inlined into the other allocation functions.
#[inline(always)]
fn try_malloc_impl(size: usize) -> *mut c_void {
    let allocated_size = if size != 0 { size } else { 1 };
    // SAFETY: a plain allocation.
    let mut ret = unsafe { c_malloc(allocated_size) };
    if ret.is_null() {
        try_to_free_memory();
        // SAFETY: as above.
        ret = unsafe { c_malloc(allocated_size) };
    }
    ret
}

/// `xmalloc()`, inlined into the other allocation functions.
#[inline(always)]
fn xmalloc_impl(size: usize) -> *mut c_void {
    let ret = try_malloc_impl(size);
    if ret.is_null() {
        exit_outofmem();
    }
    ret
}

/// `xmallocz()`, inlined into the string copies.
#[inline(always)]
fn xmallocz_impl(size: usize) -> *mut c_void {
    let total_size = size.wrapping_add(1);
    if total_size < size {
        too_large();
    }

    let ret = xmalloc_impl(total_size);
    // SAFETY: `ret` has `size + 1` bytes.
    unsafe { ret.cast::<c_char>().wrapping_add(size).write(NUL) };

    ret
}

/// `preserve_exit(_("Nvim: Data too large to fit into virtual memory space\n"))`.
#[cold]
fn too_large() -> ! {
    // SAFETY: a NUL-terminated message.
    let msg = unsafe { tr(c"Nvim: Data too large to fit into virtual memory space\n".as_ptr()) };
    // SAFETY: as above; nothing owned is alive.
    unsafe { preserve_exit(msg) }
}

/// `xmemdupz()`, inlined into the string copies.
///
/// # Safety
/// `data` is readable for `len` bytes.
#[inline(always)]
unsafe fn xmemdupz_impl(data: *const c_void, len: usize) -> *mut c_void {
    let ret = xmallocz_impl(len);
    // SAFETY: `ret` is a new allocation of `len + 1` bytes; `data` has `len`.
    unsafe { core::ptr::copy_nonoverlapping(data.cast::<u8>(), ret.cast::<u8>(), len) };
    ret
}

/// `strlen(s)`.
///
/// # Safety
/// `s` is NUL-terminated.
#[inline(always)]
unsafe fn strlen(s: *const c_char) -> usize {
    // SAFETY: caller contract.
    unsafe { core::ffi::CStr::from_ptr(s) }.count_bytes()
}

/// malloc() wrapper
///
/// try_malloc() is a malloc() wrapper that tries to free some memory before
/// trying again.
///
/// @see {try_to_free_memory}
/// @param size
/// @return pointer to allocated space. NULL if out of memory
///
/// # Safety
/// The result is owned by the caller and freed with `xfree`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn try_malloc(size: usize) -> *mut c_void {
    try_malloc_impl(size)
}

/// try_malloc() wrapper that shows an out-of-memory error message to the user
/// before returning NULL
///
/// @see {try_malloc}
/// @param size
/// @return pointer to allocated space. NULL if out of memory
///
/// # Safety
/// The result is owned by the caller and freed with `xfree`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn verbose_try_malloc(size: usize) -> *mut c_void {
    let ret = try_malloc_impl(size);
    if ret.is_null() {
        do_outofmem_msg(size);
    }
    ret
}

/// malloc() wrapper that never returns NULL
///
/// xmalloc() succeeds or gracefully aborts when out of memory.
/// Before aborting try to free some memory and call malloc again.
///
/// @see {try_to_free_memory}
/// @param size
/// @return pointer to allocated space. Never NULL
///
/// # Safety
/// The result is owned by the caller and freed with `xfree`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xmalloc(size: usize) -> *mut c_void {
    xmalloc_impl(size)
}

/// free() wrapper that delegates to the backing memory manager
///
/// @note Use XFREE_CLEAR() instead, if possible.
///
/// # Safety
/// `ptr` is NULL or was allocated by this allocator and not freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xfree(ptr: *mut c_void) {
    // SAFETY: caller contract.
    unsafe { c_free(ptr) }
}

/// calloc() wrapper
///
/// @see {xmalloc}
/// @param count
/// @param size
/// @return pointer to allocated space. Never NULL
///
/// # Safety
/// The result is owned by the caller and freed with `xfree`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xcalloc(count: usize, size: usize) -> *mut c_void {
    let nonzero = count != 0 && size != 0;
    let allocated_count = if nonzero { count } else { 1 };
    let allocated_size = if nonzero { size } else { 1 };
    // SAFETY: a plain allocation.
    let mut ret = unsafe { c_calloc(allocated_count, allocated_size) };
    if ret.is_null() {
        try_to_free_memory();
        // SAFETY: as above.
        ret = unsafe { c_calloc(allocated_count, allocated_size) };
        if ret.is_null() {
            exit_outofmem();
        }
    }
    ret
}

/// realloc() wrapper
///
/// @see {xmalloc}
/// @param size
/// @return pointer to reallocated space. Never NULL
///
/// # Safety
/// `ptr` is NULL or was allocated by this allocator and not freed yet; only
/// the result is valid afterwards (FUNC_ATTR_WARN_UNUSED_RESULT).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xrealloc(ptr: *mut c_void, size: usize) -> *mut c_void {
    let allocated_size = if size != 0 { size } else { 1 };
    // SAFETY: caller contract.
    let mut ret = unsafe { c_realloc(ptr, allocated_size) };
    if ret.is_null() {
        try_to_free_memory();
        // SAFETY: the failed realloc left `ptr` valid.
        ret = unsafe { c_realloc(ptr, allocated_size) };
        if ret.is_null() {
            exit_outofmem();
        }
    }
    ret
}

/// xmalloc() wrapper that allocates size + 1 bytes and zeroes the last byte
///
/// Commonly used to allocate strings, e.g. `char *s = xmallocz(len)`.
///
/// @see {xmalloc}
/// @param size
/// @return pointer to allocated space. Never NULL
///
/// # Safety
/// The result is owned by the caller and freed with `xfree`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xmallocz(size: usize) -> *mut c_void {
    xmallocz_impl(size)
}

/// Allocates (len + 1) bytes of memory, duplicates `len` bytes of
/// `data` to the allocated memory, zero terminates the allocated memory,
/// and returns a pointer to the allocated memory. If the allocation fails,
/// the program dies.
///
/// @see {xmalloc}
/// @param data Pointer to the data that will be copied
/// @param len number of bytes that will be copied
///
/// # Safety
/// `data` is readable for `len` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xmemdupz(data: *const c_void, len: usize) -> *mut c_void {
    debug_assert!(!data.is_null());
    // SAFETY: caller contract.
    unsafe { xmemdupz_impl(data, len) }
}

/// Copies `len` bytes of `src` to `dst` and zero terminates it.
///
/// @see {xstrlcpy}
/// @param[out]  dst  Buffer to store the result.
/// @param[in]  src  Buffer to be copied.
/// @param[in]  len  Number of bytes to be copied.
///
/// # Safety
/// `dst` is writable for `len + 1` bytes, `src` readable for `len`, and they
/// don't overlap (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xmemcpyz(dst: *mut c_void, src: *const c_void, len: usize) -> *mut c_void {
    debug_assert!(!dst.is_null() && !src.is_null());
    // SAFETY: caller contract.
    unsafe { core::ptr::copy_nonoverlapping(src.cast::<u8>(), dst.cast::<u8>(), len) };
    // SAFETY: caller contract: `dst` has room for the NUL.
    unsafe { dst.cast::<c_char>().wrapping_add(len).write(NUL) };
    dst
}

/// A version of strchr() that returns a pointer to the terminating NUL if it
/// doesn't find `c`.
///
/// @param str The string to search.
/// @param c   The char to look for.
/// @returns a pointer to the first instance of `c`, or to the NUL terminator
///          if not found.
///
/// # Safety
/// `str` is NUL-terminated (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstrchrnul(str: *const c_char, c: c_char) -> *mut c_char {
    debug_assert!(!str.is_null());
    // SAFETY: caller contract.
    let p = unsafe { strchr(str, c_int::from(c)) };
    if p.is_null() {
        // SAFETY: caller contract.
        let len = unsafe { strlen(str) };
        str.wrapping_add(len).cast_mut()
    } else {
        p
    }
}

/// A version of memchr() that returns a pointer one past the end
/// if it doesn't find `c`.
///
/// @param addr The address of the memory object.
/// @param c    The char to look for.
/// @param size The size of the memory object.
/// @returns a pointer to the first instance of `c`, or one past the end if not
///          found.
///
/// # Safety
/// `addr` is readable for `size` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xmemscan(addr: *const c_void, c: c_char, size: usize) -> *mut c_void {
    debug_assert!(!addr.is_null());
    // SAFETY: caller contract.
    let p = unsafe { memchr(addr, c_int::from(c), size) };
    if p.is_null() {
        addr.cast::<u8>().wrapping_add(size).cast_mut().cast()
    } else {
        p
    }
}

/// Replaces every instance of `c` with `x`.
///
/// @warning Will read past `str + strlen(str)` if `c == NUL`.
///
/// @param str A NUL-terminated string.
/// @param c   The unwanted byte.
/// @param x   The replacement.
///
/// # Safety
/// `str` is a writable NUL-terminated string (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strchrsub(mut str: *mut c_char, c: c_char, x: c_char) {
    debug_assert!(!str.is_null());
    assert!(c != NUL);
    loop {
        // SAFETY: caller contract; `str` stays inside the string.
        str = unsafe { strchr(str, c_int::from(c)) };
        if str.is_null() {
            break;
        }
        // SAFETY: `str` points at a found byte in the string.
        unsafe { str.write(x) };
        str = str.wrapping_add(1);
    }
}

/// Replaces every instance of `c` with `x`.
///
/// @param data An object in memory. May contain NULs.
/// @param c    The unwanted byte.
/// @param x    The replacement.
/// @param len  The length of data.
///
/// # Safety
/// `data` is writable for `len` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memchrsub(data: *mut c_void, c: c_char, x: c_char, len: usize) {
    debug_assert!(!data.is_null());
    let mut p = data.cast::<c_char>();
    let end = p.wrapping_add(len);
    loop {
        // SAFETY: caller contract; `p..end` is inside `data`.
        p = unsafe { memchr(p.cast(), c_int::from(c), end.addr() - p.addr()) }.cast();
        if p.is_null() {
            break;
        }
        // SAFETY: `p` points at a found byte inside `data`.
        unsafe { p.write(x) };
        p = p.wrapping_add(1);
    }
}

/// Counts the number of occurrences of `c` in `str`.
///
/// @warning Unsafe if `c == NUL`.
///
/// @param str Pointer to the string to search.
/// @param c   The byte to search for.
/// @returns the number of occurrences of `c` in `str`.
///
/// # Safety
/// `str` is NUL-terminated (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strcnt(mut str: *const c_char, c: c_char) -> usize {
    debug_assert!(!str.is_null());
    assert!(c != 0);
    let mut cnt: usize = 0;
    loop {
        // SAFETY: caller contract; `str` stays inside the string.
        str = unsafe { strchr(str, c_int::from(c)) };
        if str.is_null() {
            break;
        }
        cnt += 1;
        str = str.wrapping_add(1); // Skip the instance of c.
    }
    cnt
}

/// Counts the number of occurrences of byte `c` in `data[len]`.
///
/// @param data Pointer to the data to search.
/// @param c    The byte to search for.
/// @param len  The length of `data`.
/// @returns the number of occurrences of `c` in `data[len]`.
///
/// # Safety
/// `data` is readable for `len` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcnt(data: *const c_void, c: c_char, len: usize) -> usize {
    debug_assert!(!data.is_null());
    let mut cnt: usize = 0;
    let mut ptr = data.cast::<u8>();
    let end = ptr.wrapping_add(len);
    loop {
        // SAFETY: caller contract; `ptr..end` is inside `data`.
        let found = unsafe { memchr(ptr.cast(), c_int::from(c), end.addr() - ptr.addr()) };
        if found.is_null() {
            break;
        }
        cnt += 1;
        ptr = found.cast_const().cast::<u8>().wrapping_add(1); // Skip the instance of c.
    }
    cnt
}

/// Copies the string pointed to by src (including the terminating NUL
/// character) into the array pointed to by dst.
///
/// @returns pointer to the terminating NUL char copied into the dst buffer.
///          This is the only difference with strcpy(), which returns dst.
///
/// WARNING: If copying takes place between objects that overlap, the behavior
/// is undefined.
///
/// Nvim version of POSIX 2008 stpcpy(3). We do not require POSIX 2008, so
/// implement our own version.
///
/// # Safety
/// `src` is NUL-terminated, `dst` has room for it, and they don't overlap
/// (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstpcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char {
    debug_assert!(!dst.is_null() && !src.is_null());
    // SAFETY: caller contract.
    let len = unsafe { strlen(src) };
    // SAFETY: caller contract.
    unsafe { core::ptr::copy_nonoverlapping(src, dst, len + 1) };
    dst.wrapping_add(len)
}

/// Copies not more than n bytes (bytes that follow a NUL character are not
/// copied) from the array pointed to by src to the array pointed to by dst.
///
/// If a NUL character is written to the destination, xstpncpy() returns the
/// address of the first such NUL character. Otherwise, it shall return
/// &dst[maxlen].
///
/// WARNING: If copying takes place between objects that overlap, the behavior
/// is undefined.
///
/// WARNING: xstpncpy will ALWAYS write maxlen bytes. If src is shorter than
/// maxlen, zeroes will be written to the remaining bytes.
///
/// # Safety
/// `dst` is writable for `maxlen` bytes, `src` is readable up to its NUL or
/// `maxlen` bytes, and they don't overlap (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstpncpy(
    dst: *mut c_char,
    src: *const c_char,
    maxlen: usize,
) -> *mut c_char {
    debug_assert!(!dst.is_null() && !src.is_null());
    // SAFETY: caller contract.
    let p = unsafe { memchr(src.cast(), 0, maxlen) };
    if !p.is_null() {
        let srclen = p.addr() - src.addr();
        // SAFETY: caller contract; `srclen <= maxlen`.
        unsafe { core::ptr::copy_nonoverlapping(src, dst, srclen) };
        // SAFETY: caller contract: `dst` has `maxlen` bytes.
        unsafe { core::ptr::write_bytes(dst.wrapping_add(srclen), 0, maxlen - srclen) };
        dst.wrapping_add(srclen)
    } else {
        // SAFETY: caller contract; `src` has `maxlen` bytes without a NUL.
        unsafe { core::ptr::copy_nonoverlapping(src, dst, maxlen) };
        dst.wrapping_add(maxlen)
    }
}

/// xstrlcpy - Copy a NUL-terminated string into a sized buffer
///
/// Compatible with *BSD strlcpy: the result is always a valid NUL-terminated
/// string that fits in the buffer (unless, of course, the buffer size is
/// zero). It does not pad out the result like strncpy() does.
///
/// @param[out]  dst  Buffer to store the result.
/// @param[in]  src  String to be copied.
/// @param[in]  dsize  Size of `dst`.
///
/// @return Length of `src`. May be greater than `dsize - 1`, which would mean
///         that string was truncated.
///
/// # Safety
/// `src` is NUL-terminated, `dst` is writable for `dsize` bytes, and they
/// don't overlap (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstrlcpy(dst: *mut c_char, src: *const c_char, dsize: usize) -> usize {
    debug_assert!(!dst.is_null() && !src.is_null());
    // SAFETY: caller contract.
    let slen = unsafe { strlen(src) };

    if dsize != 0 {
        let len = slen.min(dsize - 1);
        // SAFETY: caller contract; `len < dsize` and `len <= slen`.
        unsafe { core::ptr::copy_nonoverlapping(src, dst, len) };
        // SAFETY: `len < dsize`.
        unsafe { dst.wrapping_add(len).write(NUL) };
    }

    slen // Does not include NUL.
}

/// Appends `src` to string `dst` of size `dsize` (unlike strncat, dsize is the
/// full size of `dst`, not space left).  At most dsize-1 characters
/// will be copied.  Always NUL terminates. `src` and `dst` may overlap.
///
/// @see vim_strcat from Vim.
/// @see strlcat from OpenBSD.
///
/// @param[in,out]  dst  Buffer to be appended-to. Must have a NUL byte.
/// @param[in]  src  String to put at the end of `dst`.
/// @param[in]  dsize  Size of `dst` including NUL byte. Must be greater than 0.
///
/// @return Length of the resulting string as if destination size was #SIZE_MAX.
///         May be greater than `dsize - 1`, which would mean that string was
///         truncated.
///
/// # Safety
/// `dst` is writable for `dsize` bytes and holds a NUL-terminated string,
/// `src` is NUL-terminated (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstrlcat(dst: *mut c_char, src: *const c_char, dsize: usize) -> usize {
    debug_assert!(!dst.is_null() && !src.is_null());
    assert!(dsize > 0);
    // SAFETY: caller contract.
    let dlen = unsafe { strlen(dst) };
    assert!(dlen < dsize);
    // SAFETY: caller contract.
    let slen = unsafe { strlen(src) };

    if slen > dsize - dlen - 1 {
        // SAFETY: caller contract; the ranges may overlap (memmove).
        unsafe { core::ptr::copy(src, dst.wrapping_add(dlen), dsize - dlen - 1) };
        // SAFETY: `dsize - 1` is inside `dst`.
        unsafe { dst.wrapping_add(dsize - 1).write(NUL) };
    } else {
        // SAFETY: as above; `dlen + slen + 1 <= dsize`.
        unsafe { core::ptr::copy(src, dst.wrapping_add(dlen), slen + 1) };
    }

    slen + dlen // Does not include NUL.
}

/// strdup() wrapper
///
/// @see {xmalloc}
/// @param str 0-terminated string that will be copied
/// @return pointer to a copy of the string
///
/// # Safety
/// `str` is NUL-terminated (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstrdup(str: *const c_char) -> *mut c_char {
    debug_assert!(!str.is_null());
    // SAFETY: caller contract.
    let len = unsafe { strlen(str) };
    // SAFETY: `str` has `len` bytes.
    unsafe { xmemdupz_impl(str.cast(), len) }.cast()
}

/// strdup() wrapper
///
/// Unlike xstrdup() allocates a new empty string if it receives NULL.
///
/// # Safety
/// `str` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstrdupnul(str: *const c_char) -> *mut c_char {
    if str.is_null() {
        return xmallocz_impl(0).cast();
    }
    // SAFETY: caller contract.
    unsafe { xstrdup(str) }
}

/// A version of memchr that starts the search at `src + len`.
///
/// Based on glibc's memrchr.
///
/// @param src The source memory object.
/// @param c   The byte to search for.
/// @param len The length of the memory object.
/// @returns a pointer to the found byte in src[len], or NULL.
///
/// # Safety
/// `src` is readable for `len` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xmemrchr(src: *const c_void, c: u8, mut len: usize) -> *mut c_void {
    debug_assert!(!src.is_null());
    let s = src.cast::<u8>();
    while len != 0 {
        len -= 1;
        // SAFETY: caller contract; `len` is below the original length.
        if unsafe { s.wrapping_add(len).read() } == c {
            return s.wrapping_add(len).cast_mut().cast();
        }
    }
    null_mut()
}

/// strndup() wrapper
///
/// @see {xmalloc}
/// @param str 0-terminated string that will be copied
/// @return pointer to a copy of the string
///
/// # Safety
/// `str` is readable up to its NUL or `len` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xstrndup(str: *const c_char, len: usize) -> *mut c_char {
    debug_assert!(!str.is_null());
    // SAFETY: caller contract.
    let p = unsafe { memchr(str.cast(), 0, len) };
    let n = if p.is_null() {
        len
    } else {
        p.addr() - str.addr()
    };
    // SAFETY: `str` has `n` bytes.
    unsafe { xmemdupz_impl(str.cast(), n) }.cast()
}

/// Duplicates a chunk of memory using xmalloc
///
/// @see {xmalloc}
/// @param data pointer to the chunk
/// @param len size of the chunk
/// @return a pointer
///
/// # Safety
/// `data` is readable for `len` bytes (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xmemdup(data: *const c_void, len: usize) -> *mut c_void {
    debug_assert!(!data.is_null());
    let ret = xmalloc_impl(len);
    // SAFETY: `ret` is a new allocation of at least `len` bytes.
    unsafe { core::ptr::copy_nonoverlapping(data.cast::<u8>(), ret.cast::<u8>(), len) };
    ret
}

/// Returns true if strings `a` and `b` are equal. Arguments may be NULL.
///
/// # Safety
/// `a` and `b` are NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strequal(a: *const c_char, b: *const c_char) -> bool {
    if a.is_null() || b.is_null() {
        return a.is_null() && b.is_null();
    }
    // SAFETY: caller contract; both are strings.
    unsafe { strcmp(a, b) == 0 }
}

/// Returns true if first `n` characters of strings `a` and `b` are equal. Arguments may be NULL.
///
/// # Safety
/// `a` and `b` are NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strnequal(a: *const c_char, b: *const c_char, n: usize) -> bool {
    if a.is_null() || b.is_null() {
        return a.is_null() && b.is_null();
    }
    // SAFETY: caller contract; both are strings.
    unsafe { strncmp(a, b, n as _) == 0 }
}

/// Writes time_t to "buf[8]".
///
/// # Safety
/// `buf` is writable for 8 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time_to_bytes(time_: time_t, buf: *mut u8) {
    // time_t can be up to 8 bytes in size, more than uintmax_t in 32 bits
    // systems, thus we can't use put_bytes() here.
    let mut i: usize = 7;
    for bufi in 0..8 {
        // SAFETY: caller contract; `bufi < 8`.
        unsafe {
            buf.wrapping_add(bufi)
                .write(((time_ as u64) >> (i * 8)) as u8)
        };
        i = i.wrapping_sub(1);
    }
}

/// Iterative merge sort for doubly linked list.
/// O(NlogN) worst case, and stable.
///  - The list is divided into blocks of increasing size (1, 2, 4, 8, ...).
///  - Each pair of blocks is merged in sorted order.
///  - Merged blocks are reconnected to build the sorted list.
///
/// # Safety
/// `head` is NULL or the first node of a well-formed doubly linked list that
/// the five functions walk, relink and compare. C calls them without a NULL
/// check, so they must be non-NULL whenever the list has a node.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mergesort_list(
    mut head: *mut c_void,
    get_next: MergeSortGetFunc,
    set_next: MergeSortSetFunc,
    get_prev: MergeSortGetFunc,
    set_prev: MergeSortSetFunc,
    compare: MergeSortCompareFunc,
) -> *mut c_void {
    if head.is_null() {
        return head;
    }
    // SAFETY: caller contract: non-NULL for a non-empty list.
    let get_next = unsafe { get_next.unwrap_unchecked() };
    // SAFETY: `head` is a node of the list.
    if unsafe { get_next(head) }.is_null() {
        return head;
    }
    // SAFETY: as for get_next.
    let set_next = unsafe { set_next.unwrap_unchecked() };
    // SAFETY: as for get_next.
    let get_prev = unsafe { get_prev.unwrap_unchecked() };
    // SAFETY: as for get_next.
    let set_prev = unsafe { set_prev.unwrap_unchecked() };
    // SAFETY: as for get_next.
    let compare = unsafe { compare.unwrap_unchecked() };
    // Every node passed to the closures below is a node of the list, and the
    // links are only rewired as in C.
    let next_of = |p: *mut c_void| {
        // SAFETY: `p` is a node of the list.
        unsafe { get_next(p) }
    };
    let prev_of = |p: *mut c_void| {
        // SAFETY: `p` is a node of the list.
        unsafe { get_prev(p) }
    };
    let link_next = |p: *mut c_void, q: *mut c_void| {
        // SAFETY: `p` is a node of the list, `q` a node or NULL.
        unsafe { set_next(p, q) }
    };
    let link_prev = |p: *mut c_void, q: *mut c_void| {
        // SAFETY: `p` is a node of the list, `q` a node or NULL.
        unsafe { set_prev(p, q) }
    };
    let in_order = |l: *mut c_void, r: *mut c_void| {
        // SAFETY: both are nodes of the list.
        unsafe { compare(l, r) <= 0 }
    };

    // Count length
    let mut n: c_int = 0;
    let mut curr = head;
    while !curr.is_null() {
        n += 1;
        curr = next_of(curr);
    }

    let mut size: c_int = 1;
    while size < n {
        let mut new_head: *mut c_void = null_mut();
        let mut tail: *mut c_void = null_mut();
        curr = head;

        while !curr.is_null() {
            // Split two runs
            let mut left = curr;
            let mut right = left;
            let mut i = 0;
            while i < size && !right.is_null() {
                right = next_of(right);
                i += 1;
            }

            let mut next = right;
            i = 0;
            while i < size && !next.is_null() {
                next = next_of(next);
                i += 1;
            }

            // Break links
            let l_end = if right.is_null() {
                null_mut()
            } else {
                prev_of(right)
            };
            if !l_end.is_null() {
                link_next(l_end, null_mut());
            }
            if !right.is_null() {
                link_prev(right, null_mut());
            }

            let r_end = if next.is_null() {
                null_mut()
            } else {
                prev_of(next)
            };
            if !r_end.is_null() {
                link_next(r_end, null_mut());
            }
            if !next.is_null() {
                link_prev(next, null_mut());
            }

            // Merge
            let mut merged: *mut c_void = null_mut();
            let mut merged_tail: *mut c_void = null_mut();

            while !left.is_null() || !right.is_null() {
                let chosen;
                if left.is_null() {
                    chosen = right;
                    right = next_of(right);
                } else if right.is_null() || in_order(left, right) {
                    chosen = left;
                    left = next_of(left);
                } else {
                    chosen = right;
                    right = next_of(right);
                }

                if !merged_tail.is_null() {
                    link_next(merged_tail, chosen);
                    link_prev(chosen, merged_tail);
                    merged_tail = chosen;
                } else {
                    merged = chosen;
                    merged_tail = chosen;
                    link_prev(chosen, null_mut());
                }
            }

            // Connect to full list
            if new_head.is_null() {
                new_head = merged;
            } else {
                link_next(tail, merged);
                link_prev(merged, tail);
            }

            // Move tail to end
            while !next_of(merged_tail).is_null() {
                merged_tail = next_of(merged_tail);
            }
            tail = merged_tail;

            curr = next;
        }

        head = new_head;
        size *= 2;
    }

    head
}

// ---------------------------------------------------------------------------
// Arena allocator

/// `arena_reuse_blk`: the reuse list of `ARENA_BLOCK_SIZE` blocks. Main
/// thread only, as in C.
static mut ARENA_REUSE_BLK: *mut consumed_blk = null_mut();
/// `arena_reuse_blk_count`: the length of the reuse list.
static mut ARENA_REUSE_BLK_COUNT: usize = 0;

/// Frees the blocks on the arena reuse list. Was static in memory.c; exported
/// for `free_all_mem` (memory_exitfree.c, plan Q3).
///
/// # Safety
/// Main thread only (the reuse list is not synchronised, as in C).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_free_reuse_blks() {
    // SAFETY: main thread only, as in C.
    while unsafe { (&raw const ARENA_REUSE_BLK_COUNT).read() } > 0 {
        // SAFETY: as above.
        let blk = unsafe { (&raw const ARENA_REUSE_BLK).read() };
        // SAFETY: the count says the list has a block; its header is valid.
        let prev = unsafe { (*blk).prev };
        // SAFETY: main thread only.
        unsafe { (&raw mut ARENA_REUSE_BLK).write(prev) };
        // SAFETY: `blk` came from alloc_block (xmalloc) and is no longer listed.
        unsafe { xfree(blk.cast()) };
        // SAFETY: main thread only.
        let count = unsafe { (&raw const ARENA_REUSE_BLK_COUNT).read() };
        // SAFETY: main thread only.
        unsafe { (&raw mut ARENA_REUSE_BLK_COUNT).write(count - 1) };
    }
}

/// Finish the allocations in an arena.
///
/// This does not immediately free the memory, but leaves existing allocated
/// objects valid, and returns an opaque ArenaMem handle, which can be used to
/// free the allocations using `arena_mem_free`, when the objects allocated
/// from the arena are not needed anymore.
///
/// # Safety
/// `arena` is a valid arena.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_finish(arena: *mut Arena) -> ArenaMem {
    // SAFETY: caller contract.
    let res = unsafe { (*arena).cur_blk }.cast::<consumed_blk>();
    // SAFETY: caller contract. `*arena = (Arena)ARENA_EMPTY`.
    unsafe {
        arena.write(Arena {
            cur_blk: null_mut(),
            pos: 0,
            size: 0,
        })
    };
    res
}

/// allocate a block of ARENA_BLOCK_SIZE
///
/// free it with free_block
///
/// # Safety
/// Main thread only (the reuse list is not synchronised, as in C).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn alloc_block() -> *mut c_void {
    // SAFETY: main thread only, as in C.
    let count = unsafe { (&raw const ARENA_REUSE_BLK_COUNT).read() };
    if count > 0 {
        // SAFETY: as above.
        let retval = unsafe { (&raw const ARENA_REUSE_BLK).read() };
        // SAFETY: the count says the list has a block; its header is valid.
        let prev = unsafe { (*retval).prev };
        // SAFETY: main thread only.
        unsafe { (&raw mut ARENA_REUSE_BLK).write(prev) };
        // SAFETY: main thread only.
        unsafe { (&raw mut ARENA_REUSE_BLK_COUNT).write(count - 1) };
        retval.cast()
    } else {
        bump_arena_alloc_count();
        xmalloc_impl(ARENA_BLOCK_SIZE)
    }
}

/// # Safety
/// `arena` is a valid arena. Main thread only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_alloc_block(arena: *mut Arena) {
    // SAFETY: caller contract.
    let prev_blk = unsafe { (*arena).cur_blk }.cast::<consumed_blk>();
    // SAFETY: caller contract.
    let blk = unsafe { alloc_block() };
    // SAFETY: caller contract.
    unsafe {
        arena.write(Arena {
            cur_blk: blk.cast(),
            pos: 0,
            size: ARENA_BLOCK_SIZE,
        })
    };
    // SAFETY: the arena has a fresh block, so this fits at its start.
    let blk = unsafe { arena_alloc(arena, CONSUMED_BLK_SIZE, true) }.cast::<consumed_blk>();
    // SAFETY: `blk` is the header of the new block.
    unsafe { (*blk).prev = prev_blk };
}

/// `arena_alloc_count++` (a C global, memory.h).
#[inline(always)]
fn bump_arena_alloc_count() {
    // SAFETY: a C global, main thread only.
    let n = unsafe { (&raw const arena_alloc_count).read() };
    // SAFETY: as above.
    unsafe { (&raw mut arena_alloc_count).write(n.wrapping_add(1)) };
}

#[inline(always)]
fn arena_align_offset(off: u64) -> usize {
    (off.wrapping_add(ARENA_ALIGN - 1) & !(ARENA_ALIGN - 1)) as usize
}

/// @param arena if NULL, do a global allocation. caller must then free the value!
/// @param size if zero, will still return a non-null pointer, but not a usable or unique one
///
/// # Safety
/// `arena` is NULL or a valid arena. Main thread only unless `arena` is NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_alloc(arena: *mut Arena, size: usize, align: bool) -> *mut c_void {
    // SAFETY: caller contract.
    let mem = unsafe { arena_try_alloc(arena, size, align) };
    if mem.is_null() {
        exit_outofmem(); // Like xmalloc().
    }
    mem
}

/// Like arena_alloc(), but returns NULL if OOM. For sizes given by untrusted input (e.g. RPC).
///
/// # Safety
/// `arena` is NULL or a valid arena. Main thread only unless `arena` is NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_try_alloc(
    arena: *mut Arena,
    size: usize,
    align: bool,
) -> *mut c_void {
    if arena.is_null() {
        return try_malloc_impl(size);
    }
    // SAFETY: caller contract.
    if unsafe { (*arena).cur_blk }.is_null() {
        // SAFETY: caller contract.
        unsafe { arena_alloc_block(arena) };
    }
    // SAFETY: caller contract.
    let a = unsafe { arena.read() };
    let mut cur_blk = a.cur_blk;
    let mut alloc_pos = if align {
        arena_align_offset(a.pos as u64)
    } else {
        a.pos
    };
    if alloc_pos.wrapping_add(size) > a.size {
        if size > (ARENA_BLOCK_SIZE - CONSUMED_BLK_SIZE) >> 1 {
            // if allocation is too big, allocate a large block with the requested
            // size, but still with block pointer head. We do this even for
            // arena->size / 2, as there likely is space left for the next
            // small allocation in the current block.
            bump_arena_alloc_count();
            let hdr_size = CONSUMED_BLK_SIZE;
            let aligned_hdr_size = if align {
                arena_align_offset(hdr_size as u64)
            } else {
                hdr_size
            };
            let alloc = try_malloc_impl(size.wrapping_add(aligned_hdr_size)).cast::<c_char>();
            if alloc.is_null() {
                return null_mut();
            }

            // to simplify free-list management, arena->cur_blk must
            // always be a normal, ARENA_BLOCK_SIZE sized, block
            let cur = cur_blk.cast::<consumed_blk>();
            let fix_blk = alloc.cast::<consumed_blk>();
            // SAFETY: `cur` is a normal block, which starts with its header.
            let cur_prev = unsafe { (*cur).prev };
            // SAFETY: `fix_blk` is a new allocation with room for a header.
            unsafe { (*fix_blk).prev = cur_prev };
            // SAFETY: as above.
            unsafe { (*cur).prev = fix_blk };
            return alloc.wrapping_add(aligned_hdr_size).cast();
        } else {
            // SAFETY: caller contract.
            unsafe { arena_alloc_block(arena) }; // resets arena->pos
            // SAFETY: caller contract.
            let a = unsafe { arena.read() };
            cur_blk = a.cur_blk;
            alloc_pos = if align {
                arena_align_offset(a.pos as u64)
            } else {
                a.pos
            };
        }
    }

    let mem = cur_blk.wrapping_add(alloc_pos);
    // SAFETY: caller contract.
    unsafe { (*arena).pos = alloc_pos.wrapping_add(size) };
    mem.cast()
}

/// # Safety
/// `block` is an `ARENA_BLOCK_SIZE` block from `alloc_block`, not used
/// afterwards. Main thread only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free_block(block: *mut c_void) {
    // SAFETY: main thread only, as in C.
    let count = unsafe { (&raw const ARENA_REUSE_BLK_COUNT).read() };
    if count < REUSE_MAX {
        let reuse_blk = block.cast::<consumed_blk>();
        // SAFETY: main thread only.
        let head = unsafe { (&raw const ARENA_REUSE_BLK).read() };
        // SAFETY: caller contract: the block has room for a header.
        unsafe { (*reuse_blk).prev = head };
        // SAFETY: main thread only.
        unsafe { (&raw mut ARENA_REUSE_BLK).write(reuse_blk) };
        // SAFETY: main thread only.
        unsafe { (&raw mut ARENA_REUSE_BLK_COUNT).write(count + 1) };
    } else {
        // SAFETY: caller contract.
        unsafe { xfree(block) };
    }
}

/// # Safety
/// `mem` is NULL or a handle from `arena_finish`, not used afterwards. Main
/// thread only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_mem_free(mem: ArenaMem) {
    let mut b = mem;
    // peel of the first block, as it is guaranteed to be ARENA_BLOCK_SIZE,
    // not a custom fix_blk
    if !b.is_null() {
        let reuse_blk = b;
        // SAFETY: caller contract: every block starts with its header.
        b = unsafe { (*b).prev };
        // SAFETY: the first block is a normal block from alloc_block.
        unsafe { free_block(reuse_blk.cast()) };
    }

    while !b.is_null() {
        // SAFETY: as above.
        let prev = unsafe { (*b).prev };
        // SAFETY: every block was allocated with xmalloc/try_malloc.
        unsafe { xfree(b.cast()) };
        b = prev;
    }
}

/// # Safety
/// As `arena_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_allocz(arena: *mut Arena, size: usize) -> *mut c_char {
    // SAFETY: caller contract.
    let mem = unsafe { arena_alloc(arena, size.wrapping_add(1), false) }.cast::<c_char>();
    // SAFETY: `mem` has `size + 1` bytes.
    unsafe { mem.wrapping_add(size).write(NUL) };
    mem
}

/// # Safety
/// As `arena_alloc`; `buf` is readable for `size` bytes
/// (FUNC_ATTR_NONNULL_ARG(2)).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_memdupz(
    arena: *mut Arena,
    buf: *const c_char,
    size: usize,
) -> *mut c_char {
    debug_assert!(!buf.is_null());
    // SAFETY: caller contract.
    let mem = unsafe { arena_allocz(arena, size) };
    // SAFETY: `mem` has `size + 1` new bytes; `buf` has `size`.
    unsafe { core::ptr::copy_nonoverlapping(buf, mem, size) };
    mem
}

/// # Safety
/// As `arena_alloc`; `str` is NUL-terminated (FUNC_ATTR_NONNULL_ARG(2)).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_strdup(arena: *mut Arena, str: *const c_char) -> *mut c_char {
    debug_assert!(!str.is_null());
    // SAFETY: caller contract.
    let len = unsafe { strlen(str) };
    // SAFETY: caller contract; `str` has `len` bytes.
    unsafe { arena_memdupz(arena, str, len) }
}
