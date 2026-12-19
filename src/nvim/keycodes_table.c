// Keycodes: the C side (plan wave 3, Q5).
//
// keycode_names.generated.h (gen_keycodes.lua + hashy) defines the static
// key_names_table[] and the static perfect hash get_special_key_code_hash().
// The generator stays as it is until wave 7, so this file includes it and
// exports the hash plus two accessors for the table. Everything else of
// keycodes.c is in rust/mods/keycodes. This file is a C boundary, listed in
// foundry/OWNERSHIP.tsv.

#include <assert.h>
#include <stdbool.h>
#include <stddef.h>

#include "nvim/api/private/defs.h"
#include "nvim/ascii_defs.h"
#include "nvim/keycodes.h"
#include "nvim/macros_defs.h"
#include "nvim/strings.h"

// The generated function is static; rename it so the exported wrapper below
// can keep the name get_special_key_code_hash.
#define get_special_key_code_hash keycode_names_hash
#include "keycode_names.generated.h"
#undef get_special_key_code_hash

#include "keycodes_table.c.generated.h"

/// Index in the key names table of the name "str" (length "len", compared
/// case-insensitively), or -1 if there is none.
int get_special_key_code_hash(const char *str, size_t len)
  FUNC_ATTR_NONNULL_ALL FUNC_ATTR_PURE FUNC_ATTR_WARN_UNUSED_RESULT
{
  return keycode_names_hash(str, len);
}

/// Number of entries in the key names table.
int keycode_names_count(void)
  FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT
{
  return (int)ARRAY_SIZE(key_names_table);
}

/// Entry "idx" (0 <= idx < keycode_names_count()) of the key names table.
///
/// @param[out]  is_alt  Whether the name is an alternative name.
/// @param[out]  name  The name; its data is static.
///
/// @return  The key code (special key code or ASCII value).
int keycode_names_entry(int idx, bool *is_alt, String *name)
  FUNC_ATTR_NONNULL_ALL
{
  assert(idx >= 0 && idx < (int)ARRAY_SIZE(key_names_table));
  *is_alt = key_names_table[idx].is_alt;
  *name = key_names_table[idx].name;
  return key_names_table[idx].key;
}
