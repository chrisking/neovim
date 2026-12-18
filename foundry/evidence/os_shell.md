# Evidence pack: `os/shell` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/shell.c`, 1349 lines, 8 exported functions, 16 static function definitions.
- C after: kept, 1353 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C). `src/nvim/os/shell.h` includes the cbindgen header `shell.rs.h`.
- Rust: `rust/mods/os_shell/src/lib.rs`, 2016 lines.

## Functions

`os_expand_wildcards`, `shell_build_argv`, `shell_free_argv`, `shell_argv_to_str`, `os_call_shell`, `call_shell`, `get_cmd_output`, `os_system`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
f63c6d3dd0 refactor: port os/shell.c (Linux code) to Rust
```

Port commit message:

```
refactor: port os/shell.c (Linux code) to Rust

The 8 functions of os/shell.c move to rust/mods/os_shell, gated on
target_os = "linux" (plan Q13), with the static helpers: shell wildcard
expansion for every style (echo, csh glob, Posix vimglob, bash globstar,
zsh print -N, backtick commands, fish begin/end), argv building from
'shell', 'shellcmdflag', 'shellxquote' and 'shellxescape', :! and
filters, system()-style capture, the throttled :! output with its
skipped-output ring, and write_output for :r !cmd. shell.c keeps its
MSWIN code (in do_os_system) behind #ifndef __linux__.

The function statics (did_find_nul, the throttle state, the ring) are
Rust statics, used on the main thread only (plan Q6). buf_T and win_T
stay opaque: b_p_bin, b_op_start/b_op_end lnum and b_no_eol_lnum join the
nvim_field_offsets enum in wrapper.h, and a new nvim_win_offsets enum
gives w_cursor.lnum. The kvec macros used here (kv_concat_len, kv_push,
kv_destroy, kv_roundup32) become local helpers with the same growth
rule. The temp files that the shell writes are read with std::fs
instead of fopen/fseek/fread; the error paths and messages are the same.
tokenize/word_length stop at the NUL where C would read past it after a
trailing backslash inside quotes.

New differential session os_shell/shell.vim: system()/systemlist() with
input, NULs and exit codes, :! output and "shell returned", :r !cmd with
CR, CRLF, NUL and a missing EOL (and 'binary'), filters and :w !cmd,
large :! output, an empty or missing 'shell', 'shell' with quoted
arguments, 'shellxquote'/'shellxescape', the 'verbose' command echo
including the 256-byte argv cut, and wildcard expansion through sh,
backticks, and fake zsh (NUL and space output, and the did_find_nul
memory), csh (-f, nonomatch) and fish shells that log their arguments.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 8/8 functions match the original C prototypes |
| count-unsafe | 285 `unsafe {}` blocks, 28 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: unit os 176, unit path 79, vimscript 655, ex_cmds 502, legacy 630, editor 743, options 153, core 294, ui 2121, lua 1603, terminal 555, plugin 806, api 1503, shada 291, autocmd 232, provider 111; 22 oldtest files (1249 tests) |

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
| `os_shell/shell.vim` | 153 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).

## Notes for review

- The temp files the shell writes are read with std::fs instead of fopen/fseek/fread; the error paths and messages are the same.
- tokenize/word_length stop at the NUL where C reads past it after a trailing backslash inside quotes (C over-read; no defined behaviour to keep).
