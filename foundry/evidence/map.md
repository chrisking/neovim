# Evidence pack: `map` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/map.c`, 254 lines, 3 exported functions, 7 static function definitions.
- C after: kept, 258 lines, with its code behind `#ifndef __linux__` (plan Q15).
- Rust: `rust/mods/map/src/` (lib.rs), 1154 lines.

## Functions

`mh_realloc`, `mh_clear`, `pmap_del2` plus 105 macro-declared functions (`map_defs.h`, abi-check check #4): in Rust, all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
05db22348d refactor: port map.c and map_glyph_cache.c to Rust
```

Port commit message:

```
refactor: port map.c and map_glyph_cache.c to Rust

The hash maps and sets (map.c with its map_key_impl.c.h/map_value_impl.c.h
templates) move to rust/mods/map, and the glyph cache (map_glyph_cache.c)
to rust/mods/map_glyph_cache, with their C names and signatures: 105
functions in all (mh_realloc, mh_clear, pmap_del2, 50 per-key-type set
functions, 48 per-(key, value) map functions, and the 4 glyph functions).
map_glyph_cache.c is deleted. map.c keeps its code behind #ifndef __linux__
(plan Q13): on other systems hash_path_t/equal_path_t skip drive letters
and fold case, and Rust carries the Linux behaviour only. map_defs.h now
includes map.rs.h and map_glyph_cache.rs.h. Its static inlines and macros
(set_put, map_get, map_foreach, the value_init_* constants, ...) stay in C
for C callers.

This follows the approved design note in foundry/plans/wave3.md. The
Set_T/Map_T_U structs stay owned by C (bindgen); Rust views them as
instantiation that size, alignment and field offsets equal the bindgen
types. One generic core (find_bucket, get, rehash, put, delete, map_ref,
map_put_ref, map_del) keeps the C algorithm: triangular probing, the
double arithmetic of upper_bound (n * 0.77 + 0.5) and of the grow test
(size >= upper_bound * 0.9), roundup32 with the 16-bucket minimum,
tombstone-only rehash, swap-with-last delete (so keys[] order, which
map_foreach exposes, is unchanged), u32 wraparound, and abort() at the
same four consistency checks. The one difference: where C would read
hash[MH_TOMBSTONE] out of bounds in mh_delete on an inconsistent set, Rust
aborts without the read. Memory comes from xcalloc/xrealloc/xfree, since C
frees it with set_destroy/map_destroy.

Key types implement MhKey with the C hashes bit for bit: int and uint32_t
as is, uint64_t/int64_t/ptr_t through hash_uint64_t, cstr_t and String
with the h * 31 + byte loop (equal through strequal and equal_String),
path_t through path_fold_char stopping at one lone trailing separator
(equal through path_cmp), and HlEntry/ColorKey over their raw bytes, as
the C memcmp does. Compile-time asserts check that those two structs have
no padding, so reading their bytes is sound. Value types implement
MapValue with the value_init_* constants (ColorItem's -1 ids,
MTDAMAGE_PAIR_INIT, zeroed StcClick/StcClicks). Two macro_rules!
(mh_key_impl!, map_value_impl!) emit the 98 #[unsafe(no_mangle)] shims,
each one call into the inlined generic core. Each shim is also checked at
compile time against the bindgen declaration of its map_defs.h prototype
(a fn-pointer constant of the shim's type initialised with the bindgen
extern), so a type mismatch does not compile.

The glyph cache is its own small impl: keys are one NUL-separated char
array, the returned index is the byte offset that grid.c stores in every
schar_T, buckets store offset + 1 so offsets survive rehash, capacity
starts at 64 and doubles, and it always reallocs and rehashes on growth.
It calls mh_realloc by its C name, so it builds on every platform. Its
assert is assert! (plan Q6).

Shared helpers (nvim-sys): map.rs re-implements the map_defs.h inlines
hash_String/equal_String and MH_TOMBSTONE (plan Q7). abi.rs adds
c_abi_entry!, which records "<header>|<C prototype>" as a NUL-terminated
string in a .nvim_abi section of the crate's object. The section has
SHF_EXCLUDE, so it stays in libnvim_rs.a but the linker leaves it out of
nvim. The allowlist gains the map types, the map_defs.h prototypes,
path_fold_char, path_cmp and MAXPATHL (MTNode and StlClickDefinition stay
opaque), wrapper.h includes map_defs.h, and cbindgen.toml renames
MHPutStatusT to MHPutStatus.

abi-check: cbindgen does not expand macros, so map.rs.h lists only
mh_realloc, mh_clear and pmap_del2, and the frozen generated header
doesn't list the 98 macro-declared functions either. abi-check gains a
fourth check for every header named in a c_abi_entry! table. It reads the
tables from libnvim_rs.a (readelf). It takes the reference from gcc
-aux-info of that header, preprocessed with the nvim compile flags: the
non-static functions the header declares. The table must name exactly
those functions, with no duplicates. The header followed by the table
prototypes must compile with no conflicting redeclaration. Each function
must be defined in build/bin/nvim. For nvim/map_defs.h, all 105
functions pass, and a wrong type, a missing entry or a missing symbol
fails the check (tested by hand). Crates set c_header =
"nvim/map_defs.h", since there is no map.h.

Unsafe: map 88 unsafe blocks and 52 unsafe fns in source (the shim macros
count once), map_glyph_cache 34 and 7.

New differential session map/maps.vim. It covers namespace ids
(Map(String, int), iteration order of nvim_get_namespaces), 550 buffers
with interleaved wipes (Map(int, ptr_t)), and 3000 extmarks with
interleaved deletes, explicit ids and line edits (marktree maps, the
MTDamagePair map). It also covers 400 highlight groups and 20 highlight
namespaces with links, defaults, clears and nvim_get_hl(ns, {})
iteration (the HlEntry attr cache and Map(ColorKey, ColorItem)), and
combined extmark highlights read back with screenattr(). The glyph cache
gets 200 distinct 5-byte clusters drawn past several rehashes and read
back with screenstring(). v:oldfiles dedupe through ShaDa (Set(path_t))
uses /q, /q/, /q//, /a/b//, //, /é/, /m: and others. Signs are defined,
undefined and redefined (sign_getdefined order), augroups are deleted and
recreated (Map(String, int), Map(int, String)), and ShaDa history is
merged with duplicates. It is identical to the C reference (923b575e26).

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 3 Rust functions match the original C prototypes plus 105 macro-declared functions (`map_defs.h`, abi-check check #4) |
| count-unsafe | 88 `unsafe {}` blocks, 52 `unsafe fn`, all with SAFETY comments |
| Targeted specs | listed in the port agent report and BUDGET.md; every suite runs in the gate below |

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
| `map/maps.vim` | 36 | same |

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

- Design note in foundry/plans/wave3.md (Q4): Rust generics behind per-instantiation `extern "C"` shims declared with `c_abi_entry!`; abi-check check #4 compares the 105 macro-declared functions with map_defs.h.
- map.c keeps its code behind `#ifndef __linux__`; the header inlines and macros (`set_put`, `map_get`, `map_foreach`, ...) stay in C headers.
- One difference on an impossible path: where C would read `hash[MH_TOMBSTONE]` out of bounds in `mh_delete` on an inconsistent set, Rust aborts without the read.
