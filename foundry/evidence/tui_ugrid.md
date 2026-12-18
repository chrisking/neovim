# Evidence pack: `tui/ugrid` (wave 1)

- Branch `port/ugrid`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/tui/ugrid.c`, 90 lines, 7 exported functions,
  2 static functions (clear_region, destroy_cells).
- C after: **deleted**. `src/nvim/tui/ugrid.h` includes the cbindgen header `ugrid.rs.h`.
- Rust: `rust/mods/tui_ugrid/src/lib.rs`, 215 lines.

## Functions

`ugrid_init`, `ugrid_free`, `ugrid_resize`, `ugrid_clear`, `ugrid_clear_chunk`, `ugrid_goto`, `ugrid_scroll`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
4bd9e901d3 refactor(tui): port tui/ugrid.c to Rust
The seven ugrid_* functions move to rust/mods/tui_ugrid with their C
names and signatures; UGrid and UCell stay C types. Rows are still
xmalloc/xcalloc'd and freed with xfree. Scrolling keeps the C loop and
its assertion; a scroll by 0 rows (a self-copy in C) now copies nothing.
Empty regions and zero-height grids are handled without building slices
from NULL. ugrid.c is deleted.
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 0: (none: the logic needs C globals; covered by the specs below) |
| abi-check | PASS: 7/7 functions match the original C prototypes |
| count-unsafe | 24 `unsafe {}` blocks, 11 `unsafe fn`, all with SAFETY comments |
| Targeted specs | unit ugrid_spec 8, terminal/tui_spec 170 pass / 2 pending |

## Gate

`foundry/bin/gate` on `port/wave1` at `16a48901f2` (all nine modules merged), quiet machine, 2026-12-17:

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (26 Rust tests, all crates) | PASS |
| abi-check | PASS: 10 modules, 69 functions + data symbol `hash_removed` |
| count-unsafe | PASS: 285 `unsafe {}` blocks, 85 `unsafe fn` in total, all with SAFETY comments |
| functionaltest | PASS: 10525 pass / 80 skip of 10605 (baseline 10598 + 7 wave 1 oracle tests); no flake reruns needed |
| unittest | PASS: 828 pass / 1 skip (the skip is the baseline one) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

`git diff origin/rust-port...port/wave1 -- test/` is empty.

## Differential (`foundry/bin/diffrun --ref 18fe74e2cb`, pure C)

No session: ugrid only runs inside the TUI process, which diffrun does not drive. terminal/tui_spec (170 pass) exercises it end to end.

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
