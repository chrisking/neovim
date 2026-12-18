# Evidence pack: `os/env` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/env.c`, 1304 lines, 32 exported functions, 5 static function definitions.
- C after: kept, 1310 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C).
- Rust: `rust/mods/os_env/src/lib.rs`, 1649 lines.

## Functions

`env_init`, `env_name_len`, `os_getenv`, `os_getenv_buf`, `os_getenv_noalloc`, `os_env_exists`, `os_setenv`, `os_unsetenv`, `os_free_fullenv`, `os_getenvname_at_index`, `os_get_pid`, `os_hint_priority`, `os_get_hostname`, `os_homedir`, `init_homedir`, `free_homedir`, `expand_env_save`, `expand_env_save_opt`, `expand_env`, `expand_env_esc`, `vim_env_iter`, `vim_env_iter_rev`, `vim_get_prefix_from_exepath`, `vim_getenv`, `home_replace`, `home_replace_save`, `get_env_name`, `os_setenv_append_path`, `os_shell_is_cmdexe`, `vim_unsetenv_ext`, `vim_setenv_ext`: all keep their C names and signatures (abi-check ok).

Stay in C (in abi.h, not ported): `restore_env_var`: Windows only (MSWIN), plan Q13.

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
4161654339 refactor: port os/env.c (Linux code) to Rust
```

Port commit message:

```
refactor: port os/env.c (Linux code) to Rust

The 31 functions of env.c that Linux builds move to rust/mods/os_env,
gated on target_os = "linux" (plan Q13), with the statics homedir and
homedir_buf and the static helpers env_name_valid, os_uv_homedir,
vim_runtime_dir and remove_tail. env.c keeps the Windows and Apple code
behind #ifndef __linux__; the Windows-only restore_env_var stays as it
was. env.c still includes auto/pathdef.h, which defines default_vim_dir,
default_vimruntime_dir and default_lib_dir for runtime.c and version.c.

free_homedir is always defined, like the other EXITFREE helpers. TO_SLASH
is a no-op on Unix and is dropped. expand_env_esc keeps the C buffer
arithmetic exactly, including the one byte kept back for "\,". buf_T and
expand_T stay opaque to Rust: b_help and xp_buf are read through offsets
from wrapper.h (NVIM_BUF_B_HELP_OFFSET, NVIM_EXPAND_XP_BUF_OFFSET).
os_env_exists becomes an unsafe fn in Rust; its C prototype is unchanged.

New differential session os_env/env.vim: getenv/setenv/unsetenv and
environ(), $VAR, ${VAR}, unterminated ${, unicode names and escaped $,
~ and ~user expansion, option values with several names (backupdir,
path), fnamemodify(':~') with $HOME as a path, with a trailing slash and
as "~", $VIM/$VIMRUNTIME derived from 'helpfile', from $VIM and from the
compiled-in default, completion of env names, hostname() and getpid().

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 31/31 functions match the original C prototypes |
| count-unsafe | 219 `unsafe {}` blocks, 31 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: unit/os 176, unit/path_spec.lua 79, vimscript/environ_spec 8, vimscript/fnamemodify_spec 13, core/startup_spec 86, core/main_spec 9, core/job_spec 68, core/server_spec 16, core/log_spec 4, options/defaults_spec 59, lua/vim_spec 131, lua/option_and_var_spec 87, lua/fs_spec 56, api/vim_spec 425, api/fast_spec 2, ex_cmds/help_spec 16, ex_cmds/source_spec 14, ex_cmds/write_spec 26, ex_cmds/pack_spec 15, ex_cmds/trust_spec 5, ui/cmdline_spec 72, ui/statusline_spec 76, ui/popupmenu_spec 202, ui/embed_spec 15, autocmd/autocmd_spec 31, plugin/health_spec 45, plugin/dir_spec 39, shada/shada_spec 21, terminal/tui_spec 170, lua/secure_spec 14, harness/harness_spec 52, editor/ftplugin_spec 5; 11 oldtest files (381 tests) |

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
| `os_env/env.vim` | 41 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).

## Notes for review

- env.c still includes auto/pathdef.h outside the `#ifndef __linux__` block (it defines default_vim_dir & co., which Rust reads).
