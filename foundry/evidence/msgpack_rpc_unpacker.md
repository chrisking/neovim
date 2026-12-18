# Evidence pack: `msgpack_rpc/unpacker` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/msgpack_rpc/unpacker.c`, 754 lines, 13 exported functions, 3 static function definitions.
- C after: **deleted**. `src/nvim/msgpack_rpc/unpacker.h` includes the cbindgen header `unpacker.rs.h`.
- Rust: `rust/mods/msgpack_rpc_unpacker/src/lib.rs`, 1344 lines.

## Functions

`unpack`, `unpacker_init`, `unpacker_teardown`, `unpacker_parse_header`, `unpacker_advance`, `unpacker_parse_redraw`, `unpack_string`, `unpack_array`, `unpack_integer`, `unpack_uint_or_sint`, `unpack_skip`, `push_additional_data`, `unpack_keydict`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
2d59a7613c refactor: port msgpack_rpc/unpacker.c to Rust
4de6d36958 refactor: move four SAFETY comments next to their unsafe blocks
```

Port commit message:

```
refactor: port msgpack_rpc/unpacker.c to Rust

Thirteen functions in rust/mods/msgpack_rpc_unpacker; libmpack stays C.
The parse callbacks reach the Unpacker only through raw field pointers,
because its parser holds the node stack they are handed. The goto/
fallthrough state machines (header, advance, redraw/grid_line) become
loops over the same state numbers, and the handler identity checks compare
function addresses as C does.

nvim-sys: Arena is now a full type (copied by value here); libmpack's
anonymous status enum gets a named, compiler-checked copy in wrapper.h;
AdditionalData stays opaque (flexible array member) with a size-checked
Rust header struct. cbindgen maps SsizeT back to ssize_t.

New differential session msgpack_unpacker/rpc.vim: raw bytes into a
server socket, including byte-at-a-time delivery, ext handles of every
size, deep nesting, and malformed or truncated messages.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 13/13 functions match the original C prototypes |
| count-unsafe | 178 `unsafe {}` blocks, 19 `unsafe fn`, all with SAFETY comments |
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
| `msgpack_unpacker/rpc.vim` | 21 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
