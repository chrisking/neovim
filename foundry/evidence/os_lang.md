# Evidence pack: `os/lang` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/lang.c`, 376 lines, 8 exported functions, 5 static function definitions.
- C after: kept, 382 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C). `src/nvim/os/lang.h` includes the cbindgen header `lang.rs.h`.
- Rust: `rust/mods/os_lang/src/lib.rs`, 397 lines.

## Functions

`get_mess_lang`, `set_lang_var`, `init_locale`, `ex_language`, `free_locales`, `get_lang_arg`, `get_locales`, `lang_init`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
11b4a9d12d refactor: port os/lang.c (Linux code) to Rust
```

Port commit message:

```
refactor: port os/lang.c (Linux code) to Rust

The eight functions move to rust/mods/os_lang, gated on target_os =
"linux" like os/proc; the Windows (no LC_MESSAGES) and macOS lang_init
code stays in lang.c, compiled when __linux__ is not defined (plan Q13).
On Linux lang_init is empty, as before. free_locales is now always
defined (C had it only under EXITFREE; callers are unchanged).

nvim-sys: exarg_T and FILE stay opaque (eap->arg through a compiler-
computed offset); a hand-written `intl` module declares glibc's
_nl_msg_cat_cntr, which C declared locally.

New differential session os_lang/language.vim: queries, abbreviations,
setting each category, E197, the v:lang family and environment side
effects, and locale completion.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 8/8 functions match the original C prototypes |
| count-unsafe | 58 `unsafe {}` blocks, 1 `unsafe fn`, all with SAFETY comments |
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
| `os_lang/language.vim` | 34 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
