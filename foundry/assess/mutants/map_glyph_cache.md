# Mutation smoke test: `map_glyph_cache`

Base `b58be8eb3a`, seed 1, 10 mutants in tested functions: **7 killed, 3 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest | `mh_put_glyph` | src/nvim/map_glyph_cache.c:100 [arith] `set->keys[pos + key.size] = NUL;` -> `set->keys[pos - key.size] = NUL;` |
| 2 | killed-by-unittest | `mh_put_glyph` | src/nvim/map_glyph_cache.c:105 [const] `uint32_t pos = h->hash[idx] - 1;` -> `uint32_t pos = h->hash[idx] - 2;` |
| 3 | survived | `mh_rehash_glyph` | src/nvim/map_glyph_cache.c:68 [const] `set->h.hash[idx] = k + 1;` -> `set->h.hash[idx] = k + 2;` |
| 4 | survived | `mh_rehash_glyph` | src/nvim/map_glyph_cache.c:68 [arith] `set->h.hash[idx] = k + 1;` -> `set->h.hash[idx] = k - 1;` |
| 5 | killed-by-unittest | `mh_put_glyph` | src/nvim/map_glyph_cache.c:99 [delete] `memcpy(&set->keys[pos], key.data, key.size);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-unittest | `mh_find_bucket_glyph` | src/nvim/map_glyph_cache.c:25 [const] `uint32_t mask = h->n_buckets - 1;` -> `uint32_t mask = h->n_buckets - 2;` |
| 7 | survived | `mh_find_bucket_glyph` | src/nvim/map_glyph_cache.c:40 [delete] `abort();` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `mh_put_glyph` | src/nvim/map_glyph_cache.c:106 [delete] `assert(equal_String(cstr_as_string(&set->keys[pos]), key));` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest | `mh_put_glyph` | src/nvim/map_glyph_cache.c:92 [rel] `if (h->n_keys > h->keys_capacity) {` -> `if (h->n_keys >= h->keys_capacity) {` |
| 10 | killed-by-unittest | `mh_put_glyph` | src/nvim/map_glyph_cache.c:79 [arith] `mh_realloc(h, h->n_buckets + 1);` -> `mh_realloc(h, h->n_buckets - 1);` |
