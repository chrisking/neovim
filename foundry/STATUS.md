# Foundry status

_Last updated: 2026-12-16_

## Where we are

**Phase 0 (setup and baseline): done. Waiting for Chris to `/approve` before assessment starts.**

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

## Open questions for Chris
- Phase 0 approval issue (needs-chris).
