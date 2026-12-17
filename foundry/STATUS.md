# Foundry status

_Last updated: 2026-12-17_

## Where we are

**Wave 0 done (2026-12-17):** infra (#8) and the `math` pilot (#9) are merged. math.c is gone.

**Wave 1 (pure leaves): oracle step.** sha256, base64, lua/base64, linematch, arabic,
hashtab, garray, api/private/validate, tui/ugrid, event/multiqueue.

Mutation smoke test done: 133 mutants, 109 killed, 24 survived. All 24 are classified in
foundry/assess/mutants/SURVIVORS.md. The 4 real gaps now have new oracle tests on
`oracle/wave1`, each checked to kill its mutant. Next: gate, PR, and one needs-chris
issue to approve all ten wave 1 oracles. After /approve, port in the order given in
foundry/plans/wave1.md, validate first.

In flight:
- `oracle/wave1`: new specs for arabic, hashtab, multiqueue purge, ugrid, API
  validation and 3-buffer linematch.
- `foundry/mutate-tools`: mutate shards/timeouts, `mutant-hunt`, `kill-check`.

## Open questions for Chris
- None open.
