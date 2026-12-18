# Foundry status

_Last updated: 2026-12-18_

## Where we are

**Wave 0 done (2026-12-17):** infra (#8) and the `math` pilot (#9) are merged.

**Wave 1 done (2026-12-18):** nine modules ported and merged in #21 (validate, base64,
sha256, ugrid, garray, arabic, linematch, multiqueue, hashtab). `lua/base64` stays a
C boundary (#19). Gate on 16a48901f2: functional 10525/80 skip, unit 828,
old 5029/642/0.

**Wave 2 (OS, event loop, channels, RPC): oracle step** on `oracle/wave2`.
- Mutation pool over the 28 modules: 686 mutants, 493 killed, 162 survived, 40 equivalent
  by identical object.
- Every survivor is triaged in foundry/assess/mutants/SURVIVORS-wave2.md.
- 32 new or changed spec files. Each kill-check is confirmed: 57 mutants killed.
- The C bug found by the triage (msgpackdump ext8 length) is fixed on rust-port by
  decision #23 (option 3). It is recorded in foundry/DIVERGENCE.md.
- Next: an ASAN pass over the memory-only survivors, the gate on oracle/wave2, then
  the oracle PR and an approval issue. No wave 2 porting until Chris approves.
- Draft plan: foundry/plans/wave2.md.

## Open questions for Chris
- None open (#19, #20 approved 2026-12-17; #23 approved 2026-12-18, option 3).
- To raise with the oracle PR: test/unit/os/fs_spec.lua `os_readv` tests silently skip
  (FFI lacks `struct iovec`); fixing that means changing an existing test.
- test/unit/hashtab_spec.lua (wave 1) is not stylua 2.7.0 clean (formatting only).
