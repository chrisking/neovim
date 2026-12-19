# Evidence pack: `path` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/path.c`, 2493 lines, 51 exported functions, 18 static function definitions.
- C after: kept, 2499 lines, with its code behind `#ifndef __linux__` (plan Q15).
- Rust: `rust/mods/path/src/` (lib.rs), 3434 lines.

## Functions

`path_equal`, `path_tail`, `path_tail_with_sep`, `invocation_path_tail`, `path_next_component`, `path_skip_sep`, `path_head_length`, `is_path_head`, `get_past_head`, `vim_ispathsep`, `vim_ispathsep_nocolon`, `vim_ispathlistsep`, `shorten_dir_len`, `shorten_dir`, `dir_of_file_exists`, `concat_fnames`, `concat_fnames_realloc`, `add_pathsep`, `FullName_save`, `save_abs_path`, `path_has_wildcard`, `gettail_dir`, `gen_expand_wildcards`, `FreeWild`, `path_to_backslash`, `path_to_slash`, `path_to_slash_save`, `addfile`, `simplify_filename`, `path_has_drive_letter`, `path_is_url`, `path_with_url`, `path_with_extension`, `vim_isAbsName`, `vim_FullName`, `fix_fname`, `path_fix_case`, `after_pathsep`, `same_directory`, `path_fold_char`, `path_cmp`, `path_try_shorten_fname`, `path_shorten_fname`, `expand_wildcards_eval`, `expand_wildcards`, `match_suffix`, `path_full_dir_name`, `append_path`, `path_is_absolute`, `path_guess_exepath`: in Rust, all keep their C names and signatures (abi-check ok).

Stay in C (in the frozen prototypes, not ported; see the notes): `slash_adjust`.

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
60329e3b5e refactor: port path.c to Rust
585be8cd8a Merge oracle/wave3-cbugs: #34 fixes; mirror the 'path' **N fix in Rust
```

Port commit message:

```
refactor: port path.c to Rust

The 50 functions of path.c that are compiled on Linux move to
rust/mods/path with their C names and signatures: path_equal, path_cmp,
path_fold_char, path_tail, simplify_filename, vim_FullName,
gen_expand_wildcards, expand_wildcards, expand_wildcards_eval, addfile,
match_suffix, append_path, path_guess_exepath and the rest, with the 18
statics they use (do_path_expand, uniquefy_paths, expand_path_option,
add_path_expand_limiter, expand_in_path, expand_backtick, pstrcmp, ...).
path.h includes path.rs.h.

What stays in C (plan Q15): path.c keeps all of its code behind
and CASE_INSENSITIVE_FILENAME branches and slash_adjust() (which is
compiled only with BACKSLASH_IN_FILENAME). Rust carries the Linux
behaviour only: '/' is the only separator, ':' separates path lists, '~'
starts an absolute name, and SPECIAL_WILDCHAR "`'{" sends a pattern to
os_expand_wildcards() (the os/shell port).

The port keeps the C behaviour byte for byte. The function-local statics
stay statics at a fixed address, main thread only (plan Q8): stardepth
(the 100-level limit of "**"), the "."/".." counter of
scandir_next_with_dots (one counter shared by every nesting level, as in
C) and the recursion guard of gen_expand_wildcards. path_guess_exepath
uses NameBuff as scratch space and, as in C, does not free $PATH's copy
when it returns a match. Matches are sorted with libc qsort and the
pstrcmp comparator (plan Q9). The seven C assert()s become assert! (plan
Q6). The boundaries from the triage are unchanged: add_pathsep's
MAXPATHL - sizeof("/") (a 4094-byte directory still gets its "/" from
:p), path_shorten_fname's "dir is a head" shortcut, the "**N" limiter
(N = 0, N >= 255, at most 100 paths, MAXPATHL), simplify('foo/./')
keeping its "/", and the getdigits_int(strict) call for "**N" in 'path'.
expand_in_path frees curdir and the 'suffixes' loop never reads
files[-1].

Shared files: nvim-sys wrapper.h includes cmdexpand.h and path.h and
names the EW_* and WILD_ICASE/WILD_ADD_SLASH constants (anonymous enums)
and the b_ffname/b_p_path offsets of buf_T (opaque to Rust). The
allowlist gains the C functions and globals path.c calls. cbindgen.toml
renames PathCmpFlagsT to PathCmpFlags.

Unsafe: 523 unsafe blocks and 77 unsafe fns in rust/mods/path.

New differential session path/path.vim. It covers simplify(),
fnamemodify() (:p :h :t :r :e :~ :. :S :s :gs, URLs, drive letters,
symlinks, a 5000-byte name, the 4093/4094-byte directories), pathshorten(),
glob()/globpath() (wildcards, "**", dot files, escapes, dangling links,
'suffixes', 'wildignore', 'wildignorecase', 'fileignorecase', backticks,
`=expr`, $VAR and ~), a "**" tree 103 levels deep, getcompletion() for
file, dir, file_in_path (uniquefy_paths, "." and "" items, and "**N"
items in 'path') and dir_in_path ('cdpath'), findfile()/finddir(), :cd
with bufname() (including cd / after editing /Xnodir/Xfile), :args,
expand(), :find and :write into a missing directory. It is identical to
the C reference (1ae1886920, 315 recorded lines).

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 50 Rust functions match the original C prototypes |
| count-unsafe | 523 `unsafe {}` blocks, 77 `unsafe fn`, all with SAFETY comments |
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
| `path/path.vim` | 315 | same |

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

- `slash_adjust` is Windows-only (MSWIN) and stays in C behind `#ifndef __linux__` (Q15).
- The `**N` limiter in `'path'` reads its limit with `getdigits(.., false, 255)`: the #34 fix, mirrored from C (an out-of-range N is ignored like `**`). The port commit message predates it.
