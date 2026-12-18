# Wave 2 mutation survivors: triage and oracle tests

Pool run on 2026-12-17 over the 28 wave 2 modules (reports in this directory):
686 mutants, 493 killed, 162 survived, 31 equivalent by identical object, 0 resource-killed.
A later identical-object check (rebuild each survivor, compare the .o) moved 9 more survivors
to "equivalent": msgpack_rpc/channel.c:378 (DLOG), os/env.c:304, 456, 477 and
os/fs.c:173, 362, 1024, 1239, 1248 (MSWIN-only code or folded by the compiler).

Every remaining survivor was classified (Appendix A-D, plus the notes in section 4). Each
REAL GAP got a new test on oracle/wave2, and each test was confirmed with
`foundry/bin/kill-check`: the test passes on C, and fails once the mutant is applied.

**Result: 57 mutants confirmed killed by 31 new or changed spec files. Every mutant the
triage marked REAL GAP is killed, except two that the kill-check showed to be equivalent
(os/lang.c:241, and event/socket.c:239 on Linux).** Section 3 explains the three kill-checks
that survived.

## 1. Kill-check results
| Mutant | Killed by |
|---|---|
| channel.c:993 | test/functional/terminal/wqall_stopped_job_spec.lua |
| event/proc.c:221 | test/functional/core/job_teardown_spec.lua |
| event/proc.c:222 | test/functional/core/job_teardown_spec.lua |
| event/proc.c:324 | test/functional/core/job_teardown_spec.lua |
| event/proc.c:373 | test/functional/core/job_flush_spec.lua |
| event/proc.c:410 | test/functional/core/job_flush_spec.lua |
| event/proc.c:411 | test/functional/core/job_flush_spec.lua |
| event/socket.c:37 | test/unit/event/socket_address_spec.lua |
| event/socket.c:42 | test/unit/event/socket_address_spec.lua |
| event/stream.c:30 | test/functional/terminal/tui_stdin_blocking_spec.lua |
| event/time.c:35 | test/functional/vimscript/timer_lifecycle_spec.lua |
| event/time.c:73 | test/functional/vimscript/timer_lifecycle_spec.lua |
| log.c:192 | test/functional/core/log_fclose_spec.lua |
| log.c:193 | test/functional/core/log_fclose_spec.lua |
| log.c:292 | test/functional/core/log_open_fail_spec.lua |
| msgpack_rpc/channel.c:189 | test/functional/api/rpc_error_response_spec.lua |
| msgpack_rpc/channel.c:190 | test/functional/api/rpc_error_response_spec.lua |
| msgpack_rpc/channel.c:191 | test/functional/api/rpc_error_response_spec.lua |
| msgpack_rpc/channel.c:449 | test/functional/core/job_spawn_fail_spec.lua |
| msgpack_rpc/channel.c:680 | test/functional/ui/ui_option_large_spec.lua |
| msgpack_rpc/packer.c:58 | test/functional/vimscript/msgpack_encoding_spec.lua |
| msgpack_rpc/packer.c:61 | test/functional/vimscript/msgpack_encoding_spec.lua |
| msgpack_rpc/packer.c:100 | test/functional/vimscript/msgpack_encoding_spec.lua |
| msgpack_rpc/packer.c:140 | test/functional/vimscript/msgpack_encoding_spec.lua |
| msgpack_rpc/unpacker.c:144 | test/functional/api/rpc_ext_handle_spec.lua |
| os/dl.c:42 | test/functional/vimscript/libcall_errors_spec.lua |
| os/dl.c:58 | test/functional/vimscript/libcall_errors_spec.lua |
| os/env.c:802 | test/functional/vimscript/vimruntime_helpfile_spec.lua |
| os/env.c:1109 | test/unit/os/home_replace_spec.lua |
| os/env.c:1272 | test/functional/vimscript/vimruntime_helpfile_spec.lua |
| os/fileio.c:388 | test/functional/shada/skip_large_unknown_spec.lua |
| os/fs.c:658 | test/unit/os/readv_spec.lua |
| os/fs.c:718 | test/unit/os/write_nonblocking_spec.lua |
| os/fs.c:880 | test/functional/ex_cmds/write_xattr_spec.lua |
| os/fs.c:1115 | test/functional/vimscript/writefile_mkdir_spec.lua |
| os/input.c:323 | test/functional/api/input_invalid_key_spec.lua |
| os/lang.c:161 | test/functional/ex_cmds/language_spec.lua |
| os/lang.c:218 | test/functional/ex_cmds/language_spec.lua |
| os/mem.c:12 | test/unit/os/mem_spec.lua |
| os/proc.c:121 | test/unit/os/proc_children_spec.lua |
| os/pty_proc_unix.c:184 | test/functional/core/pty_defaults_spec.lua |
| os/pty_proc_unix.c:461 | test/functional/core/pty_defaults_spec.lua |
| os/shell.c:194 | test/functional/vimscript/glob_shell_spec.lua |
| os/shell.c:197 | test/functional/vimscript/glob_shell_spec.lua |
| os/shell.c:283 | test/functional/vimscript/glob_shell_spec.lua |
| os/shell.c:316 | test/functional/vimscript/glob_shell_spec.lua |
| os/shell.c:369 | test/functional/vimscript/shell_glob_fail_screen_spec.lua |
| os/shell.c:477 | test/functional/vimscript/glob_shell_spec.lua |
| os/shell.c:545 | test/functional/vimscript/glob_shell_spec.lua |
| os/shell.c:883 | test/functional/vimscript/shell_spawn_spec.lua |
| os/shell.c:915 | test/functional/vimscript/shell_spawn_spec.lua |
| os/shell.c:916 | test/functional/vimscript/shell_spawn_spec.lua |
| os/stdpaths.c:83 | test/functional/options/appname_namelike_spec.lua |
| os/time.c:163 | test/unit/os/ctime_spec.lua |
| os/time.c:164 | test/unit/os/ctime_spec.lua |
| os/time.c:167 | test/unit/os/ctime_spec.lua |
| os/time.c:172 | test/unit/os/ctime_spec.lua |

## 2. New oracle tests
- test/functional/api/input_invalid_key_spec.lua
- test/functional/api/rpc_error_response_spec.lua
- test/functional/api/rpc_ext_handle_spec.lua
- test/functional/core/job_flush_spec.lua
- test/functional/core/job_spawn_fail_spec.lua
- test/functional/core/job_teardown_spec.lua
- test/functional/core/log_fclose_spec.lua
- test/functional/core/log_open_fail_spec.lua
- test/functional/core/pty_defaults_spec.lua
- test/functional/ex_cmds/language_spec.lua
- test/functional/ex_cmds/write_xattr_spec.lua
- test/functional/options/appname_namelike_spec.lua
- test/functional/shada/skip_large_unknown_spec.lua
- test/functional/terminal/tui_stdin_blocking_spec.lua
- test/functional/terminal/wqall_stopped_job_spec.lua
- test/functional/ui/ui_option_large_spec.lua
- test/functional/vimscript/glob_shell_spec.lua
- test/functional/vimscript/libcall_errors_spec.lua
- test/functional/vimscript/msgpack_encoding_spec.lua
- test/functional/vimscript/shell_glob_fail_screen_spec.lua
- test/functional/vimscript/shell_spawn_spec.lua
- test/functional/vimscript/timer_lifecycle_spec.lua
- test/functional/vimscript/vimruntime_helpfile_spec.lua
- test/functional/vimscript/writefile_mkdir_spec.lua
- test/unit/event/socket_address_spec.lua
- test/unit/os/ctime_spec.lua
- test/unit/os/home_replace_spec.lua
- test/unit/os/mem_spec.lua
- test/unit/os/proc_children_spec.lua
- test/unit/os/readv_spec.lua
- test/unit/os/write_nonblocking_spec.lua

## 3. Kill-checks that survived (all explained)
- **os/fs.c:658 vs test/unit/os/fs_spec.lua.** The existing `os_readv` block in fs_spec never
  runs: `struct iovec` is not declared for the FFI, so the functions are silently missing and the
  tests skip. The new test/unit/os/readv_spec.lua (it imports `sys/uio.h` first) KILLS the mutant.
  Fixing fs_spec itself would change an existing test, which needs Chris's approval; it is not
  done here.
- **os/lang.c:241 (`init_isf_chartab()` after `:language`) is EQUIVALENT.** `init_isf_chartab`
  always sets bytes 0xA0-0xFF (charset.c:64-65). Bytes 1-0x9F are either ASCII, whose case
  mapping is the same in every locale, or C1 controls, which are never letters. So rebuilding
  the table after a locale change can never change it. Checked: `<cfile>` on "aé b" is the same
  under ctype C and C.UTF-8 with `casemap=`. The ctype case was dropped from language_spec.
- **event/socket.c:239 (TCP_NODELAY on accepted clients) is EQUIVALENT ON LINUX.** Linux copies
  TCP_NODELAY from the listening socket (set at socket.c:83) onto every socket it accepts. The
  call only matters on other platforms, which we can't test here. server_tcp_nodelay_spec still
  pins socket.c:83 and :331. The Rust port must keep the call.

## 4. Classification notes not in the appendices
- os/input.c:120 (first `TRY_READ()` deleted): EQUIVALENT by reasoning (Appendix B). No path
  makes `typebuf_changed()` true on entry.
