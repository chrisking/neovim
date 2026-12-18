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
#include <string.h>
#include <time.h>
#include "nvim/event/loop.h"
#include "nvim/event/multiqueue.h"
#include "nvim/globals.h"
#include "nvim/main.h"
#include "nvim/os/input.h"
#include "nvim/os/os.h"
#include "nvim/os/time_defs.h"
#include <pwd.h>
#include <unistd.h>
#include "nvim/cmdexpand_defs.h"
#include "nvim/garray.h"
#include "nvim/lua/executor.h"
#include "nvim/msgpack_rpc/packer_defs.h"
