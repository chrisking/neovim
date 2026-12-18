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

`lua/base64` stays C as a **C boundary** (#19, option 1): it is only Lua glue and now
calls the Rust base64. RULES.md §4 records the rule.

**One combined PR (#20, option 1):** branch `port/wave1` merges the nine port branches,
each module still its own commit, with nine evidence packs and one gate on the merged tree.

**Gate passed on `port/wave1` (2026-12-17, 16a48901f2):** functional 10525/80 skip,
unit 828, old 5029/642/0, abi-check 10 modules + `hash_removed`. PR open, waiting for
Chris. Meanwhile the wave 2 mutation pool runs (memory-capped, resumable).

In flight:
- Wave 2 mutation reports (os/fs, os/shell, os/env, channel, msgpack_rpc/channel, ...).
- An ASAN mutation slot for memory-class survivors.

## Open questions for Chris
- None open (#19 and #20 approved 2026-12-17).
