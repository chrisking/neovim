# Foundry budget and session log

## Monthly API cap

- **Spend alerts waived by Chris on 2026-12-16** ("focus on throughput"). No cap is set,
  and the agent does not open 50/80/100% spend issues. The session log below is still kept.

## Session log

One row per session. Wall time is approximate; "Spend" is API spend if known.

| Date       | Session | Phase / step | Wall time | Spend | Summary |
|------------|---------|--------------|-----------|-------|---------|
| 2026-12-16 | 1       | Phase 0      | see note  | n/a   | Installed toolchain (apt deps, rustup stable + clippy/rustfmt, cargo-nextest, cargo-fuzz, bindgen-cli, cbindgen, Zig 0.17.1), set up GitHub labels + pinned status issue #1, built nvim, ran baseline (2 passes per suite), wrote BASELINE/STATUS/BUDGET, opened Phase 0 approval issue. Phase 0 approved (#2); gate passed, PR #3 + merge-ready #4. Assessment: metrics + gcov coverage tooling (fixed broken upstream gcov build with a shim), PORTING/RULES/OWNERSHIP, approval issue #5. Drafted math oracle, approval issue #6. |
