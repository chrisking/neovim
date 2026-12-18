# Evidence pack: `channel` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/channel.c`, 1092 lines, 23 exported functions, 19 static function definitions.
- C after: kept, 1099 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C). `src/nvim/channel.h` includes the cbindgen header `channel.rs.h`.
- Rust: `rust/mods/channel/src/lib.rs`, 2025 lines.

## Functions

`channel_teardown`, `channel_free_all_mem`, `channel_close`, `channel_init`, `channel_alloc`, `channel_create_event`, `channel_incref`, `channel_decref`, `callback_reader_free`, `callback_reader_start`, `channel_job_start`, `channel_connect`, `channel_from_connection`, `channel_from_stdio`, `channel_send`, `on_channel_data`, `on_job_stderr`, `channel_reader_callbacks`, `channel_terminal_alloc`, `channel_event`, `channel_job_running`, `channel_info`, `channel_all_info`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
ceceb9716f refactor: port channel.c (Linux code) to Rust
```

Port commit message:

```
refactor: port channel.c (Linux code) to Rust

The 23 exported functions of channel.c move to rust/mods/channel, gated
on target_os = "linux" (plan Q13), with the static helpers: channel
teardown and early destruction, job, socket and stdio channels, the
reader callbacks (streaming, buffered into the callback or into the
options dict, E5210 on a taken key), the process exit and suspend
callbacks, terminal glue (term_write, term_resize, term_close and the
delayed free), ChanOpen/ChanInfo events, and channel_info /
channel_all_info. channel.c keeps its MSWIN code: the statics did_stdio
and next_chan_id and the rest of the file sit behind #ifndef __linux__.
On Linux the two statics are Rust statics, used on the main thread only
(plan Q6).

Channel, Proc, Stream and CallbackReader stay C structs reached through
bindgen. list_T, dict_T and Terminal are opaque; tv_list_ref goes through
a new nvim_list_offsets enum in wrapper.h (lv_refcount), and buf_T's
b_p_channel through nvim_field_offsets. Small header inlines and macros
(find_channel, map_foreach_value, proc_is_stopped, callback_reader_set,
channel_instream, the API object constructors and PUT_C/ADD_C) become
local Rust helpers with the same behavior. log_new_channel, a DEBUG-level
log, runs only in Debug builds, as NVIM_LOG_DEBUG does in C. Enum types
in signatures go through aliases that cbindgen.toml renames back
(ChannelPart, ChannelStreamType, ChannelStdinMode, event_T).

New differential session channel/chan.vim: streaming and buffered job
output (NUL bytes, stderr, exit codes), stdout_buffered into self and the
E5210 error, chansend/chanclose on each part with their errors, stdin
null, channel info and the channel list, jobstop/jobwait/jobpid, spawn
and argument errors (not executable, empty argv, pty + detach, bad cwd),
env and clear_env, a pty job with width, :terminal and nvim_open_term
channels, raw and rpc sockets, stdioopen, and the ChanOpen/ChanInfo
event payloads.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 23/23 functions match the original C prototypes |
| count-unsafe | 418 `unsafe {}` blocks, 46 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: core 294, terminal 555, api/vim_spec.lua 425, lua/system_spec.lua 20, vimscript/system_spec.lua 41, core/remote_spec.lua 13, api/server_requests_spec.lua 19, lua/vim_spec.lua 131, ui/embed_spec.lua 15, editor/mode_cmdline_spec.lua 8, plugin/health_spec.lua 45; oldtests test_system 4, test_autocmd 154, test_shell 10, test_filter_cmd 7, test_startup 57, test_functions 113; autocmd dir 232 |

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
| `channel/chan.vim` | 68 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).

## Notes for review

- The statics did_stdio and next_chan_id are Rust statics on Linux (main thread only, Q6); channel.c keeps them for other platforms.
