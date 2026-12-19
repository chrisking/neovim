# Mutation smoke test: `digraph`

Base `b58be8eb3a`, 60 mutants in tested functions (from shards): **47 killed, 13 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `listdigraphs` | src/nvim/digraph.c:1735 [delete] `fast_breakcheck();` -> `;  // [mutant: statement deleted]` |
| 2 | survived | `digraph_header` | src/nvim/digraph.c:1707 [rel] `if (msg_col > 0) {` -> `if (msg_col >= 0) {` |
| 3 | survived | `listdigraphs` | src/nvim/digraph.c:1740 [rel] `if (previous >= 0 && use_headers) {` -> `if (previous > 0 && use_headers) {` |
| 4 | killed-by-functionaltest | `f_digraph_get` | src/nvim/digraph.c:1941 [eq] `if (strlen(digraphs) != 2) {` -> `if (strlen(digraphs) == 2) {` |
| 5 | killed-by-oldtest | `digraph_getlist_appendpair` | src/nvim/digraph.c:1757 [const] `buf[1] = (char)dp->char2;` -> `buf[2] = (char)dp->char2;` |
| 6 | killed-by-functionaltest | `get_digraph_for_char` | src/nvim/digraph.c:1506 [rel] `for (int i = 0; use_defaults ? dp->char1 != NUL : i < user_digraphs.ga_len; i++) {` -> `for (int i = 0; use_defaults ? dp->char1 != NUL : i <= user_digraphs.ga_len; i++) {` |
| 7 | survived | `keymap_init` | src/nvim/digraph.c:2043 [delete] `keymap_unload();` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1594 [eq] `if (((int)dp->char1 == char1) && ((int)dp->char2 == char2)) {` -> `if (((int)dp->char1 != char1) && ((int)dp->char2 == char2)) {` |
| 9 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1590 [eq] `if (retval == 0) {` -> `if (retval != 0) {` |
| 10 | killed-by-functionaltest | `digraph_getlist_appendpair` | src/nvim/digraph.c:1764 [delete] `tv_list_append_string(l2, buf, -1);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `ex_loadkeymap` | src/nvim/digraph.c:2123 [eq] `\|\| (*kp->to == NUL)) {` -> `\|\| (*kp->to != NUL)) {` |
| 12 | survived | `keymap_init` | src/nvim/digraph.c:2065 [delete] `xfree(buf);` -> `;  // [mutant: statement deleted]` |
| 13 | killed-by-functionaltest | `putdigraph` | src/nvim/digraph.c:1679 [eq] `while (*str != NUL) {` -> `while (*str == NUL) {` |
| 14 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1581 [rel] `for (int i = 0; i < user_digraphs.ga_len; i++) {` -> `for (int i = 0; i <= user_digraphs.ga_len; i++) {` |
| 15 | killed-by-oldtest | `listdigraphs` | src/nvim/digraph.c:1744 [delete] `printdigraph(dp, NULL);` -> `;  // [mutant: statement deleted]` |
| 16 | killed-by-functionaltest | `digraph_getlist_common` | src/nvim/digraph.c:1788 [logic] `for (int i = 0; i < user_digraphs.ga_len && !got_int; i++) {` -> `for (int i = 0; i < user_digraphs.ga_len \|\| !got_int; i++) {` |
| 17 | killed-by-oldtest | `digraph_set_common` | src/nvim/digraph.c:1923 [delete] `semsg(_(e_digraph_argument_must_be_one_character_str), digraph);` -> `;  // [mutant: statement deleted]` |
| 18 | killed-by-functionaltest | `listdigraphs` | src/nvim/digraph.c:1739 [rel] `for (int i = 0; i < user_digraphs.ga_len && !got_int; i++) {` -> `for (int i = 0; i <= user_digraphs.ga_len && !got_int; i++) {` |
| 19 | survived | `digraph_getlist_appendpair` | src/nvim/digraph.c:1755 [const] `char buf[30];` -> `char buf[31];` |
| 20 | killed-by-oldtest | `digraph_getlist_common` | src/nvim/digraph.c:1788 [rel] `for (int i = 0; i < user_digraphs.ga_len && !got_int; i++) {` -> `for (int i = 0; i <= user_digraphs.ga_len && !got_int; i++) {` |
| 21 | survived | `keymap_init` | src/nvim/digraph.c:2048 [const] `size_t buflen = strlen(curbuf->b_p_keymap) + strlen(p_enc) + 14;` -> `size_t buflen = strlen(curbuf->b_p_keymap) + strlen(p_enc) + 15;` |
| 22 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1602 [eq] `if (retval == 0) {` -> `if (retval != 0) {` |
| 23 | killed-by-functionaltest | `ex_loadkeymap` | src/nvim/digraph.c:2113 [logic] `if ((*p != '"') && (*p != NUL)) {` -> `if ((*p != '"') \|\| (*p != NUL)) {` |
| 24 | killed-by-functionaltest | `ex_loadkeymap` | src/nvim/digraph.c:2113 [eq] `if ((*p != '"') && (*p != NUL)) {` -> `if ((*p != '"') && (*p == NUL)) {` |
| 25 | survived | `get_digraph` | src/nvim/digraph.c:1547 [delete] `add_to_showcmd(c);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest | `f_digraph_setlist` | src/nvim/digraph.c:2009 [const] `if (l == NULL \|\| tv_list_len(l) != 2) {` -> `if (l == NULL \|\| tv_list_len(l) != 3) {` |
| 27 | killed-by-functionaltest | `ex_loadkeymap` | src/nvim/digraph.c:2098 [const] `ga_init(&curbuf->b_kmap_ga, (int)sizeof(kmap_T), 20);` -> `ga_init(&curbuf->b_kmap_ga, (int)sizeof(kmap_T), 21);` |
| 28 | killed-by-functionaltest | `get_keymap_str` | src/nvim/digraph.c:2221 [rel] `if (plen < 0 \|\| plen > len - 1) {` -> `if (plen < 0 \|\| plen >= len - 1) {` |
| 29 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1594 [eq] `if (((int)dp->char1 == char1) && ((int)dp->char2 == char2)) {` -> `if (((int)dp->char1 == char1) && ((int)dp->char2 != char2)) {` |
| 30 | killed-by-functionaltest | `get_digraph_for_char` | src/nvim/digraph.c:1500 [const] `for (int use_defaults = 0; use_defaults <= 1; use_defaults++) {` -> `for (int use_defaults = 0; use_defaults <= 2; use_defaults++) {` |
| 31 | survived | `keymap_unload` | src/nvim/digraph.c:2162 [const] `char buf[KMAP_MAXLEN + 10];` -> `char buf[KMAP_MAXLEN + 11];` |
| 32 | survived | `listdigraphs` | src/nvim/digraph.c:1745 [delete] `fast_breakcheck();` -> `;  // [mutant: statement deleted]` |
| 33 | killed-by-functionaltest | `get_digraph` | src/nvim/digraph.c:1543 [rel] `if ((char2cells(c) == 1) && c < 128 && (cmdline_star == 0)) {` -> `if ((char2cells(c) == 1) && c <= 128 && (cmdline_star == 0)) {` |
| 34 | killed-by-oldtest | `get_digraph_chars` | src/nvim/digraph.c:1891 [eq] `if (*p != NUL) {` -> `if (*p == NUL) {` |
| 35 | killed-by-functionaltest | `digraph_getlist_common` | src/nvim/digraph.c:1780 [logic] `if (tmp.result != 0 && tmp.result != tmp.char2) {` -> `if (tmp.result != 0 \|\| tmp.result != tmp.char2) {` |
| 36 | killed-by-oldtest | `registerdigraph` | src/nvim/digraph.c:1641 [eq] `if ((int)dp->char1 == char1 && (int)dp->char2 == char2) {` -> `if ((int)dp->char1 == char1 && (int)dp->char2 != char2) {` |
| 37 | killed-by-functionaltest | `get_digraph_for_char` | src/nvim/digraph.c:1510 [const] `r[2] = NUL;` -> `r[3] = NUL;` |
| 38 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1594 [logic] `if (((int)dp->char1 == char1) && ((int)dp->char2 == char2)) {` -> `if (((int)dp->char1 == char1) \|\| ((int)dp->char2 == char2)) {` |
| 39 | killed-by-functionaltest | `check_digraph_chars_valid` | src/nvim/digraph.c:1667 [delete] `emsg(_("E104: Escape not allowed in digraph"));` -> `;  // [mutant: statement deleted]` |
| 40 | killed-by-oldtest | `f_digraph_set` | src/nvim/digraph.c:1977 [const] `if (!digraph_set_common(&argvars[0], &argvars[1])) {` -> `if (!digraph_set_common(&argvars[0], &argvars[2])) {` |
| 41 | killed-by-functionaltest | `keymap_ga_clear` | src/nvim/digraph.c:2154 [delete] `xfree(kp[i].from);` -> `;  // [mutant: statement deleted]` |
| 42 | survived | `printdigraph` | src/nvim/digraph.c:1830 [const] `char buf[30];` -> `char buf[31];` |
| 43 | survived | `get_digraph_chars` | src/nvim/digraph.c:1905 [ret] `return FAIL;` -> `return OK;` |
| 44 | killed-by-functionaltest | `keymap_init` | src/nvim/digraph.c:2055 [eq] `if (source_runtime(buf, 0) == FAIL) {` -> `if (source_runtime(buf, 0) != FAIL) {` |
| 45 | killed-by-functionaltest | `digraph_getlist_common` | src/nvim/digraph.c:1780 [eq] `if (tmp.result != 0 && tmp.result != tmp.char2) {` -> `if (tmp.result != 0 && tmp.result == tmp.char2) {` |
| 46 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1593 [eq] `while (dp->char1 != 0) {` -> `while (dp->char1 == 0) {` |
| 47 | survived | `listdigraphs` | src/nvim/digraph.c:1740 [logic] `if (previous >= 0 && use_headers) {` -> `if (previous >= 0 \|\| use_headers) {` |
| 48 | killed-by-functionaltest | `get_digraph_for_char` | src/nvim/digraph.c:1501 [eq] `if (use_defaults == 0) {` -> `if (use_defaults != 0) {` |
| 49 | killed-by-oldtest | `digraph_getlist_appendpair` | src/nvim/digraph.c:1758 [const] `buf[2] = NUL;` -> `buf[3] = NUL;` |
| 50 | killed-by-functionaltest | `f_digraph_setlist` | src/nvim/digraph.c:2009 [eq] `if (l == NULL \|\| tv_list_len(l) != 2) {` -> `if (l != NULL \|\| tv_list_len(l) != 2) {` |
| 51 | killed-by-oldtest | `f_digraph_setlist` | src/nvim/digraph.c:2009 [eq] `if (l == NULL \|\| tv_list_len(l) != 2) {` -> `if (l == NULL \|\| tv_list_len(l) == 2) {` |
| 52 | killed-by-functionaltest | `get_digraph` | src/nvim/digraph.c:1533 [eq] `if (c == ESC) {  // ESC cancels CTRL-K` -> `if (c != ESC) {  // ESC cancels CTRL-K` |
| 53 | killed-by-functionaltest | `f_digraph_setlist` | src/nvim/digraph.c:1990 [eq] `if (argvars[0].v_type != VAR_LIST) {` -> `if (argvars[0].v_type == VAR_LIST) {` |
| 54 | killed-by-oldtest | `f_digraph_setlist` | src/nvim/digraph.c:2010 [delete] `emsg(_(e_digraph_setlist_argument_must_be_list_of_lists_with_two_items));` -> `;  // [mutant: statement deleted]` |
| 55 | killed-by-functionaltest | `listdigraphs` | src/nvim/digraph.c:1731 [eq] `if (tmp.result != 0 && tmp.result != tmp.char2) {` -> `if (tmp.result != 0 && tmp.result == tmp.char2) {` |
| 56 | killed-by-functionaltest | `getexactdigraph` | src/nvim/digraph.c:1582 [eq] `if (((int)dp->char1 == char1) && ((int)dp->char2 == char2)) {` -> `if (((int)dp->char1 == char1) && ((int)dp->char2 != char2)) {` |
| 57 | killed-by-functionaltest | `ex_loadkeymap` | src/nvim/digraph.c:2107 [eq] `if (line == NULL) {` -> `if (line != NULL) {` |
| 58 | killed-by-functionaltest | `printdigraph` | src/nvim/digraph.c:1838 [eq] `for (int i = 0; header_table[i].dg_header != NULL; i++) {` -> `for (int i = 0; header_table[i].dg_header == NULL; i++) {` |
| 59 | survived | `keymap_unload` | src/nvim/digraph.c:2185 [delete] `status_redraw_curbuf();` -> `;  // [mutant: statement deleted]` |
| 60 | killed-by-functionaltest | `get_digraph_for_char` | src/nvim/digraph.c:1506 [eq] `for (int i = 0; use_defaults ? dp->char1 != NUL : i < user_digraphs.ga_len; i++) {` -> `for (int i = 0; use_defaults ? dp->char1 == NUL : i < user_digraphs.ga_len; i++) {` |
