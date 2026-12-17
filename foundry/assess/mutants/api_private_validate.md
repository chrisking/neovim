# Mutation smoke test: `api/private/validate`

Base `4662f47c14`, seed 1, 8 mutants in tested functions: **7 killed, 1 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `check_string_array` | src/nvim/api/private/validate.c:86 [eq] `if (arr.items[i].type != kObjectTypeString) {` -> `if (arr.items[i].type == kObjectTypeString) {` |
| 2 | killed-by-functionaltest | `check_string_array` | src/nvim/api/private/validate.c:99 [ret] `return true;` -> `return false;` |
| 3 | killed-by-functionaltest | `api_err_invalid` | src/nvim/api/private/validate.c:18 [eq] `if (val_s && val_s[0] == NUL) {` -> `if (val_s && val_s[0] != NUL) {` |
| 4 | survived | `check_string_array` | src/nvim/api/private/validate.c:95 [ret] `return false;` -> `return true;` |
| 5 | killed-by-functionaltest | `api_err_invalid` | src/nvim/api/private/validate.c:34 [delete] `api_set_error(err, errtype, quote_val ? "Invalid '%s': '%s'" : "Invalid '%s': %s", name, val_s);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `api_err_invalid` | src/nvim/api/private/validate.c:24 [eq] `if (val_s == NULL) {` -> `if (val_s != NULL) {` |
| 7 | killed-by-functionaltest | `api_err_required` | src/nvim/api/private/validate.c:66 [delete] `api_set_error(err, errtype, has_space ? "Required: %s" : "Required: '%s'", name);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `check_string_array` | src/nvim/api/private/validate.c:89 [ret] `return false;` -> `return true;` |
