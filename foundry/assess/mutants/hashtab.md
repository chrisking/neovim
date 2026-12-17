# Mutation smoke test: `hashtab`

Base `cc3d079abd`, 20 mutants in tested functions (from shards): **17 killed, 3 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest | `hash_hash` | src/nvim/hashtab.c:406 [eq] `if (hash == 0) {` -> `if (hash != 0) {` |
| 2 | killed-by-unittest | `hash_hash_len` | src/nvim/hashtab.c:437 [arith] `const uint8_t *end = (uint8_t *)key + len;` -> `const uint8_t *end = (uint8_t *)key - len;` |
| 3 | killed-by-unittest (timeout) | `hash_may_resize` | src/nvim/hashtab.c:359 [const] `hash_T newmask = newsize - 1;` -> `hash_T newmask = newsize - 2;` |
| 4 | killed-by-unittest (timeout) | `hash_may_resize` | src/nvim/hashtab.c:362 [rel] `for (hashitem_T *olditem = oldarray; todo > 0; olditem++) {` -> `for (hashitem_T *olditem = oldarray; todo >= 0; olditem++) {` |
| 5 | killed-by-unittest (timeout) | `hash_may_resize` | src/nvim/hashtab.c:277 [rel] `if (ht->ht_locked > 0) {` -> `if (ht->ht_locked >= 0) {` |
| 6 | killed-by-functionaltest | `hash_may_resize` | src/nvim/hashtab.c:340 [eq] `&& ht->ht_array == ht->ht_smallarray;` -> `&& ht->ht_array != ht->ht_smallarray;` |
| 7 | killed-by-unittest | `hash_lookup` | src/nvim/hashtab.c:132 [eq] `if (hi->hi_key == NULL) {` -> `if (hi->hi_key != NULL) {` |
| 8 | killed-by-functionaltest | `hash_clear` | src/nvim/hashtab.c:57 [delete] `xfree(ht->ht_array);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-unittest (timeout) | `hash_may_resize` | src/nvim/hashtab.c:359 [arith] `hash_T newmask = newsize - 1;` -> `hash_T newmask = newsize + 1;` |
| 10 | killed-by-functionaltest (timeout) | `hash_lookup` | src/nvim/hashtab.c:157 [const] `idx = 5 * idx + perturb + 1;` -> `idx = 5 * idx + perturb + 2;` |
| 11 | survived | `hash_may_resize` | src/nvim/hashtab.c:320 [arith] `minsize = (minitems * 3 + 1) / 2;` -> `minsize = (minitems * 3 - 1) / 2;` |
| 12 | survived | `hash_may_resize` | src/nvim/hashtab.c:333 [rel] `if (!newarray_is_small && newsize == oldsize && ht->ht_filled * 3 < oldsize * 2) {` -> `if (!newarray_is_small && newsize == oldsize && ht->ht_filled * 3 <= oldsize * 2) {` |
| 13 | killed-by-unittest (timeout) | `hash_may_resize` | src/nvim/hashtab.c:326 [rel] `newsize <<= 1;` -> `newsize << 1;` |
| 14 | killed-by-functionaltest | `hash_may_resize` | src/nvim/hashtab.c:293 [eq] `if (minitems == 0) {` -> `if (minitems != 0) {` |
| 15 | killed-by-functionaltest | `hash_clear_all` | src/nvim/hashtab.c:67 [rel] `for (hashitem_T *hi = ht->ht_array; todo > 0; hi++) {` -> `for (hashitem_T *hi = ht->ht_array; todo >= 0; hi++) {` |
| 16 | killed-by-unittest | `hash_lookup` | src/nvim/hashtab.c:137 [eq] `if (hi->hi_key == HI_KEY_REMOVED) {` -> `if (hi->hi_key != HI_KEY_REMOVED) {` |
| 17 | killed-by-functionaltest | `hash_may_resize` | src/nvim/hashtab.c:373 [arith] `newi = 5 * newi + perturb + 1;` -> `newi = 5 * newi - perturb + 1;` |
| 18 | survived | `hash_debug_results` | src/nvim/hashtab.c:184 [delete] `fprintf(stderr, "\r\n\r\n\r\n\r\n");` -> `;  // [mutant: statement deleted]` |
| 19 | killed-by-unittest | `hash_add` | src/nvim/hashtab.c:210 [ret] `return OK;` -> `return FAIL;` |
| 20 | killed-by-functionaltest | `hash_may_resize` | src/nvim/hashtab.c:326 [const] `newsize <<= 1;` -> `newsize <<= 2;` |
