# Mutation smoke test: `os/signal`

Base `843ae1e85a`, seed 1, 13 mutants in tested functions: **8 killed, 5 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `signal_teardown` | src/nvim/os/signal.c:95 [delete] `signal_watcher_close(&spwr, NULL);` -> `;  // [mutant: statement deleted]` |
| 2 | survived | `signal_teardown` | src/nvim/os/signal.c:98 [delete] `signal_watcher_close(&susr1, NULL);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `signal_stop` | src/nvim/os/signal.c:138 [delete] `signal_watcher_stop(&squit);` -> `;  // [mutant: statement deleted]` |
| 4 | survived | `signal_teardown` | src/nvim/os/signal.c:88 [delete] `signal_watcher_close(&spipe, NULL);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `on_signal` | src/nvim/os/signal.c:226 [delete] `assert(signum >= 0);` -> `;  // [mutant: statement deleted]` |
| 6 | survived | `signal_teardown` | src/nvim/os/signal.c:87 [delete] `signal_ignore_deadly();` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `signal_init` | src/nvim/os/signal.c:66 [delete] `signal_start();` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `on_signal` | src/nvim/os/signal.c:226 [rel] `assert(signum >= 0);` -> `assert(signum > 0);` |
| 9 | killed-by-functionaltest | `on_signal` | src/nvim/os/signal.c:266 [delete] `apply_autocmds(EVENT_SIGNAL, "SIGWINCH", curbuf->b_fname, true, curbuf);` -> `;  // [mutant: statement deleted]` |
| 10 | killed-by-unittest | `signal_init` | src/nvim/os/signal.c:53 [delete] `signal_watcher_init(&main_loop, &sint, NULL);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `deadly_signal` | src/nvim/os/signal.c:216 [eq] `if (p_awa && signum != SIGTERM && signum != SIGINT) {` -> `if (p_awa && signum != SIGTERM && signum == SIGINT) {` |
| 12 | killed-by-unittest | `signal_init` | src/nvim/os/signal.c:52 [delete] `signal_watcher_init(&main_loop, &shup, NULL);` -> `;  // [mutant: statement deleted]` |
| 13 | survived | `signal_teardown` | src/nvim/os/signal.c:92 [delete] `signal_watcher_close(&sterm, NULL);` -> `;  // [mutant: statement deleted]` |
