# Mutation smoke test: `channel`

Base `67ec3e45f0`, 40 mutants in tested functions (from shards): **35 killed, 5 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `channel_close` | src/nvim/channel.c:117 [logic] `} else if ((part == kChannelPartStdin \|\| part == kChannelPartStdout)` -> `} else if ((part == kChannelPartStdin && part == kChannelPartStdout)` |
| 2 | killed-by-functionaltest | `channel_alloc` | src/nvim/channel.c:218 [eq] `if (type == kChannelStreamStdio) {` -> `if (type != kChannelStreamStdio) {` |
| 3 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:854 [const] `argv[2].vval.v_string = (char *)reader->type;` -> `argv[3].vval.v_string = (char *)reader->type;` |
| 4 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:867 [const] `callback_call(cb, 3, argv, &rettv);` -> `callback_call(cb, 4, argv, &rettv);` |
| 5 | killed-by-functionaltest | `channel_destroy_early` | src/nvim/channel.c:328 [eq] `if ((chan->id != --next_chan_id)) {` -> `if ((chan->id == --next_chan_id)) {` |
| 6 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:852 [delete] `ga_clear(&reader->buffer);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `channel_close` | src/nvim/channel.c:129 [delete] `rstream_may_close(&chan->stream.socket);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `channel_info` | src/nvim/channel.c:1025 [delete] `PUT_C(info, "argv", ARRAY_OBJ(argv));` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:856 [const] `argv[1].v_type = VAR_NUMBER;` -> `argv[2].v_type = VAR_NUMBER;` |
| 10 | killed-by-functionaltest | `channel_info` | src/nvim/channel.c:1019 [eq] `for (n = 0; args[n] != NULL; n++) {}` -> `for (n = 0; args[n] == NULL; n++) {}` |
| 11 | killed-by-functionaltest | `term_read_pause` | src/nvim/channel.c:906 [delete] `rstream_start_inner(&chan->stream.proc.out);` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-functionaltest | `channel_reader_callbacks` | src/nvim/channel.c:771 [eq] `if (tv_dict_find(reader->self, reader->type, -1) == NULL) {` -> `if (tv_dict_find(reader->self, reader->type, -1) != NULL) {` |
| 13 | survived | `channel_from_connection` | src/nvim/channel.c:537 [delete] `ELOG("Failed to accept connection: %s", uv_strerror(result));` -> `;  // [mutant: statement deleted]` |
| 14 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:867 [delete] `callback_call(cb, 3, argv, &rettv);` -> `;  // [mutant: statement deleted]` |
| 15 | killed-by-functionaltest | `channel_info` | src/nvim/channel.c:1004 [delete] `PUT_C(info, "id", INTEGER_OBJ((Integer)chan->id));` -> `;  // [mutant: statement deleted]` |
| 16 | killed-by-functionaltest | `channel_close` | src/nvim/channel.c:143 [logic] `if (proc->type == kProcTypePty && part == kChannelPartAll) {` -> `if (proc->type == kProcTypePty \|\| part == kChannelPartAll) {` |
| 17 | killed-by-functionaltest | `callback_reader_start` | src/nvim/channel.c:296 [delete] `ga_init(&reader->buffer, sizeof(char *), 32);` -> `;  // [mutant: statement deleted]` |
| 18 | killed-by-functionaltest | `channel_close` | src/nvim/channel.c:158 [ret] `return false;` -> `return true;` |
| 19 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:871 [delete] `tv_list_unref(argv[1].vval.v_list);` -> `;  // [mutant: statement deleted]` |
| 20 | killed-by-functionaltest | `channel_close` | src/nvim/channel.c:135 [delete] `stream_may_close(&proc->in);` -> `;  // [mutant: statement deleted]` |
| 21 | killed-by-functionaltest | `on_channel_event` | src/nvim/channel.c:759 [delete] `multiqueue_put(chan->events, on_channel_event, chan);` -> `;  // [mutant: statement deleted]` |
| 22 | killed-by-functionaltest | `channel_from_stdio` | src/nvim/channel.c:595 [delete] `rstream_start(&channel->stream.stdio.in, on_channel_data, channel);` -> `;  // [mutant: statement deleted]` |
| 23 | killed-by-functionaltest | `channel_reader_callbacks` | src/nvim/channel.c:791 [delete] `channel_callback_call(chan, reader);` -> `;  // [mutant: statement deleted]` |
| 24 | survived | `channel_job_start` | src/nvim/channel.c:449 [delete] `channel_destroy_early(chan);` -> `;  // [mutant: statement deleted]` |
| 25 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:871 [const] `tv_list_unref(argv[1].vval.v_list);` -> `tv_list_unref(argv[2].vval.v_list);` |
| 26 | killed-by-functionaltest | `channel_info` | src/nvim/channel.c:1022 [delete] `ADD_C(argv, CSTR_AS_OBJ(args[i]));` -> `;  // [mutant: statement deleted]` |
| 27 | killed-by-functionaltest | `set_info_event` | src/nvim/channel.c:979 [delete] `apply_autocmds(event, NULL, NULL, true, curbuf);` -> `;  // [mutant: statement deleted]` |
| 28 | killed-by-functionaltest | `channel_info` | src/nvim/channel.c:1057 [delete] `PUT_C(info, "buf", BUFFER_OBJ(terminal_buf(chan->term)));` -> `;  // [mutant: statement deleted]` |
| 29 | killed-by-functionaltest (timeout) | `set_info_event` | src/nvim/channel.c:974 [delete] `object_to_vim(DICT_OBJ(info), &retval, NULL);` -> `;  // [mutant: statement deleted]` |
| 30 | killed-by-functionaltest | `channel_callback_call` | src/nvim/channel.c:851 [const] `tv_list_ref(argv[1].vval.v_list);` -> `tv_list_ref(argv[2].vval.v_list);` |
| 31 | killed-by-functionaltest | `channel_close` | src/nvim/channel.c:134 [eq] `if (part == kChannelPartStdin \|\| close_main) {` -> `if (part != kChannelPartStdin \|\| close_main) {` |
| 32 | killed-by-functionaltest | `channel_alloc` | src/nvim/channel.c:232 [delete] `pmap_put(uint64_t)(&channels, chan->id, chan);` -> `;  // [mutant: statement deleted]` |
| 33 | killed-by-functionaltest | `channel_create_event` | src/nvim/channel.c:257 [eq] `assert(tv.v_type == VAR_DICT);` -> `assert(tv.v_type != VAR_DICT);` |
| 34 | killed-by-functionaltest | `channel_info` | src/nvim/channel.c:1052 [delete] `PUT_C(info, "client", DICT_OBJ(chan->rpc.info));` -> `;  // [mutant: statement deleted]` |
| 35 | survived | `channel_job_start` | src/nvim/channel.c:453 [delete] `xfree(cmd);` -> `;  // [mutant: statement deleted]` |
| 36 | survived | `channel_destroy` | src/nvim/channel.c:314 [delete] `multiqueue_free(chan->events);` -> `;  // [mutant: statement deleted]` |
| 37 | killed-by-functionaltest | `channel_decref` | src/nvim/channel.c:277 [logic] `if (chan->refcount == 1 && !chan->did_close_event) {` -> `if (chan->refcount == 1 \|\| !chan->did_close_event) {` |
| 38 | killed-by-functionaltest | `channel_destroy` | src/nvim/channel.c:303 [delete] `rpc_free(chan);` -> `;  // [mutant: statement deleted]` |
| 39 | survived | `channel_job_running` | src/nvim/channel.c:993 [logic] `&& !proc_is_stopped(&chan->stream.proc));` -> `\|\| !proc_is_stopped(&chan->stream.proc));` |
| 40 | killed-by-functionaltest | `channel_destroy` | src/nvim/channel.c:316 [delete] `xfree(chan);` -> `;  // [mutant: statement deleted]` |
