# Foundry porting rules

CLAUDE.md has the hard rules (tests, branches, approvals). This file has the technical
rules every port follows. Chris approved them with the assessment (#5, 2026-12-17).
Changing any of them needs a needs-chris issue.

## 1. What "ported" means
- One function at a time. A ported function's C definition is **deleted** from the `.c`
  file in the same commit that adds the Rust one. The two never coexist in one binary.
- A module **graduates** when its `.c` file is gone and it has passed the gate.
- The behavioural reference is a pure-C nvim built from the module's merge base, used by
  `foundry/bin/diffrun`. We don't keep C behind `#ifdef`s for comparison.

## 2. Symbols and signatures
- Every exported (non-`static`) C function keeps its name, argument types, return type
  and calling convention: `#[unsafe(no_mangle)] pub extern "C" fn`. Make it
  `pub unsafe extern "C" fn` (with a `# Safety` doc section) if it takes raw pointers or
  touches C globals. Otherwise it is a safe `extern "C" fn`. (Chris, #12, 2026-12-17.)
- `static` C functions become private Rust functions. They may be renamed and made safe.
- **Declarations for C callers.** Neovim generates `build/include/<m>.h.generated.h`
  from the `.c` file, so a deleted C function loses its prototype. Fix: cbindgen emits
  `build/include/<m>.rs.h` from the Rust crate, and `src/nvim/<m>.h` includes it next to
  the existing generated header. C call sites are then still type-checked.
- **ABI check.** `foundry/bin/abi-check` compares each ported function's
  cbindgen prototype with the prototype the C generator produced at the merge base.
  Any difference (types, constness that changes the ABI, varargs) fails the gate.
- `FUNC_ATTR_*` attributes (nonnull, pure, warn_unused_result) are restated as
  `debug_assert!`s or doc comments. They are not dropped silently.

## 3. Unsafe and FFI
- Every `unsafe` block and `unsafe fn` body has a `// SAFETY:` comment naming the
  invariant. `foundry/bin/count-unsafe` counts them for the evidence pack.
- Crate-wide lints: `#![deny(unsafe_op_in_unsafe_fn)]`, `clippy::undocumented_unsafe_blocks = deny`.
- C types, structs and globals come from **bindgen** at build time, with a per-module
  allowlist. Generated bindings are never edited or checked in.
- Globals (`EXTERN` in `globals.h`, defined in main.c) stay owned by C until the module
  that owns them is ported. Rust reads them through bindgen `extern` statics.

## 4. Memory and panics
- Memory that crosses the boundary uses Neovim's allocator (`xmalloc`/`xfree` and friends).
  `Box`/`Vec` memory never goes to C to be freed, and C memory is never dropped by Rust.
- `panic = "abort"` in every profile. No unwinding across FFI, no `catch_unwind` workarounds.
- Where C calls `abort()`/`preserve_exit()`, Rust calls the same C function.
- **Lua errors never cross Rust frames** (decided in #19, 2026-12-17). LuaJIT raises Lua
  errors by unwinding, which `panic = "abort"` cannot pass through. A `lua_CFunction` that
  can raise stays a thin C function that calls ported Rust code. A file that is only such
  glue (e.g. `lua/base64.c`) is a **C boundary**: `side=C-boundary` in OWNERSHIP, not ported.
  The design for porting Lua bindings themselves comes before wave 7.

## 5. Build
- Cargo workspace in `rust/`, one crate `nvim-rs` built as a `staticlib`
  and linked into `nvim_bin` by CMake (plain `add_custom_command`, no new CMake dependency).
  The functions are exported so unit tests can reach them through `ffi.C`.
- Toolchain pinned in `rust/rust-toolchain.toml` (stable 1.100.1 for now).
- `cargo clippy --workspace -- -D warnings` and `cargo fmt --check` are clean.
  No `#[allow]` to hide a real warning (CLAUDE.md).
- Only the CMake build on Linux x86_64 is supported on rust-port. The Zig
  build and Windows/macOS are out of scope until Chris says otherwise.

## 6. Tests and evidence
- Oracle = the existing functional, unit and old tests that reach the module, plus anything
  added on `oracle/<module>` with Chris's `/approve`. Coverage of the module's C code is
  measured (gcov) before the oracle is proposed.
- Rust-side unit tests (`cargo nextest`) are welcome as extra checks. They never replace
  the Neovim tests.
- Evidence pack per module: gate summary compared with BASELINE.md, coverage of the
  ported code, unsafe count, diffrun results, list of renamed statics.

## 7. Divergences from upstream
- rust-port differs from upstream only where foundry/DIVERGENCE.md says so, each
  with Chris's decision and a test. A port keeps the rust-port behaviour.
