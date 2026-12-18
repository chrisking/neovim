# Evidence pack: `os/mem` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/mem.c`, 13 lines, 1 exported functions, 0 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/os_mem/src/lib.rs`, 19 lines.

## Functions

`os_get_total_mem_kib`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
22d2a9dc3c refactor: port os/mem.c to Rust
```

Port commit message:

```
refactor: port os/mem.c to Rust

os_get_total_mem_kib moves to rust/mods/os_mem with its C name and
signature: total memory from libuv, in KiB. os.h now includes the
cbindgen header. os/mem.c is deleted.

It has no callers in src/; test/unit/os/mem_spec.lua (wave 2 oracle)
checks it against /proc/meminfo.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 1/1 functions match the original C prototypes |
| count-unsafe | 1 `unsafe {}` blocks, 0 `unsafe fn`, all with SAFETY comments |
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

No session: the module has no callers in src/ (covered by its unit spec).

## Renamed statics

None: no static is exported (wave 2 defines no exported data).

## Notes for review

- No callers in src/: covered by test/unit/os/mem_spec.lua, so there is no diffrun session.
