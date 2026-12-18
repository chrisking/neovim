# Mutation smoke test: `event/proc`

Base `843ae1e85a`, 40 mutants in tested functions (from shards): **26 killed, 13 survived**, 1 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest (timeout) | `flush_stream` | src/nvim/event/proc.c:466 [delete] `decref(proc);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-unittest | `proc_spawn` | src/nvim/event/proc.c:126 [delete] `kv_push(proc->loop->children, proc);` -> `;  // [mutant: statement deleted]` |
| 3 | killed-by-unittest (timeout) | `flush_stream` | src/nvim/event/proc.c:394 [eq] `if (num_bytes == stream->num_bytes) {` -> `if (num_bytes != stream->num_bytes) {` |
| 4 | killed-by-unittest | `proc_spawn` | src/nvim/event/proc.c:61 [delete] `uv_pipe_init(&proc->loop->uv, &proc->err.s.uv.pipe, 0);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `flush_stream` | src/nvim/event/proc.c:380 [logic] `while (!stream->s.closed && stream->num_bytes < max_bytes && !got_int) {` -> `while (!stream->s.closed \|\| stream->num_bytes < max_bytes && !got_int) {` |
| 6 | survived | `proc_spawn` | src/nvim/event/proc.c:103 [const] `stream_init(NULL, &proc->in, -1, (uv_stream_t *)&proc->in.uv.pipe);` -> `stream_init(NULL, &proc->in, -2, (uv_stream_t *)&proc->in.uv.pipe);` |
| 7 | killed-by-unittest | `proc_teardown` | src/nvim/event/proc.c:134 [rel] `for (size_t i = 0; i < kv_size(loop->children); i++) {` -> `for (size_t i = 0; i <= kv_size(loop->children); i++) {` |
| 8 | killed-by-functionaltest (timeout) | `flush_stream` | src/nvim/event/proc.c:438 [delete] `preserve_exit(NULL);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-unittest | `decref` | src/nvim/event/proc.c:308 [eq] `if (current == proc) {` -> `if (current != proc) {` |
| 10 | survived | `flush_stream` | src/nvim/event/proc.c:388 [delete] `loop_poll_events(proc->loop, 0);` -> `;  // [mutant: statement deleted]` |
| 11 | survived | `proc_close` | src/nvim/event/proc.c:324 [logic] `if (proc_is_tearing_down && proc->closed && (proc->detach \|\| proc->type == kProcTypePty)) {` -> `if (proc_is_tearing_down && proc->closed && (proc->detach && proc->type == kProcTypePty)) {` |
| 12 | survived | `flush_stream` | src/nvim/event/proc.c:384 [eq] `if (proc->type == kProcTypePty && !stream->did_eof) {` -> `if (proc->type != kProcTypePty && !stream->did_eof) {` |
| 13 | killed-by-functionaltest | `proc_wait` | src/nvim/event/proc.c:190 [const] `if (ms == -1) {` -> `if (ms == -2) {` |
| 14 | survived | `proc_stop` | src/nvim/event/proc.c:221 [rel] `bool exited = (proc->status >= 0);` -> `bool exited = (proc->status > 0);` |
| 15 | survived | `proc_spawn` | src/nvim/event/proc.c:110 [const] `stream_init(NULL, &proc->out.s, -1, (uv_stream_t *)&proc->out.s.uv.pipe);` -> `stream_init(NULL, &proc->out.s, -2, (uv_stream_t *)&proc->out.s.uv.pipe);` |
| 16 | killed-by-functionaltest | `proc_teardown` | src/nvim/event/proc.c:136 [logic] `if (proc->detach \|\| proc->type == kProcTypePty) {` -> `if (proc->detach && proc->type == kProcTypePty) {` |
| 17 | killed-by-functionaltest (timeout) | `proc_close` | src/nvim/event/proc.c:324 [logic] `if (proc_is_tearing_down && proc->closed && (proc->detach \|\| proc->type == kProcTypePty)) {` -> `if (proc_is_tearing_down && proc->closed \|\| (proc->detach \|\| proc->type == kProcTypePty)) {` |
| 18 | equivalent (identical object) | `proc_spawn` | src/nvim/event/proc.c:68 [delete] `__gcov_flush();` -> `;  // [mutant: statement deleted]` |
| 19 | killed-by-functionaltest | `proc_wait` | src/nvim/event/proc.c:170 [delete] `LOOP_PROCESS_EVENTS(proc->loop, proc->events, 0);` -> `;  // [mutant: statement deleted]` |
| 20 | survived | `proc_spawn` | src/nvim/event/proc.c:95 [delete] `proc_close(proc);` -> `;  // [mutant: statement deleted]` |
| 21 | killed-by-unittest | `proc_wait` | src/nvim/event/proc.c:209 [delete] `multiqueue_process_events(proc->events);` -> `;  // [mutant: statement deleted]` |
| 22 | killed-by-functionaltest | `flush_stream` | src/nvim/event/proc.c:420 [delete] `uv_timer_stop(&main_loop.exit_delay_timer);` -> `;  // [mutant: statement deleted]` |
| 23 | killed-by-functionaltest | `proc_wait` | src/nvim/event/proc.c:194 [eq] `proc->refcount == 1);` -> `proc->refcount != 1);` |
| 24 | killed-by-functionaltest | `children_kill_cb` | src/nvim/event/proc.c:268 [logic] `if (exited \|\| !proc->stopped_time) {` -> `if (exited && !proc->stopped_time) {` |
| 25 | survived | `proc_spawn` | src/nvim/event/proc.c:93 [delete] `uv_close((uv_handle_t *)&(((LibuvProc *)proc)->uv), NULL);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest (timeout) | `proc_close` | src/nvim/event/proc.c:342 [delete] `pty_proc_close((PtyProc *)proc);` -> `;  // [mutant: statement deleted]` |
| 27 | killed-by-functionaltest (timeout) | `decref` | src/nvim/event/proc.c:315 [const] `sizeof(&kv_A(loop->children, i)) * (kv_size(loop->children) - (i + 1)));` -> `sizeof(&kv_A(loop->children, i)) * (kv_size(loop->children) - (i + 2)));` |
| 28 | killed-by-unittest (timeout) | `proc_close_streams` | src/nvim/event/proc.c:153 [delete] `rstream_may_close(&proc->out);` -> `;  // [mutant: statement deleted]` |
| 29 | survived | `flush_stream` | src/nvim/event/proc.c:411 [delete] `flush_stream(proc, &proc->err);` -> `;  // [mutant: statement deleted]` |
| 30 | killed-by-functionaltest | `proc_spawn` | src/nvim/event/proc.c:92 [eq] `if (proc->type == kProcTypeUv) {` -> `if (proc->type != kProcTypeUv) {` |
| 31 | survived | `proc_stop` | src/nvim/event/proc.c:222 [logic] `if (exited \|\| proc->stopped_time) {` -> `if (exited && proc->stopped_time) {` |
| 32 | killed-by-unittest | `proc_wait` | src/nvim/event/proc.c:184 [eq] `\|\| proc->refcount == 1);  // job exited` -> `\|\| proc->refcount != 1);  // job exited` |
| 33 | killed-by-unittest (timeout) | `proc_wait` | src/nvim/event/proc.c:184 [const] `\|\| proc->refcount == 1);  // job exited` -> `\|\| proc->refcount == 2);  // job exited` |
| 34 | killed-by-functionaltest | `proc_wait` | src/nvim/event/proc.c:189 [delete] `proc_stop(proc);` -> `;  // [mutant: statement deleted]` |
| 35 | survived | `flush_stream` | src/nvim/event/proc.c:373 [eq] `if (err != 0) {` -> `if (err == 0) {` |
| 36 | survived | `proc_spawn` | src/nvim/event/proc.c:83 [delete] `uv_close((uv_handle_t *)&proc->in.uv.pipe, NULL);` -> `;  // [mutant: statement deleted]` |
| 37 | killed-by-functionaltest | `decref` | src/nvim/event/proc.c:313 [rel] `if (i < kv_size(loop->children) - 1) {` -> `if (i <= kv_size(loop->children) - 1) {` |
| 38 | killed-by-unittest (timeout) | `flush_stream` | src/nvim/event/proc.c:460 [delete] `CREATE_EVENT(queue, proc_close_handles, proc);` -> `;  // [mutant: statement deleted]` |
| 39 | killed-by-functionaltest | `children_kill_cb` | src/nvim/event/proc.c:272 [logic] `if ((kProcTypePty != proc->type && !proc->interrupt) \|\| term_sent) {` -> `if ((kProcTypePty != proc->type \|\| !proc->interrupt) \|\| term_sent) {` |
| 40 | survived | `flush_stream` | src/nvim/event/proc.c:410 [delete] `flush_stream(proc, &proc->out);` -> `;  // [mutant: statement deleted]` |
