# Mutation smoke test: `event/stream`

Base `843ae1e85a`, seed 1, 8 mutants in tested functions: **3 killed, 4 survived**, 1 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest | `close_cb` | src/nvim/event/stream.c:144 [logic] `if (stream && stream->close_cb) {` -> `if (stream \|\| stream->close_cb) {` |
| 2 | survived | `stream_set_blocking` | src/nvim/event/stream.c:30 [delete] `uv_pipe_open(&stream, fd);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `stream_init` | src/nvim/event/stream.c:42 [logic] `assert(uvstream == NULL ? fd >= 0 && loop != NULL : fd < 0 && loop == NULL);` -> `assert(uvstream == NULL ? fd >= 0 \|\| loop != NULL : fd < 0 && loop == NULL);` |
| 4 | killed-by-functionaltest | `stream_set_blocking` | src/nvim/event/stream.c:29 [delete] `uv_pipe_init(&loop, &stream, 0);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-unittest | `stream_init` | src/nvim/event/stream.c:42 [eq] `assert(uvstream == NULL ? fd >= 0 && loop != NULL : fd < 0 && loop == NULL);` -> `assert(uvstream == NULL ? fd >= 0 && loop != NULL : fd < 0 && loop != NULL);` |
| 6 | survived | `stream_set_blocking` | src/nvim/event/stream.c:34 [delete] `uv_loop_close(&loop);` -> `;  // [mutant: statement deleted]` |
| 7 | equivalent (identical object) | `stream_init` | src/nvim/event/stream.c:56 [eq] `} else if (type == UV_TTY) {` -> `} else if (type != UV_TTY) {` |
| 8 | survived | `stream_close_handle` | src/nvim/event/stream.c:127 [delete] `assert(handle != NULL);` -> `;  // [mutant: statement deleted]` |
