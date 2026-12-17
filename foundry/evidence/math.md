# Evidence pack: `math` (wave 0 pilot)

- Branch `port/math`, built on `port/infra` (PR into rust-port after `oracle/math` #7 and
  `port/infra` merge).
- C before: `src/nvim/math.c`, 112 lines, 7 exported functions, 0 statics, no globals.
- C after: **deleted**. `src/nvim/math.h` includes only the cbindgen header `math.rs.h`.
- Rust: `rust/mods/math/src/lib.rs`.

## Line (one commit per function, C deleted in the same commit)

| Function | Rust | abi-check | math_spec |
|---|---|---|---|
| trim_to_int | `i64::clamp` then a lossless cast | ok | 14/14 |
| vim_append_digit_int | same arithmetic, wrapping ops for out-of-contract digits | ok | 14/14 |
| xpopcount | `u64::count_ones` | ok | 14/14 |
| xctz | `u64::trailing_zeros` (64 for 0, same as C) | ok | 14/14 |
| xfpclassify | match on IEEE 754 exponent/mantissa, libc `FP_*` from bindgen | ok | 14/14 |
| xisinf | via xfpclassify | ok | 14/14 |
| xisnan | via xfpclassify | ok | 14/14 |

While `xfpclassify` was in Rust and `xisinf`/`xisnan` still in C, C called Rust through
`math.rs.h`, so both directions of the boundary were exercised.

## Gate (`foundry/bin/gate origin/oracle/math`, head `0ed5299ae1`)

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (4 Rust tests) | PASS |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | PASS: 4 `unsafe {}` blocks, 1 `unsafe fn`, all with SAFETY comments |
| functionaltest | PASS: 10518 pass / 80 skip (= baseline) |
| unittest | PASS: 800 pass / 1 skip (baseline 786 + 14 oracle) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

Base is `origin/oracle/math`, not rust-port, only because the approved oracle (#7) isn't
merged yet. `git diff origin/oracle/math...port/math -- test/` is empty, so this branch adds
no test changes of its own.

## Known flakes (C code already flaky, see BASELINE.md)

Two tests failed once each in today's *other* gate runs (`port/infra`, `foundry/assess`,
which has no code changes). Interleaved A/B, 40 isolated runs each, pure-C reference vs this branch:

| Test | pure C | this branch |
|---|---|---|
| `options/autoread_spec.lua:250` bumps 'busy' on each watched buffer | 3/40 fail | 3/40 fail |
| `ui/diff_spec.lua:1751` overlapped diff blocks will be merged | 13/40 fail | 6/40 fail |

Neither touches math.c.

## Differential (`foundry/bin/diffrun foundry/diffrun/math`, reference `18fe74e2cb`)

| Session | Lines | Result |
|---|---|---|
| `floats.vim`: isinf/isnan/string/json_encode/msgpackdump/printf/vim.json on ±Inf, ±NaN, ±0, subnormal, DBL_MAX | 125 | same |
| `counts.vim`: `z{N}` incl. overflowing counts, `>`/`<` with sw 0/1/3/8 × shiftround × amounts, 7 'cinoptions', nvim__redraw validation | 125 | same |

## ABI check works

Negative test: changing `trim_to_int(x: i64)` to `i32` still **built and linked fine**,
because C callers silently adopt the new prototype and would truncate. `abi-check`
failed with `conflicting types for 'trim_to_int'`. Reverted.

## Renamed statics

None (math.c had no static functions).

## Notes for review

- Rust functions without raw-pointer arguments are safe `extern "C" fn`s. Only
  `vim_append_digit_int` (writes through `int *`) is `unsafe extern "C" fn`, with a `# Safety`
  doc. RULES.md §2 said `pub unsafe extern "C" fn` for all; the ABI is the same either way.
- `HAVE_BITSCANFORWARD64` (a CMake config check used only by math.c's MSVC path) is now unused.
  Left in place: Windows is out of scope on rust-port.
