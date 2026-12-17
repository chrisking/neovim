# Mutation smoke test: `arabic`

Base `4662f47c14`, 17 mutants in tested functions (from shards): **15 killed, 2 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `A_is_valid` | src/nvim/arabic.c:289 [eq] `return (A_is_ok(c) && c != a_HAMZA);` -> `return (A_is_ok(c) && c == a_HAMZA);` |
| 2 | killed-by-functionaltest | `can_join` | src/nvim/arabic.c:240 [logic] `return a1 && a2 && (a1->initial \|\| a1->medial) && (a2->final \|\| a2->medial);` -> `return a1 && a2 && (a1->initial \|\| a1->medial) && (a2->final && a2->medial);` |
| 3 | killed-by-functionaltest | `arabic_shape` | src/nvim/arabic.c:310 [logic] `if (A_is_valid(prev_c) && can_join(prev_c, a_LAM) && !prev_laa) {` -> `if (A_is_valid(prev_c) \|\| can_join(prev_c, a_LAM) && !prev_laa) {` |
| 4 | killed-by-functionaltest (timeout) | `find_achar` | src/nvim/arabic.c:178 [arith] `l = m + 1;` -> `l = m - 1;` |
| 5 | killed-by-functionaltest | `can_join` | src/nvim/arabic.c:240 [logic] `return a1 && a2 && (a1->initial \|\| a1->medial) && (a2->final \|\| a2->medial);` -> `return a1 \|\| a2 && (a1->initial \|\| a1->medial) && (a2->final \|\| a2->medial);` |
| 6 | killed-by-functionaltest | `can_join` | src/nvim/arabic.c:240 [logic] `return a1 && a2 && (a1->initial \|\| a1->medial) && (a2->final \|\| a2->medial);` -> `return a1 && a2 && (a1->initial \|\| a1->medial) \|\| (a2->final \|\| a2->medial);` |
| 7 | killed-by-functionaltest | `arabic_shape` | src/nvim/arabic.c:319 [logic] `int backward_combine = !prev_laa && can_join(prev_c, c);` -> `int backward_combine = !prev_laa \|\| can_join(prev_c, c);` |
| 8 | killed-by-unittest | `arabic_combine` | src/nvim/arabic.c:269 [ret] `return false;` -> `return true;` |
| 9 | killed-by-unittest | `arabic_combine` | src/nvim/arabic.c:266 [eq] `if (one == a_LAM) {` -> `if (one != a_LAM) {` |
| 10 | killed-by-oldtest | `arabic_maycombine` | src/nvim/arabic.c:251 [logic] `\|\| two == a_ALEF_HAMZA_BELOW` -> `&& two == a_ALEF_HAMZA_BELOW` |
| 11 | survived | `can_join` | src/nvim/arabic.c:240 [logic] `return a1 && a2 && (a1->initial \|\| a1->medial) && (a2->final \|\| a2->medial);` -> `return a1 && a2 && (a1->initial && a1->medial) && (a2->final \|\| a2->medial);` |
| 12 | killed-by-functionaltest (timeout) | `find_achar` | src/nvim/arabic.c:171 [arith] `int m = (h + l) / 2;` -> `int m = (h - l) / 2;` |
| 13 | survived | `find_achar` | src/nvim/arabic.c:175 [rel] `if ((unsigned)c < achars[m].c) {` -> `if ((unsigned)c <= achars[m].c) {` |
| 14 | killed-by-functionaltest | `arabic_maycombine` | src/nvim/arabic.c:251 [eq] `\|\| two == a_ALEF_HAMZA_BELOW` -> `\|\| two != a_ALEF_HAMZA_BELOW` |
| 15 | killed-by-unittest | `arabic_maycombine` | src/nvim/arabic.c:252 [logic] `\|\| two == a_ALEF;` -> `&& two == a_ALEF;` |
| 16 | killed-by-functionaltest | `arabic_maycombine` | src/nvim/arabic.c:249 [eq] `return two == a_ALEF_MADDA` -> `return two != a_ALEF_MADDA` |
| 17 | killed-by-functionaltest (timeout) | `find_achar` | src/nvim/arabic.c:170 [rel] `while (l < h) {` -> `while (l <= h) {` |
