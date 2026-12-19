# Evidence pack: `fuzzy` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/fuzzy.c`, 974 lines, 9 exported functions, 12 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/fuzzy/src/` (lib.rs), 1711 lines.

## Functions

`fuzzy_match`, `f_matchfuzzy`, `f_matchfuzzypos`, `fuzzy_match_str`, `fuzzy_match_str_with_pos`, `fuzzy_match_str_in_line`, `search_for_fuzzy_match`, `fuzmatch_str_free`, `fuzzymatches_to_strmatches`: in Rust, all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
2751845932 refactor: port fuzzy.c to Rust
```

Port commit message:

```
refactor: port fuzzy.c to Rust

All 9 functions of fuzzy.c move to rust/mods/fuzzy with their C names
and signatures: fuzzy_match, f_matchfuzzy, f_matchfuzzypos,
fuzzy_match_str, fuzzy_match_str_with_pos, fuzzy_match_str_in_line,
search_for_fuzzy_match, fuzmatch_str_free and fuzzymatches_to_strmatches,
with the static helpers (the fzy scorer has_match/setup_match_struct/
match_row/match_positions, the matchfuzzy() list matcher and the three
sort comparators). fuzzy.c has no platform code, so it is deleted and
fuzzy.h includes fuzzy.rs.h.

Scores stay f64 with the same constants and operation order (no FMA on
either side), so the ceil/floor-rounded scores are bit for bit the same.
The three comparators are extern "C" fns passed to libc qsort, as in C
(plan Q9), so ties sort the same. The C assert()s are assert! (Q6).
f_matchfuzzy/f_matchfuzzypos take EvalFuncData by value (Q10): abi-check
already covers that, because redeclaring them with a different third
parameter type is a C compile error (checked by hand), and bindgen's
compile-time layout asserts pin the union's size and alignment (8/8).
The D/M score matrices are still one xmalloc block; Rust never reads a
cell before writing it (C reads row 0 uninitialized and discards it).

nvim-sys: list_T, dict_T, dictitem_T and buf_T stay opaque. New offsets:
lv_first, lv_len, lv_lock (nvim_list_offsets), b_ml.ml_line_count
(nvim_field_offsets), dv_refcount and di_tv (new nvim_dict_offsets).
fuzzy.h's anonymous-enum constants get a named copy (nvim_fuzzy_consts).
listitem_T, pos_T, fuzmatch_str_T, EvalFuncData, Direction and
ListLenSpecials are now generated.

diffrun: foundry/diffrun/fuzzy/fuzzy.vim (130 recorded lines) covers
matchfuzzy()/matchfuzzypos() scores, positions and tie order (exact
substring first, then input order), multi-word and matchseq patterns,
multibyte, composing and invalid UTF-8, 'iskeyword' bonuses, the 1024
character caps on candidates and patterns, key/text_cb/limit (including
a limit truncated from 2^32+2) and every error, the locked list during
text_cb, fuzzy cmdline completion (commands, options, functions with
<SNR> last, mappings, highlights, buffers), :vimgrep /pat/f, and
insert-mode fuzzy completion from buffers and a dictionary. It is
identical to the pure-C reference 923b575e26.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 9 Rust functions match the original C prototypes |
| count-unsafe | 222 `unsafe {}` blocks, 29 `unsafe fn`, all with SAFETY comments |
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
| `fuzzy/fuzzy.vim` | 130 | same |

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

