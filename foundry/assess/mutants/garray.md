# Mutation smoke test: `garray`

Base `4662f47c14`, seed 1, 11 mutants in tested functions: **10 killed, 1 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest | `ga_init` | src/nvim/garray.c:50 [delete] `ga_set_growsize(gap, growsize);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-unittest | `ga_concat_strings` | src/nvim/garray.c:160 [delete] `strcpy(s, strings[nelem - 1]);  // NOLINT(runtime/printf)` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `ga_grow` | src/nvim/garray.c:79 [delete] `WLOG("ga_growsize(%d) is less than 1", gap->ga_growsize);` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-unittest | `ga_remove_duplicate_strings` | src/nvim/garray.c:120 [arith] `for (int j = i + 1; j < gap->ga_len; j++) {` -> `for (int j = i - 1; j < gap->ga_len; j++) {` |
| 5 | killed-by-unittest | `ga_remove_duplicate_strings` | src/nvim/garray.c:115 [arith] `for (int i = gap->ga_len - 1; i > 0; i--) {` -> `for (int i = gap->ga_len + 1; i > 0; i--) {` |
| 6 | killed-by-functionaltest | `ga_grow` | src/nvim/garray.c:78 [rel] `if (gap->ga_growsize < 1) {` -> `if (gap->ga_growsize <= 1) {` |
| 7 | killed-by-unittest | `ga_remove_duplicate_strings` | src/nvim/garray.c:115 [rel] `for (int i = gap->ga_len - 1; i > 0; i--) {` -> `for (int i = gap->ga_len - 1; i >= 0; i--) {` |
| 8 | killed-by-functionaltest | `ga_append_via_ptr` | src/nvim/garray.c:215 [eq] `if ((int)item_size != gap->ga_itemsize) {` -> `if ((int)item_size == gap->ga_itemsize) {` |
| 9 | killed-by-unittest (timeout) | `ga_concat_strings` | src/nvim/garray.c:142 [eq] `if (nelem == 0) {` -> `if (nelem != 0) {` |
| 10 | killed-by-unittest | `ga_remove_duplicate_strings` | src/nvim/garray.c:116 [const] `if (path_equal(fnames[i - 1], fnames[i], kPathCmpLiteral)) {` -> `if (path_equal(fnames[i - 2], fnames[i], kPathCmpLiteral)) {` |
| 11 | killed-by-functionaltest | `ga_set_growsize` | src/nvim/garray.c:60 [delete] `WLOG("trying to set an invalid ga_growsize: %d", growsize);` -> `;  // [mutant: statement deleted]` |
