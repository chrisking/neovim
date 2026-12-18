# Mutation smoke test: `os/fs`

Base `67ec3e45f0`, 40 mutants in tested functions (from shards): **26 killed, 14 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `os_copy_xattr` | src/nvim/os/fs.c:867 [rel] `if (round == 0 && vallen > max_vallen) {` -> `if (round == 0 && vallen >= max_vallen) {` |
| 2 | survived | `is_executable_in_path` | src/nvim/os/fs.c:362 [const] `path = xmallocz(pathlen + 2);` -> `path = xmallocz(pathlen + 3);` |
| 3 | killed-by-functionaltest | `os_fileinfo2` | src/nvim/os/fs.c:1275 [const] `info->root_off = leading_slashes > 2 ? leading_slashes - 1 : 0;` -> `info->root_off = leading_slashes > 3 ? leading_slashes - 1 : 0;` |
| 4 | survived | `os_file_owned` | src/nvim/os/fs.c:926 [logic] `bool link_owned = os_fileinfo_link(fname, &finfo) && finfo.stat.st_uid == uid;` -> `bool link_owned = os_fileinfo_link(fname, &finfo) \|\| finfo.stat.st_uid == uid;` |
| 5 | killed-by-unittest | `os_write` | src/nvim/os/fs.c:704 [eq] `assert(size == 0);` -> `assert(size != 0);` |
| 6 | killed-by-functionaltest | `os_file_owned` | src/nvim/os/fs.c:925 [eq] `bool file_owned = os_fileinfo(fname, &finfo) && finfo.stat.st_uid == uid;` -> `bool file_owned = os_fileinfo(fname, &finfo) && finfo.stat.st_uid != uid;` |
| 7 | killed-by-oldtest | `os_fsetperm` | src/nvim/os/fs.c:809 [delete] `RUN_UV_FS_FUNC(r, uv_fs_fchmod, fd, perm, NULL);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest | `os_fopen` | src/nvim/os/fs.c:463 [eq] `assert(flags[1] == '+');` -> `assert(flags[1] != '+');` |
| 9 | killed-by-functionaltest | `os_can_exe` | src/nvim/os/fs.c:244 [logic] `if (!use_path \|\| gettail_dir(name) != name) {` -> `if (!use_path && gettail_dir(name) != name) {` |
| 10 | survived | `os_set_cloexec` | src/nvim/os/fs.c:503 [delete] `ELOG("Failed to set CLOEXEC on descriptor %d: %s", fd, strerror(e));` -> `;  // [mutant: statement deleted]` |
| 11 | survived | `os_readv` | src/nvim/os/fs.c:658 [rel] `while (read_bytes < toread && iov_size && !*ret_eof) {` -> `while (read_bytes <= toread && iov_size && !*ret_eof) {` |
| 12 | killed-by-functionaltest | `os_file_mkdir` | src/nvim/os/fs.c:1112 [const] `char *last_char = tail + strlen(tail) - 1;` -> `char *last_char = tail + strlen(tail) - 2;` |
| 13 | killed-by-functionaltest | `os_readv` | src/nvim/os/fs.c:681 [logic] `} else if (error == UV_EINTR \|\| error == UV_EAGAIN) {` -> `} else if (error == UV_EINTR && error == UV_EAGAIN) {` |
| 14 | survived | `os_copy_xattr` | src/nvim/os/fs.c:880 [arith] `val = xmalloc((size_t)max_vallen + 1);` -> `val = xmalloc((size_t)max_vallen - 1);` |
| 15 | killed-by-unittest | `os_fileinfo_link` | src/nvim/os/fs.c:1289 [eq] `if (path == NULL) {` -> `if (path != NULL) {` |
| 16 | killed-by-unittest | `os_fileid` | src/nvim/os/fs.c:1395 [ret] `return false;` -> `return true;` |
| 17 | killed-by-functionaltest | `os_set_cloexec` | src/nvim/os/fs.c:496 [delete] `ELOG("Failed to get flags on descriptor %d: %s", fd, strerror(e));` -> `;  // [mutant: statement deleted]` |
| 18 | killed-by-functionaltest | `is_executable_in_path` | src/nvim/os/fs.c:359 [logic] `&& strstr(path_tail(p_sh), "cmd.exe") != NULL) {` -> `\|\| strstr(path_tail(p_sh), "cmd.exe") != NULL) {` |
| 19 | killed-by-functionaltest | `os_fopen` | src/nvim/os/fs.c:438 [eq] `assert(flags != NULL && strlen(flags) > 0 && strlen(flags) <= 2);` -> `assert(flags == NULL && strlen(flags) > 0 && strlen(flags) <= 2);` |
| 20 | killed-by-unittest | `os_fileid_equal` | src/nvim/os/fs.c:1406 [eq] `return file_id_1->inode == file_id_2->inode` -> `return file_id_1->inode != file_id_2->inode` |
| 21 | killed-by-functionaltest | `os_copy_xattr` | src/nvim/os/fs.c:867 [eq] `if (round == 0 && vallen > max_vallen) {` -> `if (round != 0 && vallen > max_vallen) {` |
| 22 | killed-by-functionaltest | `os_copy_xattr` | src/nvim/os/fs.c:884 [delete] `xfree(val);` -> `;  // [mutant: statement deleted]` |
| 23 | survived | `os_fopen` | src/nvim/os/fs.c:463 [delete] `assert(flags[1] == '+');` -> `;  // [mutant: statement deleted]` |
| 24 | killed-by-functionaltest | `os_fopen` | src/nvim/os/fs.c:441 [const] `if (flags[1] == NUL \|\| flags[1] == 'b') {` -> `if (flags[1] == NUL \|\| flags[2] == 'b') {` |
| 25 | survived | `os_rename` | src/nvim/os/fs.c:1024 [delete] `os_sleep(ms);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest | `os_fileinfo2` | src/nvim/os/fs.c:1241 [ret] `return true;` -> `return false;` |
| 27 | survived | `os_nodetype` | src/nvim/os/fs.c:173 [eq] `if (strncmp(name, "\\\\.\\", 4) == 0) {` -> `if (strncmp(name, "\\\\.\\", 4) != 0) {` |
| 28 | survived | `os_write` | src/nvim/os/fs.c:718 [eq] `if (non_blocking && error == UV_EAGAIN) {` -> `if (non_blocking && error != UV_EAGAIN) {` |
| 29 | survived | `os_fileinfo2` | src/nvim/os/fs.c:1248 [const] `info->prefix_off = leading_slashes - 2;` -> `info->prefix_off = leading_slashes - 3;` |
| 30 | survived | `is_executable_in_path` | src/nvim/os/fs.c:402 [delete] `xfree(path_env);` -> `;  // [mutant: statement deleted]` |
| 31 | killed-by-unittest | `os_dirname` | src/nvim/os/fs.c:108 [eq] `if ((error_number = uv_cwd(buf, &len)) != kLibuvSuccess) {` -> `if ((error_number = uv_cwd(buf, &len)) == kLibuvSuccess) {` |
| 32 | killed-by-unittest | `os_fileid` | src/nvim/os/fs.c:1390 [eq] `if (os_stat(path, &statbuf) == kLibuvSuccess) {` -> `if (os_stat(path, &statbuf) != kLibuvSuccess) {` |
| 33 | killed-by-unittest | `os_mkdtemp` | src/nvim/os/fs.c:1144 [delete] `xstrlcpy(path, request.path, TEMP_FILE_PATH_MAXLEN);` -> `;  // [mutant: statement deleted]` |
| 34 | killed-by-functionaltest | `os_fileinfo_link` | src/nvim/os/fs.c:1290 [ret] `return false;` -> `return true;` |
| 35 | killed-by-functionaltest | `os_file_mkdir` | src/nvim/os/fs.c:1112 [arith] `char *last_char = tail + strlen(tail) - 1;` -> `char *last_char = tail - strlen(tail) - 1;` |
| 36 | survived | `os_fileinfo2` | src/nvim/os/fs.c:1239 [arith] `p = path_skip_sep(p + 2, false);` -> `p = path_skip_sep(p - 2, false);` |
| 37 | killed-by-unittest | `is_executable` | src/nvim/os/fs.c:268 [ret] `return false;` -> `return true;` |
| 38 | killed-by-functionaltest | `os_fileinfo2` | src/nvim/os/fs.c:1250 [eq] `if (vim_strnicmp_asc(p, "unc", 3) == 0 && vim_ispathsep_nocolon(p[3])) {` -> `if (vim_strnicmp_asc(p, "unc", 3) != 0 && vim_ispathsep_nocolon(p[3])) {` |
| 39 | killed-by-functionaltest | `os_fileinfo2` | src/nvim/os/fs.c:1240 [arith] `info->rest_off = (size_t)(p - path);` -> `info->rest_off = (size_t)(p + path);` |
| 40 | survived | `os_file_mkdir` | src/nvim/os/fs.c:1115 [const] `return -1;` -> `return -2;` |
