# Mutation smoke test: `mbyte`

Base `b58be8eb3a`, 60 mutants in tested functions (from shards): **53 killed, 7 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `utf_printable` | src/nvim/mbyte.c:1066 [rel] `if (c < 0x180B \|\| c > 0xFFFF) {` -> `if (c < 0x180B \|\| c >= 0xFFFF) {` |
| 2 | killed-by-unittest | `utf_head_off` | src/nvim/mbyte.c:1718 [logic] `while (start > base && (*start & 0xc0) == 0x80 && (p - start) < 6) {` -> `while (start > base \|\| (*start & 0xc0) == 0x80 && (p - start) < 6) {` |
| 3 | survived | `utf_find_illegal` | src/nvim/mbyte.c:2117 [rel] `if ((uint8_t)(*p) >= 0x80 && (len == 1 \|\| utf_char2len(utf_ptr2char(p)) != len)) {` -> `if ((uint8_t)(*p) > 0x80 && (len == 1 \|\| utf_char2len(utf_ptr2char(p)) != len)) {` |
| 4 | killed-by-functionaltest | `mb_utflen` | src/nvim/mbyte.c:1569 [rel] `int c = (clen > 1) ? utf_ptr2char(s + i) : (uint8_t)s[i];` -> `int c = (clen >= 1) ? utf_ptr2char(s + i) : (uint8_t)s[i];` |
| 5 | survived | `enc_locale` | src/nvim/mbyte.c:2454 [eq] `if (s[i] == '_' \|\| s[i] == '-') {` -> `if (s[i] != '_' \|\| s[i] == '-') {` |
| 6 | survived | `iconv_string` | src/nvim/mbyte.c:2553 [eq] `\|\| ICONV_ERRNO == ICONV_EINVAL \|\| ICONV_ERRNO == EINVAL)) {` -> `\|\| ICONV_ERRNO != ICONV_EINVAL \|\| ICONV_ERRNO == EINVAL)) {` |
| 7 | killed-by-oldtest | `utf_ptr2CharInfo_impl` | src/nvim/mbyte.c:572 [const] `code_point = (code_point << 6) + (cur = p[4]);` -> `code_point = (code_point << 7) + (cur = p[4]);` |
| 8 | killed-by-functionaltest | `convert_setup_ext` | src/nvim/mbyte.c:2669 [logic] `} else if (from_is_utf8 && (to_prop & ENC_LATIN9)) {` -> `} else if (from_is_utf8 \|\| (to_prop & ENC_LATIN9)) {` |
| 9 | killed-by-functionaltest | `bomb_size` | src/nvim/mbyte.c:388 [eq] `\|\| strcmp(curbuf->b_p_fenc, "utf-8") == 0) {` -> `\|\| strcmp(curbuf->b_p_fenc, "utf-8") != 0) {` |
| 10 | killed-by-functionaltest | `iconv_string` | src/nvim/mbyte.c:2561 [const] `if (utf_ptr2cells(from) > 1) {` -> `if (utf_ptr2cells(from) > 2) {` |
| 11 | killed-by-functionaltest | `enc_locale` | src/nvim/mbyte.c:2418 [logic] `if (!(s = setlocale(LC_CTYPE, NULL)) \|\| *s == NUL) {` -> `if (!(s = setlocale(LC_CTYPE, NULL)) && *s == NUL) {` |
| 12 | killed-by-unittest | `string_convert_ext` | src/nvim/mbyte.c:2833 [arith] `i += (size_t)l - 1;` -> `i += (size_t)l + 1;` |
| 13 | killed-by-functionaltest | `always_break_two` | src/nvim/mbyte.c:1694 [logic] `\|\| (bc1 >= UTF8PROC_BOUNDCLASS_CR && bc1 <= UTF8PROC_BOUNDCLASS_CONTROL)` -> `&& (bc1 >= UTF8PROC_BOUNDCLASS_CR && bc1 <= UTF8PROC_BOUNDCLASS_CONTROL)` |
| 14 | killed-by-functionaltest | `utf_char2bytes` | src/nvim/mbyte.c:1020 [const] `buf[0] = (char)(0xfc + ((unsigned)c >> 30));` -> `buf[0] = (char)(0xfc + ((unsigned)c >> 31));` |
| 15 | killed-by-functionaltest | `show_utf8` | src/nvim/mbyte.c:1665 [rel] `if (rlen > IOSIZE - 20) {` -> `if (rlen >= IOSIZE - 20) {` |
| 16 | killed-by-unittest (timeout) | `utfc_ptr2len_len` | src/nvim/mbyte.c:924 [eq] `if (size < 1 \|\| *p == NUL) {` -> `if (size < 1 \|\| *p != NUL) {` |
| 17 | killed-by-functionaltest | `utf_ptr2char` | src/nvim/mbyte.c:692 [const] `LEN_RETURN(5, (v0 << 24) + (v1 << 18) + (v2 << 12) + (v3 << 6) + v4` -> `LEN_RETURN(5, (v0 << 24) + (v1 << 18) + (v2 << 13) + (v3 << 6) + v4` |
| 18 | killed-by-functionaltest | `iconv_string` | src/nvim/mbyte.c:2576 [eq] `if (resultlenp != NULL && result != NULL) {` -> `if (resultlenp == NULL && result != NULL) {` |
| 19 | killed-by-oldtest | `utf_allow_break_before` | src/nvim/mbyte.c:1933 [const] `int last = ARRAY_SIZE(BOL_prohibition_punct) - 1;` -> `int last = ARRAY_SIZE(BOL_prohibition_punct) - 2;` |
| 20 | survived | `enc_canonize` | src/nvim/mbyte.c:2377 [eq] `if (p != r) {` -> `if (p == r) {` |
| 21 | killed-by-functionaltest | `utf_class_tab` | src/nvim/mbyte.c:1236 [const] `int top = ARRAY_SIZE(classes) - 1;` -> `int top = ARRAY_SIZE(classes) - 2;` |
| 22 | killed-by-functionaltest | `f_setcellwidths` | src/nvim/mbyte.c:2907 [delete] `emsg(_(e_listreq));` -> `;  // [mutant: statement deleted]` |
| 23 | survived | `show_utf8` | src/nvim/mbyte.c:1665 [arith] `if (rlen > IOSIZE - 20) {` -> `if (rlen > IOSIZE + 20) {` |
| 24 | killed-by-functionaltest | `utf_fold` | src/nvim/mbyte.c:1309 [eq] `if (a == 0xdf \|\| a == 0x130) {` -> `if (a == 0xdf \|\| a != 0x130) {` |
| 25 | killed-by-unittest | `always_break_two` | src/nvim/mbyte.c:1693 [logic] `&& !indic_context)` -> `\|\| !indic_context)` |
| 26 | killed-by-unittest | `utf_ptr2CharInfo_impl` | src/nvim/mbyte.c:543 [const] `-(0x80U + (0x80U << 6) + (0x80U << 12) + (0xF0U << 18)),` -> `-(0x80U + (0x80U << 6) + (0x80U << 13) + (0xF0U << 18)),` |
| 27 | killed-by-functionaltest | `convert_setup_ext` | src/nvim/mbyte.c:2666 [logic] `} else if (from_is_utf8 && (to_prop & ENC_LATIN1)) {` -> `} else if (from_is_utf8 \|\| (to_prop & ENC_LATIN1)) {` |
| 28 | killed-by-unittest | `convert_setup_ext` | src/nvim/mbyte.c:2634 [logic] `if (vcp->vc_type == CONV_ICONV && vcp->vc_fd != (iconv_t)-1) {` -> `if (vcp->vc_type == CONV_ICONV \|\| vcp->vc_fd != (iconv_t)-1) {` |
| 29 | killed-by-functionaltest | `f_setcellwidths` | src/nvim/mbyte.c:2928 [eq] `if (li_tv->v_type != VAR_LIST \|\| li_tv->vval.v_list == NULL) {` -> `if (li_tv->v_type == VAR_LIST \|\| li_tv->vval.v_list == NULL) {` |
| 30 | killed-by-functionaltest | `mb_check_adjust_col` | src/nvim/mbyte.c:2210 [eq] `if (win->w_cursor.coladd == 1 && p[win->w_cursor.col] != TAB` -> `if (win->w_cursor.coladd != 1 && p[win->w_cursor.col] != TAB` |
| 31 | killed-by-unittest | `utf_head_off` | src/nvim/mbyte.c:1718 [eq] `while (start > base && (*start & 0xc0) == 0x80 && (p - start) < 6) {` -> `while (start > base && (*start & 0xc0) != 0x80 && (p - start) < 6) {` |
| 32 | killed-by-functionaltest | `mb_get_class_tab` | src/nvim/mbyte.c:436 [const] `return 1;` -> `return 2;` |
| 33 | killed-by-functionaltest | `my_iconv_open` | src/nvim/mbyte.c:2479 [const] `return (void *)-1;          // detected a broken iconv() previously` -> `return (void *)-2;          // detected a broken iconv() previously` |
| 34 | killed-by-unittest | `utf_char2cells` | src/nvim/mbyte.c:467 [eq] `if (n != 0) {` -> `if (n == 0) {` |
| 35 | killed-by-unittest | `utf_head_off` | src/nvim/mbyte.c:1774 [eq] `if (start == p_start && last_len > p - start) {` -> `if (start != p_start && last_len > p - start) {` |
| 36 | killed-by-functionaltest | `string_convert_ext` | src/nvim/mbyte.c:2824 [delete] `xfree(retval);` -> `;  // [mutant: statement deleted]` |
| 37 | killed-by-unittest | `utf_char2cells` | src/nvim/mbyte.c:476 [eq] `if (*p_ambw == 'd' && prop->ambiguous_width) {` -> `if (*p_ambw != 'd' && prop->ambiguous_width) {` |
| 38 | killed-by-oldtest | `enc_canonize` | src/nvim/mbyte.c:2360 [const] `p[3] = '-';` -> `p[4] = '-';` |
| 39 | killed-by-functionaltest | `mb_unescape` | src/nvim/mbyte.c:2282 [eq] `for (size_t str_idx = 0; str[str_idx] != NUL && buf_idx < 4; str_idx++) {` -> `for (size_t str_idx = 0; str[str_idx] == NUL && buf_idx < 4; str_idx++) {` |
| 40 | killed-by-functionaltest | `utf_strnicmp` | src/nvim/mbyte.c:1424 [const] `if (c1 != -1 && c2 == -1) {` -> `if (c1 != -2 && c2 == -1) {` |
| 41 | killed-by-functionaltest | `f_setcellwidths` | src/nvim/mbyte.c:2941 [eq] `if (lili_tv->v_type != VAR_NUMBER) {` -> `if (lili_tv->v_type == VAR_NUMBER) {` |
| 42 | survived | `utf_ClusterInfo_impl` | src/nvim/mbyte.c:1825 [rel] `.chr = (CharInfo){ .value = next_code, .len = (next_code < 0 ? 1 : next_len) },` -> `.chr = (CharInfo){ .value = next_code, .len = (next_code <= 0 ? 1 : next_len) },` |
| 43 | killed-by-unittest | `utf_ClusterInfo_impl` | src/nvim/mbyte.c:1844 [logic] `\|\| (next_code & ~1) == 0xFF9E) {  // halfwidth katakana voiced sound marks` -> `&& (next_code & ~1) == 0xFF9E) {  // halfwidth katakana voiced sound marks` |
| 44 | killed-by-unittest | `convert_setup_ext` | src/nvim/mbyte.c:2634 [eq] `if (vcp->vc_type == CONV_ICONV && vcp->vc_fd != (iconv_t)-1) {` -> `if (vcp->vc_type != CONV_ICONV && vcp->vc_fd != (iconv_t)-1) {` |
| 45 | killed-by-unittest | `convert_setup_ext` | src/nvim/mbyte.c:2640 [eq] `if (from == NULL \|\| *from == NUL \|\| to == NULL \|\| *to == NUL` -> `if (from != NULL \|\| *from == NUL \|\| to == NULL \|\| *to == NUL` |
| 46 | killed-by-functionaltest | `f_setcellwidths` | src/nvim/mbyte.c:3006 [eq] `if (error != NULL) {` -> `if (error == NULL) {` |
| 47 | killed-by-unittest | `utf_cp_bounds_len` | src/nvim/mbyte.c:2049 [rel] `if (*p < 0x80U) {  // be quick for ASCII` -> `if (*p <= 0x80U) {  // be quick for ASCII` |
| 48 | killed-by-oldtest | `utf_allow_break` | src/nvim/mbyte.c:2006 [logic] `return utf_allow_break_after(cc) && utf_allow_break_before(ncc);` -> `return utf_allow_break_after(cc) \|\| utf_allow_break_before(ncc);` |
| 49 | killed-by-unittest | `mb_tolower` | src/nvim/mbyte.c:1356 [logic] `if (a < 128 && (cmp_flags & kOptCmpFlagKeepascii)) {` -> `if (a < 128 \|\| (cmp_flags & kOptCmpFlagKeepascii)) {` |
| 50 | killed-by-functionaltest | `mb_check_adjust_col` | src/nvim/mbyte.c:2212 [logic] `&& ptr2cells(p + win->w_cursor.col) > 1) {` -> `\|\| ptr2cells(p + win->w_cursor.col) > 1) {` |
| 51 | survived | `utf_head_off` | src/nvim/mbyte.c:1748 [rel] `while (start > base && (*start & 0xc0) == 0x80 && (cur_pos - start) < 6) {` -> `while (start > base && (*start & 0xc0) == 0x80 && (cur_pos - start) <= 6) {` |
| 52 | killed-by-functionaltest | `f_getcellwidths` | src/nvim/mbyte.c:3022 [delete] `tv_list_alloc_ret(rettv, (ptrdiff_t)cw_table_size);` -> `;  // [mutant: statement deleted]` |
| 53 | killed-by-unittest | `convert_setup_ext` | src/nvim/mbyte.c:2640 [eq] `if (from == NULL \|\| *from == NUL \|\| to == NULL \|\| *to == NUL` -> `if (from == NULL \|\| *from == NUL \|\| to != NULL \|\| *to == NUL` |
| 54 | killed-by-functionaltest | `enc_locale` | src/nvim/mbyte.c:2453 [const] `for (i = 0; i < (int)sizeof(buf) - 1 && s[i] != NUL; i++) {` -> `for (i = 0; i < (int)sizeof(buf) - 2 && s[i] != NUL; i++) {` |
| 55 | killed-by-oldtest | `f_charclass` | src/nvim/mbyte.c:3036 [eq] `if (tv_check_for_string_arg(argvars, 0) == FAIL` -> `if (tv_check_for_string_arg(argvars, 0) != FAIL` |
| 56 | killed-by-unittest (timeout) | `utf_class_tab` | src/nvim/mbyte.c:1261 [arith] `top = mid - 1;` -> `top = mid + 1;` |
| 57 | killed-by-functionaltest | `utf_char2bytes` | src/nvim/mbyte.c:1001 [rel] `} else if (c < 0x10000) {  // 16 bits` -> `} else if (c <= 0x10000) {  // 16 bits` |
| 58 | killed-by-functionaltest | `utf_strnicmp` | src/nvim/mbyte.c:1432 [logic] `while (n1 > 0 && n2 > 0 && *s1 != NUL && *s2 != NUL) {` -> `while (n1 > 0 && n2 > 0 \|\| *s1 != NUL && *s2 != NUL) {` |
| 59 | killed-by-oldtest | `f_setcellwidths` | src/nvim/mbyte.c:2981 [rel] `if (item > 0 && n1 <= table[item - 1].last) {` -> `if (item > 0 && n1 < table[item - 1].last) {` |
| 60 | killed-by-functionaltest | `utf_valid_string` | src/nvim/mbyte.c:2159 [eq] `if (l == 0) {` -> `if (l != 0) {` |
