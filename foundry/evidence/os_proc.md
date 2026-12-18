# Evidence pack: `os/proc` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/proc.c`, 287 lines, 4 exported functions, 1 static function definitions.
- C after: kept, 293 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C). `src/nvim/os/proc.h` includes the cbindgen header `proc.rs.h`.
- Rust: `rust/mods/os_proc/src/lib.rs`, 153 lines.

## Functions

`os_proc_tree_kill`, `os_proc_children`, `os_proc_running`: all keep their C names and signatures (abi-check ok).

Stay in C (in abi.h, not ported): `os_proc_info`: Windows only (MSWIN), plan Q13.

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
9edaf29dcc refactor: port os/proc.c (Linux code) to Rust
```

Port commit message:

```
refactor: port os/proc.c (Linux code) to Rust

os_proc_tree_kill, os_proc_children and os_proc_running move to
rust/mods/os_proc, gated on target_os = "linux". Per plan Q13, the
Windows, Apple and BSD code stays in proc.c, now compiled only when
__linux__ is not defined. cbindgen.toml gains a [defines] entry so the
generated prototypes carry the matching #if.

The fscanf("%d") loop over /proc/<pid>/task/<pid>/children becomes a small
scanner with a Rust test.

New differential session os_proc/children.vim: child listing, invalid
and missing pids, jobstop of a process group, and SIGKILL escalation.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 3/3 functions match the original C prototypes |
| count-unsafe | 8 `unsafe {}` blocks, 1 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: core/job_spec 68, core/job_flush_spec 2, core/job_teardown_spec 2, core/channels_spec 18, core/exit_spec 16, core/main_spec 9, core/startup_spec 86, core/remote_spec 13, core/pty_defaults_spec 2, api/proc_spec 4, api/channel_spec 12, api/server_requests_spec 19, api/server_notifications_spec 4, api/ui_spec 9, lua/system_spec 20, ui/embed_spec 15, autocmd/termxx_spec 17, vimscript/system_spec 41, terminal 555 |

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
| `os_proc/children.vim` | 10 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
