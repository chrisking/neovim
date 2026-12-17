# Foundry status

_Last updated: 2026-12-16_

## Where we are

**Assessment (step 1): in progress.** Chris approved Phase 0 on #2 (2026-12-16 23:31Z).
Working on branch `foundry/assess` (worktree `../neovim-assess`). Phase 0 docs go to
rust-port as a PR from `foundry/phase0` once the gate passes.

## Done in Phase 0
- Toolchain: apt build deps (build-essential, cmake, ninja, gettext, curl, unzip, git, clang,
  libclang-dev, bear, valgrind, ccache); Zig 0.17.1 in `~/.local` (needed for the bundled
  libghostty-vt); rustup stable 1.100.1 with clippy and rustfmt; cargo-nextest 0.9.154,
  cargo-fuzz 0.13.2, bindgen-cli 0.73.2, cbindgen 0.29.4.
- GitHub: labels foundry, needs-chris, blocker and merge-ready; pinned status issue #1;
  `STATUS_ISSUE=1` in `~/.config/foundry/github.env`.
- nvim builds clean (RelWithDebInfo).
- Baseline in `foundry/BASELINE.md`: 0 failures and 0 flakes across 2 runs of each suite.
- CLAUDE.md: API-spend alerts removed, at Chris's request (2026-12-16).

## Next
1. When Chris approves: Assess. Map the C modules, find their dependencies and test
   coverage, and propose a port order in `foundry/PORTING.md` and `foundry/OWNERSHIP.tsv`.
   Start `foundry/RULES.md`.
2. Wave 0 tooling: `foundry/bin/diffrun`, and a `rust/` Cargo workspace linked into the
   CMake build.

## Assessment progress
- [x] Static metrics per module: `foundry/bin/assess-metrics` -> `foundry/assess/metrics.tsv`
- [x] Draft technical rules: `foundry/RULES.md`
- [x] gcov coverage of every module: `foundry/bin/coverage` -> `foundry/assess/coverage*.tsv`
      (88.8% lines / 94.7% functions overall; needed a gcov shim, see PORTING.md §5)
- [x] Port order + waves in `foundry/PORTING.md`, per-module table in `foundry/OWNERSHIP.tsv`
- [ ] needs-chris issue: approve assessment and the [proposed] rules (waiting)

## While waiting
- PR #3 (Phase 0 docs) waits on Chris's merge (merge-ready issue #4).
- [x] Pilot oracle for `math` drafted on `oracle/math` (5db1cb9bab): 14 unit tests, all pass
  on C, 3/3 hand mutants caught. Sent for `/approve` in #6.

## Open questions for Chris
- #5 needs-chris: approve assessment (waves, pilot, [proposed] rules).
- #6 needs-chris: approve the math oracle.
- #4 merge-ready: PR #3.
