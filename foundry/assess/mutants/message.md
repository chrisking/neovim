# Mutation smoke test: `message`

Base `b58be8eb3a`, 60 mutants in tested functions (from shards): **51 killed, 9 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `do_autocmd_progress` | src/nvim/message.c:1216 [delete] `PUT_C(data, "data", DICT_OBJ(msg_data->data));` -> `;  // [mutant: statement deleted]` |
| 2 | survived | `msg_with_id` | src/nvim/message.c:1146 [const] `msg_hist_add(s, -1, 0);` -> `msg_hist_add(s, -2, 0);` |
| 3 | killed-by-functionaltest | `msg_start` | src/nvim/message.c:1754 [logic] `if (need_clr_eos \|\| (p_ch == 0 && redrawing_cmdline)) {` -> `if (need_clr_eos \|\| (p_ch == 0 \|\| redrawing_cmdline)) {` |
| 4 | killed-by-functionaltest | `msg_may_trunc` | src/nvim/message.c:1096 [logic] `&& (force \|\| shortmess(kShmTrunc))` -> `\|\| (force \|\| shortmess(kShmTrunc))` |
| 5 | survived | `msg_hist_free_msg` | src/nvim/message.c:1283 [delete] `hl_msg_free(entry->msg);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `wait_return` | src/nvim/message.c:1544 [eq] `\|\| c == K_IGNORE` -> `\|\| c != K_IGNORE` |
| 7 | killed-by-functionaltest | `msg_puts_printf` | src/nvim/message.c:3047 [logic] `while ((maxlen < 0 \|\| s - str < maxlen) && *s != NUL) {` -> `while ((maxlen < 0 && s - str < maxlen) && *s != NUL) {` |
| 8 | survived | `trunc_string` | src/nvim/message.c:576 [rel] `for (e = 0; len < half && e < buflen; e++) {` -> `for (e = 0; len < half && e <= buflen; e++) {` |
| 9 | killed-by-functionaltest | `msg_strtrunc` | src/nvim/message.c:526 [logic] `&& msg_silent == 0 && !ui_has(kUIMessages))` -> `&& msg_silent == 0 \|\| !ui_has(kUIMessages))` |
| 10 | killed-by-functionaltest | `emsg_multiline` | src/nvim/message.c:849 [delete] `redir_write(p, (ptrdiff_t)p_len + 1);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `wait_return` | src/nvim/message.c:1547 [logic] `\|\| c == K_RIGHTDRAG \|\| c == K_RIGHTRELEASE` -> `\|\| c == K_RIGHTDRAG && c == K_RIGHTRELEASE` |
| 12 | killed-by-unittest | `msg_line_flush` | src/nvim/message.c:2655 [delete] `grid_line_flush_if_valid_row();` -> `;  // [mutant: statement deleted]` |
| 13 | killed-by-functionaltest | `do_more_prompt` | src/nvim/message.c:3267 [logic] `if (cmdline_row >= Rows && !ui_has(kUIMessages)) {` -> `if (cmdline_row >= Rows \|\| !ui_has(kUIMessages)) {` |
| 14 | killed-by-functionaltest | `msg_delay` | src/nvim/message.c:3783 [delete] `os_delay(ms, ignoreinput);` -> `;  // [mutant: statement deleted]` |
| 15 | survived | `trunc_string` | src/nvim/message.c:617 [arith] `buf[e - 1] = NUL;` -> `buf[e + 1] = NUL;` |
| 16 | killed-by-functionaltest | `msg_multihl` | src/nvim/message.c:388 [delete] `msg_clr_eos();` -> `;  // [mutant: statement deleted]` |
| 17 | killed-by-functionaltest | `msg_puts_display` | src/nvim/message.c:2586 [delete] `msg_line_flush();` -> `;  // [mutant: statement deleted]` |
| 18 | survived | `get_emsg_lnum` | src/nvim/message.c:730 [arith] `const size_t buf_len = 20 + strlen(p);` -> `const size_t buf_len = 20 - strlen(p);` |
| 19 | killed-by-functionaltest | `msg_prt_line` | src/nvim/message.c:2306 [eq] `} else if (c == NUL && list && curwin->w_p_lcs_chars.eol != NUL) {` -> `} else if (c != NUL && list && curwin->w_p_lcs_chars.eol != NUL) {` |
| 20 | killed-by-functionaltest | `validate_messagesopt` | src/nvim/message.c:1314 [logic] `if ((!v->hit_enter && !HAS_KEY(v, mopt, wait)) \|\| !HAS_KEY(v, mopt, history)) {` -> `if ((!v->hit_enter && !HAS_KEY(v, mopt, wait)) && !HAS_KEY(v, mopt, history)) {` |
| 21 | killed-by-functionaltest | `msg_puts_len` | src/nvim/message.c:2412 [logic] `if (msg_silent != 0 \|\| *str == NUL) {` -> `if (msg_silent != 0 && *str == NUL) {` |
| 22 | survived | `semsg_multiline` | src/nvim/message.c:953 [ret] `return true;` -> `return false;` |
| 23 | survived | `msg_outtrans_long` | src/nvim/message.c:2388 [delete] `msg_puts_hl("...", HLF_8, false);` -> `;  // [mutant: statement deleted]` |
| 24 | killed-by-functionaltest | `redir_write` | src/nvim/message.c:3577 [delete] `putc(*s, verbose_fd);` -> `;  // [mutant: statement deleted]` |
| 25 | killed-by-functionaltest | `msg_puts_len` | src/nvim/message.c:2412 [eq] `if (msg_silent != 0 \|\| *str == NUL) {` -> `if (msg_silent != 0 \|\| *str != NUL) {` |
| 26 | killed-by-functionaltest | `msg_outtrans_len` | src/nvim/message.c:1889 [rel] `if (msg_silent == 0 && len > 0 && msg_row >= cmdline_row && msg_col == 0) {` -> `if (msg_silent == 0 && len >= 0 && msg_row >= cmdline_row && msg_col == 0) {` |
| 27 | killed-by-functionaltest | `str2special` | src/nvim/message.c:2113 [const] `if ((uint8_t)str[1] == KS_MODIFIER) {` -> `if ((uint8_t)str[2] == KS_MODIFIER) {` |
| 28 | killed-by-functionaltest | `msg_outtrans_len` | src/nvim/message.c:1898 [arith] `int mb_l = utfc_ptr2len_len(str, len + 1);` -> `int mb_l = utfc_ptr2len_len(str, len - 1);` |
| 29 | killed-by-functionaltest | `msg_puts_display` | src/nvim/message.c:2599 [delete] `grid_line_puts(msg_col, ">", 1, HL_ATTR(HLF_AT));` -> `;  // [mutant: statement deleted]` |
| 30 | killed-by-functionaltest | `disp_sb_line` | src/nvim/message.c:3010 [delete] `msg_puts_display(p, -1, mp->sb_hl_id, true);` -> `;  // [mutant: statement deleted]` |
| 31 | killed-by-unittest | `trunc_string` | src/nvim/message.c:608 [arith] `if (i <= e + 3) {` -> `if (i <= e - 3) {` |
| 32 | killed-by-functionaltest | `emsg_multiline` | src/nvim/message.c:827 [eq] `emsg_assert_fails_context = xstrdup(SOURCING_NAME == NULL ? "" : SOURCING_NAME);` -> `emsg_assert_fails_context = xstrdup(SOURCING_NAME != NULL ? "" : SOURCING_NAME);` |
| 33 | killed-by-functionaltest | `msg_scroll_flush` | src/nvim/message.c:2741 [delete] `ui_ext_msg_set_pos(msg_grid_pos, true);` -> `;  // [mutant: statement deleted]` |
| 34 | killed-by-functionaltest | `swmsg` | src/nvim/message.c:3739 [delete] `give_warning(IObuff, hl, true);` -> `;  // [mutant: statement deleted]` |
| 35 | killed-by-unittest | `msg_hist_clear_temp` | src/nvim/message.c:1299 [eq] `while (msg_hist_temp != NULL) {` -> `while (msg_hist_temp == NULL) {` |
| 36 | killed-by-functionaltest | `msg_multihl` | src/nvim/message.c:390 [eq] `if (kind != NULL) {` -> `if (kind == NULL) {` |
| 37 | killed-by-functionaltest | `do_more_prompt` | src/nvim/message.c:3100 [eq] `if (no_need_more \|\| entered \|\| (State == MODE_HITRETURN && typed_char == 0)) {` -> `if (no_need_more \|\| entered \|\| (State == MODE_HITRETURN && typed_char != 0)) {` |
| 38 | killed-by-functionaltest | `disp_sb_line` | src/nvim/message.c:3010 [const] `msg_puts_display(p, -1, mp->sb_hl_id, true);` -> `msg_puts_display(p, -2, mp->sb_hl_id, true);` |
| 39 | killed-by-functionaltest | `msg_keep` | src/nvim/message.c:457 [logic] `if (!emsg_on_display && message_filtered(s)) {` -> `if (!emsg_on_display \|\| message_filtered(s)) {` |
| 40 | killed-by-functionaltest | `msg_strtrunc` | src/nvim/message.c:540 [arith] `room = (Rows - msg_row - 1) * Columns + last_row;` -> `room = (Rows - msg_row + 1) * Columns + last_row;` |
| 41 | killed-by-functionaltest | `msg_prt_line` | src/nvim/message.c:2224 [eq] `\|\| curwin->w_p_lcs_chars.leadtab1 != NUL) {` -> `\|\| curwin->w_p_lcs_chars.leadtab1 == NUL) {` |
| 42 | killed-by-functionaltest | `redirecting` | src/nvim/message.c:3598 [logic] `\|\| redir_reg \|\| redir_vname \|\| capture_ga != NULL;` -> `&& redir_reg \|\| redir_vname \|\| capture_ga != NULL;` |
| 43 | killed-by-functionaltest | `wait_return` | src/nvim/message.c:1576 [eq] `if (c == ':' \|\| c == '?' \|\| c == '/') {` -> `if (c == ':' \|\| c != '?' \|\| c == '/') {` |
| 44 | killed-by-functionaltest | `msg_strtrunc` | src/nvim/message.c:540 [arith] `room = (Rows - msg_row - 1) * Columns + last_row;` -> `room = (Rows + msg_row - 1) * Columns + last_row;` |
| 45 | killed-by-unittest | `trunc_string` | src/nvim/message.c:615 [arith] `len = len - e + 1;` -> `len = len - e - 1;` |
| 46 | killed-by-functionaltest | `redir_write` | src/nvim/message.c:3544 [delete] `write_reg_contents(redir_reg, " ", 1, true);` -> `;  // [mutant: statement deleted]` |
| 47 | killed-by-unittest (timeout) | `msg_puts_display` | src/nvim/message.c:2578 [rel] `if (!((maxlen < 0 \|\| (int)(s - str) < maxlen) && *s != NUL)) {` -> `if (!((maxlen < 0 \|\| (int)(s - str) <= maxlen) && *s != NUL)) {` |
| 48 | killed-by-functionaltest | `msg_puts_display` | src/nvim/message.c:2613 [logic] `if (p_more && !recurse) {` -> `if (p_more \|\| !recurse) {` |
| 49 | killed-by-functionaltest | `msg_outtrans_len` | src/nvim/message.c:1934 [logic] `if ((str > plain_start \|\| plain_start == msgstr) && !got_int) {` -> `if ((str > plain_start && plain_start == msgstr) && !got_int) {` |
| 50 | killed-by-functionaltest | `msg_outtrans_len` | src/nvim/message.c:1896 [rel] `while (--len >= 0 && !got_int) {` -> `while (--len > 0 && !got_int) {` |
| 51 | killed-by-functionaltest | `msg_outtrans_long` | src/nvim/message.c:2390 [arith] `msg_outtrans_len(longstr + len - slen, slen, hl_id, false);` -> `msg_outtrans_len(longstr + len + slen, slen, hl_id, false);` |
| 52 | killed-by-functionaltest | `msg_puts_display` | src/nvim/message.c:2523 [logic] `if (p_more && !recurse) {` -> `if (p_more \|\| !recurse) {` |
| 53 | killed-by-functionaltest | `str2special` | src/nvim/message.c:2118 [eq] `if (c == K_SPECIAL && str[1] != NUL && str[2] != NUL) {` -> `if (c == K_SPECIAL && str[1] != NUL && str[2] == NUL) {` |
| 54 | killed-by-functionaltest | `msg_putchar_hl` | src/nvim/message.c:1813 [arith] `char buf[MB_MAXCHAR + 1];` -> `char buf[MB_MAXCHAR - 1];` |
| 55 | survived | `emsg_multiline` | src/nvim/message.c:867 [eq] `if (SOURCING_NAME != NULL && SOURCING_LNUM != 0) {` -> `if (SOURCING_NAME == NULL && SOURCING_LNUM != 0) {` |
| 56 | killed-by-functionaltest | `wait_return` | src/nvim/message.c:1558 [eq] `\|\| (vim_strchr("\r\n ", c) == NULL && c != Ctrl_C && c != 'q')) {` -> `\|\| (vim_strchr("\r\n ", c) == NULL && c == Ctrl_C && c != 'q')) {` |
| 57 | survived | `msg_make` | src/nvim/message.c:1959 [delete] `msg_putchar(rs[i] - 3);` -> `;  // [mutant: statement deleted]` |
| 58 | killed-by-functionaltest | `msg_grid_validate` | src/nvim/message.c:205 [logic] `if (should_alloc && (msg_grid.rows != Rows \|\| msg_grid.cols != Columns` -> `if (should_alloc \|\| (msg_grid.rows != Rows \|\| msg_grid.cols != Columns` |
| 59 | killed-by-oldtest | `msg_prt_line` | src/nvim/message.c:2327 [rel] `} else if (lead != NULL && s <= lead && curwin->w_p_lcs_chars.lead != NUL) {` -> `} else if (lead != NULL && s < lead && curwin->w_p_lcs_chars.lead != NUL) {` |
| 60 | killed-by-functionaltest | `do_more_prompt` | src/nvim/message.c:3108 [logic] `for (int i = 0; i < Rows - 2 && mp_last != NULL` -> `for (int i = 0; i < Rows - 2 \|\| mp_last != NULL` |
