#pragma once

#include <stdbool.h>

#define ARABIC_CHAR(ch)            (((ch) & 0xFF00) == 0x0600)

#include "arabic.rs.h"  // arabic.c is fully ported: rust/mods/arabic
