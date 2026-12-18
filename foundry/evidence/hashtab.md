# Evidence pack: `hashtab` (wave 1)

- Branch `port/hashtab`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/hashtab.c`, 457 lines, 15 exported functions,
  1 static functions (hash_may_resize).
- C after: **deleted**. `src/nvim/hashtab.h` includes the cbindgen header `hashtab.rs.h`.
- Rust: `rust/mods/hashtab/src/lib.rs`, 535 lines.

## Functions

`hash_init`, `hash_clear`, `hash_clear_all`, `hash_find`, `hash_find_len`, `hash_lookup`, `hash_debug_results`, `hash_add`, `hash_add_item`, `hash_remove`, `hash_lock`, `hash_unlock`, `hash_hash`, `hash_hash_len`, `_hash_key_removed`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
e018e389e1 refactor(hashtab): port hashtab.c to Rust
hashtab_T and hashitem_T stay C types (HASHTAB_ITER and many callers
read them). The hash function, probe sequence and grow/shrink rules are
unchanged, so dict iteration order is identical; foundry/diffrun/hashtab
records it across grow, shrink and removed-slot reuse.
hash_removed stays an exported data symbol (HI_KEY_REMOVED is its
address).
Differences from C:
- hash_lookup() compares the stored key as a whole string. For a key
  with a NUL inside its first key_len bytes, C's strncmp() test could
  read past the stored key; here such a key never matches.
- hash_may_resize() always copies the small array to a temporary when
  it is the old array (C did so only when it was also the new array).
  The rehashed result is the same.
- hash_debug_results() is empty: the C build never defines HT_DEBUG.
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 1: hash_values |
| abi-check | PASS: 15/15 functions match the original C prototypes; data symbol `hash_removed` 1 byte, writable (abi-data.txt) |
| count-unsafe | 50 `unsafe {}` blocks, 16 `unsafe fn`, all with SAFETY comments |
| Targeted specs | unit hashtab_spec 9, full unittest 828, functional vimscript 638, api 1494, lua/vim_spec 131, core 284, ex_cmds 498, old test_listdict/vimscript/functions/eval_stuff/let/usercommands |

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
| `hashtab/order.vim` | 31 | same |

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
