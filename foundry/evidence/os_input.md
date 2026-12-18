# Evidence pack: `os/input` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/input.c`, 622 lines, 13 exported functions, 10 static function definitions.
- C after: **deleted**. `src/nvim/os/input.h` includes the cbindgen header `input.rs.h`.
- Rust: `rust/mods/os_input/src/lib.rs`, 1008 lines.

## Functions

`input_get`, `os_char_avail`, `os_breakcheck`, `line_breakcheck`, `fast_breakcheck`, `os_isatty`, `input_available`, `input_enqueue_raw`, `input_enqueue`, `input_enqueue_mouse`, `input_blocking`, `input_waiting`, `os_input_ready`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
6999aca88d refactor: port os/input.c to Rust
```

Port commit message:

```
refactor: port os/input.c to Rust

input_get, os_char_avail, os_breakcheck, line_breakcheck,
fast_breakcheck, os_isatty, input_available, input_enqueue_raw,
input_enqueue, input_enqueue_mouse, input_blocking, input_waiting and
os_input_ready move to rust/mods/os_input, with the static helpers:
cursorhold_event, inbuf_poll, process_ctrl_c, check_multiclick,
handle_mouse_event and push_event_key.

The input buffer keeps C's size. input_read_pos/input_write_pos become
offsets into it. Statics stay main-thread only, and no reference to them
is held across a call that can process events (input can be queued
re-entrantly from an RPC request). The TRY_READ() macro, which returned
from input_get, becomes try_read() -> Option. sscanf("<%d,%d>%n")
becomes a small scanner with glibc's %d rules (white space, sign, digits)
and a Rust test. C left `advance` unset on a failed match; the port
treats that as no match.

New differential session os_input/keys.vim: nvim_input key forms,
K_SPECIAL escaping, invalid and incomplete <...> forms, mouse positions
with clamping, multiclick counting (up to 4, then reset), drags without
movement, nvim_input_mouse, a full input buffer, CTRL-C as interrupt,
and partly drained input.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 13/13 functions match the original C prototypes |
| count-unsafe | 85 `unsafe {}` blocks, 9 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: ui/input_spec 26, ui/mouse_spec 198, autocmd/cursorhold_spec 4, editor/completion_spec 58, api/vim_spec 425, ui/embed_spec 15, core/main_spec 9, core/startup_spec 86, core/exit_spec 16, ex_cmds/cmd_map_spec 15, editor/mode_insert_spec 32, editor/macro_spec 12, lua/vim_spec 131, terminal/tui_spec 170, terminal/buffer_spec 98, vimscript/input_spec 26, vimscript/timer_spec 19, ui/messages_spec 88; 8 oldtest files (804 tests) |

## Gate

`foundry/bin/gate` on `port/wave2` at `4767ef5a9e` (all 29 wave 2 modules), quiet machine, 2026-12-18 (logs: build/gate-logs/20261218T113948):

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (33 Rust tests, all crates) | PASS |
| abi-check | PASS: 39 modules, 372 functions + data symbol `hash_removed` |
| count-unsafe | PASS: 3024 `unsafe {}` blocks, 472 `unsafe fn` in total, all with SAFETY comments |
| functionaltest | PASS: 10570 pass / 80 skip (the 80 baseline skips); no flake reruns needed |
| unittest | PASS: 840 pass / 1 skip (the baseline skip, typval_spec.lua:2383) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

`git diff origin/rust-port...port/wave2 -- test/` is empty.

## Differential (`foundry/bin/diffrun --ref 18fe74e2cb`, pure C, at the PR head)

| Session | Lines | Result |
|---|---|---|
| `os_input/keys.vim` | 33 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
