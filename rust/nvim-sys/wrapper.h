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
#include <fcntl.h>
#include <sys/uio.h>
#include "nvim/os/fileio.h"
#include "nvim/os/fs.h"
#include "nvim/fileio.h"
#include <signal.h>
#include "nvim/msgpack_rpc/unpacker.h"
#include "nvim/ui_client.h"
#include "nvim/grid.h"
#include "mpack/conv.h"
#include "nvim/api/private/dispatch.h"

// libmpack's status codes are anonymous enums, which bindgen cannot reach by
// name; this named copy is checked by the C compiler.
typedef enum {
  NVIM_MPACK_OK = MPACK_OK,
  NVIM_MPACK_EOF = MPACK_EOF,
  NVIM_MPACK_ERROR = MPACK_ERROR,
  NVIM_MPACK_EXCEPTION = MPACK_EXCEPTION,
  NVIM_MPACK_NOMEM = MPACK_NOMEM,
} nvim_mpack_status;
#include "nvim/charset.h"
#include "netdb.h"
#include "netinet/in.h"

// libuv's pipe flags are an anonymous enum; named copy for bindgen.
typedef enum {
  NVIM_UV_PIPE_NO_TRUNCATE = UV_PIPE_NO_TRUNCATE,
} nvim_uv_pipe_flags;
#include "nvim/channel.h"
#include "nvim/eval/vars.h"
#include "nvim/autocmd.h"
#include "nvim/ex_cmds2.h"
#include "nvim/memline.h"
#include "nvim/buffer_defs.h"
#include <pthread.h>

// Field offsets in structs that stay opaque to Rust (buf_T pulls in types
// whose flexible array members bindgen's output cannot compile).
typedef enum {
  NVIM_BUF_B_FNAME_OFFSET = offsetof(buf_T, b_fname),
  NVIM_BUF_B_HELP_OFFSET = offsetof(buf_T, b_help),
  NVIM_BUF_B_P_CHANNEL_OFFSET = offsetof(buf_T, b_p_channel),
  NVIM_BUF_B_P_BIN_OFFSET = offsetof(buf_T, b_p_bin),
  NVIM_BUF_B_OP_START_LNUM_OFFSET = offsetof(buf_T, b_op_start.lnum),
  NVIM_BUF_B_OP_END_LNUM_OFFSET = offsetof(buf_T, b_op_end.lnum),
  NVIM_BUF_B_NO_EOL_LNUM_OFFSET = offsetof(buf_T, b_no_eol_lnum),
  NVIM_BUF_B_ML_LINE_COUNT_OFFSET = offsetof(buf_T, b_ml.ml_line_count),
} nvim_field_offsets;

