# Evidence pack: `memory` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/memory.c`, 1036 lines, 40 exported functions, 4 static function definitions.
- C after: kept, 24 lines (see notes).
- Rust: `rust/mods/memory/src/` (lib.rs), 1397 lines.

## Functions

`try_malloc`, `verbose_try_malloc`, `xmalloc`, `xfree`, `xcalloc`, `xrealloc`, `xmallocz`, `xmemdupz`, `xmemcpyz`, `xstrchrnul`, `xmemscan`, `strchrsub`, `memchrsub`, `strcnt`, `memcnt`, `xstpcpy`, `xstpncpy`, `xstrlcpy`, `xstrlcat`, `xstrdup`, `xstrdupnul`, `xmemrchr`, `xstrndup`, `xmemdup`, `strequal`, `strnequal`, `time_to_bytes`, `mergesort_list`, `arena_finish`, `alloc_block`, `arena_alloc_block`, `arena_alloc`, `arena_try_alloc`, `free_block`, `arena_mem_free`, `arena_allocz`, `arena_memdupz`, `arena_strdup`: in Rust, all keep their C names and signatures (abi-check ok).

Stay in C (in the frozen prototypes, not ported; see the notes): `xstrnlen`, `free_all_mem`.

Exported data (data abi-check): `mem_malloc`, `mem_free`, `mem_calloc`, `mem_realloc`.

New exported symbols (were static in C): `arena_free_reuse_blks`.

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
7a0792b20c refactor: port memory.c to Rust
```

Port commit message:

```
refactor: port memory.c to Rust

The 38 functions of memory.c that are compiled on Linux move to
rust/mods/memory with their C names and signatures: try_malloc,
verbose_try_malloc, xmalloc, xfree, xcalloc, xrealloc, xmallocz, xmemdupz,
xmemcpyz, xstrchrnul, xmemscan, strchrsub, memchrsub, strcnt, memcnt,
xstpcpy, xstpncpy, xstrlcpy, xstrlcat, xstrdup, xstrdupnul, xmemrchr,
xstrndup, xmemdup, strequal, strnequal, time_to_bytes, mergesort_list and
the arena allocator (arena_finish, alloc_block, arena_alloc_block,
arena_alloc, arena_try_alloc, free_block, arena_mem_free, arena_allocz,
arena_memdupz, arena_strdup), with the statics try_to_free_memory,
do_outofmem_msg and arena_align_offset. memory.h includes memory.rs.h.

The out of memory path is as in C: xmalloc, xcalloc and xrealloc retry
once after try_to_free_memory (clear_sb_text, mf_release_all, emptying
the arena reuse list; static recursion guard) and then call
preserve_exit(e_outofmem), which does not return; no owned Rust value is
alive there. verbose_try_malloc gives E342 with the same message text
(PRIu64 is %lu). A zero size still asks libc for 1 byte. The arena keeps
its 4096-byte blocks, the 8-byte header alignment, the "more than half a
block" rule for separate large blocks, and a reuse list of at most 4
blocks (REUSE_MAX). The reuse list and the recursion guard are statics
at a fixed address, unsynchronised, as in C (plan Q14). Only the main
thread touches the list: Lua vim.uv worker threads reach this code only
through arena_try_alloc(NULL, ...) and the plain allocation functions,
which go near the list only on out of memory (try_to_free_memory), as in
C. The C assert()s (strchrsub, strcnt, xstrlcat) are assert! (Q6). The
FUNC_ATTR_NONNULL contracts are debug_assert!s, so release builds do no
checks that C does not do (Q7). The functions call libc
memchr/strchr/strlen/strcmp as C does. Allocation is inlined into
xstrdup and friends inside the crate.

