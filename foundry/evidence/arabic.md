# Evidence pack: `arabic` (wave 1)

- Branch `port/arabic`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/arabic.c`, 344 lines, 3 exported functions,
  7 static functions (find_achar, chg_c_laa2i, chg_c_laa2f, can_join, A_is_iso, A_is_ok, A_is_valid).
- C after: **deleted**. `src/nvim/arabic.h` includes the cbindgen header `arabic.rs.h`.
- Rust: `rust/mods/arabic/src/lib.rs`, 349 lines.

## Functions

`arabic_maycombine`, `arabic_combine`, `arabic_shape`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
945cfb12ff refactor: port arabic.c to Rust
arabic_maycombine, arabic_combine and arabic_shape move to
rust/mods/arabic with their C names and signatures. The letter table
is unchanged (checked row by row against the C one) and still searched
by binary search; 'arabicshape' and 'termbidi' are read from the C
option globals.
One deliberate difference: arabic_shape() on U+FEFF (byte order mark)
dereferenced NULL in C; it now returns the character
unchanged. The only caller (grid.c) never passes it.
arabic.c is deleted.
f7b2defb0b test(arabic): randomized shaping over letters, forms and extreme ints
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 6: table_is_sorted, finds_every_letter_and_nothing_else, shapes_beh, joins_lam_alef, byte_order_mark_is_returned_unchanged, random_contexts_shape_sanely |
| abi-check | PASS: 3/3 functions match the original C prototypes |
| count-unsafe | 3 `unsafe {}` blocks, 1 `unsafe fn`, all with SAFETY comments |
| Targeted specs | functional arabic_spec 7, old test_arabic 11, multibyte 23, mode_cmdline 8, options 9 |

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
| `arabic/shape.vim` | 257 | same |

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
