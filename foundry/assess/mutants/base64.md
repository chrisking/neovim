# Mutation smoke test: `base64`

Base `4662f47c14`, seed 1, 10 mutants in tested functions: **9 killed, 1 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `base64_encode` | src/nvim/base64.c:111 [const] `dest[out_i + 2] = alphabet[(s[src_i + 1] & 0xF) << 2 \| (s[src_i + 2] >> 6)];` -> `dest[out_i + 2] = alphabet[(s[src_i + 1] & 0xF) << 3 \| (s[src_i + 2] >> 6)];` |
| 2 | killed-by-functionaltest | `base64_encode` | src/nvim/base64.c:108 [rel] `if (src_i + 2 < src_len) {` -> `if (src_i + 2 <= src_len) {` |
| 3 | killed-by-functionaltest | `base64_decode` | src/nvim/base64.c:173 [eq] `if (d == 0) {  // Not in the alphabet, e.g. "=" before the padding.` -> `if (d != 0) {  // Not in the alphabet, e.g. "=" before the padding.` |
| 4 | killed-by-functionaltest | `base64_decode` | src/nvim/base64.c:160 [arith] `const size_t data_len = src_len - pad;` -> `const size_t data_len = src_len + pad;` |
| 5 | killed-by-functionaltest | `base64_encode` | src/nvim/base64.c:117 [const] `dest[out_i + 2] = alphabet[(s[src_i + 1] & 0xF) << 2];` -> `dest[out_i + 2] = alphabet[(s[src_i + 2] & 0xF) << 2];` |
| 6 | killed-by-functionaltest | `base64_decode` | src/nvim/base64.c:161 [arith] `const size_t out_len = src_len / 4 * 3 - pad;` -> `const size_t out_len = src_len / 4 * 3 + pad;` |
| 7 | killed-by-functionaltest | `base64_decode` | src/nvim/base64.c:178 [const] `acc_len += 6;` -> `acc_len += 7;` |
| 8 | survived | `base64_decode` | src/nvim/base64.c:187 [delete] `assert(acc_len == 2 * (int)pad);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-functionaltest | `base64_encode` | src/nvim/base64.c:82 [arith] `for (; src_i + 7 < src_len; src_i += 6) {` -> `for (; src_i - 7 < src_len; src_i += 6) {` |
| 10 | killed-by-functionaltest | `base64_encode` | src/nvim/base64.c:97 [const] `for (; src_i + 3 < src_len; src_i += 3) {` -> `for (; src_i + 3 < src_len; src_i += 4) {` |
