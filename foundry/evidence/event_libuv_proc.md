# Evidence pack: `event/libuv_proc` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/event/libuv_proc.c`, 196 lines, 3 exported functions, 3 static function definitions.
- C after: **deleted**. `src/nvim/event/libuv_proc.h` includes the cbindgen header `libuv_proc.rs.h`.
- Rust: `rust/mods/event_libuv_proc/src/lib.rs`, 251 lines.

## Functions

`libuv_proc_spawn`, `libuv_proc_close`, `libuv_proc_init`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
6f91b52449 refactor: port event/libuv_proc.c to Rust
```

Port commit message:

```
refactor: port event/libuv_proc.c to Rust

Three functions in rust/mods/event_libuv_proc plus the exit and close
callbacks. LibuvProc stays C (it embeds the Proc and the uv_process_t and
is reached by pointer cast); libuv_proc_init still returns it by value.
Only the non-Windows paths are ported (plan Q13).

nvim-sys::event gains Rust versions of the static inline proc_init() and
proc_get_exepath() from event/proc.h, for the process crates.

New differential session event_libuv_proc/spawn.vim: env and clear_env,
cwd, a missing executable, exit codes and signals, pipe (not socket) stdio,
stdin "null", and setsid().

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 3/3 functions match the original C prototypes |
| count-unsafe | 31 `unsafe {}` blocks, 5 `unsafe fn`, all with SAFETY comments |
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
| `event_libuv_proc/spawn.vim` | 17 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
