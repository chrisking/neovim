# Evidence pack: `strings` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/strings.c`, 3259 lines, 59 exported functions, 15 static function definitions.
- C after: kept, 3264 lines, with its code behind `#ifndef __linux__` (plan Q15).
- Rust: `rust/mods/strings/src/` (lib.rs, printf.rs), 4436 lines.

## Functions

`xstrnsave`, `vim_strsave_escaped`, `vim_strsave_escaped_ext`, `vim_strnsave_unquoted`, `vim_strsave_shellescape`, `vim_strsave_up`, `vim_strnsave_up`, `vim_strup`, `vim_strcpy_up`, `vim_strncpy_up`, `vim_memcpy_up`, `mb_strup_buf`, `strcase_save`, `del_trailing_spaces`, `striequal`, `vim_strnicmp_asc`, `vim_strchr`, `sort_strings`, `has_non_ascii`, `has_non_ascii_len`, `concat_str`, `reverse_text`, `strrep`, `f_byteidx`, `f_byteidxcomp`, `f_charidx`, `f_str2list`, `f_str2nr`, `f_strgetchar`, `f_stridx`, `f_string`, `f_strlen`, `f_strcharlen`, `f_strchars`, `f_strutf16len`, `f_strdisplaywidth`, `f_strwidth`, `f_strcharpart`, `f_strpart`, `f_strridx`, `f_strtrans`, `f_utf16idx`, `f_tolower`, `f_toupper`, `f_tr`, `f_trim`, `cmp_keyvalue_value`, `cmp_keyvalue_value_n`, `cmp_keyvalue_value_i`, `cmp_keyvalue_value_ni`: in Rust, all keep their C names and signatures (abi-check ok).

Stay in C (in the frozen prototypes, not ported; see the notes): `vim_stricmp`, `vim_strnicmp`, `vim_snprintf_add`, `vim_snprintf`, `vim_snprintf_safelen`, `vim_vsnprintf`, `vim_vsnprintf_typval`, `kv_do_printf`, `arena_printf`.

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
135df4810c refactor: port strings.c to Rust
2395d992d9 fix: strings printf: keep C's allocator calls for ap_types
b63703c2b6 fix: strings printf (Rust): negative * width gets the 1 MiB limit (#35)
```

Port commit message:

```
refactor: port strings.c to Rust

Move the string helpers of src/nvim/strings.c to the new crate
rust/mods/strings. On Linux the C bodies are compiled out
(#ifndef __linux__, plan Q15); other platforms keep the C code.

What moved to Rust (rust/mods/strings/src/lib.rs): xstrnsave, the
escaping and quoting helpers (vim_strsave_escaped(_ext),
vim_strnsave_unquoted, vim_strsave_shellescape), the case helpers
(vim_strsave_up, vim_strnsave_up, vim_strup, vim_strcpy_up,
vim_strncpy_up, vim_memcpy_up, mb_strup_buf, strcase_save),
del_trailing_spaces, striequal, vim_strnicmp_asc, vim_strchr,
sort_strings, has_non_ascii(_len), concat_str, reverse_text, strrep,
the keyvalue comparators, and the 23 Vimscript functions
(byteidx, byteidxcomp, charidx, str2list, str2nr, strgetchar, stridx,
string, strlen, strcharlen, strchars, strutf16len, strdisplaywidth,
strwidth, strcharpart, strpart, strridx, strtrans, utf16idx, tolower,
toupper, tr, trim). Every function keeps its C symbol and signature.
sort_strings still uses libc qsort with an extern "C" comparator
(plan Q9). In vim_strsave_shellescape the counting loop and the copy
loop make the same choices, so the buffer size stays exact.
vim_stricmp and vim_strnicmp are only built on non-Linux systems, so
they stay C.

The printf engine is split (plan Q1, option b). C cannot read
va_list in a portable way from Rust, so the five exported variadics
(vim_snprintf, vim_snprintf_add, vim_snprintf_safelen, kv_do_printf,
arena_printf), vim_vsnprintf and vim_vsnprintf_typval live in the new
C file src/nvim/strings_printf_shim.c. That file asks Rust for the
argument types of the format (vim_vsnprintf_arg_types, which also
gives the E1500-E1505 format errors), reads each va_arg into a FmtArg
union, and calls the Rust formatter (vim_vsnprintf_args). The
printf() path with typvals goes straight to Rust. Floats and %p still
use libc snprintf, as the C code did. The two new entry points are
declared in the hand-written src/nvim/strings_printf.h, which
abi-check checks. OWNERSHIP.tsv gets a C-boundary row for the shim.

Shared files: nvim-sys allowlist.txt (strings section) and wrapper.h
(plines.h for linetabsize_col); cbindgen.toml excludes the two shim
entry points from strings.rs.h; nvim-rs links the new crate.

Differential runs: foundry/bin/diffrun --ref 1ae1886920
foundry/diffrun/strings gives the same output for all three sessions.
strings.vim covers escaping, shellescape for sh/csh/tcsh/fish, the case
helpers, sorting, the index, width and part functions, tr and trim.
printf_fuzz.lua calls vim_snprintf with random format strings through
LuaJIT FFI and runs the same formats through printf() (12822 lines).
abort_width.vim records that printf('%*d%*d', INT_MIN, 1, INT_MIN, 1)
aborts on an assert in both builds. A longer run of 8 seeds, each with
100000 va and 100000 typval formats, also matched byte for byte.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 50 Rust functions match the original C prototypes |
| count-unsafe | 541 `unsafe {}` blocks, 92 `unsafe fn`, all with SAFETY comments |
| Targeted specs | unit strings_spec 28, full unittest 840; functional vimscript/ 671 (+17 skip, includes printf_spec, charset_spec), legacy 065/082/eval, editor/mbyte, core/job, ui/statusline; 15 oldtest files (test_functions, test_expr, test_format, test_shell, test_sort, test_vimscript, test_utf8, ...) |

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
| `strings/strings.vim` | 1659 | same |
| `strings/printf_fuzz.lua` | 12822 | same |
| `strings/abort_width.vim` | 9 | same |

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

- Plan Q1 option (b): `src/nvim/strings_printf_shim.c` (OWNERSHIP `C-boundary`) keeps the variadic entry points (`vim_snprintf`, `vim_snprintf_add`, `vim_snprintf_safelen`, `kv_do_printf`, `arena_printf`, `vim_vsnprintf`, `vim_vsnprintf_typval`). It asks Rust for the argument types, reads them with `va_arg` into a `FmtArg` array and calls the Rust formatter; floats and `%p` still use libc `snprintf`. Three new exports for the shim (`vim_vsnprintf_parse_types`, `vim_vsnprintf_arg_types`, `vim_vsnprintf_args`) are declared in the hand-written `src/nvim/strings_printf.h`, checked by abi-check.
- The allocator calls match C in number and order (the unit tests' alloc_log checks them), except that a va_list format needing more than 32 arguments makes two extra xmalloc/xfree pairs for the shim's arrays. No caller in the tree does that.
- Differential fuzzing (plan Q1 condition for (b)): 8 seeds of 100k va-path and 100k typval formats were byte-identical to the C reference; `printf_fuzz.lua` keeps 12,822 of them in the session.
- Keeps the #35 fix (negative `*` widths get the 1 MiB limit).
