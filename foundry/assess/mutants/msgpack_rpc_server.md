# Mutation smoke test: `msgpack_rpc/server`

Base `843ae1e85a`, seed 1, 14 mutants in tested functions: **13 killed, 1 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `server_address_new` | src/nvim/msgpack_rpc/server.c:130 [delete] `xfree(dir);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `server_teardown` | src/nvim/msgpack_rpc/server.c:108 [delete] `GA_DEEP_CLEAR(&watchers, SocketWatcher *, close_socket_watcher);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `server_owns_pipe_address` | src/nvim/msgpack_rpc/server.c:146 [delete] `xfree(addr);` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-functionaltest | `server_owns_pipe_address` | src/nvim/msgpack_rpc/server.c:143 [rel] `for (int i = 0; i < watchers.ga_len; i++) {` -> `for (int i = 0; i <= watchers.ga_len; i++) {` |
| 5 | killed-by-functionaltest | `server_init` | src/nvim/msgpack_rpc/server.c:79 [delete] `os_unsetenv(ENV_LISTEN);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest (timeout) | `server_stop` | src/nvim/msgpack_rpc/server.c:246 [const] `((SocketWatcher **)watchers.ga_data)[watchers.ga_len - 1];` -> `((SocketWatcher **)watchers.ga_data)[watchers.ga_len - 2];` |
| 7 | killed-by-functionaltest | `server_init` | src/nvim/msgpack_rpc/server.c:43 [eq] `if (!listen_addr \|\| listen_addr[0] == '\0') {` -> `if (!listen_addr \|\| listen_addr[0] != '\0') {` |
| 8 | killed-by-functionaltest | `set_vservername` | src/nvim/msgpack_rpc/server.c:102 [const] `set_vim_var_string(VV_SEND_SERVER, default_server, -1);` -> `set_vim_var_string(VV_SEND_SERVER, default_server, -2);` |
| 9 | killed-by-functionaltest | `server_start` | src/nvim/msgpack_rpc/server.c:197 [delete] `WLOG("Failed to start server: %s: %s", uv_strerror(result), watcher->addr);` -> `;  // [mutant: statement deleted]` |
| 10 | killed-by-functionaltest (timeout) | `connection_cb` | src/nvim/msgpack_rpc/server.c:281 [delete] `channel_from_connection(watcher);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `server_start` | src/nvim/msgpack_rpc/server.c:207 [eq] `if (strlen(get_vim_var_str(VV_SEND_SERVER)) == 0) {` -> `if (strlen(get_vim_var_str(VV_SEND_SERVER)) != 0) {` |
| 12 | killed-by-functionaltest | `connection_cb` | src/nvim/msgpack_rpc/server.c:277 [delete] `ELOG("Failed to accept connection: %s", uv_strerror(result));` -> `;  // [mutant: statement deleted]` |
| 13 | killed-by-functionaltest | `server_init` | src/nvim/msgpack_rpc/server.c:58 [delete] `ELOG("test log message");` -> `;  // [mutant: statement deleted]` |
| 14 | killed-by-functionaltest | `server_start` | src/nvim/msgpack_rpc/server.c:168 [eq] `if (addr == NULL \|\| addr[0] == NUL) {` -> `if (addr != NULL \|\| addr[0] == NUL) {` |
