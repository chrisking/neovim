# Mutation smoke test: `os/fileio`

Base `843ae1e85a`, 38 mutants in tested functions (from shards): **23 killed, 13 survived**, 2 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | survived | `file_skip` | src/nvim/os/fileio.c:386 [rel] `} else if ((size_t)r_ret > skip_remaining) {` -> `} else if ((size_t)r_ret >= skip_remaining) {` |
| 2 | survived | `file_write` | src/nvim/os/fileio.c:336 [rel] `if (size < file_space(fp)) {` -> `if (size <= file_space(fp)) {` |
| 3 | killed-by-unittest | `file_open` | src/nvim/os/fileio.c:64 [eq] `FLAG(flags, kFileReadOnly, O_RDONLY, kFalse, wr != kTrue);` -> `FLAG(flags, kFileReadOnly, O_RDONLY, kFalse, wr == kTrue);` |
| 4 | killed-by-unittest | `file_open` | src/nvim/os/fileio.c:58 [delete] `FLAG(flags, kFileCreateOnly, O_CREAT\|O_EXCL\|O_WRONLY, kTrue, true);` -> `;  // [mutant: statement deleted]` |
| 5 | killed-by-unittest | `file_open_fd` | src/nvim/os/fileio.c:113 [logic] `assert(!ret_fp->wr \|\| !ret_fp->non_blocking);` -> `assert(!ret_fp->wr && !ret_fp->non_blocking);` |
| 6 | survived | `file_skip` | src/nvim/os/fileio.c:396 [arith] `fp->bytes_read += size - skip_remaining;` -> `fp->bytes_read += size + skip_remaining;` |
| 7 | killed-by-oldtest | `file_fsync` | src/nvim/os/fileio.c:187 [logic] `&& fsync_error != UV_EROFS` -> `\|\| fsync_error != UV_EROFS` |
| 8 | survived | `file_skip` | src/nvim/os/fileio.c:388 [arith] `fp->write_pos = fp->buffer + r_ret;` -> `fp->write_pos = fp->buffer - r_ret;` |
| 9 | killed-by-functionaltest | `file_fsync` | src/nvim/os/fileio.c:187 [eq] `&& fsync_error != UV_EROFS` -> `&& fsync_error == UV_EROFS` |
| 10 | killed-by-unittest | `file_open` | src/nvim/os/fileio.c:59 [delete] `FLAG(flags, kFileCreate, O_CREAT\|O_WRONLY, kTrue, !(flags & kFileCreateOnly));` -> `;  // [mutant: statement deleted]` |
| 11 | survived | `file_write` | src/nvim/os/fileio.c:348 [rel] `if (size < ARENA_BLOCK_SIZE) {` -> `if (size <= ARENA_BLOCK_SIZE) {` |
| 12 | survived | `file_open` | src/nvim/os/fileio.c:84 [rel] `if (fd < 0) {` -> `if (fd <= 0) {` |
| 13 | killed-by-unittest | `file_write` | src/nvim/os/fileio.c:349 [delete] `memcpy(fp->write_pos, buf, size);` -> `;  // [mutant: statement deleted]` |
| 14 | killed-by-functionaltest | `file_fsync` | src/nvim/os/fileio.c:186 [eq] `if (fsync_error != UV_EINVAL` -> `if (fsync_error == UV_EINVAL` |
| 15 | survived | `file_open_fd` | src/nvim/os/fileio.c:113 [delete] `assert(!ret_fp->wr \|\| !ret_fp->non_blocking);` -> `;  // [mutant: statement deleted]` |
| 16 | killed-by-unittest | `file_write` | src/nvim/os/fileio.c:356 [logic] `return (wres != (ptrdiff_t)size && wres >= 0) ? UV_EIO : wres;` -> `return (wres != (ptrdiff_t)size \|\| wres >= 0) ? UV_EIO : wres;` |
| 17 | survived | `file_write` | src/nvim/os/fileio.c:334 [delete] `assert(fp->wr);` -> `;  // [mutant: statement deleted]` |
| 18 | killed-by-functionaltest | `file_read` | src/nvim/os/fileio.c:235 [arith] `char *buf = ret_buf + from_buffer;` -> `char *buf = ret_buf - from_buffer;` |
| 19 | survived | `file_write` | src/nvim/os/fileio.c:356 [rel] `return (wres != (ptrdiff_t)size && wres >= 0) ? UV_EIO : wres;` -> `return (wres != (ptrdiff_t)size && wres > 0) ? UV_EIO : wres;` |
| 20 | killed-by-functionaltest (timeout) | `file_read` | src/nvim/os/fileio.c:250 [logic] `if (fp->eof \|\| (called_read && fp->non_blocking)) {` -> `if (fp->eof \|\| (called_read \|\| fp->non_blocking)) {` |
| 21 | killed-by-oldtest | `file_fsync` | src/nvim/os/fileio.c:189 [logic] `&& fsync_error != UV_ENOTSUP) {` -> `\|\| fsync_error != UV_ENOTSUP) {` |
| 22 | survived | `file_close` | src/nvim/os/fileio.c:156 [rel] `if (fp->fd < 0) {` -> `if (fp->fd <= 0) {` |
| 23 | killed-by-unittest | `file_skip` | src/nvim/os/fileio.c:387 [arith] `fp->read_pos = fp->buffer + skip_remaining;` -> `fp->read_pos = fp->buffer - skip_remaining;` |
| 24 | equivalent (identical object) | `file_read` | src/nvim/os/fileio.c:297 [delete] `memcpy(buf, fp->read_pos, to_copy);` -> `;  // [mutant: statement deleted]` |
| 25 | killed-by-functionaltest | `file_open_stdin` | src/nvim/os/fileio.c:128 [eq] `if (error != 0) {` -> `if (error == 0) {` |
| 26 | killed-by-functionaltest | `file_close` | src/nvim/os/fileio.c:164 [eq] `if (close_error != 0) {` -> `if (close_error == 0) {` |
| 27 | killed-by-functionaltest | `file_close` | src/nvim/os/fileio.c:163 [delete] `free_block(fp->buffer);` -> `;  // [mutant: statement deleted]` |
| 28 | survived | `file_open` | src/nvim/os/fileio.c:64 [delete] `FLAG(flags, kFileReadOnly, O_RDONLY, kFalse, wr != kTrue);` -> `;  // [mutant: statement deleted]` |
| 29 | killed-by-functionaltest | `file_read` | src/nvim/os/fileio.c:231 [delete] `assert(!fp->wr);` -> `;  // [mutant: statement deleted]` |
| 30 | killed-by-functionaltest | `file_read` | src/nvim/os/fileio.c:263 [rel] `if (r_ret > (ptrdiff_t)read_remaining) {` -> `if (r_ret >= (ptrdiff_t)read_remaining) {` |
| 31 | survived | `file_read` | src/nvim/os/fileio.c:270 [rel] `} else if (r_ret < 0) {` -> `} else if (r_ret <= 0) {` |
| 32 | killed-by-unittest (timeout) | `file_read` | src/nvim/os/fileio.c:250 [logic] `if (fp->eof \|\| (called_read && fp->non_blocking)) {` -> `if (fp->eof && (called_read && fp->non_blocking)) {` |
| 33 | survived | `file_flush` | src/nvim/os/fileio.c:215 [rel] `return (wres >= 0) ? UV_EIO : (int)wres;` -> `return (wres > 0) ? UV_EIO : (int)wres;` |
| 34 | killed-by-functionaltest | `file_open` | src/nvim/os/fileio.c:67 [delete] `FLAG(flags, kFileMkDir, O_CREAT\|O_WRONLY, kTrue, !(flags & kFileCreateOnly));` -> `;  // [mutant: statement deleted]` |
| 35 | killed-by-functionaltest | `file_skip` | src/nvim/os/fileio.c:368 [arith] `size_t skip_remaining = size - from_buffer;` -> `size_t skip_remaining = size + from_buffer;` |
| 36 | killed-by-unittest | `file_read` | src/nvim/os/fileio.c:305 [arith] `return (ptrdiff_t)(size - read_remaining);` -> `return (ptrdiff_t)(size + read_remaining);` |
| 37 | equivalent (identical object) | `file_read` | src/nvim/os/fileio.c:278 [rel] `} else if (read_remaining >= ARENA_BLOCK_SIZE) {` -> `} else if (read_remaining > ARENA_BLOCK_SIZE) {` |
| 38 | killed-by-functionaltest | `file_open_stdin` | src/nvim/os/fileio.c:129 [delete] `ELOG("failed to open stdin: %s", os_strerror(error));` -> `;  // [mutant: statement deleted]` |
