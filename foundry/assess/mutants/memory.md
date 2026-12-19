# Mutation smoke test: `memory`

Base `b58be8eb3a`, 40 mutants in tested functions (from shards): **32 killed, 8 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest | `arena_memdupz` | src/nvim/memory.c:835 [delete] `memcpy(mem, buf, size);` -> `;  // [mutant: statement deleted]` |
| 2 | killed-by-unittest (timeout) | `xmemscan` | src/nvim/memory.c:294 [arith] `return p ? (char *)p : (char *)addr + size;` -> `return p ? (char *)p : (char *)addr - size;` |
| 3 | killed-by-functionaltest | `strnequal` | src/nvim/memory.c:557 [logic] `return (a == NULL && b == NULL) \|\| (a && b && strncmp(a, b, n) == 0);` -> `return (a == NULL && b == NULL) \|\| (a && b \|\| strncmp(a, b, n) == 0);` |
| 4 | killed-by-unittest | `xfree` | src/nvim/memory.c:161 [delete] `free(ptr);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-unittest | `xstrlcat` | src/nvim/memory.c:467 [arith] `if (slen > dsize - dlen - 1) {` -> `if (slen > dsize + dlen - 1) {` |
| 6 | killed-by-unittest | `xmallocz` | src/nvim/memory.c:216 [arith] `size_t total_size = size + 1;` -> `size_t total_size = size - 1;` |
| 7 | killed-by-functionaltest | `strchrsub` | src/nvim/memory.c:307 [delete] `assert(c != NUL);` -> `;  // [mutant: statement deleted]` |
| 8 | killed-by-unittest | `arena_mem_free` | src/nvim/memory.c:811 [eq] `if (b != NULL) {` -> `if (b == NULL) {` |
| 9 | killed-by-functionaltest | `time_to_bytes` | src/nvim/memory.c:566 [const] `buf[bufi] = (uint8_t)((uint64_t)time_ >> (i * 8));` -> `buf[bufi] = (uint8_t)((uint64_t)time_ >> (i * 9));` |
| 10 | killed-by-unittest | `alloc_block` | src/nvim/memory.c:712 [rel] `if (arena_reuse_blk_count > 0) {` -> `if (arena_reuse_blk_count >= 0) {` |
| 11 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:612 [delete] `set_next(l_end, NULL);` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-unittest | `arena_align_offset` | src/nvim/memory.c:736 [arith] `return ((off + (ARENA_ALIGN - 1)) & ~(ARENA_ALIGN - 1));` -> `return ((off + (ARENA_ALIGN - 1)) & ~(ARENA_ALIGN + 1));` |
| 13 | killed-by-unittest | `xstrlcat` | src/nvim/memory.c:467 [arith] `if (slen > dsize - dlen - 1) {` -> `if (slen > dsize - dlen + 1) {` |
| 14 | killed-by-functionaltest | `arena_alloc` | src/nvim/memory.c:747 [delete] `preserve_exit(e_outofmem);  // Like xmalloc().` -> `;  // [mutant: statement deleted]` |
| 15 | survived | `xmallocz` | src/nvim/memory.c:217 [rel] `if (total_size < size) {` -> `if (total_size <= size) {` |
| 16 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:620 [delete] `set_next(r_end, NULL);` -> `;  // [mutant: statement deleted]` |
| 17 | killed-by-functionaltest | `xstrlcat` | src/nvim/memory.c:464 [rel] `assert(dlen < dsize);` -> `assert(dlen <= dsize);` |
| 18 | survived | `xrealloc` | src/nvim/memory.c:194 [const] `size_t allocated_size = size ? size : 1;` -> `size_t allocated_size = size ? size : 2;` |
| 19 | killed-by-functionaltest | `xstrlcat` | src/nvim/memory.c:468 [arith] `memmove(dst + dlen, src, dsize - dlen - 1);` -> `memmove(dst + dlen, src, dsize - dlen + 1);` |
| 20 | killed-by-unittest | `xstrlcpy` | src/nvim/memory.c:437 [arith] `size_t len = MIN(slen, dsize - 1);` -> `size_t len = MIN(slen, dsize + 1);` |
| 21 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:605 [logic] `for (int i = 0; i < size && next; i++) {` -> `for (int i = 0; i < size \|\| next; i++) {` |
| 22 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:652 [delete] `set_prev(chosen, NULL);` -> `;  // [mutant: statement deleted]` |
| 23 | killed-by-unittest | `xstrlcat` | src/nvim/memory.c:468 [arith] `memmove(dst + dlen, src, dsize - dlen - 1);` -> `memmove(dst - dlen, src, dsize - dlen - 1);` |
| 24 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:600 [logic] `for (int i = 0; i < size && right; i++) {` -> `for (int i = 0; i < size \|\| right; i++) {` |
| 25 | survived | `xcalloc` | src/nvim/memory.c:180 [delete] `preserve_exit(e_outofmem);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-unittest | `arena_align_offset` | src/nvim/memory.c:736 [arith] `return ((off + (ARENA_ALIGN - 1)) & ~(ARENA_ALIGN - 1));` -> `return ((off + (ARENA_ALIGN + 1)) & ~(ARENA_ALIGN - 1));` |
| 27 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:600 [rel] `for (int i = 0; i < size && right; i++) {` -> `for (int i = 0; i <= size && right; i++) {` |
| 28 | killed-by-functionaltest | `time_to_bytes` | src/nvim/memory.c:565 [const] `for (size_t i = 7, bufi = 0; bufi < 8; i--, bufi++) {` -> `for (size_t i = 8, bufi = 0; bufi < 8; i--, bufi++) {` |
| 29 | killed-by-unittest | `xstrlcat` | src/nvim/memory.c:474 [arith] `return slen + dlen;  // Does not include NUL.` -> `return slen - dlen;  // Does not include NUL.` |
| 30 | survived | `xcalloc` | src/nvim/memory.c:177 [delete] `try_to_free_memory();` -> `;  // [mutant: statement deleted]` |
| 31 | killed-by-functionaltest | `arena_try_alloc` | src/nvim/memory.c:763 [arith] `if (size > (ARENA_BLOCK_SIZE - sizeof(struct consumed_blk)) >> 1) {` -> `if (size > (ARENA_BLOCK_SIZE + sizeof(struct consumed_blk)) >> 1) {` |
| 32 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:661 [delete] `set_prev(merged, tail);` -> `;  // [mutant: statement deleted]` |
| 33 | killed-by-functionaltest | `xstrlcat` | src/nvim/memory.c:464 [delete] `assert(dlen < dsize);` -> `;  // [mutant: statement deleted]` |
| 34 | killed-by-functionaltest | `xstrlcat` | src/nvim/memory.c:471 [const] `memmove(dst + dlen, src, slen + 1);` -> `memmove(dst + dlen, src, slen + 2);` |
| 35 | killed-by-functionaltest | `xstrlcat` | src/nvim/memory.c:462 [rel] `assert(dsize > 0);` -> `assert(dsize >= 0);` |
| 36 | survived | `xcalloc` | src/nvim/memory.c:173 [const] `size_t allocated_count = count && size ? count : 1;` -> `size_t allocated_count = count && size ? count : 2;` |
| 37 | survived | `xcalloc` | src/nvim/memory.c:173 [logic] `size_t allocated_count = count && size ? count : 1;` -> `size_t allocated_count = count \|\| size ? count : 1;` |
| 38 | killed-by-functionaltest | `mergesort_list` | src/nvim/memory.c:579 [logic] `if (!head \|\| !get_next(head)) {` -> `if (!head && !get_next(head)) {` |
| 39 | survived | `arena_mem_free` | src/nvim/memory.c:819 [delete] `xfree(b);` -> `;  // [mutant: statement deleted]` |
| 40 | survived | `free_block` | src/nvim/memory.c:796 [rel] `if (arena_reuse_blk_count < REUSE_MAX) {` -> `if (arena_reuse_blk_count <= REUSE_MAX) {` |
