// Frozen copy of build/include/os/lang.h.generated.h from before the port
// (base 2bf2686124). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/os/lang.h"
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
DLLEXPORT char *get_mess_lang(void);
DLLEXPORT void set_lang_var(void);
DLLEXPORT void init_locale(void);
DLLEXPORT void ex_language(exarg_T *eap);
DLLEXPORT void free_locales(void);
DLLEXPORT char *get_lang_arg(expand_T *xp, int idx);
DLLEXPORT char *get_locales(expand_T *xp, int idx);
DLLEXPORT void lang_init(void);
#include "nvim/func_attr.h"