Allocator hooks (plan Q2): with UNIT_TESTING (every LuaJIT build) Rust
exports mem_malloc, mem_free, mem_calloc and mem_realloc as writable
function pointers (8 bytes, nm class D, as in C), and every allocation
goes through them with one indirect call, so alloc_log in
test/unit/testutil.lua keeps working (tv_clear_spec, typval_spec).
rust/mods/memory/abi-data.txt freezes them. nvim-sys's build script now
sees -DUNIT_TESTING and provides the if_unit_testing!/
if_not_unit_testing! macros (plus a UNIT_TESTING const). Without
UNIT_TESTING, libc is called directly, as in C.

What stays in C: free_all_mem and entered_free_all_mem (EXITFREE only)
move unchanged into the new C boundary src/nvim/memory_exitfree.c (plan
Q3; OWNERSHIP side C-boundary). free_all_mem calls some 60 functions in
about 30 modules and runs Ex commands. memory.h includes
memory_exitfree.h.generated.h. arena_free_reuse_blks, which was static
in memory.c, is now exported from Rust for it. This is a new exported
symbol, listed in rust/mods/memory/abi-new.txt. abi-check accepts
functions listed in a crate's abi-new.txt beyond the frozen abi.h.
memory.c keeps only xstrnlen, which is compiled only without strnlen()
(never on Linux).

Attributes (plan Q13): memory.h has a hand-written block that redeclares
the 28 ported functions that had FUNC_ATTR_* attributes (malloc,
alloc_size, returns_nonnull, warn_unused_result, nonnull, pure), exactly
as the C generator wrote them. abi-check has a new step: every line in
the block must equal that function's line in the frozen abi.h, and the
block must cover every Rust-exported function whose abi.h line has
attributes. The existing compile step builds the block together with
the cbindgen prototypes, so a type that differs is a compile error.

Shared files: nvim-sys build.rs (UNIT_TESTING), wrapper.h includes
memfile.h, and the allowlist gains Arena, ArenaMem, consumed_blk,
MemMalloc & co., the MergeSort* typedefs, ARENA_BLOCK_SIZE,
arena_alloc_count, did_outofmem_msg, e_outofmem, clear_sb_text,
mf_release_all. The crate declares libc malloc/calloc/realloc/free/
memchr itself, with size_t as usize. bindgen's glibc prototypes use
c_ulong, which rustc flags against the runtime's malloc symbol. The
crate keeps them out of cbindgen with a cbindgen:ignore module.
arena_alloc_count stays a C-owned global (memory.h EXTERN).

Unsafe: 135 unsafe blocks and 50 unsafe fns in rust/mods/memory.

New differential session memory/memory.vim. It covers strings and API
results around the 4096-byte block and half-block sizes, buffer lines
up to 70000 bytes through nvim_buf_get_lines/get_text, registers with
NULs and newlines, system()/systemlist() with NULs, printf("%.Ns"),
msgpack and JSON, @a.b.c highlight fallbacks, g: and dict functions,
nvim_parse_cmd, nvim_eval_statusline, nvim_get_keymap, nvim_exec2,
nvim_cmd and Lua API calls, a 200-round loop of arena results (reuse
list), :%s over 3000 lines, fuzzy insert completion (mergesort_list
order, with and without nosort), and large lists and dicts. It is
identical to the C reference (1ae1886920, 195 recorded lines).

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 38 Rust functions match the original C prototypes |
| count-unsafe | 135 `unsafe {}` blocks, 50 `unsafe fn`, all with SAFETY comments |
| Targeted specs | full unittest 840 (memory_spec, tv_clear, typval with alloc_log); functional api 1503, lua 1603, shada 293, vimscript 671, ex_cmds 515, ui messages/popupmenu/cmdline/screen_basic, editor/completion; oldtests test_functions, test_vimscript, test_bufwintabinfo, test_ins_complete, test_registers |

## Gate

