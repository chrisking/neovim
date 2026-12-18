# Evidence pack: `msgpack_rpc/packer` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/msgpack_rpc/packer.c`, 328 lines, 14 exported functions, 2 static function definitions.
- C after: **deleted**. `src/nvim/msgpack_rpc/packer.h` includes the cbindgen header `packer.rs.h`.
- Rust: `rust/mods/msgpack_rpc_packer/src/lib.rs`, 870 lines.

## Functions

`mpack_check_buffer`, `mpack_uint64`, `mpack_integer`, `mpack_float8`, `mpack_str`, `mpack_bin`, `mpack_raw`, `mpack_ext`, `mpack_handle`, `mpack_object`, `mpack_object_array`, `mpack_object_inner`, `packer_string_buffer`, `packer_take_string`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
e439483e7e refactor: port msgpack_rpc/packer.c to Rust
```

Port commit message:

```
refactor: port msgpack_rpc/packer.c to Rust

The fourteen packer functions move to rust/mods/msgpack_rpc_packer with
their C names and signatures, including the by-value PackerBuffer and
String. The encoding is byte-for-byte the C one, size quirks included
(str8/bin8 only below 255 bytes, uint64 from 0x10000000), and keeps the
ext8 length byte from #23. mpack_object_inner keeps its explicit stack.

Writes into a PackerBuffer are bounds-checked: where C would write past
endptr (a caller breaking the MPACK_ITEM_SIZE contract) the Rust code
aborts instead of corrupting memory.

The Rust tests round-trip ext values of every length 0..=300 and random
ones up to 70000, plus str/bin/integer boundaries, through an
independent decoder; with the #23 bug put back, both ext tests fail.
cbindgen maps the crate's NvimString/ObjectTypeT aliases back to String
and ObjectType. packer.c is deleted.

diffrun: foundry/diffrun/msgpack_packer/dump.vim is identical to pure C
(ext8 lengths 0 and 3..255 excluded: the reference predates #23).

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 14/14 functions match the original C prototypes |
| count-unsafe | 93 `unsafe {}` blocks, 21 `unsafe fn`, all with SAFETY comments |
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
| `msgpack_packer/dump.vim` | 67 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
