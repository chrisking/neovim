//! Rust port of `src/nvim/os/mem.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/mem.rs.h (cbindgen).
//!
//! Tested through the oracle (test/unit/os/mem_spec.lua compares against
//! /proc/meminfo); a Rust unit test cannot link libuv.

use nvim_sys::uv_get_total_memory;

/// Get the total system physical memory in KiB.
#[unsafe(no_mangle)]
pub extern "C" fn os_get_total_mem_kib() -> u64 {
    // SAFETY: uv_get_total_memory takes no arguments and only reads system
    // information (sysinfo/`/proc/meminfo`); it has no preconditions.
    let bytes = unsafe { uv_get_total_memory() };
    // Convert bytes to KiB.
    bytes / 1024
}
