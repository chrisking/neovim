# Evidence pack: `event/rstream` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/event/rstream.c`, 248 lines, 10 exported functions, 7 static function definitions.
- C after: **deleted**. `src/nvim/event/rstream.h` includes the cbindgen header `rstream.rs.h`.
- Rust: `rust/mods/event_rstream/src/lib.rs`, 389 lines.

## Functions

`rstream_init_fd`, `rstream_init_stream`, `rstream_init`, `rstream_start_inner`, `rstream_start`, `rstream_stop_inner`, `rstream_stop`, `rstream_available`, `rstream_consume`, `rstream_may_close`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
92c7c1557b refactor: port event/rstream.c to Rust
```

Port commit message:

```
refactor: port event/rstream.c to Rust

Ten functions in rust/mods/event_rstream plus the static libuv and event
callbacks. The read buffer stays one arena block from alloc_block. The
close-on-error DLOG becomes dlog! (debug builds only, as before).

Differential session event_streams/jobs.vim gains 100000-line job output,
both buffered and streamed.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 10/10 functions match the original C prototypes |
| count-unsafe | 56 `unsafe {}` blocks, 16 `unsafe fn`, all with SAFETY comments |
| Targeted specs | Run before the commit (see the session log in BUDGET.md); every suite runs in the gate below. |

## Gate

`foundry/bin/gate` on `port/wave2` at `4767ef5a9e` (all 29 wave 2 modules), quiet machine, 2026-12-18 (logs: build/gate-logs/20261218T113948):

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (33 Rust tests, all crates) | PASS |
| abi-check | PASS: 39 modules, 372 functions + data symbol `hash_removed` |
| count-unsafe | PASS: 3024 `unsafe {}` blocks, 472 `unsafe fn` in total, all with SAFETY comments |
| functionaltest | PASS: 10570 pass / 80 skip (the 80 baseline skips); no flake reruns needed |
| unittest | PASS: 840 pass / 1 skip (the baseline skip, typval_spec.lua:2383) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

`git diff origin/rust-port...port/wave2 -- test/` is empty.

## Differential (`foundry/bin/diffrun --ref 18fe74e2cb`, pure C, at the PR head)

| Session | Lines | Result |
|---|---|---|
| `event_streams/jobs.vim` | 15 | same (after 4767ef5a9e; it differed once from chunk splitting, which the pure-C reference also shows) |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