`foundry/bin/gate` on `port/wave3` at `4325b66be9` (all 13 wave 3 modules, rust-port with #36, #38 and #41 merged in). Quiet machine, 2026-12-19. Logs: build/gate-logs/20261219T110729.

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (35 Rust tests, all crates) | PASS |
| abi-check | PASS: every ported module, 840 Rust functions, plus 105 macro-declared map functions (map_defs.h), 3 printf entry points (strings_printf.h) and the exported data symbols |
| count-unsafe | PASS: 6447 `unsafe {}` blocks, 1070 `unsafe fn` in total, all with SAFETY comments |
| functionaltest | PASS (known flake): 10615 pass / 80 skip, plus `ui/diff_spec.lua` "overlapped diff blocks will be merged" (FLAKES.tsv, 13/40 in pure C), which passed on rerun 1. A full run just before the gate had 10616 pass / 80 skip with no reruns. |
| unittest | PASS: 840 pass / 1 skip (the baseline skip, typval_spec.lua:2383) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

`git diff origin/rust-port...port/wave3 -- test/` is empty.

## Differential (`foundry/bin/diffrun --ref 6d7a9b9583`, wave 3 pure C with every approved fix, at the PR head)

| Session | Lines | Result |
|---|---|---|
| `memory/memory.vim` | 195 | same |

## Timing (plan Q7)

The whole wave 3 build (port/wave3, all 13 modules in Rust) against the pure-C reference 6d7a9b9583. Both are RelWithDebInfo. Each case is the median of 7 runs, alternating between the two builds, under a 50x200 pty on a quiet machine (2026-12-19). The harness and cases are in `foundry/timing/`.

| Case | C (ms) | Rust (ms) | Change |
|---|---|---|---|
| startup (headless) | 2.9 | 2.7 | -6.3% |
| redraw 200 pages, UTF-8 file, nowrap / wrap | 44.9 / 60.0 | 45.2 / 62.2 | +0.7% / +3.6% |
| `:%s/./&/g` on 100k UTF-8 lines | 1004.2 | 987.5 | -1.7% |
| `:%s/ä/X/gi` | 111.7 | 105.5 | -5.5% |
| matchfuzzy over 100k lines | 234.6 | 213.2 | -9.1% |
| 300k `w` + `W` motions | 53.9 | 53.2 | -1.3% |
| 30k `<cword>`/`<cWORD>` | 62.8 | 61.3 | -2.4% |
| toupper/tolower on 20k lines | 42.7 | 41.5 | -2.9% |
| `gU` on 100k lines | 456.3 | 409.9 | -10.2% |
| string functions + printf on 20k lines | 223.5 | 205.4 | -8.1% |
| sort 100k lines | 101.1 | 98.4 | -2.6% |
| 5000 mappings + 5000 highlight groups | 152.9 | 150.5 | -1.6% |
| 20k `:echomsg` + `:messages` | 28.4 | 28.9 | +1.7% |
| API calls only | 58.2 | 58.2 | -0.1% |
| `json_decode` | 37.5 | 36.5 | -2.5% |
| **`json_encode`** | 52.7 | 63.9 | **+21%** (#40) |

`json_encode` is the one case over the 5% line. callgrind puts about 2/3 of the extra cost in the two-pass printf path (plan Q1 b) and about 1/3 in `utf_printable`. Issue #40 asks Chris how to proceed.

## Notes for review

- `free_all_mem` and `entered_free_all_mem` (EXITFREE only) move unchanged to the C boundary file `src/nvim/memory_exitfree.c` (plan Q3). `xstrnlen` stays in memory.c (only built without strnlen).
- Plan Q2: the `mem_malloc`/`mem_free`/`mem_calloc`/`mem_realloc` hooks stay exported writable data under UNIT_TESTING, and every allocation goes through them (they are used by the unit tests' alloc_log).
- Plan Q13: memory.h keeps a hand-written attribute block for the 28 allocation functions; abi-check checks it line by line against the frozen prototypes.
- The OOM path is unchanged: retry once after `try_to_free_memory`, then `preserve_exit(e_outofmem)` with nothing owned alive. Arena block size, the half-block rule and the 4-block reuse list are unchanged; only the main thread uses the reuse list.
- Rust declares malloc/calloc/realloc/free/memchr itself with `usize` sizes (bindgen's `c_ulong` versions clash with the runtime's), in a module cbindgen ignores.
