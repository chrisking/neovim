# Mutation smoke test: `os/lang`

Base `843ae1e85a`, 36 mutants in tested functions (from shards): **22 killed, 6 survived**, 8 equivalent by identical object (not counted).

| # | Result | Function | Mutant |
|---|---|---|---|
| 1 | killed-by-oldtest | `get_lang_arg` | src/nvim/os/lang.c:331 [arith] `return locales[idx - 4];` -> `return locales[idx + 4];` |
| 2 | survived | `ex_language` | src/nvim/os/lang.c:241 [delete] `init_isf_chartab();` -> `;  // [mutant: statement deleted]` |
| 3 | equivalent (identical object) | `get_mess_env` | src/nvim/os/lang.c:82 [eq] `if (p != NULL) {` -> `if (p == NULL) {` |
| 4 | killed-by-oldtest | `ex_language` | src/nvim/os/lang.c:181 [eq] `if (*name == NUL) {` -> `if (*name != NUL) {` |
| 5 | killed-by-oldtest | `set_lang_var` | src/nvim/os/lang.c:107 [delete] `set_vim_var_string(VV_CTYPE, loc, -1);` -> `;  // [mutant: statement deleted]` |
| 6 | equivalent (identical object) | `ex_language` | src/nvim/os/lang.c:193 [eq] `if (what == VIM_LC_MESSAGES) {` -> `if (what != VIM_LC_MESSAGES) {` |
| 7 | killed-by-functionaltest | `ex_language` | src/nvim/os/lang.c:216 [delete] `os_setenv("LC_ALL", "", 1);` -> `;  // [mutant: statement deleted]` |
| 8 | equivalent (identical object) | `lang_init` | src/nvim/os/lang.c:366 [delete] `os_setenv("LANG", buf, true);` -> `;  // [mutant: statement deleted]` |
| 9 | killed-by-oldtest | `find_locales` | src/nvim/os/lang.c:261 [eq] `if (locale_a == NULL) {` -> `if (locale_a != NULL) {` |
| 10 | killed-by-functionaltest | `ex_language` | src/nvim/os/lang.c:227 [eq] `if (what != LC_CTYPE) {` -> `if (what == LC_CTYPE) {` |
| 11 | killed-by-functionaltest | `init_locale` | src/nvim/os/lang.c:138 [delete] `TIME_MSG("locale set");` -> `;  // [mutant: statement deleted]` |
| 12 | killed-by-oldtest | `get_locales` | src/nvim/os/lang.c:338 [eq] `if (locales == NULL) {` -> `if (locales != NULL) {` |
| 13 | killed-by-functionaltest | `get_lang_arg` | src/nvim/os/lang.c:331 [const] `return locales[idx - 4];` -> `return locales[idx - 5];` |
| 14 | killed-by-oldtest | `ex_language` | src/nvim/os/lang.c:190 [delete] `smsg(0, _("Current %slanguage: \"%s\""), whatstr, p);` -> `;  // [mutant: statement deleted]` |
| 15 | killed-by-functionaltest | `ex_language` | src/nvim/os/lang.c:225 [delete] `os_setenv("LANGUAGE", "", 1);` -> `;  // [mutant: statement deleted]` |
| 16 | killed-by-functionaltest | `init_locale` | src/nvim/os/lang.c:137 [delete] `textdomain(PROJECT_NAME);` -> `;  // [mutant: statement deleted]` |
| 17 | survived | `ex_language` | src/nvim/os/lang.c:161 [const] `if ((*p == NUL \|\| ascii_iswhite(*p)) && p - eap->arg >= 3) {` -> `if ((*p == NUL \|\| ascii_iswhite(*p)) && p - eap->arg >= 4) {` |
| 18 | survived | `ex_language` | src/nvim/os/lang.c:161 [rel] `if ((*p == NUL \|\| ascii_iswhite(*p)) && p - eap->arg >= 3) {` -> `if ((*p == NUL \|\| ascii_iswhite(*p)) && p - eap->arg > 3) {` |
| 19 | survived | `ex_language` | src/nvim/os/lang.c:218 [eq] `if (what != LC_TIME && what != LC_COLLATE) {` -> `if (what != LC_TIME && what == LC_COLLATE) {` |
| 20 | survived | `set_lang_var` | src/nvim/os/lang.c:107 [const] `set_vim_var_string(VV_CTYPE, loc, -1);` -> `set_vim_var_string(VV_CTYPE, loc, -2);` |
| 21 | equivalent (identical object) | `lang_init` | src/nvim/os/lang.c:355 [const] `char buf[50] = { 0 };` -> `char buf[51] = { 0 };` |
| 22 | killed-by-oldtest | `ex_language` | src/nvim/os/lang.c:187 [eq] `if (p == NULL \|\| *p == NUL) {` -> `if (p == NULL \|\| *p != NUL) {` |
| 23 | killed-by-oldtest | `get_lang_arg` | src/nvim/os/lang.c:323 [const] `if (idx == 3) {` -> `if (idx == 4) {` |
| 24 | killed-by-oldtest | `set_lang_var` | src/nvim/os/lang.c:116 [delete] `set_vim_var_string(VV_COLLATE, loc, -1);` -> `;  // [mutant: statement deleted]` |
| 25 | killed-by-functionaltest | `ex_language` | src/nvim/os/lang.c:166 [eq] `} else if (STRNICMP(eap->arg, "ctype", (size_t)(p - eap->arg)) == 0) {` -> `} else if (STRNICMP(eap->arg, "ctype", (size_t)(p - eap->arg)) != 0) {` |
| 26 | killed-by-functionaltest | `find_locales` | src/nvim/os/lang.c:275 [delete] `xfree(locale_a);` -> `;  // [mutant: statement deleted]` |
| 27 | equivalent (identical object) | `lang_init` | src/nvim/os/lang.c:371 [delete] `ELOG("$LANG is empty and the macOS primary language cannot be inferred.");` -> `;  // [mutant: statement deleted]` |
| 28 | equivalent (identical object) | `get_mess_env` | src/nvim/os/lang.c:87 [eq] `if (p != NULL) {` -> `if (p == NULL) {` |
| 29 | killed-by-functionaltest | `get_lang_arg` | src/nvim/os/lang.c:317 [const] `if (idx == 1) {` -> `if (idx == 2) {` |
| 30 | killed-by-functionaltest | `get_lang_arg` | src/nvim/os/lang.c:323 [eq] `if (idx == 3) {` -> `if (idx != 3) {` |
| 31 | equivalent (identical object) | `lang_init` | src/nvim/os/lang.c:363 [eq] `if (strcasestr(buf, "utf-8") == NULL) {` -> `if (strcasestr(buf, "utf-8") != NULL) {` |
| 32 | killed-by-oldtest | `get_lang_arg` | src/nvim/os/lang.c:320 [eq] `if (idx == 2) {` -> `if (idx != 2) {` |
| 33 | survived | `ex_language` | src/nvim/os/lang.c:218 [eq] `if (what != LC_TIME && what != LC_COLLATE) {` -> `if (what == LC_TIME && what != LC_COLLATE) {` |
| 34 | killed-by-oldtest | `ex_language` | src/nvim/os/lang.c:174 [eq] `} else if (STRNICMP(eap->arg, "collate", (size_t)(p - eap->arg)) == 0) {` -> `} else if (STRNICMP(eap->arg, "collate", (size_t)(p - eap->arg)) != 0) {` |
| 35 | killed-by-functionaltest | `init_locale` | src/nvim/os/lang.c:130 [delete] `snprintf(localepath, sizeof(localepath), "%s", get_vim_var_str(VV_PROGPATH));` -> `;  // [mutant: statement deleted]` |
| 36 | equivalent (identical object) | `lang_init` | src/nvim/os/lang.c:362 [eq] `sizeof(buf) - 10, buf) == noErr && *buf) {` -> `sizeof(buf) - 10, buf) != noErr && *buf) {` |
