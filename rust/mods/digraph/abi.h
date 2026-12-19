// Frozen copy of build/include/digraph.h.generated.h from before the port
// (base 877333799b). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/digraph.h"
#define DEFINE_FUNC_ATTRIBUTES
#include "nvim/func_attr.h"
#undef DEFINE_FUNC_ATTRIBUTES
#ifndef DLLEXPORT
#  ifdef MSWIN
#    define DLLEXPORT __declspec(dllexport)
#  else
#    define DLLEXPORT
#  endif
#endif
DLLEXPORT int do_digraph(int c);
DLLEXPORT char *get_digraph_for_char(int val_arg);
DLLEXPORT int get_digraph(bool cmdline);
DLLEXPORT int digraph_get(int char1, int char2, bool meta_char) FUNC_ATTR_PURE;
DLLEXPORT bool check_digraph_chars_valid(int char1, int char2);
DLLEXPORT void putdigraph(char *str);
DLLEXPORT void listdigraphs(bool use_headers);
DLLEXPORT void digraph_getlist_common(bool list_all, typval_T *rettv);
DLLEXPORT void f_digraph_get(typval_T *argvars, typval_T *rettv, EvalFuncData fptr);
DLLEXPORT void f_digraph_getlist(typval_T *argvars, typval_T *rettv, EvalFuncData fptr);
DLLEXPORT void f_digraph_set(typval_T *argvars, typval_T *rettv, EvalFuncData fptr);
DLLEXPORT void f_digraph_setlist(typval_T *argvars, typval_T *rettv, EvalFuncData fptr);
DLLEXPORT char *keymap_init(void);
DLLEXPORT void ex_loadkeymap(exarg_T *eap);
DLLEXPORT void keymap_ga_clear(garray_T *kmap_ga);
DLLEXPORT int get_keymap_str(win_T *wp, char *fmt, char *buf, int len);
#include "nvim/func_attr.h"
