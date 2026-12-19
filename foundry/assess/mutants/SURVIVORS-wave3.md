# Wave 3 mutation survivors: triage

Pool run on 2026-12-18 over the 13 wave 3 modules at rust-port `b58be8eb3a` (reports in this
directory): 545 mutants, 430 killed, 100 survived, 15 equivalent by identical object, 0
resource-killed.

Every survivor was classified by agent triage (Appendices A-D). Each proposed test's expected
value was observed on the real C nvim unless the row says otherwise; spot checks by hand
agreed. Tests are written on oracle/wave3 and each is confirmed with `foundry/bin/kill-check`
(passes on C, fails with the mutant); section 1 lists the results.

**Totals: REAL GAP 42, EQUIVALENT 40, NOT COMPILED 1, MEMORY-ONLY 9, ASSERT/LOG-ONLY 4,
UNREACHABLE 3, BOUNDARY 1.**

## C bugs found (decision needed, see the needs-chris issue)
All three are in current upstream master too.
1. `:command -count=N` with N > INT_MAX (and 'comments' offsets out of int range) reach the
   strict `getdigits_int`, whose assert aborts nvim (asserts are on in RelWithDebInfo).
   Reproduced. Related surviving mutant: charset.c:962.
2. `keymap_unload` builds its `:lunmap` command in `char buf[KMAP_MAXLEN + 10]` (30 bytes), but
   `:loadkeymap` accepts longer keys: a key of 21+ characters is cut short and its lmap stays
   after `set keymap=`. Reproduced. Related mutant: digraph.c:2162.
3. `trunc_string` (message.c, the "fits" branch) can lose the end of a message and its "..."
   (for 'verbose' function return values with many combining characters). Reproduced.
   Related mutant: message.c:617.


## 1. Kill-check results
40 of the 42 real-gap mutants are killed (some tests kill two). The other 2 wait on #28 (section 3). Every row: the spec passes on C at rust-port, and fails with the mutant applied (`foundry/bin/kill-check`).

| Mutant | Killed by |
|---|---|
| message.c:576 | test/functional/ex_cmds/verbose_spec.lua |
| message.c:730 | test/functional/ex_cmds/source_spec.lua |
| message.c:1959 | test/functional/ex_cmds/make_spec.lua |
| message.c:2388 | test/functional/ui/wildmode_spec.lua |
| cmdhist.c:375 | test/functional/ex_cmds/history_spec.lua (new) |
| cmdhist.c:667 | test/functional/ex_cmds/history_spec.lua (new) |
| keycodes.c:751 (`>= 4`) | test/functional/core/keycode_spec.lua |
| keycodes.c:751 (`> 3`) | test/functional/core/keycode_spec.lua |
| keycodes.c:801 | test/functional/core/keycode_spec.lua |
| strings.c:113 | test/functional/vimscript/charset_spec.lua (new) |
| strings.c:1244 | test/functional/vimscript/printf_spec.lua |
| strings.c:1601 | test/functional/vimscript/printf_spec.lua |
| strings.c:2133 | test/functional/vimscript/printf_spec.lua |
| strings.c:2604 | test/functional/vimscript/charset_spec.lua (new) |
| charset.c:198 | test/functional/vimscript/charset_spec.lua (new) |
| charset.c:368 | test/functional/vimscript/charset_spec.lua (new) |
| charset.c:407 | test/functional/vimscript/charset_spec.lua (new) |
| charset.c:962 (in-range INT_MIN only) | test/functional/vimscript/charset_spec.lua (new) |
| charset.c:1127 | test/functional/vimscript/charset_spec.lua (new) |
| mbyte.c:1665 | test/functional/editor/mbyte_spec.lua (new) |
| mbyte.c:1825 | test/functional/editor/mbyte_spec.lua (new) |
| mbyte.c:2117 | test/functional/editor/mbyte_spec.lua (new) |
| mbyte.c:2377 | test/functional/editor/mbyte_spec.lua (new) |
| mbyte.c:2454 | test/functional/editor/mbyte_spec.lua (new; skips without a UTF-8 locale) |
| digraph.c:1547 | test/functional/ex_cmds/digraphs_spec.lua |
| digraph.c:1707 | test/functional/ex_cmds/digraphs_spec.lua |
| digraph.c:1740 (`> 0`) | test/functional/ex_cmds/digraphs_spec.lua |
| digraph.c:1740 (`\|\|`) | test/functional/ex_cmds/digraphs_spec.lua |
| digraph.c:1905 | test/functional/ex_cmds/digraphs_spec.lua |
| digraph.c:2043 | test/functional/options/keymap_spec.lua |
| path.c:443 | test/functional/vimscript/fnamemodify_spec.lua (Linux only) |
| path.c:1659 | test/functional/vimscript/simplify_spec.lua (new) |
| path.c:2149 | test/functional/vimscript/simplify_spec.lua (new) |
| profile.c:420 | test/functional/ex_cmds/profile_spec.lua |
| profile.c:425 | test/functional/ex_cmds/profile_spec.lua |
| profile.c:694 | test/functional/ex_cmds/profile_spec.lua |
| map.c:73 | test/functional/shada/shada_spec.lua |
| map.c:75 | test/functional/shada/shada_spec.lua |
| map_glyph_cache.c:68 (`k + 2`) | test/functional/ui/glyph_cache_spec.lua (new) |
| map_glyph_cache.c:68 (`k - 1`) | test/functional/ui/glyph_cache_spec.lua (new) |

## 2. New oracle tests
New files: test/functional/editor/mbyte_spec.lua, test/functional/ex_cmds/history_spec.lua,
test/functional/ui/glyph_cache_spec.lua, test/functional/vimscript/charset_spec.lua,
test/functional/vimscript/simplify_spec.lua.
Added cases (nothing removed or changed) in: core/keycode, ex_cmds/digraphs, ex_cmds/make,
ex_cmds/profile, ex_cmds/source, ex_cmds/verbose, options/keymap, shada/shada, ui/wildmode,
vimscript/fnamemodify, vimscript/printf (all under test/functional/).

