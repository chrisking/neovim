# Mutation smoke test: `event/time`

Base `843ae1e85a`, seed 1, 8 mutants in tested functions: **6 killed, 2 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `time_watcher_stop` | src/nvim/event/time.c:35 [delete] `uv_timer_stop(&watcher->uv);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `time_watcher_cb` | src/nvim/event/time.c:59 [delete] `CREATE_EVENT(watcher->events, time_event, watcher);` -> `;  // [mutant: statement deleted]` |
| 3 | killed-by-functionaltest | `time_watcher_start` | src/nvim/event/time.c:28 [delete] `uv_update_time(watcher->uv.loop);` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-functionaltest (timeout) | `time_watcher_cb` | src/nvim/event/time.c:55 [logic] `if (watcher->blockable && !multiqueue_empty(watcher->events)) {` -> `if (watcher->blockable \|\| !multiqueue_empty(watcher->events)) {` |
| 5 | survived | `close_cb` | src/nvim/event/time.c:73 [delete] `CREATE_EVENT(watcher->events, close_event, watcher);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-unittest | `time_watcher_init` | src/nvim/event/time.c:16 [delete] `uv_timer_init(&loop->uv, &watcher->uv);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `time_watcher_close` | src/nvim/event/time.c:42 [delete] `uv_close((uv_handle_t *)&watcher->uv, close_cb);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `time_watcher_start` | src/nvim/event/time.c:29 [delete] `uv_timer_start(&watcher->uv, time_watcher_cb, timeout, repeat);` -> `;  // [mutant: statement deleted]` |
