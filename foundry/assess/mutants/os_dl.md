# Mutation smoke test: `os/dl`

Base `843ae1e85a`, seed 1, 8 mutants in tested functions: **4 killed, 4 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `os_libcall` | src/nvim/os/dl.c:59 [delete] `uv_dlclose(&lib);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `os_libcall` | src/nvim/os/dl.c:83 [delete] `uv_dlclose(&lib);` -> `;  // [mutant: statement deleted]` |
| 3 | killed-by-oldtest | `os_libcall` | src/nvim/os/dl.c:85 [ret] `return true;` -> `return false;` |
| 4 | killed-by-oldtest | `os_libcall` | src/nvim/os/dl.c:60 [ret] `return false;` -> `return true;` |
| 5 | survived | `os_libcall` | src/nvim/os/dl.c:58 [delete] `semsg(_("dlerror = \"%s\""), uv_dlerror(&lib));` -> `;  // [mutant: statement deleted]` |
| 6 | survived | `os_libcall` | src/nvim/os/dl.c:51 [delete] `uv_dlclose(&lib);` -> `;  // [mutant: statement deleted]` |
| 7 | survived | `os_libcall` | src/nvim/os/dl.c:42 [logic] `if (!libname \|\| !funcname) {` -> `if (!libname && !funcname) {` |
| 8 | killed-by-oldtest | `os_libcall` | src/nvim/os/dl.c:52 [ret] `return false;` -> `return true;` |
