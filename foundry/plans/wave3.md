# Wave 3 plan (proposed with the wave 3 oracle): core utilities

Draft for step 3. The oracle step (wave 3 mutation triage, SURVIVORS-wave3.md) comes first;
this plan goes into the wave 3 oracle PR. Survey by reading the C on `oracle/wave3`
(`3c29d78169`). Nothing was built. The 13 files are byte-identical to the
`../neovim-port-w2` tree (checked with `cmp`), so "Exp" was counted from that tree's
generated declaration headers (`build/include/<m>.h.generated.h`) and cross-checked with a
scan of the sources. The map symbol counts and the data symbols were checked with `nm` on
that tree's `build/bin/nvim`.

"Exp" counts non-static function definitions in the .c file. The declaration generator does
not run the preprocessor, so gated functions are listed separately. Linux x86_64
RelWithDebInfo has `HAVE_STRCASECMP`, `HAVE_STRNCASECMP`, `HAVE_STRNLEN`,
`HAVE_NL_LANGINFO_CODESET` and `ARCH_64`. It does **not** have `EXITFREE`, which is defined only
for ASAN/MSAN/TSAN and IWYU builds (src/nvim/CMakeLists.txt:270, :497). `assert()` is live,
because CMakeLists.txt:161 rewrites `-DNDEBUG` to `-DRELDEBUG`.

**Global findings (the details are in the table):**
- **Exported C-variadic functions: 13, plus 2 exported `va_list` takers.** strings.c:
  `vim_snprintf`, `vim_snprintf_add`, `vim_snprintf_safelen`, `kv_do_printf`, `arena_printf`, and
  the `va_list` takers `vim_vsnprintf` and `vim_vsnprintf_typval`. The second one *is* the printf
  engine: about 850 lines that call `va_arg` deep inside, with positional arguments through
  `skip_to_arg` (`va_copy`) and 26 gotos in the file. message.c: `smsg`, `smsg_keep`, `semsg`,
  `semsg_multiline`, `siemsg`, `msg_schedule_semsg`, `msg_schedule_semsg_multiline`, `swmsg`, plus
  the static `semsgv(va_list)`. Each of these formats into a buffer (`IObuff`, or a static
  `errbuf[IOSIZE]`/`[8192]`) and then calls a non-variadic function. Stable Rust can't define any
  of them. C callers: about 855 `semsg`/`smsg` call sites and 190 `vim_snprintf` call sites.
  test/unit/strings_spec.lua calls `vim_snprintf` through FFI.
- **Exported data symbols: 8 in the gate build.** `utf8len_tab` and `utf8len_tab_zero` (mbyte,
  `R`, read by the `MB_BYTE2LEN` macros and the mbyte.h inlines everywhere, and by ex_getln.c).
  `mod_mask_table` (keycodes, `R`, a sentinel-terminated struct array). The `mem_malloc`,
  `mem_calloc`, `mem_realloc` and `mem_free` function pointers (memory, `D`, under
  `UNIT_TESTING`, which CMake defines whenever LuaJIT is used, i.e. in every normal build;
  memory.c `#define`s `malloc` and friends to go through them). Nothing under test/ uses them.
  One more under EXITFREE: `entered_free_all_mem`, read by main.c and ui.c. The `EXTERN`
  globals in message.h (11: `msg_grid`, `msg_grid_pos`, `msg_ext_*`, ...) and memory.h
  (`arena_alloc_count`) are *defined in main.c* and stay C-owned (wave 2 finding).
- **setjmp/longjmp: none. Direct Lua calls: none**, except `nlua_free_all_mem` in the
  EXITFREE-only `free_all_mem`. Arbitrary Vimscript/Lua does run *indirectly*. message.c:
  `callback_call(&on_print)`, `apply_autocmds_group(EVENT_PROGRESS)`, `safe_vgetc` in
  `do_more_prompt`/`wait_return`, `ui_call_*` (Lua `ui_attach` handlers), and `os_breakcheck`.
  digraph: `keymap_init` sources a keymap file, plus `plain_vgetc`. fuzzy: the `text_cb`
  callback. path: `os_breakcheck` in the expansion loops. I believe these all go through the
  nlua pcall wrappers, but I did not check every path.
- **Generated code included:** keycodes.c includes `keycode_names.generated.h` (static
  `key_names_table[]` plus a perfect-hash `get_special_key_code_hash` from gen_keycodes.lua/hashy).
  message.c includes `options_keysets.generated.h` (`OptKeyDict_mopt`, `HAS_KEY` for
  'messagesopt'). mbyte has **no** generated Unicode tables: it uses the vendored utf8proc
  (`utf8proc_get_property`, grapheme breaks, case folding) plus hand-written tables
  (`nonprint`, `BOL/EOL_prohibition_punct`, the encoding name tables). digraph's
  `digraphdefault[]` (1366 entries) is hand-written, and it is declared non-const but only read.
- **Macro-instantiated code:** map.c instantiates 101 functions from `map_key_impl.c.h` and
  `map_value_impl.c.h`. None of them except `mh_realloc`, `mh_clear` and `pmap_del2` appears in the
  generated header (see the map design note).

## Per-module table

