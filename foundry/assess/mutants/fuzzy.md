# Mutation smoke test: `fuzzy`

Base `b58be8eb3a`, 40 mutants in tested functions (from shards): **32 killed, 8 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-oldtest | `fuzzy_match_in_list` | src/nvim/fuzzy.c:325 [const] `const listitem_T *li = tv_list_find(fmatchlist, -2);` -> `const listitem_T *li = tv_list_find(fmatchlist, -3);` |
| 2 | killed-by-functionaltest | `fuzzy_match_str_with_pos` | src/nvim/fuzzy.c:534 [delete] `GA_APPEND(uint32_t, match_positions, matches[j]);` -> `;  // [mutant: statement deleted]` |
| 3 | killed-by-functionaltest | `match_positions` | src/nvim/fuzzy.c:918 [rel] `for (int i = 0; i < n; i++) {` -> `for (int i = 0; i <= n; i++) {` |
| 4 | survived | `match_positions` | src/nvim/fuzzy.c:927 [const] `if ((size_t)n > (SIZE_MAX / sizeof(score_t)) / MATCH_MAX_LEN / 2) {` -> `if ((size_t)n > (SIZE_MAX / sizeof(score_t)) / MATCH_MAX_LEN / 3) {` |
| 5 | killed-by-functionaltest | `fuzzy_match_item_compare` | src/nvim/fuzzy.c:181 [eq] `return idx1 == idx2 ? 0 : idx1 > idx2 ? 1 : -1;` -> `return idx1 != idx2 ? 0 : idx1 > idx2 ? 1 : -1;` |
| 6 | killed-by-functionaltest | `search_for_fuzzy_match` | src/nvim/fuzzy.c:642 [rel] `if (current_pos.lnum >= 1 && current_pos.lnum <= buf->b_ml.ml_line_count) {` -> `if (current_pos.lnum > 1 && current_pos.lnum <= buf->b_ml.ml_line_count) {` |
| 7 | killed-by-functionaltest | `setup_match_struct` | src/nvim/fuzzy.c:826 [eq] `while (*p != NUL && i < MATCH_MAX_LEN) {` -> `while (*p == NUL && i < MATCH_MAX_LEN) {` |
| 8 | killed-by-oldtest | `fuzzy_match_str_sort` | src/nvim/fuzzy.c:459 [delete] `qsort(fm, (size_t)sz, sizeof(fuzmatch_str_T), fuzzy_match_str_compare);` -> `;  // [mutant: statement deleted]` |
| 9 | survived | `fuzzy_match_func_compare` | src/nvim/fuzzy.c:481 [const] `return idx1 == idx2 ? 0 : idx1 > idx2 ? 1 : -1;` -> `return idx1 == idx2 ? 0 : idx1 > idx2 ? 2 : -1;` |
| 10 | killed-by-oldtest | `match_row` | src/nvim/fuzzy.c:872 [arith] `prev_D + SCORE_MATCH_CONSECUTIVE);` -> `prev_D - SCORE_MATCH_CONSECUTIVE);` |
| 11 | killed-by-functionaltest (timeout) | `fuzzy_match_in_list` | src/nvim/fuzzy.c:337 [eq] `assert(li != NULL && TV_LIST_ITEM_TV(li)->vval.v_list != NULL);` -> `assert(li != NULL && TV_LIST_ITEM_TV(li)->vval.v_list == NULL);` |
| 12 | killed-by-functionaltest | `fuzzy_match_in_list` | src/nvim/fuzzy.c:274 [eq] `while (*p != NUL && j < FUZZY_MATCH_MAX_LEN) {` -> `while (*p == NUL && j < FUZZY_MATCH_MAX_LEN) {` |
| 13 | killed-by-functionaltest | `fuzzy_match` | src/nvim/fuzzy.c:123 [eq] `if (fzy_score != (score_t)SCORE_MIN) {` -> `if (fzy_score == (score_t)SCORE_MIN) {` |
| 14 | killed-by-functionaltest | `match_positions` | src/nvim/fuzzy.c:942 [arith] `match_row(&match, i, D[i], M[i], D[i - 1], M[i - 1]);` -> `match_row(&match, i, D[i], M[i], D[i + 1], M[i - 1]);` |
| 15 | killed-by-functionaltest | `match_positions` | src/nvim/fuzzy.c:948 [rel] `for (int i = n - 1, j = m - 1; i >= 0; i--) {` -> `for (int i = n - 1, j = m - 1; i > 0; i--) {` |
| 16 | killed-by-functionaltest (timeout) | `fuzzy_match_in_list` | src/nvim/fuzzy.c:312 [eq] `assert(li != NULL && TV_LIST_ITEM_TV(li)->vval.v_list != NULL);` -> `assert(li != NULL && TV_LIST_ITEM_TV(li)->vval.v_list == NULL);` |
| 17 | survived | `fuzzy_match_item_compare` | src/nvim/fuzzy.c:181 [const] `return idx1 == idx2 ? 0 : idx1 > idx2 ? 1 : -1;` -> `return idx1 == idx2 ? 0 : idx1 > idx2 ? 1 : -2;` |
| 18 | killed-by-functionaltest | `search_for_fuzzy_match` | src/nvim/fuzzy.c:642 [rel] `if (current_pos.lnum >= 1 && current_pos.lnum <= buf->b_ml.ml_line_count) {` -> `if (current_pos.lnum >= 1 && current_pos.lnum < buf->b_ml.ml_line_count) {` |
| 19 | survived | `fuzzy_match_str_compare` | src/nvim/fuzzy.c:450 [const] `return v1 > v2 ? -1 : 1;` -> `return v1 > v2 ? -1 : 2;` |
| 20 | survived | `fuzzy_match_func_compare` | src/nvim/fuzzy.c:483 [rel] `return v1 > v2 ? -1 : 1;` -> `return v1 >= v2 ? -1 : 1;` |
| 21 | killed-by-functionaltest | `fuzzy_match_func_compare` | src/nvim/fuzzy.c:480 [eq] `if (v1 == v2) {` -> `if (v1 != v2) {` |
| 22 | killed-by-functionaltest | `search_for_fuzzy_match` | src/nvim/fuzzy.c:642 [const] `if (current_pos.lnum >= 1 && current_pos.lnum <= buf->b_ml.ml_line_count) {` -> `if (current_pos.lnum >= 2 && current_pos.lnum <= buf->b_ml.ml_line_count) {` |
| 23 | survived | `fuzzy_match_str_in_line` | src/nvim/fuzzy.c:560 [logic] `if (str == NULL \|\| pat == NULL) {` -> `if (str == NULL && pat == NULL) {` |
| 24 | killed-by-functionaltest | `fuzzy_match_in_list` | src/nvim/fuzzy.c:337 [delete] `assert(li != NULL && TV_LIST_ITEM_TV(li)->vval.v_list != NULL);` -> `;  // [mutant: statement deleted]` |
| 25 | killed-by-functionaltest | `match_row` | src/nvim/fuzzy.c:859 [eq] `score_t gap_score = i == n - 1 ? SCORE_GAP_TRAILING : SCORE_GAP_INNER;` -> `score_t gap_score = i != n - 1 ? SCORE_GAP_TRAILING : SCORE_GAP_INNER;` |
| 26 | killed-by-functionaltest | `fuzzy_match` | src/nvim/fuzzy.c:138 [logic] `if (score > 0 && *outScore > INT_MAX - score) {` -> `if (score > 0 \|\| *outScore > INT_MAX - score) {` |
| 27 | killed-by-functionaltest (timeout) | `fuzzy_match_in_list` | src/nvim/fuzzy.c:326 [eq] `assert(li != NULL && TV_LIST_ITEM_TV(li)->vval.v_list != NULL);` -> `assert(li == NULL && TV_LIST_ITEM_TV(li)->vval.v_list != NULL);` |
| 28 | survived | `match_positions` | src/nvim/fuzzy.c:932 [const] `score_t *block = (score_t *)xmalloc(sizeof(score_t) * MATCH_MAX_LEN * (size_t)n * 2);` -> `score_t *block = (score_t *)xmalloc(sizeof(score_t) * MATCH_MAX_LEN * (size_t)n * 3);` |
| 29 | killed-by-functionaltest | `fuzzy_match_in_list` | src/nvim/fuzzy.c:274 [rel] `while (*p != NUL && j < FUZZY_MATCH_MAX_LEN) {` -> `while (*p != NUL && j <= FUZZY_MATCH_MAX_LEN) {` |
| 30 | killed-by-functionaltest | `match_positions` | src/nvim/fuzzy.c:962 [arith] `&& M[i][j] == D[i - 1][j - 1] + SCORE_MATCH_CONSECUTIVE;` -> `&& M[i][j] == D[i + 1][j - 1] + SCORE_MATCH_CONSECUTIVE;` |
| 31 | killed-by-oldtest | `do_fuzzymatch` | src/nvim/fuzzy.c:396 [eq] `if (di->di_tv.v_type != VAR_NUMBER) {` -> `if (di->di_tv.v_type == VAR_NUMBER) {` |
| 32 | survived | `match_positions` | src/nvim/fuzzy.c:900 [logic] `if (m > MATCH_MAX_LEN \|\| n > m) {` -> `if (m > MATCH_MAX_LEN && n > m) {` |
| 33 | killed-by-functionaltest | `match_positions` | src/nvim/fuzzy.c:948 [const] `for (int i = n - 1, j = m - 1; i >= 0; i--) {` -> `for (int i = n - 1, j = m - 2; i >= 0; i--) {` |
| 34 | killed-by-functionaltest | `fuzzy_match_str` | src/nvim/fuzzy.c:500 [eq] `if (str == NULL \|\| pat == NULL) {` -> `if (str == NULL \|\| pat != NULL) {` |
| 35 | killed-by-functionaltest (timeout) | `fuzzy_match_in_list` | src/nvim/fuzzy.c:330 [eq] `assert(items[i].lmatchpos != NULL);` -> `assert(items[i].lmatchpos == NULL);` |
| 36 | killed-by-functionaltest | `search_for_fuzzy_match` | src/nvim/fuzzy.c:651 [eq] `if (*ptr != NULL && **ptr != NUL) {` -> `if (*ptr == NULL && **ptr != NUL) {` |
| 37 | killed-by-functionaltest | `fuzzy_match` | src/nvim/fuzzy.c:114 [rel] `if (numMatches > maxMatches - pat_chars) {` -> `if (numMatches >= maxMatches - pat_chars) {` |
| 38 | killed-by-oldtest | `fuzzy_match` | src/nvim/fuzzy.c:127 [arith] `? (int)ceil(fzy_score * SCORE_SCALE - 0.5)` -> `? (int)ceil(fzy_score * SCORE_SCALE + 0.5)` |
| 39 | killed-by-functionaltest | `do_fuzzymatch` | src/nvim/fuzzy.c:415 [delete] `tv_list_append_list(rettv->vval.v_list, tv_list_alloc(kListLenUnknown));` -> `;  // [mutant: statement deleted]` |
| 40 | killed-by-oldtest | `match_row` | src/nvim/fuzzy.c:859 [const] `score_t gap_score = i == n - 1 ? SCORE_GAP_TRAILING : SCORE_GAP_INNER;` -> `score_t gap_score = i == n - 2 ? SCORE_GAP_TRAILING : SCORE_GAP_INNER;` |
