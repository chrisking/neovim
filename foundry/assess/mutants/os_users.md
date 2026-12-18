# Mutation smoke test: `os/users`

Base `843ae1e85a`, seed 1, 11 mutants in tested functions: **8 killed, 0 survived**, 3 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest | `add_user` | src/nvim/os/users.c:39 [eq] `if (user_copy == NULL \|\| *user_copy == NUL) {` -> `if (user_copy != NULL \|\| *user_copy == NUL) {` |
| 2 | killed-by-unittest | `os_get_uname` | src/nvim/os/users.c:157 [delete] `snprintf(s, len, "%d", (int)uid);` -> `;  // [mutant: statement deleted]` |
| 3 | killed-by-functionaltest | `os_get_usernames` | src/nvim/os/users.c:61 [delete] `setpwent();` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-functionaltest | `os_get_usernames` | src/nvim/os/users.c:101 [rel] `for (i = 0; i < users->ga_len; i++) {` -> `for (i = 0; i <= users->ga_len; i++) {` |
| 5 | equivalent (identical object) | `os_get_usernames` | src/nvim/os/users.c:78 [delete] `semsg("utf16_to_utf8 failed: %d", conversion_result);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `os_get_usernames` | src/nvim/os/users.c:55 [const] `ga_init(users, sizeof(char *), 20);` -> `ga_init(users, sizeof(char *), 21);` |
| 7 | equivalent (identical object) | `os_get_usernames` | src/nvim/os/users.c:77 [eq] `if (conversion_result != 0) {` -> `if (conversion_result == 0) {` |
| 8 | killed-by-functionaltest | `match_user` | src/nvim/os/users.c:226 [eq] `if (strcmp(((char **)ga_users.ga_data)[i], name) == 0) {` -> `if (strcmp(((char **)ga_users.ga_data)[i], name) != 0) {` |
| 9 | equivalent (identical object) | `os_get_usernames` | src/nvim/os/users.c:73 [eq] `&nusers, &ntotal, NULL) == NERR_Success) {` -> `&nusers, &ntotal, NULL) != NERR_Success) {` |
| 10 | killed-by-functionaltest | `os_get_usernames` | src/nvim/os/users.c:113 [delete] `add_user(users, pw->pw_name, true);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `os_get_usernames` | src/nvim/os/users.c:98 [eq] `if (user_env != NULL && *user_env != NUL) {` -> `if (user_env == NULL && *user_env != NUL) {` |
