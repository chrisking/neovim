# Foundry status

_Last updated: 2026-12-16_

## Where we are

**Wave 0: infrastructure and the `math` pilot are proven and waiting for merge.**

Merge order (each PR is gated; evidence in foundry/evidence/math.md):
1. #7 `oracle/math` (test/unit/math_spec.lua, approved in #6)
2. `port/infra` (rust/ workspace, CMake link, bindgen/cbindgen, abi-check, count-unsafe, diffrun)
3. `port/math` (math.c fully ported and deleted)
4. `foundry/assess` (assessment docs, tools, known flakes; independent of 1-3)

## Next (while waiting)
- Wave 1 oracles: sha256, base64, linematch, hashtab, garray, ... (coverage gaps first).
- `foundry/bin/mutate` (mutation smoke test, approved as part of every oracle step).

## Open questions for Chris
- Gate handling of known flakes (see the needs-chris issue).
- RULES.md §2 wording: safe `extern "C" fn` when there are no raw pointers.
