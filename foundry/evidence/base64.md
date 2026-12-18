# Evidence pack: `base64` (wave 1)

- Branch `port/base64`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/base64.c`, 203 lines, 2 exported functions,
  2 static functions (vim_htobe64, vim_htobe32).
- C after: **deleted**. `src/nvim/base64.h` includes the cbindgen header `base64.rs.h`.
- Rust: `rust/mods/base64/src/lib.rs`, 265 lines.

## Functions

`base64_encode`, `base64_decode`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
2e8b667d6d refactor: port base64.c to Rust
base64_encode and base64_decode move to rust/mods/base64 with their C
names and signatures. The codec is plain Rust (with tests: RFC 4648
vectors, every length and byte, invalid input); the extern functions
only allocate the result with xmalloc() as before. Decoding keeps the C
rules: length a multiple of 4, at most two '=', leftover bits zero.
base64.c is deleted.
4517db421c test(base64): randomized check that decode accepts exactly canonical input
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 4: rfc4648_vectors, round_trips_every_byte_and_length, rejects_invalid_input, decode_accepts_exactly_canonical_encodings |
| abi-check | PASS: 2/2 functions match the original C prototypes |
| count-unsafe | 8 `unsafe {}` blocks, 2 `unsafe fn`, all with SAFETY comments |
| Targeted specs | lua/base64_spec 2, clipboard_spec 5, img_spec 5 |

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
| `base64/codec.vim` | 349 | same |

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
