# Wave 1: surviving mutants and what the oracle does about them

The mutation smoke test (`foundry/bin/mutate`, reports beside this file) ran 133 mutants
in the tested functions of the ten wave 1 modules: 109 killed, 24 survived. Each
survivor is classified below. "Killed by" lines were checked with
`foundry/bin/kill-check`: the spec passes on C and fails on the mutant.

## Real gaps, now covered by new oracle tests

| Mutant | Why the old tests missed it | New test | Result |
|---|---|---|---|
| validate.c:95 `return false` -> `return true` | Tests checked the error text only; the call still went on to change the buffer | `test/functional/api/validate_spec.lua` | killed (set_lines, set_text) |
| arabic.c:240 `initial \|\| medial` -> `&&` | Only harakat (FATHA, SHADDA, ...) have a medial but no initial form, and the screen code always draws them composed on a base cell | `test/unit/arabic_spec.lua` (calls the exported `arabic_shape`) | killed |
| linematch.c:104 `e2[j] + 1` -> `+ 2` | Needs 3 buffers; found by `foundry/bin/mutant-hunt` (case 31 of 600) and shrunk to 3+1+2 lines | `test/functional/editor/diff_linematch_spec.lua` | killed |
| ugrid.c:66 `right >= left` -> `right > left` | No test scrolls a one-column region | `test/unit/tui/ugrid_spec.lua` | killed (assertion) |

Functions no test called at all now have tests:
- `multiqueue_purge_events`: `test/unit/multiqueue_purge_spec.lua`.
- `ugrid_init`, `ugrid_free`: `test/unit/tui/ugrid_spec.lua`.
- hashtab growth, shrink, probe order, `HI_KEY_REMOVED` and locking: `test/unit/hashtab_spec.lua`.

The probe order matters: it decides the order in which Vimscript dicts iterate.

## Equivalent: no input can tell them apart

| Mutant | Reason |
|---|---|
| linematch.c:133 `matched >= 2` -> `>= 3` | `matched` counts pairs of buffers with a line, k(k-1)/2: 0, 1, 3, 6, ... It is never 2. 3000 hunted cases agree. |
| linematch.c:49 `k == 0` -> `k != 0` | Swaps which string is scanned first; the count is symmetric. |
| linematch.c:93 `j < s2len` -> `<=` | Writes one extra column that is never read. |
| linematch.c:261 `-1` -> `-2` | Sentinel compared only against values >= 0. |
| arabic.c:175 `<` -> `<=` | Equality is returned on the line before. |
| ugrid.c:52 `count > 0` -> `>= 0` | count 0 copies each row onto itself either way. |
| hashtab.c:320 `+ 1` -> `- 1` | Dead branch: every caller passes `minitems == 0`. |
| hashtab.c:333 `<` -> `<=` | `oldsize` is a power of two, so `filled * 3 == oldsize * 2` never holds. |
| lua/base64.c:68 `return 1` -> `return 2` | The only caller (`stdlib.c`) ignores the return value. |

## Equivalent in this build: assertions and logging

Assertions are live in RelWithDebInfo, but deleting or weakening one changes nothing
unless the invariant is already broken:
- base64.c:187
- multiqueue.c:201, 227, 231
- linematch.c:337
- ugrid.c:66 `&&` -> `||`

Two survivors only change debug output:
- garray.c:79, a `WLOG` line
- hashtab.c:184, `hash_debug_results`

## Memory-only: a leak or a dangling link, not wrong output

| Mutant | Effect |
|---|---|
| multiqueue.c:289 `xfree(data)` deleted | Leak per one-shot event |
| lua/base64.c:28 `xfree(ret)` deleted | Leak per `vim.base64.encode()` |
| multiqueue.c:121 `QUEUE_REMOVE(q)` deleted | A freed child stays linked into its parent |

The test suites check results, not memory, so these need a sanitizer build to kill.
Proposed: run mutants of this class in one ASAN/UBSAN slot (`ENABLE_ASAN_UBSAN=ON`).

## Hazards found while writing the tests (for the port)

- `arabic_shape(0xfeff, ...)`: `A_is_ok` accepts the byte order mark, but it is not in
  the table, so `curr_a` is NULL and gets dereferenced. The one caller filters it out
  with `ARABIC_CHAR`. The Rust port must not dereference it; keep the exact behaviour
  for every input that can reach it.
- `hash_removed` is an exported data symbol whose address is the removed-key sentinel
  (`HI_KEY_REMOVED`). The port must keep it as a C-visible static with the same name.
