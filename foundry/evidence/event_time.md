# Evidence pack: `event/time` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/event/time.c`, 75 lines, 4 exported functions, 4 static function definitions.
- C after: **deleted**. `src/nvim/event/time.h` includes the cbindgen header `time.rs.h`.
- Rust: `rust/mods/event_time/src/lib.rs`, 137 lines.

## Functions

`time_watcher_init`, `time_watcher_start`, `time_watcher_stop`, `time_watcher_close`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
b32708fc12 refactor: port event/time.c to Rust
```

Port commit message:

```
refactor: port event/time.c to Rust

The four time_watcher_* functions move to rust/mods/event_time with
their C names and signatures. The uv_timer_t stays embedded in the C
TimeWatcher; the libuv callbacks recover the watcher from handle->data,
and expiry and close are delivered as events on watcher->events (or run
at once without a queue). A blockable timer still skips an expiry while
its previous event is unprocessed. event/time.c is deleted.

nvim-sys: event::create_event, the CREATE_EVENT macro (queue the event,
or call the handler directly when there is no queue).

diffrun: foundry/diffrun/event_time_signal/timers.vim (firing order,
repeat, pause/stop, self-stop, SIGUSR1) is identical to pure C.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 4/4 functions match the original C prototypes |
| count-unsafe | 23 `unsafe {}` blocks, 8 `unsafe fn`, all with SAFETY comments |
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
| `event_time_signal/timers.vim` | 7 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
