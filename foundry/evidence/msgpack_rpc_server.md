# Evidence pack: `msgpack_rpc/server` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/msgpack_rpc/server.c`, 287 lines, 7 exported functions, 4 static function definitions.
- C after: **deleted**. `src/nvim/msgpack_rpc/server.h` includes the cbindgen header `server.rs.h`.
- Rust: `rust/mods/msgpack_rpc_server/src/lib.rs`, 473 lines.

## Functions

`server_init`, `server_teardown`, `server_address_new`, `server_owns_pipe_address`, `server_start`, `server_stop`, `server_address_list`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
0ae755059e refactor: port msgpack_rpc/server.c to Rust
4de6d36958 refactor: move four SAFETY comments next to their unsafe blocks
```

Port commit message:

```
refactor: port msgpack_rpc/server.c to Rust

Seven functions in rust/mods/msgpack_rpc_server. The watcher list stays a
C-layout garray_T static (main thread only); the address counter is an
AtomicU32 that wraps like the C uint32_t. The snprintf calls into IObuff
and the fixed address buffer keep C's truncation. Socket and stdpaths
calls go straight to their Rust crates.

New differential session msgpack_server/list.vim: the server list order
after stops, v:servername bumping, duplicates, generated names, and
--listen / $NVIM_LISTEN_ADDRESS / broken $XDG_RUNTIME_DIR at startup.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | 59 `unsafe {}` blocks, 7 `unsafe fn`, all with SAFETY comments |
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
| `msgpack_server/list.vim` | 27 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
