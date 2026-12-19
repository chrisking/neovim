# Foundry status

_Last updated: 2026-12-19_

## Where we are

**Wave 0 done (2026-12-17):** infra (#8) and the `math` pilot (#9) are merged.

**Wave 1 done (2026-12-18):** nine modules ported and merged in #21 (validate, base64,
sha256, ugrid, garray, arabic, linematch, multiqueue, hashtab). `lua/base64` stays a
C boundary (#19). Gate on 16a48901f2: functional 10525/80 skip, unit 828,
old 5029/642/0.

**Wave 2 done (2026-12-18):** 29 modules ported and merged in #26 (approved in #27).
Gate on 4767ef5a9e: functional 10570/80 skip, unit 840, old 5029/642/0; 303 functions
in Rust, 7 stay in C (platform-only, the logmsg shim, the pty child). Evidence packs
are in foundry/evidence/.

**Wave 3 (13 modules): ported; port PR open** from `port/wave3` (worktree
../neovim-port-w3). Oracle merged in #29 (approved in #30).
- All 13 modules in Rust: profile, fuzzy, cmdhist, digraph, keycodes, map,
  map_glyph_cache, charset, path, mbyte, strings, memory, message. That is 576
  functions (468 plus 105 map instantiations plus 3 printf entry points).
- New C boundary files (OWNERSHIP `C-boundary`): keycodes_table.c (Q5),
  strings_printf_shim.c and message_shim.c (Q1), memory_exitfree.c (Q3).
- Every wave 0–3 diffrun session (52) is identical to pure C at the head. Evidence
  packs are in foundry/evidence/ (13 new).
- C bugs found by porting, all upstream too, each fixed with a test and a
  DIVERGENCE.md row:
  - #28, #33 and #34 (8 bugs) in PR #36;
  - #35 (printf negative `*` width) in PR #38;
  - #33 `:rshada` use-after-free in PR #41.

  All three PRs are merged.
- **Open before wave 3 counts as resolved: #40.** `json_encode()` is about 21% slower
  than C. About 2/3 of that is the two-pass printf shim path and 1/3 is
  `utf_printable`. Chris chose to accept it for the PR (`/approve a`) and pick it up
  before declaring wave 3 done. All other timing cases are within 5% or faster.
- Still reachable upstream aborts (strict getdigits_int on user input), not in wave 3
  modules: `:sign place 2147483648`, and similar parses in syntax.c, diff.c, window.c,
  spellfile.c, change.c, debugger.c. Recorded for their waves.
- `RUST-PORT.md` (repo root) explains the port and how to verify it; it ships with the
  wave 3 port PR.

**Paused after wave 3 (Chris, 2026-12-19).** No wave 4 work until Chris resumes it.
The wave 4 mutation pool (1190 mutants at b58be8eb3a) was stopped with 35 of 60 tasks
done (7 interrupted, 18 not started); reports are in ../neovim-mutate-asan-tools/foundry/assess/mutants/, the remaining
task list in /tmp/foundry-tools/wave4-tasks.txt (copy kept with the reports).

## Open questions for Chris
- To raise with the oracle PR: test/unit/os/fs_spec.lua `os_readv` tests silently skip
  (FFI lacks `struct iovec`); fixing that means changing an existing test.
- test/unit/hashtab_spec.lua (wave 1) is not stylua 2.7.0 clean (formatting only).
