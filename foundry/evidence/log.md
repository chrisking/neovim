# Evidence pack: `log` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/log.c`, 382 lines, 8 exported functions, 4 static function definitions.
- C after: **deleted**. `src/nvim/log.h` includes the cbindgen header `log.rs.h`.
- Rust: `rust/mods/log/src/lib.rs`, 344 lines.

## Functions

`log_init`, `log_lock`, `log_unlock`, `log_uv_handles`, `open_log_file`, `log_callstack_to_file`, `log_callstack`: all keep their C names and signatures (abi-check ok).

Stay in C (in abi.h, not ported): `logmsg`: kept in the C shim src/nvim/log_shim.c (variadic; plan Q1).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
f7ebf93323 refactor: port log.c to Rust, keeping logmsg in a C shim
```

Port commit message:

```
refactor: port log.c to Rust, keeping logmsg in a C shim

Per plan Q1, the C-variadic logmsg() and its formatting core
(do_log_to_file, v_do_log_to_file, with the instance-name logic) move
unchanged into src/nvim/log_shim.c, a C boundary like lua/base64 (#19).
The rest of log.c moves to rust/mods/log: log_init, log_lock, log_unlock,
log_uv_handles, open_log_file, log_callstack and log_callstack_to_file,
with log_path_init and log_try_create. log_callstack* are gated on
target_os = "linux" (C had HAVE_EXECINFO_BACKTRACE).

Two changes at the boundary, so that Rust exports exactly log.c's
functions (abi-check):
- do_log_to_file is no longer static: Rust's open_log_file and
  log_callstack_to_file call it, as log.c did.
- did_log_init is now a global defined in log_shim.c (declared in log.h).
  logmsg reads it and Rust's log_init sets it.

The log path, the recursive mutex and the path buffer are Rust statics.
The path is written only by log_init at startup, then read under the log
mutex, as in C. open_log_file still logs "open_log_file" as the function
name (log_open_fail_spec matches it).

New differential session log/logfile.vim: $NVIM_LOG_FILE valid, a
directory, unwritable, empty and unset; the $XDG_STATE_HOME/nvim/logs and
./nvim.log fallbacks; $__NVIM_LOG_FILE_WANT; and the log line format and
instance name, plain and as a child of $NVIM.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | 50 `unsafe {}` blocks, 3 `unsafe fn`, all with SAFETY comments |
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
| `log/logfile.vim` | 15 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).

## Notes for review

- log.c is deleted, but logmsg, do_log_to_file and v_do_log_to_file move unchanged into the C shim `src/nvim/log_shim.c` (plan Q1, a C boundary like lua/base64 #19).
- **New C symbols:** `do_log_to_file` is no longer static (Rust calls it, as log.c did), and `did_log_init` becomes a global defined in log_shim.c and declared in log.h (logmsg reads it, Rust's log_init sets it).
