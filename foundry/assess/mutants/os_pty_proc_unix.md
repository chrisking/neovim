# Mutation smoke test: `os/pty_proc_unix`

Base `843ae1e85a`, 40 mutants in tested functions (from shards): **30 killed, 10 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:230 [delete] `close(master);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `pty_proc_resume` | src/nvim/os/pty_proc_unix.c:253 [delete] `killpg(((Proc *)ptyproc)->pid, SIGCONT);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:203 [const] `if (fcntl(master, F_SETFL, master_status_flags \| O_NONBLOCK) == -1) {` -> `if (fcntl(master, F_SETFL, master_status_flags \| O_NONBLOCK) == -2) {` |
| 4 | killed-by-functionaltest (timeout) | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:182 [delete] `uv_signal_start(&proc->loop->children_watcher, chld_handler, SIGCHLD);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:318 [delete] `ELOG("chdir(%s) failed: %s", proc->cwd, uv_strerror(err));` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:326 [delete] `execvp(prog, proc->argv);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:188 [rel] `if (pid < 0) {` -> `if (pid <= 0) {` |
| 8 | survived | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:200 [delete] `ELOG("Failed to get master descriptor status flags: %s", strerror(errno));` -> `;  // [mutant: statement deleted]` |
| 9 | survived | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:184 [delete] `uv_disable_stdio_inheritance();` -> `;  // [mutant: statement deleted]` |
| 10 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:319 [const] `_exit(122);` -> `_exit(123);` |
| 11 | killed-by-functionaltest | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:198 [const] `if (master_status_flags == -1) {` -> `if (master_status_flags == -2) {` |
| 12 | killed-by-functionaltest (timeout) | `chld_handler` | src/nvim/os/pty_proc_unix.c:432 [logic] `} while (pid < 0 && errno == EINTR);` -> `} while (pid < 0 \|\| errno == EINTR);` |
| 13 | killed-by-functionaltest | `pty_proc_flush_master` | src/nvim/os/pty_proc_unix.c:268 [eq] `} while (n < 0 && errno == EINTR);` -> `} while (n < 0 && errno != EINTR);` |
| 14 | killed-by-functionaltest (timeout) | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:193 [delete] `init_child(ptyproc);  // never returns` -> `;  // [mutant: statement deleted]` |
| 15 | killed-by-functionaltest | `chld_handler` | src/nvim/os/pty_proc_unix.c:450 [const] `proc->status = 128 + WTERMSIG(stat);` -> `proc->status = 129 + WTERMSIG(stat);` |
| 16 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:308 [delete] `signal(SIGHUP, SIG_DFL);` -> `;  // [mutant: statement deleted]` |
| 17 | killed-by-functionaltest | `init_termios` | src/nvim/os/pty_proc_unix.c:345 [delete] `cfsetospeed(termios, 38400);` -> `;  // [mutant: statement deleted]` |
| 18 | survived | `set_duplicating_descriptor` | src/nvim/os/pty_proc_unix.c:417 [delete] `close(fd_dup);` -> `;  // [mutant: statement deleted]` |
| 19 | killed-by-functionaltest | `chld_handler` | src/nvim/os/pty_proc_unix.c:428 [rel] `for (size_t i = 0; i < kv_size(loop->children); i++) {` -> `for (size_t i = 0; i <= kv_size(loop->children); i++) {` |
| 20 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:312 [delete] `signal(SIGALRM, SIG_DFL);` -> `;  // [mutant: statement deleted]` |
| 21 | killed-by-functionaltest | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:221 [logic] `&& (status = set_duplicating_descriptor(master, &proc->out.s.uv.pipe))) {` -> `\|\| (status = set_duplicating_descriptor(master, &proc->out.s.uv.pipe))) {` |
| 22 | killed-by-functionaltest | `pty_proc_resize` | src/nvim/os/pty_proc_unix.c:245 [delete] `ioctl(ptyproc->tty_fd, TIOCSWINSZ, &ptyproc->winsize);` -> `;  // [mutant: statement deleted]` |
| 23 | killed-by-functionaltest | `chld_handler` | src/nvim/os/pty_proc_unix.c:432 [eq] `} while (pid < 0 && errno == EINTR);` -> `} while (pid < 0 && errno != EINTR);` |
| 24 | survived | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:212 [delete] `ELOG("Failed to set CLOEXEC on ptmx file descriptor");` -> `;  // [mutant: statement deleted]` |
| 25 | survived | `pty_proc_init` | src/nvim/os/pty_proc_unix.c:461 [const] `rv.height = 24;` -> `rv.height = 25;` |
| 26 | killed-by-functionaltest | `pty_proc_init` | src/nvim/os/pty_proc_unix.c:460 [const] `rv.width = 80;` -> `rv.width = 81;` |
| 27 | killed-by-functionaltest | `pty_proc_flush_master` | src/nvim/os/pty_proc_unix.c:268 [rel] `} while (n < 0 && errno == EINTR);` -> `} while (n <= 0 && errno == EINTR);` |
| 28 | killed-by-functionaltest | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:190 [delete] `ELOG("forkpty failed: %s", strerror(errno));` -> `;  // [mutant: statement deleted]` |
| 29 | survived | `init_child` | src/nvim/os/pty_proc_unix.c:305 [delete] `setsid();` -> `;  // [mutant: statement deleted]` |
| 30 | survived | `init_child` | src/nvim/os/pty_proc_unix.c:309 [delete] `signal(SIGINT, SIG_DFL);` -> `;  // [mutant: statement deleted]` |
| 31 | killed-by-functionaltest | `pty_proc_close_master` | src/nvim/os/pty_proc_unix.c:285 [rel] `if (ptyproc->tty_fd >= 0) {` -> `if (ptyproc->tty_fd > 0) {` |
| 32 | survived | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:232 [delete] `waitpid(pid, NULL, 0);` -> `;  // [mutant: statement deleted]` |
| 33 | killed-by-functionaltest | `pty_proc_spawn` | src/nvim/os/pty_proc_unix.c:203 [eq] `if (fcntl(master, F_SETFL, master_status_flags \| O_NONBLOCK) == -1) {` -> `if (fcntl(master, F_SETFL, master_status_flags \| O_NONBLOCK) != -1) {` |
| 34 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:324 [delete] `assert(proc->env);` -> `;  // [mutant: statement deleted]` |
| 35 | killed-by-functionaltest | `set_duplicating_descriptor` | src/nvim/os/pty_proc_unix.c:402 [const] `if (os_set_cloexec(fd_dup) == -1) {` -> `if (os_set_cloexec(fd_dup) == -2) {` |
| 36 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:327 [delete] `ELOG("execvp(%s) failed: %s", prog, strerror(errno));` -> `;  // [mutant: statement deleted]` |
| 37 | killed-by-functionaltest | `init_termios` | src/nvim/os/pty_proc_unix.c:387 [const] `termios->c_cc[VMIN] = 1;` -> `termios->c_cc[VMIN] = 2;` |
| 38 | killed-by-functionaltest | `set_duplicating_descriptor` | src/nvim/os/pty_proc_unix.c:398 [delete] `ELOG("Failed to dup descriptor %d: %s", fd, strerror(errno));` -> `;  // [mutant: statement deleted]` |
| 39 | survived | `init_child` | src/nvim/os/pty_proc_unix.c:307 [delete] `signal(SIGCHLD, SIG_DFL);` -> `;  // [mutant: statement deleted]` |
| 40 | killed-by-functionaltest | `init_child` | src/nvim/os/pty_proc_unix.c:317 [eq] `if (proc->cwd && (err = uv_chdir(proc->cwd)) != 0) {` -> `if (proc->cwd && (err = uv_chdir(proc->cwd)) == 0) {` |