| Module | Lines / Exp | Hazards for the port | bindgen needs |
|---|---|---|---|
| map_glyph_cache | 109 / 4 | Specialized `Set(glyph)` (declared by `MH_DECLS(glyph, char, String)` in map_defs.h). Keys are one NUL-separated `char` array, and the returned index is a **byte offset that becomes the `schar_T` payload** stored in every grid cell, read back by grid.c (`glyph_cache` is a static in grid.c). Offsets must stay stable across rehash (the triage found that `k + 1` matters). Always realloc+rehash on growth (no tombstone-only path). `keys_capacity` starts at 64 and doubles. `abort()` if the probe wraps (unreachable). Hot: every glyph wider than 4 bytes put on the screen | `MapHash`, `Set_glyph`, `String`, `MHPutStatus`, `mh_realloc`, `hash_String`/`equal_String` (map_defs.h static inlines, re-implement) |
| map | 254 / 101 (3 plain plus 98 macro-instantiated, see the design note) | Generic open-addressing hash map from token-pasting macros. Exact hash functions (`hash_uint64_t` = `(k>>33)^k^(k<<11)` truncated to u32; byte-wise hashes over the `HlEntry`/`ColorKey` structs, so padding would matter (I believe there is none, but did not verify); `hash_path_t` ignores one trailing separator and calls `path_fold_char`). `double` arithmetic in `upper_bound = n*0.77+0.5` and `size >= upper_bound*0.9`. Iteration order is the dense `keys[]` order with **swap-with-last delete**, and it is observable through `map_foreach*`. Non-zero value initialiser `value_init_ColorItem` (-1 ids). 4 `abort()`s on internal inconsistency. Tier B (85.5%). Already called from wave 2 Rust (`mh_get_uint64_t`, `map_put_ref_uint64_t_ptr_t` in channel/msgpack_rpc_channel) | `MapHash`, the 10 `Set_*` and 16 `Map_*` typedefs, `HlEntry`, `ColorKey`, `ColorItem`, `MTDamagePair`, `StcClick`, `String`, `path_fold_char`, `path_cmp`, `strequal`, xcalloc/xrealloc/xfree |
| fuzzy | 974 / 9 | fzy scoring in `double` with `SCORE_MAX/MIN = ±INFINITY` and `ceil(x*1000-0.5)`/`floor(x*1000+0.5)` rounding. Results must match bit for bit (same operation order, no FMA). 3 static `qsort` comparators, each a total order (ties broken by `idx`). `MATCH_MAX_LEN` (1024) caps. `text_cb` runs `callback_call` (Vimscript/Lua). 1 `goto theend`. **Eval fns:** `f_matchfuzzy`, `f_matchfuzzypos`. Returns a `garray_T *` | `typval_T`, `list_T`, `dict_T`, `Callback`, `garray_T`, `fuzmatch_str_T` (fuzzy.h), `callback_call`, `qsort` |
| profile | 986 / 40 | `proftime_T` is `uint64_t`, so the 13 by-value proftime functions are plain integers. **Static return buffer** in `profile_msg` (`static char buf[50]`, `"%10.6lf"`). Statics: `prof_wait_time`, `startuptime_buf`, `profile_fname`, `pause_time` (function-local), `wait_time`, `g_start_time`, `g_prev_time`, a mutable `pexpand_cmds[]`. `--startuptime` path (`time_push/pop/msg`, `TIME_MSG` macro) runs very early in startup, with `setvbuf` on `time_fd`. Report output uses `fprintf` with C float formats (keep libc formatting). Static qsort comparators `prof_total_cmp`/`prof_self_cmp`, where ties depend on timing. Walks `script_items` via `SCRIPT_ITEM`. Uses `IObuff` (`script_dump_profile`). **Fn-pointers:** `ex_profile` (ex_cmds table), `get_profile_name` (cmdexpand table) | `proftime_T`, `scriptitem_T`, `ufunc_T`, `sn_prl_*` fields, `exarg_T`, `expand_T`, `FILE`, `os_hrtime`, `time_fd`, `script_items`, `current_sctx` |
| cmdhist | 762 / 17 | **Static ring state:** `history[5]`, `hisidx[5]`, `hisnum[5]`, `hislen`, `last_maptick`. `histentry_T.hisstr` stores the **search separator in the byte after the NUL** (`hisstr[len+1]`), and shada reads entries through `hist_get_array`/iterators: keep the layout. Uses `Columns`/`p_hi`, writes `IObuff` and calls `trunc_string` into `IObuff` (`ex_history`). Regexp use in `del_history_entry`. **Fn-pointers:** `ex_history`, `get_history_arg` (cmdexpand). **Eval fns:** `f_histadd/del/get/nr` | `histentry_T`, `HistoryType`, `AdditionalData`, `exarg_T`, `expand_T`, `typval_T`, `regmatch_T`, `vim_regcomp`/`vim_regexec`, `trunc_string`, `msg_*` |
| keycodes | 925 / 16 | **Exported data:** `mod_mask_table` (const, sentinel-terminated). **Generated include:** `key_names_table[]` plus a perfect-hash `get_special_key_code_hash` (keycode_names.generated.h), both static in the generated header. Mutable static `modifier_keys_table[]` (only read, I believe). **Static return buffer:** `get_special_key` (`static char string[MAX_KEY_NAME_LEN+1]`). `replace_termcodes` reads `g:mapleader`/`g:maplocalleader`, has a 128-byte LHS buffer limit (`dlen + 64 > buf_len`) and the `REPTERM_*` flags. Header macros `K_SECOND`, `K_THIRD`, `TO_SPECIAL`, `IS_SPECIAL`. Has a unit test (`keycodes_spec.lua`, `find_special_key`) | `keychord`, `modmasktable`, `K_*`/`KS_*`/`KE_*` constants, `get_var_value`, `vim_str2nr`, `utf_char2bytes`, `String` |
| digraph | 2227 / 16 | Big static table `digraphdefault[]` plus a `user_digraphs` garray. Function-local statics `backspaced`, `lastchar` (`do_digraph`) and **static return** `r[3]` (`get_digraph_for_char`). **Blocking input:** `get_digraph` calls `plain_vgetc` twice (event loop, RPC requests served meanwhile; the triage relies on that). `keymap_init` sources `keymap/<name>.vim` (arbitrary Vimscript) and `do_cmdline_cmd("unlet! b:keymap_name")`. `keymap_unload` builds `:lunmap` commands in `char buf[KMAP_MAXLEN + 10]` (C bug, #28). **Fn-pointers:** `ex_loadkeymap` (ex_cmds). **Eval fns:** `f_digraph_get/getlist/set/setlist` | `digr_T` (local typedef, mirror it), `kmap_T`, `garray_T`, `buf_T` (`b_kmap_ga`, `b_kmap_state`), `exarg_T`, `typval_T`, `plain_vgetc`, `add_to_showcmd`, `do_map`/`do_cmdline_cmd`, `source_runtime` |
| charset | 1339 / 54 | **Hot:** `vim_isIDc`, `vim_iswordc*`, `vim_isfilec`, `skipwhite`, `transstr`, `char2cells`. Per-buffer 256-bit `b_chartab` plus statics `isf_chartab[4]`, `isi_chartab[4]`, through the local `SET/RESET/GET_CHARTAB` macros. **Static return buffer** `transchar_charbuf[11]` (`transchar`/`transchar_byte`). `vim_str2nr` has 17 gotos that jump between labels across a switch, plus 2 `abort()`s. `getdigits_int/long/int32` have **live asserts** on range (the `SIZEOF_INTMAX_T` gates are all true here); C bug #28 (1). `trans_characters` fills the caller's buffer up to `bufsize` (callers pass `IObuff`). One `BACKSLASH_IN_FILENAME` block inside `rem_backslash`. Header inline `vim_isbreak`. Has a unit test (`charset/vim_str2nr_spec.lua`) | `buf_T` (`b_chartab`, `b_p_isk`, `b_p_lisp`), `varnumber_T`, `uvarnumber_T`, `StringBuilder`, `p_isi`/`p_isf`/`p_isp`, `utf_*` from mbyte, `mb_get_class` |
| memory | 1036 / 38 in the gate build (40 defs: `free_all_mem` needs EXITFREE, `xstrnlen` needs `!HAVE_STRNLEN`) | **The allocator for everything** (fan-in 162). `xmalloc`/`xcalloc`/`xrealloc` retry after `try_to_free_memory` (static recursion guard; calls `clear_sb_text` (message), `mf_release_all`, `arena_free_reuse_blks`) and then call **NORETURN** `preserve_exit(e_outofmem)`. `verbose_try_malloc` calls `semsg`. Zero sizes become 1 byte. **Exported data:** the 4 `mem_*` hooks (`UNIT_TESTING`) and `entered_free_all_mem` (EXITFREE). **Static mutable:** the arena reuse list `arena_reuse_blk`/`arena_reuse_blk_count` (`REUSE_MAX` 4), believed to be main-thread only (not verified). `ArenaMem arena_finish()` returns by value, and `arena_mem_free(ArenaMem)` takes it by value. `mergesort_list` takes 5 C fn-pointers. **`free_all_mem` (EXITFREE)** calls about 60 functions in some 30 modules plus `do_cmdline_cmd`. Header macros `XFREE_CLEAR`, `kv_fixsize_arena`, `CLEAR_FIELD`, `STRCPY`, `STRMOVE`. `FUNC_ATTR_MALLOC/ALLOC_SIZE/NONNULL_RET` on the C prototypes. Tier B (80.9%). Has a unit test (`memory_spec.lua`, `xstrlcat`) | `Arena`, `ArenaMem`, `consumed_blk`, `MergeSortGetFunc`/`SetFunc`/`CompareFunc`, `MemMalloc` & co., `preserve_exit`, `clear_sb_text`, `mf_release_all`, `e_outofmem`, `did_outofmem_msg`, `emsg_silent` |
| path | 2493 / 50 on Linux (`slash_adjust` needs `BACKSLASH_IN_FILENAME`) | About 30 `#if` blocks (`MSWIN`, `BACKSLASH_IN_FILENAME`, `CASE_INSENSITIVE_FILENAME`, `UNIX`, `SPECIAL_WILDCHAR`, `FNAME_ILLEGAL`) inside shared functions. Wildcard expansion recurses (`do_path_expand`) with function-local statics `stardepth`, `count` (`scandir_next_with_dots`) and `recursive` (`gen_expand_wildcards`), and falls back to the shell (`os_expand_wildcards`, wave 2 Rust). `os_breakcheck` inside loops (re-entrancy). Static qsort comparator `pstrcmp`. **`NameBuff` scratch use** in `path_guess_exepath`. `path_fold_char`/`path_cmp` define the `Set(path_t)` hash/equality invariant (map). `MAXPATHL - sizeof("/")` boundary quirk (see d). Has a unit test (`path_spec.lua`, about 20 exports through FFI) | `garray_T`, `Directory`, `FileInfo`, `buf_T` (`b_p_path`), `p_path`/`p_cdpath`/`p_su`/`p_wig`, `os_*` (fs, env), `os_expand_wildcards`, `NameBuff`, `vim_regcomp`/`vim_regexec`, `expand_env*` |
| mbyte | 3064 / 73 on Linux (77 defs: `utf_printable` has an `__SSE2__` version and a plain version, `utf8_to_utf16`/`utf16_to_utf8` are MSWIN-only) | **Hot path:** `utf_ptr2char`, `utf_ptr2len`, `utfc_ptr2len`, `utf_ptr2CharInfo_impl`, `utf_ptr2cells`, `utf_head_off`. C callers inline the ASCII fast path from mbyte.h (`utf_ptr2CharInfo*`, `utf_ClusterInfo*`, `utf_is_trail_byte`, `ascii2cells`, `MB_PTR_ADV/BACK`). **Exported data:** `utf8len_tab`, `utf8len_tab_zero`. **By value:** `ClusterInfo utf_ClusterInfo_impl(StrCharInfo, int*)`. utf8proc calls (vendored C: keep it in C and bind it). `utf_printable` uses SSE2 intrinsics (`emmintrin.h`). iconv (`my_iconv_open`, static `iconv_working`), `setlocale`/`nl_langinfo` (`enc_locale`). Statics `cw_table`/`cw_table_size` (setcellwidths) and **static return** `buf[6]` (`mb_unescape`). Uses `IObuff` (`show_utf8`). Static qsort comparator `tv_nr_compare`. Reads `p_ambw`, `p_emoji`. 7 gotos. **Fn-pointers:** `get_encoding_name` (ex_docmd and optionstr expansion). **Eval fns:** `f_iconv`, `f_setcellwidths`, `f_getcellwidths`, `f_charclass`. Tier B (84.8%). Has a unit test (`mbyte_spec.lua`, about 12 exports) | `CharInfo`, `StrCharInfo`, `ClusterInfo`, `GraphemeState`, `vimconv_T`, `iconv_t`, `utf8proc_property_t` and `utf8proc_*`, `typval_T`, `list_T`, `expand_T`, `p_ambw`/`p_emoji`, `IObuff` |
| strings | 3259 / 57 on Linux (59 defs: `vim_stricmp`/`vim_strnicmp` only without `strcasecmp`) | **5 exported variadics plus 2 `va_list` takers (the printf engine)**, see Q1. The engine: `parse_fmt_types` (positional types), `skip_to_arg` (`va_copy`), typval path (`tv_nr`/`tv_str`/`tv_float`/`tv_ptr`), float formatting through libc `snprintf` with the `%e`/`%f` precision caps (340), `log10` on doubles, E1510 errors with `pstart`/`digstart` digits, `ENABLE_ASAN_UBSAN` sanitizer calls for NULL `%s`. 4 MSWIN blocks inside `vim_strsave_shellescape` (count and copy loops must agree; the triage found a memory-only mutant). **Fn-pointers:** `cmp_keyvalue_value*` (4 comparators; regexp.c uses `cmp_keyvalue_value_n` with bsearch), static `sort_compare` (qsort). **Eval fns:** 23 `f_*` (`f_byteidx` ... `f_trim`). Header inline `strappend`, macro `kv_printf`. Has a unit test (`strings_spec.lua`: `vim_snprintf` via FFI, `vim_strsave_escaped`, `vim_strchr`, ...) | `typval_T`, `StringBuilder`, `Arena`, `String`, `keyvalue_T`, `varnumber_T`, `float_T`, `p_ssl`/`p_sh`, `encode_tv2echo`, `tv_get_*`, libc `snprintf` |
| message | 3799 / 105 | **8 exported variadics plus static `semsgv(va_list)`**, see Q1. Uses 108 globals (PORTING.md §2): `msg_col/row/scrolled/didout`, `keep_msg`, `need_wait_return`, `emsg_*`, plus the 11 message.h `EXTERN`s (main.c). About 30 file statics (message history list `msg_hist_first/temp/len/max`, `msg_ext_*` chunk state, `verbose_fd`, `last_msgchunk`, `msg_id_next`, ...) and function-local statics (`entered` x2, `recursive`, `errbuf` x2, `str2special` `buf[7]` returned, `clear`). **UI/grid:** `msg_grid` (`ScreenGrid`) through `grid_*`/`ui_comp_*`, 7 generated `ui_call_*` functions in 9 call sites (`msg_show`, `msg_set_pos`, `grid_resize`, ...), and `ui_has(kUIMessages)` branches everywhere. **Re-entrancy:** `safe_vgetc` (more/hit-enter prompts), `os_breakcheck`, `ui_flush`, `apply_autocmds_group(Progress)`, `callback_call(&on_print)`. **Event handlers:** `msg_semsg_event`, `msg_semsg_multiline_event` via `loop_schedule_deferred` (cross-thread; `msg_schedule_semsg` is called from log.c, possibly off the main thread, and writes `IObuff` there). **Fn-pointers:** `ex_messages` (ex_cmds), `validate_messagesopt`/`did_set_messagesopt` (options table). **By value:** `msg_multihl(MsgID id, HlMessage, ...)` returns `MsgID` (an `Object`), `msg_multiline(String, ...)`, `hl_msg_free(HlMessage)`, `do_autocmd_progress(MsgID, HlMessage, ...)`. Generated keyset (`OptKeyDict_mopt`, `HAS_KEY`). 4 `abort()`s (2 under `ABORT_ON_INTERNAL_ERROR`, which no build defines). Writes `IObuff`. `trunc_string` carries C bug #28 (3) | `ScreenGrid`, `GridView`, `MessageHistoryEntry`, `HlMessage` (kvec), `MsgID`/`Object`, `MessageData`, `msgchunk_T`, `sattr_T`, `optset_T`, `OptKeyDict_mopt`, `exarg_T`, `ui_call_*`, `grid_*`, `ui_comp_*`, `loop_schedule_deferred`, `event_create`, `main_loop`, `on_print`, many `p_*` and msg globals |

## Design note: map.c (generics behind per-instantiation shims)

PORTING.md §5 asks for this note before wave 3.

**What exists.** Three layers, all in map_defs.h plus two `.c.h` templates that map.c includes once
per type:
- Layer 0 (any type): `MapHash` (`n_buckets`, `size`, `n_occupied`, `upper_bound`, `n_keys`,
  `keys_capacity`, `uint32_t *hash`), with `mh_realloc` and `mh_clear`. Bucket value 0 means empty,
  `UINT32_MAX` means tombstone, and anything else is `keys[] index + 1`. Probing is triangular
  (`i = (i + ++step) & mask`).
- Layer 1, per key type (`KEY_DECLS(T)`): `mh_find_bucket_T`, `mh_get_T`, `mh_rehash_T`, `mh_put_T`,
  `mh_delete_T`. There are **10 key types**: `int`, `ptr_t`, `cstr_t`, `path_t`, `String`, `uint32_t`,
  `uint64_t`, `int64_t`, `HlEntry`, `ColorKey`. That makes 50 functions. `Set(T)` is
  `{ MapHash h; T *keys; }`.
- Layer 2, per (key, value) (`MAP_DECLS(T, U)`): `map_ref_T_U`, `map_put_ref_T_U`, `map_del_T_U`.
  There are **16 pairs**: `int`→{`ptr_t`, `String`, `StcClick`, `StcClicks`}, `ptr_t`→`ptr_t`,
  `cstr_t`→{`ptr_t`, `int`}, `String`→`int`, `uint32_t`→{`ptr_t`, `uint32_t`},
  `uint64_t`→{`ptr_t`, `int`, `MTDamagePair`}, `int64_t`→{`ptr_t`, `int64_t`},
  `ColorKey`→`ColorItem`. That makes 48 functions. `Map(T, U)` is `{ Set(T) set; U *values; }`.
- Plus `pmap_del2`. Total 101, which matches `nm` (105 including the 4 glyph functions).
- Header-only parts, which stay in C for C callers: static inlines `set_put_T`, `set_del_T`,
  `set_has_T`, `map_get_T_U`, `map_put_T_U`; macros `set_foreach`, `map_foreach*`, `set_destroy`,
  `map_destroy`, `map_clear`, `pmap_*`; and the per-TU `static const value_init_U` constants.
- `map_glyph_cache.c` implements `MH_DECLS(glyph, char, String)` by hand: the keys are a
  NUL-separated byte array, lookups take a `String`, there is no delete, and the "index" is a byte
  offset (see the table).

**Rust design.**
1. The C structs stay C-owned (bindgen). Rust defines `#[repr(C)] struct SetRaw<K> { h: MapHash,
   keys: *mut K }` and `MapRaw<K, V> { set: SetRaw<K>, values: *mut V }`, with a compile-time
   assert per instantiation that size and field offsets equal the bindgen `Set_T`/`Map_T_U`.
   Memory comes from xcalloc/xrealloc/xfree, because C frees it with `set_destroy`/`map_destroy`.
2. `trait MhKey: Copy { fn hash(self) -> u32; fn equal(a: Self, b: Self) -> bool; }`, with one
   impl per key type that copies the C hash exactly. `hash_int` is the cast to u32. `ptr_t` goes
   through u64 (`ARCH_64`). `cstr_t`/`String` use the `h*31 + byte` loop (`String` honours
   `size`). `path_t` calls `path_fold_char` and stops at a lone trailing separator. `HlEntry` and
   `ColorKey` hash and compare **raw bytes over `sizeof`**, including any padding, the same as the
   C `memcmp`. `trait MapValue: Copy { const INIT: Self; }` copies `value_init_*`. Note
   `ColorItem`'s -1 ids and `MTDAMAGE_PAIR_INIT`.
3. A generic core (`find_bucket`, `get`, `rehash`, `put`, `delete`, `map_ref`, `map_put_ref`,
   `map_del`) over raw pointers. It keeps the `double` load-factor arithmetic, `roundup32`, the
   16-bucket minimum, swap-with-last delete, and `libc::abort()` at the same 4 points (RULES 4).
4. Monomorphised generics can't be `#[no_mangle]`, so two `macro_rules!`
   (`mh_key_impl!(int, c_int)`, `map_value_impl!(int, ptr_t)`) emit the 98 `#[unsafe(no_mangle)]
   pub unsafe extern "C" fn` shims with the exact C names. Each shim is one call into the inlined
   generic core. Later Rust callers use the generic core directly, with no FFI hop.
5. **Headers and abi-check.** cbindgen does not expand `macro_rules!` (that needs nightly
   `parse.expand`), so `map.rs.h` would list only `mh_realloc`, `mh_clear`, `pmap_del2`. The
   other prototypes keep coming from the `MH_DECLS`/`KEY_DECLS`/`MAP_DECLS` macros in map_defs.h,
   which are already the C declarations. The merge-base generated header doesn't list them
   either, so abi-check needs a second reference for map: the preprocessed map_defs.h (`cc -E`
   with the nvim flags). The shim macro also emits a name/signature table for it to compare.
6. map_glyph_cache gets its own small non-generic impl (4 shims), which shares `MapHash` and
   `mh_realloc`. Port it in the same step as map.
7. Q13: `hash_path_t`/`equal_path_t` have MSWIN and `CASE_INSENSITIVE_FILENAME` branches. Rust
   carries the Linux behaviour only, and map.c stays in C behind `#ifndef __linux__`.

## (a) Suggested port order inside the wave

1. **fuzzy**: small and self-contained. Introduces the qsort-comparator rule (Q9), bit-exact
   `double` scoring, and eval functions with `EvalFuncData` by value (Q10).
2. **profile**: integer `proftime_T` arithmetic, a static return buffer, libc `fprintf` float output,
   and the first ex-command and cmdexpand fn-pointers of the wave.
3. **cmdhist**: static ring arrays and a layout shared with shada (`hisstr[len+1]`). Small and
   tier A (95.9%).
4. **map**, then **map_glyph_cache**: the generic design note above, plus the abi-check extension
   for macro-declared prototypes. Wave 2 Rust already calls these symbols, so get them settled
   early. The glyph offsets are the screen cell payload.
5. **keycodes**: the generated perfect-hash table (Q5) and the first exported data of the wave
   (`mod_mask_table`, Q2). Unit test.
6. **digraph**: big table, blocking `plain_vgetc`, keymap sourcing. The `keymap_unload` buffer
   depends on #28.
7. **charset**: hot, chartab bit tables, live asserts (Q6, #28 bug 1), goto-heavy `vim_str2nr`.
8. **mbyte**: the hottest code, data symbols `utf8len_tab*`, utf8proc/iconv/locale, the SSE2
   `utf_printable`. Needs the perf check (Q7). Tier B.
9. **path**: large, many platform branches, recursive expansion with statics, shell fallback,
   `NameBuff`. Unit test.
10. **strings**: gated on Q1 (the printf engine). Port the rest of the file first, then the engine.
11. **memory**: the functions are small, but every module depends on them, plus the data hooks,
    the OOM path and `free_all_mem` (Q3). Port it late so the rest of the wave is green against the
    C allocator first.
12. **message**: last. Variadic shim, 108 globals, UI/grid, re-entrant prompts, Lua callbacks,
    #28 bug 3.

## (b) Cross-cutting design questions

1. **Exported variadics and the printf engine** (strings, message). Wave 2 Q1 settled the pattern
   (a C shim, as for `logmsg`). The new question is where the line goes for the printf engine:
   `vim_vsnprintf_typval` consumes the `va_list` throughout its 850 lines. (a) Keep the whole engine
   in C as a boundary, like `log_shim.c`. (b) The shim does only the `va_arg` reading: Rust scans
   the format for argument types (`parse_fmt_types` plus the sequential order), C pulls each
   argument into a tagged array, and a Rust core formats. The risk with (b) is that the scan must
   reproduce exactly which `va_arg` C reads on every path, including error paths. message.c's 8
   variadics are thin (format into the same buffer, then call one function), so they can go in a
   `message_shim.c` either way.
2. **Exported data** (mbyte, keycodes, memory). `utf8len_tab`, `utf8len_tab_zero` and
   `mod_mask_table` become `#[unsafe(no_mangle)] pub static`, with the wave 1 data abi-check
   (`nm -S` size and section). Should the `UNIT_TESTING` hooks `mem_malloc` & co. stay exported
   and be routed through, as in C, even though nothing uses them?
3. **`free_all_mem` under EXITFREE** (memory). It is compiled only in sanitizer builds (not in the
   gate), calls about 60 functions across some 30 modules, and runs Ex commands. Should it be
   ported, or kept in C?
4. **map.c generics**: approve the design note (generic core, `macro_rules!` shims, layout
   asserts, abi-check against preprocessed map_defs.h).
5. **Generated tables** (keycodes, message). PORTING.md §5 keeps generated C until wave 7.
   `key_names_table` and `get_special_key_code_hash` are `static` in the generated header, and
   bindgen cannot import static data. How does Rust reach them?
6. **C `assert()` vs `debug_assert!`** (charset, strings, message, mbyte, path, fuzzy, memory,
   cmdhist, ...; 56 asserts). The asserts are live in RelWithDebInfo (`RELDEBUG`), but the Rust
   release profile turns `debug_assert!` off. RULES §2 maps `FUNC_ATTR_*` to `debug_assert!`; it
   says nothing about real `assert()`. `getdigits_int`'s assert is user-reachable (#28 bug 1).
7. **Hot paths and performance** (mbyte, charset, strings, memory, map, map_glyph_cache). There
   is no performance gate today. C callers keep the inline ASCII fast paths from mbyte.h, but
   every call into a ported exported function becomes a cross-language call (no cross-language
   LTO with plain CMake). For C-to-C these calls were already cross-TU, so the cost should
   be similar, but nobody has measured it.
8. **Static return buffers and global scratch buffers** (charset `transchar_charbuf`, keycodes
   `get_special_key`, profile `profile_msg`, mbyte `mb_unescape`, digraph `get_digraph_for_char`,
   message `str2special`; `IObuff` in message, cmdhist, profile, mbyte; `NameBuff` in path). Callers
   rely on the pointer staying valid until the next call, and on the side effects in `IObuff`.
9. **qsort/bsearch ordering** (fuzzy, profile, path, mbyte, strings). Rust's slice sorts don't
   order ties the way glibc `qsort` does. profile's ties depend on timing, and `sort_strings` has
   ties between equal strings.
10. **Fn-pointer exports**: `ex_messages`, `ex_loadkeymap`, `ex_profile`, `ex_history` (ex_cmds
    table); `get_encoding_name`, `get_history_arg`, `get_profile_name` (expansion);
    `validate_messagesopt`, `did_set_messagesopt` (options table); `cmp_keyvalue_value*`; and 37
    eval functions (`f_*`: strings 23, mbyte 4, digraph 4, cmdhist 4, fuzzy 2), whose third
    parameter is the **union `EvalFuncData` passed by value**.
11. **By-value structs and unions across the ABI**: `MsgID`/`Object` and `HlMessage` (message),
    `String` (`msg_multiline`, `concat_fnames` both ways, `mh_*_glyph`, the `String` map keys),
    `StrCharInfo`→`ClusterInfo` (mbyte), `ArenaMem` (memory), `EvalFuncData`, and the map keys
    and values passed by value (`HlEntry` is about 52 bytes, so it goes on the stack;
    `ColorItem`, `MTDamagePair`, `StcClick(s)` are returned by value from `map_del_*`).
12. **message.c and the UI**: msg state lives in main.c-defined globals plus message.h `EXTERN`s.
    `ui_call_*` are generated C, and prompts and UI flushes re-enter the event loop and Lua.
13. **C prototype attributes**: when cbindgen headers replace the generated ones, the C callers
    lose `FUNC_ATTR_MALLOC`, `ALLOC_SIZE`, `NONNULL_RET` and `WARN_UNUSED_RESULT` on `xmalloc` &
    co. These feed GCC warnings, `_FORTIFY_SOURCE` object sizes and optimisation, but they don't
    change behaviour. The `FUNC_ATTR_PRINTF` checks survive if the variadics stay in C shims.
14. **Threads**: `msg_schedule_semsg` writes `IObuff` from whichever thread logs (an existing
    race). `arena_reuse_blk` and `try_to_free_memory`'s guard are unsynchronised.
15. **Platform scope** (path, strings, mbyte, map, memory): already answered by wave 2 Q13. Listed
    so it is explicit for `utf8_to_utf16`/`utf16_to_utf8`, `slash_adjust`, `vim_stricmp`/
    `vim_strnicmp`, `xstrnlen`, and the shared functions with MSWIN branches
    (`vim_strsave_shellescape`, about 30 blocks in path.c, `hash_path_t`).

## (c) Recommended answers (for Chris to confirm with the oracle approval)

- **Q1 variadics:** use the wave 2 pattern (a C shim, OWNERSHIP `C-boundary`). `message_shim.c`
  holds the 8 message.c variadics and `semsgv` with their static buffers. Each one formats exactly
  as today and then calls Rust (`msg`, `msg_keep`, `emsg`, `emsg_multiline`, `give_warning`,
  `loop_schedule_deferred`). For strings I recommend (b) with (a) as the fallback.
  `strings_printf_shim.c` holds the 5 variadics, `vim_vsnprintf` and `vim_vsnprintf_typval`; it
  asks Rust for the argument types, reads them with `va_arg` into a `FmtArg` array, and calls the
  Rust formatter, which keeps libc `snprintf` for floats. If the type scan can't be shown to match
  C on the error paths (differential fuzzing of format strings against the C reference build in
  the evidence pack), keep the engine in C. Rust callers keep calling the variadics with `"%s"`, as
  in wave 2.
- **Q2 data:** Rust defines `utf8len_tab`, `utf8len_tab_zero` and `mod_mask_table` as immutable
  `#[unsafe(no_mangle)] pub static`s (section `R`, same size; data abi-check as for `hash_removed`).
  Keep the four `mem_*` hooks exported and route memory.c's allocations through them, so the
  symbol set and the `UNIT_TESTING` behaviour don't change (one indirect call each).
- **Q3 EXITFREE:** move `free_all_mem` and `entered_free_all_mem` unchanged into a C boundary file
  (still `#ifdef EXITFREE`). It calls into some 30 modules and runs Ex commands, and the gate never
  compiles it. The Rust memory crate exports `arena_free_reuse_blks` for it (a new exported
  symbol, listed in the evidence pack's renamed-statics list).
- **Q4 map:** approve the design note.
- **Q5 generated tables:** a small C boundary TU (`keycodes_table.c`) includes
  `keycode_names.generated.h` and exports `get_special_key_code_hash` plus two accessors (the
  entry count, and the entry by index). The generator stays as it is until wave 7. For message.c,
  bindgen imports `OptKeyDict_mopt` and the `KEYSET_OPTIDX_*` constants, and `HAS_KEY` is
  re-implemented in nvim-sys.
- **Q6 asserts:** every C `assert()` becomes `assert!` (on in release, like `RELDEBUG`).
  `FUNC_ATTR_*` contracts stay `debug_assert!` (RULES §2). The abort text differs (a Rust panic
  message instead of glibc's `Assertion ... failed`), but both end in SIGABRT. Bug #28 (1)
  follows Chris's answer.
- **Q7 performance:** re-implement the mbyte.h, ascii_defs.h, charset.h and map_defs.h inlines in
  nvim-sys as `#[inline]` (the wave 2 practice for header macros). The evidence packs for mbyte,
  charset, strings, memory and map add a timing comparison against the C reference build on a
  quiet machine (startuptime, redraw of a large UTF-8 file, `:%s` over 100k lines, matchfuzzy
  over 100k items). More than 5% slower is a needs-chris item, not a gate failure.
- **Q8 buffers:** static return buffers stay `static mut` arrays at a fixed address (`&raw`, wave 2
  Q6). All `IObuff`/`NameBuff` writes are kept byte for byte (wave 2 Q14).
- **Q9 sorting:** call libc `qsort`/`bsearch` with `extern "C"` comparators wherever C does, so the
  order of ties stays the same. Exported comparators keep their signatures.
- **Q10/Q11:** add every by-value struct or union signature above to abi-check (wave 2 Q11),
  including `EvalFuncData` and the map key and value types.
- **Q12 message:** port it last. The globals stay C-owned in main.c. No Rust reference to a
  global, a `msg_grid` field or a history entry is held across `msg_puts*`, `ui_flush`,
  `safe_vgetc`, `os_breakcheck`, `apply_autocmds_group` or `callback_call` (wave 2 Q4 rule).
- **Q13 attributes:** keep a hand-written attribute redeclaration block in memory.h for the
  allocation functions (C allows redeclaring with extra attributes). abi-check verifies that it
  agrees with the cbindgen prototypes. Other modules accept the loss.
- **Q14 threads:** keep the C behaviour, and don't fix races silently (wave 2 Q7).
- **Q15:** wave 2 Q13. Non-Linux code stays in C behind `#ifndef __linux__`.
- The rest follows the earlier waves: `static mut` plus `&raw` with a single-thread invariant
  comment, `-> !` with no owned resources at `preserve_exit`/`abort`, Lua errors never cross Rust
  frames (#19), and cbindgen `.rs.h` headers.

## (d) Behaviour the port must keep (from the wave 3 triage)

**Pending on #28.** For each of these three C bugs, the port must match whatever Chris decides
(pin the current C behaviour, or fix it upstream first and pin the fix). Until then, port the
C behaviour as it is and don't fix it silently:
- charset `getdigits_int` (strict) asserts on out-of-range input. `:command -count=2147483648`, or
  a 'comments' offset of `-2147483649` with `gg=G`, aborts nvim. The boundary `number >= INT_MIN`
  itself must stay (`s-2147483648` works).
- digraph `keymap_unload` builds its `:lunmap` command in a 30-byte `buf` (`KMAP_MAXLEN + 10`), so
  a `:loadkeymap` key of 21+ characters is cut short and its lmap survives `set keymap=`.
- message `trunc_string`, "fits" branch: when `e == buflen` it can drop the tail and the `...`,
  and cut the string in the middle of a UTF-8 sequence. With `len >= 1` it can also leave `buf`
  unterminated.

**Boundaries and exact text:**
- message: `trunc_string`'s first loop stops at `e < buflen`. One grapheme can carry any number of
  composing characters, because `utfc_ptr2len` has no limit. `get_emsg_lnum` sizes its buffer
  as `20 + strlen(p)` (`line 10000:` must fit). `msg_outtrans_long` prints the `...`. The
  `:make coffee` easter egg prints `Milk and sugar?`.
- cmdhist: `num == 0` returns -1 (`histget(':', 0) == ''`, `histdel(':', 0) == 0`). The search
  separator lives at `hisstr[len+1]`. `:history` truncates to `Columns - 10`.
- keycodes: an empty `g:mapleader` means `\`. Without `REPTERM_DO_LT`, a key code that is exactly
  the last bytes is translated (`(end - src) >= 3`). The 128-byte LHS check `dlen + 64 > buf_len`
  is visible only through `mapset()`.
- strings: the count and copy loops of `vim_strsave_escaped_ext` both step whole characters. The
  E1510 message digits come from `pstart`/`digstart` (and `printf('%*d9', 2000000, 1)` gives an
  empty value, a C quirk to keep). The `%e` precision cap of 340 applies to `abs_f > 1` only for
  `f`/`F`. `str2nr` with a bad base gives E474. `vim_strsave_shellescape`'s length count must
  match its copy loop: a short count is a heap overflow (memory-only mutant, only ASAN sees it).
- charset: `str_foldcase` truncates to `buflen - 1` and shifts when the fold changes the byte length
  (KELVIN SIGN to `k`). `trans_characters` accounts for room per translation (`:set ts=` plus 600
  `^A` gives 1024/210/390). `0o7` (one octal digit) is octal.
- mbyte: `utf_find_illegal` treats a lone 0x80 as illegal. `enc_locale` maps only `_` to `-`.
  `enc_canonize` strips `8bit-`/`2byte-`. `show_utf8` stops at `rlen > IOSIZE - 20` (strlen 1009 for
  `'a' .. 200 x U+0301`). **`utf_ptr2CharInfo_impl` does not reject overlong sequences**:
  `C0 80` is one character of value 0 and length 2 (`strwidth("x\xC0\x80") == 2`), so the port
  must not validate through `core::str`.
- digraph: a header gets a newline only when `msg_col > 0`. The "Custom" header shows when
  `previous >= 0 && use_headers`. `keymap_unload` removes the lmaps. `CTRL-K {char1}` shows in
  'showcmd'. `get_digraph_chars` returns FAIL after E1214 (nothing is registered).
- path: `path_shorten_fname(full, "/")` takes the "dir is a head" shortcut. `MAXPATHL -
  sizeof("/")` (2, not 1) means a 4094-character directory still gets its `/` from `:p`.
  `simplify('foo/./')` keeps the trailing `/`.
- profile: `sn_pr_nest` is decremented only when profiling is on (`&&`). Rows where total == self
  print 11 spaces in the blank column (both sort orders).
- map: `hash_path_t` ignores exactly one trailing separator (`/q` and `/q/` dedupe in
  `v:oldfiles`). map_glyph_cache stores `k + 1`, and glyph offsets must not change on rehash
  (otherwise grid cells get resent).

**Equivalent only in C or on this platform** (the port may simplify, but diffrun must agree):
`keycodes.c:549` `emsg` is dead. `cmdhist.c:340` `len + 2` vs `+ 3`. The `xcalloc`/`xrealloc`
zero-size fallback asks for 1 byte; any non-zero size is unobservable, but glibc's unique non-NULL
`calloc(0, 1)` is what keeps the OOM path from running. `REUSE_MAX` is 4. `va_end` emits no code
on x86-64. Comparator return magnitudes (fuzzy, profile) and the map bucket layout
(`UPPER_FILL + 0.5`, 16-bucket minimum) aren't observable. They change only collisions and
rehash timing, not `keys[]` order.

**Memory-only (only ASAN/LSan sees these; the evidence pack runs the ASAN build):**
`msg_hist_free_msg` frees chunk texts. `arena_mem_free` frees every block. `keymap_init` frees its
path. `expand_in_path` frees `curdir`. `:profile start` twice frees the first name. The
`**N` memmove copies `restlen + 1` bytes. The `non_suf_match` loop must not read `files[-1]`.
`hash_path_t` must not read `p[-1]` at `p == start`.

**Assert/log-only:** `NVIM_LOG_DEBUG` is off in the gate, so `ILOG` in `emsg_multiline` doesn't
matter there. Appendix A says `cmdhist.c:642`'s assert is "compiled out". The build actually keeps
asserts (`RELDEBUG`, see Appendix B and #28 bug 1). The mutant survives only because the assert
never fires. Port it as `assert!` (Q6).
