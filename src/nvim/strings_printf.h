#pragma once

#include <stddef.h>
#include <stdint.h>

#include "nvim/eval/typval_defs.h"  // IWYU pragma: keep

/// One argument of vim_vsnprintf_typval() read from a va_list by
/// strings_printf_shim.c: integers widened into `i` (signed types) or `u`
/// (unsigned types), strings and pointers in `p`, doubles in `f`.
typedef union {
  intmax_t i;
  uintmax_t u;
  const void *p;
  double f;
} FmtArg;

// The printf engine, defined in rust/mods/strings (src/printf.rs). Only
// strings_printf_shim.c calls these. foundry/bin/abi-check compares them with
// the prototypes the crate records (nvim_sys::c_abi_entry!).
int vim_vsnprintf_parse_types(const char *fmt, typval_T *tvs, const char ***ap_types,
                              int *num_posarg);
int vim_vsnprintf_arg_types(const char *fmt, const char **ap_types, int num_posarg,
                            uint8_t *types, int cap);
int vim_vsnprintf_args(char *str, size_t str_m, const char *fmt, int num_posarg,
                       const FmtArg *args, const uint8_t *types, int nargs, typval_T *tvs);
