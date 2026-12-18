# Evidence pack: `linematch` (wave 1)

- Branch `port/linematch`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/linematch.c`, 404 lines, 2 exported functions,
  8 static functions (line_len, matching_chars_iwhite, matching_chars, count_n_matched_chars, try_possible_paths, unwrap_indexes, populate_tensor, test_charmatch_paths).
- C after: **deleted**. `src/nvim/linematch.h` includes the cbindgen header `linematch.rs.h`.
- Rust: `rust/mods/linematch/src/lib.rs`, 544 lines.

## Functions

`fastforward_buf_to_lnum`, `linematch_nbuffers`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
31f5433b73 refactor(diff): port linematch.c to Rust
linematch_nbuffers and fastforward_buf_to_lnum move to
rust/mods/linematch with their C names and signatures. The tensor of
path nodes is a Vec indexed by cell instead of an xmalloc'd array of
pointers; the order in which cells, decisions and ties are visited is
unchanged, so the chosen alignment is the same. The decisions array is
still xmalloc'd for the caller to free.
The iwhite comparison keeps reading the byte after a line, as the C
code does (the line's newline, or the NUL ending a Lua string), because
that byte can count as a match.
linematch.c is deleted.
e922d1c217 test(linematch): randomized check that every path is complete
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 5: matching_chars_examples, iwhite_ignores_blanks_and_reads_the_terminator, fastforward, two_buffers_align_by_characters, random_blocks_give_a_complete_path |
| abi-check | PASS: 2/2 functions match the original C prototypes |
| count-unsafe | 27 `unsafe {}` blocks, 7 `unsafe fn`, all with SAFETY comments |
| Targeted specs | diff_linematch_spec 2, text_spec 6, ui/linematch_spec 35, xdiff_spec 7, old test_diffmode 90 |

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
| `linematch/random.vim` | 809 | same |

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
