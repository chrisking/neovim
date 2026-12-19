# Mutation smoke test: `cmdhist`

Base `b58be8eb3a`, seed 1, 20 mutants in tested functions: **16 killed, 4 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `init_history` | src/nvim/cmdhist.c:135 [eq] `if (newlen == oldlen) {  // history length didn't change` -> `if (newlen != oldlen) {  // history length didn't change` |
| 2 | killed-by-functionaltest | `f_histadd` | src/nvim/cmdhist.c:523 [const] `str = tv_get_string_buf(&argvars[1], buf);` -> `str = tv_get_string_buf(&argvars[2], buf);` |
| 3 | killed-by-functionaltest | `in_history` | src/nvim/cmdhist.c:226 [ret] `return true;` -> `return false;` |
| 4 | killed-by-functionaltest | `del_history_entry` | src/nvim/cmdhist.c:457 [eq] `if (i != last) {` -> `if (i == last) {` |
| 5 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:618 [eq] `if (histype1 == HIST_INVALID) {` -> `if (histype1 != HIST_INVALID) {` |
| 6 | killed-by-functionaltest | `f_histdel` | src/nvim/cmdhist.c:546 [const] `(int)tv_get_number(&argvars[1]));` -> `(int)tv_get_number(&argvars[2]));` |
| 7 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:632 [logic] `if (!get_list_range(&end, &hisidx1, &hisidx2) \|\| *end != NUL) {` -> `if (!get_list_range(&end, &hisidx1, &hisidx2) && *end != NUL) {` |
| 8 | survived | `calc_hist_idx` | src/nvim/cmdhist.c:375 [logic] `\|\| (i = hisidx[histype]) < 0 \|\| num == 0) {` -> `\|\| (i = hisidx[histype]) < 0 && num == 0) {` |
| 9 | survived | `add_to_history` | src/nvim/cmdhist.c:340 [const] `hisptr->hisstr = xstrnsave(new_entry, new_entrylen + 2);` -> `hisptr->hisstr = xstrnsave(new_entry, new_entrylen + 3);` |
| 10 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:636 [delete] `semsg(_(e_val_too_large), arg);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `ex_history` | src/nvim/cmdhist.c:667 [arith] `trunc_string(hist[i].hisstr, IObuff + len, Columns - 10, IOSIZE - len);` -> `trunc_string(hist[i].hisstr, IObuff + len, Columns - 10, IOSIZE + len);` |
| 12 | killed-by-oldtest | `init_history` | src/nvim/cmdhist.c:154 [arith] `int l1 = MIN(j + 1, newlen);             // how many newest to copy` -> `int l1 = MIN(j - 1, newlen);             // how many newest to copy` |
| 13 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:657 [eq] `if (i == hislen) {` -> `if (i != hislen) {` |
| 14 | survived | `ex_history` | src/nvim/cmdhist.c:667 [const] `trunc_string(hist[i].hisstr, IObuff + len, Columns - 10, IOSIZE - len);` -> `trunc_string(hist[i].hisstr, IObuff + len, Columns - 11, IOSIZE - len);` |
| 15 | killed-by-functionaltest | `hist_iter` | src/nvim/cmdhist.c:709 [eq] `if (hisidx[history_type] == -1) {` -> `if (hisidx[history_type] != -1) {` |
| 16 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:619 [eq] `if (STRNICMP(arg, "all", (size_t)(end - arg)) == 0) {` -> `if (STRNICMP(arg, "all", (size_t)(end - arg)) != 0) {` |
| 17 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:655 [rel] `if (idx >= 0 && j <= k) {` -> `if (idx >= 0 && j < k) {` |
| 18 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:667 [arith] `trunc_string(hist[i].hisstr, IObuff + len, Columns - 10, IOSIZE - len);` -> `trunc_string(hist[i].hisstr, IObuff - len, Columns - 10, IOSIZE - len);` |
| 19 | killed-by-oldtest | `ex_history` | src/nvim/cmdhist.c:614 [eq] `\|\| vim_strchr(":=@>/?", (uint8_t)(*end)) != NULL) {` -> `\|\| vim_strchr(":=@>/?", (uint8_t)(*end)) == NULL) {` |
| 20 | survived | `ex_history` | src/nvim/cmdhist.c:642 [delete] `assert(history_names[histype1] != NULL);` -> `;  // [mutant: statement deleted]` |
