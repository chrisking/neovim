# Mutation smoke test: `profile`

Base `b58be8eb3a`, 40 mutants in tested functions (from shards): **30 killed, 10 survived**.

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-unittest | `profile_cmp` | src/nvim/profile.c:224 [arith] `return profile_signed(tm2 - tm1) < 0 ? -1 : 1;` -> `return profile_signed(tm2 + tm1) < 0 ? -1 : 1;` |
| 2 | killed-by-functionaltest | `time_init` | src/nvim/profile.c:954 [delete] `fprintf(stderr, _(e_notopen), fname);` -> `;  // [mutant: statement deleted]` |
| 3 | survived | `script_prof_restore` | src/nvim/profile.c:694 [logic] `if (si->sn_prof_on && --si->sn_pr_nest == 0) {` -> `if (si->sn_prof_on \|\| --si->sn_pr_nest == 0) {` |
| 4 | killed-by-functionaltest | `profile_equal` | src/nvim/profile.c:197 [eq] `return tm1 == tm2;` -> `return tm1 != tm2;` |
| 5 | killed-by-functionaltest | `script_dump_profile` | src/nvim/profile.c:745 [const] `IObuff[n + 1] = NUL;` -> `IObuff[n + 2] = NUL;` |
| 6 | killed-by-functionaltest | `profile_dump` | src/nvim/profile.c:771 [eq] `if (profile_fname == NULL) {` -> `if (profile_fname != NULL) {` |
| 7 | killed-by-oldtest | `script_dump_profile` | src/nvim/profile.c:748 [logic] `&& (pp = &PRL_ITEM(si, i))->snp_count > 0) {` -> `\|\| (pp = &PRL_ITEM(si, i))->snp_count > 0) {` |
| 8 | killed-by-oldtest | `func_line_start` | src/nvim/profile.c:548 [logic] `while (fp->uf_tml_idx > 0 && FUNCLINE(fp, fp->uf_tml_idx) == NULL) {` -> `while (fp->uf_tml_idx > 0 \|\| FUNCLINE(fp, fp->uf_tml_idx) == NULL) {` |
| 9 | killed-by-oldtest | `prof_sort_list` | src/nvim/profile.c:443 [eq] `if ((uint8_t)fp->uf_name[0] == K_SPECIAL) {` -> `if ((uint8_t)fp->uf_name[0] != K_SPECIAL) {` |
| 10 | killed-by-functionaltest | `time_msg` | src/nvim/profile.c:928 [delete] `time_diff(g_start_time, now);` -> `;  // [mutant: statement deleted]` |
| 11 | killed-by-functionaltest | `func_line_start` | src/nvim/profile.c:545 [const] `if (fp->uf_profiling && SOURCING_LNUM >= 1 && SOURCING_LNUM <= fp->uf_lines.ga_len) {` -> `if (fp->uf_profiling && SOURCING_LNUM >= 2 && SOURCING_LNUM <= fp->uf_lines.ga_len) {` |
| 12 | killed-by-oldtest | `set_context_in_profile_cmd` | src/nvim/profile.c:367 [eq] `if (*end_subcmd == NUL) {` -> `if (*end_subcmd != NUL) {` |
| 13 | killed-by-functionaltest | `func_line_start` | src/nvim/profile.c:545 [rel] `if (fp->uf_profiling && SOURCING_LNUM >= 1 && SOURCING_LNUM <= fp->uf_lines.ga_len) {` -> `if (fp->uf_profiling && SOURCING_LNUM > 1 && SOURCING_LNUM <= fp->uf_lines.ga_len) {` |
| 14 | killed-by-functionaltest | `script_dump_profile` | src/nvim/profile.c:759 [delete] `fprintf(fd, "%s", IObuff);` -> `;  // [mutant: statement deleted]` |
| 15 | survived | `profile_cmp` | src/nvim/profile.c:224 [const] `return profile_signed(tm2 - tm1) < 0 ? -1 : 1;` -> `return profile_signed(tm2 - tm1) < 0 ? -1 : 2;` |
| 16 | killed-by-functionaltest | `func_dump_profile` | src/nvim/profile.c:634 [rel] `for (int i = 0; i < fp->uf_lines.ga_len; i++) {` -> `for (int i = 0; i <= fp->uf_lines.ga_len; i++) {` |
| 17 | survived | `ex_profile` | src/nvim/profile.c:297 [delete] `xfree(profile_fname);` -> `;  // [mutant: statement deleted]` |
| 18 | killed-by-oldtest | `script_line_start` | src/nvim/profile.c:795 [logic] `if (si->sn_prof_on && SOURCING_LNUM >= 1) {` -> `if (si->sn_prof_on \|\| SOURCING_LNUM >= 1) {` |
| 19 | killed-by-oldtest | `prof_sort_list` | src/nvim/profile.c:438 [delete] `fprintf(fd, "count  total (s)   self (s)  function\n");` -> `;  // [mutant: statement deleted]` |
| 20 | killed-by-oldtest | `set_context_in_profile_cmd` | src/nvim/profile.c:372 [const] `\|\| (end_subcmd - arg == 4 && strncmp(arg, "file", 4) == 0)) {` -> `\|\| (end_subcmd - arg == 5 && strncmp(arg, "file", 4) == 0)) {` |
| 21 | survived | `prof_func_line` | src/nvim/profile.c:420 [delete] `fprintf(fd, "           ");` -> `;  // [mutant: statement deleted]` |
| 22 | killed-by-functionaltest | `script_prof_save` | src/nvim/profile.c:677 [rel] `if (current_sctx.sc_sid > 0 && current_sctx.sc_sid <= script_items.ga_len) {` -> `if (current_sctx.sc_sid > 0 && current_sctx.sc_sid < script_items.ga_len) {` |
| 23 | killed-by-unittest | `profile_cmp` | src/nvim/profile.c:221 [eq] `if (tm1 == tm2) {` -> `if (tm1 != tm2) {` |
| 24 | killed-by-functionaltest | `profile_cmp` | src/nvim/profile.c:224 [rel] `return profile_signed(tm2 - tm1) < 0 ? -1 : 1;` -> `return profile_signed(tm2 - tm1) <= 0 ? -1 : 1;` |
| 25 | killed-by-functionaltest | `func_dump_profile` | src/nvim/profile.c:613 [delete] `fprintf(fd, "FUNCTION  %s()\n", fp->uf_name);` -> `;  // [mutant: statement deleted]` |
| 26 | killed-by-functionaltest | `profile_dump` | src/nvim/profile.c:776 [eq] `if (fd == NULL) {` -> `if (fd != NULL) {` |
| 27 | survived | `script_line_start` | src/nvim/profile.c:801 [logic] `&& si->sn_prl_ga.ga_len < si->sn_prl_ga.ga_maxlen) {` -> `\|\| si->sn_prl_ga.ga_len < si->sn_prl_ga.ga_maxlen) {` |
| 28 | killed-by-functionaltest | `func_dump_profile` | src/nvim/profile.c:632 [delete] `fprintf(fd, "count  total (s)   self (s)\n");` -> `;  // [mutant: statement deleted]` |
| 29 | killed-by-functionaltest | `func_dump_profile` | src/nvim/profile.c:635 [eq] `if (FUNCLINE(fp, i) == NULL) {` -> `if (FUNCLINE(fp, i) != NULL) {` |
| 30 | survived | `profile_cmp` | src/nvim/profile.c:224 [const] `return profile_signed(tm2 - tm1) < 0 ? -1 : 1;` -> `return profile_signed(tm2 - tm1) < 0 ? -2 : 1;` |
| 31 | killed-by-functionaltest | `script_line_start` | src/nvim/profile.c:791 [rel] `if (current_sctx.sc_sid <= 0 \|\| current_sctx.sc_sid > script_items.ga_len) {` -> `if (current_sctx.sc_sid < 0 \|\| current_sctx.sc_sid > script_items.ga_len) {` |
| 32 | killed-by-functionaltest | `script_dump_profile` | src/nvim/profile.c:761 [delete] `fclose(sfd);` -> `;  // [mutant: statement deleted]` |
| 33 | killed-by-functionaltest | `script_prof_save` | src/nvim/profile.c:679 [logic] `if (si->sn_prof_on && si->sn_pr_nest++ == 0) {` -> `if (si->sn_prof_on \|\| si->sn_pr_nest++ == 0) {` |
| 34 | killed-by-functionaltest | `script_line_start` | src/nvim/profile.c:800 [rel] `while (si->sn_prl_ga.ga_len <= si->sn_prl_idx` -> `while (si->sn_prl_ga.ga_len < si->sn_prl_idx` |
| 35 | survived | `script_line_end` | src/nvim/profile.c:846 [const] `si->sn_prl_idx = -1;` -> `si->sn_prl_idx = -2;` |
| 36 | killed-by-functionaltest | `time_msg` | src/nvim/profile.c:942 [delete] `fprintf(time_fd, ": %s\n", mesg);` -> `;  // [mutant: statement deleted]` |
| 37 | killed-by-functionaltest | `script_dump_profile` | src/nvim/profile.c:740 [logic] `while (n > 0 && (IObuff[n] & 0xc0) == 0x80) {` -> `while (n > 0 \|\| (IObuff[n] & 0xc0) == 0x80) {` |
| 38 | survived | `prof_func_line` | src/nvim/profile.c:425 [delete] `fprintf(fd, "           ");` -> `;  // [mutant: statement deleted]` |
| 39 | survived | `time_init` | src/nvim/profile.c:961 [arith] `int r = setvbuf(time_fd, startuptime_buf, _IOFBF, bufsize + 1);` -> `int r = setvbuf(time_fd, startuptime_buf, _IOFBF, bufsize - 1);` |
| 40 | survived | `func_line_start` | src/nvim/profile.c:545 [logic] `if (fp->uf_profiling && SOURCING_LNUM >= 1 && SOURCING_LNUM <= fp->uf_lines.ga_len) {` -> `if (fp->uf_profiling && SOURCING_LNUM >= 1 \|\| SOURCING_LNUM <= fp->uf_lines.ga_len) {` |