typedef enum {
  NVIM_EXARG_ARG_OFFSET = offsetof(exarg_T, arg),
} nvim_exarg_offsets;
#include "nvim/option.h"
#include "nvim/buffer.h"
#include "nvim/profile.h"
#include "nvim/os/shell.h"
#include "nvim/ex_cmds_defs.h"
#include <locale.h>
#include "nvim/event/libuv_proc.h"
#include "nvim/event/proc.h"
#include "nvim/eval/typval.h"
#include "nvim/os/pty_proc.h"
#include "nvim/os/fs.h"
#include <pty.h>
#include <termios.h>
#include <fcntl.h>
#include <poll.h>
#include <sys/wait.h>
#include <sys/ioctl.h>
#include <errno.h>
#include "nvim/os/proc.h"
#include "nvim/main.h"
#include "nvim/ui_client.h"
#include "nvim/log.h"
#include <execinfo.h>
#include "nvim/input.h"
#include "nvim/insexpand.h"
#include "nvim/keycodes.h"
#include "nvim/lua/executor.h"
#include "nvim/msgpack_rpc/channel.h"
#include "nvim/option_vars.h"
#include "nvim/state.h"
#include "nvim/os/input.h"
#include "nvim/os/fs.h"
#include "nvim/path.h"
#include "nvim/errors.h"
#include "nvim/message.h"
#include <sys/xattr.h>
#include <sys/uio.h>
#include <unistd.h>
#include "nvim/eval.h"
#include "nvim/eval/fs.h"
#include "nvim/mbyte.h"
#include "nvim/cmdexpand_defs.h"
#include <sys/utsname.h>
// The process environment block (unistd.h declares it only with _GNU_SOURCE).
extern char **environ;
// expand_T stays opaque to Rust (it holds a regmatch_T); offset of xp_buf.
typedef enum {
  NVIM_EXPAND_XP_BUF_OFFSET = offsetof(expand_T, xp_buf),
} nvim_expand_offsets;
#include "nvim/msgpack_rpc/channel.h"
#include "nvim/msgpack_rpc/unpacker.h"
#include "nvim/api/private/dispatch.h"
#include "nvim/api/ui.h"
#include "nvim/ui.h"
#include "nvim/ui_client.h"
#include "nvim/main.h"
#include "nvim/event/wstream.h"
#include "nvim/terminal.h"
#include "nvim/eval/encode.h"
#include "nvim/api/private/converter.h"
#include "nvim/lua/executor.h"
#include "nvim/os/shell.h"
#include "nvim/msgpack_rpc/server.h"
#include "nvim/event/socket.h"
#include "nvim/eval/vars.h"
#include <stdio.h>
// list_T stays opaque to Rust; offsets of the fields the typval.h inlines use
// (tv_list_ref, tv_list_len, tv_list_locked, TV_LIST_ITER).
typedef enum {
  NVIM_LIST_LV_REFCOUNT_OFFSET = offsetof(list_T, lv_refcount),
  NVIM_LIST_LV_FIRST_OFFSET = offsetof(list_T, lv_first),
  NVIM_LIST_LV_LEN_OFFSET = offsetof(list_T, lv_len),
  NVIM_LIST_LV_LOCK_OFFSET = offsetof(list_T, lv_lock),
} nvim_list_offsets;
#include "nvim/ex_cmds.h"
#include "nvim/fileio.h"
#include "nvim/tag.h"
#include "nvim/path.h"
#include "nvim/charset.h"
#include "nvim/strings.h"
#include "nvim/message.h"
#include "nvim/mbyte.h"
#include "nvim/ui.h"
#include "nvim/highlight_defs.h"
#include "nvim/option_vars.h"
#include "nvim/eval_defs.h"
#include "nvim/errors.h"
#include "nvim/globals.h"
// win_T stays opaque to Rust; offset of the cursor line (os/shell write_output).
typedef enum {
  NVIM_WIN_W_CURSOR_LNUM_OFFSET = offsetof(win_T, w_cursor.lnum),
} nvim_win_offsets;
#include "nvim/runtime.h"
#include "nvim/eval/userfunc.h"
#include "nvim/debugger.h"
#include "nvim/hashtab.h"
#include "nvim/keycodes.h"
// profile: ufunc_T, funccall_T and expand_T stay opaque to Rust (ufunc_T ends
// in a flexible array, funccall_T embeds dicts and lists); offsets of the
// fields profile.c uses.
typedef enum {
  NVIM_UF_LINES_OFFSET = offsetof(ufunc_T, uf_lines),
  NVIM_UF_PROFILING_OFFSET = offsetof(ufunc_T, uf_profiling),
  NVIM_UF_PROF_INITIALIZED_OFFSET = offsetof(ufunc_T, uf_prof_initialized),
  NVIM_UF_TM_COUNT_OFFSET = offsetof(ufunc_T, uf_tm_count),
  NVIM_UF_TM_TOTAL_OFFSET = offsetof(ufunc_T, uf_tm_total),
  NVIM_UF_TM_SELF_OFFSET = offsetof(ufunc_T, uf_tm_self),
  NVIM_UF_TM_CHILDREN_OFFSET = offsetof(ufunc_T, uf_tm_children),
  NVIM_UF_TML_COUNT_OFFSET = offsetof(ufunc_T, uf_tml_count),
  NVIM_UF_TML_TOTAL_OFFSET = offsetof(ufunc_T, uf_tml_total),
  NVIM_UF_TML_SELF_OFFSET = offsetof(ufunc_T, uf_tml_self),
  NVIM_UF_TML_START_OFFSET = offsetof(ufunc_T, uf_tml_start),
  NVIM_UF_TML_CHILDREN_OFFSET = offsetof(ufunc_T, uf_tml_children),
  NVIM_UF_TML_WAIT_OFFSET = offsetof(ufunc_T, uf_tml_wait),
  NVIM_UF_TML_IDX_OFFSET = offsetof(ufunc_T, uf_tml_idx),
  NVIM_UF_TML_EXECED_OFFSET = offsetof(ufunc_T, uf_tml_execed),
  NVIM_UF_SCRIPT_CTX_OFFSET = offsetof(ufunc_T, uf_script_ctx),
  NVIM_UF_NAME_OFFSET = offsetof(ufunc_T, uf_name),
  NVIM_FC_FUNC_OFFSET = offsetof(funccall_T, fc_func),
  NVIM_FC_PROF_CHILD_OFFSET = offsetof(funccall_T, fc_prof_child),
  NVIM_XP_PATTERN_OFFSET = offsetof(expand_T, xp_pattern),
  NVIM_XP_CONTEXT_OFFSET = offsetof(expand_T, xp_context),
} nvim_profile_offsets;
// The xp_context values are an anonymous enum; named copy for bindgen.
typedef enum {
  NVIM_EXPAND_NOTHING = EXPAND_NOTHING,
  NVIM_EXPAND_FILES = EXPAND_FILES,
  NVIM_EXPAND_USER_FUNC = EXPAND_USER_FUNC,
  NVIM_EXPAND_PROFILE = EXPAND_PROFILE,
} nvim_expand_context;
#include "nvim/fuzzy.h"
// fuzzy.h's constants are anonymous enums; named copy for bindgen.
typedef enum {
  NVIM_FUZZY_MATCH_MAX_LEN = FUZZY_MATCH_MAX_LEN,
  NVIM_FUZZY_SCORE_NONE = FUZZY_SCORE_NONE,
} nvim_fuzzy_consts;
// dict_T and dictitem_T stay opaque to Rust (fuzzy: the dict refcount, an item's value).
typedef enum {
  NVIM_DICT_DV_REFCOUNT_OFFSET = offsetof(dict_T, dv_refcount),
  NVIM_DICTITEM_DI_TV_OFFSET = offsetof(dictitem_T, di_tv),
} nvim_dict_offsets;
#include "nvim/cmdhist.h"
#include "nvim/ex_getln.h"
#include "nvim/regexp.h"
#include "nvim/types_defs.h"
// cmdhist: constants from anonymous enums, named for bindgen.
typedef enum {
  NVIM_HIST_COUNT = HIST_COUNT,
  NVIM_CMOD_KEEPPATTERNS = CMOD_KEEPPATTERNS,
  NVIM_NUMBUFLEN = NUMBUFLEN,
} nvim_cmdhist_consts;
#include "nvim/mapping.h"
#include "nvim/normal.h"
#include "nvim/ex_docmd.h"
#include "nvim/drawscreen.h"
#include "nvim/state_defs.h"
#include "nvim/mbyte_defs.h"
// digraph: constants from anonymous enums and #defines, named for bindgen.
typedef enum {
  NVIM_MAPTYPE_MAP = MAPTYPE_MAP,
  NVIM_MAPTYPE_UNMAP = MAPTYPE_UNMAP,
  NVIM_MODE_LANGMAP = MODE_LANGMAP,
  NVIM_MB_MAXCHAR = MB_MAXCHAR,
  NVIM_KEYMAP_INIT = KEYMAP_INIT,
  NVIM_KEYMAP_LOADED = KEYMAP_LOADED,
  NVIM_B_IMODE_LMAP = B_IMODE_LMAP,
} nvim_digraph_consts;
// digraph: fields of buf_T, win_T and exarg_T, which stay opaque to Rust.
typedef enum {
  NVIM_BUF_B_KMAP_STATE_OFFSET = offsetof(buf_T, b_kmap_state),
  NVIM_BUF_B_KMAP_GA_OFFSET = offsetof(buf_T, b_kmap_ga),
  NVIM_BUF_B_P_KEYMAP_OFFSET = offsetof(buf_T, b_p_keymap),
  NVIM_BUF_B_P_IMINSERT_OFFSET = offsetof(buf_T, b_p_iminsert),
  NVIM_WIN_W_BUFFER_OFFSET = offsetof(win_T, w_buffer),
  NVIM_EXARG_EA_GETLINE_OFFSET = offsetof(exarg_T, ea_getline),
  NVIM_EXARG_COOKIE_OFFSET = offsetof(exarg_T, cookie),
  NVIM_EXARG_SKIP_OFFSET = offsetof(exarg_T, skip),
} nvim_digraph_offsets;
#include "nvim/keycodes.h"
#include "nvim/mouse.h"
#include "nvim/mbyte.h"
#include "nvim/charset.h"
// keycodes: constants from anonymous enums, named for bindgen.
typedef enum {
  NVIM_FSK_KEYCODE = FSK_KEYCODE,
  NVIM_FSK_KEEP_X_KEY = FSK_KEEP_X_KEY,
  NVIM_FSK_IN_STRING = FSK_IN_STRING,
  NVIM_FSK_SIMPLIFY = FSK_SIMPLIFY,
  NVIM_REPTERM_FROM_PART = REPTERM_FROM_PART,
  NVIM_REPTERM_DO_LT = REPTERM_DO_LT,
  NVIM_REPTERM_NO_SPECIAL = REPTERM_NO_SPECIAL,
  NVIM_REPTERM_NO_SIMPLIFY = REPTERM_NO_SIMPLIFY,
  NVIM_MB_MAXBYTES = MB_MAXBYTES,
  NVIM_MOUSE_LEFT = MOUSE_LEFT,
  NVIM_MOUSE_MIDDLE = MOUSE_MIDDLE,
  NVIM_MOUSE_RIGHT = MOUSE_RIGHT,
  NVIM_MOUSE_RELEASE = MOUSE_RELEASE,
  NVIM_MOUSE_X1 = MOUSE_X1,
  NVIM_MOUSE_X2 = MOUSE_X2,
  NVIM_CPO_BSLASH = kCpoBslash,
  NVIM_STR2NR_ALL = STR2NR_ALL,
} nvim_keycodes_consts;
#include "nvim/map_defs.h"
#include "nvim/cursor.h"
#include "nvim/option.h"
// charset: fields of buf_T, which stays opaque to Rust.
typedef enum {
  NVIM_BUF_B_CHARTAB_OFFSET = offsetof(buf_T, b_chartab),
  NVIM_BUF_B_P_ISK_OFFSET = offsetof(buf_T, b_p_isk),
  NVIM_BUF_B_P_LISP_OFFSET = offsetof(buf_T, b_p_lisp),
} nvim_charset_offsets;
#include "nvim/cmdexpand.h"
#include "nvim/path.h"
// path: constants from anonymous enums, named for bindgen.
typedef enum {
  NVIM_EW_DIR = EW_DIR,
  NVIM_EW_FILE = EW_FILE,
  NVIM_EW_NOTFOUND = EW_NOTFOUND,
  NVIM_EW_ADDSLASH = EW_ADDSLASH,
  NVIM_EW_KEEPALL = EW_KEEPALL,
  NVIM_EW_SILENT = EW_SILENT,
  NVIM_EW_EXEC = EW_EXEC,
  NVIM_EW_PATH = EW_PATH,
  NVIM_EW_ICASE = EW_ICASE,
  NVIM_EW_NOERROR = EW_NOERROR,
  NVIM_EW_NOTWILD = EW_NOTWILD,
  NVIM_EW_KEEPDOLLAR = EW_KEEPDOLLAR,
  NVIM_EW_ALLLINKS = EW_ALLLINKS,
  NVIM_EW_SHELLCMD = EW_SHELLCMD,
  NVIM_EW_DODOT = EW_DODOT,
  NVIM_EW_EMPTYOK = EW_EMPTYOK,
  NVIM_EW_NOTENV = EW_NOTENV,
  NVIM_EW_CDPATH = EW_CDPATH,
  NVIM_EW_NOBREAK = EW_NOBREAK,
  NVIM_WILD_ICASE = WILD_ICASE,
  NVIM_WILD_ADD_SLASH = WILD_ADD_SLASH,
} nvim_path_consts;
// path: fields of buf_T, which stays opaque to Rust.
typedef enum {
  NVIM_BUF_B_FFNAME_OFFSET = offsetof(buf_T, b_ffname),
  NVIM_BUF_B_P_PATH_OFFSET = offsetof(buf_T, b_p_path),
} nvim_path_offsets;
#include <ctype.h>
#include <iconv.h>
#include <langinfo.h>
#include <wctype.h>
#include "nvim/arabic.h"
#include "nvim/cursor.h"
#include "nvim/drawscreen.h"
#include "nvim/input.h"
#include "nvim/mark.h"
#include "nvim/mbyte.h"
#include "nvim/memline.h"
#include "nvim/move.h"
#include "nvim/optionstr.h"
// mbyte: constants from anonymous enums and #defines, named for bindgen.
typedef enum {
  NVIM_ENC_8BIT = ENC_8BIT,
  NVIM_ENC_DBCS = ENC_DBCS,
  NVIM_ENC_UNICODE = ENC_UNICODE,
  NVIM_ENC_ENDIAN_B = ENC_ENDIAN_B,
  NVIM_ENC_ENDIAN_L = ENC_ENDIAN_L,
  NVIM_ENC_2BYTE = ENC_2BYTE,
  NVIM_ENC_4BYTE = ENC_4BYTE,
  NVIM_ENC_2WORD = ENC_2WORD,
  NVIM_ENC_LATIN1 = ENC_LATIN1,
  NVIM_ENC_LATIN9 = ENC_LATIN9,
  NVIM_ENC_MACROMAN = ENC_MACROMAN,
  NVIM_MBYTE_KE_FILLER = KE_FILLER,
  NVIM_MBYTE_MB_MAXCHAR = MB_MAXCHAR,
  NVIM_MBYTE_MAX_SCHAR_SIZE = MAX_SCHAR_SIZE,
  NVIM_MBYTE_MAXCOL = MAXCOL,
  NVIM_MBYTE_NUMBUFLEN = NUMBUFLEN,
  NVIM_MBYTE_UPD_NOT_VALID = UPD_NOT_VALID,
  NVIM_MBYTE_CMP_INTERNAL = kOptCmpFlagInternal,
  NVIM_MBYTE_CMP_KEEPASCII = kOptCmpFlagKeepascii,
  NVIM_MBYTE_CODESET = CODESET,
} nvim_mbyte_consts;
// mbyte: fields of buf_T and win_T, which stay opaque to Rust.
typedef enum {
  NVIM_BUF_B_P_BOMB_OFFSET = offsetof(buf_T, b_p_bomb),
  NVIM_BUF_B_P_FENC_OFFSET = offsetof(buf_T, b_p_fenc),
  NVIM_MBYTE_BUF_B_CHARTAB_OFFSET = offsetof(buf_T, b_chartab),
  NVIM_WIN_W_CURSOR_OFFSET = offsetof(win_T, w_cursor),
  NVIM_WIN_W_SET_CURSWANT_OFFSET = offsetof(win_T, w_set_curswant),
  // utf8proc_property_t stays opaque (bindgen's bitfield helpers do not pass
  // clippy); nvim-sys/src/mbyte.rs reads its bitfields from the blob.
  NVIM_UTF8PROC_PROP_SIZE = sizeof(utf8proc_property_t),
  NVIM_UTF8PROC_PROP_TITLECASE_OFFSET = offsetof(utf8proc_property_t, titlecase_seqindex),
} nvim_mbyte_offsets;
#include "nvim/plines.h"
#include "nvim/memfile.h"
#include "nvim/api/private/helpers.h"
#include "nvim/autocmd.h"
#include "nvim/dialog.h"
#include "nvim/eval/typval.h"
#include "nvim/ex_eval.h"
#include "nvim/ex_getln.h"
#include "nvim/fileio.h"
#include "nvim/grid.h"
#include "nvim/highlight.h"
#include "nvim/highlight_group.h"
#include "nvim/indent.h"
#include "nvim/input.h"
#include "nvim/mouse.h"
#include "nvim/register.h"
#include "nvim/runtime.h"
#include "nvim/state.h"
#include "nvim/ui.h"
#include "nvim/ui_compositor.h"
#include "options_keysets.generated.h"
// message: constants from #defines and anonymous enums, named for bindgen.
typedef enum {
  NVIM_MSG_MB_MAXCHAR = MB_MAXCHAR,
  NVIM_MSG_MB_MAXBYTES = MB_MAXBYTES,
  NVIM_MSG_MAX_SCHAR_SIZE = MAX_SCHAR_SIZE,
  NVIM_MSG_MSG_BUF_LEN = MSG_BUF_LEN,
  NVIM_MSG_MODE_CMDLINE = MODE_CMDLINE,
  NVIM_MSG_MODE_HITRETURN = MODE_HITRETURN,
  NVIM_MSG_MODE_ASKMORE = MODE_ASKMORE,
  NVIM_MSG_MODE_SETWSIZE = MODE_SETWSIZE,
  NVIM_MSG_MODE_EXTERNCMD = MODE_EXTERNCMD,
  NVIM_MSG_UPD_VALID = UPD_VALID,
  NVIM_MSG_UPD_NOT_VALID = UPD_NOT_VALID,
  NVIM_MSG_FLUSH_MINIMAL = FLUSH_MINIMAL,
  NVIM_MSG_MOUSE_SETPOS = MOUSE_SETPOS,
  NVIM_MSG_AUGROUP_ALL = AUGROUP_ALL,
  NVIM_MSG_ZINDEX_MESSAGES = kZIndexMessages,
  NVIM_MSG_K_IGNORE = K_IGNORE,
  NVIM_MSG_K_EVENT = K_EVENT,
  NVIM_MSG_K_BS = K_BS,
  NVIM_MSG_K_UP = K_UP,
  NVIM_MSG_K_DOWN = K_DOWN,
  NVIM_MSG_K_PAGEUP = K_PAGEUP,
  NVIM_MSG_K_PAGEDOWN = K_PAGEDOWN,
  NVIM_MSG_K_LEFTMOUSE = K_LEFTMOUSE,
  NVIM_MSG_K_LEFTDRAG = K_LEFTDRAG,
  NVIM_MSG_K_LEFTRELEASE = K_LEFTRELEASE,
  NVIM_MSG_K_MIDDLEMOUSE = K_MIDDLEMOUSE,
  NVIM_MSG_K_MIDDLEDRAG = K_MIDDLEDRAG,
  NVIM_MSG_K_MIDDLERELEASE = K_MIDDLERELEASE,
  NVIM_MSG_K_RIGHTMOUSE = K_RIGHTMOUSE,
  NVIM_MSG_K_RIGHTDRAG = K_RIGHTDRAG,
  NVIM_MSG_K_RIGHTRELEASE = K_RIGHTRELEASE,
  NVIM_MSG_K_X1MOUSE = K_X1MOUSE,
  NVIM_MSG_K_X2MOUSE = K_X2MOUSE,
  NVIM_MSG_K_MOUSELEFT = K_MOUSELEFT,
  NVIM_MSG_K_MOUSERIGHT = K_MOUSERIGHT,
  NVIM_MSG_K_MOUSEDOWN = K_MOUSEDOWN,
  NVIM_MSG_K_MOUSEUP = K_MOUSEUP,
  NVIM_MSG_K_MOUSEMOVE = K_MOUSEMOVE,
  NVIM_MSG_MOD_MASK_SHIFT = MOD_MASK_SHIFT,
  NVIM_MSG_KS_MODIFIER = KS_MODIFIER,
  NVIM_MSG_K_SPECIAL = K_SPECIAL,
  NVIM_MSG_KS_SPECIAL = KS_SPECIAL,
  NVIM_MSG_KS_ZERO = KS_ZERO,
  NVIM_MSG_K_ZERO = K_ZERO,
  NVIM_MSG_KEYSET_MOPT_WAIT = KEYSET_OPTIDX_mopt__wait,
  NVIM_MSG_KEYSET_MOPT_HISTORY = KEYSET_OPTIDX_mopt__history,
  NVIM_MSG_BO_FLAG_SHELL = kOptBoFlagShell,
  NVIM_MSG_BO_FLAG_MESS = kOptBoFlagMess,
  NVIM_MSG_RDB_FLAG_NOTHROTTLE = kOptRdbFlagNothrottle,
  NVIM_MSG_SHM_TRUNC = kShmTrunc,
  NVIM_MSG_SHM_TRUNCALL = kShmTruncall,
  NVIM_MSG_OPT_MESSAGESOPT = kOptMessagesopt,
} nvim_message_consts;
// message: fields of win_T, buf_T and exarg_T, which stay opaque to Rust.
typedef enum {
  NVIM_MSG_WIN_W_P_LCS_CHARS_OFFSET = offsetof(win_T, w_p_lcs_chars),
  NVIM_MSG_WIN_W_P_FCS_CHARS_OFFSET = offsetof(win_T, w_p_fcs_chars),
  NVIM_MSG_WIN_W_P_LIST_OFFSET = offsetof(win_T, w_p_list),
  NVIM_MSG_BUF_B_P_TS_OFFSET = offsetof(buf_T, b_p_ts),
  NVIM_MSG_BUF_B_P_VTS_ARRAY_OFFSET = offsetof(buf_T, b_p_vts_array),
  NVIM_MSG_EXARG_ARG_OFFSET = offsetof(exarg_T, arg),
  NVIM_MSG_EXARG_ADDR_COUNT_OFFSET = offsetof(exarg_T, addr_count),
  NVIM_MSG_EXARG_LINE2_OFFSET = offsetof(exarg_T, line2),
  NVIM_MSG_EXARG_SKIP_OFFSET = offsetof(exarg_T, skip),
} nvim_message_offsets;
