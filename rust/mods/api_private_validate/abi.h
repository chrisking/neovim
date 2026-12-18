// Frozen copy of build/include/api/private/validate.h.generated.h from before the port
// (base afbfe931f4). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
// IWYU pragma: private, include "nvim/api/private/validate.h"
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
DLLEXPORT void api_err_invalid(Error *err, const char *name, const char *val_s, int64_t val_n, bool quote_val);
DLLEXPORT void api_err_exp(Error *err, const char *name, const char *expected, const char *actual);
DLLEXPORT void api_err_required(Error *err, const char *name);
DLLEXPORT void api_err_conflict(Error *err, const char *name, const char *name2);
DLLEXPORT bool check_string_array(Array arr, char *name, bool disallow_nl, Error *err);
#include "nvim/func_attr.h"
