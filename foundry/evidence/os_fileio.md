# Evidence pack: `os/fileio` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/fileio.c`, 398 lines, 11 exported functions, 0 static function definitions.
- C after: **deleted**. `src/nvim/os/fileio.h` includes the cbindgen header `fileio.rs.h`.
- Rust: `rust/mods/os_fileio/src/lib.rs`, 471 lines.

## Functions

`file_open`, `file_open_fd`, `file_open_stdin`, `file_open_buffer`, `file_close`, `file_fsync`, `file_flush`, `file_read`, `file_try_read_buffered`, `file_write`, `file_skip`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
8e82add176 refactor: port os/fileio.c to Rust
```

Port commit message:

```
refactor: port os/fileio.c to Rust

The eleven file_* functions move to rust/mods/os_fileio with their C
names and signatures. FileDescriptor stays a C struct with its
alloc_block() buffer; reads still go through one readv() that fills the
caller's buffer and the block at once, at most one syscall per call in
non-blocking mode, and file_skip keeps its byte accounting. The flag
asserts of file_open/file_open_fd and the mode asserts stay (they are
live in RelWithDebInfo). Only the HAVE_READV path is ported.
os/fileio.c is deleted.

diffrun: foundry/diffrun/os_fileio/io.vim (sizes around the 4 KiB
buffer, readblob offsets, shada and undo files) is identical to pure C.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 11/11 functions match the original C prototypes |
| count-unsafe | 52 `unsafe {}` blocks, 12 `unsafe fn`, all with SAFETY comments |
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
| `os_fileio/io.vim` | 43 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
