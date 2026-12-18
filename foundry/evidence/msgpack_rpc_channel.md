# Evidence pack: `msgpack_rpc/channel` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/msgpack_rpc/channel.c`, 769 lines, 12 exported functions, 20 static function definitions.
- C after: kept, 773 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C). `src/nvim/msgpack_rpc/channel.h` includes the cbindgen header `channel.rs.h`.
- Rust: `rust/mods/msgpack_rpc_channel/src/lib.rs`, 1665 lines.

## Functions

`rpc_init`, `rpc_start`, `rpc_send_event`, `rpc_send_call`, `rpc_write_raw`, `rpc_close`, `rpc_free`, `serialize_response`, `rpc_set_client_info`, `rpc_client_info`, `get_client_info`, `rpc_free_all_mem`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
70b6f6eb44 refactor: port msgpack_rpc/channel.c (Linux code) to Rust
```

Port commit message:

```
refactor: port msgpack_rpc/channel.c (Linux code) to Rust

The 12 functions of msgpack_rpc/channel.c move to
rust/mods/msgpack_rpc_channel, gated on target_os = "linux" (plan Q13),
with the static helpers: request parsing and dispatch (fast, deferred to
ch_before_blocking_events, or queued on the channel and resize_events),
the call stack of a blocking rpc_send_call, internal channels, broadcasts,
chan_close_on_err and the PackerBuffer flush callback. channel.c stays
whole behind #ifndef __linux__ for its MSWIN console handling in
rpc_close_event.

Channel, RpcState and Unpacker stay C structs, reached through bindgen;
partial_T and ufunc_T are made opaque so the Channel layout binds (ufunc_T
ends in a flexible array). find_channel, channel_instream/outstream,
map_foreach_value, kv_push/kv_pop and the packer.h header writers
(mpack_array, mpack_uint, mpack_nil) become Rust helpers with the same
behavior. API handlers are compared by address, as in C. The RPC traffic
log lines (NVIM_LOG_DEBUG) are kept for Debug builds; snprintf's 256-byte
message buffers are kept as 255-byte cuts. MessageType goes through a
MessageTypeT alias that cbindgen.toml renames back.

New differential session msgpack_channel/rpc.vim: rpcrequest/rpcnotify to
an embedded child (values, error strings, [type, message] errors, large
results, nested requests back to the parent, broadcasts), client info for
every client type, and raw msgpack on a socket: response framing including
32-bit ids, method errors, notification errors returned as
nvim_error_event, and the channel closing on non-array arguments and on a
response with an unknown id.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 12/12 functions match the original C prototypes |
| count-unsafe | 323 `unsafe {}` blocks, 33 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: api 1503, core 294, terminal/tui_spec.lua 170, ui/embed_spec.lua 15, ui/screen_basic_spec.lua 62, ui/messages_spec.lua 88, ui/cmdline_spec.lua 72, lua/vim_spec.lua 131, lua/ui_spec.lua 14, editor/mode_normal_spec.lua 5, plugin/health_spec.lua 45, unit/api 23 |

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
| `msgpack_channel/rpc.vim` | 40 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).

## Notes for review

- partial_T and ufunc_T are made opaque in nvim-sys (ufunc_T ends in a flexible array member, which bindgen output cannot compile in edition 2024).
