# Evidence pack: `mbyte` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/mbyte.c`, 3064 lines, 75 exported functions, 10 static function definitions.
- C after: kept, 3068 lines, with its code behind `#ifndef __linux__` (plan Q15).
- Rust: `rust/mods/mbyte/src/` (lib.rs), 3849 lines.

## Functions

`enc_canon_props`, `bomb_size`, `remove_bom`, `mb_get_class`, `mb_get_class_tab`, `utf_char2cells`, `ptr2cells`, `utf_ptr2cells`, `utf_ptr2CharInfo_impl`, `mb_string2cells`, `mb_string2cells_len`, `utf_ptr2char`, `mb_ptr2char_adv`, `mb_cptr2char_adv`, `utf_composinglike`, `utf_iscomposing`, `utf_ptr2len`, `utf_byte2len`, `utf_ptr2len_len`, `utfc_ptr2len`, `utfc_ptr2len_len`, `utf_char2len`, `utf_char2bytes`, `utf_iscomposing_legacy`, `utf_isalnum`, `utf_printable`, `utf_class`, `utf_class_tab`, `utf_ambiguous_width`, `utf_fold`, `mb_toupper`, `mb_islower`, `mb_tolower`, `mb_isupper`, `mb_isalpha`, `utf_strnicmp`, `mb_utflen`, `mb_utf_index_to_bytes`, `mb_strnicmp`, `mb_stricmp`, `show_utf8`, `utf_head_off`, `utf_ClusterInfo_impl`, `utf_eat_space`, `utf_allow_break_before`, `utf_allow_break_after`, `utf_allow_break`, `mb_copy_char`, `mb_off_next`, `utf_cp_bounds_len`, `utf_cp_bounds`, `utf_find_illegal`, `utf_valid_string`, `mb_adjust_cursor`, `mb_check_adjust_col`, `mb_prevptr`, `mb_charlen`, `mb_charlen_len`, `mb_unescape`, `enc_skip`, `enc_canonize`, `enc_locale`, `my_iconv_open`, `f_iconv`, `convert_setup`, `convert_setup_ext`, `string_convert`, `string_convert_ext`, `f_setcellwidths`, `f_getcellwidths`, `f_charclass`, `get_encoding_name`, `mb_strcmp_ic`: in Rust, all keep their C names and signatures (abi-check ok).

Stay in C (in the frozen prototypes, not ported; see the notes): `utf8_to_utf16`, `utf16_to_utf8`.

Exported data (data abi-check): `utf8len_tab`, `utf8len_tab_zero`.

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
38ca1edabd refactor: port mbyte.c to Rust
```

Port commit message:

```
refactor: port mbyte.c to Rust

On Linux, everything mbyte.c defines now lives in rust/mods/mbyte: all 73
functions keep their C names and signatures, and the exported tables
utf8len_tab and utf8len_tab_zero stay read-only 256-byte data symbols
(listed in abi-data.txt and checked by abi-check). That covers UTF-8
decoding and lengths (utf_ptr2char, utf_ptr2len, utfc_ptr2len, utf_head_off,
utf_cp_bounds, the CharInfo/ClusterInfo helpers), cell widths with
'ambiwidth', 'emoji' and setcellwidths()/getcellwidths(), character classes,
case mapping with 'casemap', line-break rules, g8/8g8 support, cursor
adjustment on multibyte characters, encoding name canonicalization,
iconv() and the 'fileencoding' conversion setup, and charclass().

What stays in C and why:
- mbyte.c itself is kept, wrapped in #ifndef __linux__, so other platforms
  build as before. That includes the Windows-only utf8_to_utf16 and
  utf16_to_utf8 and the SSE2/table variants of utf_printable; the Rust
  utf_printable is a plain range check that gives the same answers.
- utf8proc, iconv and the C locale functions are still the C libraries;
  Rust calls them through nvim-sys.
- The small inline helpers in mbyte.h stay for C callers.

Shared helpers added:
- rust/nvim-sys/src/mbyte.rs re-implements the mbyte.h inlines Rust needs
  (byte2len, ptr2char, ptr2len, char2len, char2bytes, the StrCharInfo
  helpers) as #[inline] functions, plus accessors for utf8proc_property_t.
  That struct has bitfields, which bindgen would turn into helpers that fail
  clippy, so it is opaque and the few fields mbyte reads are decoded from
  the bytes, with compile-time checks on its size and layout.
- nvim-sys wrapper.h and allowlist.txt gained the mbyte types, constants,
  field offsets and the C functions the module calls.
- The encoding table drops the Windows code page column, which only the
  non-Linux C code used.

utf_char2bytes writes its bytes directly rather than through memcpy: C
callers such as strcase_save were inlining it under LTO, and a memcpy call
per character made toupper()/tolower() about 40% slower.

Differential run: foundry/diffrun/mbyte/mbyte.vim (6439 recorded lines)
covers widths, lengths and indexes of valid, invalid, overlong and
truncated sequences, composing characters, emoji and flags under three
'ambiwidth'/'emoji' settings, setcellwidths() and its errors, charclass(),
case mapping and ==? under every 'casemap', iconv() between 28 encoding
names, 'fileencoding' canonicalization and completion, file reading with
several 'fileencodings' and BOMs, writing with conversion, :cgetfile with
BOMs, g8/8g8, cursor adjustment, CJK formatting, multibyte mappings and the
Lua UTF index functions. It is identical to the C reference build 1ae1886920.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 73 Rust functions match the original C prototypes |
| count-unsafe | 403 `unsafe {}` blocks, 75 `unsafe fn`, all with SAFETY comments |
| Targeted specs | unit mbyte_spec 35; 27 functional specs (editor/mbyte, ex_cmds/encoding, legacy 069/082/083/095, ui/multibyte, options/*, api/vim 425, lua/vim, ui/diff, decorations, terminal/buffer, ...); 34 oldtest files, 1,120 tests (test_utf8, regexp_utf8, spell_utf8, normal, visual, cmdline, ...) |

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
| `mbyte/mbyte.vim` | 6439 | same |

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

- Windows-only `utf8_to_utf16`/`utf16_to_utf8` and the SSE2/table `utf_printable` stay in C behind `#ifndef __linux__`; the Rust `utf_printable` is a range match with the same answers.
- `utf8proc_property_t` has bitfields that bindgen's accessors can't pass clippy with: it is opaque in nvim-sys, and the few fields are decoded from the raw bytes at offsets pinned by compile-time asserts.
- `utf_char2bytes` writes its bytes directly (no memcpy per character), found while chasing the toupper()/tolower() timing.
