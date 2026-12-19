# Evidence pack: `message` (wave 3)

- Branch `port/wave3`, from `origin/rust-port` `4ca39a3931`; one commit per module, for the combined wave 3 PR. Oracle: wave 3 (#29, approved in #30, plan answers in #30).
- C before: `src/nvim/message.c`, 3799 lines, 105 exported functions, 26 static function definitions.
- C after: **deleted**.
- Rust: `rust/mods/message/src/` (lib.rs), 5613 lines.

## Functions

`msg_id_exists`, `msg_grid_set_pos`, `msg_use_grid`, `msg_grid_validate`, `verb_msg`, `msg`, `msg_multiline`, `msg_multihl`, `msg_keep`, `msg_strtrunc`, `trunc_string`, `reset_last_sourcing`, `msg_source`, `emsg_multiline`, `emsg`, `emsg_invreg`, `iemsg`, `internal_error`, `msg_trunc`, `msg_may_trunc`, `msg_progress`, `msg_with_id`, `hl_msg_free`, `do_autocmd_progress`, `msg_hist_clear`, `msg_hist_clear_temp`, `validate_messagesopt`, `did_set_messagesopt`, `ex_messages`, `msg_end_prompt`, `wait_return`, `set_keep_msg`, `messaging`, `msgmore`, `msg_ext_set_kind`, `msg_ext_set_append`, `msg_ext_set_trigger`, `msg_ext_no_fast`, `msg_start`, `msg_starthere`, `msg_putchar`, `msg_putchar_hl`, `msg_outnum`, `msg_home_replace`, `msg_outtrans`, `msg_outtrans_one`, `msg_outtrans_len`, `msg_make`, `msg_outtrans_special`, `str2special_save`, `str2special_arena`, `str2special`, `str2specialbuf`, `msg_prt_line`, `msg_puts`, `msg_puts_title`, `msg_outtrans_long`, `msg_puts_hl`, `msg_puts_len`, `msg_line_flush`, `msg_cursor_goto`, `message_filtered`, `msg_scrollsize`, `msg_do_throttle`, `msg_scroll_up`, `msg_scroll_flush`, `msg_reset_scroll`, `msg_ui_refresh`, `msg_ui_flush`, `may_clear_sb_text`, `sb_text_start_cmdline`, `sb_text_restart_cmdline`, `sb_text_end_cmdline`, `clear_sb_text`, `show_sb_text`, `msg_sb_eol`, `msg_use_printf`, `repeat_message`, `msg_clr_eos`, `msg_clr_eos_force`, `msg_clr_cmdline`, `msg_end`, `msg_ext_ui_flush`, `msg_ext_flush_showmode`, `msg_check`, `redirecting`, `verbose_enter`, `verbose_leave`, `verbose_enter_scroll`, `verbose_leave_scroll`, `verbose_stop`, `verbose_open`, `give_warning`, `msg_advance`, `display_confirm_msg`, `msg_delay`, `msg_check_for_delay`: in Rust, all keep their C names and signatures (abi-check ok).

Stay in C (in the frozen prototypes, not ported; see the notes): `smsg`, `smsg_keep`, `semsg`, `semsg_multiline`, `siemsg`, `msg_schedule_semsg`, `msg_schedule_semsg_multiline`, `swmsg`.

Exported data (data abi-check): `msg_hist_last`.

Static functions are folded into Rust helpers with the same behaviour.

## Commits

```
99a8ab2f6c refactor: port message.c to Rust
```

Port commit message:

```
refactor: port message.c to Rust

Everything message.c defined except its C-variadic functions now lives in
rust/mods/message: 97 functions keep their C names and signatures, and the
exported msg_hist_last stays an 8-byte writable data symbol (abi-data.txt,
checked by abi-check). That covers message output and capture (msg,
msg_keep, msg_multiline, msg_multihl, msg_outtrans*, msg_puts*,
msg_putchar*, msg_prt_line), errors (emsg, emsg_multiline, iemsg,
get_emsg_source/lnum), the message history and :messages, 'messagesopt'
validation, :redir and 'verbosefile' output, the msg grid and scrollback
(more prompt, g<), the ext_messages UI events, str2special and friends,
trunc_string (matching the fixed C from #28, including the utf_cp_bounds
back-off), wait_return, give_warning and do_dialog/msg_add_lines.
message.c has no platform-specific code, so it is deleted.

What stays in C and why:
- src/nvim/message_shim.c (a C boundary, listed in OWNERSHIP.tsv): the 8
  exported C-variadics smsg, smsg_keep, semsg, semsg_multiline, siemsg,
  msg_schedule_semsg, msg_schedule_semsg_multiline and swmsg, the static
  semsgv, their static buffers and the two event handlers of the
  msg_schedule_semsg* pair (plan Q1: stable Rust cannot define a C-variadic).
  They format exactly as before and call the Rust functions. The
  msg_schedule_semsg IObuff race is kept as in C (Q14). The shim needs
  emsg_not_now(), which was static; Rust exports it under the same name,
  hidden from cbindgen.
- The globals in message.h stay C-owned (Q12); Rust reads and writes them by
  value and holds no reference across calls that can re-enter.

Shared changes:
- nvim-sys wrapper.h and allowlist.txt gained the message types, constants,
  field offsets, the ui_call_* functions and OptKeyDict_mopt with
  KEYSET_OPTIDX_* (Q5).
- nvim-sys/src/keyset.rs re-implements HAS_KEY for bindgen keysets.
- nvim-sys build.rs exposes ABORT_ON_INTERNAL_ERROR in config.rs, so iemsg
  and siemsg keep both paths.
- cbindgen.toml renames TriStateT back to TriState (str2special*).

Differential run: foundry/diffrun/message/message.vim (163 recorded lines)
covers :echo/:echon/:echomsg/:echoerr with control and multibyte bytes,
errors in and out of :try including sourced scripts past line 10000,
nested functions and Lua errors, :messages with counts and clear, history
limits, 'messagesopt' validation, :redir to a variable, register and file,
'verbosefile', keytrans() and :map listings, :list with every 'listchars'
item and 'vartabstop', and ":make coffee". It is identical to the C
reference at 2fe47abede.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 97 Rust functions match the original C prototypes |
| count-unsafe | 565 `unsafe {}` blocks, 59 `unsafe fn`, all with SAFETY comments |
| Targeted specs | unit message_spec 10, typval 110, decode 6; functional ui/messages 88, messages2 38, cmdline 72, legacy/messages 18, ex_cmds/echo 41, verbose 82, vimscript/execute 17, lua/ui_event 14, source 15, make 1, wildmode 25, api/vim 425, api/keymap 326, ui/highlight 86, ui/statusline 76 and more; oldtests test_messages 31, test_cmdline 184, test_vimscript 134, test_debugger 18, test_listdict 77, test_excmd 43, test_listchars 8, test_mapping 60 |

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
| `message/message.vim` | 163 | same |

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

- Plan Q1: `src/nvim/message_shim.c` (OWNERSHIP `C-boundary`) keeps the 8 exported variadics (`smsg`, `smsg_keep`, `semsg`, `semsg_multiline`, `siemsg`, `msg_schedule_semsg`, `msg_schedule_semsg_multiline`, `swmsg`), the static `semsgv`, their buffers and the two event handlers, copied unchanged. The IObuff race in `msg_schedule_semsg` is kept (Q14).
- Plan Q12: the globals stay C-owned; no Rust reference is held across `msg_puts*`, `ui_flush`, `safe_vgetc`, `os_breakcheck`, autocommands or callbacks. `ui_call_*` stay generated C. `HAS_KEY` is re-implemented in nvim-sys/src/keyset.rs (Q5).
- `verbose_enter` compares `msg_ext_kind` by address against the "verbose" literal it set; Rust uses one static pointer for both, so the comparison still holds.
- `trunc_string` matches the fixed C (#28). It can't be reached headless, so the unit spec covers it rather than the diffrun session.
