# Mutation smoke test: `event/signal`

Base `843ae1e85a`, seed 1, 5 mutants in tested functions: **5 killed, 0 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `signal_watcher_stop` | src/nvim/event/signal.c:32 [delete] `uv_signal_stop(&watcher->uv);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `signal_watcher_close` | src/nvim/event/signal.c:39 [delete] `uv_close((uv_handle_t *)&watcher->uv, close_cb);` -> `;  // [mutant: statement deleted]` |
| 3 | killed-by-functionaltest | `signal_watcher_cb` | src/nvim/event/signal.c:51 [delete] `CREATE_EVENT(watcher->events, signal_event, watcher);` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-unittest | `signal_watcher_init` | src/nvim/event/signal.c:15 [delete] `uv_signal_init(&loop->uv, &watcher->uv);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `signal_watcher_start` | src/nvim/event/signal.c:26 [delete] `uv_signal_start(&watcher->uv, signal_watcher_cb, signum);` -> `;  // [mutant: statement deleted]` |
