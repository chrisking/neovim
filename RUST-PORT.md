# Neovim C → Rust port (`rust-port` branch)

This branch is Neovim with parts of its C core rewritten in Rust, one module at a time.
The result is a single `nvim` binary in which C and Rust are linked together. A ported
function keeps its exact C name and signature, so the rest of the C code calls it
unchanged and can't tell the difference.

The rules the port follows:

- **The C code is the specification.** A ported module must behave exactly like the C
  it replaces, including its quirks. The only deliberate differences are bug fixes that
  were each approved on their own and pinned by a test; they are listed in
  [foundry/DIVERGENCE.md](foundry/DIVERGENCE.md).
- **Neovim's own test suites are the judge.** That means the functional, unit and
  legacy ("old") tests. Before a module is ported, its tests are checked and
  strengthened on a separate branch (see "How a module is ported" below). The tests are
  never edited to make a port pass.
- **Every change is reviewed.** Work reaches `rust-port` only through a pull request
  that the fork owner approves, after a full test run (`foundry/bin/gate`).

`master` on this fork is an untouched mirror of upstream Neovim. `rust-port` is based on
upstream commit `3a4418347e` (2026-12-16) and has not been rebased since.

## Progress

The port is planned in eight waves (0–7). They go roughly from code with few
dependencies to the heart of the editor. Waves 0–3 are done. **The port is paused
after wave 3.**

