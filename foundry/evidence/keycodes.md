# Evidence pack: `keycodes` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/keycodes.c`, 925 lines, 16 exported functions, 1 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/keycodes/src/` (lib.rs), 1428 lines.

## Functions

`name_to_mod_mask`, `simplify_key`, `unsimplify_key`, `handle_x_keys`, `get_special_key`, `get_special_key_name`, `trans_special`, `special_to_buf`, `find_special_key`, `find_special_key_in_table`, `get_special_key_code`, `get_mouse_button`, `replace_termcodes`, `add_char2buf`, `vim_strsave_escape_ks`, `vim_unescape_ks`: in Rust, all keep their C names and signatures (abi-check ok).

Exported data (data abi-check): `mod_mask_table`.

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
5fbbc40264 refactor: port keycodes.c to Rust
```

Port commit message:

```
refactor: port keycodes.c to Rust

All 16 functions of keycodes.c move to rust/mods/keycodes with their C
names and signatures: name_to_mod_mask, simplify_key, unsimplify_key,
handle_x_keys, get_special_key, get_special_key_name, trans_special,
special_to_buf, find_special_key, find_special_key_in_table,
get_special_key_code, get_mouse_button, replace_termcodes, add_char2buf,
vim_strsave_escape_ks and vim_unescape_ks, with the static
extract_modifiers and the modifier_keys_table and mouse_table data.
keycodes.c has no platform code, so it is deleted; keycodes.h includes
keycodes.rs.h.

What stays in C (plan Q5): the generated keycode_names.generated.h
defines key_names_table[] and the perfect hash get_special_key_code_hash()
as statics, and the generator stays as it is until wave 7. The new C
boundary src/nvim/keycodes_table.c (OWNERSHIP side C-boundary, like
log_shim.c) includes it and exports get_special_key_code_hash (the
generated static is renamed with a #define so the export keeps the name)
plus two accessors, keycode_names_count() and keycode_names_entry(idx,
&is_alt, &name). keycodes.h includes keycodes_table.h.generated.h. These
three are new exported C symbols.

mod_mask_table, the exported data that lua/stdlib.c reads, is an
immutable #[unsafe(no_mangle)] pub static of bindgen's modmasktable
(plan Q2): 60 bytes in a read-only section (nm class R), as in C.
rust/mods/keycodes/abi-data.txt freezes it, and abi-check now accepts a
frozen class R as read-only data (B/D stay writable), so the check covers
it as it covers hash_removed. get_special_key builds its result in a
local array and copies it into a static mut buffer at a fixed address
(Q8); the keychord pointers point into that buffer, as in C.
special_to_buf's assert() is assert! (Q6). STRNICMP is libc strncasecmp,
as on Linux in C; <SID> numbers are still written with snprintf.
Byte-for-byte details kept: the (end - src) >= 3 <lt> check, an empty or
over-48-byte g:mapleader meaning a backslash, the dlen + 64 > 128 limit
for a caller's buffer (returns NULL without clearing *bufp), and the
MAX_KEY_NAME_LEN cut of long names.

nvim-sys: keychord, modmasktable and sctx_T are generated, with the KS_*,
MOD_MASK_* and MAX_KEY_NAME_LEN constants; the FSK_*, REPTERM_*, MOUSE_*,
MB_MAXBYTES, STR2NR_ALL and kCpoBslash anonymous-enum constants get a
named copy in wrapper.h (nvim_keycodes_consts). cbindgen renames
keychord to struct keychord.

New differential session keycodes/keycodes.vim: every "\<...>" escape
form (modifiers, <*...>, Char- in all bases and invalid, t_xx, xKeys,
quotes in strings, multi-click, the longest names), keytrans() of every
code point up to 300 and of special keys and raw K_SPECIAL bytes,
vim._core.keyparse (mod_mask_table read from C), nvim_replace_termcodes()
with every flag combination, <Leader>/<LocalLeader> (unset, set, empty,
48/49 bytes, non-string), <SID> errors, 'cpo' B, CTRL-V, mappings and
their listing, mapset() around the 128-byte limit (64/65 bytes), register
recording and replay, feedkeys and :normal with K_SPECIAL bytes, and
mouse keys. Identical to the C reference (923b575e26), 977 recorded
lines. A mapset() "lhs" of 66+ bytes segfaults both builds (f_mapset in
mapping.c ignores the failed lhs translation), so the session stops at
65.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 16 Rust functions match the original C prototypes |
| count-unsafe | 79 `unsafe {}` blocks, 15 `unsafe fn`, all with SAFETY comments |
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
| `keycodes/keycodes.vim` | 977 | same |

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

- The generated `keycode_names.generated.h` table stays C (plan Q5): the C boundary file `src/nvim/keycodes_table.c` (OWNERSHIP `C-boundary`) exports the hash lookup and two accessors for Rust.
- `mod_mask_table` is an immutable Rust static with the C size (nm class R; data abi-check).
