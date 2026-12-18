# Evidence pack: `event/wstream` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/event/wstream.c`, 183 lines, 7 exported functions, 1 static function definitions.
- C after: **deleted**. `src/nvim/event/wstream.h` includes the cbindgen header `wstream.rs.h`.
- Rust: `rust/mods/event_wstream/src/lib.rs`, 275 lines.

## Functions

`wstream_init_fd`, `wstream_init_stream`, `wstream_init`, `wstream_set_write_cb`, `wstream_write`, `wstream_new_buffer`, `wstream_release_wbuffer`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
4d9d6aea07 refactor: port event/wstream.c to Rust
```

Port commit message:

```
refactor: port event/wstream.c to Rust

Seven functions in rust/mods/event_wstream; the write request stays an
xmalloc'd struct handed to libuv. Calls into event/stream go straight to
the Rust crate.

Differential session event_streams/jobs.vim gains a write to stderr
redirected to a regular file (the synchronous uv_fs_write path).

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | 36 `unsafe {}` blocks, 8 `unsafe fn`, all with SAFETY comments |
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
