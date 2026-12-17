# Mutation smoke test: `lua/base64`

Base `4662f47c14`, seed 1, 8 mutants in tested functions: **6 killed, 2 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `luaopen_base64` | src/nvim/lua/base64.c:67 [delete] `luaL_register(L, NULL, base64_functions);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `nlua_base64_encode` | src/nvim/lua/base64.c:30 [const] `return 1;` -> `return 2;` |
| 3 | survived | `nlua_base64_encode` | src/nvim/lua/base64.c:28 [delete] `xfree((void *)ret);` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-functionaltest | `nlua_base64_decode` | src/nvim/lua/base64.c:55 [const] `return 1;` -> `return 2;` |
| 5 | killed-by-functionaltest | `nlua_base64_encode` | src/nvim/lua/base64.c:14 [const] `if (lua_gettop(L) < 1) {` -> `if (lua_gettop(L) < 2) {` |
| 6 | killed-by-functionaltest | `nlua_base64_encode` | src/nvim/lua/base64.c:19 [delete] `luaL_argerror(L, 1, "expected string");` -> `;  // [mutant: statement deleted]` |
| 7 | survived | `luaopen_base64` | src/nvim/lua/base64.c:68 [const] `return 1;` -> `return 2;` |
| 8 | killed-by-functionaltest | `nlua_base64_decode` | src/nvim/lua/base64.c:48 [eq] `if (ret == NULL) {` -> `if (ret != NULL) {` |
