# Evidence pack: `profile` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/profile.c`, 986 lines, 40 exported functions, 9 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/profile/src/` (lib.rs), 1701 lines.

## Functions

`profile_start`, `profile_end`, `profile_msg`, `profile_setlimit`, `profile_passed_limit`, `profile_zero`, `profile_divide`, `profile_add`, `profile_sub`, `profile_self`, `profile_set_wait`, `profile_sub_wait`, `profile_signed`, `profile_cmp`, `profile_reset`, `ex_profile`, `get_profile_name`, `set_context_in_profile_cmd`, `prof_input_start`, `prof_input_end`, `prof_def_func`, `func_do_profile`, `prof_child_enter`, `prof_child_exit`, `func_line_start`, `func_line_exec`, `func_line_end`, `profile_init`, `script_prof_save`, `script_prof_restore`, `profile_dump`, `script_line_start`, `script_line_exec`, `script_line_end`, `time_push`, `time_pop`, `time_start`, `time_msg`, `time_init`, `time_finish`: in Rust, all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
0f6c71413b refactor: port profile.c to Rust
```

Port commit message:

```
refactor: port profile.c to Rust

All 40 functions of profile.c move to rust/mods/profile with their C
names and signatures, and profile.c is deleted (it has no non-Linux
code). profile.h now includes the cbindgen header profile.rs.h. This
covers :profile and its completion (ex_profile and get_profile_name
are still handed to the ex_cmds and expansion tables as C function
pointers), the script and function line timers, the report written by
:profile dump/stop, and the --startuptime log.

proftime_T is a uint64_t, so the time functions are plain integer
arithmetic with C's unsigned wraparound. The report and the
--startuptime log are still written by libc fprintf with the original
format strings, and profile_msg still formats with snprintf("%10.6lf")
into a 50-byte static buffer at a fixed address (plan Q8), so the text
is byte for byte the same. The function sort tables use libc qsort with
extern "C" comparators, so ties keep the C order (plan Q9). The other
file and function statics are static muts, main thread only. The
asserts in profile_setlimit and time_finish stay live (assert!, plan Q6).

nvim-sys: ufunc_T, funccall_T, expand_T and exarg_T stay opaque. A new
nvim_profile_offsets enum in wrapper.h gives the fields profile uses
(the uf_tm_*/uf_tml_* timers, uf_lines, uf_script_ctx, uf_name,
fc_func, fc_prof_child, xp_context, xp_pattern), and
nvim_expand_context names the anonymous EXPAND_* values used here.
scriptitem_T, sctx_T and estack_T are generated with their fields
(scriptvar_T, AutoPatCmd and except_T opaque). The crate depends on
nvim-mod-os-time for os_hrtime.

New differential session profile/profile.vim: E750 before start,
start/pause/continue/dump/stop and v:profiling, restarting with a new
file, :profile! file, script lines with continuation lines, loops,
unexecuted lines and lines longer than IOSIZE cut inside a multibyte
character, <SNR>, dict, lambda and empty functions, the blank time
columns, an unwritable profile file, breakadd errors, completion of
every subcommand, reltime*() edge values (wraparound, negative, large)
through profile_sub/profile_signed/profile_msg, search timeouts, and
--startuptime (including a file that can't be opened). Timings are
masked to same-width placeholders and the sorted tables are compared
as sets of rows. It is identical to the C reference (923b575e26).

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 40 Rust functions match the original C prototypes |
| count-unsafe | 289 `unsafe {}` blocks, 41 `unsafe fn`, all with SAFETY comments |
| Targeted specs | listed in the port agent report and BUDGET.md; every suite runs in the gate below |

## Gate

`foundry/bin/gate` on `port/wave3` at `4325b66be9` (all 13 wave 3 modules, rust-port with #36, #38 and #41 merged in). Quiet machine, 2026-12-19. Logs: build/gate-logs/20261219T110729.

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (35 Rust tests, all crates) | PASS |
| abi-check | PASS: every ported module, 840 Rust functions, plus 105 macro-declared map functions (map_defs.h), 3 printf entry points (strings_printf.h) and the exported data symbols |
| count-unsafe | PASS: 6447 `unsafe {}` blocks, 1070 `unsafe fn` in total, all with SAFETY comments |
| functionaltest | PASS (known flake): 10615 pass / 80 skip, plus `ui/diff_spec.lua` "overlapped diff blocks will be merged" (FLAKES.tsv, 13/40 in pure C), which passed on rerun 1. A full run just before the gate had 10616 pass / 80 skip with no reruns. |
| unittest | PASS: 840 pass / 1 skip (the baseline skip, typval_spec.lua:2383) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

`git diff origin/rust-port...port/wave3 -- test/` is empty.

## Differential (`foundry/bin/diffrun --ref 6d7a9b9583`, wave 3 pure C with every approved fix, at the PR head)

| Session | Lines | Result |
|---|---|---|
| `profile/profile.vim` | 589 | same |

## Timing (plan Q7)

The whole wave 3 build (port/wave3, all 13 modules in Rust) against the pure-C reference 6d7a9b9583. Both are RelWithDebInfo. Each case is the median of 7 runs, alternating between the two builds, under a 50x200 pty on a quiet machine (2026-12-19). The harness and cases are in `foundry/timing/`.

| Case | C (ms) | Rust (ms) | Change |
|---|---|---|---|
| startup (headless) | 2.9 | 2.7 | -6.3% |
| redraw 200 pages, UTF-8 file, nowrap / wrap | 44.9 / 60.0 | 45.2 / 62.2 | +0.7% / +3.6% |
| `:%s/./&/g` on 100k UTF-8 lines | 1004.2 | 987.5 | -1.7% |
| `:%s/ä/X/gi` | 111.7 | 105.5 | -5.5% |
| matchfuzzy over 100k lines | 234.6 | 213.2 | -9.1% |
| 300k `w` + `W` motions | 53.9 | 53.2 | -1.3% |
| 30k `<cword>`/`<cWORD>` | 62.8 | 61.3 | -2.4% |
| toupper/tolower on 20k lines | 42.7 | 41.5 | -2.9% |
| `gU` on 100k lines | 456.3 | 409.9 | -10.2% |
| string functions + printf on 20k lines | 223.5 | 205.4 | -8.1% |
| sort 100k lines | 101.1 | 98.4 | -2.6% |
| 5000 mappings + 5000 highlight groups | 152.9 | 150.5 | -1.6% |
| 20k `:echomsg` + `:messages` | 28.4 | 28.9 | +1.7% |
| API calls only | 58.2 | 58.2 | -0.1% |
| `json_decode` | 37.5 | 36.5 | -2.5% |
| **`json_encode`** | 52.7 | 63.9 | **+21%** (#40) |

`json_encode` is the one case over the 5% line. callgrind puts about 2/3 of the extra cost in the two-pass printf path (plan Q1 b) and about 1/3 in `utf_printable`. Issue #40 asks Chris how to proceed.

