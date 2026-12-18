# Mutation smoke test: `msgpack_rpc/channel`

Base `843ae1e85a`, 40 mutants in tested functions (from shards): **30 killed, 9 survived**, 1 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `parse_msgpack` | src/nvim/msgpack_rpc/channel.c:304 [delete] `log_request(RECV, channel->id, p->request_id, p->handler.name);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `serialize_response` | src/nvim/msgpack_rpc/channel.c:672 [delete] `log_response(SEND, channel->id, ERROR_SET(err) ? ERR : RES, response_id);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:191 [logic] `&& array.items[1].type == kObjectTypeString) {` -> `\|\| array.items[1].type == kObjectTypeString) {` |
| 4 | killed-by-functionaltest | `parse_msgpack` | src/nvim/msgpack_rpc/channel.c:322 [eq] `if (channel->id == ui_client_channel_id) {  // Server sent invalid (malicious?) data.` -> `if (channel->id != ui_client_channel_id) {  // Server sent invalid (malicious?) data.` |
| 5 | killed-by-functionaltest | `has_undetached_rpc_chan` | src/nvim/msgpack_rpc/channel.c:517 [ret] `return true;` -> `return false;` |
| 6 | killed-by-functionaltest | `serialize_response` | src/nvim/msgpack_rpc/channel.c:643 [delete] `ADD_C(args, CSTR_AS_OBJ(err->msg));` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `handle_request` | src/nvim/msgpack_rpc/channel.c:338 [eq] `if (!channel->trust && p->handler.fn && p->handler.fn != handle_nvim_error_event) {` -> `if (!channel->trust && p->handler.fn && p->handler.fn == handle_nvim_error_event) {` |
| 8 | killed-by-functionaltest (timeout) | `handle_request` | src/nvim/msgpack_rpc/channel.c:368 [delete] `request_event((void **)&evdata);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest (timeout) | `chan_close_on_err` | src/nvim/msgpack_rpc/channel.c:606 [delete] `channel_close(channel->id, kChannelPartRpc, NULL);` -> `;  // [mutant: statement deleted]` |
| 10 | killed-by-functionaltest | `serialize_request` | src/nvim/msgpack_rpc/channel.c:617 [const] `mpack_array(&packer.ptr, request_id ? 4 : 3);` -> `mpack_array(&packer.ptr, request_id ? 5 : 3);` |
| 11 | killed-by-functionaltest | `parse_msgpack` | src/nvim/msgpack_rpc/channel.c:323 [const] `ui_client_set_error_exit(1, "Server sent invalid msgpack-rpc: %s", err);` -> `ui_client_set_error_exit(2, "Server sent invalid msgpack-rpc: %s", err);` |
| 12 | killed-by-functionaltest | `rpc_set_client_info` | src/nvim/msgpack_rpc/channel.c:739 [delete] `channel_event(chan, EVENT_CHANINFO);` -> `;  // [mutant: statement deleted]` |
| 13 | killed-by-functionaltest | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:189 [eq] `&& (array.items[0].data.integer == kErrorTypeException` -> `&& (array.items[0].data.integer != kErrorTypeException` |
| 14 | killed-by-functionaltest | `handle_request` | src/nvim/msgpack_rpc/channel.c:338 [logic] `if (!channel->trust && p->handler.fn && p->handler.fn != handle_nvim_error_event) {` -> `if (!channel->trust \|\| p->handler.fn && p->handler.fn != handle_nvim_error_event) {` |
| 15 | killed-by-functionaltest | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:190 [logic] `\|\| array.items[0].data.integer == kErrorTypeValidation)` -> `&& array.items[0].data.integer == kErrorTypeValidation)` |
| 16 | killed-by-functionaltest (timeout) | `serialize_response` | src/nvim/msgpack_rpc/channel.c:653 [const] `mpack_w(&packer.ptr, 1);` -> `mpack_w(&packer.ptr, 2);` |
| 17 | survived | `chan_close_on_err` | src/nvim/msgpack_rpc/channel.c:594 [delete] `logmsg(loglevel, "RPC: ", NULL, -1, true, "%s", msg);` -> `;  // [mutant: statement deleted]` |
| 18 | survived | `packer_buffer_init_channels` | src/nvim/msgpack_rpc/channel.c:680 [delete] `remote_ui_flush_pending_data(chan->rpc.ui);` -> `;  // [mutant: statement deleted]` |
| 19 | survived | `parse_msgpack` | src/nvim/msgpack_rpc/channel.c:270 [delete] `arena_mem_free(arena_finish(&p->arena));` -> `;  // [mutant: statement deleted]` |
| 20 | killed-by-functionaltest | `rpc_close_event` | src/nvim/msgpack_rpc/channel.c:577 [delete] `os_detach_ui_console(channel->streamtype == kChannelStreamStdio);` -> `;  // [mutant: statement deleted]` |
| 21 | killed-by-functionaltest (timeout) | `serialize_request` | src/nvim/msgpack_rpc/channel.c:617 [delete] `mpack_array(&packer.ptr, request_id ? 4 : 3);` -> `;  // [mutant: statement deleted]` |
| 22 | killed-by-functionaltest (timeout) | `parse_msgpack` | src/nvim/msgpack_rpc/channel.c:273 [logic] `if (frame == NULL && p->request_id < channel->rpc.next_request_id) {` -> `if (frame == NULL \|\| p->request_id < channel->rpc.next_request_id) {` |
| 23 | survived | `handle_request` | src/nvim/msgpack_rpc/channel.c:378 [delete] `DLOG("RPC: scheduled %.*s", (int)p->method_name_len, p->handler.name);` -> `;  // [mutant: statement deleted]` |
| 24 | killed-by-functionaltest | `serialize_response` | src/nvim/msgpack_rpc/channel.c:644 [const] `serialize_request(&channel, 1, 0, "nvim_error_event", args);` -> `serialize_request(&channel, 2, 0, "nvim_error_event", args);` |
| 25 | killed-by-functionaltest | `rpc_close_event` | src/nvim/msgpack_rpc/channel.c:558 [delete] `ui_client_attach_to_restarted_server(false);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest (timeout) | `serialize_request` | src/nvim/msgpack_rpc/channel.c:618 [const] `mpack_w(&packer.ptr, request_id ? 0 : 2);` -> `mpack_w(&packer.ptr, request_id ? 0 : 3);` |
| 27 | killed-by-functionaltest | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:177 [delete] `channel_decref(channel);` -> `;  // [mutant: statement deleted]` |
| 28 | equivalent (identical object) | `rpc_send_event` | src/nvim/msgpack_rpc/channel.c:127 [delete] `log_notify(SEND, channel ? channel->id : 0, name);` -> `;  // [mutant: statement deleted]` |
| 29 | survived | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:189 [logic] `&& (array.items[0].data.integer == kErrorTypeException` -> `\|\| (array.items[0].data.integer == kErrorTypeException` |
| 30 | survived | `serialize_response` | src/nvim/msgpack_rpc/channel.c:639 [delete] `api_clear_error(err);` -> `;  // [mutant: statement deleted]` |
| 31 | survived | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:190 [eq] `\|\| array.items[0].data.integer == kErrorTypeValidation)` -> `\|\| array.items[0].data.integer != kErrorTypeValidation)` |
| 32 | killed-by-functionaltest | `rpc_send_event` | src/nvim/msgpack_rpc/channel.c:124 [ret] `return false;` -> `return true;` |
| 33 | killed-by-functionaltest | `serialize_response` | src/nvim/msgpack_rpc/channel.c:644 [delete] `serialize_request(&channel, 1, 0, "nvim_error_event", args);` -> `;  // [mutant: statement deleted]` |
| 34 | killed-by-functionaltest | `handle_request` | src/nvim/msgpack_rpc/channel.c:347 [delete] `arena_mem_free(arena_finish(&p->arena));` -> `;  // [mutant: statement deleted]` |
| 35 | survived | `chan_close_on_err` | src/nvim/msgpack_rpc/channel.c:594 [const] `logmsg(loglevel, "RPC: ", NULL, -1, true, "%s", msg);` -> `logmsg(loglevel, "RPC: ", NULL, -2, true, "%s", msg);` |
| 36 | killed-by-functionaltest | `rpc_send_event` | src/nvim/msgpack_rpc/channel.c:123 [logic] `if (id && (!(channel = find_rpc_channel(id)))) {` -> `if (id \|\| (!(channel = find_rpc_channel(id)))) {` |
| 37 | killed-by-functionaltest (timeout) | `serialize_request` | src/nvim/msgpack_rpc/channel.c:624 [delete] `mpack_str(cstr_as_string(method), &packer);` -> `;  // [mutant: statement deleted]` |
| 38 | killed-by-functionaltest | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:151 [delete] `api_set_error(err, kErrorTypeException, "Invalid channel: %" PRIu64, id);` -> `;  // [mutant: statement deleted]` |
| 39 | killed-by-functionaltest | `handle_request` | src/nvim/msgpack_rpc/channel.c:334 [eq] `assert(p->type == kMessageTypeRequest \|\| p->type == kMessageTypeNotification);` -> `assert(p->type != kMessageTypeRequest \|\| p->type == kMessageTypeNotification);` |
| 40 | killed-by-functionaltest | `rpc_send_call` | src/nvim/msgpack_rpc/channel.c:188 [eq] `if (array.size == 2 && array.items[0].type == kObjectTypeInteger` -> `if (array.size != 2 && array.items[0].type == kObjectTypeInteger` |
