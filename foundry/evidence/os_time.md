# Evidence pack: `os/time` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/time.c`, 216 lines, 11 exported functions, 0 static function definitions.
- C after: **deleted**. `src/nvim/os/time.h` includes the cbindgen header `time.rs.h`.
- Rust: `rust/mods/os_time/src/lib.rs`, 227 lines.

## Functions

`os_hrtime`, `os_realtime`, `os_now`, `os_delay`, `os_sleep`, `os_localtime_r`, `os_localtime`, `os_ctime_r`, `os_ctime`, `os_strptime`, `os_time`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
355bdb1052 refactor: port os/time.c to Rust
```

Port commit message:

```
refactor: port os/time.c to Rust

The eleven os/time functions move to rust/mods/os_time with their C
names and signatures. os_localtime_r keeps the TZ cache (tzset only when
$TZ changes) and, as in C, does not lock it (plan wave 2 (d)); only its
UNIX branch is ported. os_realtime's error goes to the log through
logmsg() with the C function name; os_delay's debug log is compiled in
only for Debug builds, as DLOG is. os/time.c is deleted.

Shared pieces for the rest of wave 2, in nvim-sys:
- event.rs: LOOP_PROCESS_EVENTS and LOOP_PROCESS_EVENTS_UNTIL, with the
  condition re-evaluated every round.
- log.rs: elog!/dlog!, which format in Rust and pass "%s" to logmsg()
  (plan Q1/Q2).
cbindgen writes `struct tm` for libc's tm.

diffrun: foundry/diffrun/os_time/localtime.vim (TZ changes, strptime,
strftime) is identical to pure C.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 11/11 functions match the original C prototypes |
| count-unsafe | 27 `unsafe {}` blocks, 5 `unsafe fn`, all with SAFETY comments |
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
| `os_time/localtime.vim` | 33 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
