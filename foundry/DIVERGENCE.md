# Deliberate divergences from upstream Neovim

rust-port normally matches upstream behaviour exactly (the C code is the spec).
Each row here is a decision by Chris to differ on purpose. A port must keep the
rust-port behaviour, and an upstream merge that touches the code must keep it too
(or the row must be removed with Chris's approval).

| Area | Upstream behaviour | rust-port behaviour | Decided | Pinned by |
|---|---|---|---|---|
| msgpack_rpc/packer.c `mpack_ext` | ext payloads of 0 or 3..255 bytes are written as `0xc7 <type> <data>` with no length byte; `msgpackparse()` rejects the output | `0xc7 <len> <type> <data>`, as the msgpack spec requires | #23 | test/functional/vimscript/msgpack_encoding_spec.lua; Rust tests in rust/mods/msgpack_rpc_packer (every ext length 0..=300 and random ones up to 70000 round-trip through an independent decoder) |
