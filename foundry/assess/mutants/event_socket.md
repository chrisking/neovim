# Mutation smoke test: `event/socket`

Base `843ae1e85a`, 36 mutants in tested functions (from shards): **28 killed, 8 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:331 [delete] `uv_tcp_nodelay(tcp, true);` -> `;  // [mutant: statement deleted]` |
| 2 | survived | `socket_connect` | src/nvim/event/socket.c:352 [delete] `LOOP_PROCESS_EVENTS_UNTIL(&main_loop, NULL, -1, closed);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `socket_address_tcp_host_end` | src/nvim/event/socket.c:37 [logic] `if (ASCII_ISALPHA((uint8_t)address[0]) && address[1] == ':' && address[2] == '/') {` -> `if (ASCII_ISALPHA((uint8_t)address[0]) && address[1] == ':' \|\| address[2] == '/') {` |
| 4 | killed-by-functionaltest | `socket_watcher_accept` | src/nvim/event/socket.c:252 [delete] `stream_init(NULL, &stream->s, -1, client);` -> `;  // [mutant: statement deleted]` |
| 5 | survived | `socket_address_tcp_host_end` | src/nvim/event/socket.c:37 [const] `if (ASCII_ISALPHA((uint8_t)address[0]) && address[1] == ':' && address[2] == '/') {` -> `if (ASCII_ISALPHA((uint8_t)address[0]) && address[2] == ':' && address[2] == '/') {` |
| 6 | killed-by-functionaltest | `socket_watcher_start` | src/nvim/event/socket.c:176 [eq] `if (result == UV_EACCES \|\| result == UV_EADDRINUSE) {` -> `if (result != UV_EACCES \|\| result == UV_EADDRINUSE) {` |
| 7 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:366 [delete] `uv_freeaddrinfo(addr_req.addrinfo);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:349 [delete] `stream_may_close(&stream->s);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest | `socket_watcher_start` | src/nvim/event/socket.c:176 [eq] `if (result == UV_EACCES \|\| result == UV_EADDRINUSE) {` -> `if (result == UV_EACCES \|\| result != UV_EADDRINUSE) {` |
| 10 | killed-by-functionaltest | `socket_alive` | src/nvim/event/socket.c:119 [ret] `return false;` -> `return true;` |
| 11 | survived | `socket_watcher_start` | src/nvim/event/socket.c:216 [rel] `if (result < 0) {` -> `if (result <= 0) {` |
| 12 | survived | `socket_address_tcp_host_end` | src/nvim/event/socket.c:42 [logic] `return colon != NULL && colon != address ? colon : NULL;` -> `return colon != NULL \|\| colon != address ? colon : NULL;` |
| 13 | killed-by-functionaltest | `socket_watcher_accept` | src/nvim/event/socket.c:236 [eq] `if (watcher->stream->type == UV_TCP) {` -> `if (watcher->stream->type != UV_TCP) {` |
| 14 | survived | `socket_watcher_accept` | src/nvim/event/socket.c:239 [delete] `uv_tcp_nodelay((uv_tcp_t *)client, true);` -> `;  // [mutant: statement deleted]` |
| 15 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:336 [delete] `uv_pipe_init(&loop->uv, pipe, 0);` -> `;  // [mutant: statement deleted]` |
| 16 | killed-by-functionaltest | `socket_watcher_start` | src/nvim/event/socket.c:210 [eq] `if (result == 0) {` -> `if (result != 0) {` |
| 17 | killed-by-functionaltest | `socket_address_tcp_host_end` | src/nvim/event/socket.c:42 [eq] `return colon != NULL && colon != address ? colon : NULL;` -> `return colon == NULL && colon != address ? colon : NULL;` |
| 18 | killed-by-functionaltest | `socket_watcher_init` | src/nvim/event/socket.c:56 [arith] `char *port = host_end + 1;` -> `char *port = host_end - 1;` |
| 19 | killed-by-functionaltest | `socket_watcher_init` | src/nvim/event/socket.c:77 [delete] `ELOG("Host lookup failed: %s", endpoint);` -> `;  // [mutant: statement deleted]` |
| 20 | killed-by-functionaltest | `socket_watcher_init` | src/nvim/event/socket.c:48 [delete] `xstrlcpy(watcher->addr, endpoint, sizeof(watcher->addr));` -> `;  // [mutant: statement deleted]` |
| 21 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:345 [delete] `LOOP_PROCESS_EVENTS_UNTIL(&main_loop, NULL, timeout, status != 1);` -> `;  // [mutant: statement deleted]` |
| 22 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:354 [logic] `if (is_tcp && addrinfo->ai_next) {` -> `if (is_tcp \|\| addrinfo->ai_next) {` |
| 23 | killed-by-functionaltest | `socket_address_tcp_host_end` | src/nvim/event/socket.c:37 [eq] `if (ASCII_ISALPHA((uint8_t)address[0]) && address[1] == ':' && address[2] == '/') {` -> `if (ASCII_ISALPHA((uint8_t)address[0]) && address[1] == ':' && address[2] != '/') {` |
| 24 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:322 [arith] `addr, host_end + 1, &hints);` -> `addr, host_end - 1, &hints);` |
| 25 | killed-by-functionaltest | `socket_watcher_close` | src/nvim/event/socket.c:260 [delete] `uv_close((uv_handle_t *)watcher->stream, close_cb);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest | `socket_watcher_init` | src/nvim/event/socket.c:76 [eq] `if (retval != 0) {` -> `if (retval == 0) {` |
| 27 | killed-by-functionaltest | `socket_connect` | src/nvim/event/socket.c:344 [const] `status = 1;` -> `status = 2;` |
| 28 | survived | `socket_connect` | src/nvim/event/socket.c:352 [const] `LOOP_PROCESS_EVENTS_UNTIL(&main_loop, NULL, -1, closed);` -> `LOOP_PROCESS_EVENTS_UNTIL(&main_loop, NULL, -2, closed);` |
| 29 | killed-by-functionaltest | `socket_watcher_start` | src/nvim/event/socket.c:144 [eq] `if (watcher->stream->type == UV_TCP) {` -> `if (watcher->stream->type != UV_TCP) {` |
| 30 | survived | `socket_watcher_start` | src/nvim/event/socket.c:170 [delete] `uv_freeaddrinfo(watcher->uv.tcp.addrinfo);` -> `;  // [mutant: statement deleted]` |
| 31 | killed-by-functionaltest | `socket_watcher_accept` | src/nvim/event/socket.c:238 [delete] `uv_tcp_init(watcher->uv.tcp.handle.loop, (uv_tcp_t *)client);` -> `;  // [mutant: statement deleted]` |
| 32 | killed-by-functionaltest | `socket_watcher_init` | src/nvim/event/socket.c:60 [logic] `if (!ok \|\| iport < 0 \|\| iport > UINT16_MAX) {` -> `if (!ok \|\| iport < 0 && iport > UINT16_MAX) {` |
| 33 | killed-by-unittest | `socket_watcher_init` | src/nvim/event/socket.c:86 [delete] `uv_pipe_init(&loop->uv, &watcher->uv.pipe.handle, 0);` -> `;  // [mutant: statement deleted]` |
| 34 | killed-by-functionaltest | `socket_watcher_init` | src/nvim/event/socket.c:82 [delete] `uv_tcp_init(&loop->uv, &watcher->uv.tcp.handle);` -> `;  // [mutant: statement deleted]` |
| 35 | killed-by-functionaltest | `socket_watcher_start` | src/nvim/event/socket.c:176 [logic] `if (result == UV_EACCES \|\| result == UV_EADDRINUSE) {` -> `if (result == UV_EACCES && result == UV_EADDRINUSE) {` |
| 36 | killed-by-functionaltest | `socket_address_tcp_host_end` | src/nvim/event/socket.c:37 [const] `if (ASCII_ISALPHA((uint8_t)address[0]) && address[1] == ':' && address[2] == '/') {` -> `if (ASCII_ISALPHA((uint8_t)address[0]) && address[1] == ':' && address[3] == '/') {` |
