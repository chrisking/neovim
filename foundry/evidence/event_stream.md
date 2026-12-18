# Evidence pack: `event/stream` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/event/stream.c`, 150 lines, 4 exported functions, 1 static function definitions.
- C after: **deleted**. `src/nvim/event/stream.h` includes the cbindgen header `stream.rs.h`.
- Rust: `rust/mods/event_stream/src/lib.rs`, 206 lines.

## Functions

`stream_set_blocking`, `stream_init`, `stream_may_close`, `stream_close_handle`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
b0fecce9c8 refactor: port event/stream.c to Rust
4de6d36958 refactor: move four SAFETY comments next to their unsafe blocks
```

Port commit message:

```
refactor: port event/stream.c to Rust

The four stream functions move to rust/mods/event_stream with their C
names and signatures. Stream stays a C struct with its libuv handle
inside; stream_init picks the idle handle for regular files and a pipe
for pipes/ttys, as before, and stream_close_handle still runs
before_close_cb under a pending request and closes the handle once.
stream_set_blocking keeps its private loop. Only the non-Windows paths
are ported (plan Q13). event/stream.c is deleted.

nvim-sys: ilog!, compiled in only for Debug builds like ILOG.

diffrun: foundry/diffrun/event_streams/jobs.vim (job pipes, chansend,
stdin from a file and from a pipe) is identical to pure C.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 4/4 functions match the original C prototypes |
| count-unsafe | 32 `unsafe {}` blocks, 4 `unsafe fn`, all with SAFETY comments |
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
