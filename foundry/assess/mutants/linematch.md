# Mutation smoke test: `linematch`

Base `4662f47c14`, 20 mutants in tested functions (from shards): **14 killed, 6 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `linematch_nbuffers` | src/nvim/linematch.c:372 [const] `(*decisions)[i] = (*decisions)[n_optimal - 1 - i];` -> `(*decisions)[i] = (*decisions)[n_optimal - 2 - i];` |
| 2 | killed-by-functionaltest | `try_possible_paths` | src/nvim/linematch.c:211 [arith] `try_possible_paths(df_iters, paths, npaths, path_idx + 1, choice,` -> `try_possible_paths(df_iters, paths, npaths, path_idx - 1, choice,` |
| 3 | killed-by-functionaltest | `test_charmatch_paths` | src/nvim/linematch.c:385 [const] `if (node->df_choice_mem[lastdecision] == -1) {` -> `if (node->df_choice_mem[lastdecision] == -2) {` |
| 4 | survived | `populate_tensor` | src/nvim/linematch.c:261 [const] `diffcmppath[unwrapper_idx_to].df_lev_score = -1;` -> `diffcmppath[unwrapper_idx_to].df_lev_score = -2;` |
| 5 | killed-by-functionaltest | `linematch_nbuffers` | src/nvim/linematch.c:338 [const] `memsize *= (size_t)(diff_len[i] + 1);` -> `memsize *= (size_t)(diff_len[i] + 2);` |
| 6 | killed-by-functionaltest | `unwrap_indexes` | src/nvim/linematch.c:227 [rel] `for (size_t k = 0; k < ndiffs; k++) {` -> `for (size_t k = 0; k <= ndiffs; k++) {` |
| 7 | killed-by-functionaltest | `linematch_nbuffers` | src/nvim/linematch.c:346 [rel] `for (size_t i = 0; i < memsize; i++) {` -> `for (size_t i = 0; i <= memsize; i++) {` |
| 8 | survived | `count_n_matched_chars` | src/nvim/linematch.c:133 [const] `if (matched >= 2) {` -> `if (matched >= 3) {` |
| 9 | survived | `matching_chars` | src/nvim/linematch.c:104 [const] `e1[j + 1] = e2[j] + 1;` -> `e1[j + 1] = e2[j] + 2;` |
| 10 | survived | `matching_chars_iwhite` | src/nvim/linematch.c:49 [eq] `const mmfile_t *s = k == 0 ? s1 : s2;` -> `const mmfile_t *s = k != 0 ? s1 : s2;` |
| 11 | killed-by-functionaltest | `linematch_nbuffers` | src/nvim/linematch.c:334 [const] `size_t memsize = 1;` -> `size_t memsize = 2;` |
| 12 | killed-by-functionaltest | `matching_chars_iwhite` | src/nvim/linematch.c:54 [eq] `if (e != ' ' && e != '\t') {` -> `if (e != ' ' && e == '\t') {` |
| 13 | killed-by-functionaltest | `matching_chars_iwhite` | src/nvim/linematch.c:54 [eq] `if (e != ' ' && e != '\t') {` -> `if (e == ' ' && e != '\t') {` |
| 14 | killed-by-functionaltest | `linematch_nbuffers` | src/nvim/linematch.c:356 [delete] `populate_tensor(df_iters, 0, diffcmppath, diff_len, ndiffs, diff_blk, iwhite);` -> `;  // [mutant: statement deleted]` |
| 15 | killed-by-functionaltest | `matching_chars_iwhite` | src/nvim/linematch.c:48 [const] `for (int k = 0; k < 2; k++) {` -> `for (int k = 0; k < 3; k++) {` |
| 16 | killed-by-functionaltest | `matching_chars` | src/nvim/linematch.c:100 [arith] `e1[j + 1] = e1[j];` -> `e1[j - 1] = e1[j];` |
| 17 | survived | `linematch_nbuffers` | src/nvim/linematch.c:337 [delete] `assert(diff_len[i] >= 0);` -> `;  // [mutant: statement deleted]` |
| 18 | killed-by-functionaltest | `matching_chars` | src/nvim/linematch.c:103 [arith] `if ((s1[i] == s2[j]) && (e2[j] + 1) > e1[j + 1]) {` -> `if ((s1[i] == s2[j]) && (e2[j] + 1) > e1[j - 1]) {` |
| 19 | survived | `matching_chars` | src/nvim/linematch.c:93 [rel] `for (size_t j = 0; j < s2len; j++) {` -> `for (size_t j = 0; j <= s2len; j++) {` |
| 20 | killed-by-functionaltest | `unwrap_indexes` | src/nvim/linematch.c:228 [const] `num_unwrap_scalar /= (size_t)diff_len[k] + 1;` -> `num_unwrap_scalar /= (size_t)diff_len[k] + 2;` |
