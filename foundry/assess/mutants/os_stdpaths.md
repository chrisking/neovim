# Mutation smoke test: `os/stdpaths`

Base `843ae1e85a`, seed 1, 14 mutants in tested functions: **12 killed, 2 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `xdg_remove_duplicate` | src/nvim/os/stdpaths.c:134 [eq] `if (i == 0) {` -> `if (i != 0) {` |
| 2 | killed-by-functionaltest | `stdpaths_get_xdg_var` | src/nvim/os/stdpaths.c:192 [logic] `if ((idx == kXDGDataDirs \|\| idx == kXDGConfigDirs) && ret != NULL) {` -> `if ((idx == kXDGDataDirs && idx == kXDGConfigDirs) && ret != NULL) {` |
| 3 | killed-by-functionaltest | `appname_is_valid` | src/nvim/os/stdpaths.c:101 [ret] `return false;` -> `return true;` |
| 4 | survived | `get_appname` | src/nvim/os/stdpaths.c:83 [delete] `memchrsub(NameBuff, '\\', '-', sizeof(NameBuff));` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `stdpaths_user_state_subpath` | src/nvim/os/stdpaths.c:276 [arith] `ret = xrealloc(ret, newlen + 1);` -> `ret = xrealloc(ret, newlen - 1);` |
| 6 | killed-by-functionaltest | `stdpaths_get_xdg_var` | src/nvim/os/stdpaths.c:189 [const] `ret = xmemdupz(ret, len >= 2 ? len - 1 : 0);  // Trim trailing slash.` -> `ret = xmemdupz(ret, len >= 2 ? len - 2 : 0);  // Trim trailing slash.` |
| 7 | killed-by-functionaltest | `xdg_remove_duplicate` | src/nvim/os/stdpaths.c:135 [delete] `kv_printf(result, "%s", kv_A(data, i));` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `appname_is_valid` | src/nvim/os/stdpaths.c:96 [logic] `\|\| strequal(appname, "\\")` -> `&& strequal(appname, "\\")` |
| 9 | survived | `xdg_remove_duplicate` | src/nvim/os/stdpaths.c:141 [delete] `kv_destroy(data);` -> `;  // [mutant: statement deleted]` |
| 10 | killed-by-functionaltest | `appname_is_valid` | src/nvim/os/stdpaths.c:95 [logic] `\|\| strequal(appname, "/")` -> `&& strequal(appname, "/")` |
| 11 | killed-by-functionaltest | `get_appname` | src/nvim/os/stdpaths.c:82 [delete] `memchrsub(NameBuff, '/', '-', sizeof(NameBuff));` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-functionaltest | `stdpaths_get_xdg_var` | src/nvim/os/stdpaths.c:185 [eq] `if (ret == NULL) {` -> `if (ret != NULL) {` |
| 13 | killed-by-unittest | `appname_is_valid` | src/nvim/os/stdpaths.c:100 [eq] `\|\| strstr(appname, "../") != NULL) {` -> `\|\| strstr(appname, "../") == NULL) {` |
| 14 | killed-by-functionaltest | `stdpaths_user_state_subpath` | src/nvim/os/stdpaths.c:282 [logic] `while (numcommas && len > 0) {` -> `while (numcommas \|\| len > 0) {` |
