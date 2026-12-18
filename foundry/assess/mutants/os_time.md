# Mutation smoke test: `os/time`

Base `843ae1e85a`, seed 1, 10 mutants in tested functions: **6 killed, 4 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-functionaltest | `os_ctime_r` | src/nvim/os/time.c:172 [const] `xstrlcpy(result, _("(Invalid)"), result_len - 1);` -> `xstrlcpy(result, _("(Invalid)"), result_len - 2);` |
| 2 | killed-by-functionaltest | `os_sleep` | src/nvim/os/time.c:95 [rel] `if (ms > UINT_MAX) {` -> `if (ms >= UINT_MAX) {` |
| 3 | killed-by-functionaltest | `os_ctime_r` | src/nvim/os/time.c:164 [const] `xstrlcpy(result, _("(Invalid)"), result_len - 1);` -> `xstrlcpy(result, _("(Invalid)"), result_len - 2);` |
| 4 | killed-by-functionaltest | `os_localtime_r` | src/nvim/os/time.c:123 [delete] `tzset();` -> `;  // [mutant: statement deleted]` |
| 5 | survived | `os_ctime_r` | src/nvim/os/time.c:172 [delete] `xstrlcpy(result, _("(Invalid)"), result_len - 1);` -> `;  // [mutant: statement deleted]` |
| 6 | killed-by-functionaltest | `os_ctime_r` | src/nvim/os/time.c:176 [delete] `xstrlcat(result, "\n", result_len);` -> `;  // [mutant: statement deleted]` |
| 7 | survived | `os_ctime_r` | src/nvim/os/time.c:163 [eq] `if (clock_local_ptr == NULL) {` -> `if (clock_local_ptr != NULL) {` |
| 8 | survived | `os_ctime_r` | src/nvim/os/time.c:164 [arith] `xstrlcpy(result, _("(Invalid)"), result_len - 1);` -> `xstrlcpy(result, _("(Invalid)"), result_len + 1);` |
| 9 | killed-by-functionaltest | `os_realtime` | src/nvim/os/time.c:47 [eq] `if ((error_number = uv_clock_gettime(UV_CLOCK_REALTIME, &ts)) != 0) {` -> `if ((error_number = uv_clock_gettime(UV_CLOCK_REALTIME, &ts)) == 0) {` |
| 10 | survived | `os_ctime_r` | src/nvim/os/time.c:167 [arith] `if (strftime(result, result_len - 1, _("%a %b %d %H:%M:%S %Y"), clock_local_ptr) == 0) {` -> `if (strftime(result, result_len + 1, _("%a %b %d %H:%M:%S %Y"), clock_local_ptr) == 0) {` |
