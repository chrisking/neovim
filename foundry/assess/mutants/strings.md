# Mutation smoke test: `strings`

Base `b58be8eb3a`, 60 mutants in tested functions (from shards): **50 killed, 10 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2166 [const] `int i = (tp[1] == '-') ? 2 : 1;` -> `int i = (tp[1] == '-') ? 3 : 1;` |
| 2 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2144 [const] `assert(l + 1 < sizeof(format));` -> `assert(l + 2 < sizeof(format));` |
| 3 | killed-by-functionaltest | `strrep` | src/nvim/strings.c:2433 [eq] `while ((pos = strstr(pos, what)) != NULL) {` -> `while ((pos = strstr(pos, what)) == NULL) {` |
| 4 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:1800 [eq] `} else if (precision == 0) {` -> `} else if (precision != 0) {` |
| 5 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2176 [logic] `if (tp != NULL && !precision_specified) {` -> `if (tp != NULL \|\| !precision_specified) {` |
| 6 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:1711 [logic] `if (*p == 'h' \|\| *p == 'l' \|\| *p == 'z') {` -> `if (*p == 'h' && *p == 'l' \|\| *p == 'z') {` |
| 7 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2046 [const] `\|\| tmp[zero_padding_insertion_ind + 1] == 'B')) {` -> `\|\| tmp[zero_padding_insertion_ind + 2] == 'B')) {` |
| 8 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2188 [const] `if (tp && (tp[1] == '+' \|\| tp[1] == '-') && tp[2] == '0'` -> `if (tp && (tp[1] == '+' \|\| tp[2] == '-') && tp[2] == '0'` |
| 9 | survived | `parse_fmt_types` | src/nvim/strings.c:1244 [const] `if (get_unsigned_int(arg + 1, &p, &uj, tvs != NULL) == FAIL) {` -> `if (get_unsigned_int(arg + 2, &p, &uj, tvs != NULL) == FAIL) {` |
| 10 | killed-by-functionaltest | `f_strcharpart` | src/nvim/strings.c:2819 [const] `&& argvars[3].v_type != VAR_UNKNOWN) {` -> `&& argvars[4].v_type != VAR_UNKNOWN) {` |
| 11 | killed-by-unittest | `parse_fmt_types` | src/nvim/strings.c:1145 [eq] `if (*p == '0') {` -> `if (*p != '0') {` |
| 12 | killed-by-unittest | `get_unsigned_int` | src/nvim/strings.c:1098 [ret] `return OK;` -> `return FAIL;` |
| 13 | killed-by-functionaltest | `f_charidx` | src/nvim/strings.c:2531 [const] `\|\| tv_check_for_opt_bool_arg(argvars, 2) == FAIL` -> `\|\| tv_check_for_opt_bool_arg(argvars, 3) == FAIL` |
| 14 | survived | `vim_vsnprintf_typval` | src/nvim/strings.c:2133 [logic] `if ((fmt_spec == 'f' \|\| fmt_spec == 'F') && abs_f > 1.0) {` -> `if ((fmt_spec == 'f' \|\| fmt_spec == 'F') \|\| abs_f > 1.0) {` |
| 15 | killed-by-oldtest | `parse_fmt_types` | src/nvim/strings.c:1168 [logic] `\|\| *p == '#' \|\| *p == '\'') {` -> `&& *p == '#' \|\| *p == '\'') {` |
| 16 | survived | `vim_strsave_escaped_ext` | src/nvim/strings.c:113 [const] `if (l > 1) {` -> `if (l > 2) {` |
| 17 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2230 [arith] `if (min_field_width > str_arg_l + number_of_zeros_to_pad) {` -> `if (min_field_width > str_arg_l - number_of_zeros_to_pad) {` |
| 18 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:1918 [rel] `} else if (arg < 0) {` -> `} else if (arg <= 0) {` |
| 19 | killed-by-functionaltest | `f_str2list` | src/nvim/strings.c:2591 [delete] `tv_list_append_number(rettv->vval.v_list, utf_ptr2char(p));` -> `;  // [mutant: statement deleted]` |
| 20 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:1645 [eq] `if (get_unsigned_int(digstart, &p, &uj, tvs != NULL) == FAIL) {` -> `if (get_unsigned_int(digstart, &p, &uj, tvs != NULL) != FAIL) {` |
| 21 | killed-by-unittest (timeout) | `reverse_text` | src/nvim/strings.c:2409 [arith] `const int mb_len = utfc_ptr2len(s + s_i);` -> `const int mb_len = utfc_ptr2len(s - s_i);` |
| 22 | killed-by-functionaltest | `vim_strsave_shellescape` | src/nvim/strings.c:253 [eq] `if (*p == '\'') {` -> `if (*p != '\'') {` |
| 23 | survived | `kv_do_printf` | src/nvim/strings.c:2340 [const] `return -1;` -> `return -2;` |
| 24 | killed-by-functionaltest | `strcase_save` | src/nvim/strings.c:401 [rel] `int c = char_info.value < 0 ? (uint8_t)(*p) : char_info.value;` -> `int c = char_info.value <= 0 ? (uint8_t)(*p) : char_info.value;` |
| 25 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2163 [const] `STRMOVE(tp + 1, tp + 2);` -> `STRMOVE(tp + 2, tp + 2);` |
| 26 | survived | `vim_vsnprintf_typval` | src/nvim/strings.c:1601 [const] `const char *digstart = p + 1;` -> `const char *digstart = p + 2;` |
| 27 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2072 [logic] `if (!justify_left && zero_padding) {` -> `if (!justify_left \|\| zero_padding) {` |
| 28 | killed-by-unittest | `parse_fmt_types` | src/nvim/strings.c:1348 [eq] `if ((*ap_types)[arg_idx] == NULL) {` -> `if ((*ap_types)[arg_idx] != NULL) {` |
| 29 | killed-by-functionaltest | `f_trim` | src/nvim/strings.c:3211 [eq] `for (p = mask; *p != NUL; MB_PTR_ADV(p)) {` -> `for (p = mask; *p == NUL; MB_PTR_ADV(p)) {` |
| 30 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2178 [eq] `while (tp > tmp + 2 && *tp == '0' && tp[-1] != '.') {` -> `while (tp > tmp + 2 && *tp == '0' && tp[-1] == '.') {` |
| 31 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2279 [arith] `memmove(str + str_l,` -> `memmove(str - str_l,` |
| 32 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2059 [rel] `if (!precision_specified \|\| precision < num_of_digits + 1) {` -> `if (!precision_specified \|\| precision <= num_of_digits + 1) {` |
| 33 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2290 [delete] `assert(str_arg_l <= SIZE_MAX - number_of_zeros_to_pad);` -> `;  // [mutant: statement deleted]` |
| 34 | killed-by-functionaltest | `kv_do_printf` | src/nvim/strings.c:2347 [delete] `va_start(ap, fmt);` -> `;  // [mutant: statement deleted]` |
| 35 | killed-by-unittest | `vim_strsave_escaped_ext` | src/nvim/strings.c:119 [eq] `if (vim_strchr(esc_chars, (uint8_t)(*p)) != NULL \|\| (bsl && rem_backslash(p))) {` -> `if (vim_strchr(esc_chars, (uint8_t)(*p)) == NULL \|\| (bsl && rem_backslash(p))) {` |
| 36 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2038 [eq] `&& tmp[zero_padding_insertion_ind] == '-') {` -> `&& tmp[zero_padding_insertion_ind] != '-') {` |
| 37 | killed-by-functionaltest | `f_str2nr` | src/nvim/strings.c:2614 [eq] `if (*p == '+' \|\| *p == '-') {` -> `if (*p == '+' \|\| *p != '-') {` |
| 38 | survived | `vim_strsave_shellescape` | src/nvim/strings.c:214 [logic] `if ((*p == '\n' && (csh_like \|\| do_newline))` -> `if ((*p == '\n' && (csh_like && do_newline))` |
| 39 | killed-by-oldtest | `adjust_types` | src/nvim/strings.c:1048 [arith] `format_typename((*ap_types)[arg - 1]), format_typename(type));` -> `format_typename((*ap_types)[arg + 1]), format_typename(type));` |
| 40 | killed-by-functionaltest | `vim_vsnprintf_typval` | src/nvim/strings.c:2044 [eq] `\|\| tmp[zero_padding_insertion_ind + 1] == 'X'` -> `\|\| tmp[zero_padding_insertion_ind + 1] != 'X'` |
| 41 | killed-by-functionaltest | `f_strwidth` | src/nvim/strings.c:2801 [const] `ret += ci.chr.value < 0x80 ? 1 : cli.cells;  // "A Tab character is counted as one cell"` -> `ret += ci.chr.value < 0x80 ? 2 : cli.cells;  // "A Tab character is counted as one cell"` |
| 42 | killed-by-functionaltest | `f_strchars` | src/nvim/strings.c:2736 [eq] `if (argvars[1].v_type != VAR_UNKNOWN) {` -> `if (argvars[1].v_type == VAR_UNKNOWN) {` |
| 43 | killed-by-functionaltest | `f_trim` | src/nvim/strings.c:3157 [eq] `if (argvars[1].v_type == VAR_STRING) {` -> `if (argvars[1].v_type != VAR_STRING) {` |
| 44 | survived | `tv_ptr` | src/nvim/strings.c:677 [logic] `&& sizeof(tvs[0].vval.v_string) == sizeof(tvs[0].vval.v_dict)` -> `\|\| sizeof(tvs[0].vval.v_string) == sizeof(tvs[0].vval.v_dict)` |
| 45 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2166 [eq] `int i = (tp[1] == '-') ? 2 : 1;` -> `int i = (tp[1] != '-') ? 2 : 1;` |
| 46 | survived | `f_str2nr` | src/nvim/strings.c:2604 [delete] `emsg(_(e_invarg));` -> `;  // [mutant: statement deleted]` |
| 47 | killed-by-functionaltest | `strrep` | src/nvim/strings.c:2443 [arith] `char *ret = xmalloc(strlen(src) + count * (replen - whatlen) + 1);` -> `char *ret = xmalloc(strlen(src) + count * (replen + whatlen) + 1);` |
| 48 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2196 [logic] `&& (tmp[0] == '-' \|\| force_sign)) {` -> `\|\| (tmp[0] == '-' \|\| force_sign)) {` |
| 49 | survived | `vim_vsnprintf_typval` | src/nvim/strings.c:2033 [rel] `assert(str_arg_l < sizeof(tmp));` -> `assert(str_arg_l <= sizeof(tmp));` |
| 50 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2026 [eq] `assert(PRIuMAX[sizeof(PRIuMAX) - 1 - 1] == 'u');` -> `assert(PRIuMAX[sizeof(PRIuMAX) - 1 - 1] != 'u');` |
| 51 | killed-by-functionaltest | `f_strchars` | src/nvim/strings.c:2742 [rel] `if (skipcc < 0 \|\| skipcc > 1) {` -> `if (skipcc <= 0 \|\| skipcc > 1) {` |
| 52 | killed-by-functionaltest | `f_stridx` | src/nvim/strings.c:2675 [eq] `if (needle == NULL \|\| haystack == NULL) {` -> `if (needle == NULL \|\| haystack != NULL) {` |
| 53 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2042 [logic] `&& tmp[zero_padding_insertion_ind] == '0'` -> `\|\| tmp[zero_padding_insertion_ind] == '0'` |
| 54 | killed-by-unittest | `parse_fmt_types` | src/nvim/strings.c:1254 [eq] `if (adjust_types(ap_types, (int)uj, num_posarg, arg) == FAIL) {` -> `if (adjust_types(ap_types, (int)uj, num_posarg, arg) != FAIL) {` |
| 55 | survived | `vim_vsnprintf_typval` | src/nvim/strings.c:2321 [delete] `va_end(ap);` -> `;  // [mutant: statement deleted]` |
| 56 | killed-by-unittest | `vim_vsnprintf_typval` | src/nvim/strings.c:2280 [arith] `str_arg + zero_padding_insertion_ind,` -> `str_arg - zero_padding_insertion_ind,` |
| 57 | killed-by-functionaltest | `del_trailing_spaces` | src/nvim/strings.c:433 [logic] `while (--q > ptr && ascii_iswhite(q[0]) && q[-1] != '\\' && q[-1] != Ctrl_V) {` -> `while (--q > ptr && ascii_iswhite(q[0]) \|\| q[-1] != '\\' && q[-1] != Ctrl_V) {` |
| 58 | killed-by-functionaltest | `f_strcharpart` | src/nvim/strings.c:2846 [arith] `while (charlen > 0 && nbyte + len < (int)slen) {` -> `while (charlen > 0 && nbyte - len < (int)slen) {` |
| 59 | killed-by-unittest (timeout) | `reverse_text` | src/nvim/strings.c:2408 [rel] `for (size_t s_i = 0, rev_i = len; s_i < len; s_i++) {` -> `for (size_t s_i = 0, rev_i = len; s_i <= len; s_i++) {` |
| 60 | killed-by-functionaltest | `f_trim` | src/nvim/strings.c:3182 [rel] `if (c1 > ' ' && c1 != 0xa0) {` -> `if (c1 >= ' ' && c1 != 0xa0) {` |
