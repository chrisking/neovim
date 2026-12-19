//! The one static library linked into `nvim_bin`.
//!
//! It holds no code of its own. Each ported module lives in `rust/mods/<m>`, and
//! this crate links it in so its `#[no_mangle]` functions end up in
//! `libnvim_rs.a`. `foundry/bin/new-module` keeps the list below in sync with
//! `Cargo.toml`. Panics abort (workspace profiles): they print the location and
//! end the process, and never unwind into C.

// Ported modules (one `use <crate> as _;` per mods/<m> crate):
use nvim_mod_api_private_validate as _;
use nvim_mod_arabic as _;
use nvim_mod_base64 as _;
use nvim_mod_channel as _;
use nvim_mod_charset as _;
use nvim_mod_cmdhist as _;
use nvim_mod_digraph as _;
use nvim_mod_event_libuv_proc as _;
use nvim_mod_event_loop as _;
use nvim_mod_event_multiqueue as _;
use nvim_mod_event_proc as _;
use nvim_mod_event_rstream as _;
use nvim_mod_event_signal as _;
use nvim_mod_event_socket as _;
use nvim_mod_event_stream as _;
use nvim_mod_event_time as _;
use nvim_mod_event_wstream as _;
use nvim_mod_fuzzy as _;
use nvim_mod_garray as _;
use nvim_mod_hashtab as _;
use nvim_mod_keycodes as _;
use nvim_mod_linematch as _;
use nvim_mod_log as _;
use nvim_mod_map as _;
use nvim_mod_map_glyph_cache as _;
use nvim_mod_math as _;
use nvim_mod_mbyte as _;
use nvim_mod_memory as _;
use nvim_mod_message as _;
use nvim_mod_msgpack_rpc_channel as _;
use nvim_mod_msgpack_rpc_packer as _;
use nvim_mod_msgpack_rpc_server as _;
use nvim_mod_msgpack_rpc_unpacker as _;
use nvim_mod_os_dl as _;
use nvim_mod_os_env as _;
use nvim_mod_os_fileio as _;
use nvim_mod_os_fs as _;
use nvim_mod_os_input as _;
use nvim_mod_os_lang as _;
use nvim_mod_os_mem as _;
use nvim_mod_os_proc as _;
use nvim_mod_os_pty_proc_unix as _;
use nvim_mod_os_shell as _;
use nvim_mod_os_signal as _;
use nvim_mod_os_stdpaths as _;
use nvim_mod_os_time as _;
use nvim_mod_os_users as _;
use nvim_mod_path as _;
use nvim_mod_profile as _;
use nvim_mod_sha256 as _;
use nvim_mod_strings as _;
use nvim_mod_tui_ugrid as _;
