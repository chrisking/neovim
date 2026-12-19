// Various routines dealing with allocation and deallocation of memory.
//
// Ported to Rust: rust/mods/memory. free_all_mem() (EXITFREE) is in the C
// boundary file memory_exitfree.c (plan wave 3, Q3). Only xstrnlen() stays
// here: it is compiled only without strnlen(), never on Linux.

#include <string.h>

#include "nvim/ascii_defs.h"
#include "nvim/memory.h"

#include "memory.c.generated.h"

#ifndef HAVE_STRNLEN
size_t xstrnlen(const char *s, size_t n)
  FUNC_ATTR_NONNULL_ALL FUNC_ATTR_PURE
{
  const char *end = memchr(s, NUL, n);
  if (end == NULL) {
    return n;
  }
  return (size_t)(end - s);
}
#endif