- Reasoned equivalents and boundaries from the first pass:
  - os/env.c:164: differs only for bufsize 1.
  - os/env.c:525: libuv's size excludes the NUL.
  - os/env.c:630: limits the $VARNAME copy; differs only for names around 4 KiB. Boundary
    kept as a diffrun case.
  - os/fs.c:867: assigns the same value when equal.
  - os/shell.c:1052: equality at nanosecond resolution is timing, not behaviour.
  - os/fs.c:926: needs a symlink owned by another user, so unreachable without root.
  - os/shell.c:816: needs the temp file to shrink mid-read, so unreachable.
  - os/fs.c:463: assert-only.
  - msgpack_rpc/channel.c:537: log-only.
- MEMORY-ONLY mutants (deleted frees and closes; see the appendices) can only be killed under
  ASAN/LSan. They don't block the oracle, because the test suites can't observe them without a
  sanitizer.

  **ASAN/UBSan results (2026-12-18, `foundry/bin/mutate --asan --survivors`, base 43017252d8,
  functional + old tests, two slots, 08:03-11:02):** 16 of 21 killed.
  - Killed (16): signal.c:88, :92, :98 (the :98 flake noted in Appendix B is gone); socket.c:170;
    proc.c:93; dl.c:51, :59; log.c:85; wstream.c:181; fs.c:402; libuv_proc.c:175;
    msgpack_rpc/channel.c:270; msgpack_rpc/server.c:146; input.c:163 (stack-buffer-overflow);
    stdpaths.c:141; stream.c:34.
  - Survived (5), with reasons:
    - socket.c:352, delete and const variants of the wait-for-close after a failed connect. No
      suite test fails a connect and keeps the loop alive long enough for the stale handle to
      matter. The ASAN probe in Appendix C (two `sockconnect('tcp', 'localhost:<closed port>')`
      calls, then exit) would be a new oracle test. Proposed for a later oracle round; it needs
      Chris's approval.
    - proc.c:83, `uv_close(&proc->in.uv.pipe)` deleted. The stdin pipe of a stopped job stays
      open until loop_close's uv_walk closes it at exit, so neither ASAN nor LSan sees it.
      EQUIVALENT in practice.
    - os/env.c:938, `xfree(kos_env_path)` deleted in vim_getenv. A leak only when $VIMRUNTIME is
      unset and $VIM is set to a directory that has a `runtime` subdirectory. The suites always
      set $VIMRUNTIME. The os_env/env.vim diffrun session takes this path (behaviour, not the
      leak). LSan would need a test that unsets $VIMRUNTIME; proposed with the socket test.
    - wstream.c:122, `wstream_release_wbuffer(buffer)` deleted on the write-error path. The
      error path needs a failed `uv_write` (peer gone with data queued). No test reaches it.
      Leak only.
  The port keeps all five lines' behaviour (the frees and closes are all present in the Rust
  code).

