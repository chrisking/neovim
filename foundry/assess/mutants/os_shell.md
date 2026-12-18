# Mutation smoke test: `os/shell`

Base `67ec3e45f0`, 40 mutants in tested functions (from shards): **27 killed, 13 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `get_cmd_output` | src/nvim/os/shell.c:806 [delete] `fclose(fd);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:504 [logic] `\|\| shell_style == STYLE_VIMGLOB \|\| shell_style == STYLE_GLOBSTAR) {` -> `\|\| shell_style == STYLE_VIMGLOB && shell_style == STYLE_GLOBSTAR) {` |
| 3 | killed-by-oldtest | `get_cmd_output` | src/nvim/os/shell.c:790 [delete] `call_shell(command, kShellOptDoOut \| kShellOptExpand \| flags, NULL);` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:423 [delete] `xfree(tempname);` -> `;  // [mutant: statement deleted]` |
| 5 | survived | `get_cmd_output` | src/nvim/os/shell.c:816 [delete] `semsg(_(e_cant_read_file_str), tempname);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `write_output` | src/nvim/os/shell.c:1262 [arith] `if (output[off] == CAR && output[off + 1] == NL && !curbuf->b_p_bin) {` -> `if (output[off] == CAR && output[off - 1] == NL && !curbuf->b_p_bin) {` |
| 7 | survived | `os_expand_wildcards` | src/nvim/os/shell.c:477 [logic] `if (*p == NUL \|\| (*p == ' ' && check_spaces)) {       // count entry` -> `if (*p == NUL && (*p == ' ' && check_spaces)) {       // count entry` |
| 8 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:442 [eq] `while (*p != '\n' && *p != NUL) {` -> `while (*p == '\n' && *p != NUL) {` |
| 9 | survived | `os_expand_wildcards` | src/nvim/os/shell.c:194 [const] `} else if ((len = strlen(p_sh)) >= 3) {` -> `} else if ((len = strlen(p_sh)) >= 4) {` |
| 10 | survived | `os_expand_wildcards` | src/nvim/os/shell.c:545 [delete] `add_pathsep(p);             // add '/' to a directory name` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `out_data_ring` | src/nvim/os/shell.c:1095 [eq] `assert(output != NULL \|\| (size == 0 \|\| size == SIZE_MAX));` -> `assert(output == NULL \|\| (size == 0 \|\| size == SIZE_MAX));` |
| 12 | survived | `os_expand_wildcards` | src/nvim/os/shell.c:369 [arith] `cmdline_row = Rows - 1;           // continue on last line` -> `cmdline_row = Rows + 1;           // continue on last line` |
| 13 | survived | `os_expand_wildcards` | src/nvim/os/shell.c:283 [delete] `strcat(command, sh_vimglob_func);` -> `;  // [mutant: statement deleted]` |
| 14 | survived | `do_os_system` | src/nvim/os/shell.c:916 [delete] `msg_outtrans(prog, 0, false);` -> `;  // [mutant: statement deleted]` |
| 15 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:538 [logic] `&& !os_can_exe((*file)[i], NULL, !(flags & EW_SHELLCMD))) {` -> `\|\| !os_can_exe((*file)[i], NULL, !(flags & EW_SHELLCMD))) {` |
| 16 | killed-by-functionaltest | `os_call_shell` | src/nvim/os/shell.c:703 [delete] `msg_ext_no_fast();` -> `;  // [mutant: statement deleted]` |
| 17 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:524 [rel] `for (j = 0, i = 0; i < *num_file; i++) {` -> `for (j = 0, i = 0; i <= *num_file; i++) {` |
| 18 | killed-by-unittest | `shell_argv_to_str` | src/nvim/os/shell.c:628 [const] `const size_t maxsize = (256 * sizeof(*rv));` -> `const size_t maxsize = (257 * sizeof(*rv));` |
| 19 | killed-by-functionaltest | `os_call_shell` | src/nvim/os/shell.c:694 [delete] `kv_destroy(input);` -> `;  // [mutant: statement deleted]` |
| 20 | survived | `do_os_system` | src/nvim/os/shell.c:883 [logic] `bool has_input = (input != NULL && len > 0);` -> `bool has_input = (input != NULL \|\| len > 0);` |
| 21 | killed-by-oldtest | `os_expand_wildcards` | src/nvim/os/shell.c:223 [eq] `for (j = 0; pat[i][j] != NUL; j++) {` -> `for (j = 0; pat[i][j] == NUL; j++) {` |
| 22 | killed-by-functionaltest | `do_os_system` | src/nvim/os/shell.c:970 [delete] `ui_busy_stop();` -> `;  // [mutant: statement deleted]` |
| 23 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:268 [eq] `if (shell_style == STYLE_GLOB) {` -> `if (shell_style != STYLE_GLOB) {` |
| 24 | survived | `out_data_decide_throttle` | src/nvim/os/shell.c:1052 [rel] `if (since < (visit * (NS_PER_SEC / 10))) {` -> `if (since <= (visit * (NS_PER_SEC / 10))) {` |
| 25 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:279 [delete] `strcat(command, "glob >");` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:302 [eq] `for (j = 0; pat[i][j] != NUL; j++) {` -> `for (j = 0; pat[i][j] == NUL; j++) {` |
| 27 | killed-by-functionaltest | `out_data_ring` | src/nvim/os/shell.c:1095 [eq] `assert(output != NULL \|\| (size == 0 \|\| size == SIZE_MAX));` -> `assert(output != NULL \|\| (size == 0 \|\| size != SIZE_MAX));` |
| 28 | killed-by-functionaltest | `os_call_shell` | src/nvim/os/shell.c:705 [delete] `msg_putchar('\n');` -> `;  // [mutant: statement deleted]` |
| 29 | survived | `os_expand_wildcards` | src/nvim/os/shell.c:197 [const] `} else if (strcmp(p_sh + len - 3, "zsh") == 0) {` -> `} else if (strcmp(p_sh + len - 4, "zsh") == 0) {` |
| 30 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:197 [arith] `} else if (strcmp(p_sh + len - 3, "zsh") == 0) {` -> `} else if (strcmp(p_sh + len + 3, "zsh") == 0) {` |
| 31 | killed-by-functionaltest | `out_data_decide_throttle` | src/nvim/os/shell.c:1066 [rel] `pulse_msg[2] = (tick > 2) ? '.' : ' ';` -> `pulse_msg[2] = (tick >= 2) ? '.' : ' ';` |
| 32 | killed-by-unittest (timeout) | `shell_write_cb` | src/nvim/os/shell.c:1313 [delete] `stream_may_close(stream);` -> `;  // [mutant: statement deleted]` |
| 33 | killed-by-functionaltest | `do_os_system` | src/nvim/os/shell.c:881 [delete] `out_data_decide_throttle(0);  // Initialize throttle decider.` -> `;  // [mutant: statement deleted]` |
| 34 | survived | `os_expand_wildcards` | src/nvim/os/shell.c:316 [logic] `&& ((flags & EW_KEEPDOLLAR) == 0 \|\| pat[i][j] != '$')` -> `&& ((flags & EW_KEEPDOLLAR) == 0 && pat[i][j] != '$')` |
| 35 | killed-by-unittest | `do_os_system` | src/nvim/os/shell.c:929 [delete] `rstream_init(&proc->out);` -> `;  // [mutant: statement deleted]` |
| 36 | survived | `do_os_system` | src/nvim/os/shell.c:915 [delete] `msg_puts(": ");` -> `;  // [mutant: statement deleted]` |
| 37 | killed-by-functionaltest | `out_data_decide_throttle` | src/nvim/os/shell.c:1047 [ret] `return false;` -> `return true;` |
| 38 | killed-by-functionaltest | `get_cmd_output` | src/nvim/os/shell.c:780 [delete] `emsg(_(e_notmp));` -> `;  // [mutant: statement deleted]` |
| 39 | survived | `do_os_system` | src/nvim/os/shell.c:883 [rel] `bool has_input = (input != NULL && len > 0);` -> `bool has_input = (input != NULL && len >= 0);` |
| 40 | killed-by-functionaltest | `os_expand_wildcards` | src/nvim/os/shell.c:267 [delete] `STRCPY(command, "");` -> `;  // [mutant: statement deleted]` |
