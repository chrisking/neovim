# Wave 1 plan: pure leaves

Step 3 (Plan) for the ten wave-1 modules. Oracle status lives in OWNERSHIP.tsv; mutation
results in foundry/assess/mutants/<m>.md.

| Module | Lines | Hazards for the port | bindgen needs |
|---|---|---|---|
| api/private/validate | 100 | Builds API error messages (`api_set_error`, format strings): keep the exact text | `Error`, `ErrorType`, `api_set_error` |
| lua/base64 | 69 | Lua C API: many `lua_*` are macros (`lua_pop`, `lua_tostring`) and must be re-expressed in Rust; errors raised via `luaL_error` longjmp **across Rust frames**: only call it with no Rust destructors pending | `lua_State`, lua/lauxlib functions |
| tui/ugrid | 90 | `UGrid` owns a `UCell **` row array allocated with xmalloc; keep the same allocator. `ugrid_free` only runs at TUI teardown (gcov misses it) | `UGrid`, `UCell`, xmalloc/xfree |
| base64 | 203 | `goto` error paths (re-express as early returns); output buffers allocated with xmalloc and freed by C callers | xmalloc |
| garray | 220 | `garray_T` is used through header macros (`GA_APPEND`, `GA_EMPTY`) that stay in C and touch the fields directly, so the layout must not change. Rust only replaces the functions | `garray_T`, xrealloc/xfree, `ga_*` callers' types |
| event/multiqueue | 291 | libuv-style intrusive `QUEUE` macros (13 uses), parent/child queues with back-pointers: raw-pointer code by nature. `multiqueue_put` is a header macro over `multiqueue_put_event`, so nothing is variadic | `MultiQueue`, `Event`, `QUEUE` |
| sha256 | 346 | Pure. 13 macros (rotations, constants) become const fns. `sha256_self_test` keeps its exact behaviour | `context_sha256_T` |
| arabic | 344 | Big character tables plus 2 globals ('arabicshape' option values via `p_*`) | option globals; `arabic_shape(0xfeff)` dereferences NULL (unreachable from the one caller) |
| hashtab | 457 | **Exported data:** `char hash_removed`, whose *address* is the `HI_KEY_REMOVED` sentinel used by C macros everywhere. Rust must define `#[unsafe(no_mangle)] pub static hash_removed` with the same type, and C only ever takes its address. abi-check covers functions only, so add a data check (see below). `hash_may_resize` reallocates while callers hold `hashitem_T *`, the same contract as C | `hashtab_T`, `hashitem_T` |
| linematch | 404 | Uses xdiff's `mmfile_t`; recursion with memoisation arrays allocated per call | `mmfile_t` |

## Tooling changes this wave needs
1. **abi-check for data symbols** (hashtab): compare `nm -S` size/section of `hash_removed`
   before and after, plus a C `_Static_assert(sizeof(hash_removed) == 1)` in the
   abi-check TU.
2. **bindgen for Lua headers** (lua/base64): add LuaJIT's include dir (already in the C
   flags as `-isystem`) and allowlist the `lua_*`/`luaL_*` functions in use.
3. A shared `nvim-sys::mem` helper for xmalloc'd buffers (base64, ugrid), so every
   module frees with the same allocator. It must be a thin wrapper with no ownership magic.

## Order inside the wave
validate → base64 → lua/base64 → sha256 → ugrid → garray → arabic → linematch →
multiqueue → hashtab (most-used and exported data, so last, once the patterns are settled).
