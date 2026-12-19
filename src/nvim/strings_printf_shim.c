// strings: the C side of the printf engine (plan wave 3, Q1 (b)).
//
// Stable Rust can neither define a C-variadic function nor read a va_list, so
// the exported variadics (vim_snprintf, vim_snprintf_add,
// vim_snprintf_safelen, kv_do_printf, arena_printf) and the va_list takers
// (vim_vsnprintf, vim_vsnprintf_typval) are here. The engine itself is in
// rust/mods/strings (src/printf.rs): vim_vsnprintf_typval() has it check the
// format (vim_vsnprintf_parse_types, which gives the positional-argument
// errors), asks it which arguments the format reads (vim_vsnprintf_arg_types),
// reads exactly those with va_arg into a FmtArg array and has it format them
// (vim_vsnprintf_args). printf() arguments (typval_T) go to the formatter
// directly. ap_types is allocated and freed as in C. kv_do_printf and arena_printf use libc
// vsnprintf, as before. This file is a C boundary, listed in
// foundry/OWNERSHIP.tsv. Other systems still use the C engine in strings.c
// (plan Q15), so everything here is Linux only.

#ifdef __linux__

#include <assert.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "nvim/api/private/defs.h"
#include "nvim/api/private/helpers.h"
#include "nvim/ascii_defs.h"
#include "nvim/eval/typval_defs.h"
#include "nvim/macros_defs.h"
#include "nvim/memory.h"
#include "nvim/memory_defs.h"
#include "nvim/strings.h"
#include "nvim/strings_printf.h"
#include "nvim/vim_defs.h"

#ifdef ENABLE_ASAN_UBSAN
# include <sanitizer/asan_interface.h>
# include <sanitizer/common_interface_defs.h>
#endif

#include "strings_printf_shim.c.generated.h"

// Types of format arguments, as returned by vim_vsnprintf_arg_types().
enum {
  TYPE_INT,
  TYPE_LONGINT,
  TYPE_LONGLONGINT,
  TYPE_SIGNEDSIZET,
  TYPE_UNSIGNEDINT,
  TYPE_UNSIGNEDLONGINT,
  TYPE_UNSIGNEDLONGLONGINT,
  TYPE_SIZET,
  TYPE_POINTER,
  TYPE_PERCENT,
  TYPE_CHAR,
  TYPE_STRING,
  TYPE_FLOAT,
};

/// Arguments read without allocating.
enum { FMT_ARGS_STACK = 32, };

/// Append a formatted value to the string
///
/// @see vim_vsnprintf_typval().
int vim_snprintf_add(char *str, size_t str_m, const char *fmt, ...)
  FUNC_ATTR_PRINTF(3, 4)
{
  const size_t len = strlen(str);
  size_t space;

  if (str_m <= len) {
    space = 0;
  } else {
    space = str_m - len;
  }
  va_list ap;
  va_start(ap, fmt);
  const int str_l = vim_vsnprintf(str + len, space, fmt, ap);
  va_end(ap);
  return str_l;
}

/// Write formatted value to the string
///
/// @param[out]  str  String to write to.
/// @param[in]  str_m  String length.
/// @param[in]  fmt  String format.
///
/// @return Number of bytes excluding NUL byte that would be written to the
///         string if str_m was greater or equal to the return value.
int vim_snprintf(char *str, size_t str_m, const char *fmt, ...)
  FUNC_ATTR_PRINTF(3, 4)
{
  va_list ap;
  va_start(ap, fmt);
  const int str_l = vim_vsnprintf(str, str_m, fmt, ap);
  va_end(ap);
  return str_l;
}

/// Like vim_snprintf() except the return value can be safely used to increment a
/// buffer length.
/// Normal `snprintf()` (and `vim_snprintf()`) returns the number of bytes that
/// would have been copied if the destination buffer was large enough.
/// This means that you cannot rely on it's return value for the destination
/// length because the destination may be shorter than the source. This function
/// guarantees the returned length will never be greater than the destination length.
size_t vim_snprintf_safelen(char *str, size_t str_m, const char *fmt, ...)
{
  va_list ap;
  int str_l;

  if (str_m == 0) {
    return 0;
  }

  va_start(ap, fmt);
  str_l = vim_vsnprintf_typval(str, str_m, fmt, ap, NULL);
  va_end(ap);

  if (str_l < 0) {
    *str = NUL;
    return 0;
  }
  return ((size_t)str_l >= str_m) ? str_m - 1 : (size_t)str_l;
}

int vim_vsnprintf(char *str, size_t str_m, const char *fmt, va_list ap)
{
  return vim_vsnprintf_typval(str, str_m, fmt, ap, NULL);
}

