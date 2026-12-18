# Evidence pack: `event/proc` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/event/proc.c`, 467 lines, 8 exported functions, 10 static function definitions.
- C after: **deleted**. `src/nvim/event/proc.h` includes the cbindgen header `proc.rs.h`.
- Rust: `rust/mods/event_proc/src/lib.rs`, 748 lines.

## Functions

`proc_spawn`, `proc_teardown`, `proc_close_streams`, `proc_wait`, `proc_stop`, `proc_free`, `exit_on_closed_chan`: all keep their C names and signatures (abi-check ok).

Stay in C (in abi.h, not ported): `__gcov_flush`: not a proc.c function: the gcov runtime declaration (nvim-sys has gcov_flush() for USE_GCOV builds).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
61a8640f87 refactor: port event/proc.c to Rust
```

Port commit message:

```
refactor: port event/proc.c to Rust

proc_spawn, proc_teardown, proc_close_streams, proc_wait, proc_stop,
proc_free and exit_on_closed_chan move to rust/mods/event_proc, with the
static helpers: children_kill_cb, proc_close_event, decref, proc_close,
flush_stream, proc_close_handles, exit_delay_cb, exit_event, on_proc_exit
and on_proc_stream_close.

The crate calls the ported libuv_proc, stream, rstream and os/time crates
directly. It reaches os_proc_tree_kill and pty_proc_* through nvim-sys,
because they are Linux-only Rust (C elsewhere). proc_is_tearing_down and
exit_need_delay become atomics, used on the main thread only. kv_push on
loop->children keeps kvec's growth (8, then doubling, with xrealloc).

flush_stream keeps the post-exit drain limit as in C (plan (d)): if
uv_recv_buffer_size fails, as it does on pipes, the limit is one
ARENA_BLOCK_SIZE. on_proc_exit's ILOG keeps C's odd "status=%d" PRIu64
text. exit_event calls os_exit/preserve_exit with no Rust resources live
(Q8).

nvim-sys gains gcov_flush(), which calls __gcov_flush only when the C flags
have -DUSE_GCOV, as proc_spawn did under #ifdef USE_GCOV.

New differential session event_proc/stop.vim: jobwait timeouts and
reaped jobs, jobstop with SIGTERM ignored (SIGKILL after the 2 s timeout),
the interrupt option, exit vs stdout ordering, output after exit, teardown
of a child nvim with plain, TERM-ignoring, detached and pty jobs, and an
embedded nvim exiting when its channel closes.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | 133 `unsafe {}` blocks, 18 `unsafe fn`, all with SAFETY comments |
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
| `event_proc/stop.vim` | 20 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