## 5. Found along the way
- **C bug, fixed on rust-port (#23, option 3):** `mpack_ext()` left out the ext8 length byte,
  so `msgpackdump()` wrote data that `msgpackparse()` rejects. Fixed in packer.c. The fix is
  pinned by vimscript/msgpack_encoding_spec.lua and recorded in foundry/DIVERGENCE.md.
  packer.c:140 is KILLED.
- **Port note (event/proc.c):** after a job exits, `flush_stream` drains only about 4 KiB.
  `uv_recv_buffer_size` fails on pipe fds (ENOTSOCK), so the 64 KiB "system buffer" branch
  never runs. The port must keep this behaviour.

## Appendix A: channel, msgpack_rpc, log

Agent triage. Tests proposed in REAL GAP rows were reworked where needed; section 1 lists the tests that landed.

Source base: /home/deb/projects/neovim-mutate-asan-tools (RelWithDebInfo, so `NVIM_LOG_DEBUG` is off
and `DLOG`/`ILOG` expand to nothing; see src/nvim/CMakeLists.txt:493 and log.h:32-42).

Skipped (already in wave2-survivors-draft.md): channel.c:537, 449, 453, 314; msgpack_rpc/channel.c:191.

#### 1. REAL GAP

| Mutant | Reason / proposed test |
|---|---|
| channel.c:993 `&& !proc_is_stopped` -> `\|\| !proc_is_stopped` | Parses as `(chan && streamtype==Proc) \|\| !stopped`, so `channel_job_running()` returns true for a job terminal whose job has already been stopped. Test (test/functional/terminal/buffer_spec.lua style, same setup as "requires bang (!) to close a running job #15402"): open the tty-test terminal, `command('call jobstop(&channel)')`, `jobwait([&channel], 1000)`, then `command('new')`, `command("call setline(1, 'x')")` (unnamed, modified buffer, so :wqall cannot exit), `command('redir => g:out \| silent! wqall \| redir END')`. C: `do_wqall` skips the terminal (`channel_job_running` false, then `bt_dontwrite`) and reports only `E141: No file name for buffer 2`. Assert `matches('E141:', g:out)` and `not_matches('E948:', g:out)`. The mutant also emits `E948: Job still running`. High confidence. (nvim_open_term terminals are not affected: xcalloc'd union gives `proc.status == 0`, which counts as stopped, so both versions return false.) |
| msgpack_rpc/channel.c:189 `&& (int == Exception ...` -> `\|\| (...` | `rpc_send_call`: becomes `(size==2 && items[0] is Integer) \|\| (...)`, so an error `[5, "boom"]` is accepted with type 5 and its message. Add to the draft's test/functional/api/rpc_error_response_spec.lua (server_requests_spec style): `n.run(on_request, nil, on_setup)`, where on_request does `n.set_method_error({5, 'boom'}); return nil` and on_setup runs `eq('unknown error', n.exec_lua('local ok, e = pcall(vim.rpcrequest, ...); return e', cid, 'e5'))`, then `stop()`. In C the message is exactly `unknown error` (`nlua_rpc` pushes `err.msg`). High confidence. |
| msgpack_rpc/channel.c:190 `int == kErrorTypeValidation` -> `!=` | Same function. Type 1 (Validation) now fails the test, so the message becomes "unknown error". Same harness: `set_method_error({1, 'boom'})`. Expect `'boom'` (C uses `api_set_error(err, 1, "%s", "boom")`). The `{5,'boom'}` case above also kills this one (`5 != 1`). High confidence. |
| msgpack_rpc/channel.c:680 delete `remote_ui_flush_pending_data(chan->rpc.ui)` | When the UI packer has sent a partial redraw message (`ui_flush_callback` sets `incomplete_event` mid-object), a response to the same UI channel gets spliced into the middle of that message and the client's stream desyncs. Test (test/functional/ui/options_spec.lua style): `local screen = Screen.new(40, 8)`, then `api.nvim_set_option_value('guifont', string.rep('x', 5000), {})` (the response goes to the UI channel). `guifont` is a `ui_option` with no validator, so `option_set` is pushed synchronously through `push_call`. The 5000-byte string overflows `UI_BUF_SIZE` (4096) inside `mpack_raw`, giving a partial flush with `incomplete_event = true`. Assert that the call returns and `screen:expect({ condition = function() eq(string.rep('x', 5000), screen.options.guifont) end })`. C: passes. Mutant: the 5 response bytes land inside the string, and the string's tail (0x78 bytes) is then read as top-level messages, so the client errors or hangs. Medium confidence (the push path was read, not run). |
| msgpack_rpc/packer.c:58 `i < -0x80` -> `i <= -0x80` | `mpack_integer(-128)`: C writes int8 `d0 80`; mutant writes int16 `d1 ff 80`. Test (msgpack_functions_spec.lua): `eq('0zD080', eval("string(msgpackdump([-128], 'B'))"))`, or compare `msgpackdump([-128], 'B') == 0zD080`. Certain from the code. |
| msgpack_rpc/packer.c:61 `i < -0x20` -> `i <= -0x20` | `mpack_integer(-32)`: C writes negative fixint `e0`; mutant writes `d0 e0`. Test: `msgpackdump([-32], 'B') == 0zE0`. Certain. |
| msgpack_rpc/packer.c:100 `len < 0xff` -> `len <= 0xff` | `mpack_bin` with len 255 (Vim strings go through `TYPVAL_ENCODE_CONV_STRING` -> `mpack_bin`): C writes bin16 `c5 00 ff`; mutant writes bin8 `c4 ff`. Test: `eq(1, eval("msgpackdump([repeat('a', 255)], 'B')[0:2] == 0zC500FF"))`, plus 254 -> `0zC4FE` for the edge. Certain. (C's choice is non-minimal but valid; the port must keep it byte for byte.) |
| msgpack_rpc/packer.c:140 delete `mpack_w(..., 0xc7)` | `mpack_ext` with 3 <= len <= 255 (`msgpackdump` of a `v:msgpack_types.ext` special dict whose data is 3 or more bytes). Test: `let d = {"_TYPE": v:msgpack_types.ext, "_VAL": [5, ["abc"]]}`. C produces `msgpackdump([d], 'B') == 0zC705616263`; mutant `0z05616263`. **C BUG:** the ext8 branch never writes the length byte (spec: `c7 <len> <type> <data>`, i.e. `0zC70305616263`); the 0xc8/0xc9 branches do write it. So C output is malformed and msgpackparse() round-trips wrongly. Asserting the C bytes would freeze a bug into the oracle, so ask Chris (needs-chris): pin the C bytes, or fix upstream first and pin the correct bytes. Certain about the bytes. |
| msgpack_rpc/unpacker.c:144 `endlen > MAX_EXT_LEN` -> `>=` | `MAX_EXT_LEN` is 9 (unpacker.h:25). An ext handle whose payload is exactly 9 bytes (`cf` + 8-byte uint64, a valid non-minimal encoding) decodes in C and becomes NIL on the mutant. Test (functional, raw bytes): in `exec_lua`, open `vim.uv.new_pipe()`, `connect(vim.v.servername)`, write `"\148\0\1\179nvim_buf_get_number\145\199\9\0\207\0\0\0\0\0\0\0\1"` (= `[0,1,"nvim_buf_get_number",[ext(0, cf 00..01)]]`), `read_start` into a buffer, `vim.wait(1000, ...)`, then return `vim.mpack.decode(buf)`. C: `{1, 1, vim.NIL, 1}`. Mutant: a "Wrong type for argument 1 ..." error response. High confidence. |
| log.c:193 delete `fclose(log_file)` | `logmsg` leaks one FILE/fd for each emitted message (the content still lands, thanks to `fflush`). Test (core/log_spec.lua, Linux-only): `clear({env = {NVIM_LOG_FILE = testlog}})`, then `exec_lua` returning `#vim.fn.readdir('/proc/self/fd')` before and after `for _ = 1, 50 do pcall(vim.fn.serverstart, '127.0.0.1:99999') end` (each call ELOGs `Invalid port: 99999` in `socket_watcher_init`). C: counts equal; mutant: +50. Variant without /proc: spawn nvim under `sh -c 'ulimit -n 64; exec "$0" "$@"'`, loop 200 times, and assert the log has 200 `Invalid port` lines (the mutant falls back to stderr once fopen gets EMFILE). High confidence. |
| log.c:192 `log_file != stdout` -> `== stdout` | The condition is now never true for a real file, so `fclose` is skipped. The fd-leak test above kills it. High confidence. |
| log.c:192 `log_file != stderr` -> `== stderr` | A real file is never closed (same leak), and stderr gets closed on the fallback path. The fd-leak test above kills it. High confidence. |
| log.c:292 delete `va_start(args, fmt)` | `do_log_to_file` calls `vfprintf` with an uninitialized va_list (UB). Reached from `open_log_file()` when fopen fails after init. Test: `n.mkdir('Xlogdir')`; jobstart `{nvim_prog, '--clean', '--headless', '-c', "call delete('Xlogdir', 'rf') \| silent! call serverstart('127.0.0.1:99999') \| qa!"}` with `env = {NVIM_LOG_FILE = 'Xlogdir/log'}` and `stderr_buffered = true`. C stderr contains `open_log_file:<n>: failed to open $NVIM_LOG_FILE (No such file or directory): Xlogdir/log`, followed by `Invalid port: 99999`, and the exit code is 0. Mutant: garbage `%s` arguments or SIGSEGV. Medium confidence: UB may happen to print something plausible, so also run it under ASAN/MSan. |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| msgpack_rpc/channel.c:594 `-1` -> `-2` (logmsg line_num) | `func_name` is NULL, so `v_do_log_to_file` takes the context-only branch whatever `line_num` is. The only other use of `line_num` is the E5430 recursion message, and logmsg cannot recurse here. |
| msgpack_rpc/channel.c:639 delete `api_clear_error(err)` (paste path) | Every caller clears the error afterwards anyway: `request_event` ends with `api_clear_error(&error)`, and the other caller (line 487) does the same. Clearing twice or once makes no difference. |
| msgpack_rpc/unpacker.c:291 `state = -1` -> `-2` | The state is only read as `unpacker_closed(p)` (`state < 0`) or `assert(state >= 0)`. No switch has a negative case, and a failed path returns before any switch. |
| msgpack_rpc/unpacker.c:372 `state = -1` -> `-2` | Same as above. |
| msgpack_rpc/unpacker.c:534 `state = -1` -> `-2` | Same as above. |
| msgpack_rpc/unpacker.c:528 `repeat > 1` -> `repeat > 2` | Only on the UI client (--remote-ui) side: a trailing single-space cell with repeat == 2 is written as two space cells instead of `clear_width = 2`. `tui_raw_line` then prints two spaces with cur_attr instead of `clear_region` with the same attr, so the rendered terminal is identical; only the escape bytes differ (EL/ECH vs spaces). Port note: keep it for byte-exact TUI output. |
| log.c:359 `\|\|` -> `&&` | The branches differ only when exactly one of `line_num == -1` / `func_name == NULL` holds. Every caller passes either (NULL, -1) (msgpack_rpc/channel.c:53/59/65/594, ui.c:92/95) or (`__func__`, `__LINE__`) (the LOG macros, `open_log_file`, `log_callstack`). |
| log.c:359 `line_num == -1` -> `== -2` | The callers with line -1 all pass `func_name == NULL`, so the `\|\|` still picks the same branch. |
| log.c:372 `return false` -> `true` (vfprintf failed) | No caller reads the return value of `v_do_log_to_file`, `do_log_to_file` or `logmsg`: every call site discards it (grep for `logmsg(` and the LOG macros). |
| log.c:378 `return false` -> `true` (fflush failed) | Same: the return value is never used. |
| log.c:381 `return true` -> `false` | Same: the return value is never used. |

#### 3. NOT COMPILED

| Mutant | Reason |
|---|---|
| msgpack_rpc/channel.c:378 delete `DLOG("RPC: scheduled ...")` | The mutation build is RelWithDebInfo, so `NVIM_LOG_DEBUG` is undefined and `DLOG(...)` expands to nothing (log.h:38): the object code is identical. It would be LOG-ONLY in a Debug build. |

#### 4. MEMORY-ONLY

| Mutant | Reason |
|---|---|
| msgpack_rpc/channel.c:270 delete `arena_mem_free(arena_finish(&p->arena))` | Leaks the arena of each received redraw event (UI client side). Needs ASAN/LSan. |
| msgpack_rpc/server.c:146 delete `xfree(addr)` | Leaks the `fix_fname` result in `server_owns_pipe_address`. |
| log.c:85 delete `XFREE_CLEAR(loghome)` | Leaks `loghome` in `log_path_init`; it is not used after this line. |

#### 5. ASSERT/LOG-ONLY

| Mutant | Reason |
|---|---|
| msgpack_rpc/channel.c:594 delete `logmsg(loglevel, "RPC: ", ...)` | `chan_close_on_err` only loses one log line; the trailing `LOG(loglevel, "RPC: %s", msg)` still logs the message, and the call frames are still failed and the channel closed. |

#### 6. UNREACHABLE IN TESTS

| Mutant | Reason |
|---|---|
| msgpack_rpc/packer.c:110 delete `abort()` (mpack_bin len >= 0xffffffff) | Needs a string or blob of 4 GiB or more. Port note: keep the abort (or an equivalent panic). |
| msgpack_rpc/unpacker.c:81 delete `abort()` (default parent type in `api_parse_enter`) | libmpack only calls `enter` with a parent that is a container (ARRAY, MAP, STR, BIN or EXT), so the default case is dead. It is effectively an assertion. |

#### 7. BOUNDARY

(none)

## Appendix B: os/shell, pty, proc, signal, time, input, lang

Agent triage. Tests proposed in REAL GAP rows were reworked where needed; section 1 lists the tests that landed.

Source: `foundry/assess/mutants/os_*.md` (base 843ae1e85a) in ../neovim-mutate-asan-tools.
45 survivors: 2 done earlier, 43 classified here.
The build dir (build/cmake.config/auto/config.h) is not present in that worktree, so I could not check config.h.
None of the 43 lines is inside an inactive `#ifdef`. signal.c:98 is under `#ifdef SIGUSR1`, which is defined on Linux.

#### Done earlier (in wave2-survivors-draft.md)

| Mutant | Where |
|---|---|
| shell.c:816 delete `semsg(e_cant_read_file_str)` | Unreachable (temp file shrinks mid-read) |
| shell.c:1052 `since <` -> `<=` | Equivalent (ns-resolution timing) |

#### 1. REAL GAP

Shared setup for the os_expand_wildcards tests (functional, new file e.g. `test/functional/vimscript/glob_shell_spec.lua`):
- Use a temp cwd containing `Xd/f1`, `Xd/f2`, `Xd/a b1` and the directory `Xd/subdir`.
- Make sure `$NOSUCH` is unset.
- How the pattern reaches the shell: path.c `gen_expand_wildcards` cannot expand `$NOSUCH`. It keeps the literal text and calls `os_expand_wildcards(..., flags | EW_KEEPDOLLAR)` (path.c:1358).
- `glob()` does not pass EW_NOTFOUND, so names that don't exist are dropped.
- With `set shell=sh`, the tail "sh" selects STYLE_VIMGLOB.

"Fake zsh": an executable `Xbin/zsh` script.
- It writes its last argument (the command) to `$0.log`.
- Then it runs `exec /bin/sh -c "print() { shift; printf '%s\0' \"\$@\"; }; $last"`.
- This emulates `print -N` with NUL-separated output, and ignores the `-G` extra argument.

| Mutant | Reason / proposed test |
|---|---|
| shell.c:283 delete `strcat(command, sh_vimglob_func)` (STYLE_VIMGLOB) | The command becomes `>tmp pats`, so the temp file is empty and you get "notfound". **Test**: `set shell=sh`, then `eq({'Xd/f1','Xd/f2'}, fn.glob('Xd/f$NOSUCH*', 0, 1))`. The mutant gives `{}`. High confidence. |
| shell.c:545 delete `add_pathsep(p)` | Directories expanded by the shell get a trailing '/'. **Test** (same setup, `shell=sh`): `eq({'Xd/subdir/'}, fn.glob('Xd/sub$NOSUCH*', 0, 1))`. The mutant gives `'Xd/subdir'`. Medium-high confidence: nothing in expand_wildcards strips the slash. |
| shell.c:316 `(flags&EW_KEEPDOLLAR)==0 \|\| c!='$'` -> `&&` | With EW_KEEPDOLLAR set, the original still escapes the other SHELL_SPECIAL characters (space). The mutant does not escape them. **Test** (`shell=sh`): `eq({'Xd/a b1'}, fn.glob('Xd/a b$NOSUCH*', 0, 1))`. On the mutant the shell sees two words `Xd/a` and `b*`; non-existing names are dropped, so the result is `{}` or some cwd `b*` entry. High confidence. |
| shell.c:477 `*p==NUL \|\| (' ' && check_spaces)` -> `&&` | The condition can never be true, so NUL-separated output (STYLE_PRINT/GLOB) counts only 1 entry. **Test**: fake zsh, `set shell=<abs>/Xbin/zsh`, then `eq({'Xd/f1','Xd/f2'}, fn.glob('Xd/f$NOSUCH*', 0, 1))`. The mutant gives `{'Xd/f1'}`. High confidence. |
| shell.c:197 `p_sh+len-3` -> `-4` for "zsh" | For 'shell'=`.../Xbin/zsh` the mutant compares "/zsh", gets STYLE_ECHO, and then STYLE_VIMGLOB (the tail contains "sh"). The results still match, so assert the command. **Test**: same as 477, then `matches('^print %-N >', read_file('Xbin/zsh.log'))`. The mutant log starts with `vimglob() {`. High confidence. |
| shell.c:194 `strlen(p_sh) >= 3` -> `>= 4` | Differs only when 'shell' is exactly 3 characters long. **Test**: prepend `Xbin` to `$PATH` (vim.env.PATH or clear{env=}), `set shell=zsh`, glob as above, then assert the log starts with `print -N >`. The mutant uses the vimglob command. High confidence. |
| shell.c:369 `cmdline_row = Rows - 1` -> `Rows + 1` | The not-silent shell-failure branch of os_expand_wildcards. **Test** (screen, low confidence): `set shell=false`, then `feed(':args Xd/f$NOSUCH*<CR>')`. `false` exits 1. Expect the E79 "Cannot expand wildcards" message at the bottom and the hit-enter prompt; compare the screen to C. If msg_scroll is already set, msg_start() ignores cmdline_row and this is EQUIVALENT. Kill-check before keeping it. |
| shell.c:916 delete `msg_outtrans(prog)` | The "shell failed to start" message loses the program name. **Test**: `command('set shell=Xnosuchshell')`, then `matches('shell failed to start: no such file or directory: Xnosuchshell\n', exec_capture('!true'))`. The text comes from uv_strerror(UV_ENOENT); "shell returned -1" follows it. High confidence. |
| shell.c:915 delete `msg_puts(": ")` | Same test. The mutant prints "...directory" followed by "Xnosuchshell" with no ": " between them. |
| shell.c:883 `input!=NULL && len>0` -> `\|\|` | `system(cmd, '')`: save_tv_as_string returns a non-NULL "" with len 0. The original then has no stdin pipe (libuv UV_IGNORE gives /dev/null). The mutant opens a pipe. **Test**: `eq('nopipe\n', fn.system('test -p /dev/stdin && echo pipe \|\| echo nopipe', ''))`. The mutant gives `pipe\n`. High confidence. |
| shell.c:883 `len > 0` -> `len >= 0` | Same mechanism: has_input becomes `input != NULL`. The same test kills it. |
| pty_proc_unix.c:461 `rv.height = 24` -> `25` | This is the default pty height when jobstart() gets no `height` (funcs.c:3402 gives 0, and channel.c:399 keeps the default). **Test**: `jobstart({'stty','size'}, {pty=true, stdout_buffered=true, on_stdout=...})`, then assert the output starts with `24 80`. The mutant gives `25 80`. High confidence. |
| pty_proc_unix.c:184 delete `uv_disable_stdio_inheritance()` | This call is the only thing that sets CLOEXEC on nvim's fds before forkpty (fds 0..15, then on until the first error). Lua `io.open` (fopen without "e") creates a non-CLOEXEC fd. **Test**: `exec_lua('_G.f = io.open("Xleak","w")')`, then run a pty job `sh -c 'ls -l /proc/$$/fd'` and assert the output does not contain `Xleak`. The mutant leaks the fd. Medium confidence: the fd number must be <= 15 or reached by the contiguous scan. An alternative is a luv-spawned nvim with an inherited fd 3. As a sanity check, run a non-pty job first; it should show the leak. |
| os/proc.c:121 `return 2` -> `return 3` (ppid < 0) | The only caller (nvim_get_proc_children) rejects pid <= 0, so only a unit test can reach this. **Test** (unit, new `test/unit/os/proc_spec.lua`): `os_proc_children(-1, list, count)` returns 2. The documented contract is "2 on other error". High confidence. Cheap; the port must keep it. |
| os/time.c:163 `clock_local_ptr == NULL` -> `!=` | Every valid time prints "(Invalid)", and an invalid time calls strftime with NULL. The swap ATTENTION tests don't check the date text. **Test** (unit, new `test/unit/os/time_spec.lua`): `os_ctime_r(&0, buf, 64, false)` equals Lua `os.date('%a %b %d %H:%M:%S %Y', 0)` (same process, same TZ). High confidence. |
| os/time.c:167 `strftime(.., result_len - 1, ..)` -> `+ 1` | The formatted date is 24 characters. With result_len 25 the original needs 25 <= 24, fails, and writes "(Invalid)". The mutant succeeds. **Test** (unit): a 64-byte buffer filled with 'X' and NUL-terminated, then `os_ctime_r(&0, buf, 25, false)`; `ffi.string(buf)` must be `(Invalid)`. Runs in the C locale. High confidence. |
| os/time.c:172 delete `xstrlcpy(..."(Invalid)"...)` after strftime fails | The same unit test kills it: on the mutant the buffer holds glibc's partial output, not "(Invalid)". |
| os/time.c:164 `result_len - 1` -> `+ 1` (localtime failure) | **Test** (unit): `t = 0x7fffffffffffffff`. localtime_r then returns NULL (EOVERFLOW in glibc). Call `os_ctime_r(&t, buf64, 8, false)` and expect `(Inval` (xstrlcpy size 7). The mutant gives `(Invalid` and writes past result_len. Also add `os_ctime_r(&t, buf, 64, false) == "(Invalid)"`. High confidence. |
| os/input.c:323 `*ptr != '>'` -> `== '>'` | An invalid `<...>` in nvim_input is skipped up to the '>' in the original. In the mutant the loop stops after one byte, takes the "incomplete" branch and consumes nothing. **Test**: `eq(6, api.nvim_input('<Foo>x'))`. The mutant returns 0; you can also check that 'x' ran. High confidence. |
| os/lang.c:161 `p - arg >= 3` -> `>= 4` | The 3-letter abbreviations "mes", "cty", "tim", "col" stop working. **Test**: `matches('^Current time language: ', exec_capture('language tim'))`. The mutant runs setlocale(LC_ALL, "tim") and gives E197. High confidence. |
| os/lang.c:161 `>= 3` -> `> 3` | The same test kills it. |
| os/lang.c:218 `what != LC_COLLATE` -> `== LC_COLLATE` | The block that sets $LC_MESSAGES/$LANG and 'helplang' now runs only for collate. **Test**: `vim.env.LC_MESSAGES='xx'`, `command('language messages C')`, then `eq('C', fn.getenv('LC_MESSAGES'))` and `eq('C', eval('v:lang'))`. The mutant leaves 'xx'. The "C" locale always exists. High confidence. |
| os/lang.c:218 `what != LC_TIME` -> `== LC_TIME` | The block now runs only for time, so the same test kills it. Optionally also check `:language C` gives `$LANG == 'C'`. |
| os/lang.c:241 delete `init_isf_chartab()` | parse_isopt('@') uses mb_islower/mb_isupper. With 'casemap' not containing "internal" these use towupper(), which depends on the locale. **Test**: `set casemap=`, `language ctype C`, `set isfname&` (é not in the table), then `language ctype C.UTF-8` (pending if E197). Line `aé b`, cursor on 'a': `eq('aé', fn.expand('<cfile>'))`. The mutant gives `a`. Medium confidence; needs C.UTF-8, which Debian always ships. |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| pty_proc_unix.c:305 delete `setsid()` | glibc forkpty() -> login_tty() already calls setsid() in the child. The second call fails with EPERM and does nothing. |
| pty_proc_unix.c:307 delete `signal(SIGCHLD, SIG_DFL)` | At fork time SIGCHLD has a libuv handler (children_watcher is started at line 182), and exec resets caught signals to SIG_DFL. Only a signal in the fork-to-exec window could tell them apart, which is a race. |
| pty_proc_unix.c:309 delete `signal(SIGINT, SIG_DFL)` | Same reason: signal_start() installs a libuv handler for SIGINT, and nothing sets SIG_IGN before teardown (signal_ignore_deadly runs after proc_teardown). |
| os/input.c:120 delete the first `TRY_READ()` | With input available, inbuf_poll() returns true at once, and the later TRY_READ reads the same bytes; cursorhold_time is reset there too. It would differ only if `typebuf_changed(tb_change_cnt)` were true on entry. That needs typebuf_was_filled, which nvim_feedkeys sets only when vgetc_busy > 0, and expr mappings reset vgetc_busy to 0 (input.c:2569). I found no path; the next person may still want a kill-check. |
| os/input.c:606 `key_idx > 0 && buf_idx < maxlen` -> `\|\|` | push_event_key runs only when `events != NULL`. The only such caller is get_keystroke (more-prompt). It writes extra K_EVENTs up to maxlen into a buffer sized for 3*maxlen+6, uses only the first key, and frees the rest. key_idx always ends at 0, and maxlen >= 10 there. |
| os/input.c:466 `memcpy(buf+3, buf, 3)` -> `4` | In this branch bufsize is 3 (a bare mouse key), so the extra byte lands at buf[6]. That is past the new bufsize of 6, inside the 19-byte array, and never enqueued. |
| os/lang.c:107 `set_vim_var_string(VV_CTYPE, loc, -1)` -> `-2` | The -2 goes to xstrndup(val, SIZE_MAX-1), which uses memchr for the NUL, so the result is the same string as xstrdup. |

#### 3. NOT COMPILED

None.

#### 4. MEMORY-ONLY

| Mutant | Reason |
|---|---|
| signal.c:98 delete `signal_watcher_close(&susr1)` | The uv handle is left open. In a non-EXITFREE build, loop_close()'s uv_walk closes it, so there is no effect. In an EXITFREE (ASAN) build, loop_close spins 2 s, logs "uv_loop_close() hang?", and event_teardown makes the exit code 1. Use the ASAN slot. Odd: signal.c:95 (spwr), the same kind of mutant, was "killed-by-functionaltest" in this run. Probably a flake; worth re-checking. |
| signal.c:88 delete `signal_watcher_close(&spipe)` | Same as 98. |
| signal.c:92 delete `signal_watcher_close(&sterm)` | Same as 98. |
| os/input.c:163 `input_enqueue_raw(ibuf, 3)` -> `4` | This reads ibuf[3], out of bounds on the stack. The existing autocompletedelay tests already reach it and pass, so in practice the garbage byte does no visible harm. ASAN reports stack-buffer-overflow. The visible effect depends on stack contents, so it is not deterministic. |

#### 5. ASSERT/LOG-ONLY

| Mutant | Reason |
|---|---|
| pty_proc_unix.c:200 delete `ELOG(...status flags...)` | ELOG on an error path that can't be reached anyway (F_GETFL fails). |
| pty_proc_unix.c:212 delete `ELOG(...CLOEXEC...)` | ELOG only. |

#### 6. UNREACHABLE IN TESTS

| Mutant | Condition |
|---|---|
| pty_proc_unix.c:203 `fcntl(F_SETFL) == -1` -> `== -2` | Needs fcntl(F_SETFL, O_NONBLOCK) to fail on a fresh pty master. |
| pty_proc_unix.c:232 delete `waitpid(pid)` (error path) | Reached only after fcntl, cloexec or uv_pipe_open fails; the effect is a zombie. |
| pty_proc_unix.c:417 delete `close(fd_dup)` (error path) | Needs os_set_cloexec or uv_pipe_open to fail on a dup'd fd; the effect is an fd leak. |
| signal.c:87 delete `signal_ignore_deadly()` | After the watchers are closed, libuv restores SIG_DFL, so the difference needs a SIGTERM/SIGINT/SIGHUP to arrive in the window after signal_teardown. That is a race. |
| signal.c:138 delete `signal_watcher_stop(&squit)` | In signal_teardown the uv_close that follows stops it anyway. In preserve_exit it needs a SIGQUIT to arrive during the preserve, which is a race. |
| os/input.c:168 `buf[2] = KE_COMPLETE_DELAY` -> `buf[3]` | The buf != NULL branch needs a blocking vgetc in Insert mode with the delay armed and an empty typebuf, outside state_enter. state_enter, getchar() and similar callers wait through `input_get(NULL, ...)`, which takes the line 160-164 path. Keys that block directly (CTRL-V, CTRL-K, CTRL-R) first disarm the delay (insert.c:571-574). Not fully sure, so verify if cheap. Also note KE_COMPLETE_DELAY == 'n' (110), so the stale buf[2] byte could even match. |

#### 7. BOUNDARY

None beyond those already noted under REAL GAP (the os_ctime_r buffer-length cases are boundaries, but a cheap unit test covers them).

#### Counts

REAL GAP 23, EQUIVALENT 7, NOT COMPILED 0, MEMORY-ONLY 4, ASSERT/LOG 2, UNREACHABLE 7, BOUNDARY 0. Total 43, plus 2 done earlier.

## Appendix C: event/*

Agent triage. Tests proposed in REAL GAP rows were reworked where needed; section 1 lists the tests that landed.

Source base: /home/deb/projects/neovim-mutate-asan-tools (libuv 1.53.0 per cmake.deps/deps.txt).
event/signal: 0 survivors. Total triaged: 38.

Facts used in several rows:
- Stream `events` is never set for job/socket streams (no `s.events =` anywhere), so
  `CREATE_EVENT(stream->s.events, read_event, ...)` runs `read_event` synchronously inside
  libuv's read callback; job data is consumed as it is read.
- Jobs on Linux use `uv_pipe()` (pipe2) fds (`libuv_proc_stdio`). `uv_recv_buffer_size` on a
  non-socket fd fails (libuv `uv__socket_sockopt` -> getsockopt -> ENOTSOCK), so in
  `flush_stream` the C code always takes the `system_buffer_size = ARENA_BLOCK_SIZE` (4096) branch.
- A background command in `sh -c` gets stdin from /dev/null but inherits stdout/stderr and any
  other fd (e.g. fd 3), so a grandchild can keep a job pipe open after the job exits.
- `event_teardown()` (main.c): process events, poll once, `channel_teardown()` (closes streams),
  then `proc_teardown()`. Detached/pty procs get `proc_close_handles` queued; others `proc_stop()`.
- A stdin write that cannot finish (pipe full, reader alive but not reading) keeps
  `pending_reqs > 0`, so `stream_may_close(&proc->in)` defers the close and the proc keeps a
  refcount: it stays in `loop->children` after it has exited (and, after its exit event,
  with `proc->closed == true`). This makes the teardown mutants deterministic.

#### 1. REAL GAP

| Mutant | Reason / proposed test |
|---|---|
| proc.c:410 `flush_stream(proc, &proc->out)` deleted | After the job exits, `flush_stream` is what sends EOF to the read callback when a grandchild keeps stdout open (proc.c:395-399). Without it the stream is closed with no EOF, so a `stdout_buffered` `on_stdout` never fires. **Test** (test/functional/core/job_spec.lua, skip on Windows): `exec([[let g:j = jobstart(['sh','-c','(sleep 3) & echo hi'], {'stdout_buffered': v:true, 'on_stdout': {j,d,e -> extend(g:, {'out': d})}})]])`; `fn.jobwait({eval('g:j')}, 2000)`; `retry(nil, 1000, function() eq({'hi',''}, eval('g:out')) end)`. C: `{'hi', ''}` within ~0.1 s (flush polls once, sees nothing new, calls read_cb with eof=true). Mutant: `g:out` never set (E121). Confidence: high on the mechanism, medium on the exact list (`{'hi',''}`; assert `g:out[0] == 'hi'` if unsure). |
| proc.c:411 `flush_stream(proc, &proc->err)` deleted | Same, for stderr. **Test**: as above with `'sh','-c','(sleep 3) & echo hi >&2'`, `stderr_buffered` + `on_stderr` writing `g:err`. C: `{'hi',''}`; mutant: never set. Confidence high. |
| proc.c:373 `err != 0` -> `err == 0` | For pipe fds `uv_recv_buffer_size` fails, so the mutant leaves `system_buffer_size = 0`, `max_bytes = num_bytes`, and the `while` loop in `flush_stream` never runs: no final poll and no EOF callback. Killed by both tests above (C sends EOF; mutant never does). Confidence high (relies on ENOTSOCK from libuv for pipe2 fds). Port note: the C code only drains about 4 KiB after exit, because getsockopt fails on pipes and the comment's "system buffer size" (64 KiB) is never used. |
| proc.c:324 `detach \|\| type == Pty` -> `detach && type == Pty` | For a detached uv job already closed when teardown starts, C returns early; the mutant reaches `assert(!proc->closed)` (proc.c:328) and aborts. **Test** (job_spec.lua, Linux): write Xscript.vim: `let j = jobstart(['sh','-c','exec 3<&0; (sleep 1) & exit 0'], {'detach': v:true})` / `call chansend(j, repeat('x', 200000))` / `sleep 300m` / `qa!`. Run `fn.system({nvim_prog,'--clean','--headless','-u','NONE','-i','NONE','-S','Xscript.vim'})` and `eq(0, eval('v:shell_error'))`. Why: sh exits, so `proc_close_handles` runs (`closed=true`). The 64 KiB+ stdin write stays pending because the subshell holds fd 3, so the proc stays in `children`. `qa!` -> `proc_teardown` queues a second `proc_close_handles` -> `proc_close` runs twice. C: exit 0 after about 1 s (the write fails with EPIPE when the subshell exits). Mutant: SIGABRT, exit code 134 (asserts are live in RelWithDebInfo, as in wave 1). Confidence medium-high. |
| proc.c:221 `status >= 0` -> `status > 0` | `proc_stop` on a job that exited with status 0 goes on to `os_proc_tree_kill(pid, SIGTERM)`, which is `uv_kill(-pid)`: the job is a process-group leader (UV_PROCESS_DETACHED/setsid), so its surviving grandchildren get SIGTERM. **Test** (job_spec.lua, Linux): same pending-write construction, not detached: `let j = jobstart(['sh','-c','exec 3<&0; (sleep 1; echo done > Xmarker) & exit 0'])`, `call chansend(j, repeat('x', 200000))`, `sleep 300m`, then `n.expect_exit(command, 'qa!')` (or run it as a child nvim through `system()`). Then `eq(true, vim.uv.fs_stat('Xmarker') ~= nil)`. C: at teardown the proc is still in `children` with status 0 (pending stdin write), `proc_stop` returns, and nvim waits for the subshell, which writes Xmarker before closing the pipe, so Xmarker exists when nvim exits. Mutant: the group is SIGTERMed and Xmarker is never written. Confidence medium-high. |
| proc.c:222 `exited \|\| stopped_time` -> `&&` | For an exited job with `stopped_time == 0`, the mutant behaves like the row above (kills the process group). Killed by the same Xmarker test. Confidence medium-high. |
| socket.c:37 `a[1]==':' && a[2]=='/'` -> `(… a[1]==':') \|\| a[2]=='/'` | `socket_address_tcp_host_end` is exported. **Unit test** (new test/unit/event/socket_spec.lua, `cimport('./src/nvim/event/socket.h')`; if the cimport of uv types gives trouble, add a fixture header like test/unit/fixtures/multiqueue.h): `eq(1, ptr - s)` for `"c:1234"` (C: points at index 1; mutant: NULL) and `eq(4, ptr - s)` for `"../x:1"` (C: index 4; mutant: NULL, because `a[2]=='/'`). Confidence high. Functional alternative avoided: TCP hosts like "c" would trigger DNS lookups. |
| socket.c:37 `address[1] == ':'` -> `address[2] == ':'` | Condition can never be true (`a[2]` cannot be both ':' and '/'), so "X:/..." is no longer treated as a path. **Unit**: `"C:/x"` -> C returns NULL; mutant returns address+1. **Functional alternative** (server_spec / serverstart, Unix): `mkdir('C:')` in the test cwd, then `fn.serverstart('C:/sock')` -> C binds the pipe and returns `'C:/sock'`. Mutant: TCP host "C", port "/sock" -> `try_getdigits` fails -> UV_EINVAL -> serverstart error. Confidence high. |
| socket.c:42 `colon != NULL && colon != address` -> `\|\|` | Differs only when the sole colon is at index 0. **Unit**: `":1234"` -> C NULL; mutant `== address`. **Functional alternative**: in a temp cwd, `fn.serverstart(':Xsock')` -> C creates the pipe `./:Xsock` and returns `':Xsock'`; mutant: host "", port "Xsock" -> invalid port -> error. Confidence high. |
| socket.c:239 `uv_tcp_nodelay(client, true)` deleted (accepted TCP clients) | The only effect is TCP_NODELAY on the server-side socket, but that can be read deterministically through FFI. **Test** (api/server_requests_spec.lua or vimscript/server_spec.lua, Linux): `local addr = fn.serverstart('127.0.0.1:0')`; `local ch = fn.sockconnect('tcp', addr, {rpc=true})`; then in `exec_lua`: `vim.wait(200)`; `ffi.cdef'int getsockopt(int,int,int,void*,unsigned int*);'`; for each name in `vim.fs.dir('/proc/self/fd')`, call `getsockopt(fd, 6 --[[IPPROTO_TCP]], 1 --[[TCP_NODELAY]], v, len)` and collect `v[0]` where the call returns 0. C: three TCP sockets (listener, connect side from socket.c:331, accepted side), all nonzero. Mutant: the accepted socket reads 0. Assert `#res == 3` and all nonzero. Confidence medium (fd enumeration is Linux-only; the unix-socket servername and stdio pipes fail getsockopt and are skipped). |
| stream.c:30 `uv_pipe_open(&stream, fd)` deleted | `stream_set_blocking` then works on fd -1 (EBADF), so the TUI never restores blocking mode on its stdin. libuv's `uv_pipe_open` (via `rstream_init_fd` -> `stream_init`, UV_TTY -> pipe) set O_NONBLOCK on the shared open file description, and `uv__stream_close` neither closes fd 0 nor restores the flag. The parent shell's tty stays non-blocking (#2598). **Test** (terminal/tui_spec.lua style, Linux): in a `:terminal` run `sh -c '<nvim_prog> --clean -u NONE -i NONE +qa!; grep ^flags /proc/$$/fdinfo/0'`, wait for the `flags:` line, parse it as octal and assert `bit.band(flags, tonumber('4000', 8)) == 0`. C: O_NONBLOCK clear (tui_stop -> stream_set_blocking(0, true)). Mutant: set. Confidence medium (the TUI must fully start and stop; libvterm answers DA1). |
| time.c:35 `uv_timer_stop` deleted | The only caller that stops without closing is `timer_pause`. A paused timer keeps firing; `timer_due_cb` ignores events while paused, but one event queued during the pause (by a breakcheck poll, which processes only fast_events) survives the unpause and runs the callback at once. **Test** (vimscript/timer_spec.lua): `exec([[ let t = timer_start(150, {-> execute('let g:fired = reltime()')}) / call timer_pause(t, 1) / let s = reltime() / while reltimefloat(reltime(s)) < 0.4 / endwhile / let g:unpaused = reltime() / call timer_pause(t, 0) ]])`, then `retry` until `g:fired` exists and assert `reltimefloat(reltime(g:unpaused, g:fired)) >= 0.1`. C: about 0.15 s (the timer was stopped and is restarted by unpause). Mutant: about 0 s (the event queued by `time_watcher_cb` during the busy loop; line_breakcheck at ex_docmd.c:676 polls every 20 ms). Timing margin 150 ms vs 0. Confidence medium. |
| time.c:73 `CREATE_EVENT(close_event)` deleted | `timer_close_cb` never runs, so the timer's callback is never freed (it also leaks and stays in `timers`, but `timer_info()` filters stopped timers). Observable through Lua GC. **Test** (lua/ or vimscript/timer_spec.lua, `exec_lua`): `local wk = setmetatable({}, {__mode='k'}); do local f = function() end; wk[f] = true; vim.fn.timer_start(0, f) end; vim.wait(100); collectgarbage(); collectgarbage(); return next(wk) == nil`. C: true (`callback_free` -> luaref unref). Mutant: false. Confidence medium (assumes no other strong reference to the converted luaref; if one exists, reclassify as MEMORY-ONLY). |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| proc.c:103 `stream_init(NULL, &proc->in, -1, …)` -> `-2` | `stream_init` only tests `fd >= 0` / `fd < 0`, and stores `fd` only when `fd >= 0`. |
| proc.c:110 same for `proc->out` | Same. |
| proc.c:95 `proc_close(proc)` deleted (pty spawn failure) | On that path `tty_fd == -1` (pty_proc_init, and pty_proc_spawn's error label closes master itself) and `internal_close_cb` is still NULL (set at proc.c:124), so `proc_close` only sets `proc->closed`. Nothing reads it before `channel_destroy_early` frees the channel. (The path itself needs a forkpty/fcntl/dup failure.) |
| rstream.c:201 `remaining > 0 && …` -> `\|\|` | Extra cases have remaining==0 (memmove 0, both pointers reset to buffer, the same as the else-if) or read_pos==buffer (self-memmove, pointers unchanged). |
| rstream.c:201 `remaining > 0` -> `>= 0` | `remaining` is size_t; the new case (remaining==0 with read_pos>buffer) gives the same pointer reset as the else-if branch. |
| socket.c:216 `result < 0` -> `<= 0` | With result==0 the branch's inner `UV_EACCES` test fails and it returns `result` == 0, the same as `return 0`. |
| socket.c:352 timeout `-1` -> `-2` | `LOOP_PROCESS_EVENTS_UNTIL` treats any timeout < 0 as forever, and `loop_uv_run(ms=-2)` takes the same UV_RUN_ONCE path as -1. |
| wstream.c:97 `req.result > 0` -> `>= 0` | Differs only when a file write returns 0, i.e. a 0-byte buffer. The only file-backed caller with possible empty data is `channel_send`, which returns `len` (0) or 0 either way. RPC never writes empty messages. |
| loop.c:52 `ms > 0` -> `ms >= 0` | For ms==0 the mutant starts a 0 ms poll_timer and uses UV_RUN_ONCE. libuv 1.53 `uv_run` computes the poll timeout from `uv__next_timeout`, which is 0 for a due timer, then runs timers after the poll. So it does the same non-blocking poll and timer run as NOWAIT. The only extra effect is `*timeout_expired = true`, and no caller uses `loop_poll_events`' return value (grep). The one-shot timer is inactive afterwards. |

#### 3. NOT COMPILED

None (all mutated lines are outside `#ifdef MSWIN`/`USE_GCOV`/`__EMSCRIPTEN__` blocks).

#### 4. MEMORY-ONLY (needs ASAN or resource accounting)

| Mutant | Effect |
|---|---|
| proc.c:93 `uv_close(&LibuvProc->uv)` deleted (uv spawn failure) | The process handle (after a failed `uv_spawn`, libuv has already `uv__handle_init`-ed it) stays in `loop->handle_queue` inside a Channel that `channel_destroy_early` frees, giving a UAF/queue corruption later (loop_close's `uv_walk`). Reached by the existing "non-executable cwd" test, which passes; ASAN would catch it. |
| proc.c:83 `uv_close(&proc->in.uv.pipe)` deleted (spawn failure) | The same dangling handle, plus a leak of the parent end of the stdin pipe fd. Optional deterministic probe: count `vim.fs.dir('/proc/self/fd')` entries before and after `pcall(vim.fn.jobstart, {'pwd'}, {cwd=<non-exec dir>})` plus `vim.wait(50)`; C: equal, mutant: +1. |
| socket.c:352 wait-for-close after a failed connect deleted | The failed connect returns while the uv handle is still closing: stack-use-after-return for `socket_alive`'s stack `RStream`, a dangling handle in freed channel memory for `sockconnect`, and on TCP retry (`localhost` -> ::1 and 127.0.0.1 both refused) `uv_tcp_init` re-inits a closing handle (handle_queue/closing-list corruption). Effects are nondeterministic; ASAN probe: `sockconnect('tcp','localhost:<closed port>')` twice, then exit. |
| socket.c:170 `uv_freeaddrinfo` deleted | addrinfo leak per TCP serverstart. |
| stream.c:34 `uv_loop_close(&loop)` deleted | Private loop not closed: leaks the epoll fd and the child-watcher signal pipe fds (3 fds) plus memory per `stream_set_blocking` call (TUI start/stop/suspend). Only visible by counting the TUI process's fds. |
| wstream.c:181 `xfree(buffer)` deleted | WBuffer struct leak per write. |
| wstream.c:122 `wstream_release_wbuffer(buffer)` deleted (fail path) | WBuffer and data leak on UV_ENOMEM or a synchronous uv_write error. |
| libuv_proc.c:175 `os_free_fullenv(env)` deleted | env array leak per job started with `env`. |

#### 5. ASSERT/LOG-ONLY

| Mutant | Reason |
|---|---|
| rstream.c:182 `assert(consumed <= available)` deleted | Assert only. |
| stream.c:42 assert `fd >= 0 && loop != NULL` -> `\|\|` | Assert only (all callers pass consistent args). |
| stream.c:127 `assert(handle != NULL)` deleted | Assert only; `handle` is always non-NULL by construction. |
| wstream.c:94 `assert(stream->write_cb == NULL)` deleted | Assert only. |

#### 6. UNREACHABLE IN TESTS

| Mutant | Condition needed |
|---|---|
| proc.c:388 `loop_poll_events(proc->loop, 0)` deleted (flush_stream) | Data must arrive in the pipe after the uv_run that handled SIGCHLD and before `proc_close_handles`. Everything the job wrote before exiting is drained in that same iteration (`uv__read` loops up to 32 reads, which covers a 64 KiB pipe), and the EOF case is still covered by the direct `read_cb(eof)`. So it needs a grandchild writing at that instant, or late PTY flip-buffer data (#3030). Both are races; amounts are nondeterministic. Port note: keep the poll. |
| proc.c:384 `type == Pty` -> `!=` | For pty jobs it skips `pty_proc_flush_master` (a `poll()` that pushes the kernel flip buffer), losing output only if the flip-buffer work is still pending (a kernel timing race). For uv jobs it polls a garbage fd (the high half of `uv.data`, inside the Channel union) with timeout 0: harmless. |
| rstream.c:74 `uv_read_stop` deleted | Callers: `invoke_read_cb` when the 4 KiB buffer is full (read callback did not consume) and `tinput_stop`. With reading left on, libuv turns the zero-length `alloc_cb` buffer into `UV_ENOBUFS` without reading (documented `uv_alloc_cb` behaviour), so there is no data loss, only a busy level-triggered epoll loop (CPU). The TUI case needs tty input in the window between `tui_terminal_stop` and `kill(0, SIGSTOP)` on suspend. |
| loop.c:175 `elapsed_s >= 2` -> `> 2` | Needs `uv_loop_close` to stay EBUSY at exit even after `uv_walk` closed everything; then the bail-out happens after 3 s instead of 2 s (timing only). |

#### 7. BOUNDARY

None.

## Appendix D: os/fs, env, fileio, stdpaths, dl, users

Agent triage. Tests proposed in REAL GAP rows were reworked where needed; section 1 lists the tests that landed.

Source base: /home/deb/projects/neovim-mutate-asan-tools (67ec3e45f0). os/users: 0 survivors.
Build config checked in /home/deb/projects/neovim-oracle-wave1/build/cmake.config/auto/config.h
(HAVE_XATTR and HAVE_READV defined; MSWIN not defined on Linux). `setfattr`/`getfattr` are NOT installed on
this machine, so test_writefile.vim `Test_write_with_xattr_support` is skipped by CheckExecutable: no test in
our runs gives a file xattrs.

#### Done earlier (in /tmp/foundry-tools/wave2-survivors-draft.md, not re-triaged)
fs.c:867, fs.c:362, fs.c:926, fs.c:463, fs.c:1024; env.c:456, env.c:477, env.c:164, env.c:525, env.c:630, env.c:938.

#### 1. REAL GAP

| Mutant | Reason / proposed test |
|---|---|
| fs.c:880 `xmalloc(max_vallen + 1)` -> `max_vallen - 1` (os_copy_xattr) | If every xattr on the file has an empty value, max_vallen stays 0 and the mutant calls `xmalloc((size_t)0 - 1)` = xmalloc(SIZE_MAX), so preserve_exit(E342) (or an ASAN allocation-size abort): nvim dies on `:w`. With non-empty values it is a 1-byte heap overflow written by the kernel (ASAN does not see it). **Functional test** (e.g. test/functional/ex_cmds/write_spec.lua): in the test process use LuaJIT FFI `ffi.cdef('int setxattr(const char*, const char*, const void*, size_t, int); ssize_t getxattr(const char*, const char*, void*, size_t);')`; write file `Xxattr` with one line, `setxattr('Xxattr','user.foundry','',0,0)`, `pending` if it returns -1 (ENOTSUP). In nvim: `set backupcopy=no writebackup nobackup`, `edit Xxattr`, `call setline(1,'changed')`, `write` (goes through bufwrite.c:1625 os_copy_xattr(backup, wfname)). Assert `assert_alive()`, the file reads `changed\n`, and FFI `getxattr('Xxattr','user.foundry',nil,0)` == 0 (attribute copied, empty). C: alive, attr present with length 0. Sure: high. Second `it` with `user.a='x'` value is optional (only ASAN-visible). This also covers the whole xattr path, which no run exercises without setfattr. |
| fs.c:1115 `return -1` -> `return -2` (os_file_mkdir, name ends in a separator) | The code becomes the error shown by writefile(): eval/fs.c prints `E482: Can't open file %s for writing: os_strerror(error)`. -1 = UV_EPERM, "operation not permitted"; -2 = UV_ENOENT, "no such file or directory". The existing test (vimscript/writefile_spec.lua:144) only checks the first error, E32. **Functional test** in writefile_spec.lua: `command('silent! call writefile([], "Xnodir.d/", "p")')` (directory does not exist) then `eq([[E482: Can't open file Xnodir.d/ for writing: operation not permitted]], api.nvim_get_vvar('errmsg'))`. Sure: high on the strerror text; medium that v:errmsg holds the last error under silent! (`:h :silent` says it is still set). If not, catch it with `exec_capture('messages')` after a pcall. |
| fs.c:718 os_write `error == UV_EAGAIN` -> `!=` | No production caller passes non_blocking=true (file writers assert !non_blocking; main.c/channel.c pass false), so the product cannot show it. Exported, so a **unit test** can: test/unit/os/fs_spec.lua, open the fixture file read-only (`os_open(file, ffi.C.kO_RDONLY, 0)`), `fs.os_write(fd, 'abc', 3, true)`. C returns UV_EBADF (-9, compare with `ffi.C.kUV_EBADF` or the libuv constant used elsewhere in the spec); mutant breaks and returns 0. Sure: high. (If unit-only gaps are out of scope, reclassify as EQUIVALENT: "all callers pass non_blocking=false".) |
| fs.c:658 os_readv `read_bytes < toread` -> `<=` | The existing **unit** test test/unit/os/fs_spec.lua 'can read zero bytes from a file' (`os_readv(fd, {0,0,0})` expects eof=false) should kill it: with toread=0 the mutant enters the loop, readv returns 0, so eof is set to true. It survived because this mutate run (asan/--survivors mode, mutate line 101-102) runs only functionaltest+oldtest. **No new test**: rerun the unit suite against this mutant to confirm. Through file_read the iov lengths are never 0, so functional tests cannot see it. |
| env.c:1109 home_replace `--dstlen > 0` -> `>= 0` (size_t, so always true) | When exactly 1 byte of dst is left at a name that starts with $HOME, C writes nothing and returns 0. The mutant writes '~' past the limit and returns 1. **Unit test** (test/unit/os/env_spec.lua): `os_setenv('HOME','/tmp/Xfoundry_home',1)`, `local dst = ffi.new('char[8]')`, `local r = cimp.home_replace(nil, to_cstr('/tmp/Xfoundry_home/x'), dst, 1, true)`; assert `0 == tonumber(r)` and `'' == ffi.string(dst)` (mutant: 1 and '~'). The static `homedir` may be NULL in unit tests; the $HOME branch still matches. Sure: high. In the product it is an off-by-one overflow at a full buffer (boundary). |
| env.c:802 remove_tail `pend - len - 1` -> `pend + len - 1` | vim_getenv("VIMRUNTIME") taken from 'helpfile' no longer strips "doc/": the mutant gives `<dir>/doc`, C gives `<dir>`. **Functional test** (one test with env.c:1272 below; e.g. test/functional/vimscript/environ_spec.lua): `mkdir -p Xa/doc Xb/doc`; `unlet $VIM`, `unlet $VIMRUNTIME`; `exe 'set helpfile=' .. fnamemodify('Xa/doc/help.txt', ':p')`; `eq(abs('Xa'), eval('$VIMRUNTIME'))` (no trailing slash). Sure: high (unlet $VIM keeps the $VIM/vim_runtime_dir branch out of play). |
| env.c:1272 vim_unsetenv_ext `STRICMP(var,"VIMRUNTIME") == 0` -> `!= 0` | The mutant clears didset_vimruntime when any other variable is unset, and keeps it set when $VIMRUNTIME is unset. Continue the test above: after the first eval (C sets didset_vimruntime=true), `unlet $FOUNDRY_X` (the mutant clears the flag here), then `exe 'set helpfile=' .. fnamemodify('Xb/doc/help.txt', ':p')`. C: did_set_helpfile sees didset_vimruntime and unsets $VIMRUNTIME, so `eval('$VIMRUNTIME')` == abs('Xb'). Mutant: the flag is false, so the value stays abs('Xa'). Sure: medium-high. |
| fileio.c:388 file_skip `write_pos = buffer + r_ret` -> `buffer - r_ret` | After a skip that ends inside a read chunk, write_pos < read_pos, so `(size_t)(write_pos - read_pos)` is huge. Every later file_read "comes from buffer" and never hits EOF: it reads stale arena bytes past the data. **Functional test** in test/functional/shada/errors_spec.lua style (wshada + `rshada!`): file = history entry `echo 1` (type 4, `mpack({0,'echo 1'})`), then unknown type 100 with 5000 NUL bytes (`'\100\000\205\019\136' .. ('\0'):rep(5000)`; >4096 so file_skip must os_read), then history entry `echo 2`. Assert `rshada!` gives no error, `histget(':', -1) == 'echo 2'` and `histget(':', -2) == 'echo 1'`. Mutant: after entry 3 the reader takes a stale 0x00 byte from the payload as the next type, so E576 "...Missing items are for internal uses only" (or garbage). The first entry must not be unknown (initial_fpos==0 takes the verify_but_ignore path). Sure: medium-high. |
| stdpaths.c:83 delete `memchrsub(NameBuff, '\\', '-', ...)` (get_appname namelike) | On Linux TO_SLASH is a no-op, so a backslash in $NVIM_APPNAME stays in the generated server socket name. **Functional test** next to '$NVIM_APPNAME relative path' in test/functional/options/defaults_spec.lua: copy it with `NVIM_APPNAME = 'rel\\app'` (valid: the spec already accepts 'a/b\\c'), `args_rm={'--listen'}`, short XDG_RUNTIME_DIR; `t.matches([[/rel%-app%.%d+]], api.nvim_get_vvar('servername'))`. Mutant: `/rel\app.<pid>.0`. Sure: high. |
| dl.c:42 `!libname \|\| !funcname` -> `&&` | A NULL libname: an unset env var gives a VAR_STRING with v_string NULL (eval_env_var). C returns false (E364). The mutant does uv_dlopen(NULL), which opens the main program, then dlsym finds getenv and returns $HOME. **Functional test** (new test/functional/vimscript/libcall_spec.lua, unix only): `eq('Vim(call):E364: Library call failed for "getenv()"', pcall_err(command, "call libcall($FOUNDRY_UNSET_VAR, 'getenv', 'HOME')"))`. A literal '' is not enough: it is a non-NULL "" and glibc dlopen("") also opens the main program. Sure: medium-high. |
| dl.c:58 delete `semsg("dlerror = ...")` after uv_dlsym fails | The old test uses `assert_fails(..., ['', 'E364:'])`, which accepts a missing first error. **Functional test** (same new spec): `t.matches('^Vim%(call%):dlerror = ".*Xdoesnotexist_', pcall_err(command, "call libcallnr('libc.so.6', 'Xdoesnotexist_', '')"))`. pcall_err returns the first error, as writefile_spec relies on for E32. Mutant: the first error is E364. Sure: high (glibc finds 'libc.so.6'). |

#### 2. EQUIVALENT

| Mutant | Reason |
|---|---|
| fileio.c:386 file_skip `r_ret > skip_remaining` -> `>=` | When equal, C does skip_remaining=0, leaves the loop, sets bytes_read+=size and returns size with read_pos=write_pos=buffer. The mutant sets read_pos=write_pos=buffer+r_ret, bytes_read+=size and returns size. Both leave the buffer empty with the same eof state. |
| fileio.c:396 file_skip `bytes_read += size - skip_remaining` -> `+` | Reached only when EOF stops the skip early. The return value is unchanged, so sd_reader_skip (only caller, shada.c:542) reports "file ended earlier" and reading stops. bytes_read is not read afterwards. |
| fileio.c:336 file_write `size < file_space` -> `<=` | When size == file_space, C flushes then buffers; the mutant fills the buffer exactly and flushes on the next write/close. File bytes are the same. Only a write error's timing could differ (disk full, not testable). |
| fileio.c:348 file_write `size < ARENA_BLOCK_SIZE` -> `<=` | After the flush, write_pos==buffer, so a 4096-byte block fits exactly. The mutant buffers instead of calling os_write directly: same bytes, written at flush/close. |
| fileio.c:356 file_write `wres >= 0` -> `> 0` | wres==0 is impossible: size >= 4096 here, writers are never non-blocking (assert), and blocking os_write returns size, or UV_UNKNOWN when write() returns 0. |
| fileio.c:215 file_flush `wres >= 0` -> `> 0` | Same reason: to_write > 0 and blocking os_write never returns 0 or a short count >= 0. |
| fileio.c:64 delete `FLAG(kFileReadOnly, O_RDONLY, ...)` | O_RDONLY == 0 on Linux, so os_open_flags is unchanged. `wr` is unused (`(void)wr`); only an assert is lost. |

#### 3. NOT COMPILED (Linux x86_64; MSWIN undefined)

| Mutant | Reason |
|---|---|
| fs.c:173 os_nodetype `"\\\\.\\"` check `==` -> `!=` | In the `#else // Windows` branch of `#ifndef MSWIN` (fs.c:153-169+). |
| fs.c:1239 os_fileinfo2 `p + 2` -> `p - 2` | Inside `#ifdef MSWIN` (fs.c:1236-1272). |
| fs.c:1248 os_fileinfo2 `leading_slashes - 2` -> `- 3` | Inside `#ifdef MSWIN` (fs.c:1236-1272). |
| env.c:304 delete `assert(end != NULL)` | Inside `#ifdef MSWIN` (env.c:281-319, GetEnvironmentStringsW branch). |

#### 4. MEMORY-ONLY (needs ASAN / LSan)

| Mutant | Reason |
|---|---|
| fs.c:402 delete `xfree(path_env)` (is_executable_in_path) | Leaks the os_getenv("PATH") copy. Nothing else changes. |
| stdpaths.c:141 delete `kv_destroy(data)` (xdg_remove_duplicate) | Leaks the token vector. Result string unchanged. |
| dl.c:51 delete `uv_dlclose(&lib)` after a failed uv_dlopen | Leaks libuv's lib.errmsg string. The handle is NULL, so nothing else. |
| dl.c:59 delete `uv_dlclose(&lib)` after a failed uv_dlsym | Leaks errmsg and one dlopen reference. In tests the library is libc, which is always mapped, so nothing is visible. |

#### 5. ASSERT/LOG-ONLY

| Mutant | Reason |
|---|---|
| fs.c:503 delete `ELOG("Failed to set CLOEXEC ...")` | Log line only (errno is saved before it and restored after). Also needs fcntl F_SETFD to fail. |
| fileio.c:113 delete `assert(!wr \|\| !non_blocking)` | Assert only. No caller opens a non-blocking writer. |
| fileio.c:334 delete `assert(fp->wr)` | Assert only. |

#### 6. UNREACHABLE IN TESTS

| Mutant | Condition needed |
|---|---|
| fileio.c:84 file_open `fd < 0` -> `fd <= 0` | os_open must return fd 0, so stdin must be closed. Nvim keeps fd 0 open (stdin or the embed RPC pipe, re-opened from the tty when reading "-"), and libuv/log fds would take a free fd 0 at startup first. |
| fileio.c:156 file_close `fp->fd < 0` -> `<= 0` | Same: a FileDescriptor never holds fd 0. file_open_stdin uses stdin_fd>0 or os_dup(0) (never 0 while 0 is open); file_open_buffer uses -1. |
| fileio.c:270 file_read `r_ret < 0` -> `<= 0` | Differs only if from_buffer>0, more is requested, and readv returns 0 without eof already set. For regular files and blocking pipes os_readv/os_read set eof on the earlier short read. Shada fread_len treats any short count the same, and 1-byte reads cannot be partial. Only a non-blocking stdin pipe returning EAGAIN mid-stream (`nvim -l -`) could show it: a timing race. |

#### 7. BOUNDARY
None new. env.c:1109 is also a product-level boundary (full home_replace buffer); see REAL GAP for its unit test.

