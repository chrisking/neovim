# Evidence pack: `event/socket` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/event/socket.c`, 368 lines, 7 exported functions, 6 static function definitions.
- C after: **deleted**. `src/nvim/event/socket.h` includes the cbindgen header `socket.rs.h`.
- Rust: `rust/mods/event_socket/src/lib.rs`, 668 lines.

## Functions

`socket_address_tcp_host_end`, `socket_watcher_init`, `socket_alive`, `socket_watcher_start`, `socket_watcher_accept`, `socket_watcher_close`, `socket_connect`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
e7696b8abd refactor: port event/socket.c to Rust
```

Port commit message:

```
refactor: port event/socket.c to Rust

Seven functions in rust/mods/event_socket. The uv_connect_t request, the
connect status and the closed flag stay in socket_connect's frame while
the event loop runs, as in C; callbacks reach them only through the raw
pointers in the request and the stream. The tcp_retry goto becomes a loop
over the getaddrinfo list.

nvim-sys: a wlog! macro (WLOG is always compiled in); libuv's anonymous
pipe-flags enum gets a named copy in wrapper.h; socket and netdb types.

New differential session event_socket/servers.vim: TCP with and without a
port, bad ports and hosts, a missing directory, a pipe already in use, a
stale socket left by SIGKILL, and client connect errors.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | 121 `unsafe {}` blocks, 13 `unsafe fn`, all with SAFETY comments |
| Targeted specs | Run before the commit (see the session log in BUDGET.md); every suite runs in the gate below. |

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
| `event_socket/servers.vim` | 22 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
