# Evidence pack: `event/multiqueue` (wave 1)

- Branch `port/multiqueue`, from `origin/rust-port` `afbfe931f4`; merged into `port/wave1` for the combined wave 1 PR (#20). Oracle: wave 1 (#15, approved in #16).
- C before: `src/nvim/event/multiqueue.c`, 291 lines, 12 exported functions,
  6 static functions (_multiqueue_new, multiqueueitem_get_event, multiqueue_remove, multiqueue_push, multiqueue_node_data, multiqueue_oneshot_event).
- C after: **deleted**. `src/nvim/event/multiqueue.h` includes the cbindgen header `multiqueue.rs.h`.
- Rust: `rust/mods/event_multiqueue/src/lib.rs`, 527 lines.

## Functions

`multiqueue_new`, `multiqueue_new_child`, `multiqueue_free`, `multiqueue_get`, `multiqueue_put_event`, `multiqueue_move_events`, `multiqueue_process_events`, `multiqueue_purge_events`, `multiqueue_empty`, `multiqueue_replace_parent`, `multiqueue_size`, `event_create_oneshot`: all keep their C names and signatures (abi-check ok).

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
e206248f9b refactor(event): port event/multiqueue.c to Rust
The twelve exported multiqueue functions move to
rust/mods/event_multiqueue with their C names and signatures.
MultiQueue stays opaque to C. Inside, each queue is still a circular
doubly linked list of items, with a parent's link items pointing at
child queues, so ordering and O(1) removal are unchanged. Queues, items
and one-shot data are xmalloc'd because C holds pointers to them.
Handlers run with no Rust reference into a queue alive, since they may
put events on it. multiqueue.c is deleted.
```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| Rust tests | 0: (none: the logic needs C globals; covered by the specs below) |
| abi-check | PASS: 12/12 functions match the original C prototypes |
| count-unsafe | 92 `unsafe {}` blocks, 19 `unsafe fn`, all with SAFETY comments |
| Targeted specs | unit multiqueue_spec 9 + multiqueue_purge_spec 4, job_spec 68, server_requests 19, channels 18, timer_spec 19, uv_spec 7, tui_spec 170 |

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

| Session | Lines | Result |
|---|---|---|
| `multiqueue/order.vim` | 34 | same |

## Renamed statics

None: no static is exported.

## Notes for review

- Wave 1 plan, tooling item 3 (a shared `nvim-sys::mem` helper) was not built. Each
  module calls `xmalloc`/`xfree` from nvim-sys directly (RULES §3), which already pins
  the allocator. A wrapper would add a layer without adding a check.
