# Mutation smoke test: `keycodes`

Base `b58be8eb3a`, 40 mutants in tested functions (from shards): **34 killed, 6 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `find_special_key` | src/nvim/keycodes.c:501 [const] `l = utfc_ptr2len_len(bp + 1, (int)(end - bp) + 1);` -> `l = utfc_ptr2len_len(bp + 1, (int)(end - bp) + 2);` |
| 2 | killed-by-unittest | `find_special_key` | src/nvim/keycodes.c:564 [arith] `key = utf_ptr2char(last_dash + off);` -> `key = utf_ptr2char(last_dash - off);` |
| 3 | killed-by-functionaltest | `vim_unescape_ks` | src/nvim/keycodes.c:916 [eq] `if (s[0] == K_SPECIAL && s[1] == KS_SPECIAL && s[2] == KE_FILLER) {` -> `if (s[0] == K_SPECIAL && s[1] == KS_SPECIAL && s[2] != KE_FILLER) {` |
| 4 | survived | `replace_termcodes` | src/nvim/keycodes.c:751 [const] `if (do_special && ((flags & REPTERM_DO_LT) \|\| ((end - src) >= 3` -> `if (do_special && ((flags & REPTERM_DO_LT) \|\| ((end - src) >= 4` |
| 5 | killed-by-functionaltest | `find_special_key` | src/nvim/keycodes.c:505 [eq] `if (end - bp > l && !(in_string && bp[1] == '"') && bp[l + 1] == '>') {` -> `if (end - bp > l && !(in_string && bp[1] != '"') && bp[l + 1] == '>') {` |
| 6 | killed-by-functionaltest | `get_special_key_code` | src/nvim/keycodes.c:667 [eq] `if (name[0] == 't' && name[1] == '_' && name[2] != NUL && name[3] != NUL) {` -> `if (name[0] != 't' && name[1] == '_' && name[2] != NUL && name[3] != NUL) {` |
| 7 | killed-by-functionaltest | `get_special_key_code` | src/nvim/keycodes.c:667 [logic] `if (name[0] == 't' && name[1] == '_' && name[2] != NUL && name[3] != NUL) {` -> `if (name[0] == 't' && name[1] == '_' && name[2] != NUL \|\| name[3] != NUL) {` |
| 8 | killed-by-unittest | `find_special_key` | src/nvim/keycodes.c:478 [const] `const char *const end = *srcp + src_len - 1;` -> `const char *const end = *srcp + src_len - 2;` |
| 9 | killed-by-functionaltest | `special_to_buf` | src/nvim/keycodes.c:455 [delete] `assert(after >= dst && (uintmax_t)(after - dst) <= UINT_MAX);` -> `;  // [mutant: statement deleted]` |
| 10 | killed-by-unittest | `find_special_key` | src/nvim/keycodes.c:532 [arith] `for (bp = src + 1; bp < last_dash; bp++) {` -> `for (bp = src - 1; bp < last_dash; bp++) {` |
| 11 | killed-by-functionaltest | `replace_termcodes` | src/nvim/keycodes.c:758 [delete] `emsg(_(e_usingsid));` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-functionaltest | `simplify_key` | src/nvim/keycodes.c:205 [eq] `if (key0 == modifier_keys_table[i + 3]` -> `if (key0 != modifier_keys_table[i + 3]` |
| 13 | killed-by-unittest | `find_special_key` | src/nvim/keycodes.c:528 [const] `const char *end_of_name = bp + 1;` -> `const char *end_of_name = bp + 2;` |
| 14 | killed-by-functionaltest | `replace_termcodes` | src/nvim/keycodes.c:819 [eq] `if (key == Ctrl_V \|\| (do_backslash && key == '\\')) {` -> `if (key == Ctrl_V \|\| (do_backslash && key != '\\')) {` |
| 15 | killed-by-functionaltest | `replace_termcodes` | src/nvim/keycodes.c:819 [logic] `if (key == Ctrl_V \|\| (do_backslash && key == '\\')) {` -> `if (key == Ctrl_V \|\| (do_backslash \|\| key == '\\')) {` |
| 16 | killed-by-functionaltest | `get_mouse_button` | src/nvim/keycodes.c:685 [eq] `if (code == mouse_table[i].pseudo_code) {` -> `if (code != mouse_table[i].pseudo_code) {` |
| 17 | killed-by-functionaltest | `replace_termcodes` | src/nvim/keycodes.c:757 [rel] `if (sid_arg < 0 \|\| (sid_arg == 0 && current_sctx.sc_sid <= 0)) {` -> `if (sid_arg <= 0 \|\| (sid_arg == 0 && current_sctx.sc_sid <= 0)) {` |
| 18 | killed-by-functionaltest | `find_special_key` | src/nvim/keycodes.c:566 [arith] `key = get_special_key_code(last_dash + off);` -> `key = get_special_key_code(last_dash - off);` |
| 19 | killed-by-functionaltest | `add_char2buf` | src/nvim/keycodes.c:864 [const] `char temp[MB_MAXBYTES + 1];` -> `char temp[MB_MAXBYTES + 2];` |
| 20 | killed-by-unittest | `special_to_buf` | src/nvim/keycodes.c:443 [eq] `if (modifiers != 0) {` -> `if (modifiers == 0) {` |
| 21 | survived | `replace_termcodes` | src/nvim/keycodes.c:747 [const] `if (!allocated && dlen + 64 > buf_len) {` -> `if (!allocated && dlen + 65 > buf_len) {` |
| 22 | killed-by-functionaltest | `add_char2buf` | src/nvim/keycodes.c:869 [eq] `if (c == K_SPECIAL) {` -> `if (c != K_SPECIAL) {` |
| 23 | killed-by-functionaltest | `unsimplify_key` | src/nvim/keycodes.c:225 [arith] `if (KEY2TERMCAP0(c) == (int)modifier_keys_table[i + 1]` -> `if (KEY2TERMCAP0(c) == (int)modifier_keys_table[i - 1]` |
| 24 | killed-by-functionaltest | `get_special_key` | src/nvim/keycodes.c:279 [const] `static char string[MAX_KEY_NAME_LEN + 1];` -> `static char string[MAX_KEY_NAME_LEN + 2];` |
| 25 | killed-by-unittest | `find_special_key` | src/nvim/keycodes.c:515 [eq] `} else if (end - bp > 4 && STRNICMP(bp, "char-", 5) == 0) {` -> `} else if (end - bp > 4 && STRNICMP(bp, "char-", 5) != 0) {` |
| 26 | killed-by-functionaltest | `find_special_key` | src/nvim/keycodes.c:548 [eq] `if (l == 0) {` -> `if (l != 0) {` |
| 27 | killed-by-functionaltest | `extract_modifiers` | src/nvim/keycodes.c:627 [logic] `if (simplify && (modifiers & MOD_MASK_CTRL)` -> `if (simplify \|\| (modifiers & MOD_MASK_CTRL)` |
| 28 | killed-by-functionaltest | `get_special_key` | src/nvim/keycodes.c:299 [rel] `if (c > 0` -> `if (c >= 0` |
| 29 | survived | `replace_termcodes` | src/nvim/keycodes.c:801 [eq] `if (p == NULL \|\| *p == NUL \|\| strlen(p) > 8 * 6) {` -> `if (p == NULL \|\| *p != NUL \|\| strlen(p) > 8 * 6) {` |
| 30 | killed-by-unittest | `find_special_key` | src/nvim/keycodes.c:533 [eq] `if (*bp != '-') {` -> `if (*bp == '-') {` |
| 31 | killed-by-functionaltest | `extract_modifiers` | src/nvim/keycodes.c:628 [rel] `&& ((key >= '?' && key <= '_') \|\| ASCII_ISALPHA(key))) {` -> `&& ((key >= '?' && key < '_') \|\| ASCII_ISALPHA(key))) {` |
| 32 | survived | `replace_termcodes` | src/nvim/keycodes.c:751 [rel] `if (do_special && ((flags & REPTERM_DO_LT) \|\| ((end - src) >= 3` -> `if (do_special && ((flags & REPTERM_DO_LT) \|\| ((end - src) > 3` |
| 33 | killed-by-functionaltest | `get_special_key` | src/nvim/keycodes.c:300 [eq] `&& utf_char2len(c) == 1) {` -> `&& utf_char2len(c) != 1) {` |
| 34 | killed-by-functionaltest | `replace_termcodes` | src/nvim/keycodes.c:788 [const] `if (end - src >= 7 && STRNICMP(src, "<Leader>", 8) == 0) {` -> `if (end - src >= 7 && STRNICMP(src, "<Leader>", 9) == 0) {` |
| 35 | killed-by-unittest | `replace_termcodes` | src/nvim/keycodes.c:756 [eq] `if (end - src >= 4 && STRNICMP(src, "<SID>", 5) == 0) {` -> `if (end - src >= 4 && STRNICMP(src, "<SID>", 5) != 0) {` |
| 36 | survived | `find_special_key` | src/nvim/keycodes.c:549 [delete] `emsg(_(e_invarg));` -> `;  // [mutant: statement deleted]` |
| 37 | killed-by-functionaltest | `get_special_key_code` | src/nvim/keycodes.c:668 [const] `return TERMCAP2KEY((uint8_t)name[2], (uint8_t)name[3]);` -> `return TERMCAP2KEY((uint8_t)name[3], (uint8_t)name[3]);` |
| 38 | killed-by-functionaltest | `replace_termcodes` | src/nvim/keycodes.c:791 [logic] `} else if (end - src >= 12 && STRNICMP(src, "<LocalLeader>", 13) == 0) {` -> `} else if (end - src >= 12 \|\| STRNICMP(src, "<LocalLeader>", 13) == 0) {` |
| 39 | killed-by-functionaltest | `replace_termcodes` | src/nvim/keycodes.c:819 [eq] `if (key == Ctrl_V \|\| (do_backslash && key == '\\')) {` -> `if (key != Ctrl_V \|\| (do_backslash && key == '\\')) {` |
| 40 | killed-by-functionaltest | `simplify_key` | src/nvim/keycodes.c:206 [arith] `&& key1 == modifier_keys_table[i + 4]` -> `&& key1 == modifier_keys_table[i - 4]` |
