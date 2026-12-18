# Evidence pack: `os/users` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/users.c`, 234 lines, 7 exported functions, 2 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/os_users/src/lib.rs`, 277 lines.

## Functions

`os_get_usernames`, `os_get_username`, `os_get_uname`, `os_get_userdir`, `free_users`, `get_users`, `match_user`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
9b1d66d8ae refactor: port os/users.c to Rust
```

Port commit message:

```
refactor: port os/users.c to Rust

The seven os/users functions move to rust/mods/os_users with their C
names and signatures. The user-name cache stays a C-layout garray_T in a
static, filled once from getpwent() plus $USER via getpwnam(); get_users
is still handed to ExpandGeneric() as a C function pointer. Only the
passwd (HAVE_PWD_FUNCS) code is ported (plan Q13). os/users.c is deleted.

nvim-sys: allowlist kind `opaque` for types Rust only passes by pointer
(expand_T here), so their fields don't pull in half of Nvim.

diffrun: foundry/diffrun/os_users/names.vim (~user completion and
expansion) is identical to pure C.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | 42 `unsafe {}` blocks, 8 `unsafe fn`, all with SAFETY comments |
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
| `os_users/names.vim` | 14 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
