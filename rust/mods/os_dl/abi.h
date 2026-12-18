// Frozen copy of build/include/os/dl.h.generated.h from before the port
// (base 22d2a9dc3c). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/os/dl.h"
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
DLLEXPORT bool os_libcall(const char *libname, const char *funcname, const char *argv, int argi, char **str_out, int *int_out);
#include "nvim/func_attr.h"
