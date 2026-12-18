# Evidence pack: `os/stdpaths` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/stdpaths.c`, 290 lines, 8 exported functions, 1 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/os_stdpaths/src/lib.rs`, 319 lines.

## Functions

`get_appname`, `appname_is_valid`, `stdpaths_get_xdg_var`, `get_xdg_home`, `stdpaths_user_cache_subpath`, `stdpaths_user_conf_subpath`, `stdpaths_user_data_subpath`, `stdpaths_user_state_subpath`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
1fa6437583 refactor: port os/stdpaths.c to Rust
```

Port commit message:

```
refactor: port os/stdpaths.c to Rust

Eight functions in rust/mods/os_stdpaths (header: nvim/os/os.h). Only the
POSIX tables are ported (plan Q13). xdg_remove_duplicate keeps C's NULL
result when the list holds no directory, and stdpaths_user_state_subpath
keeps the comma-escaping loop as written.

New differential session os_stdpaths/xdg.vim: 15 environments (set, empty,
unset and duplicate XDG variables, commas in the state dir, valid and
invalid NVIM_APPNAME values).

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 8/8 functions match the original C prototypes |
| count-unsafe | 28 `unsafe {}` blocks, 5 `unsafe fn`, all with SAFETY comments |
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
| `os_stdpaths/xdg.vim` | 19 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
