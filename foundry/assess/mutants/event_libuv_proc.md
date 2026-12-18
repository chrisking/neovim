# Mutation smoke test: `event/libuv_proc`

Base `843ae1e85a`, seed 1, 9 mutants in tested functions: **8 killed, 1 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `exit_cb` | src/nvim/event/libuv_proc.c:186 [arith] `proc->status = term_signal ? 128 + term_signal : (int)status;` -> `proc->status = term_signal ? 128 - term_signal : (int)status;` |
| 2 | killed-by-functionaltest | `libuv_proc_spawn` | src/nvim/event/libuv_proc.c:138 [const] `uvproc->uvstdio[2].flags = UV_INHERIT_FD;` -> `uvproc->uvstdio[3].flags = UV_INHERIT_FD;` |
| 3 | killed-by-unittest | `libuv_proc_stdio` | src/nvim/event/libuv_proc.c:68 [const] `int child_fd = child_readable ? pipe_pair[0] : pipe_pair[1];` -> `int child_fd = child_readable ? pipe_pair[0] : pipe_pair[2];` |
| 4 | killed-by-functionaltest | `libuv_proc_spawn` | src/nvim/event/libuv_proc.c:154 [const] `if (to_close[i] > -1) {` -> `if (to_close[i] > -2) {` |
| 5 | killed-by-unittest | `libuv_proc_spawn` | src/nvim/event/libuv_proc.c:131 [const] `libuv_proc_stdio(uvproc, 1, &proc->out.s.uv.pipe, false, proc->overlapped, true, to_close);` -> `libuv_proc_stdio(uvproc, 2, &proc->out.s.uv.pipe, false, proc->overlapped, true, to_close);` |
| 6 | killed-by-functionaltest (timeout) | `libuv_proc_spawn` | src/nvim/event/libuv_proc.c:153 [rel] `for (int i = 0; i < 3; i++) {` -> `for (int i = 0; i <= 3; i++) {` |
| 7 | killed-by-functionaltest | `libuv_proc_spawn` | src/nvim/event/libuv_proc.c:139 [const] `uvproc->uvstdio[2].data.fd = STDERR_FILENO;` -> `uvproc->uvstdio[3].data.fd = STDERR_FILENO;` |
| 8 | killed-by-functionaltest | `libuv_proc_spawn` | src/nvim/event/libuv_proc.c:122 [const] `int to_close[3] = { -1, -1, -1 };` -> `int to_close[3] = { -1, -2, -1 };` |
| 9 | survived | `close_cb` | src/nvim/event/libuv_proc.c:175 [delete] `os_free_fullenv(uvproc->uvopts.env);` -> `;  // [mutant: statement deleted]` |
