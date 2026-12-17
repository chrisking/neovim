// Frozen copy of build/include/arabic.h.generated.h from before the port
// (base afbfe931f4). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/arabic.h"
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
DLLEXPORT bool arabic_maycombine(int two) FUNC_ATTR_PURE;
DLLEXPORT bool arabic_combine(int one, int two) FUNC_ATTR_PURE;
DLLEXPORT int arabic_shape(int c, int *c1p, int prev_c, int prev_c1, int next_c);
#include "nvim/func_attr.h"