/// Write formatted value to the string
///
/// @param[out]  str  String to write to.
/// @param[in]  str_m  String length.
/// @param[in]  fmt  String format.
/// @param[in]  ap  Values that should be formatted. Ignored if tvs is not NULL.
/// @param[in]  tvs  Values that should be formatted, for printf() Vimscript
///                  function. Must be NULL in other cases.
///
/// @return Number of bytes excluding NUL byte that would be written to the
///         string if str_m was greater or equal to the return value.
int vim_vsnprintf_typval(char *str, size_t str_m, const char *fmt, va_list ap_start,
                         typval_T *const tvs)
{
  // As in strings.c: ap_types is allocated by parse_fmt_types() (xcalloc and
  // xrealloc, freed by it on error) and freed once at the end of every call,
  // even when it is NULL. Unit tests log these allocator calls.
  const char **ap_types = NULL;
  int num_posarg = 0;
  if (vim_vsnprintf_parse_types(fmt, tvs, &ap_types, &num_posarg) == FAIL) {
    return 0;
  }

  if (tvs != NULL) {
    const int str_l = vim_vsnprintf_args(str, str_m, fmt, num_posarg, NULL, NULL, 0, tvs);
    xfree(ap_types);
    return str_l;
  }

  uint8_t types_buf[FMT_ARGS_STACK];
  FmtArg args_buf[FMT_ARGS_STACK];
  uint8_t *types = types_buf;
  FmtArg *args = args_buf;

  const int nargs = vim_vsnprintf_arg_types(fmt, ap_types, num_posarg, types_buf,
                                            FMT_ARGS_STACK);
  if (nargs > FMT_ARGS_STACK) {
    // Only for a format that reads more than FMT_ARGS_STACK va arguments:
    // these two allocations (and their frees) have no counterpart in C.
    types = xmalloc((size_t)nargs);
    args = xmalloc((size_t)nargs * sizeof(FmtArg));
    vim_vsnprintf_arg_types(fmt, ap_types, num_posarg, types, nargs);
  }

  va_list ap;
  va_copy(ap, ap_start);
  for (int i = 0; i < nargs; i++) {
    switch (types[i]) {
    case TYPE_INT:
    case TYPE_CHAR:
      args[i].i = va_arg(ap, int);
      break;
    case TYPE_LONGINT:
      args[i].i = va_arg(ap, long);
      break;
    case TYPE_LONGLONGINT:
      args[i].i = va_arg(ap, long long);  // NOLINT(runtime/int)
      break;
    case TYPE_SIGNEDSIZET:  // implementation-defined, usually ptrdiff_t
      args[i].i = va_arg(ap, ptrdiff_t);
      break;
    case TYPE_UNSIGNEDINT:
      args[i].u = va_arg(ap, unsigned);
      break;
    case TYPE_UNSIGNEDLONGINT:
      args[i].u = va_arg(ap, unsigned long);
      break;
    case TYPE_UNSIGNEDLONGLONGINT:
      args[i].u = va_arg(ap, unsigned long long);  // NOLINT(runtime/int)
      break;
    case TYPE_SIZET:
      args[i].u = va_arg(ap, size_t);
      break;
    case TYPE_POINTER:
      args[i].p = va_arg(ap, void *);
      break;
    case TYPE_STRING:
      args[i].p = va_arg(ap, const char *);
#ifdef ENABLE_ASAN_UBSAN
      // this is only for vsnprintf() emulation, v:_null_string handled in tv_str()
      if (args[i].p == NULL) {
        __sanitizer_print_stack_trace();
        __sanitizer_report_error_summary("SUMMARY: NULL argument passed to %s");
      }
#endif
      break;
    case TYPE_FLOAT:
      args[i].f = va_arg(ap, double);
      break;
    default:
      abort();  // vim_vsnprintf_arg_types() gives no other type
    }
  }
  va_end(ap);

  const int str_l = vim_vsnprintf_args(str, str_m, fmt, num_posarg, args, types, nargs, NULL);
  xfree(ap_types);

  if (types != types_buf) {
    xfree(types);
    xfree(args);
  }
  return str_l;
}

int kv_do_printf(StringBuilder *str, const char *fmt, ...)
  FUNC_ATTR_PRINTF(2, 3)
{
  size_t remaining = str->capacity - str->size;

  va_list ap;
  va_start(ap, fmt);
  int printed = vsnprintf(str->items ? str->items + str->size : NULL, remaining, fmt, ap);
  va_end(ap);

  if (printed < 0) {
    return -1;
  }

  // printed string didn't fit, resize and try again
  if ((size_t)printed >= remaining) {
    kv_ensure_space(*str, (size_t)printed + 1);  // include space for NUL terminator at the end
    assert(str->items != NULL);
    va_start(ap, fmt);
    printed = vsnprintf(str->items + str->size, str->capacity - str->size, fmt, ap);
    va_end(ap);
    if (printed < 0) {
      return -1;
    }
  }

  str->size += (size_t)printed;
  return printed;
}

String arena_printf(Arena *arena, const char *fmt, ...)
  FUNC_ATTR_PRINTF(2, 3)
{
  size_t remaining = 0;
  char *buf = NULL;
  if (arena) {
    if (!arena->cur_blk) {
      arena_alloc_block(arena);
    }

    // happy case, we can fit the printed string in the rest of the current
    // block (one pass):
    remaining = arena->size - arena->pos;
    buf = arena->cur_blk + arena->pos;
  }

  va_list ap;
  va_start(ap, fmt);
  int printed = vsnprintf(buf, remaining, fmt, ap);
  va_end(ap);

  if (printed < 0) {
    return (String)STRING_INIT;
  }

  // printed string didn't fit, allocate and try again
  if ((size_t)printed >= remaining) {
    buf = arena_alloc(arena, (size_t)printed + 1, false);
    va_start(ap, fmt);
    printed = vsnprintf(buf, (size_t)printed + 1, fmt, ap);
    va_end(ap);
    if (printed < 0) {
      return (String)STRING_INIT;
    }
  } else {
    arena->pos += (size_t)printed + 1;
  }

  return cbuf_as_string(buf, (size_t)printed);
}

#endif  // __linux__
