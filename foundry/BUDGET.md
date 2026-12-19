# Foundry budget and session log

## Monthly API cap

- **Spend alerts waived by Chris on 2026-12-16** ("focus on throughput"). No cap is set,
  and the agent does not open 50/80/100% spend issues. The session log below is still kept.

## Session log

One row per session. Wall time is approximate; "Spend" is API spend if known.

| Date       | Session | Phase / step | Wall time | Spend | Summary |
|------------|---------|--------------|-----------|-------|---------|
| 2026-12-16 | 1       | Phase 0      | see note  | n/a   | Installed toolchain (apt deps, rustup stable + clippy/rustfmt, cargo-nextest, cargo-fuzz, bindgen-cli, cbindgen, Zig 0.17.1), set up GitHub labels + pinned status issue #1, built nvim, ran baseline (2 passes per suite), wrote BASELINE/STATUS/BUDGET, opened Phase 0 approval issue. Phase 0 approved (#2); gate passed, PR #3 + merge-ready #4. Assessment: metrics + gcov coverage tooling (fixed broken upstream gcov build with a shim), PORTING/RULES/OWNERSHIP, approval issue #5. Drafted math oracle, approval issue #6. |
| 2026-12-17 | 2       | Assess → wave 0 | see note  | n/a   | #5/#6 approved, #3 merged. Oracle PR #7. Built wave 0 infra (rust/ workspace, CMake link, bindgen/cbindgen, abi-check, count-unsafe, diffrun) PR #8. Ported math.c (7 functions, file deleted) PR #9 with evidence pack. Found and measured 2 C flakes. Assessment PR #10; merge-ready #11; flake policy/RULES question #12. |
| 2026-12-17 | 3       | Wave 1 oracle | see note  | n/a   | Gate-flakes PR #13 merged. Mutation smoke test of wave 1 (133 mutants, 8 parallel slots; fixed a hung-build stall that cost ~2 h): 109 killed. Triaged the 24 survivors, wrote mutant-hunt and kill-check, and found a 3-buffer linematch input. Six new oracle specs, each checked to kill its mutant; oracle/wave1 gated. |
| 2026-12-17 | 4       | Wave 1 port   | see note  | n/a   | Oracle #15 and tools #17 merged, #16/#18 approved. stylua installed. Ported 9 of 10 wave 1 modules on port/* branches (validate, base64, sha256, ugrid, garray, arabic, linematch, multiqueue, hashtab), each with a diffrun session identical to pure C. Opened design issue #19 (lua/base64). Ran the wave 2 mutation pool on 8 slots (restarted once after the session ended). |
| 2026-12-18 | 5       | Wave 1 merge → wave 2 oracle | see note | n/a | #21 merged (wave 1 done), #22 closed, #19/#20 approved. Wave 2 pool triaged (162 survivors, 4 agents + identical-object check). 32 new or changed specs on oracle/wave2, 57 mutants confirmed killed by kill-check. Found a C bug (msgpackdump ext8 length) → #23 → fixed on rust-port (option 3) and recorded in DIVERGENCE.md. mutate keeps per-suite logs; ASAN rerun of the base check started. |
| 2026-12-18 | 6       | Wave 2 port  | see note  | n/a   | #24 merged, #25 approved. Ported 22 of 29 wave 2 modules on port/wave2 (one commit each, clippy + abi-check + specs + a diffrun session identical to pure C). The diffrun sessions caught a pty termios speed difference before commit. log keeps logmsg in a C shim (Q1); pty child stays C (Q9). ASAN pass over memory-only survivors ran on two slots alongside. |
| 2026-12-18 | 7       | Wave 2 port → prove | see note | n/a | Ported os/input, os/fs, os/env, msgpack_rpc/channel, channel and os/shell, completing wave 2 (29 of 29 crates; the earlier running counts were one low). ASAN pass over memory-only survivors: 16 of 21 killed (SURVIVORS-wave2.md §4). Reran every diffrun session at the head; fixed one chunking-dependent session. Gate passed on 4767ef5a9e; 29 evidence packs. |
| 2026-12-18 | 8       | Wave 2 merge → wave 3 oracle | see note | n/a | #26 merged, #27 approved and closed. Wave 3 pool (545 mutants, 8 slots) triaged by 4 agents: 100 survivors, 42 real gaps, 3 C bugs (#28). 4 agents wrote specs; kill-check confirms 40 mutants killed, each spec passed 3 runs. Plan draft surveyed all 13 modules. Gate passed; oracle PR #29, approval issue #30. |
