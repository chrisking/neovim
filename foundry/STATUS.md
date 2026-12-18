# Foundry status

_Last updated: 2026-12-18_

## Where we are

**Wave 0 done (2026-12-17):** infra (#8) and the `math` pilot (#9) are merged.

**Wave 1 done (2026-12-18):** nine modules ported and merged in #21 (validate, base64,
sha256, ugrid, garray, arabic, linematch, multiqueue, hashtab). `lua/base64` stays a
C boundary (#19). Gate on 16a48901f2: functional 10525/80 skip, unit 828,
old 5029/642/0.

**Wave 2 (OS, event loop, channels, RPC): port step, 29 of 29 modules in.** The oracle (#24) and the plan
answers (#25) were approved on 2026-12-18. Modules are stacked on `port/wave2`
(worktree ../neovim-port-w2), one commit each, for one combined PR (as #20). Each
module passes clippy, abi-check, its oracle specs and a diffrun session against
pure C (18fe74e2cb):

| module | diffrun |
|--------|---------|
| os/mem | n/a (no callers in src/; mem_spec) |
| os/dl | os_dl/libcall.vim, same |
| os/time | os_time/localtime.vim, same |
| os/users | os_users/names.vim, same |
| msgpack_rpc/packer | msgpack_packer/dump.vim, same (ext8 #23 excluded) |
| os/fileio | os_fileio/io.vim, same |
| event/time | event_time_signal/timers.vim, same |
| event/signal | event_time_signal/timers.vim, same |
| event/stream | event_streams/jobs.vim, same |
| event/wstream | event_streams/jobs.vim, same |
| event/rstream | event_streams/jobs.vim, same |
| event/loop | event_loop/poll.vim, same |
| os/stdpaths | os_stdpaths/xdg.vim, same |
| os/proc (Linux code; BSD/Windows stay in C, Q13) | os_proc/children.vim, same |
| msgpack_rpc/unpacker | msgpack_unpacker/rpc.vim, same |
| event/socket | event_socket/servers.vim, same |
| msgpack_rpc/server | msgpack_server/list.vim, same |
| os/signal | os_signal/signals.vim + autowrite.vim, same |
| os/lang (Linux code, Q13) | os_lang/language.vim, same |
| event/libuv_proc | event_libuv_proc/spawn.vim, same |
| os/pty_proc_unix (Linux parent side; child stays in C, Q9) | os_pty_proc/pty.vim, same |
| event/proc | event_proc/stop.vim, same |
| log (logmsg + formatting stay in src/nvim/log_shim.c, Q1) | log/logfile.vim, same |
| os/input | os_input/keys.vim, same |
| os/fs (Linux code, Q13) | os_fs/files.vim, same |
| os/env (Linux code, Q13; auto/pathdef.h stays included from env.c) | os_env/env.vim, same |
| msgpack_rpc/channel (Linux code, Q13) | msgpack_channel/rpc.vim, same |
| channel (Linux code, Q13) | channel/chan.vim, same |
| os/shell (Linux code, Q13) | os_shell/shell.vim, same |

Shared pieces added to nvim-sys: event-loop helpers (`LOOP_PROCESS_EVENTS_UNTIL`),
`create_event`, `elog!`/`dlog!`/`ilog!` (plan Q1/Q2) and an `EXITFREE` constant read
from the C flags (plus a `gcov_flush()` for USE_GCOV builds). Ported crates call each
other directly (wstream/rstream -> stream, proc -> libuv_proc/rstream/stream).
os/pty_proc_unix keeps C's `cfsetispeed(termios, 38400)` (not `B38400`): glibc
rejects it and pty jobs start at "speed 0 baud"; the diffrun session pins it.
(The header said 25 while the table held 26 rows; corrected.)
Prove step done (2026-12-18): all 26 diffrun sessions rerun at the head match pure C
(event_streams/jobs.vim was made independent of pipe chunking in 4767ef5a9e; the C
reference itself varied). Gate on 4767ef5a9e: functional 10570 pass / 80 skip, unit
840 / 1 skip, old 5029 / 642 / 0, abi-check 39 modules, 372 functions. Evidence packs
in foundry/evidence/ (29 wave 2 crates, 303 ported functions).
Graduate step: PR #26 (port/wave2 → rust-port) and merge-ready issue #27 are open,
waiting for Chris. While waiting: the wave 3 assessment and oracle.
Note for the PR: 4de6d36958 (SAFETY comment moves) also picked up the staged
deletion of log.c, so that one commit does not build on its own; f7ebf93323
completes it. Pushed history is not rewritten. The ASAN pass over the memory-only survivors is
running on two slots.

## Open questions for Chris
- None open (#19, #20 approved 2026-12-17; #23, #25 approved 2026-12-18).
- To raise with the oracle PR: test/unit/os/fs_spec.lua `os_readv` tests silently skip
  (FFI lacks `struct iovec`); fixing that means changing an existing test.
- test/unit/hashtab_spec.lua (wave 1) is not stylua 2.7.0 clean (formatting only).
