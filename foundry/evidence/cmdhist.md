# Evidence pack: `cmdhist` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/cmdhist.c`, 762 lines, 17 exported functions, 10 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/cmdhist/src/` (lib.rs), 1270 lines.

## Functions

`get_hislen`, `get_histentry`, `set_histentry`, `get_hisidx`, `get_hisnum`, `hist_char2type`, `get_history_arg`, `init_history`, `add_to_history`, `clr_history`, `f_histadd`, `f_histdel`, `f_histget`, `f_histnr`, `ex_history`, `hist_iter`, `hist_get_array`: in Rust, all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
13e64fecb3 refactor: port cmdhist.c to Rust
```

Port commit message:

```
refactor: port cmdhist.c to Rust

All 17 functions of cmdhist.c move to rust/mods/cmdhist with their C
names and signatures, with the static helpers (in_history, get_histtype,
get_history_idx, calc_hist_idx, del_history_entry, del_history_idx and
the entry free/clear helpers). cmdhist.c is deleted; cmdhist.h now
includes the cbindgen header cmdhist.rs.h.

The history tables keep their C layout because shada.c and ex_getln.c
read and write them directly: per type an xmalloc'ed circular array of
histentry_T, with the search separator stored in the byte after the NUL
of hisstr (hisstr[hisstrlen + 1]). history, hisidx, hisnum, hislen and
last_maptick are static mut at fixed addresses (plan Q8), main thread
only; get_hisidx/get_hisnum/hist_get_array still hand out pointers into
them. The three C assert()s are assert! (Q6). The eval functions
f_histadd/del/get/nr take EvalFuncData by value, as C does.

Indexing the five tables with an invalid type now panics (abort) where C
read outside the arrays; no caller does this. Two expressions that
negate an int are written without the negation: calc_hist_idx's
`-num <= hislen` and ex_history's `-j > hislen`. They are the same for
every value except INT_MIN, where C's negation overflows; for
histget(':', -2147483648) C reads far outside the table (the C build
segfaults) and the port returns ''.

nvim-sys: histentry_T, HistoryType, EvalFuncData, regmatch_T (regprog_T
opaque) and cmdmod_T are generated; HIST_COUNT, CMOD_KEEPPATTERNS and
NUMBUFLEN come from anonymous enums, so wrapper.h names them in
nvim_cmdhist_consts. cbindgen renames HistoryTypeT to HistoryType.

New differential session cmdhist/history.vim: history names and
prefixes, add/move-to-front, histget/histdel by number (0, relative,
out of range, wrapped ring) and by pattern, resizing 'history' (shrink,
grow, 0), :history with every argument form, ranges, errors, :filter
and truncation to Columns - 10 with multibyte and composing text,
completion of its argument, /pat vs ?pat separators, :keeppatterns,
searches inside one mapping (maptick), typed command lines, input() and
the = register, and a ShaDa write/read/merge round trip. Identical to
the C reference (923b575e26), 239 recorded lines.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 17 Rust functions match the original C prototypes |
| count-unsafe | 144 `unsafe {}` blocks, 25 `unsafe fn`, all with SAFETY comments |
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
| `cmdhist/history.vim` | 239 | same |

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

## Notes for review

- Keeps the #33 fix (an INT_MIN history index is out of range). The `:rshada` use-after-free (#33, 2b) is fixed in shada.c on this branch (`init_history()` before the merge loop), with a test in shada/history_spec.lua and a DIVERGENCE.md row.
