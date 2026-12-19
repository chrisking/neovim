// Frozen copy of build/include/map_glyph_cache.h.generated.h from before the port
// (base 0f6c71413b). foundry/bin/abi-check compiles it against
// the cbindgen prototypes: any ABI difference is a compile error. Never edit.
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
DLLEXPORT uint32_t mh_find_bucket_glyph(Set(glyph) *set, String key, bool put);
DLLEXPORT uint32_t mh_get_glyph(Set(glyph) *set, String key);
DLLEXPORT void mh_rehash_glyph(Set(glyph) *set);
DLLEXPORT uint32_t mh_put_glyph(Set(glyph) *set, String key, MHPutStatus *new);
#include "nvim/func_attr.h"
