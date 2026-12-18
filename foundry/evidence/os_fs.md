# Evidence pack: `os/fs` (wave 2)

- Branch `port/wave2`, from `origin/rust-port` `77ad196d99`; one commit per module, for the combined wave 2 PR. Oracle: wave 2 (#24), plan answers #25.
- C before: `src/nvim/os/fs.c`, 1564 lines, 58 exported functions, 4 static function definitions.
- C after: kept, 1571 lines, with its code behind `#ifndef __linux__` (Linux code is in Rust, plan Q13; other platforms keep the C). `src/nvim/os/fs.h` includes the cbindgen header `fs.rs.h`.
- Rust: `rust/mods/os_fs/src/lib.rs`, 1595 lines.

## Functions

`os_chdir`, `os_dirname`, `os_isrealdir`, `os_isdir`, `os_nodetype`, `os_exepath`, `os_can_exe`, `os_open`, `os_fopen`, `os_set_cloexec`, `os_close`, `os_dup`, `os_dup_cloexec`, `os_open_stdin_fd`, `os_read`, `os_readv`, `os_write`, `os_copy`, `os_fsync`, `os_getperm`, `os_setperm`, `os_fsetperm`, `os_copy_xattr`, `os_get_acl`, `os_set_acl`, `os_free_acl`, `os_file_owned`, `os_chown`, `os_fchown`, `os_path_exists`, `os_file_settime`, `os_file_is_readable`, `os_file_is_writable`, `os_rename`, `os_mkdir`, `os_mkdir_recurse`, `os_file_mkdir`, `os_mkdtemp`, `os_rmdir`, `os_scandir`, `os_scandir_next`, `os_closedir`, `os_remove`, `os_fileinfo`, `os_fileinfo2`, `os_fileinfo_link`, `os_fileinfo_fd`, `os_fileinfo_id_equal`, `os_fileinfo_id`, `os_fileinfo_inode`, `os_fileinfo_size`, `os_fileinfo_hardlinks`, `os_fileinfo_blocksize`, `os_fileid`, `os_fileid_equal`, `os_realpath`: all keep their C names and signatures (abi-check ok).

Stay in C (in abi.h, not ported): `os_is_reparse_point_include`: Windows only (MSWIN), plan Q13; `os_resolve_shortcut`: Windows only (MSWIN), plan Q13.

Static functions are folded into Rust helpers with the same behaviour; none are exported.

## Commits

```
1cd2259aaf refactor: port os/fs.c (Linux code) to Rust
```

Port commit message:

```
refactor: port os/fs.c (Linux code) to Rust

The 56 functions of fs.c that Linux builds move to rust/mods/os_fs, gated
on target_os = "linux" (plan Q13), with the static helpers os_stat,
is_executable and is_executable_in_path. fs.c keeps the Windows, Apple
and BSD code behind #ifndef __linux__. The Windows-only
os_resolve_shortcut and os_is_reparse_point_include stay as they were.

RUN_UV_FS_FUNC becomes run_uv_fs(), which zeroes a request, runs the
synchronous libuv call and cleans the request up. As in C, os_isrealdir
does not clean up its lstat request. TO_SLASH and IO_COUNT are no-ops on
Unix and are dropped. The S_IS* macros become const fns. os_copy_xattr
keeps its two rounds and its errno handling, with the E1506/E1508/E1509
messages through gettext. cbindgen.toml maps `iovec` to `struct iovec`
for os_readv.

New differential session os_fs/files.vim: mkdir -p (including trailing
////) and its failures, file type, size and permission checks, rename,
delete, readdir, symlinks and resolve(), executable()/exepath() through
$PATH (including empty $PATH entries), chdir, writefile/readfile, file
times, :write with backupcopy=yes/no keeping permissions, and tempname's
private directory.

```

## Checks on the branch

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings` (Rust), C build | PASS |
| abi-check | PASS: 56/56 functions match the original C prototypes |
| count-unsafe | 182 `unsafe {}` blocks, 48 `unsafe fn`, all with SAFETY comments |
| Targeted specs | all passed: unit/os 176, unit/path_spec.lua 79, unit/fileio_spec.lua 15, unit/undo_spec.lua 10, lua/fs_spec 56, ex_cmds/cd_spec 37, ex_cmds/write_spec 26, ex_cmds/write_xattr_spec 2, ex_cmds/swapfile_preserve_recover_spec 17, ex_cmds/mksession_spec 18, core/fileio_spec 15, core/startup_spec 86, core/job_spec 68, vimscript/executable_spec 8, vimscript/writefile_spec 14, shada 291, autocmd/dirchanged_spec 11, plugin/shada_spec 41, lua/secure_spec 14, editor/defaults_spec 14; 11 oldtest files (131 tests) |

## Gate

`foundry/bin/gate` on `port/wave2` at `4767ef5a9e` (all 29 wave 2 modules), quiet machine, 2026-12-18 (logs: build/gate-logs/20261218T113948):

| Step | Result |
|---|---|
| rustfmt, clippy `-D warnings`, nextest (33 Rust tests, all crates) | PASS |
| abi-check | PASS: 39 modules, 372 functions + data symbol `hash_removed` |
| count-unsafe | PASS: 3024 `unsafe {}` blocks, 472 `unsafe fn` in total, all with SAFETY comments |
| functionaltest | PASS: 10570 pass / 80 skip (the 80 baseline skips); no flake reruns needed |
| unittest | PASS: 840 pass / 1 skip (the baseline skip, typval_spec.lua:2383) |
| oldtest | PASS: 5029 run / 642 skip / 0 fail (= baseline) |

`git diff origin/rust-port...port/wave2 -- test/` is empty.

## Differential (`foundry/bin/diffrun --ref 18fe74e2cb`, pure C, at the PR head)

| Session | Lines | Result |
|---|---|---|
| `os_fs/files.vim` | 46 | same |

## Renamed statics

None: no static is exported (wave 2 defines no exported data).
