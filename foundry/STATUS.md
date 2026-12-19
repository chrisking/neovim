# Foundry status

_Last updated: 2026-12-18_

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

**Wave 3 (message, strings, mbyte, path, digraph, charset, memory, profile, fuzzy,
keycodes, cmdhist, map, map_glyph_cache): oracle step**, on `oracle/wave3`
(worktree ../neovim-oracle-wave3).
- Mutation pool: 545 mutants, 430 killed, 15 identical object, 100 survived.
- Triage (foundry/assess/mutants/SURVIVORS-wave3.md): 42 real gaps, 40 equivalent,
  9 memory-only, 4 assert/log-only, 3 unreachable in tests, 1 boundary, 1 not compiled.
- Three C bugs found, all present upstream: #28 asks Chris to pin or fix them.
- New specs kill 40 of the 42 real gaps (kill-check each); the other 2 wait on #28.
- Plan draft: foundry/plans/wave3.md (printf C shim, map.c generics, asserts, speed).
- Gate passed on c03cd6a6d0 (functional 10606/80, unit 840, old 5029/642/0).
- **Oracle PR #29 open; approval issue #30.** Porting waits for `/approve`.
- ASAN pass over the 9 memory-only survivors: 7 killed (SURVIVORS-wave3.md §5).

**Wave 4 (26 core-editor modules, 55k lines): oracle step started.** Mutation pool
of 1190 mutants on 7 slots at b58be8eb3a, started 2026-12-18 22:16 (est. 15-20 h).
Slot 7 is kept free for wave 3 follow-up kill-checks.

## Open questions for Chris
- #28 (open): three C bugs found by wave 3 triage — pin current behaviour or fix?
- #30 (open): approve the wave 3 oracle (#29) and plan answers.
- #31 (open): mutate tool improvements (--asan, --survivors), gated, ready to merge.
- To raise with the oracle PR: test/unit/os/fs_spec.lua `os_readv` tests silently skip
  (FFI lacks `struct iovec`); fixing that means changing an existing test.
- test/unit/hashtab_spec.lua (wave 1) is not stylua 2.7.0 clean (formatting only).
