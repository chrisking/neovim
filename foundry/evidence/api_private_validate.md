# Evidence pack: `api/private/validate` (wave 1)

- Branch `port/validate`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/api/private/validate.c`, 100 lines, 5 exported functions,
  0 static functions.
- C after: **deleted**. `src/nvim/api/private/validate.h` includes the cbindgen header `validate.rs.h`.
- Rust: `rust/mods/api_private_validate/src/lib.rs`, 221 lines.

## Functions

`api_err_invalid`, `api_err_exp`, `api_err_required`, `api_err_conflict`, `check_string_array`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
8085d11f3b refactor(api): port api/private/validate.c to Rust
All five functions move to rust/mods/api_private_validate and keep their
C names and signatures (abi-check). The messages are still formatted by
api_set_error() with the same format strings, so the text is unchanged;
the number case uses %lld with a long long, which prints the same as
PRId64. validate.c is deleted; validate.h keeps the VALIDATE* macros and
includes the cbindgen prototypes.
nvim-sys now exposes Error, Array, Object, String, ObjectType,
ErrorType, api_set_error and api_typename.
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 0: (none: the logic needs C globals; covered by the specs below) |
| abi-check | PASS: 5/5 functions match the original C prototypes |
| count-unsafe | 21 `unsafe {}` blocks, 7 `unsafe fn`, all with SAFETY comments |
| Targeted specs | API functional specs 1494 pass / 5 pending; lua/api_spec 16 |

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
| `validate/errors.vim` | 31 | same |

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
