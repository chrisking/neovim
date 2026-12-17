// Headers bindgen reads. Only items matching allowlist.txt are emitted.
// Add a header here when a ported module needs something from it.
#include <math.h>
#include <stdlib.h>

#include "nvim/vim_defs.h"
#include "nvim/api/private/defs.h"
#include "nvim/api/private/helpers.h"
#include "nvim/memory.h"
#include "nvim/sha256.h"
#include "nvim/tui/ugrid.h"
#include <libintl.h>
#include "nvim/errors.h"
#include "nvim/garray_defs.h"
#include "nvim/log.h"
#include "nvim/message.h"
#include "nvim/path.h"
#include "nvim/strings.h"
#include "nvim/option_vars.h"
#include "nvim/pos_defs.h"
#include "xdiff/xdiff.h"
#include "nvim/event/defs.h"
#include "nvim/hashtab_defs.h"