| Wave | What | Modules | C lines | Status |
|---|---|---|---|---|
| 0 | Build plumbing + pilot (`math`) | 1 | 112 | Merged (#8, #9) |
| 1 | Self-contained helpers: sha256, base64, hashtab, garray, arabic, linematch, ugrid, multiqueue, API validation | 10 | 2,524 | Merged (#21) |
| 2 | Event loop, OS layer, RPC: `event/*`, `os/*`, `msgpack_rpc/*`, channel, log | 29 | 13,070 | Merged (#26) |
| 3 | Core utilities everything else calls: memory, strings, charset, mbyte, path, keycodes, map, message, digraph, cmdhist, fuzzy, profile | 13 | 21,227 | Ported; in review (PR into `rust-port`) |
| 4 | Text and window data structures: marktree, extmark, undo, memline, buffer, window… | 26 | 55,494 | Not started (paused) |
| 5 | Vimscript engine: typval, eval, userfunc, funcs… | 18 | 39,502 | Not started |
| 6 | Editor core: regexp, ex_docmd, option, normal, insert, search, syntax, spell, diff… | 34 | 144,095 | Not started |
| 7 | UI, TUI, Lua bridge, API, `main.c` last | 46 | 61,184 | Not started |

That is 177 C files and about 337,000 lines in total. Through wave 3, 53 files
(about 37,000 lines, 11% of the C) are in Rust, and those files are called from almost
everywhere in the editor.

In numbers, with wave 3 included:

| | Count |
|---|---|
| C functions now implemented in Rust, same name and signature | 948 (576 of them in wave 3) |
| Rust code in `rust/mods/` (one crate per ported C file) | about 53,000 lines (31,000 in wave 3) |
| `unsafe` blocks / `unsafe fn`, each with a `// SAFETY:` comment | 6,447 / 1,070 |
| Neovim tests passing, unchanged from pure C | about 10,600 functional, 840 unit, 5,029 legacy |
| Scripted sessions comparing Rust against pure C | 52 sessions, all identical |
| Upstream bugs found and fixed along the way | 11 (see below) |

Most of the `unsafe` code is the boundary with the C that remains. Rust has to work with
C's raw pointers and global variables until the code around them is ported too.

Some things stay in C on purpose:
- **Non-Linux code.** Only Linux x86_64 with the CMake build is supported on this
  branch. Code for Windows and macOS stays in C behind `#ifndef __linux__`.
- **Small "C boundary" files.** Two kinds of code have to stay in C:
  - Lua glue that can raise a Lua error. Lua errors can't pass through Rust frames.
  - C-only constructs such as `printf`-style variadic functions and generated tables.

  These files are marked `C-boundary` in [foundry/OWNERSHIP.tsv](foundry/OWNERSHIP.tsv).
- **Vendored libraries** (cjson, lpeg, mpack, xdiff, termkey) and generated code are out
  of scope.

### Bugs found along the way

Porting means reading the C closely, and checking the tests with mutations means trying
odd inputs. Together they turned up several crashes and hangs that also exist in
upstream Neovim. Each was fixed in C first, with a test, before the Rust port copied
the fixed behaviour. Some examples:

- `histget(':', -2147483648)` crashed.
- `:rshada` after shrinking `'history'` used freed memory.
- `mapset()` with a long left-hand side crashed.
- Huge numbers in `'cinoptions'` or `'path'` aborted Neovim.
- `'comments'` with a lone `-` hung `cindent`.

The full list, with the old and new behaviour, is in
[foundry/DIVERGENCE.md](foundry/DIVERGENCE.md).

## How a module is ported

Each module goes through six steps. The working notes live in [foundry/](foundry/).

1. **Assess.** Measure how well the existing tests cover the C code. About 89% of
   lines were covered overall.
2. **Build the oracle.** Line coverage alone doesn't show that the tests *check* the
   results, so the C is deliberately broken in small ways (flipped comparisons, deleted
   lines, off-by-one). These broken copies are called *mutants*.
   - Every mutant the test suites fail to catch is examined.
   - New tests are added for the real gaps, on an `oracle/` branch.
   - Those tests need the fork owner's approval before any porting starts.
3. **Plan.** Settle the design questions for the wave and get them approved, e.g. how
   to handle C's macro-generated hash maps or `printf`-style functions.
4. **Port.** Rewrite the module in Rust. Every ported function keeps its C symbol.
   Every `unsafe` block carries a `// SAFETY:` comment explaining why it is sound, and
   a script counts them.
5. **Prove.** Run the full test suites, plus checks that:
   - the Rust signatures match the original C prototypes exactly
     (`foundry/bin/abi-check`);
   - the code passes `cargo clippy -D warnings`;
   - a *differential run* (`foundry/bin/diffrun`) gives the same results as before.
     It runs the same scripted editing session in a pure-C build and in the hybrid
     build, and compares every recorded result, message and exit code.

   An evidence pack per module goes in [foundry/evidence/](foundry/evidence/).
6. **Graduate.** The pull request into `rust-port` is reviewed and merged.

## What is to come

Nothing is scheduled while the port is paused. When it resumes:

- **Finish wave 3: `json_encode()` speed (issue #40).** Wave 3 isn't fully done until
  this is fixed.
  - **The numbers:** in timing tests against pure C, 14 of 15 cases are within 5% or
    faster (startup -6%, fuzzy matching -9%, `gU` -10%). `json_encode()` is about 21%
    slower.
  - **The causes:** about two thirds is the Rust printf path scanning each format twice.
    About one third is `utf_printable()`, which C's link-time optimisation inlines and
    the C/Rust boundary prevents.
  - **The plan:** a one-pass format scan, and an ASCII fast path in `utf_printable()`.
    Both must keep the output byte-for-byte identical.

  The full timing table is in every wave 3 evidence pack.
- **Wave 4: text and window data structures.** marktree, extmarks, undo, memline,
  buffers and windows: 26 files and 55,000 lines. Its mutation run was about half done
  when the port paused; the partial results are kept.
- **Waves 5–7.** The Vimscript engine, then the editor core (regexp, normal mode,
  options, search, syntax…), then the UI, the Lua bridge, the API, and finally `main.c`.
  Wave 6 is the biggest at 144,000 lines and will be split up when it starts.
- **Upstream changes.** Upstream Neovim moves every day. A `drift/<module>` branch
  will carry each upstream change to a ported module over into its Rust version.

## Checking it yourself (Linux)

These steps were written for Debian/Ubuntu on x86_64. Other Linux distributions work
the same way with their own package names.

### 1. Install the build tools

- **Neovim's usual build prerequisites.** On Debian/Ubuntu:
  ```sh
  sudo apt install ninja-build gettext cmake curl build-essential git
  ```
  See [BUILD.md](BUILD.md) for other distributions.
- **Rust**, via [rustup](https://rustup.rs). The exact toolchain version is pinned in
  `rust/rust-toolchain.toml`, and rustup fetches it on the first build.
- **libclang**, used by bindgen to read the C headers, and **cbindgen**, which writes
  C headers for the Rust functions:
  ```sh
  sudo apt install libclang-dev
  cargo install cbindgen --locked
  ```

### 2. Build the hybrid Neovim

```sh
git clone https://github.com/chrisking/neovim.git nvim-rust
cd nvim-rust
git checkout rust-port
make CMAKE_BUILD_TYPE=RelWithDebInfo
./build/bin/nvim --version
```

The build compiles the C as usual and the Rust crates in `rust/` (with `cargo`), then
links both into `build/bin/nvim`. You can run it from the build directory without
installing it. It finds its runtime files on its own and won't touch your system
Neovim.

### 3. Confirm the Rust code is really in the binary

```sh
# The binary was built by both compilers:
readelf -p .comment build/bin/nvim | grep -E 'GCC|rustc'

# Where does a given function come from? Rust functions are defined in the
# Rust static library that gets linked in:
for f in utf_ptr2char xmalloc msg path_tail do_cmdline ml_get; do
  if nm --defined-only build/rust/release/libnvim_rs.a | grep -qE " T $f\$"
  then echo "$f: Rust"; else echo "$f: C"; fi
done

# Every ported function, by module, checked against the original C prototype:
foundry/bin/abi-check
```

The first four should come out as Rust: UTF-8 decoding, the memory allocator, message
output and path handling. `do_cmdline` (the Ex command loop) and `ml_get` (reading a
buffer line) are still C; they belong to waves 6 and 4.

### 4. Use it side by side with a normal Neovim

```sh
./build/bin/nvim             # the hybrid build, with your usual config
nvim                         # your system Neovim, for comparison
./build/bin/nvim --clean     # without your config or plugins
```

One caveat when you compare: your distribution's Neovim is probably a different
*version*. `rust-port` tracks upstream development (0.12-dev) as of 2026-12-16. A
difference you see may come from the version, not from Rust. For an exact comparison,
build the same upstream commit in pure C:

```sh
git worktree add ../nvim-upstream 3a4418347e
make -C ../nvim-upstream CMAKE_BUILD_TYPE=RelWithDebInfo
../nvim-upstream/build/bin/nvim     # identical Neovim, all C
```

Apart from the bug fixes listed in [foundry/DIVERGENCE.md](foundry/DIVERGENCE.md),
any behaviour difference between the two is a bug in the port. Please report it.

### 5. Run Neovim's test suites

```sh
make functionaltest    # ~10,600 tests, about 5 minutes on 16 cores
make unittest          # ~850 tests, under a minute
make oldtest           # ~5,000 Vim legacy tests, about 2 minutes
```

The suites should pass with the same counts as on pure C. The reference counts are in
[foundry/BASELINE.md](foundry/BASELINE.md); some skips depend on optional tools such as
`inotify-tools` and `fish`. Two tests are known to be flaky in pure C too
([foundry/FLAKES.tsv](foundry/FLAKES.tsv)).

To run everything the way it is run before every merge, use the gate:

```sh
foundry/bin/gate       # build, Rust checks, all three suites, ABI and unsafe checks
```

It also needs `cargo-nextest` (`cargo install cargo-nextest --locked`) and takes
10–15 minutes.

### 6. Compare scripted sessions against pure C

`foundry/diffrun/` holds scripted editing sessions, one directory per ported module.
`diffrun` runs each session in two builds and reports `same` or shows the
difference:
- a pure-C Neovim that it builds itself, from the commit you give it, in `build-ref/`;
- your hybrid build.

```sh
foundry/bin/diffrun --ref 3a4418347e foundry/diffrun/charset foundry/diffrun/path
```

Use upstream commit `3a4418347e` as the reference to compare against untouched
upstream Neovim. The first run takes a few minutes, because it builds the reference
first. Expect differences only where a session deliberately hits one of the bugs fixed
in [foundry/DIVERGENCE.md](foundry/DIVERGENCE.md).

For example, the command above reports `same` for `path` and for two sessions that
check crashes still happen identically. It reports `DIFFERS charset`, and the details
show why:
- **Upstream** stops with `exit=134` (an abort) at `:command -count=2147483648`.
- **rust-port** carries on with `E178: Invalid default value for count`.

That is one of the fixed bugs. Each module's own differential run, against a reference
with only that module still in C, is recorded in its evidence pack.

## Where to read more

| File | What's in it |
|---|---|
| [foundry/PORTING.md](foundry/PORTING.md) | The overall plan: scope, measurements, the waves, risks |
| [foundry/RULES.md](foundry/RULES.md) | What "ported" means: symbols, `unsafe`, memory ownership, panics, build |
| [foundry/OWNERSHIP.tsv](foundry/OWNERSHIP.tsv) | Every C file: wave, coverage, C or Rust, status |
| [foundry/STATUS.md](foundry/STATUS.md) | Where the work stopped |
| [foundry/plans/](foundry/plans/) | Per-wave design decisions |
| [foundry/evidence/](foundry/evidence/) | Per-module evidence packs: test results, unsafe counts, diffrun, timing |
| [foundry/DIVERGENCE.md](foundry/DIVERGENCE.md) | Every intentional difference from upstream, with its test |
| [foundry/BASELINE.md](foundry/BASELINE.md), [foundry/FLAKES.tsv](foundry/FLAKES.tsv) | The pure-C test baseline and known flaky tests |
| `rust/` | The Cargo workspace: `nvim-sys` (bindings to the C), `mods/<module>` (one crate per ported C file), `nvim-rs` (links them into one static library) |
