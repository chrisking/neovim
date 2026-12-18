# Evidence pack: `os/signal` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/signal.c`, 273 lines, 6 exported functions, 4 static function definitions.
- C after: **deleted**. `src/nvim/os/signal.h` includes the cbindgen header `signal.rs.h`.
- Rust: `rust/mods/os_signal/src/lib.rs`, 255 lines.

## Functions

`signal_init`, `signal_teardown`, `signal_start`, `signal_stop`, `signal_reject_deadly`, `signal_accept_deadly`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
59d65e50e5 refactor: port os/signal.c to Rust
```

Port commit message:

```
refactor: port os/signal.c to Rust

Six functions in rust/mods/os_signal. The nine SignalWatchers are
zero-initialized statics that never move (libuv points into them), main
thread only. deadly_signal is `-> !` and holds nothing owned at
preserve_exit. On Linux every `#ifdef SIG...` branch is compiled, so all
are ported; the MSWIN-only lines are dropped (plan Q13).

nvim-sys: a hand-written `sig` module for signal()/SIG_IGN (an integer
cast to a handler in C); buf_T stays opaque, with b_fname reached through
an offset the C compiler computes in wrapper.h.

New differential sessions os_signal/signals.vim and autowrite.vim: every
handled signal sent to a child nvim (messages, exit codes, v:dying,
Signal autocommands), and 'autowriteall' on SIGHUP, SIGTERM and SIGTSTP.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 6/6 functions match the original C prototypes |
| count-unsafe | 22 `unsafe {}` blocks, 1 `unsafe fn`, all with SAFETY comments |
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
| `os_signal/signals.vim` | 10 | same |
| `os_signal/autowrite.vim` | 4 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
