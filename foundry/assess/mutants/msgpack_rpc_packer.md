# Mutation smoke test: `msgpack_rpc/packer`

Base `843ae1e85a`, 32 mutants in tested functions (from shards): **27 killed, 5 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest (timeout) | `mpack_integer` | src/nvim/msgpack_rpc/packer.c:57 [delete] `mpack_w4(ptr, (uint32_t)i);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-functionaltest (timeout) | `mpack_object_inner` | src/nvim/msgpack_rpc/packer.c:254 [eq] `if (current->type == kObjectTypeArray && current_size == 1) {` -> `if (current->type == kObjectTypeArray && current_size != 1) {` |
| 3 | killed-by-functionaltest (timeout) | `mpack_object_inner` | src/nvim/msgpack_rpc/packer.c:233 [delete] `mpack_float8(&packer->ptr, current->data.floating);` -> `;  // [mutant: statement deleted]` |
| 4 | killed-by-functionaltest (timeout) | `mpack_object_inner` | src/nvim/msgpack_rpc/packer.c:236 [delete] `mpack_str(current->data.string, packer);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-functionaltest | `mpack_integer` | src/nvim/msgpack_rpc/packer.c:54 [delete] `mpack_w8(ptr, (char *)&i);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `mpack_bin` | src/nvim/msgpack_rpc/packer.c:105 [delete] `mpack_w2(&packer->ptr, (uint32_t)len);` -> `;  // [mutant: statement deleted]` |
| 7 | killed-by-functionaltest (timeout) | `mpack_object_inner` | src/nvim/msgpack_rpc/packer.c:290 [delete] `mpack_str(it->key, packer);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-functionaltest (timeout) | `mpack_uint64` | src/nvim/msgpack_rpc/packer.c:41 [delete] `mpack_w8(ptr, (char *)&i);` -> `;  // [mutant: statement deleted]` |
| 9 | survived | `mpack_bin` | src/nvim/msgpack_rpc/packer.c:100 [rel] `if (len < 0xff) {` -> `if (len <= 0xff) {` |
| 10 | killed-by-functionaltest (timeout) | `mpack_object_inner` | src/nvim/msgpack_rpc/packer.c:241 [delete] `mpack_handle(current->type, (handle_T)current->data.integer, packer);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `flush_string_buffer` | src/nvim/msgpack_rpc/packer.c:320 [arith] `buffer->endptr = buffer->startptr + new_capacity;` -> `buffer->endptr = buffer->startptr - new_capacity;` |
| 12 | killed-by-functionaltest (timeout) | `mpack_object_inner` | src/nvim/msgpack_rpc/packer.c:254 [logic] `if (current->type == kObjectTypeArray && current_size == 1) {` -> `if (current->type == kObjectTypeArray \|\| current_size == 1) {` |
| 13 | killed-by-functionaltest | `mpack_ext` | src/nvim/msgpack_rpc/packer.c:150 [delete] `mpack_w(&packer->ptr, type);` -> `;  // [mutant: statement deleted]` |
| 14 | survived | `mpack_integer` | src/nvim/msgpack_rpc/packer.c:58 [rel] `} else if (i < -0x80) {` -> `} else if (i <= -0x80) {` |
| 15 | killed-by-functionaltest (timeout) | `mpack_object` | src/nvim/msgpack_rpc/packer.c:180 [delete] `mpack_object_inner(obj, NULL, 0, packer);` -> `;  // [mutant: statement deleted]` |
| 16 | killed-by-functionaltest (timeout) | `mpack_uint64` | src/nvim/msgpack_rpc/packer.c:43 [delete] `mpack_uint(ptr, (uint32_t)i);` -> `;  // [mutant: statement deleted]` |
| 17 | killed-by-functionaltest | `flush_string_buffer` | src/nvim/msgpack_rpc/packer.c:319 [arith] `buffer->ptr = buffer->startptr + len;` -> `buffer->ptr = buffer->startptr - len;` |
| 18 | killed-by-functionaltest | `mpack_handle` | src/nvim/msgpack_rpc/packer.c:157 [logic] `if (-0x1f <= handle && handle <= 0x7f) {` -> `if (-0x1f <= handle \|\| handle <= 0x7f) {` |
| 19 | killed-by-functionaltest | `mpack_object_array` | src/nvim/msgpack_rpc/packer.c:186 [rel] `if (arr.size > 0) {` -> `if (arr.size >= 0) {` |
| 20 | killed-by-functionaltest (timeout) | `mpack_handle` | src/nvim/msgpack_rpc/packer.c:171 [delete] `mpack_w(&packer->ptr, packsize);` -> `;  // [mutant: statement deleted]` |
| 21 | killed-by-functionaltest (timeout) | `mpack_w8` | src/nvim/msgpack_rpc/packer.c:31 [rel] `for (int i = 7; i >= 0; i--) {` -> `for (int i = 7; i > 0; i--) {` |
| 22 | killed-by-functionaltest | `mpack_object_inner` | src/nvim/msgpack_rpc/packer.c:216 [delete] `api_free_luaref(current->data.luaref);` -> `;  // [mutant: statement deleted]` |
| 23 | survived | `mpack_integer` | src/nvim/msgpack_rpc/packer.c:61 [rel] `} else if (i < -0x20) {` -> `} else if (i <= -0x20) {` |
| 24 | survived | `mpack_ext` | src/nvim/msgpack_rpc/packer.c:140 [delete] `mpack_w(&packer->ptr, 0xc7);` -> `;  // [mutant: statement deleted]` |
| 25 | killed-by-functionaltest | `mpack_str` | src/nvim/msgpack_rpc/packer.c:91 [delete] `abort();` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest | `mpack_uint64` | src/nvim/msgpack_rpc/packer.c:40 [delete] `mpack_w(ptr, 0xcf);` -> `;  // [mutant: statement deleted]` |
| 27 | killed-by-functionaltest (timeout) | `mpack_handle` | src/nvim/msgpack_rpc/packer.c:159 [delete] `mpack_w(&packer->ptr, exttype);` -> `;  // [mutant: statement deleted]` |
| 28 | killed-by-functionaltest | `mpack_integer` | src/nvim/msgpack_rpc/packer.c:60 [delete] `mpack_w2(ptr, (uint32_t)i);` -> `;  // [mutant: statement deleted]` |
| 29 | survived | `mpack_bin` | src/nvim/msgpack_rpc/packer.c:110 [delete] `abort();` -> `;  // [mutant: statement deleted]` |
| 30 | killed-by-functionaltest | `mpack_integer` | src/nvim/msgpack_rpc/packer.c:59 [delete] `mpack_w(ptr, 0xd1);` -> `;  // [mutant: statement deleted]` |
| 31 | killed-by-functionaltest (timeout) | `mpack_integer` | src/nvim/msgpack_rpc/packer.c:62 [delete] `mpack_w(ptr, 0xd0);` -> `;  // [mutant: statement deleted]` |
| 32 | killed-by-functionaltest (timeout) | `mpack_object_array` | src/nvim/msgpack_rpc/packer.c:188 [rel] `mpack_object_inner(&arr.items[0], arr.size > 1 ? &container : NULL, 1, packer);` -> `mpack_object_inner(&arr.items[0], arr.size >= 1 ? &container : NULL, 1, packer);` |
