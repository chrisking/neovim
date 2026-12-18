# Mutation smoke test: `msgpack_rpc/unpacker`

Base `843ae1e85a`, 40 mutants in tested functions (from shards): **30 killed, 6 survived**, 4 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `api_parse_enter` | src/nvim/msgpack_rpc/unpacker.c:81 [delete] `abort();` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-unittest | `unpacker_parse_header` | src/nvim/msgpack_rpc/unpacker.c:240 [eq] `if (tok.type != MPACK_TOKEN_UINT) {` -> `if (tok.type == MPACK_TOKEN_UINT) {` |
| 3 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:528 [rel] `if (g->icell == g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 1) {` -> `if (g->icell == g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat >= 1) {` |
| 4 | survived | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:534 [const] `p->state = -1;` -> `p->state = -2;` |
| 5 | killed-by-functionaltest | `unpacker_advance` | src/nvim/msgpack_rpc/unpacker.c:337 [const] `p->state = p->type == kMessageTypeResponse ? 1 : 2;` -> `p->state = p->type == kMessageTypeResponse ? 2 : 2;` |
| 6 | killed-by-unittest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:523 [delete] `NEXT_TYPE(tok, MPACK_TOKEN_UINT);` -> `;  // [mutant: statement deleted]` |
| 7 | equivalent (identical object) | `api_parse_enter` | src/nvim/msgpack_rpc/unpacker.c:90 [const] `? sizeof(KeyValuePair) : 1;` -> `? sizeof(KeyValuePair) : 2;` |
| 8 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:492 [const] `if (cellarrsize < 1 \|\| cellarrsize > 3) {` -> `if (cellarrsize < 1 \|\| cellarrsize > 4) {` |
| 9 | killed-by-unittest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:528 [eq] `if (g->icell == g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 1) {` -> `if (g->icell != g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 1) {` |
| 10 | killed-by-functionaltest | `unpack_keydict` | src/nvim/msgpack_rpc/unpacker.c:670 [ret] `return false;` -> `return true;` |
| 11 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:535 [ret] `return false;` -> `return true;` |
| 12 | killed-by-unittest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:492 [rel] `if (cellarrsize < 1 \|\| cellarrsize > 3) {` -> `if (cellarrsize < 1 \|\| cellarrsize >= 3) {` |
| 13 | killed-by-unittest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:553 [ret] `return true;` -> `return false;` |
| 14 | killed-by-unittest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:528 [arith] `if (g->icell == g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 1) {` -> `if (g->icell == g->ncells + 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 1) {` |
| 15 | survived | `api_parse_enter` | src/nvim/msgpack_rpc/unpacker.c:144 [rel] `if (endlen > MAX_EXT_LEN) {` -> `if (endlen >= MAX_EXT_LEN) {` |
| 16 | killed-by-functionaltest | `unpacker_parse_header` | src/nvim/msgpack_rpc/unpacker.c:290 [delete] `api_set_error(&p->unpack_error, kErrorTypeValidation, "failed to decode msgpack");` -> `;  // [mutant: statement deleted]` |
| 17 | killed-by-functionaltest | `api_parse_enter` | src/nvim/msgpack_rpc/unpacker.c:165 [arith] `res->type = (ObjectType)(ext_type + EXT_OBJECT_TYPE_SHIFT);` -> `res->type = (ObjectType)(ext_type - EXT_OBJECT_TYPE_SHIFT);` |
| 18 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:532 [rel] `for (int r = 0; r < repeat; r++) {` -> `for (int r = 0; r <= repeat; r++) {` |
| 19 | equivalent (identical object) | `api_parse_enter` | src/nvim/msgpack_rpc/unpacker.c:92 [delete] `MPACK_THROW(parser);` -> `;  // [mutant: statement deleted]` |
| 20 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:454 [const] `p->state = 12;` -> `p->state = 13;` |
| 21 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:508 [ret] `return false;` -> `return true;` |
| 22 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:439 [rel] `if (tok.length > 100) {  // Too long for any event name (same limit as method names).` -> `if (tok.length >= 100) {  // Too long for any event name (same limit as method names).` |
| 23 | killed-by-unittest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:497 [delete] `NEXT_TYPE(tok, MPACK_TOKEN_STR);` -> `;  // [mutant: statement deleted]` |
| 24 | survived | `unpacker_advance` | src/nvim/msgpack_rpc/unpacker.c:372 [const] `p->state = -1;` -> `p->state = -2;` |
| 25 | survived | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:528 [const] `if (g->icell == g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 1) {` -> `if (g->icell == g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 2) {` |
| 26 | equivalent (identical object) | `api_parse_enter` | src/nvim/msgpack_rpc/unpacker.c:89 [logic] `size_t item_size = (node->tok.type == MPACK_TOKEN_ARRAY \|\| node->tok.type == MPACK_TOKEN_MAP)` -> `size_t item_size = (node->tok.type == MPACK_TOKEN_ARRAY && node->tok.type == MPACK_TOKEN_MAP)` |
| 27 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:417 [logic] `&& !(typ == MPACK_TOKEN_STR && tok.type == MPACK_TOKEN_BIN) \` -> `&& !(typ == MPACK_TOKEN_STR \|\| tok.type == MPACK_TOKEN_BIN) \` |
| 28 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:507 [const] `p->state = -1;` -> `p->state = -2;` |
| 29 | killed-by-unittest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:528 [eq] `if (g->icell == g->ncells - 1 && cellsize == 1 && cellbuf[0] == ' ' && repeat > 1) {` -> `if (g->icell == g->ncells - 1 && cellsize != 1 && cellbuf[0] == ' ' && repeat > 1) {` |
| 30 | killed-by-unittest | `unpacker_parse_header` | src/nvim/msgpack_rpc/unpacker.c:234 [rel] `if (tok.type != MPACK_TOKEN_ARRAY \|\| tok.length < 3 \|\| tok.length > 4) {` -> `if (tok.type != MPACK_TOKEN_ARRAY \|\| tok.length <= 3 \|\| tok.length > 4) {` |
| 31 | equivalent (identical object) | `api_parse_enter` | src/nvim/msgpack_rpc/unpacker.c:91 [rel] `if (node->tok.length > SIZE_MAX / 2 / item_size) {` -> `if (node->tok.length >= SIZE_MAX / 2 / item_size) {` |
| 32 | killed-by-unittest | `unpacker_parse_header` | src/nvim/msgpack_rpc/unpacker.c:250 [eq] `if (p->type != kMessageTypeNotification) {` -> `if (p->type == kMessageTypeNotification) {` |
| 33 | killed-by-unittest | `unpacker_parse_header` | src/nvim/msgpack_rpc/unpacker.c:260 [eq] `if ((tok.type != MPACK_TOKEN_STR && tok.type != MPACK_TOKEN_BIN)` -> `if ((tok.type == MPACK_TOKEN_STR && tok.type != MPACK_TOKEN_BIN)` |
| 34 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:556 [ret] `return true;` -> `return false;` |
| 35 | killed-by-functionaltest | `unpacker_parse_redraw` | src/nvim/msgpack_rpc/unpacker.c:533 [rel] `if (g->coloff >= (int)grid_line_buf_size) {` -> `if (g->coloff > (int)grid_line_buf_size) {` |
| 36 | killed-by-functionaltest | `unpacker_advance` | src/nvim/msgpack_rpc/unpacker.c:333 [eq] `if (p->type == kMessageTypeNotification && p->handler.fn == handle_ui_client_redraw) {` -> `if (p->type != kMessageTypeNotification && p->handler.fn == handle_ui_client_redraw) {` |
| 37 | killed-by-unittest | `unpacker_parse_header` | src/nvim/msgpack_rpc/unpacker.c:267 [delete] `NEXT(tok);` -> `;  // [mutant: statement deleted]` |
| 38 | survived | `unpacker_parse_header` | src/nvim/msgpack_rpc/unpacker.c:291 [const] `p->state = -1;` -> `p->state = -2;` |
| 39 | killed-by-functionaltest | `push_additional_data` | src/nvim/msgpack_rpc/unpacker.c:641 [delete] `kv_concat_len(*ad, &init, sizeof(init));` -> `;  // [mutant: statement deleted]` |
| 40 | killed-by-functionaltest | `unpacker_advance` | src/nvim/msgpack_rpc/unpacker.c:333 [logic] `if (p->type == kMessageTypeNotification && p->handler.fn == handle_ui_client_redraw) {` -> `if (p->type == kMessageTypeNotification \|\| p->handler.fn == handle_ui_client_redraw) {` |
