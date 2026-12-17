# Test baseline (pure C, before any Rust)

- Commit: `8c792f136b` (rust-port; upstream base `3a4418347e`)
- Date: 2026-12-16
- Host: Debian 13 (trixie), x86_64, 16 cores, 31 GiB RAM
- Build: `make CMAKE_BUILD_TYPE=RelWithDebInfo` (gcc 14.2, Zig 0.17.1 for bundled libghostty-vt)
- Method: each suite ran **twice**, one after another (never in parallel). A test is
  **flaky** if it passes in one run and fails in the other. Logs: `build/baseline-logs/` (not committed).

## Counts

| Suite          | Tests  | Pass   | Fail | Error | Skipped | Flaky | Wall time (pass 1 / 2) |
|----------------|--------|--------|------|-------|---------|-------|------------------------|
| functionaltest | 10598  | 10518  | 0    | 0     | 80      | 0     | 284 s / 305 s          |
| unittest       | 787    | 786    | 0    | 0     | 1       | 0     | 23 s / 31 s            |
| oldtest        | 5029   | 4387   | 0    | -     | 642     | 0     | 94 s / 93 s            |

Notes:
- functionaltest: 80 skipped = 51 listed + 25 N/A (not listed) + 4 NVIM_TEST_INTEG. The skip
  list was identical in both runs.
- unittest: one skip, `test/unit/eval/typval_spec.lua:2383` (marked in the spec itself).
- oldtest prints Executed/Skipped/Failed only. "Pass" here is Executed minus Skipped minus Failed.

## Rule for the gate

Any failure in `foundry/bin/gate` is a regression from this baseline, because the baseline
has **zero** failures and **zero** flakes. Gaining a skip also counts as a regression unless
it is explained.

## Skips caused by tools missing on this host

These skips come from the environment, not from Neovim. Installing the tools would bring
more code under the oracle:
- `inotify-tools` (3 tests), `fish` (1), Python `neovim` module (1)
- locales `tr_TR.UTF-8`, `sv_SE.UTF-8` (1 each)
- powershell (3): Windows-oriented, leave skipped
