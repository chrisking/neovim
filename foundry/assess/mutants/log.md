# Mutation smoke test: `log`

Base `843ae1e85a`, 38 mutants in tested functions (from shards): **26 killed, 10 survived**, 2 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `log_path_init` | src/nvim/log.c:91 [logic] `if (len >= size \|\| !log_try_create(log_file_path)) {` -> `if (len >= size && !log_try_create(log_file_path)) {` |
| 2 | killed-by-functionaltest | `log_try_create` | src/nvim/log.c:52 [eq] `if (log_file == NULL) {` -> `if (log_file != NULL) {` |
| 3 | survived | `v_do_log_to_file` | src/nvim/log.c:378 [ret] `return false;` -> `return true;` |
| 4 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:329 [const] `millis = (int)curtime.tv_usec / 1000;` -> `millis = (int)curtime.tv_usec / 1001;` |
| 5 | killed-by-functionaltest | `logmsg` | src/nvim/log.c:172 [delete] `log_lock();` -> `;  // [mutant: statement deleted]` |
| 6 | survived | `logmsg` | src/nvim/log.c:193 [delete] `fclose(log_file);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:377 [eq] `if (fflush(log_file) == EOF) {` -> `if (fflush(log_file) != EOF) {` |
| 8 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:349 [delete] `snprintf(name, sizeof(name), ui ? "ui/c/%s" : "c/%s", parent);  // "c/" = child of $NVIM.` -> `;  // [mutant: statement deleted]` |
| 9 | survived | `v_do_log_to_file` | src/nvim/log.c:381 [ret] `return true;` -> `return false;` |
| 10 | killed-by-functionaltest | `log_try_create` | src/nvim/log.c:53 [ret] `return false;` -> `return true;` |
| 11 | killed-by-functionaltest | `log_init` | src/nvim/log.c:114 [delete] `uv_mutex_init_recursive(&mutex);` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:314 [rel] `assert(log_level >= LOGLVL_DBG && log_level <= LOGLVL_ERR);` -> `assert(log_level >= LOGLVL_DBG && log_level < LOGLVL_ERR);` |
| 13 | survived | `do_log_to_file` | src/nvim/log.c:292 [delete] `va_start(args, fmt);` -> `;  // [mutant: statement deleted]` |
| 14 | survived | `log_path_init` | src/nvim/log.c:85 [delete] `XFREE_CLEAR(loghome);` -> `;  // [mutant: statement deleted]` |
| 15 | equivalent (identical object) | `logmsg` | src/nvim/log.c:166 [delete] `fprintf(stderr, "\n");` -> `;  // [mutant: statement deleted]` |
| 16 | killed-by-functionaltest | `log_path_init` | src/nvim/log.c:67 [const] `expand_env("$" ENV_LOGFILE, log_file_path, (int)size - 1);` -> `expand_env("$" ENV_LOGFILE, log_file_path, (int)size - 2);` |
| 17 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:350 [eq] `} else if (serv[0] != NUL) {` -> `} else if (serv[0] == NUL) {` |
| 18 | killed-by-functionaltest | `log_path_init` | src/nvim/log.c:99 [rel] `if (len >= size \|\| !log_try_create(log_file_path)) {` -> `if (len > size \|\| !log_try_create(log_file_path)) {` |
| 19 | killed-by-functionaltest | `logmsg` | src/nvim/log.c:187 [delete] `va_start(args, fmt);` -> `;  // [mutant: statement deleted]` |
| 20 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:338 [logic] `bool regen = ui \|\| name[0] == NUL \|\| name[0] == '?';` -> `bool regen = ui && name[0] == NUL \|\| name[0] == '?';` |
| 21 | survived | `logmsg` | src/nvim/log.c:192 [eq] `if (log_file != stderr && log_file != stdout) {` -> `if (log_file != stderr && log_file == stdout) {` |
| 22 | survived | `logmsg` | src/nvim/log.c:192 [eq] `if (log_file != stderr && log_file != stdout) {` -> `if (log_file == stderr && log_file != stdout) {` |
| 23 | survived | `v_do_log_to_file` | src/nvim/log.c:359 [logic] `int rv = (line_num == -1 \|\| func_name == NULL)` -> `int rv = (line_num == -1 && func_name == NULL)` |
| 24 | killed-by-functionaltest | `log_path_init` | src/nvim/log.c:94 [delete] `os_setenv(ENV_LOGFILE_WANT, log_file_path, true);` -> `;  // [mutant: statement deleted]` |
| 25 | killed-by-functionaltest | `log_path_init` | src/nvim/log.c:103 [delete] `os_setenv(ENV_LOGFILE, log_file_path, true);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest | `log_path_init` | src/nvim/log.c:67 [delete] `expand_env("$" ENV_LOGFILE, log_file_path, (int)size - 1);` -> `;  // [mutant: statement deleted]` |
| 27 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:338 [eq] `bool regen = ui \|\| name[0] == NUL \|\| name[0] == '?';` -> `bool regen = ui \|\| name[0] != NUL \|\| name[0] == '?';` |
| 28 | equivalent (identical object) | `logmsg` | src/nvim/log.c:168 [delete] `abort();` -> `;  // [mutant: statement deleted]` |
| 29 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:318 [eq] `if (os_localtime(&local_time) == NULL) {` -> `if (os_localtime(&local_time) != NULL) {` |
| 30 | killed-by-functionaltest | `logmsg` | src/nvim/log.c:176 [delete] `msg_schedule_semsg("E5430: %s:%d: recursive log!", func_name ? func_name : context, line_num);` -> `;  // [mutant: statement deleted]` |
| 31 | killed-by-functionaltest | `logmsg` | src/nvim/log.c:180 [ret] `return false;` -> `return true;` |
| 32 | survived | `v_do_log_to_file` | src/nvim/log.c:372 [ret] `return false;` -> `return true;` |
| 33 | killed-by-functionaltest | `logmsg` | src/nvim/log.c:152 [rel] `if (log_level < g_min_log_level) {` -> `if (log_level <= g_min_log_level) {` |
| 34 | survived | `v_do_log_to_file` | src/nvim/log.c:359 [const] `int rv = (line_num == -1 \|\| func_name == NULL)` -> `int rv = (line_num == -2 \|\| func_name == NULL)` |
| 35 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:375 [delete] `fputc('\n', log_file);` -> `;  // [mutant: statement deleted]` |
| 36 | killed-by-functionaltest | `log_try_create` | src/nvim/log.c:56 [ret] `return true;` -> `return false;` |
| 37 | killed-by-functionaltest | `log_path_init` | src/nvim/log.c:71 [eq] `\|\| log_file_path[0] == NUL` -> `\|\| log_file_path[0] != NUL` |
| 38 | killed-by-functionaltest | `v_do_log_to_file` | src/nvim/log.c:359 [eq] `int rv = (line_num == -1 \|\| func_name == NULL)` -> `int rv = (line_num != -1 \|\| func_name == NULL)` |
