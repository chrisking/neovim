# Evidence pack: `os/pty_proc_unix` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/pty_proc_unix.c`, 464 lines, 10 exported functions, 6 static function definitions.
- C after: kept, 475 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C). `src/nvim/os/pty_proc_unix.h` includes the cbindgen header `pty_proc_unix.rs.h`.
- Rust: `rust/mods/os_pty_proc_unix/src/lib.rs`, 519 lines.

## Functions

`pty_proc_spawn`, `pty_proc_tty_name`, `pty_proc_resize`, `pty_proc_resume`, `pty_proc_flush_master`, `pty_proc_close`, `pty_proc_close_master`, `pty_proc_teardown`, `pty_proc_init`: all keep their C names and signatures (abi-check ok).

Stay in C (in abi.h, not ported): `vim_forkpty`: only built without HAVE_FORKPTY; Linux has forkpty.

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
74f8e955a4 refactor: port os/pty_proc_unix.c (Linux parent side) to Rust
```

Port commit message:

```
refactor: port os/pty_proc_unix.c (Linux parent side) to Rust

pty_proc_spawn, pty_proc_tty_name, pty_proc_resize, pty_proc_resume,
pty_proc_flush_master, pty_proc_close, pty_proc_close_master,
pty_proc_teardown and pty_proc_init move to rust/mods/os_pty_proc_unix,
with init_termios, set_duplicating_descriptor and the SIGCHLD handler
chld_handler. They are gated on target_os = "linux" (plan Q13); the code
for other Unix systems stays in pty_proc_unix.c behind #ifndef __linux__.

Per plan Q9 the post-fork child stays in C on every platform, so no Rust
code runs between fork() and exec(). It was the static init_child(); it is
now the exported pty_proc_init_child(), which the Rust pty_proc_spawn()
calls in the child. vim_forkpty/vim_login_tty are only built without
HAVE_FORKPTY (not on Linux) and are unchanged.

C calls cfsetispeed()/cfsetospeed() with the number 38400 rather than
B38400. glibc rejects it, so a pty job starts at "speed 0 baud". The port
keeps that; the new differential session pins it (a first draft that used
B38400 showed up there as a difference).

The <sys/wait.h> status macros become small const fns with a Rust test.

New differential session os_pty_proc/pty.vim: stty -a, initial and
resized sizes, tty name, session leader and controlling tty, inherited
fds, exit codes and signals, a missing executable, env and cwd, several
pty jobs reaped together, jobstop with SIGTERM ignored, and :terminal.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 9/9 functions match the original C prototypes |
| count-unsafe | 54 `unsafe {}` blocks, 10 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: terminal 555, core/channels_spec.lua 18, core/job_spec.lua 68, autocmd/termxx_spec.lua 17, lua/system_spec.lua 20 |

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
| `os_pty_proc/pty.vim` | 19 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).

## Notes for review

- Only the parent side is in Rust. The post-fork child stays in C on every platform (plan Q9) as the new function **`pty_proc_init_child()`** in pty_proc_unix.c, which Rust's pty_proc_spawn calls in the child.
- Keeps C's `cfsetispeed(termios, 38400)` (not `B38400`); the diffrun session pins it.
