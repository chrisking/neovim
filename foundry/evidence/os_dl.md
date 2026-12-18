# Evidence pack: `os/dl` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/dl.c`, 86 lines, 1 exported functions, 0 static function definitions.
- C after: **deleted**. `src/nvim/os/dl.h` includes the cbindgen header `dl.rs.h`.
- Rust: `rust/mods/os_dl/src/lib.rs`, 131 lines.

## Functions

`os_libcall`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
ed009ac17e refactor: port os/dl.c to Rust
```

Port commit message:

```
refactor: port os/dl.c to Rust

os_libcall moves to rust/mods/os_dl with its C name and signature. The
four call shapes (string or int in, string or int out) are typed Rust fn
pointers transmuted from the dlsym address; errors still go through
semsg() as `dlerror = "..."` and the library is closed on every path.
A symbol that resolves to NULL is reported like a failed lookup: C would
call through a null pointer (undefined behaviour in both languages).
os/dl.c is deleted.

diffrun: foundry/diffrun/os_dl/libcall.vim is identical to pure C.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 1/1 functions match the original C prototypes |
| count-unsafe | 20 `unsafe {}` blocks, 6 `unsafe fn`, all with SAFETY comments |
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
| `os_dl/libcall.vim` | 17 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
