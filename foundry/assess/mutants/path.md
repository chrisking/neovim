# Mutation smoke test: `path`

Base `b58be8eb3a`, 60 mutants in tested functions (from shards): **46 killed, 8 survived**, 6 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-oldtest | `simplify_filename` | src/nvim/path.c:1770 [eq] `if (p == start + 2 && p[-2] == '.') {          // leading "./../"` -> `if (p != start + 2 && p[-2] == '.') {          // leading "./../"` |
| 2 | survived | `path_shorten_fname` | src/nvim/path.c:2149 [eq] `if (len == (size_t)path_head_length() && get_past_head(dir_name) == dir_name + len) {` -> `if (len == (size_t)path_head_length() && get_past_head(dir_name) != dir_name + len) {` |
| 3 | killed-by-unittest | `path_with_extension` | src/nvim/path.c:1842 [ret] `return false;` -> `return true;` |
| 4 | killed-by-functionaltest | `expand_backtick` | src/nvim/path.c:1478 [eq] `while (*cmd != NUL) {` -> `while (*cmd == NUL) {` |
| 5 | killed-by-functionaltest | `shorten_dir_len` | src/nvim/path.c:313 [eq] `if (*s == NUL) {` -> `if (*s != NUL) {` |
| 6 | killed-by-oldtest | `do_path_expand` | src/nvim/path.c:661 [logic] `if (!didstar && stardepth < 100 && starstar && e - s == 2` -> `if (!didstar && stardepth < 100 && starstar \|\| e - s == 2` |
| 7 | killed-by-functionaltest | `uniquefy_paths` | src/nvim/path.c:1082 [eq] `&& path_cutoff != NULL && pathsep_p + 1 >= path_cutoff) {` -> `&& path_cutoff == NULL && pathsep_p + 1 >= path_cutoff) {` |
| 8 | killed-by-functionaltest | `do_path_expand` | src/nvim/path.c:602 [delete] `memcpy(p, path_end, (size_t)charlen);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest | `path_has_drive_letter` | src/nvim/path.c:1795 [const] `&& (path_len == 2 \|\| ((p[2] == '/') \| (p[2] == '\\') \| (p[2] == '?') \| (p[2] == '#')));` -> `&& (path_len == 2 \|\| ((p[2] == '/') \| (p[2] == '\\') \| (p[3] == '?') \| (p[2] == '#')));` |
| 10 | killed-by-unittest | `path_shorten_fname` | src/nvim/path.c:2138 [eq] `assert(dir_name != NULL);` -> `assert(dir_name == NULL);` |
| 11 | killed-by-functionaltest | `expand_in_path` | src/nvim/path.c:1198 [delete] `ga_init(&path_ga, (int)sizeof(char *), 1);` -> `;  // [mutant: statement deleted]` |
| 12 | survived | `path_cmp` | src/nvim/path.c:2070 [logic] `if (c1 == NUL \|\| c2 == NUL \|\| c1 != c2) {` -> `if (c1 == NUL && c2 == NUL \|\| c1 != c2) {` |
| 13 | killed-by-unittest | `addfile` | src/nvim/path.c:1595 [logic] `&& !os_can_exe(f, NULL, !(flags & EW_SHELLCMD))) {` -> `\|\| !os_can_exe(f, NULL, !(flags & EW_SHELLCMD))) {` |
| 14 | killed-by-functionaltest | `do_concat_fnames` | src/nvim/path.c:379 [arith] `memmove(fname1 + len1 + 1, fname2, len2 + 1);` -> `memmove(fname1 + len1 - 1, fname2, len2 + 1);` |
| 15 | equivalent (identical object) | `path_cmp` | src/nvim/path.c:2059 [logic] `} else if (vim_ispathsep_nocolon(*q) && ASCII_ISALPHA(*p) && p[1] == ':') {` -> `} else if (vim_ispathsep_nocolon(*q) \|\| ASCII_ISALPHA(*p) && p[1] == ':') {` |
| 16 | killed-by-functionaltest | `do_path_expand` | src/nvim/path.c:683 [logic] `&& ((regmatch.regprog != NULL && vim_regexec(&regmatch, name, 0))` -> `&& ((regmatch.regprog != NULL \|\| vim_regexec(&regmatch, name, 0))` |
| 17 | survived | `do_path_expand` | src/nvim/path.c:687 [arith] `if (len + 1 >= buflen) {` -> `if (len - 1 >= buflen) {` |
| 18 | equivalent (identical object) | `path_is_absolute` | src/nvim/path.c:2438 [logic] `return ((ASCII_ISALPHA(fname[0]) && fname[1] == ':' && vim_ispathsep_nocolon(fname[2]))` -> `return ((ASCII_ISALPHA(fname[0]) \|\| fname[1] == ':' && vim_ispathsep_nocolon(fname[2]))` |
| 19 | killed-by-oldtest | `is_unique` | src/nvim/path.c:782 [ret] `return false;  // match` -> `return true;  // match` |
| 20 | killed-by-functionaltest | `uniquefy_paths` | src/nvim/path.c:1021 [delete] `ga_remove_duplicate_strings(gap);` -> `;  // [mutant: statement deleted]` |
| 21 | killed-by-unittest | `path_with_url` | src/nvim/path.c:1829 [logic] `if ((p[-1] == '+') \|\| (p[-1] == '-') \|\| (p[-1] == '.')) {` -> `if ((p[-1] == '+') \|\| (p[-1] == '-') && (p[-1] == '.')) {` |
| 22 | equivalent (identical object) | `vim_ispathsep` | src/nvim/path.c:272 [logic] `return c == ':' \|\| c == '/' \|\| c == '\\';` -> `return c == ':' && c == '/' \|\| c == '\\';` |
| 23 | killed-by-functionaltest | `path_equal` | src/nvim/path.c:62 [logic] `const bool is_url = path_with_url(s1) \|\| path_with_url(s2);` -> `const bool is_url = path_with_url(s1) && path_with_url(s2);` |
| 24 | killed-by-unittest | `path_try_shorten_fname` | src/nvim/path.c:2117 [logic] `if (p == NULL \|\| *p == NUL) {` -> `if (p == NULL && *p == NUL) {` |
| 25 | killed-by-functionaltest | `vim_isAbsName` | src/nvim/path.c:1851 [eq] `return path_with_url(name) != 0 \|\| path_is_absolute(name);` -> `return path_with_url(name) == 0 \|\| path_is_absolute(name);` |
| 26 | killed-by-functionaltest | `expand_wildcards` | src/nvim/path.c:2251 [rel] `for (int i = 0; i < *num_files; i++) {` -> `for (int i = 0; i <= *num_files; i++) {` |
| 27 | killed-by-functionaltest | `get_path_cutoff` | src/nvim/path.c:981 [rel] `for (int i = 0; i < gap->ga_len; i++) {` -> `for (int i = 0; i <= gap->ga_len; i++) {` |
| 28 | survived | `expand_in_path` | src/nvim/path.c:1204 [delete] `xfree(curdir);` -> `;  // [mutant: statement deleted]` |
| 29 | killed-by-functionaltest | `simplify_filename` | src/nvim/path.c:1686 [const] `p[-1] = saved_char;` -> `p[-2] = saved_char;` |
| 30 | killed-by-unittest | `expand_wildcards_eval` | src/nvim/path.c:2203 [const] `ret = expand_wildcards(1, &exp_pat, num_file, file, flags);` -> `ret = expand_wildcards(2, &exp_pat, num_file, file, flags);` |
| 31 | killed-by-unittest | `path_cmp` | src/nvim/path.c:2070 [eq] `if (c1 == NUL \|\| c2 == NUL \|\| c1 != c2) {` -> `if (c1 != NUL \|\| c2 == NUL \|\| c1 != c2) {` |
| 32 | killed-by-functionaltest | `path_has_drive_letter` | src/nvim/path.c:1795 [eq] `&& (path_len == 2 \|\| ((p[2] == '/') \| (p[2] == '\\') \| (p[2] == '?') \| (p[2] == '#')));` -> `&& (path_len == 2 \|\| ((p[2] == '/') \| (p[2] != '\\') \| (p[2] == '?') \| (p[2] == '#')));` |
| 33 | killed-by-oldtest (timeout) | `find_previous_pathsep` | src/nvim/path.c:753 [rel] `while (*psep > path) {` -> `while (*psep >= path) {` |
| 34 | killed-by-functionaltest | `add_path_expand_limiter` | src/nvim/path.c:823 [logic] `if (p[0] != '*' \|\| p[1] != '*' \|\| (p > path && !vim_ispathsep(p[-1]))) {` -> `if (p[0] != '*' \|\| p[1] != '*' \|\| (p > path \|\| !vim_ispathsep(p[-1]))) {` |
| 35 | killed-by-unittest | `path_equal` | src/nvim/path.c:65 [eq] `&& path_cmp(p_fic, s1, s2, MAXPATHL) == 0;` -> `&& path_cmp(p_fic, s1, s2, MAXPATHL) != 0;` |
| 36 | killed-by-functionaltest | `add_path_expand_limiter` | src/nvim/path.c:887 [arith] `memcpy(buf + len, tail, taillen + 1);  // +1 for NUL` -> `memcpy(buf + len, tail, taillen - 1);  // +1 for NUL` |
| 37 | equivalent (identical object) | `gen_expand_wildcards` | src/nvim/path.c:1309 [ret] `return FAIL;` -> `return OK;` |
| 38 | survived | `add_pathsep` | src/nvim/path.c:443 [rel] `if (plen > MAXPATHL - pathsep_len) {` -> `if (plen >= MAXPATHL - pathsep_len) {` |
| 39 | killed-by-functionaltest | `do_path_expand` | src/nvim/path.c:687 [rel] `if (len + 1 >= buflen) {` -> `if (len + 1 > buflen) {` |
| 40 | killed-by-functionaltest | `same_directory` | src/nvim/path.c:2009 [delete] `vim_FullName(f1, ffname, MAXPATHL, false);` -> `;  // [mutant: statement deleted]` |
| 41 | killed-by-unittest | `append_path` | src/nvim/path.c:2383 [rel] `if (current_length + to_append_length + 1 > max_len) {` -> `if (current_length + to_append_length + 1 >= max_len) {` |
| 42 | killed-by-functionaltest | `FreeWild` | src/nvim/path.c:1436 [logic] `if (count <= 0 \|\| files == NULL) {` -> `if (count <= 0 && files == NULL) {` |
| 43 | killed-by-functionaltest | `expand_wildcards_eval` | src/nvim/path.c:2187 [eq] `const bool is_cur_alt_file = *exp_pat == '%' \|\| *exp_pat == '#';` -> `const bool is_cur_alt_file = *exp_pat != '%' \|\| *exp_pat == '#';` |
| 44 | killed-by-functionaltest | `do_path_expand` | src/nvim/path.c:721 [delete] `addfile(gap, buf, flags);` -> `;  // [mutant: statement deleted]` |
| 45 | killed-by-oldtest | `match_suffix` | src/nvim/path.c:2315 [arith] `&& path_cmp(p_fic, suf_buf, fname + fnamelen - setsuflen, setsuflen) == 0) {` -> `&& path_cmp(p_fic, suf_buf, fname - fnamelen - setsuflen, setsuflen) == 0) {` |
| 46 | equivalent (identical object) | `get_path_cutoff` | src/nvim/path.c:986 [logic] `\|\| (vim_ispathsep(fname[j]) && vim_ispathsep(path_part[i][j]))` -> `\|\| (vim_ispathsep(fname[j]) \|\| vim_ispathsep(path_part[i][j]))` |
| 47 | killed-by-unittest | `path_cmp` | src/nvim/path.c:2070 [eq] `if (c1 == NUL \|\| c2 == NUL \|\| c1 != c2) {` -> `if (c1 == NUL \|\| c2 != NUL \|\| c1 != c2) {` |
| 48 | killed-by-oldtest | `expand_wildcards` | src/nvim/path.c:2243 [eq] `if ((flags & EW_KEEPALL) \|\| retval == FAIL) {` -> `if ((flags & EW_KEEPALL) \|\| retval != FAIL) {` |
| 49 | survived | `simplify_filename` | src/nvim/path.c:1659 [const] `if (p[1] != NUL) {` -> `if (p[2] != NUL) {` |
| 50 | killed-by-functionaltest | `path_cmp` | src/nvim/path.c:2088 [arith] `return c1 - c2;` -> `return c1 + c2;` |
| 51 | killed-by-oldtest | `simplify_filename` | src/nvim/path.c:1652 [eq] `p += 1 + (p[1] != NUL);         // keep single "." or leading "./"` -> `p += 1 + (p[1] == NUL);         // keep single "." or leading "./"` |
| 52 | killed-by-unittest | `gen_expand_wildcards` | src/nvim/path.c:1331 [rel] `for (int i = 0; i < num_pat && !got_int; i++) {` -> `for (int i = 0; i <= num_pat && !got_int; i++) {` |
| 53 | killed-by-functionaltest | `expand_backtick` | src/nvim/path.c:1468 [arith] `buffer = eval_to_string(cmd + 1, true, false);` -> `buffer = eval_to_string(cmd - 1, true, false);` |
| 54 | survived | `add_path_expand_limiter` | src/nvim/path.c:854 [const] `memmove(p, rest, restlen + 1);        // +1 for NUL` -> `memmove(p, rest, restlen + 2);        // +1 for NUL` |
| 55 | survived | `expand_wildcards` | src/nvim/path.c:2277 [rel] `for (int j = i; j > non_suf_match; j--) {` -> `for (int j = i; j >= non_suf_match; j--) {` |
| 56 | killed-by-functionaltest | `add_path_expand_limiter` | src/nvim/path.c:829 [const] `char *end = p + 2;` -> `char *end = p + 3;` |
| 57 | killed-by-functionaltest | `simplify_filename` | src/nvim/path.c:1668 [const] `&& (vim_ispathsep(p[2]) \|\| p[2] == NUL)) {` -> `&& (vim_ispathsep(p[3]) \|\| p[2] == NUL)) {` |
| 58 | killed-by-oldtest | `expand_wildcards` | src/nvim/path.c:2253 [eq] `assert((*files)[i] != NULL);` -> `assert((*files)[i] == NULL);` |
| 59 | killed-by-oldtest | `simplify_filename` | src/nvim/path.c:1770 [const] `if (p == start + 2 && p[-2] == '.') {          // leading "./../"` -> `if (p == start + 3 && p[-2] == '.') {          // leading "./../"` |
| 60 | equivalent (identical object) | `fix_fname` | src/nvim/path.c:1914 [eq] `\|\| fname[0] == '\\'` -> `\|\| fname[0] != '\\'` |
