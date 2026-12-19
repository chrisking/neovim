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

**Wave 3 (13 modules): oracle merged (#29, #30); port step**, on `port/wave3`
(worktree ../neovim-port-w3).
- Ported and integrated: profile, fuzzy, cmdhist, digraph, keycodes (keycodes_table.c
  stays a C boundary), map + map_glyph_cache, charset, path, mbyte.
- In progress: strings, memory (agents), then message last (plan Q12).
- Integrated checks at 38ca1edabd: unit 840, oldtest 5029/0 errors, every wave 3
  diffrun session `same`.
- C bugs found by porting, all upstream too, fixed in C on `oracle/wave3-cbugs` with a
  test and a DIVERGENCE.md row each and merged into port/wave3:
  #28 (usercmd, 'comments', keymap_unload, trunc_string), #33 (histget INT_MIN; the
  :rshada use-after-free is fixed on port/wave3), #34 (mapset long lhs, 'cinoptions',
  'path' `**N`). The C-fix PR is still to open.
- Timing above the 5% line (plan Q7): mbyte toupper()/tolower() about +9% (lost LTO
  inlining across the C/Rust boundary). Re-measure on a quiet machine for the PR.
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
