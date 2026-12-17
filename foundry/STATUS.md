# Foundry status

_Last updated: 2026-12-17_

## Where we are

**Wave 0 done (2026-12-17):** infra (#8) and the `math` pilot (#9) are merged. math.c is gone.

**Wave 1 (pure leaves): port step.** The oracle (#15) and the tooling (#17) are merged.
Nine of the ten modules are ported, each on its own `port/<module>` branch. Each has
Rust and C clippy clean, abi-check ok, targeted specs green and a diffrun session
identical to the pure-C reference 18fe74e2cb (except ugrid, which is TUI-only):

| module | branch | diffrun |
|--------|--------|---------|
| api/private/validate | port/validate | validate/errors.vim, same |
| base64 | port/base64 | base64/codec.vim, same |
| sha256 | port/sha256 | sha256/digests.vim, same |
| tui/ugrid | port/ugrid | n/a (tui_spec 170 pass) |
| garray | port/garray | garray/grow.vim, same |
| arabic | port/arabic | arabic/shape.vim, same |
| linematch | port/linematch | linematch/random.vim, same |
| event/multiqueue | port/multiqueue | multiqueue/order.vim, same |
| hashtab | port/hashtab | hashtab/order.vim, same |

`lua/base64` is blocked on design issue #19 (Lua errors cannot unwind through Rust
frames).

Next: the wave 2 mutation pool (8 slots) is still running, so the machine isn't quiet.
When it finishes, run foundry/bin/gate on each port branch in the order above, then
open one PR per module with its evidence pack. The port branches touch the same
wiring files (allowlist, wrapper.h, nvim-rs), so each later branch merges rust-port
in after the previous PR is merged.

In flight:
- Wave 2 mutation reports (os/fs, os/shell, os/env, channel, msgpack_rpc/channel, ...).
- An ASAN mutation slot for memory-class survivors.

## Open questions for Chris
- #19: Lua errors vs Rust frames (blocks lua/base64). Recommended: keep the Lua glue in C.
