# Mutation smoke test: `event/rstream`

Base `843ae1e85a`, seed 1, 12 mutants in tested functions: **8 killed, 4 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `rstream_close_cb` | src/nvim/event/rstream.c:239 [delete] `assert(stream && s == &stream->s);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest (timeout) | `read_cb` | src/nvim/event/rstream.c:115 [eq] `if (cnt == UV_ENOBUFS \|\| cnt == 0) {` -> `if (cnt != UV_ENOBUFS \|\| cnt == 0) {` |
| 3 | survived | `rstream_consume` | src/nvim/event/rstream.c:201 [logic] `if (remaining > 0 && stream->read_pos > stream->buffer) {` -> `if (remaining > 0 \|\| stream->read_pos > stream->buffer) {` |
| 4 | killed-by-functionaltest | `fread_idle_cb` | src/nvim/event/rstream.c:158 [delete] `uv_fs_read(handle->loop, &req, stream->s.fd, &stream->uvbuf, 1, stream->s.fpos, NULL);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-unittest | `rstream_start_inner` | src/nvim/event/rstream.c:47 [delete] `uv_read_start(stream->s.uvstream, alloc_cb, read_cb);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `rstream_consume` | src/nvim/event/rstream.c:202 [delete] `memmove(stream->buffer, stream->read_pos, remaining);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest (timeout) | `read_cb` | src/nvim/event/rstream.c:135 [delete] `invoke_read_cb(stream, false);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest (timeout) | `read_cb` | src/nvim/event/rstream.c:115 [logic] `if (cnt == UV_ENOBUFS \|\| cnt == 0) {` -> `if (cnt == UV_ENOBUFS && cnt == 0) {` |
| 9 | survived | `rstream_consume` | src/nvim/event/rstream.c:201 [rel] `if (remaining > 0 && stream->read_pos > stream->buffer) {` -> `if (remaining >= 0 && stream->read_pos > stream->buffer) {` |
| 10 | survived | `rstream_stop_inner` | src/nvim/event/rstream.c:74 [delete] `uv_read_stop(stream->s.uvstream);` -> `;  // [mutant: statement deleted]` |
| 11 | survived | `read_event` | src/nvim/event/rstream.c:182 [delete] `assert(consumed <= available);` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-unittest (timeout) | `rstream_may_close` | src/nvim/event/rstream.c:247 [delete] `stream_may_close(&stream->s);` -> `;  // [mutant: statement deleted]` |