Where the triage proposed an oldtest (test/old/testdir/*.vim), the test is a functional spec
instead: kill-check runs functional and unit specs only.

## 3. Resolved by the #28 fixes (Chris chose 1b 2b 3b)
- All three C bugs are fixed on rust-port and listed in foundry/DIVERGENCE.md, each with a
  test of the fixed behaviour that fails on the old C.
- digraph.c:2162 and message.c:617 no longer exist as mutants: the lines they changed were
  rewritten by the fixes. The port is held to the fixed behaviour by the new tests.
- message.c:576 is still killed with the fix in place (checked by hand: its test, updated to
  the fixed output, fails with `e <= buflen`).
- Found while fixing bug 1: a 'comments' offset of `-` with no digits made `get_c_indent()`
  loop forever. 'comments' validation now rejects it too.

## 4. Corrections to the triage found while writing tests
- digraph.c:1547 (`add_to_showcmd` in get_digraph): Insert-mode CTRL-K goes through
  `ins_digraph()` (insert.c), so an Insert-mode test does not kill it. Only Normal mode reaches
  `get_digraph(false)` (normal.c, e.g. `r<C-k>`); the test uses that.
- Appendix A says DLOG/ILOG and asserts are compiled out. Logging below WARN is, but C
  `assert()` is live: CMakeLists.txt turns `-DNDEBUG` into `-DRELDEBUG` for RelWithDebInfo
  (Appendix B and C bug 1 rely on this).
- strings.c:113: `escape('é', 'é')` gives `é` (multibyte characters are never escaped); the
  test uses the triage's own case.

## 5. Memory-only mutants under ASAN
**ASAN/UBSan results (2026-12-18, `foundry/bin/mutate --asan --survivors`, base b58be8eb3a,
functional and old tests, two slots, 20:12-22:05):** 7 of 9 killed.
- Killed (7): message.c:1283, strings.c:214, memory.c:819, digraph.c:2065, path.c:1204,
  map.c:75 (`||`), and path.c:2277. path.c:2277 was killed by a timeout, not by a sanitizer
  report, so it is the weakest of the seven.
- Survived (2):
  - profile.c:297 (`xfree(profile_fname)` deleted): the leak needs a second `:profile start`
    in one session, and no test does that. A two-start test would catch it under ASAN only;
    proposed as a follow-up.
  - path.c:854 (`restlen + 2` in the `**N` "ignore" branch, N >= 255): no test reaches that
    branch. Whether the extra byte crosses the allocation is not checked.
- Unrelated tests that failed once and passed alone (keymap macro recording, autocmd api,
  TUI) were not counted as kills.

## Appendix A: message, cmdhist, keycodes

Source base: /home/deb/projects/neovim-oracle-wave3 at `b58be8eb3a` (RelWithDebInfo, so `NVIM_LOG_DEBUG` is off and `DLOG`/`ILOG` expand to nothing; log.h:32-42, src/nvim/CMakeLists.txt:493). C behavior was checked with /home/deb/projects/neovim-port-w2/build/bin/nvim (same C for these modules). Scratch scripts are in /tmp/triage3-A/.

#### 1. REAL GAP

| Mutant | Reason / proposed test |
|---|---|
| message.c:576 `e < buflen` -> `e <= buflen` (trunc_string) | The first-part loop can reach `e == buflen` when one grapheme carries many composing chars (`utfc_ptr2len` has no limit). The mutant then runs one more iteration, and its inner composing-char loop never meets `++e == buflen` again, so it writes the whole next cluster past the end of the buffer. Reached through userfunc.c:1326 (`12verbose`, "F returning ...", `char buf[MSG_BUF_LEN]` = 480 on the stack, room 80). Test (test/functional/vimscript or ex_cmds/verbose_spec.lua style): `exec([[function! F()\n return "a" .. repeat("\u0301", 239) .. "b" .. repeat("\u0301", 5000) .. repeat("x", 100)\nendfunction]])`, then `local out = exec_capture('12verbose call F()')`, `n.assert_alive()`, and `matches("F returning 'a" .. ("\204\129"):rep(238) .. "<cc>", out)`. Here s = `'` + `a` + 239 combining chars fills bytes 0..479 exactly, so C stops at e=480 and prints `'a` + 238 U+0301 + `<cc>`. That is what was observed: the output ends in `<cc>`, with no `...`, and nvim stays alive. The mutant writes `b` + 10000 bytes past the 480-byte stack buffer, and `-fstack-protector-strong` (in the build flags) aborts nvim with "stack smashing detected". High confidence. (The other callers cannot reach this: cmdhist.c:667 needs Columns >= 2045, quickfix.c:3593 strings are shorter than IOSIZE, and msg_strtrunc's buflen is 18x room.) |
| message.c:617 `buf[e - 1] = NUL` -> `buf[e + 1] = NUL` (trunc_string) | This is the "text fits" branch with `len < 1`. It needs `e == buflen` and also `i <= e + 3`. Via the same userfunc path: `function! G()\n return "a" .. repeat("\u0301", 239) .. "\x80\x80" .. repeat("x", 74)\nendfunction`. Trace: e=480; the tail loop takes `x`*74 + `'` (len 77), then stops at the 4-cell `<80>`, so i=482 <= 483 and the "fits" branch runs, with len = 479-480+1 = 0. C writes `buf[479] = NUL`. Observed: `exec_capture('12verbose call G()')` ends in `G returning 'a` + 238 U+0301 + `<cc>`. The mutant leaves `buf[479] = 0x81` unterminated and writes `buf[481]` (one byte into the stack canary area), so the output ends with a complete U+0301 plus whatever follows, or nvim aborts. Assert the exact C line plus `assert_alive()`. Medium confidence: the branch was hand-traced, since the C output is the same for the "fits" and "else" branches. **C BUG:** the C output here is itself wrong. The tail (`<80><80>xxx...'`) and the `...` marker are dropped, and the string is cut in the middle of a UTF-8 sequence. A related problem: when `strlen(s) >= buflen` and the text "fits" with `len >= 1`, the memmove copies `buflen - e` bytes with no NUL, which leaves `buf` unterminated (e.g. `"a"..repeat("\u0301",230).."\x80\x80b"..repeat("\u0301",100)..repeat("x",70)`; under ASAN this should show a stack-buffer-overflow read). Pinning the C bytes would freeze the bug into the oracle, so ask Chris (needs-chris): pin, or fix upstream first. |
| message.c:730 `20 + strlen(p)` -> `20 - strlen(p)` (get_emsg_lnum) | `p` = `"line %4d:"` (9 bytes), so the buffer drops from 29 to 11 bytes, and `snprintf` cuts `"line 10000:"` (11 chars + NUL) to `"line 10000"`. Lines up to 9999 still fit, which is why no test sees it. Test (test/functional/ex_cmds/source_spec.lua): `write_file('Xlong.vim', ('\n'):rep(9999) .. 'call Nope()\n')`, `feed(':source Xlong.vim<CR>')`, then `matches('\nline 10000:\nE117: Unknown function: Nope', exec_capture('messages'))`. Observed in C (`-c 'source ...'`, then `:messages`): `line 10000:` then `E117: Unknown function: Nope`. The mutant prints `line 10000` with no colon. (With a translation longer than 20 bytes, the mutant underflows `size_t` and tries a huge xmalloc.) High confidence. |
| message.c:2388 delete `msg_puts_hl("...", HLF_8, false)` (msg_outtrans_long) | The only reachable caller is cmdexpand.c:1085: listing tag matches with `wildoptions=tagfile` and CTRL-D, when the file name is wider than the remaining columns. Test (test/functional/ui/wildmode_spec.lua, Screen 80x10): tags file line `abcfunc\t<60 x 'd'>/<60 x 'e'>.txt\t1`, `set tags=Xtags wildoptions=tagfile`, `feed(':tag abc<C-D>')`. Observed with an embedded UI and screenstring(): `abcfunc f /tmp/triage3-A/dddddddddddddddddd...eeeeeeeeeeeeeeeeeeeeeeeeeeeee.txt`. Use the screen:expect line for the relative path. The mutant drops the `...`, which joins the two halves. High confidence. |
| message.c:1959 delete `msg_putchar(rs[i] - 3)` (msg_make) | The `:make coffee` easter egg prints `Milk and sugar?`; the mutant prints an empty line. No spec mentions it. Test (new test/functional/ex_cmds/make_spec.lua case): `command('set makeprg=true')`, `matches('Milk and sugar%?', exec_capture('make coffee'))`. Observed in C: `execute("make coffee")` starts with `Milk and sugar?`, followed by `:!true coffee 2>&1\| tee ...`. High confidence. |
| cmdhist.c:375 `\|\| (i = hisidx) < 0 \|\| num == 0` -> `\|\| (i = hisidx) < 0 && num == 0` | `num == 0` no longer returns -1 when the history is non-empty. It falls into the relative branch: `i = hisidx + 1`, which is the oldest entry once the ring has wrapped (and `hist[hislen]`, out of bounds, when hisidx == hislen-1). Test (test/functional/vimscript, or oldtest test_history.vim): `set history=3`, then `histadd(':', x)` for a, b, c, d. Expect `histget(':', 0) == ''` and `histdel(':', 0) == 0`. Observed in C: `''` and `0` (and `histget(':', -3) == 'b'`). The mutant returns `'b'` for histget and 1 for histdel (it deletes `b`). High confidence. |
| cmdhist.c:667 `Columns - 10` -> `Columns - 11` (ex_history) | The truncated `:history` line gets one fewer tail character. Test (Columns 80, no screen needed): `fn.histadd(':', "echo '" .. 40 two-digit numbers 00..39 .. "'")`, then `eq('>     1  echo 0001020304050607080910111213...2324252627282930313233343536373839\'', last line of exec_capture('history :'))`. Observed in C: exactly that 79-char line (head 33 cells, `...`, tail 34). The mutant's tail is 33 cells and starts at `42526...`. High confidence. |
| keycodes.c:801 `*p == NUL` -> `*p != NUL` (replace_termcodes) | A non-empty `g:mapleader` / `g:maplocalleader` is ignored (`\` is used instead), and an empty one expands to nothing. No test under test/ mentions `mapleader`. Test (test/functional/api/vim_spec.lua, nvim_replace_termcodes block): `command('let g:mapleader = ","')`, `eq(',x', api.nvim_replace_termcodes('<Leader>x', true, true, true))`; `command('let g:mapleader = ""')`, `eq('\\x', ...)`; `command('let g:maplocalleader = "ab"')`, `eq('aby', api.nvim_replace_termcodes('<LocalLeader>y', true, true, true))`. Observed in C: `\x` (unset), `,x`, `\x` (empty), `aby<` (with a trailing `<lt>`). High confidence. |
| keycodes.c:751 `(end - src) >= 3` -> `>= 4` | Without `REPTERM_DO_LT`, a key code that is exactly the last 4 bytes of the input is not translated. Callers without DO_LT: `nvim_replace_termcodes(..., do_lt=false, ...)` and usercmd.c:908. Test (api/vim_spec.lua): `eq('\r', api.nvim_replace_termcodes('<CR>', true, false, true))` (the killing assertion), with `eq('x\27', api.nvim_replace_termcodes('x<Esc>', true, false, true))` as a control that passes on both, plus `eq('<lt>', api.nvim_replace_termcodes('<lt>', true, false, true))`. Observed in C: `'^M'`, `'x^['`, `'<lt>'`. The mutant returns the literal `'<CR>'`. High confidence. |
| keycodes.c:751 `(end - src) >= 3` -> `> 3` | Same semantics as `>= 4` above. Killed by the same `'<CR>'` assertion. High confidence. |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| message.c:1146 `msg_hist_add(s, -1, 0)` -> `-2` | `msg_hist_add` only uses `len` as `len < 0 ? strlen(s) : (size_t)len` (message.c:1173). -2 takes the same branch. |
| message.c:953 `return true` -> `false` (semsg_multiline, emsg_not_now) | All 11 call sites (mapping.c:1675, eval.c:5020, input.c:3486, eval/deprecated.c:149/152, lua/executor.c:313/368/371/374, eval/funcs.c:380/414) discard the return value. |
| cmdhist.c:340 `xstrnsave(new_entry, len + 2)` -> `len + 3` | `xstrnsave` = `strncpy(xmallocz(n), s, n)`. All callers pass NUL-terminated text (cmdbuff, search patterns, the histadd string), so strncpy stops at the NUL and zero-pads. The only effect is one extra zero byte at `hisstr[len+3]`, which nobody reads: readers use `hisstrlen`, `hisstr[len+1]` (the separator) and NUL-terminated access. |
| keycodes.c:501 `utfc_ptr2len_len(bp + 1, (end - bp) + 1)` -> `+ 2` | A larger size changes `l` only when a (composing) char ends exactly one byte further on. The mutant's `l` is then `end - bp + 2`, so `end - bp > l` fails. In the original, `l` stops just before that char (or is 1 for an incomplete lead), so `bp[l + 1]` is a byte >= 0x80, not `'>'`. Both reach the same `else if`, and the result is the same for every input. |
| keycodes.c:549 delete `emsg(_(e_invarg))` (`<Char-...>` with l == 0) | Dead code. The modifier-scan loop (keycodes.c:511-517) has already run `vim_str2nr` on the same `"char-"` position, with the same flags and strict=true. On l == 0 it emits the same E474 and returns. Every route to line 549 passes the loop's check first: `last_dash + 1` is the position the loop visited, and the loop's `end - bp > 4` holds because `'>'` follows a digit at `last_dash[6]`. |

#### 3. NOT COMPILED

| Mutant | Reason |
|---|---|
| message.c:867 `SOURCING_NAME != NULL` -> `== NULL` (emsg_multiline) | Both arms are `ILOG(...)`, which is empty without `NVIM_LOG_DEBUG` (log.h:35-41). The condition has no side effects, so the behavior is the same. It would be LOG-ONLY in a Debug build. |

#### 4. MEMORY-ONLY

| Mutant | Reason |
|---|---|
| message.c:1283 delete `hl_msg_free(entry->msg)` (msg_hist_free_msg) | Leaks the chunk texts and kvec of each message evicted from, or cleared out of, the message history. Needs ASAN/LSan (e.g. `set msghistory=1`, then echo twice). |

#### 5. ASSERT/LOG-ONLY

| Mutant | Reason |
|---|---|
| cmdhist.c:642 delete `assert(history_names[histype1] != NULL)` | It is only an assert, and it is compiled out (NDEBUG in RelWithDebInfo). |

#### 6. UNREACHABLE IN TESTS

(none)

#### 7. BOUNDARY

| Mutant | Reason |
|---|---|
| keycodes.c:747 `dlen + 64 > buf_len` -> `dlen + 65 > buf_len` | Only applies to the fixed 128-byte LHS buffer (`set_maparg_lhs_rhs`). The mutant fails at dlen == 64 where C goes on, but a 64-byte translated LHS is already > MAXMAPLEN (50). So `:map` returns E474 and `nvim_set_keymap` returns "LHS exceeds maximum map length" either way. The only difference is in `mapset()` (mapping.c:2389, which ignores the return): with a >= 65-byte `lhs`, the mutant leaves `unmap_args.lhs` empty, so `buf_do_map` treats it as a "print" call and does `msg_ext_set_kind("list_cmd")` (and `msg_ext_no_fast()`). That is visible only as a stale `list_cmd` kind on the next kind-less `msg_show` with ext_messages. It is not worth a test. |

REAL GAP 10, EQUIVALENT 5, NOT COMPILED 1, MEMORY-ONLY 1, ASSERT/LOG 1, UNREACHABLE 0, BOUNDARY 1. Total 19.

## Appendix B: strings, charset, memory

Source base: /home/deb/projects/neovim-oracle-wave3 at `b58be8eb3a` (RelWithDebInfo: `NVIM_LOG_DEBUG` is off, but `assert()` is live, because CMakeLists.txt:161-164 rewrites `-DNDEBUG` to `-DRELDEBUG`). C behaviour was checked with /home/deb/projects/neovim-port-w2/build/bin/nvim, whose C for these modules is identical.

#### 1. REAL GAP

| Mutant | Reason / proposed test |
|---|---|
| strings.c:113 `l > 1` -> `l > 2` (vim_strsave_escaped_ext, copy loop) | The count loop (line 98) still treats a 2-byte character as one unit, but the copy loop now copies it byte by byte. Each lead byte is then looked up with `vim_strchr(esc_chars, byte)`, and for bytes >= 0x80 that searches for the code point U+00xx. So `escape('é', 'Ã')`: the lead byte 0xC3 matches U+00C3 'Ã' in esc_chars, and a backslash gets inserted. The result is `\é` (and the 3-byte buffer is overrun by one byte). Test (oldtest test_functions.vim, or a new functional vimscript spec using `eval`): `call assert_equal('é', escape('é', 'Ã'))`. Observed C: `é`. Mutant: `\é`. High confidence. |
| strings.c:1244 `get_unsigned_int(arg + 1, ...)` -> `arg + 2` (parse_fmt_types, positional precision) | `pstart` is used only for the overflow message. When the positional precision index is too large, the message drops its first digit. test_format.vim checks only `E1510:` (lines 306-328), so nothing sees this. Test (test_format.vim, Test_printf_pos_errors): `call assert_fails("call printf('%1$.*2000000$d', 1, 2)", 'E1510: Value too large: 2000000$')`. Observed C: `E1510: Value too large: 2000000`. Mutant: `...: 000000`. High confidence. |
| strings.c:1601 `digstart = p + 1` -> `p + 2` (vim_vsnprintf_typval, `*` field width) | `digstart` feeds `format_overflow_error` when the width *argument* is larger than 1 MiB. (Positional-index overflow is caught earlier, in parse_fmt_types.) Test (test_format.vim): `call assert_fails("call printf('%1$*2$d', 1, 2000000)", 'E1510: Value too large: 2$')`. Observed C: `E1510: Value too large: 2`. Mutant: `E1510: Value too large: ` (digstart points at `$`). A second kill without positions: `printf('%*d9', 2000000, 1)`. C gives `E1510: Value too large: ` with an empty value (a poor message; C quirk, not a bug), and the mutant gives `...: 9`. High confidence. |
| strings.c:2133 `(f\|\|F) && abs_f > 1.0` -> `(f\|\|F) \|\| abs_f > 1.0` | For `%e`/`%E` with `abs_f > 1`, the precision cap becomes `340 - log10(abs_f)` instead of 340. Test (test_format.vim or test_float_func.vim): `call assert_equal(107, strlen(printf('%.100e', 1.0e300)))`. Observed C: 107 (`1.` + 100 digits + `e+300`). Mutant: 47 (precision capped at 40). (`%g` does not kill it, because the trailing zeroes are stripped. The mutant also reaches `(size_t)log10(x<1)`, which is UB, for `%f` with |x| < 1.) High confidence. |
| strings.c:2604 delete `emsg(_(e_invarg))` (f_str2nr bad base) | `str2nr('123', 3)` still returns 0 but gives no error. Test_str2nr checks only E730/E729. Test (test_functions.vim, Test_str2nr): `call assert_fails('call str2nr("123", 3)', 'E474:')`. Observed C: `E474: Invalid argument`. Certain. |
| charset.c:368 `len = buflen - 1` -> `buflen + 1` (str_foldcase truncation) | Reached via `add_keyword` with `:syn case ignore` and a keyword longer than MAXKEYWLEN (80). `validate`/`:syn keyword` do not limit the length. C truncates the folded keyword to 80 bytes. The mutant copies 82 bytes into `name_folded[81]`, so the keyword is stored as 82 a's (and the stack is overrun by 2 bytes, which may also abort under the stack protector). Test (oldtest test_syntax.vim or functional syntax spec with `eval`): `syn case ignore`, `exe 'syn keyword XLong ' .. repeat('a', 100)`, `call setline(1, repeat('a', 80))`, then `assert_equal('XLong', synIDattr(synID(1, 1, 1), 'name'))`. Optionally also check that `execute('syn list XLong')` holds exactly `repeat('a', 80)`. Observed C: `XLong`, and the list shows 80 a's. Mutant: no match (or abort). High confidence. |
| charset.c:407 `olen != nlen` -> `olen == nlen` (str_foldcase shift) | A character whose lowercase has a different byte length is no longer shifted. KELVIN SIGN U+212A (3 bytes) folds to `k` (1 byte): the mutant writes `k` and leaves `\x84\xaa` behind. Test (same spec as above): `syn case ignore`, `exe 'syn keyword XKel x' .. nr2char(0x212a) .. 'y'`, `call setline(1, ['xky', 'XKY'])`, `assert_equal('XKel', synIDattr(synID(1, 1, 1), 'name'))` and the same for line 2. Observed C: `XKel XKel`, and `syn list XKel` shows `xky`. Mutant: the stored keyword is `xk<84><aa>y`, so there is no match. High confidence. |
| charset.c:962 assert `number >= INT_MIN` -> `> INT_MIN` (getdigits_int strict) | Asserts are live in this build. 'comments' accepts `-` plus any digits (`validate_comments` does no range check), and indent_c.c:2149 (comment handling in `get_c_indent`) parses the offset with strict `getdigits_int`. Test (functional, e.g. test/functional/editor/ or oldtest test_cindent.vim): `setl cindent comments=s-2147483648:/*,mb:*,ex:*/`, `call setline(1, ['/*', '* x', '*/'])`, `normal! gg=G`, then `assert_equal([0, 1], [indent(2), indent(3)])` and check that nvim is still alive. Observed C: `0 1`, no crash. Mutant: assertion abort. High confidence. **C BUG:** one step out of range aborts real C. `setl cindent comments=s-2147483649:/*,...` + `gg=G`, or `:command -count=2147483648 Foo echo 1`, ends in `getdigits_int: Assertion ... failed` (observed both). `validate_comments` and the usercmd `-count=` parser should range-check, as the opt-schema path at optionstr.c:2245 already does. Ask Chris before pinning. |
| charset.c:198 `room -= trs_len - 1` -> `trs_len - 2` (trans_characters) | For 2-byte translations (`^A`), `room` never shrinks, so the early return never fires and the buffer overflows. Reached via `:set` error messages (option.c:1658, IObuff 1025). Test (oldtest test_options.vim or functional options spec): `exe "silent! set ts=" .. repeat("\x01", 600)`, then `assert_equal([1024, 210, 390], [strlen(v:errmsg), count(v:errmsg, "\x01"), count(v:errmsg, '^A')])`. Observed C: `1024 210 390` (the translation stops once IObuff is full, and the rest stays raw). Mutant: all 600 are translated, giving 1234 bytes and a ~210-byte overrun of the global IObuff, so a different result or a crash. High confidence. |
| charset.c:1127 `ascii_isodigit(ptr[2])` -> `ptr[3]` (vim_str2nr `0o` prefix) | `0o` followed by exactly one octal digit is no longer seen as octal. Every existing test uses 2 or more digits. Test (test_functions.vim, Test_str2nr, or test_eval_stuff): `call assert_equal(7, str2nr('0o7', 8))` and `call assert_equal(7, 0o7)`. Observed C: `7`, and `0O5` gives 5. Mutant: `str2nr` returns 0, and the literal `0o7` fails to parse (trailing characters). Certain. |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| strings.c:2340 `return -1` -> `-2` (kv_do_printf) | No caller reads the return value. All `kv_printf` uses (memline.c, tui/*.c, input.c, input_cmdatom.c) are statement calls; grep for `= kv_printf`, `(kv_printf` and `return kv_printf` finds nothing. Besides, vsnprintf fails only on EOVERFLOW or encoding errors. |
| strings.c:2321 delete `va_end(ap)` (vim_vsnprintf_typval) | On x86-64 SysV with GCC/Clang, `va_end` is `__builtin_va_end`, which emits no code. Only the debug line info differs, which is why the object was not identical. |
| charset.c:395 `nlen > olen` -> `nlen >= olen` | Nested inside `if (olen != nlen)`, so `nlen == olen` cannot happen there. |
| charset.c:1262 `return -1` -> `-2` (hexhex2nr) | The only caller, optionstr.c:2359, tests `n < 0`. No unit test calls it through FFI. |
| memory.c:217 `total_size < size` -> `<=` (xmallocz) | `total_size = size + 1`, so it can never equal `size`. Both forms are true only on wraparound (`size == SIZE_MAX`). |
| memory.c:194 `size ? size : 1` -> `: 2` (xrealloc) | For `size == 0` it asks for 2 bytes instead of 1. The caller asked for 0 usable bytes, so nothing can observe the extra byte. |
| memory.c:173 `count && size ? count : 1` -> `: 2` (xcalloc) | For a zero `count` or `size` it allocates 2x1 bytes instead of 1x1. The caller asked for 0 usable bytes. |
| memory.c:173 `count && size ? count : 1` -> `count \|\| size ? ...` (xcalloc) | When exactly one is 0, it becomes `calloc(count, 1)` (an extra, unused buffer) or `calloc(0, 1)`. glibc returns a unique non-NULL pointer for `calloc(0, 1)`, so no OOM path is taken. It would be observable only on a libc where `calloc(0, n)` returns NULL (it would then hit `preserve_exit(E342)`). |
| memory.c:796 `arena_reuse_blk_count < REUSE_MAX` -> `<=` (free_block) | The reuse cache keeps 5 blocks instead of 4. Blocks are interchangeable `ARENA_BLOCK_SIZE` chunks, and `arena_free_reuse_blks` drains the cache whatever its count. The only difference is one cached 4 KiB block. |

#### 3. NOT COMPILED

(none)

#### 4. MEMORY-ONLY

| Mutant | Reason |
|---|---|
| strings.c:214 `(csh_like \|\| do_newline)` -> `(csh_like && do_newline)` (shellescape length count) | Only the count loop changes; the copy loop (line 261) is unchanged, so the output is identical. The allocation is short by 1 byte per newline when exactly one of csh_like/do_newline holds: `shellescape("a\nb", 1)` with sh, or `fnamemodify(..., ':S')` with a csh 'shell'. This is a heap overflow that ASAN catches with a single newline. A huge newline count might crash a plain build, but not reliably. |
| memory.c:819 delete `xfree(b)` (arena_mem_free) | Leaks every arena block after the first (custom `fix_blk`s and extra blocks). Needs LSan. |

#### 5. ASSERT/LOG-ONLY

| Mutant | Reason |
|---|---|
| strings.c:677 `&&` -> `\|\|` inside `STATIC_ASSERT` (tv_ptr) | A compile-time check whose condition is true either way. It generates no code; only the line info differs. |
| strings.c:2033 `assert(str_arg_l < sizeof(tmp))` -> `<=` | Only the assert is weaker. `str_arg_l` cannot reach 350 = TMP_LEN: the precision is capped at 340 (%e max is `-1.` + 340 + `e+308` = 348), and %f above 1e307 takes the inf path. |

#### 6. UNREACHABLE IN TESTS

| Mutant | Reason |
|---|---|
| memory.c:177 delete `try_to_free_memory()` (xcalloc) | Runs only after `calloc` returns NULL, which needs a real OOM or a fault-injection malloc. |
| memory.c:180 delete `preserve_exit(e_outofmem)` (xcalloc) | Runs only when the retry `calloc` also fails (OOM). The mutant would then return NULL. |

#### 7. BOUNDARY

(none)

REAL GAP 10, EQUIVALENT 9, NOT COMPILED 0, MEMORY-ONLY 2, ASSERT/LOG 2, UNREACHABLE 2, BOUNDARY 0. Total 25.

## Appendix C: mbyte, digraph, fuzzy

Source base: /home/deb/projects/neovim-oracle-wave3 at `b58be8eb3a` (RelWithDebInfo, so `NVIM_LOG_DEBUG` is off). C behavior was checked with /home/deb/projects/neovim-port-w2/build/bin/nvim (`--clean --headless`, `VIMRUNTIME` = that tree's runtime, LANG=en_US.UTF-8 unless noted). Scratch files are in /tmp/triage3-C/.

#### 1. REAL GAP

| Mutant | Reason / proposed test |
|---|---|
| mbyte.c:2117 `(uint8_t)(*p) >= 0x80` -> `> 0x80` (`utf_find_illegal`) | The lone continuation byte 0x80 is no longer treated as illegal, so `8g8` skips over it. Test_normal_8g8 (test/old/testdir/test_normal.vim) covers 0xff, a truncated sequence and an overlong sequence, but never 0x80 itself. Add: `call setline(1, "___\x80___")`, `norm! 1G08g8`, `call assert_equal([0, 1, 4, 0, 4], getcurpos())`. Observed in C: `[0, 1, 4, 0, 4]`. Mutant: no illegal byte is found, so the cursor stays at col 1 (and it beeps). Certain. |
| mbyte.c:2454 `s[i] == '_'` -> `s[i] != '_'` (`enc_locale`) | Every character except `_` turns into `-`, so under a UTF-8 locale `nl_langinfo(CODESET)` = "UTF-8" becomes "-----", and `fenc_default` (the `default` entry of 'fileencodings') becomes "-----". That name has no converter, so reading with it fails and the file is read with an empty 'fenc'. strftime()/strptime() are not affected, because `convert_setup` to "-----" leaves CONV_NONE in both versions. Test (functional, e.g. test/functional/options/defaults_spec.lua or editor/): `clear({env = {LC_ALL = 'C.UTF-8'}})`, then skip unless `eval('v:ctype'):lower():match('utf%-?8')`. Write an ASCII file `Xfenc` containing `abc`, then `command('set fencs=default')` and `command('edit Xfenc')`, and assert `eq('utf-8', eval('&fenc'))`. Observed in C: `utf-8` with LC_ALL=C.UTF-8 and with en_US.UTF-8. I simulated the mutant with `set fencs=-----`: 'fenc' comes out `''`. Under LC_ALL=C, C itself gives `''`, hence the locale guard. High confidence (it depends on a UTF-8 locale existing on CI; macOS has no C.UTF-8, so use en_US.UTF-8 there). |
| mbyte.c:2377 `if (p != r)` -> `if (p == r)` (`enc_canonize`) | When `enc_skip` stripped a "8bit-" or "2byte-" prefix and the rest is a canonical name, the `STRMOVE` is skipped, so the prefix stays. (With `p == r` the mutant's STRMOVE(r, r) does nothing.) Test (test/old/testdir/test_options.vim or a functional options spec): `set fenc=8bit-latin1`, then `call assert_equal('latin1', &fenc)`, and `set fenc=2byte-cp936`, then `call assert_equal('cp936', &fenc)`. Observed in C: `latin1`, `cp936`. Mutant: `8bit-latin1`, `2byte-cp936`. No test under test/ mentions `8bit-` or `2byte-`. Certain. |
| mbyte.c:1665 `rlen > IOSIZE - 20` -> `rlen > IOSIZE + 20` (`show_utf8`) | `g8` on a grapheme cluster longer than about 1005 bytes of hex output. C stops at rlen > 1005. The mutant goes on: snprintf truncates at 1024, then `STRCPY(IObuff + rlen, "+ ")` writes past `IObuff[IOSIZE]`, then `IOSIZE - rlen` underflows to a huge size_t, so the following snprintf calls are unbounded. The result is a global-buffer overflow of about 20 bytes and a longer message (or an assert abort). Test (extend Test_normal34_g_cmd3 in test_normal.vim): `call setline(1, 'a' .. repeat("\u0301", 200))`, `let a = execute(':norm! 1G0g8')`, then `call assert_equal(1009, strlen(a))` and `call assert_equal('+ cc ', a[-5:])`. Observed in C: strlen 1009 (leading "\n" + 1008), ending ` + cc 81 + cc 81 + cc `. Certain. |
| mbyte.c:1825 `.len = (next_code < 0 ? 1 : next_len)` -> `next_code <= 0` (`utf_ClusterInfo_impl`) | `next_code == 0` happens only for an overlong NUL (`C0 80`, `E0 80 80`, ...): `utf_ptr2CharInfo_impl` does not reject overlongs, and `C0 80` decodes to 0. C keeps it as one char of len 2; the mutant gives it len 1, so the stray `0x80` becomes a separate char. Test (test/old/testdir/test_utf8.vim next to the strwidth checks, or functional `eq(2, fn.strwidth('x\192\128'))`): `call assert_equal(2, strwidth("x\xC0\x80"))`. Observed in C: 2 (and `strwidth("\u00e9\xC0\x80")` = 2, `strtrans` gives `é<00>`). Mutant: 3 (x = 1, value-0 char = 1, then 0x80 as value -1 = 1). The base must not be ASCII-followed-by-ASCII; `x` works because the next byte (0xC0) is >= 0x80 and so goes through `_impl`. High confidence (worked through by hand). |
| digraph.c:1707 `msg_col > 0` -> `msg_col >= 0` (`digraph_header`) | An extra newline whenever a header is printed at column 0. In normal listings a header always follows an entry (msg_col > 0), which is why the test survived. Column 0 can be reached by making every default digraph print nothing (result == char2), so the "Custom" header comes right after the leading `\n`. Test (Test_digraphs_output in test/old/testdir/test_digraph.vim, or a new function): `for [c, r] in digraph_getlist(1) \| call digraph_set(c, c[1]) \| endfor`, then `call assert_match("^\nCustom\nNU U   85", execute('digraphs!'))`. Observed in C: output starts `"\nCustom\nNU U   85    "` (one newline). Mutant: `"\n\nCustom\n..."`. High confidence. The same test kills digraph.c:1740 `>` (next row). |
| digraph.c:1740 `previous >= 0 && use_headers` -> `previous > 0 && ...` (`listdigraphs`) | `previous` is 0 after the default loop only when no default digraph was printed. Same setup as above (redefine all 1366 defaults with `result == char2`, which `getexactdigraph` returns and `listdigraphs` then filters out). C prints the "Custom" header; the mutant omits it. Same assertion: `assert_match("^\nCustom\n", execute('digraphs!'))`. Verified in C as above. High confidence. |
| digraph.c:1740 `previous >= 0 && use_headers` -> `\|\|` (`listdigraphs`) | Plain `:digraphs` (no `!`, `use_headers` false, `previous` stays 0) now prints a "Custom" header before the user digraphs. Test_digraphs_output only checks headers in `:digraph!` output. Add after `digraph lt 60`: `call assert_notmatch('Custom', execute(':digraph'))` and `call assert_match('\<lt <   60', execute(':digraph'))`. Observed in C with `digraphs ab 88`: `:digraphs` ends `"...st ﬆ  64262ab X   88"` (no header), while `:digraphs!` ends `"...\nCustom\nab X   88"`. Certain. |
| digraph.c:2043 delete `keymap_unload()` (`keymap_init`) | `set keymap=` no longer removes the buffer-local `:lmap`s. Test_loadkeymap (test_digraph.vim) does `set keymap=czech` ... `set keymap=` but never checks that the mappings are gone. Add after `set keymap=`: `call assert_equal('', maparg('2', 'l'))`. Observed in C: `maparg('2','l')` is `ě` while czech is loaded and `''` after `set keymap=`, and `execute('lmap')` = "\n\nNo mapping found". Mutant: `ě` stays. Certain. |
| digraph.c:1547 delete `add_to_showcmd(c)` (`get_digraph`, non-cmdline) | After `CTRL-K {char1}` in Insert or Normal mode, the first digraph char no longer shows in 'showcmd'. No test checks showcmd during CTRL-K. Test (functional, e.g. test/functional/editor/mode_insert_spec.lua): `command('set showcmd showcmdloc=statusline')`, `feed('i<C-k>a')`, then `eq('a', api.nvim_eval_statusline('%S', {}).str)`. The RPC request is served while `plain_vgetc` waits for char2. Finish with `feed('e<Esc>')` and `eq('æ', api.nvim_get_current_line())`. Observed in C (a headless instance driven over RPC): `%S` = `"a"`, line = `æ`. Mutant: `""`. With a Screen attached, expect `^Ka` in the showcmd column instead. High confidence. |
| digraph.c:1905 `return FAIL` -> `return OK` (`get_digraph_chars`, after E1214) | After E1214 for a string longer than 2 chars, the mutant still registers the first two chars as a digraph, and digraph_set() returns true. The existing `assert_fails('call digraph_set("aaa", "あ")', 'E1214:...')` only checks the error, which both versions emit. Add to Test_digraph_set_function: `call assert_fails('call digraph_set("xyz", "X")', 'E1214:')`, `call assert_equal('y', digraph_get('xy'))`, plus `silent! let r = digraph_set('xyz', 'X')` and `call assert_false(r)`. Observed in C: `digraph_get('xy')` is `y` before and after, and `r` = v:false. Mutant: `X` and v:true. Use "xyz", not "b": with one char, `char2` is uninitialized in the mutant (UB). Certain. |
| digraph.c:2162 `char buf[KMAP_MAXLEN + 10]` -> `+ 11` (`keymap_unload`) | **C BUG:** `keymap_unload` builds `"<buffer> %s"` in a 30-byte buffer, but `ex_loadkeymap` accepts any `from` with from+to < KMAP_LLEN (200); KMAP_MAXLEN (20) is never enforced. A `from` of 21+ chars is truncated, so the `:lunmap` misses and the lmap survives `set keymap=`. The mutant's 31-byte buffer fits a 21-char `from` exactly, so the mapping is removed. Observable. Repro: a keymap file `keymap/longkey.vim` on 'rtp' containing `loadkeymap`, `abcdefghijklmnopqrstu X`, `abcdefghijklmnopqrst Y`, `q Z`. After `set keymap=longkey` and then `set keymap=`, observed in C: `maparg('abcdefghijklmnopqrstu','l')` = `X` (leaked), and the 20-char and 1-char entries are `''`. Mutant: all `''`. Pinning `X` would freeze a bug into the oracle, so ask Chris (needs-chris): pin the C behavior, or fix upstream (size buf as KMAP_LLEN + 11, like ex_loadkeymap) and pin `''`. Certain about the behavior. |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| mbyte.c:2553 `ICONV_ERRNO == ICONV_EINVAL` -> `!=` (`iconv_string`) | The condition is `!vc_fail && unconvlenp != NULL && (...)`. `iconv_string` is called only from `string_convert_ext` (mbyte.c:2843), passing that function's `unconvlenp`, and `string_convert_ext` has exactly one caller, `string_convert` (mbyte.c:2695), which passes NULL. fileio.c calls `iconv()` directly. So `unconvlenp != NULL` is never true and the parenthesized part is never evaluated. |
| mbyte.c:1748 `(cur_pos - start) < 6` -> `<= 6` (`utf_head_off`, backtrack loop) | The extra step happens only when byte cur_pos-6 is a continuation byte. Then C has `prev_len = utf8len_tab[0x80..0xBF] = 1 < 6`, which is invalid, so `start = cur_pos`. The mutant moves to cur_pos-7, where every byte has `utf8len_tab` <= 6 < 7, so `prev_len < cur_pos - start` is again true and it breaks with `start = cur_pos`. Same result, and `utf_ptr2CharInfo_impl` reads stay inside the NUL-terminated string. |
| digraph.c:1755 `char buf[30]` -> `[31]` (`digraph_getlist_appendpair`) | Only a stack-array size change. At most 2 + NUL, or 4 UTF-8 bytes + NUL, are written. No bound uses sizeof(buf). |
| digraph.c:1830 `char buf[30]` -> `[31]` (`printdigraph`) | The longest content is " " + 4-byte char + " " + `" %3d"` of a result below 2^31 (12 chars), far under 30, so the `vim_snprintf(..., sizeof(buf) - ...)` bound never truncates in either version. |
| digraph.c:2048 `+ 14` -> `+ 15` (`keymap_init` buflen) | `"keymap/%s_%s.vim"` needs strlen(kmp) + strlen(enc) + 12 + NUL = +13. One more spare byte changes nothing (vim_snprintf is bounded by buflen and never truncates). |
| digraph.c:2185 delete `status_redraw_curbuf()` (`keymap_unload`) | Every path into `keymap_unload` already redraws the status lines afterwards. `did_set_keymap` (optionstr.c:1488) calls `status_redraw_buf(buf)`, and the option has `redraw = {'statuslines', 'current_buffer'}`. `ex_loadkeymap` calls `status_redraw_curbuf()` at its end (digraph.c:2146). The `keymap_init` calls from `enter_buffer` (buffer.c:1875) and `do_ecmd` (ex_cmds.c:2932) are followed by `redraw_later(curwin, UPD_NOT_VALID)` / `redraw_curbuf_later(UPD_NOT_VALID)`, and `win_update` sets `w_redr_status` for type >= UPD_NOT_VALID (drawscreen.c:1486). |
| fuzzy.c:927 `/ 2` -> `/ 3` (`match_positions` overflow guard) | `n <= m <= MATCH_MAX_LEN` (`setup_match_struct` truncates both to MATCH_MAX_LEN, and `n > m` returns earlier), so n is at most 1024. Both thresholds are around 10^14, so the guard never fires. |
| fuzzy.c:932 `* 2` -> `* 3` (`match_positions` xmalloc) | It only allocates more. D and M use the first 2*n*MATCH_MAX_LEN entries and the extra third is never touched. |
| fuzzy.c:900 `m > MATCH_MAX_LEN \|\| n > m` -> `&&` | `m > MATCH_MAX_LEN` is always false (`setup_match_struct` caps `haystack_len` at MATCH_MAX_LEN), so C reduces to `n > m` and the mutant to `false`. `n > m` is also impossible: the only caller (fuzzy.c:122) runs `match_positions` only after `has_match(pat, str)`. That walks both strings cluster by cluster (`utfc_ptr2len`, the same step as `MB_PTR_ADV` in `setup_match_struct`), and each needle cluster consumes at least one haystack cluster. So clusters(needle) <= clusters(haystack), and min(., 1024) keeps the order. |
| fuzzy.c:181 `-1` -> `-2` (`fuzzy_match_item_compare`) | qsort comparator: only the sign is used. |
| fuzzy.c:450 `1` -> `2` (`fuzzy_match_str_compare`) | qsort comparator: only the sign is used. |
| fuzzy.c:481 `1` -> `2` (`fuzzy_match_func_compare`) | qsort comparator: only the sign is used. |
| fuzzy.c:483 `v1 > v2` -> `v1 >= v2` (`fuzzy_match_func_compare`) | Reached only after the `if (v1 == v2)` return on line 481, so `>=` and `>` agree. |
| fuzzy.c:560 `str == NULL \|\| pat == NULL` -> `&&` (`fuzzy_match_str_in_line`) | Neither argument is ever NULL. insexpand.c:2153 passes `ptr = buf` (stack array) and `leader` (only when `leader_len > 0`). fuzzy.c:655 (`search_for_fuzzy_match`) checks `*ptr != NULL` first, and `pattern` is `ins_compl_leader()` from insexpand.c:4488, which is non-NULL because `in_fuzzy_collect` requires `compl_length > 0` (`compl_orig_text` is set). |

#### 3. NOT COMPILED

(none)

#### 4. MEMORY-ONLY

| Mutant | Reason / proposed test |
|---|---|
| digraph.c:2065 delete `xfree(buf)` (`keymap_init`, success path) | Leaks the `keymap/<name>.vim` path string on every successful keymap load. Nothing else changes. LSan/ASAN catches it with Test_loadkeymap (`set keymap=czech`). |

#### 5. ASSERT/LOG-ONLY

(none)

#### 6. UNREACHABLE IN TESTS

| Mutant | Reason |
|---|---|
| digraph.c:1745 delete `fast_breakcheck()` (`listdigraphs`, default-table loop) | This only matters if an interrupt (CTRL-C typeahead or SIGINT, both noticed only when the event loop is polled) arrives during the few milliseconds the 1366 defaults take to print. A more-prompt `q` sets `got_int` inside the message code, independent of this call, and the custom-digraph loop keeps its own `fast_breakcheck`. A test would race. It needs a hook that injects an interrupt mid-listing. |

#### 7. BOUNDARY

(none)

REAL GAP 12, EQUIVALENT 14, NOT COMPILED 0, MEMORY-ONLY 1, ASSERT/LOG-ONLY 0, UNREACHABLE IN TESTS 1, BOUNDARY 0. Total 28.

## Appendix D: path, profile, map, map_glyph_cache

Source base: /home/deb/projects/neovim-oracle-wave3 at `b58be8eb3a` (RelWithDebInfo, so `NVIM_LOG_DEBUG` is off and `DLOG`/`ILOG` expand to nothing; Linux, so the `MSWIN` and `CASE_INSENSITIVE_FILENAME` branches are compiled out). C behavior was checked with /home/deb/projects/neovim-port-w2/build/bin/nvim (same C for these modules). Scratch files are in /tmp/triage3-D/.

#### 1. REAL GAP

| Mutant | Reason / proposed test |
|---|---|
| path.c:2149 `get_past_head(dir_name) == dir_name + len` -> `!=` | `path_shorten_fname(full, "/")`: C takes the "dir is a path head" shortcut and returns `full + 1`. The mutant skips it, then finds `full[1]` is not a separator and returns NULL. So with cwd `/`, buffer names are no longer made relative. Observed in C: `nvim --clean --headless -c 'edit /Xnodir/Xfile' -c 'cd /' -c 'echo bufname()'` prints `Xnodir/Xfile` (the mutant prints `/Xnodir/Xfile`). Cheapest test (test/unit/path_spec.lua, `describe('path_shorten_fname')`, skip on Windows where `path_head_length()` is 3): `eq('etc/passwd', ffi.string(cimp.path_shorten_fname(to_cstr('/etc/passwd'), to_cstr('/'))))`. Functional variant (test/functional/ex_cmds/cd_spec.lua): `command('edit /Xnodir/Xfile')`, `command('cd /')`, `eq('Xnodir/Xfile', fn.bufname())`. High confidence. |
| path.c:443 `plen > MAXPATHL - pathsep_len` -> `>=` | `pathsep_len` is `sizeof("/")` = 2, so the two versions differ only at `plen == 4094`. C appends `/` (4095 chars plus NUL fit in MAXPATHL = 4096), but the mutant returns false and appends nothing. Reachable through `fnamemodify(dir, ':p')` (eval/fs.c:137). Observed in C: I created an existing directory whose absolute path is exactly 4094 chars (components of at most 200 chars under /tmp/triage3-D/L). `fnamemodify(p, ':p')` then returns 4095 chars ending in `/`. The mutant returns the 4094-char path without the `/`. Test (test/functional/vimscript/fnamemodify_spec.lua, Linux only because macOS PATH_MAX is 1024): build `p = fn.getcwd() .. '/Xlongdir'` and append `'/' .. ('d'):rep(n)` components (at most 200 chars each), so that `#p == 4094`. Then `fn.mkdir(p, 'p')`, `eq(p .. '/', fn.fnamemodify(p, ':p'))`, and remove Xlongdir in `finally`. High confidence. |
| path.c:1659 `if (p[1] != NUL)` -> `p[2]` | Inside the `"."` branch of `simplify_filename`, `p[1]` is either `/` or NUL. For a trailing `"./"` (`p[1] == '/'`, `p[2] == NUL`), the mutant takes the "end of name" path instead: `tail = p + 1`, `p--`, memmove. That leaves `p` on a `/`, and the next iteration deletes it as a "duplicate /". So `simplify('foo/./')` gives `foo` (C gives `foo/`) and `simplify('/foo/./')` gives `/foo` (C gives `/foo/`). Hand-traced. C observed: `simplify('foo/./')` = `foo/`, `simplify('foo/.//')` = `foo/`, `simplify('/foo/./')` = `/foo/`. When `p[1] == NUL` the mutant also reads one byte past the string's NUL (`"foo/."`, an out-of-bounds read under ASAN). Test (test/old/testdir/test_functions.vim, `Test_simplify`, or functional vimscript eval spec): `call assert_equal('foo/', simplify('foo/./'))` and `call assert_equal('/foo/', simplify('/foo/./'))`. High confidence. |
| profile.c:694 `si->sn_prof_on && --si->sn_pr_nest == 0` -> `\|\|` | When the script is being profiled, the `\|\|` short-circuits, so `sn_pr_nest` is never decremented. `script_prof_save` restarts `sn_pr_child` only on the 0 -> 1 nest transition, so from the second function call onward, `profile_end` runs on a *duration* rather than a start stamp. That gives `os_hrtime() - small`, a huge children time. `profile_self` then sees `total <= children` and stops adding to the script's self time. Observed in C, profiling a script made of `func Foo()`/`endfunc`, `call Foo()`, `call Foo()`, `for i in range(200000) \| endfor`: `Total time: 0.105600`, `Self time: 0.105599`. Mutant: `Self time: 0.000000`. Test (test/old/testdir/test_profile.vim, `Test_profile_file` style): write that script, `profile start Xprofile_file.log`, `profile file Xprofile_file.vim`, `so Xprofile_file.vim`, `profile dump`, read the log, then `let tot = str2float(matchstr(lines[2], '[0-9.]\+$'))`, `let self = str2float(matchstr(lines[3], '[0-9.]\+$'))` and `call assert_true(self > tot / 2)` (the loop dominates both). Existing asserts only check `^ Self time:\s\+\d\+\.\d\+$`. High confidence. |
| profile.c:420 delete `fprintf(fd, "           ")` (prefer_self, total == self) | Function-line rows where total == self (no child calls, which makes the two values exactly equal) leave the total column blank. Without the 11 spaces, the self time shifts into the total column. Deterministic: observed in C, a profiled `Foo2()` with body `let x = 1` gives the row `    1              0.000004   let x = 1` (14 spaces between the count and the time, since `%10.6lf` pads 2 more). The mutant gives `    1   0.000004   let x = 1`. Test (test_profile.vim, `Test_profile_func` style, tightening the loose `^\s*1\s\+.*\s\(let\|var\) ...` matches): `call assert_match('^    1 \{14}\d\.\d\{6}   let x = 1$', lines[N])` for a line in a function that calls nothing. High confidence. Timing digits are not asserted, only the column layout. |
| profile.c:425 delete `fprintf(fd, "           ")` (!prefer_self, total == self) | Only `prof_sort_list(..., "TOTAL", false)` passes `prefer_self == false`. For a function with no calls (total == self exactly), C leaves the self column blank. Observed in C: `    1   0.000005             Foo2()` (13 spaces). The mutant gives `    1   0.000005  Foo2()`. Test (test_profile.vim, `FUNCTIONS SORTED ON TOTAL TIME` block): `call assert_match('^    1   \d\.\d\{6} \{13}Foo2()$', <Foo2 row>)` for a Foo2 that calls nothing. Find the row by `match()` on `Foo2()$` because the sort order is timing-dependent. High confidence. |
| map.c:73 `p[1] == NUL` -> `p[1] != NUL` (hash_path_t) | `Set(path_t)` dedupes `v:oldfiles` when reading ShaDa (shada.c:1162). The mutant stops hashing at the first interior separator and *does* hash a lone trailing one. So `/q/` and `/q` (equal under `path_cmp`, which ignores one trailing slash) get different hashes: 48717 (bucket 13) vs 1570 (bucket 2). The set lookup misses, and both names land in `v:oldfiles`. Longer paths survive in the existing test (shada_spec "deduplicates items on case-insensitive systems") because both hash only `/home`. Observed in C (script /tmp/triage3-D/sh.vim: `edit /q`, setline, `mark a`, `wshada! S`, `bw!`, `edit /q/`, setline, `mark b`, `wshada S`, `bw!`, `rshada! S`, `echo v:oldfiles`): `['/q/']`. Mutant: 2 entries. Test: add to test/functional/shada/shada_spec.lua next to that test, using a top-level single-char path (not under /tmp, which default 'shada' `r/tmp` excludes; the file need not exist): `eq(1, #api.nvim_get_vvar('oldfiles'))`. High confidence. |
| map.c:75 `!vim_ispathsep(p[-1])` -> `p[-2]` (hash_path_t) | For a trailing separator after a one-char component (`/q/`), `p[-2]` is `/`, so the mutant does not stop and hashes the trailing `/`. The hash no longer matches `/q`. Killed by the same `/q` + `/q/` oldfiles test above (C: one entry). The `nonexistent/héllo` case in the current test has a multi-char last component, so it cannot kill this. High confidence. |
| map_glyph_cache.c:68 `hash[idx] = k + 1` -> `k + 2` | `mh_rehash_glyph` runs on growth (the 13th distinct glyph of more than 4 bytes; `upper_bound` 12 for 16 buckets). With `k + 2`, each old bucket points one byte into its key, so later lookups of the first 12 glyphs miss and re-intern them at new indices. Screen text stays correct (cells keep their old index), but the `schar_T` for the same glyph changes. `grid_put_linebuf` therefore treats those cells as changed and resends them. Observed in C with a raw msgpack UI client (/tmp/triage3-D/ui_probe.lua: `nvim_ui_attach` 40x5 ext_linegrid, `nvim_buf_set_lines` with 16 glyphs `a..p` + U+0301 + U+0308, 5 bytes each, then `nvim__redraw({valid=false, flush=true})` twice): 0 `grid_line` cells after each redraw. Mutant: the 12 pre-rehash glyph cells are resent on the first redraw. Test (test/functional/ui/multibyte_spec.lua): `Screen.new(40, 5)`, set that line, `screen:expect(...)`, wrap `screen._handle_grid_line` to count cells, call `api.nvim__redraw({ valid = false, flush = true })`, `screen:expect_unchanged()`, then `eq(0, count)`. Medium confidence: the mutant side was traced by reading the code, not run. Port note: glyph indices are not otherwise exposed. |
| map_glyph_cache.c:68 `hash[idx] = k + 1` -> `k - 1` | Same mechanism. Key 0 gets `UINT32_MAX` (a tombstone), and the others point at the last byte of the previous key. All 12 old glyphs miss and are re-interned. Killed by the same redraw-count test. Medium confidence. |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| path.c:2070 `c1 == NUL \|\| c2 == NUL \|\| c1 != c2` -> `(c1 == NUL && c2 == NUL) \|\| c1 != c2` | Same truth table. If exactly one of c1/c2 is NUL, then `c1 != c2` holds and both versions break. If both are NUL, both break. If they are equal and non-NUL, neither breaks. The compiler just did not fold the two to the same object. |
| path.c:687 `len + 1 >= buflen` -> `len - 1 >= buflen` | `buflen = strlen(path) + MAXPATHL` (4096 extra), and `len = (s - buf) + strlen(name)`. `s - buf` is at most `strlen(path)`, because buf is a copy of the path prefix with backslashes removed, and directory entry names are at most NAME_MAX = 255. So `len + 1 < buflen` always, and both conditions are always false. (`len - 1` cannot wrap because `name` is never empty.) |
| profile.c:224 `? -1 : 1` -> `? -1 : 2` | Every caller uses only the sign: `profile_passed_limit` (`< 0`), syntax.c:2716 (`< 0`), and the qsort comparators `prof_total_cmp`/`prof_self_cmp` (profile.c:457/465) and syntax.c:5806. The documented contract is <0/0/>0. |
| profile.c:224 `? -1 : 1` -> `? -2 : 1` | Same as above. |
| profile.c:801 `ga_len <= idx && ga_len < maxlen` -> `\|\|` | After `ga_grow`, `idx < maxlen`, so the mutant just keeps zeroing slots up to `ga_maxlen`. The extra slots have `snp_count = 0`. The only reader, `script_dump_profile` (profile.c:747), skips `snp_count == 0` exactly as it skips `i >= ga_len`. `script_line_end` checks `idx < ga_len`, and idx was set within range. Later starts never re-zero used slots in either version, because `ga_len > idx`. |
| profile.c:846 `sn_prl_idx = -1` -> `-2` | `sn_prl_idx` is read only as `>= 0` (profile.c:823, :835) and is always reassigned in `script_line_start`. |
| profile.c:961 setvbuf size `bufsize + 1` -> `bufsize - 1` | The buffer is still 8193 bytes. Only the auto-flush threshold moves (8193 -> 8191), and only for a report bigger than 8 KiB (`time_finish` flushes once otherwise). File content per process is identical. Only the interleaving with other processes writing the same --startuptime file can change, and that is nondeterministic anyway. |
| profile.c:545 `uf_profiling && LNUM >= 1 && LNUM <= len` -> `(uf_profiling && LNUM >= 1) \|\| LNUM <= len` | Callers (userfunc.c:3774, ex_docmd.c:508) only run with `do_profiling == PROF_YES`, and `1 <= SOURCING_LNUM <= uf_lines.ga_len` always holds for a function line (a running function cannot be redefined, E127). So the only new case is a function that is *not* profiled, where the mutant writes `uf_tml_idx/start/children/wait/execed`. Those fields are read only under `uf_profiling` (`func_line_exec`/`func_line_end`, `prof_child_exit`, userfunc.c:1295). If profiling is later enabled, the first `func_line_end` sees `uf_tml_execed == false` (set by the mutant, never set true while unprofiled), so it only resets `idx = -1`. Nothing is counted. |
| map.c:145 `n_buckets * UPPER_FILL + 0.5` -> `- 0.5` | Lowers `upper_bound` by one (e.g. 12 -> 11 for 16 buckets). This only changes when a grow or tombstone rehash happens, and so the bucket layout; the bound stays well below `n_buckets`, so probing always terminates. Iteration (`set_foreach`/`map_foreach*`, map_defs.h:212-240) walks the dense `keys[]` array, which rehash never reorders, and the glyph-cache indices are `keys[]` offsets. No API result or iteration order depends on the bucket layout. |
| map.c:139 `n_min_buckets < 16 ? 16` -> `<= 16 ? 16` | At `n_min_buckets == 16` both give 16, followed by the same `roundup32`. |
| map.c:89 `a == NULL \|\| b == NULL` -> `&&` | The only `Set(path_t)` user is shada.c:949-1263 (oldfiles dedupe). Keys and probes are `filemark.fname`, which is never NULL there: entries without a file name are rejected at parse time (shada.c:3292 "is missing file name"). `a == b` (both NULL) is handled above. |
| map.c:74 `start != p` -> `\|\| start != p` (hash_path_t) | Becomes `(sep && p[1] == NUL) \|\| (p != start && !sep(p[-1]))`, so hashing stops at the second char of the first component. This only adds collisions. The hash/equality invariant still holds on Linux: `path_cmp`-equal keys are either identical or `s` vs `s + "/"` (s not ending in a separator). Those hash the same prefix, and `s + "/"` breaks at the lone trailing `/` exactly where `s` ends. `p[-1]` is read only when `p != start`, so there is no out-of-bounds read. |

#### 3. NOT COMPILED

(none)

#### 4. MEMORY-ONLY

| Mutant | Reason |
|---|---|
| path.c:1204 delete `xfree(curdir)` | Leaks one MAXPATHL buffer per `expand_in_path` call (`:find`, `globpath`-style expansion with 'path'/'cdpath'). No functional change. LSan catches it. |
| path.c:854 `memmove(p, rest, restlen + 1)` -> `restlen + 2` | "Ignore" branch for `**N` with N >= 255 or too many paths. It copies one extra byte past the NUL into the area that is now past the shortened string's NUL, so the string content is unchanged. The source byte (`path[pathlen + 1]`) is inside the MAXPATHL buffer unless `pathlen == MAXPATHL - 1`. It is an uninitialized read (MSan) and, at that edge, a 1-byte heap overflow read (ASAN). |
| path.c:2277 `j > non_suf_match` -> `j >= non_suf_match` | The extra iteration does `files[nsm] = files[nsm - 1]`, and `files[nsm++] = p` overwrites it right away, so the result is the same. When `non_suf_match == 0` it reads `files[-1]`, an 8-byte heap underflow read. That happens on almost every `expand_wildcards` with 2 or more matches, so ASAN flags it immediately. |
| profile.c:297 delete `xfree(profile_fname)` | `:profile start f1` followed by `:profile start f2` leaks the first name. Output is unchanged. |
| map.c:75 `&& !vim_ispathsep(p[-1])` -> `\|\| !vim_ispathsep(p[-1])` | At `p == start` this reads `p[-1]`, one byte before the key (oldfiles strings are separate heap allocations, so it lands in the malloc header or the ASAN redzone). The glibc header byte is never `/`, so every key hashes to 0. That is just collisions: lookups stay correct through `path_cmp`. Detectable only as an ASAN heap-buffer-overflow read. |

#### 5. ASSERT/LOG-ONLY

| Mutant | Reason |
|---|---|
| map_glyph_cache.c:40 delete `abort()` (probe wrapped around) | Safety abort for a full table. `n_occupied < upper_bound` (about 0.77 x n_buckets) is enforced before every put (map_glyph_cache.c:78), so an empty bucket always exists. Triangular probing over a power-of-two table reaches it before returning to `last`. The abort never fires in either version. |

#### 6. UNREACHABLE IN TESTS

(none)

#### 7. BOUNDARY

(none)

REAL GAP 10, EQUIVALENT 12, NOT COMPILED 0, MEMORY-ONLY 5, ASSERT/LOG-ONLY 1, UNREACHABLE 0, BOUNDARY 0. Total 28 (path 8, profile 10, map 7, map_glyph_cache 3).
