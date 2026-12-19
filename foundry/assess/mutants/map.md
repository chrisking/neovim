# Mutation smoke test: `map`

Base `b58be8eb3a`, seed 1, 15 mutants in tested functions: **6 killed, 7 survived**, 2 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `mh_realloc` | src/nvim/map.c:145 [arith] `h->upper_bound = (uint32_t)(h->n_buckets * UPPER_FILL + 0.5);` -> `h->upper_bound = (uint32_t)(h->n_buckets * UPPER_FILL - 0.5);` |
| 2 | killed-by-functionaltest | `hash_HlEntry` | src/nvim/map.c:104 [const] `h = (h << 5) - h + data[i];` -> `h = (h << 6) - h + data[i];` |
| 3 | equivalent (identical object) | `hash_path_t` | src/nvim/map.c:62 [logic] `if (ASCII_ISALPHA(*p) && p[1] == ':') {` -> `if (ASCII_ISALPHA(*p) \|\| p[1] == ':') {` |
| 4 | survived | `mh_realloc` | src/nvim/map.c:139 [rel] `uint32_t n_buckets = n_min_buckets < 16 ? 16 : n_min_buckets;` -> `uint32_t n_buckets = n_min_buckets <= 16 ? 16 : n_min_buckets;` |
| 5 | killed-by-functionaltest | `equal_path_t` | src/nvim/map.c:96 [eq] `return path_cmp(ic, a, b, MAXPATHL) == 0;` -> `return path_cmp(ic, a, b, MAXPATHL) != 0;` |
| 6 | killed-by-functionaltest | `hash_ColorKey` | src/nvim/map.c:119 [const] `h = (h << 5) - h + data[i];` -> `h = (h << 6) - h + data[i];` |
| 7 | killed-by-functionaltest | `equal_HlEntry` | src/nvim/map.c:111 [eq] `return memcmp(&ae1, &ae2, sizeof(ae1)) == 0;` -> `return memcmp(&ae1, &ae2, sizeof(ae1)) != 0;` |
| 8 | survived | `equal_path_t` | src/nvim/map.c:89 [logic] `if (a == NULL \|\| b == NULL) {` -> `if (a == NULL && b == NULL) {` |
| 9 | killed-by-unittest | `mh_realloc` | src/nvim/map.c:140 [delete] `roundup32(n_buckets);` -> `;  // [mutant: statement deleted]` |
| 10 | survived | `hash_path_t` | src/nvim/map.c:75 [logic] `&& !vim_ispathsep(p[-1])) {` -> `\|\| !vim_ispathsep(p[-1])) {` |
| 11 | survived | `hash_path_t` | src/nvim/map.c:75 [const] `&& !vim_ispathsep(p[-1])) {` -> `&& !vim_ispathsep(p[-2])) {` |
| 12 | killed-by-functionaltest | `equal_path_t` | src/nvim/map.c:90 [ret] `return false;` -> `return true;` |
| 13 | survived | `hash_path_t` | src/nvim/map.c:73 [eq] `&& p[1] == NUL` -> `&& p[1] != NUL` |
| 14 | equivalent (identical object) | `hash_path_t` | src/nvim/map.c:62 [eq] `if (ASCII_ISALPHA(*p) && p[1] == ':') {` -> `if (ASCII_ISALPHA(*p) && p[1] != ':') {` |
| 15 | survived | `hash_path_t` | src/nvim/map.c:74 [logic] `&& start != p` -> `\|\| start != p` |
