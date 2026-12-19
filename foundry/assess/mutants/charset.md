# Mutation smoke test: `charset`

Base `b58be8eb3a`, 40 mutants in tested functions (from shards): **26 killed, 7 survived**, 7 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `str_foldcase` | src/nvim/charset.c:395 [rel] `if (nlen > olen) {` -> `if (nlen >= olen) {` |
| 2 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1125 [arith] `&& !STRING_ENDED(ptr + 2)` -> `&& !STRING_ENDED(ptr - 2)` |
| 3 | survived | `str_foldcase` | src/nvim/charset.c:368 [arith] `len = buflen - 1;` -> `len = buflen + 1;` |
| 4 | killed-by-functionaltest | `transchar_buf` | src/nvim/charset.c:463 [delete] `transchar_nonprint(buf, (char *)transchar_charbuf + i, c);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `transstr_buf` | src/nvim/charset.c:279 [arith] `for (size_t off = 0; off < l; off += (size_t)utf_ptr2len(p + off)) {` -> `for (size_t off = 0; off < l; off += (size_t)utf_ptr2len(p - off)) {` |
| 6 | killed-by-oldtest | `parse_isopt` | src/nvim/charset.c:163 [delete] `RESET_CHARTAB(chartab, c);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `vim_str2nr` | src/nvim/charset.c:1168 [logic] `&& ((base) != 10 \|\| digit <= UVARNUMBER_MAX % 10))) { \` -> `&& ((base) != 10 && digit <= UVARNUMBER_MAX % 10))) { \` |
| 8 | killed-by-functionaltest | `skiptodigit` | src/nvim/charset.c:835 [eq] `while (*p != NUL && !ascii_isdigit(*p)) {` -> `while (*p == NUL && !ascii_isdigit(*p)) {` |
| 9 | survived | `getdigits_int` | src/nvim/charset.c:962 [rel] `assert(number >= INT_MIN && number <= INT_MAX);` -> `assert(number > INT_MIN && number <= INT_MAX);` |
| 10 | killed-by-functionaltest | `rl_mirror_ascii` | src/nvim/charset.c:564 [const] `for (char *p1 = str, *p2 = (end ? end : str + strlen(str)) - 1; p1 < p2; p1++, p2--) {` -> `for (char *p1 = str, *p2 = (end ? end : str + strlen(str)) - 2; p1 < p2; p1++, p2--) {` |
| 11 | killed-by-functionaltest | `transchar_nonprint` | src/nvim/charset.c:529 [const] `charbuf[2] = NUL;` -> `charbuf[3] = NUL;` |
| 12 | killed-by-functionaltest | `vim_isblankline` | src/nvim/charset.c:1009 [logic] `return *p == NUL \|\| *p == '\r' \|\| *p == '\n';` -> `return *p == NUL \|\| *p == '\r' && *p == '\n';` |
| 13 | killed-by-functionaltest | `skiptowhite_esc` | src/nvim/charset.c:899 [const] `if (((*p == '\\') \|\| (*p == Ctrl_V)) && (*(p + 1) != NUL)) {` -> `if (((*p == '\\') \|\| (*p == Ctrl_V)) && (*(p + 2) != NUL)) {` |
| 14 | survived | `trans_characters` | src/nvim/charset.c:198 [const] `room -= trs_len - 1;` -> `room -= trs_len - 2;` |
| 15 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1074 [eq] `&& (ptr[1] == 'x' \|\| ptr[1] == 'X')` -> `&& (ptr[1] == 'x' \|\| ptr[1] != 'X')` |
| 16 | equivalent (identical object) | `rem_backslash` | src/nvim/charset.c:1285 [const] `&& (uint8_t)str[1] < 0x80` -> `&& (uint8_t)str[2] < 0x80` |
| 17 | killed-by-oldtest | `parse_isopt` | src/nvim/charset.c:128 [logic] `\|\| !(*p == NUL \|\| *p == ',')) {` -> `&& !(*p == NUL \|\| *p == ',')) {` |
| 18 | killed-by-functionaltest | `transstr_buf` | src/nvim/charset.c:304 [delete] `assert(buf_p <= buf_e);` -> `;  // [mutant: statement deleted]` |
| 19 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1104 [logic] `&& !STRING_ENDED(ptr + 1) && ptr[0] == '0' && ptr[1] != '8'` -> `&& !STRING_ENDED(ptr + 1) \|\| ptr[0] == '0' && ptr[1] != '8'` |
| 20 | killed-by-functionaltest | `trans_characters` | src/nvim/charset.c:188 [eq] `while (*buf != 0) {` -> `while (*buf == 0) {` |
| 21 | killed-by-functionaltest | `parse_isopt` | src/nvim/charset.c:127 [logic] `if (c <= 0 \|\| c >= 256 \|\| (c2 < c && c2 != -1) \|\| c2 >= 256` -> `if (c <= 0 && c >= 256 \|\| (c2 < c && c2 != -1) \|\| c2 >= 256` |
| 22 | survived | `hexhex2nr` | src/nvim/charset.c:1262 [const] `return -1;` -> `return -2;` |
| 23 | killed-by-functionaltest | `trans_characters` | src/nvim/charset.c:202 [const] `memmove(buf + trs_len, buf + 1, (size_t)len);` -> `memmove(buf + trs_len, buf + 2, (size_t)len);` |
| 24 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1109 [arith] `&& !STRING_ENDED(ptr + 2)` -> `&& !STRING_ENDED(ptr - 2)` |
| 25 | equivalent (identical object) | `getdigits_long` | src/nvim/charset.c:978 [logic] `assert(number >= LONG_MIN && number <= LONG_MAX);` -> `assert(number >= LONG_MIN \|\| number <= LONG_MAX);` |
| 26 | killed-by-functionaltest | `parse_isopt` | src/nvim/charset.c:117 [logic] `if (*p == '-' && p[1] != NUL) {` -> `if (*p == '-' \|\| p[1] != NUL) {` |
| 27 | equivalent (identical object) | `rem_backslash` | src/nvim/charset.c:1289 [logic] `&& str[1] != '?'` -> `\|\| str[1] != '?'` |
| 28 | equivalent (identical object) | `rem_backslash` | src/nvim/charset.c:1288 [logic] `&& str[1] != '*'` -> `\|\| str[1] != '*'` |
| 29 | survived | `str_foldcase` | src/nvim/charset.c:407 [eq] `if (olen != nlen) {` -> `if (olen == nlen) {` |
| 30 | survived | `vim_str2nr` | src/nvim/charset.c:1127 [const] `&& ascii_isodigit(ptr[2])) {` -> `&& ascii_isodigit(ptr[3])) {` |
| 31 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1074 [const] `&& (ptr[1] == 'x' \|\| ptr[1] == 'X')` -> `&& (ptr[2] == 'x' \|\| ptr[1] == 'X')` |
| 32 | killed-by-unittest | `parse_isopt` | src/nvim/charset.c:151 [const] `c2 = 255;` -> `c2 = 256;` |
| 33 | equivalent (identical object) | `getdigits_long` | src/nvim/charset.c:979 [logic] `} else if (!(number >= LONG_MIN && number <= LONG_MAX)) {` -> `} else if (!(number >= LONG_MIN \|\| number <= LONG_MAX)) {` |
| 34 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1118 [logic] `&& (pre == 'B' \|\| pre == 'b')` -> `\|\| (pre == 'B' \|\| pre == 'b')` |
| 35 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1134 [logic] `\|\| !ascii_isodigit(ptr[1])) {` -> `&& !ascii_isodigit(ptr[1])) {` |
| 36 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1117 [const] `&& !STRING_ENDED(ptr + 2)` -> `&& !STRING_ENDED(ptr + 3)` |
| 37 | killed-by-functionaltest | `parse_isopt` | src/nvim/charset.c:127 [logic] `if (c <= 0 \|\| c >= 256 \|\| (c2 < c && c2 != -1) \|\| c2 >= 256` -> `if (c <= 0 \|\| c >= 256 \|\| (c2 < c \|\| c2 != -1) \|\| c2 >= 256` |
| 38 | equivalent (identical object) | `getdigits_long` | src/nvim/charset.c:978 [delete] `assert(number >= LONG_MIN && number <= LONG_MAX);` -> `;  // [mutant: statement deleted]` |
| 39 | killed-by-unittest | `vim_str2nr` | src/nvim/charset.c:1076 [const] `ptr += 2;` -> `ptr += 3;` |
| 40 | equivalent (identical object) | `rem_backslash` | src/nvim/charset.c:1286 [eq] `&& (str[1] == ' '` -> `&& (str[1] != ' '` |
