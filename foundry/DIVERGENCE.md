# Deliberate divergences from upstream Neovim

rust-port normally matches upstream behaviour exactly (the C code is the spec).
Each row here is a decision by Chris to differ on purpose. A port must keep the
rust-port behaviour, and an upstream merge that touches the code must keep it too
(or the row must be removed with Chris's approval).

| Area | Upstream behaviour | rust-port behaviour | Decided | Pinned by |
|---|---|---|---|---|
| msgpack_rpc/packer.c `mpack_ext` | ext payloads of 0 or 3..255 bytes are written as `0xc7 <type> <data>` with no length byte; `msgpackparse()` rejects the output | `0xc7 <len> <type> <data>`, as the msgpack spec requires | #23 | test/functional/vimscript/msgpack_encoding_spec.lua; Rust tests in rust/mods/msgpack_rpc_packer (every ext length 0..=300 and random ones up to 70000 round-trip through an independent decoder) |
| usercmd.c `uc_scan_attr` (`:command -count=N`, `-range=N`) | N outside int range aborts nvim on the `getdigits_int()` assert | E178: Invalid default value for count | #28 | test/functional/vimscript/charset_spec.lua (`:command`) |
| optionstr.c `validate_comments` ('comments' offsets) | an offset outside int range aborts nvim when indenting (`getdigits_int()` assert); a `-` with no digits (`s-:/*`, `b-x:#`) makes `get_c_indent()` loop forever | both are rejected when the option is set: E474: Invalid argument | #28 (the lone `-` hang was found while fixing it) | test/functional/vimscript/charset_spec.lua (`'comments' with cindent`) |
| digraph.c `keymap_unload` | `:lunmap` is built in a 30-byte buffer: a keymap key of 21+ characters is cut short and its lmap stays after `set keymap=` | the buffer fits any key `keymap_init()` accepts (`KMAP_LLEN + 11`), so every key is unmapped | #28 | test/functional/options/keymap_spec.lua (long keys) |
| message.c `trunc_string` | when the first part has many composing characters it can fill the whole buffer; the text is then cut at the buffer size, losing the `...` and the end (e.g. `:12verbose` function return values) | codepoints are dropped from the end of the first part (then characters from the start of the last part) until `...`, the whole last part and the NUL fit | #28 | test/functional/ex_cmds/verbose_spec.lua (`:verbose`) |
| cmdhist.c `calc_hist_idx`, `ex_history` | a history index of INT_MIN (`histget(':', -2147483648)`, `histdel`) is negated, overflows, and reads far outside the table (segfault) | compared without negating (`num >= -hislen`): INT_MIN is out of range, so `histget()` returns `''` and `histdel()` 0 | #33 (1b) | test/functional/ex_cmds/history_spec.lua (most negative index) |
| mapping.c `f_mapset` | a `lhs` whose translation doesn't fit `replace_termcodes()`'s buffer (e.g. 66+ bytes) leaves the unmap arguments unset, and `buf_do_map()` reads them (segfault) | E474: Invalid argument; existing mappings are left unchanged | #34 | test/functional/vimscript/map_functions_spec.lua (`mapset()` long lhs) |
| optionstr.c `did_set_cinoptions` ('cinoptions' numbers) | a number outside int range (`>2147483648`, `n99999999999999999999`) aborts nvim on the `getdigits_int()` assert in `parse_cino()` | rejected when the option is set: E474: Invalid argument | #34 | test/functional/options/options_spec.lua (`'cinoptions'`) |
| path.c `add_path_expand_limiter` ('path' `**N`) | an N outside int range aborts nvim on the `getdigits_int()` assert during `file_in_path` completion | the limit is treated as too large and ignored (same as `**`), matching `vim_findfile_init()` | #34 | test/functional/options/options_spec.lua (`'path'`) |
