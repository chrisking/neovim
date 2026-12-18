# Evidence pack: `garray` (wave 1)

- Branch `port/garray`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/garray.c`, 220 lines, 11 exported functions,
  0 static functions.
- C after: **deleted**. `src/nvim/garray.h` includes the cbindgen header `garray.rs.h`.
- Rust: `rust/mods/garray/src/lib.rs`, 383 lines.

## Functions

`ga_clear`, `ga_clear_strings`, `ga_init`, `ga_set_growsize`, `ga_grow`, `ga_remove_duplicate_strings`, `ga_concat_strings`, `ga_concat`, `ga_concat_len`, `ga_append`, `ga_append_via_ptr`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
9e4d929db1 refactor: port garray.c to Rust
The eleven ga_* functions move to rust/mods/garray with their C names
and signatures. garray_T stays a C type: the GA_* macros in garray.h
still use its fields directly. Growth (by max(n, growsize, len/2),
zeroed), E1240 on overflow, duplicate removal and string joins keep the
C behaviour. Warnings still go through logmsg() with the same text; the
logged line number is now the Rust one. garray.c is deleted.
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 0: (none: the logic needs C globals; covered by the specs below) |
| abi-check | PASS: 11/11 functions match the original C prototypes |
| count-unsafe | 47 `unsafe {}` blocks, 16 `unsafe fn`, all with SAFETY comments |
| Targeted specs | unit garray_spec 12, full unittest 828, functional vimscript 638 |

## Gate

`foundry/bin/gate` on `port/wave1` at `16a48901f2` (all nine modules merged), quiet machine, 2026-12-17:

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (26 Rust tests, all crates) | PASS |
| abi-check | PASS: 10 modules, 69 functions + data symbol `hash_removed` |
| count-unsafe | PASS: 285 `unsafe {}` blocks, 85 `unsafe fn` in total, all with SAFETY comments |
| functionaltest | PASS: 10525 pass / 80 skip of 10605 (baseline 10598 + 7 wave 1 oracle tests); no flake reruns needed |
| unittest | PASS: 828 pass / 1 skip (the skip is the baseline one) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

`git diff origin/rust-port...port/wave1 -- test/` is empty.

## Differential (`foundry/bin/diffrun --ref 18fe74e2cb`, pure C)

| Session | Lines | Result |
|---|---|---|
| `garray/grow.vim` | 12 | same |

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
