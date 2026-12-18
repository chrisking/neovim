# Mutation smoke test: `os/env`

Base `67ec3e45f0`, 40 mutants in tested functions (from shards): **30 killed, 10 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest (timeout) | `home_replace` | src/nvim/os/env.c:1136 [eq] `while ((*src == ' ' \|\| *src == ',') && --dstlen > 0) {` -> `while ((*src != ' ' \|\| *src == ',') && --dstlen > 0) {` |
| 2 | killed-by-functionaltest | `init_homedir` | src/nvim/os/env.c:436 [delete] `xfree(homedir);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `init_homedir` | src/nvim/os/env.c:456 [eq] `if (os_buf[0] != NUL) {` -> `if (os_buf[0] == NUL) {` |
| 4 | killed-by-unittest | `vim_env_iter_rev` | src/nvim/os/env.c:862 [arith] `varend = val + strlen(val) - 1;` -> `varend = val - strlen(val) - 1;` |
| 5 | survived | `init_homedir` | src/nvim/os/env.c:477 [eq] `if (*exp != NUL && strlen(exp) + strlen(p) < MAXPATHL) {` -> `if (*exp == NUL && strlen(exp) + strlen(p) < MAXPATHL) {` |
| 6 | killed-by-functionaltest | `init_homedir` | src/nvim/os/env.c:501 [eq] `if (var != NULL && os_realpath(var, IObuff, IOSIZE) != NULL) {` -> `if (var == NULL && os_realpath(var, IObuff, IOSIZE) != NULL) {` |
| 7 | killed-by-functionaltest | `init_homedir` | src/nvim/os/env.c:470 [eq] `if (var != NULL && *var == '%') {` -> `if (var != NULL && *var != '%') {` |
| 8 | survived | `home_replace` | src/nvim/os/env.c:1109 [rel] `if (--dstlen > 0) {` -> `if (--dstlen >= 0) {` |
| 9 | killed-by-functionaltest | `os_get_hostname` | src/nvim/os/env.c:383 [eq] `if (GetComputerNameW(host_utf16, &host_wsize) == 0) {` -> `if (GetComputerNameW(host_utf16, &host_wsize) != 0) {` |
| 10 | killed-by-unittest | `os_env_exists` | src/nvim/os/env.c:206 [logic] `return ((r == 0 && (!nonempty \|\| size > 0)) \|\| r == UV_ENOBUFS);` -> `return ((r == 0 && (!nonempty \|\| size > 0)) && r == UV_ENOBUFS);` |
| 11 | killed-by-functionaltest | `os_getenvname_at_index` | src/nvim/os/env.c:306 [delete] `assert(len > 0);` -> `;  // [mutant: statement deleted]` |
| 12 | survived | `os_getenvname_at_index` | src/nvim/os/env.c:304 [delete] `assert(end != NULL);` -> `;  // [mutant: statement deleted]` |
| 13 | killed-by-functionaltest | `env_name_len` | src/nvim/os/env.c:84 [rel] `if ((uint8_t)(*s) < 0x80) {` -> `if ((uint8_t)(*s) <= 0x80) {` |
| 14 | killed-by-unittest (timeout) | `expand_env_esc` | src/nvim/os/env.c:602 [logic] `while (*src && dstlen > 0) {` -> `while (*src \|\| dstlen > 0) {` |
| 15 | killed-by-unittest | `expand_env_esc` | src/nvim/os/env.c:698 [logic] `if (esc_chars != NULL && var != NULL && strpbrk(var, esc_chars) != NULL) {` -> `if (esc_chars != NULL \|\| var != NULL && strpbrk(var, esc_chars) != NULL) {` |
| 16 | killed-by-functionaltest | `home_replace` | src/nvim/os/env.c:1077 [eq] `assert(homedir_env_mod != homedir_env);` -> `assert(homedir_env_mod == homedir_env);` |
| 17 | killed-by-functionaltest | `expand_env_esc` | src/nvim/os/env.c:710 [const] `if ((size_t)c + strlen(tail) + 1 < (unsigned)dstlen) {` -> `if ((size_t)c + strlen(tail) + 2 < (unsigned)dstlen) {` |
| 18 | killed-by-unittest | `os_getenv_buf` | src/nvim/os/env.c:162 [eq] `assert(r != UV_EINVAL);` -> `assert(r == UV_EINVAL);` |
| 19 | survived | `remove_tail` | src/nvim/os/env.c:802 [arith] `char *new_tail = pend - len - 1;` -> `char *new_tail = pend + len - 1;` |
| 20 | killed-by-unittest | `expand_env_esc` | src/nvim/os/env.c:650 [eq] `if (src[1] == '{' && *tail != '}') {` -> `if (src[1] != '{' && *tail != '}') {` |
| 21 | killed-by-unittest | `os_getenv_buf` | src/nvim/os/env.c:157 [eq] `if (r == 0 && size != 0 && e[0] != NUL) {` -> `if (r != 0 && size != 0 && e[0] != NUL) {` |
| 22 | survived | `os_uv_homedir` | src/nvim/os/env.c:525 [rel] `if (ret_value == 0 && homedir_size < MAXPATHL) {` -> `if (ret_value == 0 && homedir_size <= MAXPATHL) {` |
| 23 | survived | `os_getenv_buf` | src/nvim/os/env.c:164 [logic] `if (r != 0 \|\| size == 0 \|\| buf[0] == NUL) {` -> `if (r != 0 \|\| size == 0 && buf[0] == NUL) {` |
| 24 | survived | `expand_env_esc` | src/nvim/os/env.c:630 [const] `int c = dstlen - 1;` -> `int c = dstlen - 2;` |
| 25 | killed-by-unittest | `vim_env_iter_rev` | src/nvim/os/env.c:873 [arith] `return colon - 1;` -> `return colon + 1;` |
| 26 | killed-by-functionaltest | `vim_getenv` | src/nvim/os/env.c:975 [logic] `if (vim_path_end > vim_path && after_pathsep(vim_path, vim_path_end)) {` -> `if (vim_path_end > vim_path \|\| after_pathsep(vim_path, vim_path_end)) {` |
| 27 | killed-by-functionaltest | `expand_env_esc` | src/nvim/os/env.c:686 [const] `: os_get_userdir(dst + 1);` -> `: os_get_userdir(dst + 2);` |
| 28 | survived | `vim_getenv` | src/nvim/os/env.c:938 [delete] `xfree(kos_env_path);` -> `;  // [mutant: statement deleted]` |
| 29 | killed-by-functionaltest | `os_getenv` | src/nvim/os/env.c:132 [delete] `assert(r != UV_EINVAL);` -> `;  // [mutant: statement deleted]` |
| 30 | killed-by-unittest | `expand_env_esc` | src/nvim/os/env.c:671 [const] `tail = src + 1;` -> `tail = src + 2;` |
| 31 | killed-by-functionaltest | `os_env_exists` | src/nvim/os/env.c:203 [logic] `if (r != 0 && r != UV_ENOENT && r != UV_ENOBUFS) {` -> `if (r != 0 \|\| r != UV_ENOENT && r != UV_ENOBUFS) {` |
| 32 | killed-by-functionaltest | `vim_getenv` | src/nvim/os/env.c:1009 [const] `os_setenv("VIMRUNTIME", vim_path, 1);` -> `os_setenv("VIMRUNTIME", vim_path, 2);` |
| 33 | killed-by-oldtest | `vim_getenv` | src/nvim/os/env.c:947 [eq] `if (p_hf != NULL && vim_strchr(p_hf, '$') == NULL) {` -> `if (p_hf == NULL && vim_strchr(p_hf, '$') == NULL) {` |
| 34 | survived | `vim_unsetenv_ext` | src/nvim/os/env.c:1272 [eq] `} else if (STRICMP(var, "VIMRUNTIME") == 0) {` -> `} else if (STRICMP(var, "VIMRUNTIME") != 0) {` |
| 35 | killed-by-functionaltest | `os_getenv_buf` | src/nvim/os/env.c:160 [delete] `xfree(e);` -> `;  // [mutant: statement deleted]` |
| 36 | killed-by-functionaltest | `init_homedir` | src/nvim/os/env.c:463 [eq] `if (var == NULL) {` -> `if (var != NULL) {` |
| 37 | killed-by-unittest | `expand_env_esc` | src/nvim/os/env.c:636 [logic] `while (c-- > 0 && *tail != NUL && *tail != '}') {` -> `while (c-- > 0 \|\| *tail != NUL && *tail != '}') {` |
| 38 | killed-by-unittest | `expand_env_esc` | src/nvim/os/env.c:650 [logic] `if (src[1] == '{' && *tail != '}') {` -> `if (src[1] == '{' \|\| *tail != '}') {` |
| 39 | killed-by-functionaltest | `init_homedir` | src/nvim/os/env.c:506 [eq] `if ((var == NULL \|\| *var == NUL)` -> `if ((var != NULL \|\| *var == NUL)` |
| 40 | killed-by-functionaltest (timeout) | `home_replace` | src/nvim/os/env.c:1129 [logic] `while (*src && (one \|\| (*src != ',' && *src != ' ')) && --dstlen > 0) {` -> `while (*src && (one && (*src != ',' && *src != ' ')) && --dstlen > 0) {` |
