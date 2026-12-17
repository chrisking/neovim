# Porting plan: Neovim C core to Rust

_Assessment of 2026-12-16 on `8c792f136b`. Regenerate the data with:_
`foundry/bin/assess-metrics > foundry/assess/metrics.tsv` (after a normal build),
`foundry/bin/coverage build && foundry/bin/coverage run && foundry/bin/coverage report`,
then `foundry/bin/assess-rank`.

## 1. Scope

| | Modules | C lines |
|---|---|---|
| In scope: `src/nvim/**/*.c` | 177 | 337,208 |
| Out of scope (vendored): cjson, lpeg, mpack, xdiff, tui/termkey | 23 | - |
| Out of scope: generated code (`build/src/nvim/auto`), Lua runtime, `src/` tools | - | - |

A "module" is one `.c` file. The rules for what "ported" means are in `foundry/RULES.md`.

## 2. What the data says

**The tests already cover the C code well.** gcov over all three suites (Debug build,
release-equivalent pass counts): **88.8% of lines, 94.7% of functions**.

| Tier | Line coverage | Modules | C lines | What the oracle step means |
|---|---|---|---|---|
| A | ≥ 90% | 140 | 301,811 | Review the coverage gaps, run a mutation smoke test, done |
| B | 75–90% | 28 | 31,137 | Add targeted tests for the uncovered paths on `oracle/<m>` |
| C | 50–75% | 6 | 4,220 | Real oracle work first: marktree, log, tui/terminfo, eval/deprecated, lua/secure, api/events |
| D | < 50% | 3 | 40 | Trivial or dead: eval/gc, os/mem, lua/api_wrappers |

- 172 of 7,809 functions are never called by any test (`foundry/assess/coverage-functions.tsv`,
  calls = 0). Every one gets either a new Neovim test (oracle branch) or, when nothing
  in Neovim calls it (dead code such as `xctz`), a Rust-side test plus a note.
- **Line coverage is not the same as an oracle.** A line can run without any assertion on
  its result. So the oracle step for each module adds a **mutation smoke test**: apply ~20
  automated mutations to the module's C code (flip comparisons, drop statements, off-by-one)
  and require the suites to catch most of them. Surviving mutants show where tests are
  missing, even in tier A.

**The dependency graph is one big tangle.** Function-level edges come from `nm` (not includes),
and the graph has the usual large cycle through message, eval, buffer, window and option.
That doesn't block us: C and Rust link into one binary, so a Rust function can call any C
function and the other way round. The port order is chosen for **oracle strength,
size and global-state use**, not for dependency order.

**Global state is concentrated.** `globals.h` variables are defined in main.c. option (431
globals used), ex_docmd (156), message (108) and normal (102) are the heavy users. They go late,
after the modules whose state they touch are in Rust.

## 3. Waves

Each module goes through Assess → Oracle (Chris `/approve`) → Plan → Port → Prove → Graduate.
Within a wave, modules move independently and in parallel. A later wave can start
before the earlier one has fully graduated.

| Wave | Theme | Modules | C lines | Why here |
|---|---|---|---|---|
| 0 | **Infrastructure + pilot (`math`)** | 1 | 112 | Prove the whole pipeline end to end on the smallest real module |
| 1 | Pure leaves | 10 | 2,524 | sha256, base64, lua/base64, linematch, arabic, hashtab, garray, api/private/validate, tui/ugrid, event/multiqueue. No/low deps, tier A, mostly no globals |
| 2 | Event loop, OS layer, RPC | 29 | 13,070 | event/*, os/*, msgpack_rpc/*, channel, log. Sets up the libuv bindings everything later uses |
| 3 | Core utilities (high fan-in) | 13 | 21,227 | memory (fan-in 162), strings, charset, mbyte, keycodes, path, map, message… Every later module calls these |
| 4 | Text and window data structures | 26 | 55,494 | marktree (tier C: oracle first), extmark, decoration, undo, memfile/memline, buffer, window… |
| 5 | Vimscript engine | 18 | 39,502 | typval, encode/decode, vars, userfunc, funcs, eval, viml parser |
| 6 | Editor core | 34 | 144,095 | regexp (16k), ex_docmd, option, normal, insert, ops, search, syntax, spell*, quickfix, diff… Split further once we get here |
| 7 | UI, TUI, Lua bridge, API, main | 46 | 61,184 | Drawing, highlight, tui/*, lua/*, api/*, main.c last |

Per-module wave, tier and status live in `foundry/OWNERSHIP.tsv` (status starts at `assessed`).

## 4. Wave 0 in detail

Infrastructure (needs the [proposed] items in RULES.md approved):
1. `rust/` Cargo workspace, crate `nvim-rs` (staticlib, `panic = "abort"`), toolchain pinned.
2. CMake: build the crate with cargo and link it into `nvim_bin`. Symbols exported so
   unit tests reach them through `ffi.C`.
3. bindgen for C types/globals (per-module allowlist). cbindgen for `<m>.rs.h` prototypes
   included by `src/nvim/<m>.h`.
4. `foundry/bin/abi-check`: cbindgen prototypes vs the merge-base C prototypes.
5. `foundry/bin/count-unsafe`: SAFETY-comment check + count for evidence packs.
6. `foundry/bin/diffrun <session-script>`: run one headless script against a pure-C reference
   nvim (built from the merge base in `build-ref/`) and the hybrid nvim, then diff outputs,
   written files and messages.
7. `foundry/bin/mutate <module>`: mutation smoke test for the oracle step.
8. Gate: already runs clippy + nextest when `rust/Cargo.toml` exists. Add abi-check and
   count-unsafe.

Pilot `math` (7 functions, 13 call sites, no globals):
- Coverage 86.2% lines. `xctz` is never called anywhere (dead code), and
  `vim_append_digit_int`'s overflow branch is never hit.
- Proposed oracle (`oracle/math`): new `test/unit/math_spec.lua` calling all seven
  functions through FFI, covering NaN/±Inf/subnormal/zero, ctz/popcount edges,
  int overflow, and trim_to_int at the limits.
- Trap: `xfpclassify` returns libc's `FP_*` values. Rust must take them from bindgen,
  not hard-code them.

## 5. Risks and watch list

- **Timing-sensitive tests.** `options/autoread_spec.lua:250` (file watcher, `retry()`)
  failed once on the slow Debug+gcov build. It passed in 4 release runs and the other
  coverage run. Slower Rust debug builds may trip it the same way. The gate stays on
  RelWithDebInfo.
- **Coverage build needed a shim.** Upstream `ENABLE_GCOV` doesn't link on GCC ≥ 11
  (`__gcov_flush` was removed). `foundry/bin/gcov-flush-shim.c` restores it for `build-cov/`
  only. Worth an upstream fix some day. Not our job on rust-port.
- **Generated code.** API dispatch, ex_cmds, options and events are generated from Lua
  specs. Ported modules keep consuming the generated C tables until wave 7 decides
  whether the generators emit Rust.
- **map.c** is a macro-instantiated generic hash map (many key/value types). Its port
  needs a design note (Rust generics behind per-instantiation `extern "C"` shims) before wave 3.
- **Upstream drift.** master moves daily. `drift/<module>` branches re-apply upstream
  changes to ported modules. A merge-base bump re-runs the baseline.

## 6. Decisions needed from Chris (with the assessment approval)
1. The [proposed] items in `foundry/RULES.md` (cbindgen headers + abi-check, staticlib via
   plain CMake, Linux x86_64 + CMake only, Zig build out of scope).
2. Wave order above, and `math` as the pilot.
3. Mutation smoke test as part of every module's oracle step.
