# Mutation smoke test: `event/wstream`

Base `843ae1e85a`, seed 1, 9 mutants in tested functions: **4 killed, 4 survived**, 1 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest (timeout) | `write_cb` | src/nvim/event/wstream.c:165 [eq] `if (data->stream->closed && data->stream->pending_reqs == 0) {` -> `if (data->stream->closed && data->stream->pending_reqs != 0) {` |
| 2 | killed-by-functionaltest | `write_cb` | src/nvim/event/wstream.c:170 [delete] `xfree(data);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `wstream_write` | src/nvim/event/wstream.c:97 [rel] `return req.result > 0 ? 0 : err != 0 ? err : UV_UNKNOWN;` -> `return req.result >= 0 ? 0 : err != 0 ? err : UV_UNKNOWN;` |
| 4 | survived | `wstream_write` | src/nvim/event/wstream.c:94 [delete] `assert(stream->write_cb == NULL);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `write_cb` | src/nvim/event/wstream.c:157 [delete] `wstream_release_wbuffer(data->buffer);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `wstream_init_fd` | src/nvim/event/wstream.c:27 [delete] `wstream_init(stream, maxmem);` -> `;  // [mutant: statement deleted]` |
| 7 | equivalent (identical object) | `wstream_write` | src/nvim/event/wstream.c:86 [const] `err = uv_fs_write(stream->uv.idle.loop, &req, stream->fd, &uvbuf, 1, -1, NULL);` -> `err = uv_fs_write(stream->uv.idle.loop, &req, stream->fd, &uvbuf, 1, -2, NULL);` |
| 8 | survived | `wstream_release_wbuffer` | src/nvim/event/wstream.c:181 [delete] `xfree(buffer);` -> `;  // [mutant: statement deleted]` |
| 9 | survived | `wstream_write` | src/nvim/event/wstream.c:122 [delete] `wstream_release_wbuffer(buffer);` -> `;  // [mutant: statement deleted]` |
