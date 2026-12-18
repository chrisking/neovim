# Mutation smoke test: `os/input`

Base `843ae1e85a`, 40 mutants in tested functions (from shards): **34 killed, 6 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `handle_mouse_event` | src/nvim/os/input.c:466 [const] `memcpy(buf + 3, buf, 3);` -> `memcpy(buf + 4, buf, 3);` |
| 2 | killed-by-functionaltest (timeout) | `inbuf_poll` | src/nvim/os/input.c:550 [logic] `os_input_ready(events) \|\| got_int \|\| input_unanswerable());` -> `os_input_ready(events) && got_int \|\| input_unanswerable());` |
| 3 | survived | `input_get` | src/nvim/os/input.c:168 [const] `buf[2] = KE_COMPLETE_DELAY;` -> `buf[3] = KE_COMPLETE_DELAY;` |
| 4 | killed-by-functionaltest | `inbuf_poll` | src/nvim/os/input.c:557 [logic] `if (!got_int && input_unanswerable() && !os_input_ready(events)) {` -> `if (!got_int \|\| input_unanswerable() && !os_input_ready(events)) {` |
| 5 | killed-by-functionaltest (timeout) | `os_input_ready` | src/nvim/os/input.c:616 [logic] `\|\| pending_events(events));    // Events must be processed` -> `&& pending_events(events));    // Events must be processed` |
| 6 | killed-by-functionaltest | `handle_mouse_event` | src/nvim/os/input.c:428 [logic] `\|\| (mouse_code >= KE_X1MOUSE && mouse_code <= KE_X2RELEASE)` -> `\|\| (mouse_code >= KE_X1MOUSE \|\| mouse_code <= KE_X2RELEASE)` |
| 7 | killed-by-functionaltest (timeout) | `input_enqueue` | src/nvim/os/input.c:336 [delete] `input_enqueue_raw((char *)&(uint8_t){ KS_SPECIAL }, 1);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `check_multiclick` | src/nvim/os/input.c:362 [eq] `bool no_move = orig_mouse_grid == grid && orig_mouse_col == col && orig_mouse_row == row;` -> `bool no_move = orig_mouse_grid == grid && orig_mouse_col == col && orig_mouse_row != row;` |
| 9 | killed-by-functionaltest | `input_enqueue_mouse` | src/nvim/os/input.c:493 [const] `p += 3;` -> `p += 4;` |
| 10 | killed-by-functionaltest | `input_waiting` | src/nvim/os/input.c:516 [logic] `return state_waiting && polling != kPollNone;` -> `return state_waiting \|\| polling != kPollNone;` |
| 11 | killed-by-functionaltest | `input_enqueue` | src/nvim/os/input.c:313 [delete] `input_enqueue_raw((char *)buf, new_size);` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:161 [const] `ibuf[1] = KS_EXTRA;` -> `ibuf[2] = KS_EXTRA;` |
| 13 | killed-by-functionaltest (timeout) | `input_enqueue` | src/nvim/os/input.c:337 [const] `input_enqueue_raw((char *)&(uint8_t){ KE_FILLER }, 1);` -> `input_enqueue_raw((char *)&(uint8_t){ KE_FILLER }, 2);` |
| 14 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:163 [delete] `input_enqueue_raw((char *)ibuf, 3);` -> `;  // [mutant: statement deleted]` |
| 15 | killed-by-functionaltest | `handle_mouse_event` | src/nvim/os/input.c:440 [logic] `if (col >= 0 && row >= 0) {` -> `if (col >= 0 \|\| row >= 0) {` |
| 16 | survived | `push_event_key` | src/nvim/os/input.c:606 [logic] `} while (key_idx > 0 && buf_idx < maxlen);` -> `} while (key_idx > 0 \|\| buf_idx < maxlen);` |
| 17 | killed-by-functionaltest | `process_ctrl_c` | src/nvim/os/input.c:586 [logic] `&& (uint8_t)input_read_pos[i - 2] == KS_MODIFIER` -> `\|\| (uint8_t)input_read_pos[i - 2] == KS_MODIFIER` |
| 18 | killed-by-functionaltest | `handle_mouse_event` | src/nvim/os/input.c:470 [const] `buf[2] = modifiers;` -> `buf[3] = modifiers;` |
| 19 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:137 [logic] `&& !ins_compl_active()` -> `\|\| !ins_compl_active()` |
| 20 | survived | `handle_mouse_event` | src/nvim/os/input.c:466 [const] `memcpy(buf + 3, buf, 3);` -> `memcpy(buf + 3, buf, 4);` |
| 21 | killed-by-functionaltest (timeout) | `input_enqueue_mouse` | src/nvim/os/input.c:503 [const] `size_t written = 3 + (size_t)(p - buf);` -> `size_t written = 4 + (size_t)(p - buf);` |
| 22 | killed-by-functionaltest | `input_enqueue_raw` | src/nvim/os/input.c:274 [delete] `memcpy(input_write_pos, data, to_write);` -> `;  // [mutant: statement deleted]` |
| 23 | survived | `input_enqueue` | src/nvim/os/input.c:323 [eq] `} while (ptr < end && *ptr != '>');` -> `} while (ptr < end && *ptr == '>');` |
| 24 | killed-by-functionaltest | `inbuf_poll` | src/nvim/os/input.c:550 [logic] `os_input_ready(events) \|\| got_int \|\| input_unanswerable());` -> `os_input_ready(events) \|\| got_int && input_unanswerable());` |
| 25 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:172 [logic] `if (trigger_cursorhold() && !typebuf_changed(tb_change_cnt)) {` -> `if (trigger_cursorhold() \|\| !typebuf_changed(tb_change_cnt)) {` |
| 26 | killed-by-functionaltest | `input_enqueue` | src/nvim/os/input.c:335 [const] `input_enqueue_raw((char *)&(uint8_t){ K_SPECIAL }, 1);` -> `input_enqueue_raw((char *)&(uint8_t){ K_SPECIAL }, 2);` |
| 27 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:157 [eq] `&& (buf == NULL \|\| maxlen >= 3) && !typebuf_changed(tb_change_cnt)) {` -> `&& (buf != NULL \|\| maxlen >= 3) && !typebuf_changed(tb_change_cnt)) {` |
| 28 | survived | `input_get` | src/nvim/os/input.c:120 [delete] `TRY_READ();` -> `;  // [mutant: statement deleted]` |
| 29 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:162 [const] `ibuf[2] = KE_COMPLETE_DELAY;` -> `ibuf[3] = KE_COMPLETE_DELAY;` |
| 30 | killed-by-functionaltest | `inbuf_poll` | src/nvim/os/input.c:543 [eq] `polling = events == main_loop.events ? kPollInput : kPollBlocking;` -> `polling = events != main_loop.events ? kPollInput : kPollBlocking;` |
| 31 | survived | `input_get` | src/nvim/os/input.c:163 [const] `input_enqueue_raw((char *)ibuf, 3);` -> `input_enqueue_raw((char *)ibuf, 4);` |
| 32 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:115 [rel] `assert(to_read <= INT_MAX); \` -> `assert(to_read < INT_MAX); \` |
| 33 | killed-by-functionaltest | `input_waiting` | src/nvim/os/input.c:516 [eq] `return state_waiting && polling != kPollNone;` -> `return state_waiting && polling == kPollNone;` |
| 34 | killed-by-functionaltest | `handle_mouse_event` | src/nvim/os/input.c:469 [const] `buf[1] = KS_MODIFIER;` -> `buf[2] = KS_MODIFIER;` |
| 35 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:109 [logic] `if (maxlen && input_available()) { \` -> `if (maxlen \|\| input_available()) { \` |
| 36 | killed-by-functionaltest | `process_ctrl_c` | src/nvim/os/input.c:586 [eq] `&& (uint8_t)input_read_pos[i - 2] == KS_MODIFIER` -> `&& (uint8_t)input_read_pos[i - 2] != KS_MODIFIER` |
| 37 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:136 [logic] `&& typebuf.tb_len == 0` -> `\|\| typebuf.tb_len == 0` |
| 38 | killed-by-functionaltest | `input_enqueue` | src/nvim/os/input.c:334 [eq] `if ((uint8_t)(*ptr) == K_SPECIAL) {` -> `if ((uint8_t)(*ptr) != K_SPECIAL) {` |
| 39 | killed-by-functionaltest | `input_get` | src/nvim/os/input.c:157 [logic] `&& (buf == NULL \|\| maxlen >= 3) && !typebuf_changed(tb_change_cnt)) {` -> `&& (buf == NULL && maxlen >= 3) && !typebuf_changed(tb_change_cnt)) {` |
| 40 | killed-by-functionaltest | `input_enqueue_mouse` | src/nvim/os/input.c:496 [const] `p[1] = KS_EXTRA;` -> `p[2] = KS_EXTRA;` |
