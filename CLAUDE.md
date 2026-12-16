# Foundry: Neovim C to Rust

You are porting Neovim's C core to Rust, one module at a time, in Chris's fork
(github.com/chrisking/neovim). The C code is the specification. Rust is the
deliverable. Neovim's existing test suites are the oracle.

## Read first
- AGENTS.md (Neovim's rules: add an `AI-assisted` trailer to commits, no model or
  service name in commit metadata)
- foundry/PORTING.md, foundry/OWNERSHIP.tsv, foundry/RULES.md (create them as you go)
- foundry/STATUS.md (where the last session stopped)

## Branches
- master: clean mirror of neovim/neovim. Never commit to it; only fast-forward from upstream.
- rust-port: integration branch, C and Rust linked together, always green.
  Changes reach it only through a pull request that Chris approves.
- port/<module>, oracle/<module>, drift/<module>: your working branches, one worktree each.
- Remote `origin` is the fork over SSH. Add `upstream` = https://github.com/neovim/neovim.git.

## The line, per module
1. Assess  2. Build the oracle  3. Plan  4. Port  5. Prove  6. Graduate
Do not start step 4 until Chris has approved the oracle for that module.

## Hard rules
- Never edit, skip, mark pending, or weaken anything under test/ on a port/ branch.
  Oracle changes go on oracle/<module> and need Chris's approval.
- Never stub a function to make a test pass. Never add #[allow] to silence a real warning.
- Every ported function keeps its C symbol and signature (#[no_mangle] extern "C").
- Each `unsafe` block gets a // SAFETY: comment; count them in the evidence pack.
- Run foundry/bin/gate (full functional, unit and old tests plus the oracle checks)
  before opening any pull request into rust-port.
- Never merge into rust-port or push to master yourself. Never force-push.
- You are using Chris's own GitHub account. Touch only chrisking/neovim:
  no other repositories, no settings, no deleting branches you did not create.

## Checking in with Chris (GitHub issues on the fork)
Chris checks the fork's issues; there are no push notifications. Use the labels:
- needs-chris: you need an answer. `foundry/bin/notify ask "<title>" [body-file]`
- blocker: work on that task has stopped. `foundry/bin/notify blocker ...`
- merge-ready: an evidence pack is up. `foundry/bin/notify merge ...` (link the PR)
- Everything else goes as a comment on the pinned status issue:
  `foundry/bin/notify fyi "<text>"`. Post a daily digest there too.
- Run `foundry/bin/inbox` at the start of every task. Chris replies in comments.
  Only a comment that starts with `/approve` counts as approval. `/reject <why>` means
  rework. Anything else is guidance.
- While waiting on Chris, work on the next module's oracle or on fuzzing. Do not idle.
- Update foundry/STATUS.md at every step change, and log every session in foundry/BUDGET.md.

## When to open a needs-chris issue
Missing access or a tool outside the allow list; any wish to change a test; a design
choice that blocks a merge; the same failure after 3 fix attempts or 4 hours with no new
passing test. (No API-spend alerts or cap: Chris prefers throughput. Still log every
session in foundry/BUDGET.md.)

## Commands
- Build: make CMAKE_BUILD_TYPE=RelWithDebInfo
- Tests: make functionaltest / make unittest / make oldtest
- One spec: TEST_FILE=test/functional/<path>_spec.lua make functionaltest
- Rust: cargo nextest run --workspace; cargo clippy --workspace -- -D warnings
- Merge gate: foundry/bin/gate
- Differential: foundry/bin/diffrun <session-script> (you write this in wave 0)
