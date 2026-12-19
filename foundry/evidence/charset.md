# Evidence pack: `charset` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/charset.c`, 1339 lines, 54 exported functions, 1 static function definitions.
- C after: kept, 1343 lines, with its code behind `#ifndef __linux__` (plan Q15).
- Rust: `rust/mods/charset/src/` (lib.rs), 1874 lines.

## Functions

`buf_init_isk_chartab`, `init_isf_chartab`, `init_isi_chartab`, `check_isopt`, `parse_isopt`, `trans_characters`, `transstr_len`, `transstr_buf`, `transstr`, `kv_transstr`, `str_foldcase`, `transchar`, `transchar_buf`, `transchar_byte`, `transchar_byte_buf`, `transchar_nonprint`, `transchar_hex`, `rl_mirror_ascii`, `char2cells`, `vim_isIDc`, `vim_iswordc`, `vim_iswordc_tab`, `vim_iswordc_buf`, `vim_iswordp`, `vim_iswordp_buf`, `vim_isfilec`, `vim_is_fname_char`, `vim_isfilec_or_wc`, `vim_isprintc`, `skipwhite`, `skipwhite_len`, `getwhitecols_curline`, `getwhitecols`, `skipdigits`, `skipbin`, `skiphex`, `skiptodigit`, `skiptobin`, `skiptohex`, `skiptowhite`, `skiptowhite_esc`, `skip_to_newline`, `try_getdigits`, `getdigits`, `getdigits_int`, `getdigits_long`, `getdigits_int32`, `vim_isblankline`, `vim_str2nr`, `hex2nr`, `hexhex2nr`, `rem_backslash`, `backslash_halve`, `backslash_halve_save`: in Rust, all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
8098f52926 refactor: port charset.c to Rust
```

Port commit message:

```
refactor: port charset.c to Rust

All 54 functions of charset.c move to rust/mods/charset with their C
names and signatures: the chartab setup and checks (buf_init_isk_chartab,
init_isf_chartab, init_isi_chartab, check_isopt, parse_isopt), the
character classes (vim_isIDc, vim_iswordc/_tab/_buf, vim_iswordp/_buf,
vim_isfilec, vim_is_fname_char, vim_isfilec_or_wc, vim_isprintc,
char2cells), printable translation (trans_characters, transstr_len,
transstr_buf, transstr, kv_transstr, transchar, transchar_buf,
transchar_byte, transchar_byte_buf, transchar_nonprint, transchar_hex,
rl_mirror_ascii), str_foldcase, the skip* scanners and getwhitecols*,
try_getdigits, getdigits, getdigits_int/_long/_int32, vim_isblankline,
vim_str2nr, hex2nr, hexhex2nr, rem_backslash, backslash_halve and
backslash_halve_save, with the static nr2hex. vim_isIDc is exported
under its C name with export_name (the Rust name is snake case).

charset.c keeps only the Windows rule of rem_backslash
(BACKSLASH_IN_FILENAME), so the whole file stays behind
charset.rs.h next to the generated header.

The 'isfname' and 'isident' chartabs and transchar's 11-byte return
buffer are static mut at fixed addresses, main thread only (plan Q8).
buf_T stays opaque: b_chartab, b_p_isk and b_p_lisp are reached through
their C offsets. The C assert()s are assert! (plan Q6): transstr_buf's
end check, transchar_nonprint's c <= 0xff, kv_ensure_space's size check
and the strict range checks of getdigits_int and getdigits_int32.
getdigits_int (strict) still aborts on a number outside int range; its
:command and 'comments' callers reject those first (#28). getdigits
(strict) still calls abort() on strtoimax overflow. getdigits_long has
no range check, as in C where intmax_t and long are both 64 bits.
vim_str2nr's gotos become a prefix scan that picks the base and a
PARSE_NUMBER loop monomorphised per base (no indirect calls).

Hot paths (plan Q7): the ascii_defs.h inlines and the ASCII_IS* macros
are re-implemented as #[inline] const fns in a new nvim-sys module
(ascii.rs), and MB_BYTE2LEN/ascii2cells read utf8len_tab and
dy_escape_width directly, so no FFI call is made for a byte test; the
scanners walk raw pointers with no bounds checks. A rough timing against
the C build of the parent commit (100k-line buffer, median of 7 runs on
a busy machine) gave +1 to +6% for \k/\i/\f substitutions, <cword> and
800k `w` motions (C inlined these calls with LTO), and -3% for strtrans.

Shared changes: nvim-sys gains src/ascii.rs; wrapper.h adds
nvim_charset_offsets (buf_T b_chartab, b_p_isk, b_p_lisp) and includes
nvim/cursor.h and nvim/option.h; allowlist.txt gains a charset section
(strtoimax, utf_class_tab, get_fileformat, skip_to_option_part,
OptDyFlags, utf8len_tab, dy_flags, EOL_MAC, ...).

New differential sessions in foundry/diffrun/charset: charset.vim drives
'iskeyword' (45 values, valid and invalid, ^, @, ranges, numbers out of
range, 'lisp'), 'isident' and 'isfname' through \k \i \f over all 255
bytes, <cword>/<cWORD>/<cfile>, w motions, strtrans() of every byte,
illegal UTF-8, composing and unprintable characters, 'display' uhex and
'fileformat' mac, :ascii and ga, option errors through trans_characters
(1024/210/390), :file names, :syn case ignore keywords (KELVIN SIGN,
81+ byte keywords), str2nr() and literals in every base with quotes and
overflow, CTRL-A/CTRL-X for each 'nrformats', ranges, :command -count
and -range, 'comments' offsets with cindent, 'fillchars'/'listchars'
\x \u \U escapes, file completion and globbing with backslashes, and
escaped option values. abort_assert.vim and abort_overflow.vim end in
SIGABRT in both builds ('cinoptions' numbers past int range and past
INTMAX_MAX). All three are identical to the C reference (1ae1886920,
all approved C fixes): 1166, 3 and 1 recorded lines.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 54 Rust functions match the original C prototypes |
| count-unsafe | 191 `unsafe {}` blocks, 51 `unsafe fn`, all with SAFETY comments |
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
| `charset/charset.vim` | 1166 | same |
| `charset/abort_assert.vim` | 1 | same (SIGABRT in both) |
| `charset/abort_overflow.vim` | 1 | same (SIGABRT in both) |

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

- The two abort sessions record that strict `getdigits*` still aborts (plan Q6). Since #34 they reach it through `:sign place {id}` instead of `'cinoptions'`.
