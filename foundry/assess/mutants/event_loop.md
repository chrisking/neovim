# Mutation smoke test: `event/loop`

Base `843ae1e85a`, seed 1, 11 mutants in tested functions: **9 killed, 2 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `loop_init` | src/nvim/event/loop.c:26 [delete] `uv_mutex_init(&loop->mutex);` -> `;  // [mutant: statement deleted]` |
| 2 | survived | `loop_close` | src/nvim/event/loop.c:175 [rel] `if (elapsed_s >= 2) {` -> `if (elapsed_s > 2) {` |
| 3 | killed-by-unittest (timeout) | `loop_uv_run` | src/nvim/event/loop.c:55 [eq] `} else if (ms == 0) {` -> `} else if (ms != 0) {` |
| 4 | killed-by-functionaltest | `loop_deferred_event` | src/nvim/event/loop.c:121 [delete] `multiqueue_put_event(loop->events, *eventp);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `loop_schedule_fast` | src/nvim/event/loop.c:101 [delete] `uv_mutex_lock(&loop->mutex);` -> `;  // [mutant: statement deleted]` |
| 6 | survived | `loop_uv_run` | src/nvim/event/loop.c:52 [rel] `if (ms > 0) {` -> `if (ms >= 0) {` |
| 7 | killed-by-functionaltest | `loop_poll_events` | src/nvim/event/loop.c:87 [delete] `multiqueue_process_events(loop->fast_events);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `loop_size` | src/nvim/event/loop.c:214 [delete] `uv_mutex_unlock(&loop->mutex);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest | `loop_poll_events` | src/nvim/event/loop.c:81 [eq] `if (loop->recursive && ms == 0) {` -> `if (loop->recursive && ms != 0) {` |
| 10 | killed-by-functionaltest | `loop_close` | src/nvim/event/loop.c:159 [delete] `uv_mutex_destroy(&loop->mutex);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `loop_schedule_fast` | src/nvim/event/loop.c:104 [delete] `uv_mutex_unlock(&loop->mutex);` -> `;  // [mutant: statement deleted]` |
