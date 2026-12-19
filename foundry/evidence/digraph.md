# Evidence pack: `digraph` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/digraph.c`, 2227 lines, 16 exported functions, 8 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/digraph/src/` (lib.rs), 2821 lines.

## Functions

`do_digraph`, `get_digraph_for_char`, `get_digraph`, `digraph_get`, `check_digraph_chars_valid`, `putdigraph`, `listdigraphs`, `digraph_getlist_common`, `f_digraph_get`, `f_digraph_getlist`, `f_digraph_set`, `f_digraph_setlist`, `keymap_init`, `ex_loadkeymap`, `keymap_ga_clear`, `get_keymap_str`: in Rust, all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
843776dead refactor: port digraph.c to Rust
```

Port commit message:

```
refactor: port digraph.c to Rust

All 16 functions of digraph.c move to rust/mods/digraph with their C
names and signatures: do_digraph, get_digraph_for_char, get_digraph,
digraph_get, check_digraph_chars_valid, putdigraph, listdigraphs,
digraph_getlist_common, f_digraph_get/getlist/set/setlist, keymap_init,
ex_loadkeymap, keymap_ga_clear and get_keymap_str, with the static
helpers (getexactdigraph, registerdigraph, digraph_header, printdigraph,
digraph_getlist_appendpair, get_digraph_chars, digraph_set_common and
keymap_unload). digraph.c has no platform code, so it is deleted and
digraph.h includes digraph.rs.h.

The 1366-entry default table is generated from the C source in the same
order, with its terminating { NUL, NUL, NUL } entry and the DG_START_*
section starts, so :digraphs, :digraphs! and digraph_getlist() list
exactly as before (user digraphs after the defaults). It is an immutable
static now (C declared it non-const but only read it). User digraphs
stay a garray_T of digr_T with the C layout; that garray, do_digraph's
backspaced/lastchar and get_digraph_for_char's returned r[3] are static
mut at fixed addresses (plan Q8), main thread only. get_digraph still
blocks in plain_vgetc twice with no_mapping/allow_keys raised;
keymap_init still sources keymap/<name>_<enc>.vim, then keymap/<name>.vim.

keymap_unload keeps the #28 fix: its :lunmap buffer is KMAP_LLEN + 11
bytes, so every key :loadkeymap accepts is unmapped (DIVERGENCE.md).

Shared changes: nvim-sys wrapper.h adds nvim_digraph_consts (MAPTYPE_MAP,
MAPTYPE_UNMAP, MODE_LANGMAP, MB_MAXCHAR, KEYMAP_INIT, KEYMAP_LOADED,
B_IMODE_LMAP) and nvim_digraph_offsets (buf_T b_kmap_state, b_kmap_ga,
b_p_keymap, b_p_iminsert; win_T w_buffer; exarg_T ea_getline, cookie,
skip), as buf_T, win_T and exarg_T stay opaque; allowlist.txt gains a
digraph section. The crate depends on nvim-mod-os-input for
fast_breakcheck. utf_iscomposing_first (mbyte.h inline) is
re-implemented over utf8proc_grapheme_break.

New differential session digraph/digraph.vim: the whole default table
and its reverse lookups, digraph_get/set/setlist/getlist with every
error (E1214 after which nothing is registered, E1215, E1216, E104,
E39), :digraphs forms, :digraphs and :digraphs! output at widths 13 to
200, composing and wide results, :ascii, CTRL-K in Normal, Insert and
Cmdline mode (ESC, space meta-char, special keys), the 'digraph' option
with <BS>, and 'keymap': comments, empty and too long entries (E791),
21- and 30-character keys and their removal on 'keymap' emptied, a
skipped :loadkeymap, E105, E544, the _<encoding> file, two buffers, %k
in the statusline with and without b:keymap_name, the bundled keymaps,
and the "Custom" header at column 0. Identical to the C reference
(03a8c43504, all #28 fixes), 278 recorded lines.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 16 Rust functions match the original C prototypes |
| count-unsafe | 209 `unsafe {}` blocks, 25 `unsafe fn`, all with SAFETY comments |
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
| `digraph/digraph.vim` | 278 | same |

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

- Keeps the #28 `keymap_unload` buffer fix (DIVERGENCE.md).
