//! Rust port of `src/nvim/message.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/message.rs.h (cbindgen).
//!
//! Messages on the command line and the message grid: `msg()`/`emsg()` and
//! the `msg_puts*` family, truncation (`msg_strtrunc`, `trunc_string`,
//! `msg_may_trunc`), the message history (`:messages`, 'messagesopt'),
//! scroll-back text for the more-prompt and `g<`, the hit-enter and more
//! prompts, redirection (`:redir`, 'verbosefile', `execute()`), the
//! ext_messages chunks sent to UIs (`msg_show`, `msg_showmode`,
//! `msg_history_show`), progress messages and the `Progress` event, and
//! `str2special()` for showing key codes.
//!
//! What stays in C:
//! - The eight C-variadic functions (`smsg`, `smsg_keep`, `semsg`,
//!   `semsg_multiline`, `siemsg`, `msg_schedule_semsg`,
//!   `msg_schedule_semsg_multiline`, `swmsg`), `semsgv` and their static
//!   buffers are in src/nvim/message_shim.c (plan wave 3, Q1). They format
//!   exactly as before and call the functions here. The shim needs
//!   `emsg_not_now()`, so that static is exported (the only new symbol).
//! - The globals of message.h and globals.h (`msg_grid`, `msg_row`,
//!   `keep_msg`, ...) are still defined by C (main.c). Rust reads and writes
//!   them by value through bindgen, and never holds a reference to a global,
//!   a `msg_grid` field or a history entry across a call that can re-enter
//!   the editor (`msg_puts*`, `ui_flush`, `safe_vgetc`, `os_breakcheck`,
//!   autocommands, callbacks): every access re-reads it (plan Q12).
//! - The generated `ui_call_*` functions and the 'messagesopt' keyset
//!   (`OptKeyDict_mopt`) are reached through bindgen; `HAS_KEY` is
//!   `nvim_sys::keyset::has_key` (plan Q5).
//!
//! The file statics are `static mut` at a fixed address, main thread only
//! (plan Q8); `str2special()` still returns its static buffer, and
//! `msg_hist_last` stays an exported data symbol (abi-data.txt). C
//! `assert()`s are `assert!` (plan Q6). `trunc_string` is the fixed C of #28
//! (foundry/DIVERGENCE.md). `win_T`, `buf_T` and `exarg_T` stay opaque; the
//! fields used here are reached through their C offsets (nvim-sys
//! wrapper.h).

use core::ffi::{CStr, c_char, c_int, c_long, c_ulong, c_void};
use core::mem::offset_of;
use core::ptr::{null, null_mut};
use nvim_sys::nvim_message_consts as mc;
use nvim_sys::nvim_message_offsets as mo;
use nvim_sys::{
    self as sys, Array, CallbackType, Dict, GridView, HlMessage, HlMessageChunk, Integer,
    KeyValuePair, MessageData, MessageHistoryEntry, Object, ObjectType, ScreenGrid,
    String as NvimString, TriState, UIExtension, VarLockStatus, VarType, VimVarIndex, exarg_T,
    garray_T, hlf_T, keychord, lcs_chars_T, linenr_T, optset_T, sattr_T, schar_T, typval_T,
};

/// `TriState` as the C enum type (cbindgen renames it back).
type TriStateT = TriState::Type;

// ---------------------------------------------------------------------------
// Access to C globals (plan Q12: by value, re-read after every call).

/// Reads a static by value. Only the `g!`, `l!` and `mg!` macros call it,
/// always with the address of a static (C-owned or this module's).
#[inline(always)]
fn read_static<T: Copy>(p: *const T) -> T {
    // SAFETY: `p` is the address of a static (see above), so it is valid and
    // aligned; statics are used on the main thread only and no reference to
    // them is kept (plans Q8, Q12).
    unsafe { p.read() }
}

/// Reads a C-owned global by value.
macro_rules! g {
    ($name:ident) => {{
        let v = read_static((&raw mut ::nvim_sys::$name).cast_const());
        v
    }};
}

/// Writes a C-owned global.
macro_rules! set {
    ($name:ident, $v:expr) => {{
        let v = $v;
        // SAFETY: a C-owned global, written on the main thread; no reference
        // to it is kept (plan Q12).
        unsafe { (&raw mut ::nvim_sys::$name).write(v) }
    }};
}

/// Reads one of this module's statics by value.
macro_rules! l {
    ($name:ident) => {{
        let v = read_static((&raw mut $name).cast_const());
        v
    }};
}

/// Writes one of this module's statics.
macro_rules! lset {
    ($name:ident, $v:expr) => {{
        let v = $v;
        // SAFETY: a module static at a fixed address, used on the main thread
        // only (plan Q8).
        unsafe { (&raw mut $name).write(v) }
    }};
}

/// Reads a field of the C global `msg_grid` (from a copy of the struct).
macro_rules! mg {
    ($field:ident) => {{
        let v = read_static((&raw mut ::nvim_sys::msg_grid).cast_const()).$field;
        v
    }};
}

/// Writes a field of the C global `msg_grid`.
macro_rules! mgset {
    ($field:ident, $v:expr) => {{
        let v = $v;
        // SAFETY: `msg_grid` is a C-owned global struct; one field is written
        // on the main thread (plan Q12).
        unsafe { (*(&raw mut ::nvim_sys::msg_grid)).$field = v }
    }};
}

/// The address of a C `const char e_xxx[]` message.
macro_rules! cmsg {
    ($e:ident) => {
        (&raw const ::nvim_sys::$e).cast::<c_char>()
    };
}

const NUL: c_char = 0;
const TAB: c_int = 9;
const BELL: c_int = 7;
const NL: c_int = 10;
const CAR: c_int = 13;
const BS: c_int = 8;
const ESC: c_int = 27;
const CTRL_B: c_int = 2;
const CTRL_C: c_int = 3;
const CTRL_F: c_int = 6;

const MB_MAXCHAR: usize = mc::NVIM_MSG_MB_MAXCHAR as usize;
const MB_MAXBYTES: usize = mc::NVIM_MSG_MB_MAXBYTES as usize;
const MAX_SCHAR_SIZE: usize = mc::NVIM_MSG_MAX_SCHAR_SIZE as usize;
const MSG_BUF_LEN: usize = mc::NVIM_MSG_MSG_BUF_LEN as usize;
const MODE_CMDLINE: c_int = mc::NVIM_MSG_MODE_CMDLINE;
const MODE_HITRETURN: c_int = mc::NVIM_MSG_MODE_HITRETURN;
const MODE_ASKMORE: c_int = mc::NVIM_MSG_MODE_ASKMORE;
const MODE_SETWSIZE: c_int = mc::NVIM_MSG_MODE_SETWSIZE;
const MODE_EXTERNCMD: c_int = mc::NVIM_MSG_MODE_EXTERNCMD;
const UPD_VALID: c_int = mc::NVIM_MSG_UPD_VALID;
const UPD_NOT_VALID: c_int = mc::NVIM_MSG_UPD_NOT_VALID;
const K_SPECIAL: c_int = mc::NVIM_MSG_K_SPECIAL;
const KS_MODIFIER: c_int = mc::NVIM_MSG_KS_MODIFIER;
const KS_SPECIAL: c_int = mc::NVIM_MSG_KS_SPECIAL;
const KS_ZERO: c_int = mc::NVIM_MSG_KS_ZERO;
const K_ZERO: c_int = mc::NVIM_MSG_K_ZERO;
const MOD_MASK_SHIFT: c_int = mc::NVIM_MSG_MOD_MASK_SHIFT;
const K_IGNORE: c_int = mc::NVIM_MSG_K_IGNORE;
const K_EVENT: c_int = mc::NVIM_MSG_K_EVENT;
const K_BS: c_int = mc::NVIM_MSG_K_BS;
const K_UP: c_int = mc::NVIM_MSG_K_UP;
const K_DOWN: c_int = mc::NVIM_MSG_K_DOWN;
const K_PAGEUP: c_int = mc::NVIM_MSG_K_PAGEUP;
const K_PAGEDOWN: c_int = mc::NVIM_MSG_K_PAGEDOWN;
const K_LEFTMOUSE: c_int = mc::NVIM_MSG_K_LEFTMOUSE;
const K_LEFTDRAG: c_int = mc::NVIM_MSG_K_LEFTDRAG;
const K_LEFTRELEASE: c_int = mc::NVIM_MSG_K_LEFTRELEASE;
const K_MIDDLEMOUSE: c_int = mc::NVIM_MSG_K_MIDDLEMOUSE;
const K_MIDDLEDRAG: c_int = mc::NVIM_MSG_K_MIDDLEDRAG;
const K_MIDDLERELEASE: c_int = mc::NVIM_MSG_K_MIDDLERELEASE;
const K_RIGHTMOUSE: c_int = mc::NVIM_MSG_K_RIGHTMOUSE;
const K_RIGHTDRAG: c_int = mc::NVIM_MSG_K_RIGHTDRAG;
const K_RIGHTRELEASE: c_int = mc::NVIM_MSG_K_RIGHTRELEASE;
const K_X1MOUSE: c_int = mc::NVIM_MSG_K_X1MOUSE;
const K_X2MOUSE: c_int = mc::NVIM_MSG_K_X2MOUSE;
const K_MOUSELEFT: c_int = mc::NVIM_MSG_K_MOUSELEFT;
const K_MOUSERIGHT: c_int = mc::NVIM_MSG_K_MOUSERIGHT;
const K_MOUSEDOWN: c_int = mc::NVIM_MSG_K_MOUSEDOWN;
const K_MOUSEUP: c_int = mc::NVIM_MSG_K_MOUSEUP;
const K_MOUSEMOVE: c_int = mc::NVIM_MSG_K_MOUSEMOVE;
const BO_FLAG_SHELL: u32 = mc::NVIM_MSG_BO_FLAG_SHELL as u32;
const BO_FLAG_MESS: u32 = mc::NVIM_MSG_BO_FLAG_MESS as u32;
const RDB_FLAG_NOTHROTTLE: u32 = mc::NVIM_MSG_RDB_FLAG_NOTHROTTLE as u32;
const SHM_TRUNC: c_int = mc::NVIM_MSG_SHM_TRUNC;
const SHM_TRUNCALL: c_int = mc::NVIM_MSG_SHM_TRUNCALL;

const HLF_8: c_int = hlf_T::HLF_8 as c_int;
const HLF_AT: c_int = hlf_T::HLF_AT as c_int;
const HLF_E: c_int = hlf_T::HLF_E as c_int;
const HLF_M: c_int = hlf_T::HLF_M as c_int;
const HLF_N: c_int = hlf_T::HLF_N as c_int;
const HLF_R: c_int = hlf_T::HLF_R as c_int;
const HLF_T: c_int = hlf_T::HLF_T as c_int;
const HLF_W: c_int = hlf_T::HLF_W as c_int;
const HLF_0: c_int = hlf_T::HLF_0 as c_int;
const HLF_MSG: c_int = hlf_T::HLF_MSG as c_int;

const K_OBJ_NIL: ObjectType::Type = ObjectType::kObjectTypeNil;
const K_OBJ_BOOLEAN: ObjectType::Type = ObjectType::kObjectTypeBoolean;
const K_OBJ_INTEGER: ObjectType::Type = ObjectType::kObjectTypeInteger;
const K_OBJ_STRING: ObjectType::Type = ObjectType::kObjectTypeString;
const K_OBJ_ARRAY: ObjectType::Type = ObjectType::kObjectTypeArray;
const K_OBJ_DICT: ObjectType::Type = ObjectType::kObjectTypeDict;

// ---------------------------------------------------------------------------
// Small helpers for C macros and inlines.

/// `strlen(s)`
///
/// # Safety
/// `s` is a NUL-terminated string.
unsafe fn strlen(s: *const c_char) -> usize {
    // SAFETY: the caller passes a NUL-terminated string.
    unsafe { CStr::from_ptr(s) }.count_bytes()
}

/// `strnlen(s, maxlen)`
///
/// # Safety
/// `s` has `maxlen` readable bytes or a NUL before them.
unsafe fn strnlen(s: *const c_char, maxlen: usize) -> usize {
    let mut n = 0;
    // SAFETY: reading stops at the NUL or at `maxlen` (caller contract).
    while n < maxlen && unsafe { *s.wrapping_add(n) } != NUL {
        n += 1;
    }
    n
}

/// `strcmp(a, b)`
///
/// # Safety
/// Both are NUL-terminated strings.
unsafe fn strcmp(a: *const c_char, b: *const c_char) -> c_int {
    // SAFETY: both are NUL-terminated strings (caller contract).
    unsafe { sys::strcmp(a, b) }
}

/// The byte at `p`, as `(uint8_t)*p`.
///
/// # Safety
/// `p` is readable.
unsafe fn byte_at(p: *const c_char) -> c_int {
    // SAFETY: the caller passes a readable pointer.
    c_int::from(unsafe { *p.cast::<u8>() })
}

/// `_(s)`: the translation of `s`.
fn tr(s: &CStr) -> *mut c_char {
    // SAFETY: `s` is a NUL-terminated message id; gettext returns static or
    // catalog memory that is never freed.
    unsafe { sys::gettext(s.as_ptr()) }
}

/// `_(e)` for a C `const char e_xxx[]`.
///
/// # Safety
/// `e` is a NUL-terminated message id with static lifetime.
unsafe fn tr_ptr(e: *const c_char) -> *mut c_char {
    // SAFETY: `e` is a static NUL-terminated message (caller contract).
    unsafe { sys::gettext(e) }
}

/// `ui_has(ext)`
fn ui_has(ext: UIExtension::Type) -> bool {
    // SAFETY: a query of the attached UIs, no pointers.
    unsafe { sys::ui_has(ext) }
}

/// `ui_has(kUIMessages)`
fn ui_has_messages() -> bool {
    ui_has(UIExtension::kUIMessages)
}

/// `HL_ATTR(n)`: `hl_attr_active[n]`.
fn hl_attr(n: c_int) -> c_int {
    let table = g!(hl_attr_active);
    // SAFETY: `hl_attr_active` points to a table with an entry for every
    // `hlf_T` value, and `n` is one.
    unsafe { *table.wrapping_add(n as usize) }
}

/// `got_int` (a `volatile` flag set from signal context).
fn got_int() -> bool {
    // SAFETY: a C-owned volatile global, read on the main thread.
    unsafe { (&raw const sys::got_int).read_volatile() }
}

/// `got_int = v`
fn set_got_int(v: bool) {
    // SAFETY: a C-owned volatile global, written on the main thread.
    unsafe { (&raw mut sys::got_int).write_volatile(v) }
}

/// `&msg_grid`
fn msg_grid_ptr() -> *mut ScreenGrid {
    &raw mut sys::msg_grid
}

/// `&msg_grid_adj`
fn msg_grid_adj_ptr() -> *mut GridView {
    &raw mut sys::msg_grid_adj
}

/// `grid_clear(&msg_grid_adj, ...)`
fn grid_clear_adj(start_row: c_int, end_row: c_int, start_col: c_int, end_col: c_int, attr: c_int) {
    // SAFETY: `msg_grid_adj` is the C-owned message grid view.
    unsafe {
        sys::grid_clear(
            msg_grid_adj_ptr(),
            start_row,
            end_row,
            start_col,
            end_col,
            attr,
        )
    }
}

/// `grid_line_puts(col, text, textlen, attr)`
///
/// # Safety
/// `text` has `textlen` readable bytes, or is NUL-terminated if it is -1.
unsafe fn grid_line_puts(col: c_int, text: *const c_char, textlen: c_int, attr: c_int) -> c_int {
    // SAFETY: caller contract on `text`; a line was started with
    // grid_line_start().
    unsafe { sys::grid_line_puts(col, text, textlen, attr) }
}

/// `xfree(p)`
fn xfree<T>(p: *mut T) {
    // SAFETY: `p` is NULL or was allocated by Neovim's allocator and is not
    // used again by the caller.
    unsafe { sys::xfree(p.cast::<c_void>()) }
}

/// `xmalloc(size)`
fn xmalloc(size: usize) -> *mut c_char {
    // SAFETY: plain allocation; xmalloc never returns NULL.
    unsafe { sys::xmalloc(size) }.cast::<c_char>()
}

/// `xstrdup(s)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn xstrdup(s: *const c_char) -> *mut c_char {
    // SAFETY: `s` is NUL-terminated (caller contract).
    unsafe { sys::xstrdup(s) }
}

/// `INTEGER_OBJ(i)`
fn integer_obj(i: Integer) -> Object {
    Object {
        type_: K_OBJ_INTEGER,
        data: sys::object__bindgen_ty_1 { integer: i },
    }
}

/// `BOOLEAN_OBJ(b)`
fn boolean_obj(b: bool) -> Object {
    Object {
        type_: K_OBJ_BOOLEAN,
        data: sys::object__bindgen_ty_1 { boolean: b },
    }
}

/// `STRING_OBJ(s)`
fn string_obj(s: NvimString) -> Object {
    Object {
        type_: K_OBJ_STRING,
        data: sys::object__bindgen_ty_1 { string: s },
    }
}

/// `ARRAY_OBJ(a)`
fn array_obj(a: Array) -> Object {
    Object {
        type_: K_OBJ_ARRAY,
        data: sys::object__bindgen_ty_1 { array: a },
    }
}

/// `DICT_OBJ(d)`
fn dict_obj(d: Dict) -> Object {
    Object {
        type_: K_OBJ_DICT,
        data: sys::object__bindgen_ty_1 { dict: d },
    }
}

/// `NIL`
fn nil_obj() -> Object {
    Object {
        type_: K_OBJ_NIL,
        data: sys::object__bindgen_ty_1 { integer: 0 },
    }
}

/// `(String)STRING_INIT`
const fn string_init() -> NvimString {
    NvimString {
        data: null_mut(),
        size: 0,
    }
}

/// `cstr_as_string(s)`: a String that borrows `s` (NULL gives STRING_INIT).
///
/// # Safety
/// `s` is NULL or NUL-terminated.
unsafe fn cstr_as_string(s: *const c_char) -> NvimString {
    // SAFETY: `s` is NULL or NUL-terminated (caller contract).
    unsafe { sys::cstr_as_string(s) }
}

/// `cstr_to_string(s)`: an allocated copy (NULL gives STRING_INIT).
///
/// # Safety
/// `s` is NULL or NUL-terminated.
unsafe fn cstr_to_string(s: *const c_char) -> NvimString {
    // SAFETY: `s` is NULL or NUL-terminated (caller contract).
    unsafe { sys::cstr_to_string(s) }
}

/// `copy_string(s, NULL)`
///
/// # Safety
/// `s.data` has `s.size` readable bytes (or is NULL).
unsafe fn copy_string(s: NvimString) -> NvimString {
    // SAFETY: caller contract; NULL arena means xmalloc.
    unsafe { sys::copy_string(s, null_mut()) }
}

/// The kvec fields every `kvec_t(T)` has.
trait Kvec {
    type Item;
    fn parts(&mut self) -> (&mut usize, &mut usize, &mut *mut Self::Item);
}

macro_rules! kvec_impl {
    ($t:ty, $item:ty) => {
        impl Kvec for $t {
            type Item = $item;
            fn parts(&mut self) -> (&mut usize, &mut usize, &mut *mut $item) {
                (&mut self.size, &mut self.capacity, &mut self.items)
            }
        }
    };
}
kvec_impl!(HlMessage, HlMessageChunk);
kvec_impl!(Array, Object);

/// `kv_push(v, x)`: grows like kvec.h (`capacity << 1`, at least 8).
fn kv_push<V: Kvec>(v: &mut V, x: V::Item) {
    let (size, capacity, items) = v.parts();
    if *size == *capacity {
        *capacity = if *capacity != 0 { *capacity << 1 } else { 8 };
        let bytes = size_of::<V::Item>() * *capacity;
        // SAFETY: `items` is NULL or a kvec buffer from Neovim's allocator;
        // xrealloc keeps the `size` items already there.
        let p = unsafe { sys::xrealloc((*items).cast::<c_void>(), bytes) };
        *items = p.cast::<V::Item>();
    }
    // SAFETY: `size < capacity` now, so the slot is inside the buffer.
    unsafe { (*items).wrapping_add(*size).write(x) };
    *size += 1;
}

/// `kv_destroy(v)`
fn kv_destroy<V: Kvec>(v: &mut V) {
    let (size, capacity, items) = v.parts();
    xfree(*items);
    *size = 0;
    *capacity = 0;
    *items = null_mut();
}

/// `HlMessage` `KV_INITIAL_VALUE`
const fn hl_message_init() -> HlMessage {
    HlMessage {
        size: 0,
        capacity: 0,
        items: null_mut(),
    }
}

/// `ARRAY_DICT_INIT` for an Array.
const fn array_init() -> Array {
    Array {
        size: 0,
        capacity: 0,
        items: null_mut(),
    }
}

/// The top of the execution stack, `((estack_T *)exestack.ga_data)[exestack.ga_len - 1]`.
/// Like C, this does not check that the stack is non-empty.
fn estack_top() -> *mut sys::estack_T {
    let ga = g!(exestack);
    ga.ga_data
        .cast::<sys::estack_T>()
        .wrapping_offset(ga.ga_len as isize - 1)
}

/// `HAVE_SOURCING_INFO`
fn have_sourcing_info() -> bool {
    let ga = g!(exestack);
    !ga.ga_data.is_null() && ga.ga_len > 0
}

/// `SOURCING_NAME`
fn sourcing_name() -> *mut c_char {
    // SAFETY: the execution stack always has its top-level entry while
    // messages are given (as C assumes).
    unsafe { (*estack_top()).es_name }
}

/// `SOURCING_LNUM`
fn sourcing_lnum() -> linenr_T {
    // SAFETY: as for sourcing_name().
    unsafe { (*estack_top()).es_lnum }
}

/// A field of an opaque C struct, by its offset.
fn field<T>(base: *const c_void, off: u32) -> *mut T {
    base.cast::<u8>()
        .cast_mut()
        .wrapping_add(off as usize)
        .cast::<T>()
}

/// `curwin->w_p_lcs_chars` (re-read from `curwin` on every call).
fn cur_lcs() -> *const lcs_chars_T {
    field(g!(curwin).cast(), mo::NVIM_MSG_WIN_W_P_LCS_CHARS_OFFSET)
}

/// Reads one `schar_T` of `curwin->w_p_lcs_chars`.
macro_rules! lcs {
    ($f:ident) => {{
        let p = cur_lcs();
        // SAFETY: `curwin` is a valid window; its listchars are read by value.
        unsafe { (*p).$f }
    }};
}

/// `curwin->w_p_list`
fn cur_w_p_list() -> bool {
    let p: *const c_int = field(g!(curwin).cast(), mo::NVIM_MSG_WIN_W_P_LIST_OFFSET);
    // SAFETY: `curwin` is a valid window; 'list' is an int option.
    unsafe { *p != 0 }
}

/// `curwin->w_p_fcs_chars.msgsep`
fn cur_fcs_msgsep() -> schar_T {
    let p: *const sys::fcs_chars_T =
        field(g!(curwin).cast(), mo::NVIM_MSG_WIN_W_P_FCS_CHARS_OFFSET);
    // SAFETY: `curwin` is a valid window; its fillchars are read by value.
    unsafe { (*p).msgsep }
}

/// `schar_from_ascii(c)` (little endian: `(schar_T)(c)`).
const fn schar_from_ascii(c: c_int) -> schar_T {
    c as schar_T
}

/// `*p_vfile != NUL`
fn have_verbosefile() -> bool {
    let p = g!(p_vfile);
    // SAFETY: 'verbosefile' is a NUL-terminated string option.
    unsafe { *p != NUL }
}

// ---------------------------------------------------------------------------
// Module state (C file statics). Main thread only (plan Q8).

/// To be able to scroll back at the "more" and "hit-enter" prompts we need to
/// store the displayed text and remember where screen lines start
/// (`msgchunk_T`, allocated with its text at the end).
#[repr(C)]
struct MsgChunk {
    sb_next: *mut MsgChunk,
    sb_prev: *mut MsgChunk,
    /// true when line ends after this text
    sb_eol: c_char,
    /// column in which text starts
    sb_msg_col: c_int,
    /// text highlight id
    sb_hl_id: c_int,
    /// text to be displayed (flexible array member)
    sb_text: [c_char; 0],
}

/// displaying confirm_msg
static mut CONFIRM_MSG_USED: c_int = 0;

/// Last message (extern for unittest). Exported data, as in C.
#[unsafe(no_mangle)]
pub static mut msg_hist_last: *mut MessageHistoryEntry = null_mut();
/// First message
static mut MSG_HIST_FIRST: *mut MessageHistoryEntry = null_mut();
/// First potentially temporary message
static mut MSG_HIST_TEMP: *mut MessageHistoryEntry = null_mut();
static mut MSG_HIST_LEN: c_int = 0;
/// The default max value is 500
static mut MSG_HIST_MAX: c_int = 500;

const PROGRESS_TARGET_CMD: c_int = 0x01;

// 'messagesopt' items. Default: "hit-enter,history:500,progress:c".
static mut MSG_HIT_ENTER: bool = true;
static mut MSG_WAIT: c_int = 0;
static mut PROGRESS_MSG_TARGET: c_int = PROGRESS_TARGET_CMD;

static mut VERBOSE_FD: *mut sys::FILE = null_mut();
static mut VERBOSE_DID_OPEN: bool = false;

/// keep_msg was set by msgmore()
static mut KEEP_MSG_MORE: bool = false;

// Extended msg state, currently used for external UIs with ext_messages
static mut MSG_EXT_KIND: *const c_char = null();
static mut MSG_EXT_TRIGGER: *const c_char = null();
static mut MSG_EXT_ID: Object = Object {
    type_: K_OBJ_INTEGER,
    data: sys::object__bindgen_ty_1 { integer: 1 },
};
static mut MSG_EXT_CHUNKS: *mut Array = null_mut();
/// `GA_INIT(sizeof(char), 40)`
static mut MSG_EXT_LAST_CHUNK: garray_T = garray_T {
    ga_len: 0,
    ga_maxlen: 0,
    ga_itemsize: 1,
    ga_growsize: 40,
    ga_data: null_mut(),
};
static mut MSG_EXT_LAST_ATTR: sattr_T = -1;
static mut MSG_EXT_LAST_HL_ID: c_int = 0;

/// message was added to history
static mut MSG_EXT_HISTORY: bool = false;
/// message appended to previous message line
static mut MSG_EXT_APPEND: bool = false;

static mut MSG_GRID_POS_AT_FLUSH: c_int = 0;

/// Set to true to avoid msg_use_printf, including for a delayed newline
static mut MSG_SPECIAL_CASE_FOR_LUA_PRINT: bool = false;

/// message id to be allocated to next message
static mut MSG_ID_NEXT: i64 = 1;

/// Ensure a single msg_show event, msg_list and history entry for entire
/// multihl message.
static mut IS_MULTIHL: c_int = 0;

/// `msg_keep()`'s recursion depth.
static mut MSG_KEEP_ENTERED: c_int = 0;

// Remember the last sourcing name/lnum used in an error message, so that it
// isn't printed each time when it didn't change.
static mut LAST_SOURCING_LNUM: linenr_T = 0;
static mut LAST_SOURCING_NAME: *mut c_char = null_mut();

/// `msg_source()`'s recursion guard.
static mut MSG_SOURCE_RECURSIVE: bool = false;

static mut DO_CLEAR_HIST_TEMP: bool = true;

/// Message column used in redir_write().
static mut REDIR_COL: c_int = 0;

/// last displayed text
static mut LAST_MSGCHUNK: *mut MsgChunk = null_mut();

// sb_clear_T: when to clear text on next msg.
const SB_CLEAR_NONE: c_int = 0;
const SB_CLEAR_ALL: c_int = 1;
const SB_CLEAR_CMDLINE_BUSY: c_int = 2;
const SB_CLEAR_CMDLINE_DONE: c_int = 3;
static mut DO_CLEAR_SB_TEXT: c_int = SB_CLEAR_NONE;

/// `do_more_prompt()`'s recursion guard.
static mut MORE_PROMPT_ENTERED: bool = false;

/// `msg_ext_flush_showmode()`'s "emitted non-empty content" flag.
static mut SHOWMODE_CLEAR: bool = false;

/// `str2special()`'s static return buffer (plan Q8).
static mut STR2SPECIAL_BUF: [c_char; 7] = [0; 7];

// Save and restore message kind when emitting a verbose message.
static mut PRE_VERBOSE_KIND: *const c_char = null();
/// `verbose_kind`: the one "verbose" kind string. verbose_enter() both sets
/// it and compares `msg_ext_kind` with it by pointer, as C does.
static VERBOSE_KIND: &CStr = c"verbose";

// ---------------------------------------------------------------------------

/// Returns true if the given integer message-id was previously generated.
#[unsafe(no_mangle)]
pub extern "C" fn msg_id_exists(id: i64) -> bool {
    id > 0 && id < l!(MSG_ID_NEXT)
}

fn ui_ext_msg_set_pos(row: c_int, scrolled: bool) {
    let mut buf = [0 as c_char; MAX_SCHAR_SIZE];
    let msgsep = cur_fcs_msgsep();
    // SAFETY: `buf` has MAX_SCHAR_SIZE bytes, enough for any schar_T.
    let size = unsafe { sys::schar_get(buf.as_mut_ptr(), msgsep) };
    let sep = NvimString {
        data: buf.as_mut_ptr(),
        size,
    };
    let handle = Integer::from(mg!(handle));
    let zindex = Integer::from(mg!(zindex));
    let comp_index = mg!(comp_index) as c_int;
    // SAFETY: the String borrows `buf`, which outlives the call; the rest
    // are integers.
    unsafe {
        sys::ui_call_msg_set_pos(
            handle,
            Integer::from(row),
            scrolled,
            sep,
            zindex,
            Integer::from(comp_index),
        )
    };
    mgset!(pending_comp_index_update, false);
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_grid_set_pos(row: c_int, scrolled: bool) {
    if !mg!(throttled) {
        ui_ext_msg_set_pos(row, scrolled);
        lset!(MSG_GRID_POS_AT_FLUSH, row);
    }
    set!(msg_grid_pos, row);
    if !mg!(chars).is_null() {
        // SAFETY: `msg_grid_adj` is a C-owned global struct; one field is
        // written on the main thread.
        unsafe { (*msg_grid_adj_ptr()).row_offset = -row };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_use_grid() -> bool {
    let chars = read_static((&raw mut sys::default_grid).cast_const()).chars;
    !chars.is_null() && !ui_has_messages()
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_grid_validate() {
    // SAFETY: `msg_grid` is the C-owned message grid.
    unsafe { sys::grid_assign_handle(msg_grid_ptr()) };
    let should_alloc = msg_use_grid();
    let max_rows = g!(Rows) - g!(p_ch) as c_int;
    if should_alloc && (mg!(rows) != g!(Rows) || mg!(cols) != g!(Columns) || mg!(chars).is_null()) {
        // TODO(bfredl): eventually should be set to "invalid". I e all callers
        // will use the grid including clear to EOS if necessary.
        // SAFETY: `msg_grid` is the C-owned message grid.
        unsafe { sys::grid_alloc(msg_grid_ptr(), g!(Rows), g!(Columns), false, true) };
        mgset!(zindex, mc::NVIM_MSG_ZINDEX_MESSAGES);

        xfree(mg!(dirty_col));
        // SAFETY: plain allocation of `Rows` ints, zeroed.
        let dirty = unsafe { sys::xcalloc(g!(Rows) as usize, size_of::<c_int>()) };
        mgset!(dirty_col, dirty.cast::<c_int>());

        // Tricky: allow resize while pager or ex mode is active
        let pos = if (g!(State) & MODE_ASKMORE) != 0 {
            0
        } else {
            (max_rows - g!(msg_scrolled)).max(0)
        };
        mgset!(throttled, false); // don't throttle in 'cmdheight' area
        msg_grid_set_pos(pos, g!(msg_scrolled) != 0);
        // SAFETY: `msg_grid` is the C-owned message grid.
        unsafe { sys::ui_comp_put_grid(msg_grid_ptr(), pos, 0, mg!(rows), mg!(cols), false, true) };
        let (handle, cols, rows) = (mg!(handle), mg!(cols), mg!(rows));
        // SAFETY: integers only.
        unsafe {
            sys::ui_call_grid_resize(
                Integer::from(handle),
                Integer::from(cols),
                Integer::from(rows),
            )
        };

        set!(msg_scrolled_at_flush, g!(msg_scrolled));
        mgset!(mouse_enabled, false);
        // SAFETY: `msg_grid_adj` is a C-owned global struct; one field is
        // written on the main thread.
        unsafe { (*msg_grid_adj_ptr()).target = msg_grid_ptr() };
    } else if !should_alloc && !mg!(chars).is_null() {
        // SAFETY: `msg_grid` is the C-owned message grid.
        unsafe { sys::ui_comp_remove_grid(msg_grid_ptr()) };
        // SAFETY: `msg_grid` is the C-owned message grid.
        unsafe { sys::grid_free(msg_grid_ptr()) };
        xfree(mg!(dirty_col));
        mgset!(dirty_col, null_mut());
        let handle = mg!(handle);
        // SAFETY: an integer only.
        unsafe { sys::ui_call_grid_destroy(Integer::from(handle)) };
        mgset!(throttled, false);
        // SAFETY: `msg_grid_adj` is a C-owned global struct; fields are
        // written on the main thread.
        unsafe { (*msg_grid_adj_ptr()).row_offset = 0 };
        // SAFETY: as above.
        unsafe { (*msg_grid_adj_ptr()).target = &raw mut sys::default_grid };
        set!(redraw_cmdline, true);
    } else if !mg!(chars).is_null() && g!(msg_scrolled) == 0 && g!(msg_grid_pos) != max_rows {
        let diff = g!(msg_grid_pos) - max_rows;
        msg_grid_set_pos(max_rows, false);
        if diff > 0 {
            grid_clear_adj(g!(Rows) - diff, g!(Rows), 0, g!(Columns), hl_attr(HLF_MSG));
        }
    }

    if !mg!(chars).is_null() && g!(msg_scrolled) == 0 && g!(cmdline_row) < g!(msg_grid_pos) {
        // TODO(bfredl): this should already be the case, but fails in some
        // "batched" executions where compute_cmdrow() use stale positions or
        // something.
        set!(cmdline_row, g!(msg_grid_pos));
    }
}

/// Like msg() but keep it silent when 'verbosefile' is set.
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn verb_msg(s: *const c_char) -> c_int {
    verbose_enter();
    // SAFETY: `s` is NUL-terminated (caller contract).
    let n = c_int::from(unsafe { msg_keep(s, 0, false, false) });
    verbose_leave();

    n
}

/// Displays the string 's' on the status line
/// When terminal not initialized (yet) printf("%s", ..) is used.
///
/// @return  true if wait_return() not called
///
/// # Safety
/// `s` is NUL-terminated (FUNC_ATTR_NONNULL_ARG(1)).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg(s: *const c_char, hl_id: c_int) -> bool {
    debug_assert!(!s.is_null());
    // SAFETY: `s` is NUL-terminated (caller contract).
    unsafe { msg_keep(s, hl_id, false, false) }
}

/// Similar to msg_outtrans_len, but support newlines and tabs.
///
/// # Safety
/// `str.data` has `str.size` readable bytes followed by a readable byte
/// (normally its NUL); `need_clear` is valid (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_multiline(
    str: NvimString,
    hl_id: c_int,
    check_int: bool,
    hist: bool,
    need_clear: *mut bool,
) {
    debug_assert!(!need_clear.is_null());
    let data = str.data.cast_const();
    let mut s = data;
    let mut chunk = s;
    while (s as usize - data as usize) < str.size {
        if check_int && got_int() {
            return;
        }
        // SAFETY: `s` is inside the `str.size` bytes.
        let c = c_int::from(unsafe { *s });
        if c == NL || c == TAB || c == CAR || c == BELL {
            // Print all chars before the delimiter
            // SAFETY: [chunk, s) is inside the string.
            unsafe { msg_outtrans_len(chunk, (s as usize - chunk as usize) as c_int, hl_id, hist) };

            // SAFETY: `need_clear` is valid (caller contract).
            if c != TAB && unsafe { *need_clear } {
                msg_clr_eos();
                // SAFETY: as above.
                unsafe { *need_clear = false };
            }
            if c == BELL {
                // SAFETY: a beep, no pointers.
                unsafe { sys::vim_beep(BO_FLAG_SHELL) };
            } else {
                msg_putchar_hl(c_int::from(c as u8), hl_id);
            }
            chunk = s.wrapping_add(1);
        }
        s = s.wrapping_add(1);
    }

    // Print the remainder or emit empty event if entire message is empty.
    // SAFETY: `chunk` is at most one past the string, which is readable
    // (caller contract).
    if unsafe { *chunk } != NUL || chunk == data {
        let rest = str.size - (chunk as usize - data as usize);
        // SAFETY: [chunk, chunk + rest) is inside the string.
        unsafe { msg_outtrans_len(chunk, rest as c_int, hl_id, hist) };
    }
}

/// Format a progress message, adding title and percent if given.
///
/// # Safety
/// `hl_msg` and `msg_data` are valid.
unsafe fn format_progress_message(hl_msg: *mut HlMessage, msg_data: *mut MessageData) -> bool {
    let mut updated_msg = hl_message_init();
    // SAFETY: `msg_data` is valid (caller contract).
    let data = unsafe { msg_data.read() };
    // progress messages are special. displayed as "title: percent% msg"
    if data.title.size != 0 {
        // this block draws the "title:" before the progress-message
        let status = data.status.data;
        let group = |name: &CStr| {
            // SAFETY: a NUL-terminated group name with its length.
            unsafe { sys::syn_check_group(name.as_ptr(), name.count_bytes()) }
        };
        let is = |s: &CStr| {
            // SAFETY: `status` is NUL-terminated; strequal() takes two strings.
            unsafe { sys::strequal(status, s.as_ptr()) }
        };
        let hl_id = if status.is_null() {
            0
        } else if is(c"success") {
            group(c"OkMsg")
        } else if is(c"failed") {
            group(c"ErrorMsg")
        } else if is(c"running") {
            group(c"MoreMsg")
        } else if is(c"cancel") {
            group(c"WarningMsg")
        } else {
            0
        };
        // SAFETY: the title String is valid.
        let title = unsafe { copy_string(data.title) };
        kv_push(&mut updated_msg, HlMessageChunk { text: title, hl_id });
        // SAFETY: a NUL-terminated literal.
        let sep = unsafe { cstr_to_string(c": ".as_ptr()) };
        kv_push(
            &mut updated_msg,
            HlMessageChunk {
                text: sep,
                hl_id: 0,
            },
        );
    }
    if data.percent >= 0 {
        let mut percent_buf = [0 as c_char; 10];
        // SAFETY: "%3ld%% " takes one long; the buffer size is passed.
        unsafe {
            sys::vim_snprintf(
                percent_buf.as_mut_ptr(),
                percent_buf.len(),
                c"%3ld%% ".as_ptr(),
                data.percent as c_long,
            )
        };
        // SAFETY: vim_snprintf() NUL-terminated the buffer.
        let percent = unsafe { cstr_to_string(percent_buf.as_ptr()) };
        let name = c"WarningMsg";
        // SAFETY: a NUL-terminated group name with its length.
        let hl_id = unsafe { sys::syn_check_group(name.as_ptr(), name.count_bytes()) };
        kv_push(
            &mut updated_msg,
            HlMessageChunk {
                text: percent,
                hl_id,
            },
        );
    }

    if updated_msg.size != 0 {
        // SAFETY: `hl_msg` is valid (caller contract).
        let old = unsafe { hl_msg.read() };
        for i in 0..old.size {
            // SAFETY: `i < size`, inside the chunk array.
            let chunk = unsafe { old.items.wrapping_add(i).read() };
            // SAFETY: the chunk's String is valid.
            let text = unsafe { copy_string(chunk.text) };
            kv_push(
                &mut updated_msg,
                HlMessageChunk {
                    text,
                    hl_id: chunk.hl_id,
                },
            );
        }
        // SAFETY: `hl_msg` is valid (caller contract).
        unsafe { hl_msg.write(updated_msg) };
        return true;
    }
    false
}

/// Print message chunks, each with their own highlight ID.
///
/// @param hl_msg Message chunks
/// @param kind Message kind (can be NULL to avoid setting kind)
/// @param history Whether to add message to history
/// @param err Whether to print message as an error
/// @param msg_data Progress-message data
///
/// # Safety
/// `hl_msg` holds valid chunks; `kind` is NULL or NUL-terminated; `msg_data`
/// is NULL or valid; `needs_msg_clear` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_multihl(
    id: Object,
    hl_msg: HlMessage,
    kind: *const c_char,
    history: bool,
    err: bool,
    msg_data: *mut MessageData,
    needs_msg_clear: *mut bool,
    raw_for_lua_print: bool,
) -> Object {
    let mut id = id;
    let mut hl_msg = hl_msg;
    // Message `id`:
    // - Nil: Generate a new Integer id.
    // - Integer: Existing id.
    // - String: User-defined id (new or existing).
    if id.type_ == K_OBJ_NIL {
        let next = l!(MSG_ID_NEXT);
        lset!(MSG_ID_NEXT, next + 1);
        id = integer_obj(next);
    } else if id.type_ == K_OBJ_INTEGER {
        // SAFETY: the type tag says the union holds an integer.
        let n = unsafe { id.data.integer };
        if !msg_id_exists(n) {
            // SAFETY: abort() does not return.
            unsafe { sys::abort() };
        }
    }

    let mut hl_msg_updated = false;
    // don't display progress message in cmd when target doesn't have cmd
    // SAFETY: `kind` is NULL or NUL-terminated; strequal() handles NULL.
    if unsafe { sys::strequal(kind, c"progress".as_ptr()) } {
        // SAFETY: the chunks and `msg_data` are valid (caller contract).
        unsafe { do_autocmd_progress(id, hl_msg, msg_data) };
        if (l!(PROGRESS_MSG_TARGET) & PROGRESS_TARGET_CMD) == 0 {
            // SAFETY: `needs_msg_clear` is valid (caller contract).
            unsafe { *needs_msg_clear = true };
            return id;
        }
        // SAFETY: `msg_data` is valid when not NULL.
        if !msg_data.is_null() && unsafe { format_progress_message(&mut hl_msg, msg_data) } {
            // SAFETY: as above.
            unsafe { *needs_msg_clear = true };
            hl_msg_updated = true;
        }
    }

    set!(no_wait_return, g!(no_wait_return) + 1);
    msg_start();
    msg_clr_eos();
    let mut need_clear = false;
    if !kind.is_null() {
        // SAFETY: `kind` is NUL-terminated.
        unsafe { msg_ext_set_kind(kind) };
    }
    if raw_for_lua_print {
        // TODO(bfredl): message code is mess. AFTER we go ui2-only I am going to
        // refactor the higher layer around it so this special case is no longer special
        // (it should just be possible to have a message be a bunch of valid bytes
        // which are not needed to be "distorted" by the message.c layer at all)
        // but I am not going to change the function signature for msg_puts_len
        // and msg_outtrans_len and all their frens before then.
        lset!(MSG_SPECIAL_CASE_FOR_LUA_PRINT, true);
        assert!(hl_msg.size == 1);
        // SAFETY: there is one chunk.
        let chunk = unsafe { hl_msg.items.read() };
        // SAFETY: "%.*s\n" takes an int and a string of that many bytes.
        unsafe {
            sys::printf(
                c"%.*s\n".as_ptr(),
                chunk.text.size as c_int,
                chunk.text.data,
            )
        };
    }

    set!(msg_ext_skip_flush, true);
    lset!(MSG_EXT_ID, id);

    let mut i: u32 = 0;
    while (i as usize) < hl_msg.size {
        // SAFETY: `i < size`, inside the chunk array (a local copy of the
        // kvec header; the chunks are the caller's).
        let chunk = unsafe { hl_msg.items.wrapping_add(i as usize).read() };
        lset!(IS_MULTIHL, l!(IS_MULTIHL) + 1);
        if err {
            // SAFETY: the chunk text is NUL-terminated; `kind` as above.
            unsafe { emsg_multiline(chunk.text.data, kind, chunk.hl_id, true) };
        } else {
            // SAFETY: the chunk text is a valid String; `need_clear` is local.
            unsafe { msg_multiline(chunk.text, chunk.hl_id, true, false, &mut need_clear) };
        }
        assert!(!ui_has_messages() || kind.is_null() || l!(MSG_EXT_KIND) == kind);
        i += 1;
    }

    if history && hl_msg.size != 0 {
        msg_hist_add_multihl(hl_msg, false);
        // Nothing pending: sent as "empty" (`print()`), so no flush will reset msg_ext_history.
        if !msg_ext_pending() {
            lset!(MSG_EXT_HISTORY, false);
        }
    }

    set!(msg_ext_skip_flush, false);
    lset!(IS_MULTIHL, 0);
    set!(no_wait_return, g!(no_wait_return) - 1);
    msg_end();

    if hl_msg_updated && !(history && hl_msg.size != 0) {
        hl_msg_free(hl_msg);
    }
    // Release the id: it belongs to this message, and a String id only borrows the caller's storage
    // (often a stack buffer). Redundant unless nothing was emitted (e.g. 'msg_silent').
    lset!(MSG_EXT_ID, integer_obj(l!(MSG_ID_NEXT)));
    id
}

/// @param keep set keep_msg if it doesn't scroll
///
/// # Safety
/// `s` is NUL-terminated (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_keep(
    s: *const c_char,
    hl_id: c_int,
    keep: bool,
    multiline: bool,
) -> bool {
    debug_assert!(!s.is_null());
    let mut s = s;

    if keep && multiline {
        // Not implemented. 'multiline' is only used by nvim-added messages,
        // which should avoid 'keep' behavior (just show the message at
        // the correct time already).
        // SAFETY: abort() does not return.
        unsafe { sys::abort() };
    }

    // Skip messages not match ":filter pattern".
    // Don't filter when there is an error.
    // SAFETY: `s` is NUL-terminated.
    if !g!(emsg_on_display) && unsafe { message_filtered(s) } {
        return true;
    }

    if hl_id == 0 {
        // SAFETY: `s` is NUL-terminated; -1 means use strlen().
        unsafe { sys::set_vim_var_string(VimVarIndex::VV_STATUSMSG, s, -1) };
    }

    // It is possible that displaying a messages causes a problem (e.g.,
    // when redrawing the window), which causes another message, etc..    To
    // break this loop, limit the recursiveness to 3 levels.
    if l!(MSG_KEEP_ENTERED) >= 3 {
        return true;
    }
    lset!(MSG_KEEP_ENTERED, l!(MSG_KEEP_ENTERED) + 1);

    // Add message to history unless it's a multihl, repeated kept or truncated message.
    if l!(IS_MULTIHL) == 0
        && (s != g!(keep_msg).cast_const() || {
            let last = l!(msg_hist_last);
            // SAFETY: `s` is NUL-terminated; a history entry has at least one
            // chunk with a NUL-terminated text.
            // SAFETY: `s` is NUL-terminated.
            if unsafe { *s } == b'<' as c_char || last.is_null() {
                return false;
            }
            // SAFETY: `last` is a live history entry.
            let items = unsafe { (*last).msg.items };
            // SAFETY: a history entry has at least one chunk.
            let text = unsafe { (*items).text.data };
            // SAFETY: both are NUL-terminated.
            unsafe { strcmp(s, text) != 0 }
        })
    {
        // SAFETY: `s` is NUL-terminated.
        unsafe { msg_hist_add(s, -1, hl_id) };
    }

    if l!(IS_MULTIHL) == 0 {
        msg_start();
    }
    // Truncate the message if needed.
    // SAFETY: `s` is NUL-terminated.
    let buf = unsafe { msg_strtrunc(s, 0) };
    if !buf.is_null() {
        s = buf;
    }

    let mut need_clear = true;
    if multiline {
        // SAFETY: `s` is NUL-terminated, so the String is valid.
        let str = unsafe { cstr_as_string(s) };
        // SAFETY: `need_clear` is a live local.
        unsafe { msg_multiline(str, hl_id, false, false, &mut need_clear) };
    } else {
        // SAFETY: `s` is NUL-terminated.
        unsafe { msg_outtrans(s, hl_id, false) };
    }
    if need_clear {
        msg_clr_eos();
    }
    let mut retval = true;
    if l!(IS_MULTIHL) == 0 {
        retval = msg_end();
    }

    if keep
        && retval
        // SAFETY: `s` is NUL-terminated.
        && unsafe { sys::mb_string2cells(s) }
            < (g!(Rows) - g!(cmdline_row) - 1) * g!(Columns) + g!(sc_col)
    {
        // SAFETY: `s` is NUL-terminated.
        unsafe { set_keep_msg(s, 0) };
    }

    set!(need_fileinfo, false);

    xfree(buf);
    lset!(MSG_KEEP_ENTERED, l!(MSG_KEEP_ENTERED) - 1);
    retval
}

/// Truncate a string such that it can be printed without causing a scroll.
///
/// @return  an allocated string or NULL when no truncating is done.
///
/// @param force  always truncate
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_strtrunc(s: *const c_char, force: c_int) -> *mut c_char {
    let mut buf = null_mut();

    // May truncate message to avoid a hit-return prompt
    if (g!(msg_scroll) == 0
        && !g!(need_wait_return)
        // SAFETY: a flag query, no pointers.
        && unsafe { sys::shortmess(SHM_TRUNCALL) }
        && g!(msg_silent) == 0
        && !ui_has_messages())
        || force != 0
    {
        // SAFETY: `s` is NUL-terminated.
        let mut len = unsafe { sys::mb_string2cells(s) };
        let room = if g!(msg_scrolled) != 0 {
            // Use all the columns.
            (g!(Rows) - g!(msg_row)) * g!(Columns) - 1
        } else {
            // Use up to 'showcmd' column.
            // In the case of ui2, we no longer need to avoid the "Press ENTER" prompt, but the message is
            // still kept under 1 line to avoid glitches. For example, when a long search term is
            // displayed that expands the cmdline, it will be immediately collapsed again when the search
            // count is displayed, which leads to flickering on each hit.
            let last_row = if ui_has_messages() {
                g!(Columns)
            } else {
                g!(sc_col) - 1
            };
            (g!(Rows) - g!(msg_row) - 1) * g!(Columns) + last_row
        };
        if len > room && room > 0 {
            // may have up to 18 bytes per cell (6 per char, up to two
            // composing chars)
            len = (room + 2) * 18;
            buf = xmalloc(len as usize);
            // SAFETY: `buf` has `len` bytes; `s` is NUL-terminated.
            unsafe { trunc_string(s, buf, room, len) };
        }
    }
    buf
}

/// Truncate a string "s" to "buf" with cell width "room".
/// "s" and "buf" may be equal.
///
/// # Safety
/// `s` is NUL-terminated; `buf` has `buflen` writable bytes (it may be `s`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trunc_string(
    s: *const c_char,
    buf: *mut c_char,
    room_in: c_int,
    buflen: c_int,
) {
    let mut room = room_in - 3; // "..." takes 3 chars
    let mut len: c_int = 0;
    let mut n: c_int;
    let sp = |off: c_int| s.wrapping_offset(off as isize);
    let bp = |off: c_int| buf.wrapping_offset(off as isize);

    // SAFETY: `s` is NUL-terminated.
    if unsafe { *s } == NUL {
        if buflen > 0 {
            // SAFETY: `buf` has at least one byte.
            unsafe { *buf = NUL };
        }
        return;
    }

    if room_in < 3 {
        room = 0;
    }
    let mut half = room / 2;

    // First part: Start of the string.
    let mut e: c_int = 0;
    while len < half && e < buflen {
        // SAFETY: `e` is inside `s` (it stops at the NUL) and below `buflen`.
        if unsafe { *sp(e) } == NUL {
            // text fits without truncating!
            // SAFETY: `e < buflen`.
            unsafe { *bp(e) = NUL };
            return;
        }
        // SAFETY: `sp(e)` points into the NUL-terminated `s`.
        n = unsafe { sys::ptr2cells(sp(e)) };
        if len + n > half {
            break;
        }
        len += n;
        // SAFETY: `e` is inside `s`.
        let b = unsafe { *sp(e) };
        // SAFETY: `e < buflen`.
        unsafe { *bp(e) = b };
        // SAFETY: `sp(e)` points into the NUL-terminated `s`.
        n = unsafe { sys::utfc_ptr2len(sp(e)) };
        loop {
            n -= 1;
            if n <= 0 {
                break;
            }
            e += 1;
            if e == buflen {
                break;
            }
            // SAFETY: the character's bytes are inside `s`.
            let b = unsafe { *sp(e) };
            // SAFETY: `e < buflen`.
            unsafe { *bp(e) = b };
        }
        e += 1;
    }

    // Last part: End of the string.
    // SAFETY: `s` is NUL-terminated.
    half = unsafe { strlen(s) } as c_int;
    let mut i = half;
    loop {
        // SAFETY: `half > 0` here, so `sp(half - 1)` is inside `s`.
        half = half - unsafe { sys::utf_head_off(s, sp(half - 1)) } - 1;
        // SAFETY: `sp(half)` is inside `s`.
        n = unsafe { sys::ptr2cells(sp(half)) };
        if len + n > room || half == 0 {
            break;
        }
        len += n;
        i = half;
    }

    // SAFETY: `s` is NUL-terminated.
    let slen = unsafe { strlen(s) };
    if i <= e + 3 && slen < buflen as usize {
        // text fits without truncating
        if s != buf.cast_const() {
            // SAFETY: the copy of the tail with its NUL fits: `slen < buflen`.
            unsafe { core::ptr::copy(sp(e), bp(e), slen.wrapping_sub(e as usize) + 1) };
        }
        return;
    }

    if buflen < 4 {
        // can't fit in the "...", just truncate it
        if buflen > 0 {
            // SAFETY: `buflen - 1` is inside `buf`.
            unsafe { *bp(buflen - 1) = NUL };
        }
        return;
    }

    // The first part is limited by "buflen" bytes as well as by cells, so with
    // many composing characters it can fill "buf".  Make room for the "...", the
    // whole last part and the NUL: drop codepoints from the end of the first
    // part (keeping a base character with as many of its composing characters
    // as fit), then characters from the start of the last part.
    // SAFETY: `sp(i)` is inside the NUL-terminated `s` (all loops below).
    let tail_len = |i: c_int| unsafe { strlen(sp(i)) };
    while e > 0 && e as usize + 3 + tail_len(i) + 1 > buflen as usize {
        // SAFETY: `sp(e - 1)` is inside `s`.
        let bounds = unsafe { sys::utf_cp_bounds(s, sp(e - 1)) };
        e -= c_int::from(bounds.begin_off) + 1;
    }
    // SAFETY: `sp(i)` is inside the NUL-terminated `s`.
    while unsafe { *sp(i) } != NUL && e as usize + 3 + tail_len(i) + 1 > buflen as usize {
        // SAFETY: `sp(i)` is inside `s`, before its NUL.
        i += unsafe { sys::utfc_ptr2len(sp(i)) };
    }
    // SAFETY: `e + 3 + strlen(s + i) + 1 <= buflen`, so both copies fit.
    unsafe { core::ptr::copy(c"...".as_ptr(), bp(e), 3) };
    // SAFETY: as above; the tail with its NUL.
    unsafe { core::ptr::copy(sp(i), bp(e + 3), tail_len(i) + 1) };
}

/// Reset the last used sourcing name/lnum.  Makes sure it is displayed again
/// for the next error message;
#[unsafe(no_mangle)]
pub extern "C" fn reset_last_sourcing() {
    xfree(l!(LAST_SOURCING_NAME));
    lset!(LAST_SOURCING_NAME, null_mut());
    lset!(LAST_SOURCING_LNUM, 0);
}

/// @return  true if "SOURCING_NAME" differs from "last_sourcing_name".
fn other_sourcing_name() -> bool {
    if have_sourcing_info() && !sourcing_name().is_null() {
        let last = l!(LAST_SOURCING_NAME);
        if !last.is_null() {
            // SAFETY: both names are NUL-terminated.
            return unsafe { strcmp(sourcing_name(), last) } != 0;
        }
        return true;
    }
    false
}

/// Get the message about the source, as used for an error message
///
/// @return [allocated] String with room for one more character. NULL when no
///                     message is to be given.
fn get_emsg_source() -> *mut c_char {
    if have_sourcing_info() && !sourcing_name().is_null() && other_sourcing_name() {
        // SAFETY: returns NULL or an allocated string.
        let mut sname = unsafe { sys::estack_sfile(sys::estack_arg_T::ESTACK_NONE) };
        let tofree = sname;

        if sname.is_null() {
            sname = sourcing_name();
        }

        let p = tr(c"Error in %s:");
        // SAFETY: NUL-terminated.
        let sname_len = unsafe { strlen(sname) };
        // SAFETY: NUL-terminated.
        let buf_len = sname_len + unsafe { strlen(p) } + 1;
        let buf = xmalloc(buf_len);
        // SAFETY: the format takes one string; the size is passed.
        unsafe { sys::snprintf(buf, buf_len as c_ulong, p, sname) };
        xfree(tofree);
        return buf;
    }
    null_mut()
}

/// Get the message about the source lnum, as used for an error message.
///
/// @return [allocated] String with room for one more character. NULL when no
///                     message is to be given.
fn get_emsg_lnum() -> *mut c_char {
    // lnum is 0 when executing a command from the command line
    // argument, we don't want a line number then
    if !sourcing_name().is_null()
        && (other_sourcing_name() || sourcing_lnum() != l!(LAST_SOURCING_LNUM))
        && sourcing_lnum() != 0
    {
        let p = tr(c"line %4d:");
        // SAFETY: `p` is NUL-terminated.
        let buf_len = 20 + unsafe { strlen(p) };
        let buf = xmalloc(buf_len);
        // SAFETY: the format takes one int (linenr_T); the size is passed.
        unsafe { sys::snprintf(buf, buf_len as c_ulong, p, sourcing_lnum()) };
        return buf;
    }
    null_mut()
}

/// Display name and line number for the source of an error.
/// Remember the file name and line number, so that for the next error the info
/// is only displayed if it changed.
#[unsafe(no_mangle)]
pub extern "C" fn msg_source(hl_id: c_int) {
    // Bail out if something called here causes an error.
    if l!(MSG_SOURCE_RECURSIVE) {
        return;
    }
    lset!(MSG_SOURCE_RECURSIVE, true);

    set!(no_wait_return, g!(no_wait_return) + 1);
    let mut p = get_emsg_source();
    if !p.is_null() {
        set!(msg_scroll, 1); // this will take more than one line
        // SAFETY: `p` is an allocated NUL-terminated string.
        unsafe { msg(p, hl_id) };
        xfree(p);
    }
    p = get_emsg_lnum();
    if !p.is_null() {
        // SAFETY: `p` is an allocated NUL-terminated string.
        unsafe { msg(p, HLF_N) };
        xfree(p);
        lset!(LAST_SOURCING_LNUM, sourcing_lnum()); // only once for each line
    }

    // remember the last sourcing name printed, also when it's empty
    if sourcing_name().is_null() || other_sourcing_name() {
        xfree(l!(LAST_SOURCING_NAME));
        lset!(LAST_SOURCING_NAME, null_mut());
        if !sourcing_name().is_null() {
            // SAFETY: the sourcing name is NUL-terminated.
            lset!(LAST_SOURCING_NAME, unsafe { xstrdup(sourcing_name()) });
            if redirecting() == 0 {
                msg_putchar_hl(c_int::from(b'\n'), hl_id);
            }
        }
    }
    set!(no_wait_return, g!(no_wait_return) - 1);

    lset!(MSG_SOURCE_RECURSIVE, false);
}

/// `vim_strchr(p_debug, c) == NULL`
fn p_debug_lacks(c: u8) -> bool {
    // SAFETY: 'debug' is a NUL-terminated string option.
    unsafe { sys::vim_strchr(g!(p_debug), c_int::from(c)) }.is_null()
}

/// @return  true if not giving error messages right now:
///            If "emsg_off" is set: no error messages at the moment.
///            If "msg" is in 'debug': do error message but without side effects.
///            If "emsg_skip" is set: never do error messages.
///
/// A static in C; exported (not in message.rs.h) because the C variadics in
/// message_shim.c check it before formatting.
/// cbindgen:ignore
#[unsafe(no_mangle)]
pub extern "C" fn emsg_not_now() -> c_int {
    if (g!(emsg_off) > 0 && p_debug_lacks(b'm') && p_debug_lacks(b't')) || g!(emsg_skip) > 0 {
        return 1;
    }
    0
}

/// `CStr::from_ptr(p).to_string_lossy()` for the log helpers (debug builds).
///
/// # Safety
/// `p` is NUL-terminated.
unsafe fn lossy(p: *const c_char) -> std::string::String {
    // SAFETY: `p` is NUL-terminated (caller contract).
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// # Safety
/// `s` is NUL-terminated; `kind` is NULL or NUL-terminated (and outlives the
/// message, as it may be kept in the message state).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emsg_multiline(
    s: *const c_char,
    kind: *const c_char,
    hl_id: c_int,
    multiline: bool,
) -> bool {
    let mut ignore = false;

    // Skip this if not giving error messages at the moment.
    if emsg_not_now() != 0 {
        return true;
    }

    set!(called_emsg, g!(called_emsg) + 1);

    // If "emsg_severe" is true: When an error exception is to be thrown,
    // prefer this message over previous messages for the same command.
    let severe = g!(emsg_severe);
    set!(emsg_severe, false);

    if g!(emsg_off) == 0 || !p_debug_lacks(b't') {
        // Cause a throw of an error exception if appropriate.  Don't display
        // the error message in this case.  (If no matching catch clause will
        // be found, the message will be displayed later on.)  "ignore" is set
        // when the message should be ignored completely (used for the
        // interrupt message).
        // SAFETY: `s` is NUL-terminated; `ignore` is a local.
        if unsafe { sys::cause_errthrow(s, multiline, l!(IS_MULTIHL) > 1, severe, &mut ignore) } {
            if !ignore {
                set!(did_emsg, g!(did_emsg) + 1);
            }
            return true;
        }

        if g!(in_assert_fails) && g!(emsg_assert_fails_msg).is_null() {
            // SAFETY: `s` is NUL-terminated.
            set!(emsg_assert_fails_msg, unsafe { xstrdup(s) });
            set!(emsg_assert_fails_lnum, c_long::from(sourcing_lnum()));
            xfree(g!(emsg_assert_fails_context));
            let name = sourcing_name();
            let name = if name.is_null() {
                c"".as_ptr()
            } else {
                name.cast_const()
            };
            // SAFETY: `name` is NUL-terminated.
            set!(emsg_assert_fails_context, unsafe { xstrdup(name) });
        }

        // set "v:errmsg", also when using ":silent! cmd"
        // SAFETY: `s` is NUL-terminated; -1 means use strlen().
        unsafe { sys::set_vim_var_string(VimVarIndex::VV_ERRMSG, s, -1) };

        // When using ":silent! cmd" ignore error messages.
        // But do write it to the redirection file.
        if g!(emsg_silent) != 0 {
            if !g!(emsg_noredir) {
                msg_start();
                let mut p = get_emsg_source();
                if !p.is_null() {
                    // SAFETY: `p` is NUL-terminated with room for one more
                    // character, which replaces the NUL.
                    let p_len = unsafe { strlen(p) };
                    // SAFETY: as above.
                    unsafe { *p.wrapping_add(p_len) = b'\n' as c_char };
                    // SAFETY: as above.
                    unsafe { redir_write(p, p_len as isize + 1) };
                    xfree(p);
                }
                p = get_emsg_lnum();
                if !p.is_null() {
                    // SAFETY: as above.
                    let p_len = unsafe { strlen(p) };
                    // SAFETY: as above.
                    unsafe { *p.wrapping_add(p_len) = b'\n' as c_char };
                    // SAFETY: as above.
                    unsafe { redir_write(p, p_len as isize + 1) };
                    xfree(p);
                }
                // SAFETY: `s` is NUL-terminated.
                let s_len = unsafe { strlen(s) };
                // SAFETY: `s` has `s_len` bytes.
                unsafe { redir_write(s, s_len as isize) };
            }

            // Log (silent) errors as debug messages.
            if !sourcing_name().is_null() && sourcing_lnum() != 0 {
                nvim_sys::dlog!(
                    "emsg_multiline",
                    "(:silent) {} ({} (line {}))",
                    // SAFETY: both are NUL-terminated.
                    unsafe { lossy(s) },
                    // SAFETY: as above.
                    unsafe { lossy(sourcing_name()) },
                    sourcing_lnum()
                );
            } else {
                // SAFETY: `s` is NUL-terminated.
                nvim_sys::dlog!("emsg_multiline", "(:silent) {}", unsafe { lossy(s) });
            }

            return true;
        }

        // Log editor errors as INFO.
        if !sourcing_name().is_null() && sourcing_lnum() != 0 {
            nvim_sys::ilog!(
                "emsg_multiline",
                "{} ({} (line {}))",
                // SAFETY: both are NUL-terminated.
                unsafe { lossy(s) },
                // SAFETY: as above.
                unsafe { lossy(sourcing_name()) },
                sourcing_lnum()
            );
        } else {
            // SAFETY: `s` is NUL-terminated.
            nvim_sys::ilog!("emsg_multiline", "{}", unsafe { lossy(s) });
        }

        set!(ex_exitval, 1);

        // Reset msg_silent, an error causes messages to be switched back on.
        set!(msg_silent, 0);
        set!(cmd_silent, false);

        if g!(global_busy) != 0 {
            // break :global command
            set!(global_busy, g!(global_busy) + 1);
        }

        if g!(p_eb) != 0 {
            // SAFETY: no pointers.
            unsafe { sys::beep_flush() }; // also includes flush_buffers()
        } else {
            // SAFETY: no pointers.
            unsafe { sys::flush_buffers(mc::NVIM_MSG_FLUSH_MINIMAL as sys::flush_buffers_T::Type) }; // flush internal buffers
        }
        set!(did_emsg, g!(did_emsg) + 1); // flag for DoOneCmd()
    }

    set!(emsg_on_display, true); // remember there is an error message
    if g!(msg_scrolled) != 0 {
        set!(need_wait_return, true); // needed in case emsg() is called after
    } // wait_return() has reset need_wait_return
    // and a redraw is expected because
    // msg_scrolled is non-zero
    // SAFETY: `kind` is NULL or NUL-terminated (caller contract).
    unsafe { msg_ext_set_kind(kind) };

    // Display name and line number for the source of the error.
    set!(msg_scroll, 1);
    let save_msg_skip_flush = g!(msg_ext_skip_flush);
    set!(msg_ext_skip_flush, true);
    msg_source(hl_id);

    // Display the error message itself.
    set!(msg_nowait, false); // Wait for this msg.
    // SAFETY: `s` is NUL-terminated.
    let rv = unsafe { msg_keep(s, hl_id, false, multiline) };
    set!(msg_ext_skip_flush, save_msg_skip_flush);
    rv
}

/// emsg() - display an error message
///
/// Rings the bell, if appropriate, and calls message() to do the real work
/// When terminal not initialized (yet) fprintf(stderr, "%s", ..) is used.
///
/// @return true if wait_return() not called
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emsg(s: *const c_char) -> bool {
    // SAFETY: `s` is NUL-terminated; the kind is a static string.
    unsafe { emsg_multiline(s, c"emsg".as_ptr(), HLF_E, false) }
}

#[unsafe(no_mangle)]
pub extern "C" fn emsg_invreg(name: c_int) {
    // SAFETY: transchar_buf() returns its static buffer, NUL-terminated.
    let reg = unsafe { sys::transchar_buf(null(), name) };
    // SAFETY: the format takes one string.
    unsafe { sys::semsg(tr(c"E354: Invalid register name: '%s'"), reg) };
}

/// Same as emsg(...), but abort on error when ABORT_ON_INTERNAL_ERROR is
/// defined. It is used for internal errors only, so that they can be
/// detected when fuzzing vim.
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iemsg(s: *const c_char) {
    if emsg_not_now() != 0 {
        return;
    }

    // SAFETY: `s` is NUL-terminated.
    unsafe { emsg(s) };
    if sys::ABORT_ON_INTERNAL_ERROR {
        // SAFETY: `s` is NUL-terminated; -1 means use strlen().
        unsafe { sys::set_vim_var_string(VimVarIndex::VV_ERRMSG, s, -1) };
        msg_putchar(c_int::from(b'\n')); // avoid overwriting the error message
        // SAFETY: no pointers.
        unsafe { sys::ui_flush() };
        // SAFETY: abort() does not return.
        unsafe { sys::abort() };
    }
}

/// Give an "Internal error" message.
///
/// # Safety
/// `where_` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn internal_error(where_: *const c_char) {
    // SAFETY: e_intern2 is a static message id.
    let fmt = unsafe { tr_ptr(cmsg!(e_intern2)) };
    // SAFETY: the format takes one string; `where_` is NUL-terminated.
    unsafe { sys::siemsg(fmt, where_) };
}

/// Like msg(), but truncate to a single line if p_shm contains 't', or when
/// "force" is true.  This truncates in another way as for normal messages.
/// Careful: The string may be changed by msg_may_trunc()!
///
/// @return  a pointer to the printed message, if wait_return() not called.
///
/// # Safety
/// `s` is a writable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_trunc(s: *mut c_char, force: bool, hl_id: c_int) -> *mut c_char {
    // Add message to history before truncating.
    // SAFETY: `s` is NUL-terminated.
    unsafe { msg_hist_add(s, -1, hl_id) };

    // SAFETY: `s` is writable and NUL-terminated.
    let ts = unsafe { msg_may_trunc(force, s) };

    set!(msg_hist_off, true);
    // SAFETY: `ts` points into `s`.
    let n = unsafe { msg(ts, hl_id) };
    set!(msg_hist_off, false);

    if n {
        return ts;
    }
    null_mut()
}

/// Check if message "s" should be truncated at the start (for filenames).
///
/// @return  a pointer to where the truncated message starts.
///
/// @note: May change the message by replacing a character with '<'.
///
/// # Safety
/// `s` is a writable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_may_trunc(force: bool, s: *mut c_char) -> *mut c_char {
    let mut s = s;
    if ui_has_messages() {
        return s;
    }

    // If something unexpected happened "room" may be negative, check for that
    // just in case.
    let room = (g!(Rows) - g!(cmdline_row) - 1) * g!(Columns) + g!(sc_col) - 1;
    if room > 0
        // SAFETY: a flag query, no pointers.
        && (force || unsafe { sys::shortmess(SHM_TRUNC) })
        // SAFETY: `s` is NUL-terminated.
        && (unsafe { strlen(s) } as c_int) - room > 0
    {
        // SAFETY: `s` is NUL-terminated.
        let mut size = unsafe { sys::mb_string2cells(s) };

        // There may be room anyway when there are multibyte chars.
        if size <= room {
            return s;
        }
        let mut n: c_int = 0;
        while size >= room {
            // SAFETY: the loop stays inside `s`: its cells add up to `size`.
            size -= unsafe { sys::utf_ptr2cells(s.wrapping_add(n as usize)) };
            // SAFETY: as above.
            n += unsafe { sys::utfc_ptr2len(s.wrapping_add(n as usize)) };
        }
        n -= 1;
        s = s.wrapping_offset(n as isize);
        // SAFETY: `s` points into the writable string.
        unsafe { *s = b'<' as c_char };
    }
    s
}

/// Shows a progress-message.  A non-"running" `status` ends the message and announces the
/// progress task as "done".
///
/// @param s        Message text.  NULL ends the message without showing anything.
/// @param percent  Progress percentage, or -1 if unknown.
/// @param err      Show as an error message.
///
/// # Safety
/// `s` is NULL or a writable NUL-terminated string; `id` and `status` are
/// NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_progress(
    s: *mut c_char,
    id: *mut c_char,
    status: *mut c_char,
    percent: c_int,
    hl_id: c_int,
    hist: bool,
    trunc: bool,
    err: bool,
) -> *mut c_char {
    let mut data = MessageData {
        // SAFETY: a NUL-terminated literal.
        source: unsafe { cstr_as_string(c"nvim".as_ptr()) },
        // SAFETY: `status` is NULL or NUL-terminated.
        status: unsafe { cstr_as_string(status) },
        percent: Integer::from(percent),
        title: string_init(),
        data: Dict {
            size: 0,
            capacity: 0,
            items: null_mut(),
        },
    };
    // SAFETY: caller contract; `data` lives across the call.
    unsafe {
        msg_with_id(
            s,
            id,
            c"progress".as_ptr(),
            &mut data,
            hl_id,
            hist,
            trunc,
            err,
        )
    }
}

/// Shows message `s` with `id`: replaces the message with the same `id`, if any.
///
/// @param s     Message text.  NULL ends a progress-message without showing anything.
/// @param kind  Message kind, e.g. "progress".
/// @param data  Progress-message data, or NULL.
/// @param err   Show as an error message.
///
/// # Safety
/// `s` is NULL or a writable NUL-terminated string; `id` and `kind` are NULL
/// or NUL-terminated; `data` is NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_with_id(
    s: *mut c_char,
    id: *mut c_char,
    kind: *const c_char,
    data: *mut MessageData,
    hl_id: c_int,
    hist: bool,
    trunc: bool,
    err: bool,
) -> *mut c_char {
    let mut s = s;
    let mut clear = false;
    let mut chunks = hl_message_init();
    if !s.is_null() {
        if hist && (!trunc || ui_has_messages()) {
            // SAFETY: `s` is NUL-terminated.
            unsafe { msg_hist_add(s, -1, 0) };
        }
        if trunc {
            // SAFETY: `s` is writable and NUL-terminated.
            s = unsafe { msg_may_trunc(false, s) };
        }
        // SAFETY: `s` is NUL-terminated.
        let text = unsafe { cstr_as_string(s) };
        kv_push(&mut chunks, HlMessageChunk { text, hl_id });
    }
    msg_ext_no_fast();
    // SAFETY: `id` is NULL or NUL-terminated (CSTR_AS_OBJ).
    let id_obj = string_obj(unsafe { cstr_as_string(id) });
    // SAFETY: the chunks borrow `s`, which outlives the call; `kind` and
    // `data` per the caller contract; `clear` is a local.
    unsafe { msg_multihl(id_obj, chunks, kind, false, err, data, &mut clear, false) };
    kv_destroy(&mut chunks);
    // SAFETY: no pointers.
    unsafe { sys::ui_flush() };
    s
}

#[unsafe(no_mangle)]
pub extern "C" fn hl_msg_free(hl_msg: HlMessage) {
    let mut hl_msg = hl_msg;
    for i in 0..hl_msg.size {
        // SAFETY: `i < size`, inside the chunk array.
        let chunk = unsafe { hl_msg.items.wrapping_add(i).read() };
        xfree(chunk.text.data);
    }
    kv_destroy(&mut hl_msg);
}

/// Add the message at the end of the history
///
/// @param[in]  len  Length of s or -1.
///
/// # Safety
/// `s` is NUL-terminated, or has `len` readable bytes.
unsafe fn msg_hist_add(s: *const c_char, len: c_int, hl_id: c_int) {
    let mut s = s;
    let mut size = if len < 0 {
        // SAFETY: `s` is NUL-terminated when `len < 0`.
        unsafe { strlen(s) }
    } else {
        len as usize
    };
    // Remove leading and trailing newlines.
    // SAFETY: `s` has `size` readable bytes.
    while size > 0 && unsafe { *s } == b'\n' as c_char {
        size -= 1;
        s = s.wrapping_add(1);
    }
    // SAFETY: as above.
    while size > 0 && unsafe { *s.wrapping_add(size - 1) } == b'\n' as c_char {
        size -= 1;
    }
    if size == 0 {
        return;
    }
    // SAFETY: `s` has `size` readable bytes.
    let data = unsafe { sys::xmemdupz(s.cast::<c_void>(), size) }.cast::<c_char>();
    let text = NvimString { data, size };

    let mut msg = hl_message_init();
    kv_push(&mut msg, HlMessageChunk { text, hl_id });
    msg_hist_add_multihl(msg, false);
}

/// # Safety
/// The chunks of `msg` are valid; `msg_data` is NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn do_autocmd_progress(
    msg_id: Object,
    msg: HlMessage,
    msg_data: *mut MessageData,
) {
    // SAFETY: an event query, no pointers.
    if !unsafe { sys::has_event(sys::auto_event::EVENT_PROGRESS) } {
        return;
    }

    // MAXSIZE_TEMP_DICT(data, 7)
    let mut data_items = [KeyValuePair {
        key: string_init(),
        value: nil_obj(),
    }; 7];
    let mut data = Dict {
        size: 0,
        capacity: data_items.len(),
        items: data_items.as_mut_ptr(),
    };
    // PUT_C(data, k, v): kv_push_c with a borrowed key.
    let mut put_c = |k: &'static CStr, v: Object| {
        // SAFETY: `k` is NUL-terminated.
        let key = unsafe { cstr_as_string(k.as_ptr()) };
        // SAFETY: at most 7 items are put, the capacity of `data_items`.
        unsafe {
            data.items
                .wrapping_add(data.size)
                .write(KeyValuePair { key, value: v })
        };
        data.size += 1;
    };
    let mut messages = array_init();
    for i in 0..msg.size {
        // SAFETY: `i < size`, inside the chunk array.
        let text = unsafe { (*msg.items.wrapping_add(i)).text };
        kv_push(&mut messages, string_obj(text));
    }

    put_c(c"id", msg_id);
    put_c(c"text", array_obj(messages));
    if !msg_data.is_null() {
        // SAFETY: `msg_data` is valid (caller contract).
        let md = unsafe { msg_data.read() };
        if md.percent >= 0 {
            // If percent=nil we omit it, it means "indeterminate progress". #39029
            put_c(c"percent", integer_obj(md.percent));
        }
        put_c(c"source", string_obj(md.source));
        put_c(c"status", string_obj(md.status));
        put_c(c"title", string_obj(md.title));
        put_c(c"data", dict_obj(md.data));
    }

    let fname = if !msg_data.is_null() && {
        // SAFETY: `msg_data` is valid (caller contract).
        unsafe { (*msg_data).source.size > 0 }
    } {
        // SAFETY: as above.
        unsafe { (*msg_data).source.data }
    } else {
        c"".as_ptr().cast_mut()
    };
    let mut obj = dict_obj(data);
    // SAFETY: `fname` is NUL-terminated; `obj` borrows the local dict for the
    // duration of the call; the other pointers are NULL or curwin.
    unsafe {
        sys::apply_autocmds_group(
            sys::auto_event::EVENT_PROGRESS,
            fname,
            null_mut(),
            true,
            mc::NVIM_MSG_AUGROUP_ALL,
            null_mut(),
            g!(curwin),
            null_mut(),
            &mut obj,
            false,
        )
    };
    kv_destroy(&mut messages);
}

fn msg_hist_add_multihl(msg: HlMessage, temp: bool) {
    if l!(DO_CLEAR_HIST_TEMP) {
        msg_hist_clear_temp();
        lset!(DO_CLEAR_HIST_TEMP, false);
    }

    if g!(msg_hist_off) || g!(msg_silent) != 0 {
        hl_msg_free(msg);
        return;
    }

    // Allocate an entry and add the message at the end of the history.
    let entry = xmalloc(size_of::<MessageHistoryEntry>()).cast::<MessageHistoryEntry>();
    let kind = l!(MSG_EXT_KIND);
    let kind = if kind.is_null() {
        null_mut()
    } else {
        // SAFETY: a message kind is NUL-terminated.
        unsafe { xstrdup(kind) }
    };
    // SAFETY: `entry` was just allocated with the struct's size.
    unsafe {
        entry.write(MessageHistoryEntry {
            next: null_mut(),
            prev: l!(msg_hist_last),
            msg,
            kind,
            temp,
            // NOTE: this does not encode if the message was actually appended to the
            // previous entry in the message history. However append is currently only
            // true for :echon, which is stored in the history as a temporary entry for
            // "g<" where it is guaranteed to be after the entry it was appended to.
            append: l!(MSG_EXT_APPEND),
        })
    };

    if l!(MSG_HIST_FIRST).is_null() {
        lset!(MSG_HIST_FIRST, entry);
    }
    let last = l!(msg_hist_last);
    if !last.is_null() {
        // SAFETY: `last` is a live history entry.
        unsafe { (*last).next = entry };
    }
    if l!(MSG_HIST_TEMP).is_null() {
        lset!(MSG_HIST_TEMP, entry);
    }

    lset!(MSG_HIST_LEN, l!(MSG_HIST_LEN) + c_int::from(!temp));
    lset!(msg_hist_last, entry);
    lset!(MSG_EXT_HISTORY, true);

    msg_hist_clear(l!(MSG_HIST_MAX));
}

/// # Safety
/// `entry` is a live history entry.
unsafe fn msg_hist_free_msg(entry: *mut MessageHistoryEntry) {
    // SAFETY: `entry` is a live history entry.
    let e = unsafe { entry.read() };
    if e.next.is_null() {
        lset!(msg_hist_last, e.prev);
    } else {
        // SAFETY: the next entry is live.
        unsafe { (*e.next).prev = e.prev };
    }
    if e.prev.is_null() {
        lset!(MSG_HIST_FIRST, e.next);
    } else {
        // SAFETY: the previous entry is live.
        unsafe { (*e.prev).next = e.next };
    }
    if entry == l!(MSG_HIST_TEMP) {
        lset!(MSG_HIST_TEMP, e.next);
    }
    hl_msg_free(e.msg);
    xfree(e.kind);
    xfree(entry);
}

/// Delete oldest messages from the history until there are "keep" messages.
#[unsafe(no_mangle)]
pub extern "C" fn msg_hist_clear(keep: c_int) {
    while l!(MSG_HIST_LEN) > keep || (keep == 0 && !l!(MSG_HIST_FIRST).is_null()) {
        let first = l!(MSG_HIST_FIRST);
        // SAFETY: the history is not empty here, so `first` is live.
        let temp = unsafe { (*first).temp };
        lset!(MSG_HIST_LEN, l!(MSG_HIST_LEN) - c_int::from(!temp));
        // SAFETY: `first` is a live history entry.
        unsafe { msg_hist_free_msg(first) };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_hist_clear_temp() {
    while !l!(MSG_HIST_TEMP).is_null() {
        let temp = l!(MSG_HIST_TEMP);
        // SAFETY: `temp` is a live history entry.
        let e = unsafe { temp.read() };
        let (next, is_temp) = (e.next, e.temp);
        if is_temp {
            // SAFETY: as above.
            unsafe { msg_hist_free_msg(temp) };
        }
        lset!(MSG_HIST_TEMP, next);
    }
}

/// Check the 'messagesopt' fields after schema validation.
///
/// # Safety
/// `args` is valid, with a string `os_newval`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn validate_messagesopt(args: *mut optset_T) -> *const c_char {
    // SAFETY: `args` is valid (caller contract).
    let data = unsafe { (*args).os_newval.data };
    // SAFETY: the new value is a string (caller contract).
    let newval = unsafe { data.string.data };
    // SAFETY: `newval` is NUL-terminated; NULL means use the static keyset.
    let v = unsafe {
        sys::opt_keyset(
            newval,
            mc::NVIM_MSG_OPT_MESSAGESOPT as sys::OptIndex::Type,
            null_mut(),
        )
    }
    .cast::<sys::OptKeyDict_mopt>();
    // SAFETY: opt_keyset() returns its parsed 'messagesopt' keyset.
    let v = unsafe { v.read() };

    // Either "wait" or "hit-enter" is required; "history" always.
    let has = |k| sys::keyset::has_key(v.is_set__mopt_, k as u32);
    if (!v.hit_enter && !has(mc::NVIM_MSG_KEYSET_MOPT_WAIT))
        || !has(mc::NVIM_MSG_KEYSET_MOPT_HISTORY)
    {
        return cmsg!(e_invarg);
    }
    // "history" and "wait" must be <= 10000; "maxheight" is a percentage.
    if v.history > 10000 || v.wait > 10000 || v.maxheight > 100 {
        return cmsg!(e_invarg);
    }
    null()
}

/// Process the updated 'messagesopt' option value.
///
/// # Safety
/// `args` is unused (FUNC_ATTR_UNUSED); the signature is the option table's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn did_set_messagesopt(_args: *mut optset_T) -> *const c_char {
    // SAFETY: 'messagesopt' is a NUL-terminated string option; NULL means
    // use the static keyset.
    let v = unsafe {
        sys::opt_keyset(
            g!(p_mopt),
            mc::NVIM_MSG_OPT_MESSAGESOPT as sys::OptIndex::Type,
            null_mut(),
        )
    }
    .cast::<sys::OptKeyDict_mopt>();
    // SAFETY: opt_keyset() returns its parsed 'messagesopt' keyset.
    let v = unsafe { v.read() };

    lset!(MSG_HIT_ENTER, v.hit_enter);
    lset!(MSG_WAIT, v.wait as c_int);
    // SAFETY: both are NUL-terminated ("progress" is a 2-byte string field).
    let is_c = unsafe { sys::strequal(v.progress.as_ptr(), c"c".as_ptr()) };
    lset!(
        PROGRESS_MSG_TARGET,
        if is_c { PROGRESS_TARGET_CMD } else { 0 }
    );
    lset!(MSG_HIST_MAX, v.history as c_int);
    msg_hist_clear(l!(MSG_HIST_MAX));
    null()
}

/// :messages command implementation
///
/// # Safety
/// `eap` is valid (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ex_messages(eap: *mut exarg_T) {
    debug_assert!(!eap.is_null());
    let eap = eap.cast::<c_void>().cast_const();
    // SAFETY: `eap` is valid; these are its arg, addr_count, line2 and skip.
    let arg = unsafe { *field::<*mut c_char>(eap, mo::NVIM_MSG_EXARG_ARG_OFFSET) };
    // SAFETY: as above.
    let addr_count = unsafe { *field::<c_int>(eap, mo::NVIM_MSG_EXARG_ADDR_COUNT_OFFSET) };
    // SAFETY: as above.
    let line2 = unsafe { *field::<linenr_T>(eap, mo::NVIM_MSG_EXARG_LINE2_OFFSET) };
    // SAFETY: as above.
    let eskip = unsafe { *field::<c_int>(eap, mo::NVIM_MSG_EXARG_SKIP_OFFSET) };
    // SAFETY: the argument is NUL-terminated.
    if unsafe { strcmp(arg, c"clear".as_ptr()) } == 0 {
        msg_hist_clear(if addr_count != 0 { line2 } else { 0 });
        return;
    }

    // SAFETY: as above.
    if unsafe { *arg } != NUL {
        // SAFETY: e_invarg is a static message id.
        let m = unsafe { tr_ptr(cmsg!(e_invarg)) };
        // SAFETY: `m` is NUL-terminated.
        unsafe { emsg(m) };
        return;
    }

    let mut entries = array_init();
    let mut p = if eskip != 0 {
        l!(MSG_HIST_TEMP)
    } else {
        l!(MSG_HIST_FIRST)
    };
    let mut skip = if addr_count != 0 {
        l!(MSG_HIST_LEN) - line2
    } else {
        0
    };
    while !p.is_null() {
        // Skip over count or temporary "g<" messages.
        // SAFETY: `p` is a live history entry.
        let skip_this = if unsafe { (*p).temp } && eskip == 0 {
            true
        } else {
            let more = skip > 0;
            skip -= 1;
            more
        };
        if skip_this {
            // SAFETY: as above.
            p = unsafe { (*p).next };
            continue;
        }
        if ui_has_messages() && g!(msg_silent) == 0 {
            let mut entry = array_init();
            // SAFETY: `p` is a live history entry.
            let kind = unsafe { (*p).kind };
            // SAFETY: the kind is NULL or NUL-terminated (CSTR_TO_OBJ).
            kv_push(&mut entry, string_obj(unsafe { cstr_to_string(kind) }));
            let mut content = array_init();
            // SAFETY: `p` is a live history entry.
            let m = unsafe { (*p).msg };
            let mut i: u32 = 0;
            while (i as usize) < m.size {
                // SAFETY: `i < size`, inside the chunk array.
                let chunk = unsafe { m.items.wrapping_add(i as usize).read() };
                let mut content_entry = array_init();
                let attr = if chunk.hl_id != 0 {
                    // SAFETY: a highlight id lookup, no pointers.
                    unsafe { sys::syn_id2attr(chunk.hl_id) }
                } else {
                    0
                };
                kv_push(&mut content_entry, integer_obj(Integer::from(attr)));
                // SAFETY: the chunk's String is valid.
                let text = unsafe { copy_string(chunk.text) };
                kv_push(&mut content_entry, string_obj(text));
                kv_push(&mut content_entry, integer_obj(Integer::from(chunk.hl_id)));
                kv_push(&mut content, array_obj(content_entry));
                i += 1;
            }
            kv_push(&mut entry, array_obj(content));
            // SAFETY: `p` is a live history entry.
            kv_push(&mut entry, boolean_obj(unsafe { (*p).append }));
            kv_push(&mut entries, array_obj(entry));
        }
        if redirecting() != 0 || !ui_has_messages() {
            set!(msg_silent, g!(msg_silent) + c_int::from(ui_has_messages()));
            let mut needs_clear = false;
            // SAFETY: `p` is a live history entry.
            let e = unsafe { p.read() };
            // SAFETY: its chunks and kind are valid; `needs_clear` is a local.
            unsafe {
                msg_multihl(
                    nil_obj(),
                    e.msg,
                    e.kind,
                    false,
                    false,
                    null_mut(),
                    &mut needs_clear,
                    false,
                )
            };
            set!(msg_silent, g!(msg_silent) - c_int::from(ui_has_messages()));
        }
        // SAFETY: `p` is still a live history entry (re-read after the
        // output above, as C does).
        p = unsafe { (*p).next };
    }
    if entries.size > 0 {
        // SAFETY: `entries` is a valid Array that the call only reads.
        unsafe { sys::ui_call_msg_history_show(entries, eskip != 0) };
        // SAFETY: `entries` was built with Neovim's allocator.
        unsafe { sys::api_free_array(entries) };
    }
}

/// Call this after prompting the user.  This will avoid a hit-return message
/// and a delay.
#[unsafe(no_mangle)]
pub extern "C" fn msg_end_prompt() {
    set!(need_wait_return, false);
    set!(emsg_on_display, false);
    set!(cmdline_row, g!(msg_row));
    set!(msg_col, 0);
    msg_clr_eos();
    set!(lines_left, -1);
}

/// Waits for the user to hit a key (normally Enter), processing events (state_wait_key()).
///
/// @param redraw  if true, redraw the entire screen UPD_NOT_VALID
///                if false, do a normal redraw
///                if -1, don't redraw at all
#[unsafe(no_mangle)]
pub extern "C" fn wait_return(redraw: c_int) {
    let mut c: c_int;

    if redraw == 1 {
        // SAFETY: no pointers.
        unsafe { sys::redraw_all_later(UPD_NOT_VALID) };
    }

    if ui_has_messages() {
        // SAFETY: the prompt is a NUL-terminated literal that is only read;
        // `mouse_used` may be NULL.
        unsafe {
            sys::prompt_for_input(
                c"Press any key to continue".as_ptr().cast_mut(),
                HLF_M,
                true,
                null_mut(),
            )
        };
        return;
    }

    // If using ":silent cmd", don't wait for a return.  Also don't set
    // need_wait_return to do it later.
    if g!(msg_silent) != 0 {
        return;
    }

    // SAFETY: a query, no pointers.
    if (g!(headless_mode) && unsafe { sys::ui_active() } == 0)
        // SAFETY: as above.
        || unsafe { sys::input_unanswerable() }
    {
        return;
    }

    // When inside vgetc(), we can't wait for a typed character at all.
    // With the global command (and some others) we only need one return at
    // the end. Adjust cmdline_row to avoid the next message overwriting the
    // last one.
    if g!(vgetc_busy) > 0 {
        return;
    }
    set!(need_wait_return, true);
    if g!(no_wait_return) != 0 {
        set!(cmdline_row, g!(msg_row));
        return;
    }

    set!(redir_off, true); // don't redirect this message
    let old_state = g!(State);
    if g!(quit_more) {
        c = CAR; // just pretend CR was hit
        set!(quit_more, false);
        set_got_int(false);
    // SAFETY: a query, no pointers.
    } else if !unsafe { sys::stuff_empty() } {
        // When there are stuffed characters, the next stuffed character will
        // dismiss the hit-enter prompt immediately and have to be put back, so
        // instead just don't show the hit-enter prompt at all.
        c = CAR;
    } else {
        set!(State, MODE_HITRETURN);
        // SAFETY: no pointers.
        unsafe { sys::setmouse() };
        set!(cmdline_row, g!(msg_row));
        // Avoid the sequence that the user types ":" at the hit-return prompt
        // to start an Ex command, but the file-changed dialog gets in the
        // way.
        if g!(need_check_timestamps) {
            // SAFETY: no pointers.
            unsafe { sys::check_timestamps(0) };
        }

        // if cmdheight=0, we need to scroll in the first line of msg_grid upon the screen
        if g!(p_ch) == 0 && !ui_has_messages() && g!(msg_scrolled) == 0 {
            msg_grid_validate();
            msg_scroll_up(false, true);
            set!(msg_scrolled, g!(msg_scrolled) + 1);
            set!(cmdline_row, g!(Rows) - 1);
        }

        if l!(MSG_HIT_ENTER) {
            hit_return_msg(true);

            loop {
                // Remember "got_int", if it is set vgetc() probably returns a
                // CTRL-C, but we need to loop then.
                let had_got_int = got_int();

                // Process events while waiting, avoid OOM. #42669
                let prompt_row = g!(msg_row);
                let prompt_col = g!(msg_col);
                // SAFETY: no pointers.
                if !unsafe { sys::state_wait_key() } {
                    if g!(msg_row) != prompt_row || g!(msg_col) != prompt_col {
                        hit_return_msg(false); // Show the prompt again, below the messages.
                    }
                    msg_cursor_goto(g!(msg_row), g!(msg_col)); // Events may move the cursor.
                    c = K_IGNORE;
                } else {
                    // Don't do mappings here, we put the character back in the
                    // typeahead buffer.
                    set!(no_mapping, g!(no_mapping) + 1);
                    set!(allow_keys, g!(allow_keys) + 1);

                    // Temporarily disable Recording. If Recording is active, the
                    // character will be recorded later, since it will be added to the
                    // typebuf after the loop
                    let save_reg_recording = g!(reg_recording);
                    let save_scriptout = g!(scriptout);
                    set!(reg_recording, 0);
                    set!(scriptout, null_mut());
                    // SAFETY: no pointers.
                    c = unsafe { sys::safe_vgetc() };
                    if had_got_int && g!(global_busy) == 0 {
                        set_got_int(false);
                    }
                    set!(no_mapping, g!(no_mapping) - 1);
                    set!(allow_keys, g!(allow_keys) - 1);
                    set!(reg_recording, save_reg_recording);
                    set!(scriptout, save_scriptout);

                    // Allow scrolling back in the messages.
                    // Also accept scroll-down commands when messages fill the screen,
                    // to avoid that typing one 'j' too many makes the messages
                    // disappear.
                    if g!(KeyTyped) && g!(p_more) != 0 {
                        if c == c_int::from(b'b')
                            || c == CTRL_B
                            || c == c_int::from(b'k')
                            || c == c_int::from(b'u')
                            || c == c_int::from(b'g')
                            || c == K_UP
                            || c == K_PAGEUP
                        {
                            if g!(msg_scrolled) > g!(Rows) {
                                // scroll back to show older messages
                                do_more_prompt(c);
                            } else {
                                set!(msg_didout, false);
                                c = K_IGNORE;
                                set!(msg_col, 0);
                            }
                            if g!(quit_more) {
                                c = CAR; // just pretend CR was hit
                                set!(quit_more, false);
                                set_got_int(false);
                            } else if c != K_IGNORE {
                                c = K_IGNORE;
                                hit_return_msg(false);
                            }
                        } else if g!(msg_scrolled) > g!(Rows) - 2
                            && (c == c_int::from(b'j')
                                || c == c_int::from(b'd')
                                || c == c_int::from(b'f')
                                || c == CTRL_F
                                || c == K_DOWN
                                || c == K_PAGEDOWN)
                        {
                            c = K_IGNORE;
                        }
                    }
                }
                if !((had_got_int && c == CTRL_C)
                    || c == K_IGNORE
                    || c == K_LEFTDRAG
                    || c == K_LEFTRELEASE
                    || c == K_MIDDLEDRAG
                    || c == K_MIDDLERELEASE
                    || c == K_RIGHTDRAG
                    || c == K_RIGHTRELEASE
                    || c == K_MOUSELEFT
                    || c == K_MOUSERIGHT
                    || c == K_MOUSEDOWN
                    || c == K_MOUSEUP
                    || c == K_MOUSEMOVE)
                {
                    break;
                }
            }
            // SAFETY: no pointers.
            unsafe { sys::os_breakcheck() };

            // Avoid that the mouse-up event causes visual mode to start.
            if c == K_LEFTMOUSE
                || c == K_MIDDLEMOUSE
                || c == K_RIGHTMOUSE
                || c == K_X1MOUSE
                || c == K_X2MOUSE
            {
                // SAFETY: `inclusive` may be NULL.
                unsafe { sys::jump_to_mouse(mc::NVIM_MSG_MOUSE_SETPOS, null_mut(), 0) };
            } else if !g!(KeyTyped)
                // SAFETY: a NUL-terminated literal.
                || (unsafe { sys::vim_strchr(c"\r\n ".as_ptr(), c) }.is_null()
                    && c != CTRL_C
                    && c != c_int::from(b'q'))
            {
                // Put the character back in the typeahead buffer.  Don't use the
                // stuff buffer, because lmaps wouldn't work.
                // SAFETY: no pointers.
                unsafe {
                    sys::requeue_key(
                        g!(vgetc_char),
                        g!(vgetc_mod_mask),
                        0,
                        // Recording was suppressed around safe_vgetc() above.
                        false,
                    )
                };
                set!(do_redraw, true); // need a redraw even though there is typeahead
            }
        } else {
            c = CAR;
            // Wait to allow the user to verify the output.
            // SAFETY: no pointers.
            unsafe { sys::do_sleep(i64::from(l!(MSG_WAIT)), true) };
        }
    }
    set!(redir_off, false);

    // If the user hits ':', '?' or '/' we get a command line from the next
    // line.
    if c == c_int::from(b':') || c == c_int::from(b'?') || c == c_int::from(b'/') {
        set!(cmdline_row, g!(msg_row));
        set!(skip_redraw, true); // skip redraw once
        set!(do_redraw, false);
    }

    // If the screen size changed screen_resize() will redraw the screen.
    // Otherwise the screen is only redrawn if 'redraw' is set and no ':'
    // typed.
    let tmp_state = g!(State);
    set!(State, old_state); // restore State before screen_resize()
    // SAFETY: no pointers.
    unsafe { sys::setmouse() };
    msg_check();
    set!(need_wait_return, false);
    set!(did_wait_return, true);
    set!(emsg_on_display, false); // can delete error message now
    set!(lines_left, -1); // reset lines_left at next msg_start()
    reset_last_sourcing();
    let km = g!(keep_msg);
    if !km.is_null()
        // SAFETY: `keep_msg` is NUL-terminated.
        && unsafe { sys::mb_string2cells(km) }
            >= (g!(Rows) - g!(cmdline_row) - 1) * g!(Columns) + g!(sc_col)
    {
        xfree(g!(keep_msg)); // don't redisplay message, it's too long
        set!(keep_msg, null_mut());
    }

    if tmp_state == MODE_SETWSIZE {
        // got resize event while in vgetc()
        // SAFETY: no pointers.
        unsafe { sys::ui_refresh() };
    } else if !g!(skip_redraw) && (redraw == 1 || (g!(msg_scrolled) != 0 && redraw != -1)) {
        // SAFETY: `curwin` is the current window.
        unsafe { sys::redraw_later(g!(curwin), UPD_VALID) };
    }
}

/// Write the hit-return prompt.
///
/// @param newline_sb  if starting a new line, add it to the scrollback.
fn hit_return_msg(newline_sb: bool) {
    let save_p_more = g!(p_more);

    if !newline_sb {
        set!(p_more, 0);
    }
    if g!(msg_didout) {
        // start on a new line
        msg_putchar(c_int::from(b'\n'));
    }
    set!(p_more, 0); // don't want to see this message when scrolling back
    if got_int() {
        // SAFETY: a NUL-terminated translation.
        unsafe { msg_puts(tr(c"Interrupt: ")) };
    }

    // SAFETY: a NUL-terminated translation.
    unsafe { msg_puts_hl(tr(c"Press ENTER or type command to continue"), HLF_R, false) };
    if msg_use_printf() == 0 {
        msg_clr_eos();
    }
    set!(p_more, save_p_more);
}

/// Set "keep_msg" to "s".  Free the old value and check for NULL pointer.
///
/// # Safety
/// `s` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_keep_msg(s: *const c_char, hl_id: c_int) {
    // Kept message is not cleared and re-emitted with ext_messages: #20416.
    if ui_has_messages() {
        return;
    }

    xfree(g!(keep_msg));
    if !s.is_null() && g!(msg_silent) == 0 {
        // SAFETY: `s` is NUL-terminated.
        set!(keep_msg, unsafe { xstrdup(s) });
    } else {
        set!(keep_msg, null_mut());
    }
    lset!(KEEP_MSG_MORE, false);
    set!(keep_msg_hl_id, hl_id);
}

/// Return true if printing messages should currently be done.
#[unsafe(no_mangle)]
pub extern "C" fn messaging() -> bool {
    // TODO(bfredl): with general support for "async" messages with p_ch,
    // this should be re-enabled.
    // SAFETY: a query, no pointers.
    !(g!(p_lz) != 0 && unsafe { sys::char_avail() } && !g!(KeyTyped))
        && (g!(p_ch) > 0 || ui_has_messages())
}

#[unsafe(no_mangle)]
pub extern "C" fn msgmore(n: c_int) {
    if g!(global_busy) != 0 // no messages now, wait until global is finished
        || !messaging()
    {
        // 'lazyredraw' set, don't do messages now
        return;
    }

    // We don't want to overwrite another important message, but do overwrite
    // a previous "more lines" or "fewer lines" message, so that "5dd" and
    // then "put" reports the last action.
    if !g!(keep_msg).is_null() && !l!(KEEP_MSG_MORE) {
        return;
    }

    let pn = n.wrapping_abs();

    if i64::from(pn) > g!(p_report) {
        let buf = (&raw mut sys::msg_buf).cast::<c_char>();
        let fmt = if n > 0 {
            // SAFETY: NUL-terminated literals; ngettext returns one of them
            // or its translation.
            unsafe {
                sys::ngettext(
                    c"%d more line".as_ptr(),
                    c"%d more lines".as_ptr(),
                    pn as c_ulong,
                )
            }
        } else {
            // SAFETY: as above.
            unsafe {
                sys::ngettext(
                    c"%d line less".as_ptr(),
                    c"%d fewer lines".as_ptr(),
                    pn as c_ulong,
                )
            }
        };
        // SAFETY: `msg_buf` has MSG_BUF_LEN bytes; the format takes one int.
        unsafe { sys::vim_snprintf(buf, MSG_BUF_LEN, fmt, pn) };
        if got_int() {
            // SAFETY: `msg_buf` is NUL-terminated with MSG_BUF_LEN bytes.
            unsafe { sys::xstrlcat(buf, tr(c" (Interrupted)"), MSG_BUF_LEN) };
        }
        // SAFETY: `msg_buf` is NUL-terminated.
        if unsafe { msg(buf, 0) } {
            // SAFETY: as above.
            unsafe { set_keep_msg(buf, 0) };
            lset!(KEEP_MSG_MORE, true);
        }
    }
}

/// # Safety
/// `msg_kind` is NULL or a NUL-terminated string that outlives the message.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_ext_set_kind(msg_kind: *const c_char) {
    // Don't change the label of an existing batch:
    msg_ext_ui_flush();

    // TODO(bfredl): would be nice to avoid dynamic scoping, but that would
    // need refactoring the msg_ interface to not be "please pretend nvim is
    // a terminal for a moment"
    lset!(MSG_EXT_KIND, msg_kind);

    // Need to reset the redirection column at the start of a message, for which
    // leading newlines are responsible without kUIMessages. Unrelated to setting
    // the kind but this is called more consistently at the start of a message
    // than msg_start() at this point.
    lset!(
        REDIR_COL,
        if l!(MSG_EXT_APPEND) { l!(REDIR_COL) } else { 0 }
    );

    // SAFETY: `msg_kind` is NUL-terminated here (C passes it to strcmp too).
    if unsafe { strcmp(c"list_cmd".as_ptr(), msg_kind) } == 0 {
        msg_ext_no_fast();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_ext_set_append(append: bool) {
    msg_ext_ui_flush();
    lset!(MSG_EXT_APPEND, append);
}

/// # Safety
/// `trigger` is NULL or a NUL-terminated string that outlives the message.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_ext_set_trigger(trigger: *const c_char) {
    msg_ext_ui_flush();
    lset!(MSG_EXT_TRIGGER, trigger);
}

/// Should be executed at all callsites emitting non-internal messages.
#[unsafe(no_mangle)]
pub extern "C" fn msg_ext_no_fast() {
    msg_ext_ui_flush();
    set!(msg_ext_fast, false);
}

/// Prepare for outputting characters in the command line.
#[unsafe(no_mangle)]
pub extern "C" fn msg_start() {
    let mut did_return = false;

    set!(msg_row, g!(msg_row).max(g!(cmdline_row)));

    if g!(msg_silent) == 0 {
        xfree(g!(keep_msg)); // don't display old message now
        set!(keep_msg, null_mut());
        set!(need_fileinfo, false);
    }

    if g!(need_highlight_changed) {
        // SAFETY: no pointers.
        unsafe { sys::highlight_changed() };
    }

    if g!(need_clr_eos) || (g!(p_ch) == 0 && g!(redrawing_cmdline)) {
        // Halfway an ":echo" command and getting an (error) message: clear
        // any text from the command.
        set!(need_clr_eos, false);
        msg_clr_eos();
    }

    // if cmdheight=0, we need to scroll in the first line of msg_grid upon the screen
    if g!(p_ch) == 0 && !ui_has_messages() && g!(msg_scrolled) == 0 {
        msg_grid_validate();
        msg_scroll_up(false, true);
        set!(msg_scrolled, g!(msg_scrolled) + 1);
        set!(cmdline_row, g!(Rows) - 1);
    }

    if g!(msg_scroll) == 0 {
        // overwrite last message
        set!(msg_row, g!(cmdline_row));
        set!(msg_col, 0);
    } else if (g!(msg_didout) || g!(p_ch) == 0) && !ui_has_messages() {
        // start message on next line
        if ((g!(p_ch) == 0 && !g!(msg_didout)) || l!(MSG_SPECIAL_CASE_FOR_LUA_PRINT))
            && msg_use_printf() != 0
        {
            // SAFETY: a NUL-terminated literal of length 1.
            unsafe { msg_puts_display(c"\n".as_ptr(), 1, 0, 0) };
        } else {
            msg_putchar(c_int::from(b'\n'));
        }
        did_return = true;
        set!(cmdline_row, g!(msg_row));
    }
    lset!(MSG_SPECIAL_CASE_FOR_LUA_PRINT, false);
    if !g!(msg_didany) || g!(lines_left) < 0 {
        msg_starthere();
    }
    if g!(msg_silent) == 0 {
        set!(msg_didout, false); // no output on current line yet
    }

    if ui_has_messages() {
        msg_ext_ui_flush();
    }

    // When redirecting, may need to start a new line.
    if !did_return {
        // SAFETY: a NUL-terminated literal of length 1.
        unsafe { redir_write(c"\n".as_ptr(), 1) };
    }
}

/// Note that the current msg position is where messages start.
#[unsafe(no_mangle)]
pub extern "C" fn msg_starthere() {
    set!(lines_left, g!(cmdline_row));
    set!(msg_didany, false);
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_putchar(c: c_int) {
    msg_putchar_hl(c, 0);
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_putchar_hl(c: c_int, hl_id: c_int) {
    let mut buf = [0 as c_char; MB_MAXCHAR + 1];

    if c < 0 {
        // IS_SPECIAL(c): K_SPECIAL, K_SECOND(c), K_THIRD(c)
        buf[0] = K_SPECIAL as c_char;
        buf[1] = (c.wrapping_neg() & 0xff) as c_char;
        buf[2] = (((c.wrapping_neg() as u32) >> 8) & 0xff) as c_char;
        buf[3] = NUL;
    } else {
        // SAFETY: `buf` has room for any character plus the NUL.
        let n = unsafe { sys::utf_char2bytes(c, buf.as_mut_ptr()) };
        buf[n as usize] = NUL;
    }
    // SAFETY: `buf` is NUL-terminated.
    unsafe { msg_puts_hl(buf.as_ptr(), hl_id, false) };
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_outnum(n: c_int) {
    let mut buf = [0 as c_char; 20];

    // SAFETY: "%d" takes one int; the size is passed.
    unsafe { sys::snprintf(buf.as_mut_ptr(), buf.len() as c_ulong, c"%d".as_ptr(), n) };
    // SAFETY: snprintf() NUL-terminated `buf`.
    unsafe { msg_puts(buf.as_ptr()) };
}

/// # Safety
/// `fname` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_home_replace(fname: *const c_char) {
    // SAFETY: `fname` is NUL-terminated.
    unsafe { msg_home_replace_hl(fname, 0) };
}

/// # Safety
/// `fname` is NUL-terminated.
unsafe fn msg_home_replace_hl(fname: *const c_char, hl_id: c_int) {
    // SAFETY: `fname` is NUL-terminated; NULL buffer means no buffer name.
    let name = unsafe { sys::home_replace_save(null_mut(), fname) };
    // SAFETY: home_replace_save() returns an allocated NUL-terminated string.
    unsafe { msg_outtrans(name, hl_id, false) };
    xfree(name);
}

/// Output "len" characters in "str" (including NULs) with translation
/// if "len" is -1, output up to a NUL character. Use highlight "hl_id".
///
/// @return  the number of characters it takes on the screen.
///
/// # Safety
/// `str` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_outtrans(str: *const c_char, hl_id: c_int, hist: bool) -> c_int {
    // SAFETY: `str` is NUL-terminated.
    let len = unsafe { strlen(str) };
    // SAFETY: `str` has `len` bytes.
    unsafe { msg_outtrans_len(str, len as c_int, hl_id, hist) }
}

/// Output one character at "p".
/// Handles multi-byte characters.
///
/// @return  pointer to the next character.
///
/// # Safety
/// `p` points into a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_outtrans_one(
    p: *const c_char,
    hl_id: c_int,
    hist: bool,
) -> *const c_char {
    // SAFETY: `p` points into a NUL-terminated string.
    let l = unsafe { sys::utfc_ptr2len(p) };
    if l > 1 {
        // SAFETY: the character's `l` bytes are readable.
        unsafe { msg_outtrans_len(p, l, hl_id, hist) };
        return p.wrapping_add(l as usize);
    }
    // SAFETY: `p` is readable.
    let c = unsafe { byte_at(p) };
    // SAFETY: transchar_byte_buf() returns its static buffer.
    let t = unsafe { sys::transchar_byte_buf(null(), c) };
    // SAFETY: `t` is NUL-terminated.
    unsafe { msg_puts_hl(t, hl_id, hist) };
    p.wrapping_add(1)
}

/// # Safety
/// `msgstr` has `len` readable bytes (followed by readable bytes for a
/// composing-character check, as C reads).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_outtrans_len(
    msgstr: *const c_char,
    len: c_int,
    hl_id: c_int,
    hist: bool,
) -> c_int {
    let mut len = len;
    let mut retval: c_int = 0;
    let mut str = msgstr;
    let mut plain_start = msgstr;
    let save_got_int = got_int();

    // Only quit when got_int was set in here.
    set_got_int(false);

    if hist {
        // SAFETY: `str` has `len` readable bytes.
        unsafe { msg_hist_add(str, len, hl_id) };
    }

    // When drawing over the command line no need to clear it later or remove
    // the mode message.
    if g!(msg_silent) == 0 && len > 0 && g!(msg_row) >= g!(cmdline_row) && g!(msg_col) == 0 {
        set!(clear_cmdline, false);
        set!(mode_displayed, false);
    }

    let distance = |a: *const c_char, b: *const c_char| a as isize - b as isize;

    // Go over the string.  Special characters are translated and printed.
    // Normal characters are printed several at a time.
    loop {
        len -= 1;
        if !(len >= 0 && !got_int()) {
            break;
        }
        // Don't include composing chars after the end.
        // SAFETY: `str` has `len + 1` readable bytes.
        let mb_l = unsafe { sys::utfc_ptr2len_len(str, len + 1) };
        if mb_l > 1 {
            // SAFETY: the character's bytes are readable.
            let c = unsafe { sys::utf_ptr2char(str) };
            // SAFETY: a character class query.
            if unsafe { sys::vim_isprintc(c) } {
                // Printable multi-byte char: count the cells.
                // SAFETY: the character's bytes are readable.
                retval += unsafe { sys::utf_ptr2cells(str) };
            } else {
                // Unprintable multi-byte char: print the printable chars so
                // far and the translation of the unprintable char.
                if str > plain_start {
                    // SAFETY: [plain_start, str) is inside the string, without NUL.
                    unsafe { msg_puts_len(plain_start, distance(str, plain_start), hl_id, hist) };
                }
                plain_start = str.wrapping_add(mb_l as usize);
                // SAFETY: transchar_buf() returns its static buffer, NUL-terminated.
                let t = unsafe { sys::transchar_buf(null(), c) };
                // SAFETY: `t` is NUL-terminated.
                unsafe { msg_puts_hl(t, if hl_id == 0 { HLF_8 } else { hl_id }, false) };
                // SAFETY: a character width query.
                retval += unsafe { sys::char2cells(c) };
            }
            len -= mb_l - 1;
            str = str.wrapping_add(mb_l as usize);
        } else {
            // SAFETY: `str` is readable.
            let c = unsafe { byte_at(str) };
            // SAFETY: transchar_byte_buf() returns its static buffer,
            // NUL-terminated.
            let s = unsafe { sys::transchar_byte_buf(null(), c) };
            // SAFETY: `s` has at least its first byte and NUL.
            if unsafe { *s.wrapping_add(1) } != NUL {
                // Unprintable char: print the printable chars so far and the
                // translation of the unprintable char.
                if str > plain_start {
                    // SAFETY: [plain_start, str) is inside the string.
                    unsafe { msg_puts_len(plain_start, distance(str, plain_start), hl_id, hist) };
                }
                plain_start = str.wrapping_add(1);
                // SAFETY: `s` is NUL-terminated.
                unsafe { msg_puts_hl(s, if hl_id == 0 { HLF_8 } else { hl_id }, false) };
                // SAFETY: as above.
                retval += unsafe { strlen(s) } as c_int;
            } else {
                retval += 1;
            }
            str = str.wrapping_add(1);
        }
    }

    if (str > plain_start || plain_start == msgstr) && !got_int() {
        // Print the printable chars at the end (or emit empty string).
        // SAFETY: [plain_start, str) is inside the string.
        unsafe { msg_puts_len(plain_start, distance(str, plain_start), hl_id, hist) };
    }

    set_got_int(got_int() | save_got_int);

    retval
}

/// # Safety
/// `arg` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_make(arg: *const c_char) {
    let str = b"eeffoc";
    let rs = b"Plon#dqg#vxjduB";

    // SAFETY: `arg` is NUL-terminated.
    let mut arg = unsafe { sys::skipwhite(arg) }.cast_const();
    let mut i: isize = 5;
    // SAFETY: `arg` stays inside its NUL-terminated string.
    while unsafe { *arg } != NUL && i >= 0 {
        // SAFETY: as above.
        let ch = unsafe { *arg };
        arg = arg.wrapping_add(1);
        if ch != str[i as usize] as c_char {
            break;
        }
        i -= 1;
    }
    if i < 0 {
        msg_putchar(c_int::from(b'\n'));
        for &ch in rs {
            msg_putchar(c_int::from(ch) - 3);
        }
    }
}

/// Output the string 'str' up to a NUL character.
/// Return the number of characters it takes on the screen.
///
/// If K_SPECIAL is encountered, then it is taken in conjunction with the
/// following character and shown as <F1>, <S-Up> etc.  Any other character
/// which is not printable shown in <> form.
/// If 'from' is true (lhs of a mapping), a space is shown as <Space>.
/// If a character is displayed in one of these special ways, is also
/// highlighted (its highlight name is '8' in the p_hl variable).
/// Otherwise characters are not highlighted.
/// This function is used to show mappings, where we want to see how to type
/// the character/string -- webb
///
/// @param from  true for LHS of a mapping
/// @param maxlen  screen columns, 0 for unlimited
///
/// # Safety
/// `strstart` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_outtrans_special(
    strstart: *const c_char,
    from: bool,
    maxlen: c_int,
) -> c_int {
    if strstart.is_null() {
        return 0; // Do nothing.
    }
    let mut str = strstart;
    let mut retval: c_int = 0;
    let hl_id = HLF_8;

    // SAFETY: `str` stays inside the NUL-terminated string.
    while unsafe { *str } != NUL {
        let mut text;
        // Leading and trailing spaces need to be displayed in <> form.
        // SAFETY: `str` is before the NUL, so `str[1]` is readable.
        if (str == strstart || unsafe { *str.wrapping_add(1) } == NUL)
            // SAFETY: as above.
            && unsafe { *str } == b' ' as c_char
        {
            text = c"<Space>".as_ptr();
            str = str.wrapping_add(1);
        } else {
            // SAFETY: `str` points into the NUL-terminated string; no keychord.
            text = unsafe { str2special(&mut str, from, TriState::kFalse, null_mut()) };
        }
        // SAFETY: `text` is NUL-terminated.
        if unsafe { *text } != NUL && unsafe { *text.wrapping_add(1) } == NUL {
            // single-byte character or illegal byte
            // SAFETY: `text` is readable.
            let c = unsafe { byte_at(text) };
            // SAFETY: the result is a static buffer.
            text = unsafe { sys::transchar_byte_buf(null(), c) };
        }
        // SAFETY: `text` is NUL-terminated.
        let len = unsafe { sys::mb_string2cells(text) };
        if maxlen > 0 && retval + len >= maxlen {
            break;
        }
        // Highlight special keys
        // SAFETY: `text` is NUL-terminated.
        let hl = if len > 1 && unsafe { sys::utfc_ptr2len(text) } <= 1 {
            hl_id
        } else {
            0
        };
        // SAFETY: `text` is NUL-terminated.
        unsafe { msg_puts_hl(text, hl, false) };
        retval += len;
    }
    retval
}

/// Convert string, replacing key codes with printables
///
/// Used for lhs or rhs of mappings.
///
/// @param[in]  str  String to convert.
/// @param[in]  replace_spaces  Convert spaces into `<Space>`, normally used for
///                             lhs of mapping and keytrans(), but not rhs.
/// @param[in]  replace_others  kTrue/kNone: Convert `<` into `<lt>`.
///                             kTrue: Convert `|` into `<Bar>`, `\` into `<Bslash>`.
///
/// @return [allocated] Converted string.
///
/// # Safety
/// `str` is NUL-terminated (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn str2special_save(
    str: *const c_char,
    replace_spaces: bool,
    replace_others: TriStateT,
) -> *mut c_char {
    debug_assert!(!str.is_null());
    // SAFETY: a zeroed garray_T is a valid argument for ga_init().
    let mut ga: garray_T = unsafe { core::mem::zeroed() };
    // SAFETY: `ga` is a local garray.
    unsafe { sys::ga_init(&mut ga, 1, 40) };

    let mut p = str;
    // SAFETY: `p` stays inside the NUL-terminated string.
    while unsafe { *p } != NUL {
        // SAFETY: `p` points into the NUL-terminated string.
        let sp = unsafe { str2special(&mut p, replace_spaces, replace_others, null_mut()) };
        // SAFETY: the result is NUL-terminated.
        unsafe { sys::ga_concat(&mut ga, sp) };
    }
    // SAFETY: `ga` is a local garray.
    unsafe { sys::ga_append(&mut ga, 0) };
    ga.ga_data.cast::<c_char>()
}

/// Convert string, replacing key codes with printables
///
/// Used for lhs or rhs of mappings.
///
/// @param[in]  str  String to convert.
/// @param[in]  replace_spaces  Convert spaces into `<Space>`, normally used for
///                             lhs of mapping and keytrans(), but not rhs.
/// @param[in]  replace_others  kTrue/kNone: Convert `<` into `<lt>`.
///                             kTrue: Convert `|` into `<Bar>`, `\` into `<Bslash>`.
///
/// @return [allocated] Converted string.
///
/// # Safety
/// `str` is NUL-terminated and `arena` is valid (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn str2special_arena(
    str: *const c_char,
    replace_spaces: bool,
    replace_others: TriStateT,
    arena: *mut sys::Arena,
) -> *mut c_char {
    debug_assert!(!str.is_null() && !arena.is_null());
    let mut p = str;
    let mut len: usize = 0;
    // SAFETY: `p` stays inside the NUL-terminated string.
    while unsafe { *p } != NUL {
        // SAFETY: `p` points into the string.
        let sp = unsafe { str2special(&mut p, replace_spaces, replace_others, null_mut()) };
        // SAFETY: the result is NUL-terminated.
        len += unsafe { strlen(sp) };
    }

    // SAFETY: `arena` is valid (caller contract).
    let buf = unsafe { sys::arena_alloc(arena, len + 1, false) }.cast::<c_char>();
    let mut pos: usize = 0;
    p = str;
    // SAFETY: as above.
    while unsafe { *p } != NUL {
        // SAFETY: as above.
        let s = unsafe { str2special(&mut p, replace_spaces, replace_others, null_mut()) };
        // SAFETY: `s` is NUL-terminated.
        let s_len = unsafe { strlen(s) };
        // SAFETY: the first pass counted these bytes, so they fit in `buf`.
        unsafe { core::ptr::copy_nonoverlapping(s, buf.wrapping_add(pos), s_len) };
        pos += s_len;
    }
    // SAFETY: `buf` has `len + 1` bytes and `pos == len`.
    unsafe { *buf.wrapping_add(pos) = NUL };
    buf
}

/// Convert character, replacing key with printable representation.
///
/// @param[in,out]  sp  String to convert. Is advanced to the next key code.
/// @param[in]  replace_spaces  Convert spaces into `<Space>`, normally used for
///                             lhs of mapping and keytrans(), but not rhs.
/// @param[in]  replace_others  kTrue/kNone: Convert `<` into `<lt>`.
///                             kTrue: Convert `|` into `<Bar>`, `\` into `<Bslash>`.
/// @param[out]  data  If non-NULL, gets structured info about the key chord.
///
/// @return Converted key code, in a static buffer. Buffer is always one and the
///         same, so save converted string somewhere before running str2special
///         for the second time.
///         On illegal byte return a string with only that byte.
///
/// # Safety
/// `*sp` points into a NUL-terminated string (FUNC_ATTR_NONNULL_ARG(1));
/// `data` is NULL or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn str2special(
    sp: *mut *const c_char,
    replace_spaces: bool,
    replace_others: TriStateT,
    data: *mut keychord,
) -> *const c_char {
    debug_assert!(!sp.is_null());
    let buf = (&raw mut STR2SPECIAL_BUF).cast::<c_char>();

    {
        // Try to un-escape a multi-byte character.  Return the un-escaped
        // string if it is a multi-byte character.
        // SAFETY: `*sp` points into a NUL-terminated string.
        let p = unsafe { sys::mb_unescape(sp) };
        if !p.is_null() {
            if !data.is_null() {
                // SAFETY: `p` is NUL-terminated.
                let size = unsafe { strlen(p) };
                // SAFETY: `data` is valid.
                unsafe { (*data).mods = 0 };
                // SAFETY: as above.
                unsafe {
                    (*data).key = NvimString {
                        data: p.cast_mut(),
                        size,
                    }
                };
                // SAFETY: as above.
                unsafe { (*data).key_alt = string_init() };
            }

            return p;
        }
    }

    // SAFETY: `sp` is valid.
    let mut str = unsafe { *sp };
    // SAFETY: `str` points into a NUL-terminated string.
    let mut c = unsafe { byte_at(str) };
    let mut modifiers: c_int = 0;
    let mut special = false;
    // SAFETY: each byte is read only after the previous one was not NUL.
    if c == K_SPECIAL
        // SAFETY: as above.
        && unsafe { *str.wrapping_add(1) } != NUL
        // SAFETY: as above.
        && unsafe { *str.wrapping_add(2) } != NUL
    {
        // SAFETY: as above.
        if unsafe { byte_at(str.wrapping_add(1)) } == KS_MODIFIER {
            // SAFETY: as above.
            modifiers = unsafe { byte_at(str.wrapping_add(2)) };
            str = str.wrapping_add(3);
            // SAFETY: `str[2]` was not NUL, so `str` is still in the string.
            c = unsafe { byte_at(str) };
        }
        // SAFETY: as above.
        if c == K_SPECIAL
            // SAFETY: as above.
            && unsafe { *str.wrapping_add(1) } != NUL
            // SAFETY: as above.
            && unsafe { *str.wrapping_add(2) } != NUL
        {
            // SAFETY: as above.
            let a = unsafe { byte_at(str.wrapping_add(1)) };
            // SAFETY: as above.
            let b = unsafe { byte_at(str.wrapping_add(2)) };
            // TO_SPECIAL(a, b)
            c = if a == KS_SPECIAL {
                K_SPECIAL
            } else if a == KS_ZERO {
                K_ZERO
            } else {
                -(a + (b << 8))
            };
            str = str.wrapping_add(2);
        }
        if c < 0 || modifiers != 0 {
            // Special key.
            special = true;
        }
    }

    if c >= 0 && nvim_sys::mbyte::byte2len(c as u8) > 1 {
        // SAFETY: `sp` is valid.
        unsafe { *sp = str };
        // Try to un-escape a multi-byte character after modifiers.
        // SAFETY: `*sp` points into a NUL-terminated string.
        let p = unsafe { sys::mb_unescape(sp) };
        if !p.is_null() {
            // Since 'special' is true the multi-byte character 'c' will be
            // processed by get_special_key_name().
            // SAFETY: `p` is a NUL-terminated character.
            c = unsafe { sys::utf_ptr2char(p) };
        } else {
            // illegal byte
            // SAFETY: `sp` is valid.
            unsafe { *sp = str.wrapping_add(1) };
        }
    } else {
        // single-byte character, NUL or illegal byte
        // SAFETY: `str` is readable.
        let at_nul = unsafe { *str } == NUL;
        // SAFETY: `sp` is valid.
        unsafe { *sp = str.wrapping_add(if at_nul { 0 } else { 1 }) };
    }

    // Make special keys and C0 control characters in <> form, also <M-Space>.
    if special
        || c < c_int::from(b' ')
        || (replace_spaces && c == c_int::from(b' '))
        || (replace_others != TriState::kFalse && c == c_int::from(b'<'))
        || (replace_others == TriState::kTrue
            && (c == c_int::from(b'|') || c == c_int::from(b'\\')))
    {
        // SAFETY: `data` is NULL or valid; the result is a static buffer.
        return unsafe { sys::get_special_key(c, modifiers, data) };
    }

    if !data.is_null() {
        // SAFETY: `data` is valid (caller contract); `buf` is the static
        // buffer. Each block below writes one field of `*data`.
        unsafe { (*data).mods = 0 };
        if c_int::from(b'A') <= c && c <= c_int::from(b'Z') {
            // SAFETY: as above.
            unsafe { (*data).key_mem = (c as c_char).wrapping_add(32) };
            // SAFETY: as above.
            let key_mem = unsafe { &raw mut (*data).key_mem };
            // SAFETY: as above.
            unsafe {
                (*data).key = NvimString {
                    data: key_mem,
                    size: 1,
                }
            };
            // SAFETY: as above.
            unsafe { (*data).mods |= MOD_MASK_SHIFT };
            // SAFETY: as above.
            unsafe { (*data).key_alt = NvimString { data: buf, size: 1 } };
        } else {
            // SAFETY: as above.
            unsafe { (*data).key = NvimString { data: buf, size: 1 } };
            // SAFETY: as above.
            unsafe { (*data).key_alt = string_init() };
        }
    }

    // SAFETY: the static buffer has 7 bytes.
    unsafe { *buf = c as c_char };
    // SAFETY: as above.
    unsafe { *buf.wrapping_add(1) = NUL };
    buf
}

/// Convert string, replacing key codes with printables
///
/// @param[in]  str  String to convert.
/// @param[out]  buf  Buffer to save results to.
/// @param[in]  len  Buffer length.
///
/// # Safety
/// `sp` is NUL-terminated; `buf` has `len` writable bytes, `len >= 1`
/// (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn str2specialbuf(sp: *const c_char, buf: *mut c_char, len: usize) {
    debug_assert!(!sp.is_null() && !buf.is_null());
    let mut sp = sp;
    let mut buf = buf;
    let mut len = len;
    // SAFETY: `sp` stays inside its NUL-terminated string.
    while unsafe { *sp } != NUL {
        // SAFETY: as above; the result is NUL-terminated.
        let s = unsafe { str2special(&mut sp, false, TriState::kFalse, null_mut()) };
        // SAFETY: as above.
        let s_len = unsafe { strlen(s) };
        if len <= s_len {
            break;
        }
        // SAFETY: `len > s_len`, so the bytes fit in `buf`.
        unsafe { core::ptr::copy_nonoverlapping(s, buf, s_len) };
        buf = buf.wrapping_add(s_len);
        len -= s_len;
    }
    // SAFETY: at least one byte is left in `buf`.
    unsafe { *buf = NUL };
}

/// print line for :print or :list command
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_prt_line(s: *const c_char, list: bool) {
    let mut s = s;
    let mut list = list;
    let mut col: c_int = 0;
    let mut n_extra: c_int = 0;
    let mut sc_extra: schar_T = 0;
    let mut sc_final: schar_T = 0;
    let mut p_extra: *const c_char = null(); // init to make SASC shut up. ASCII only!
    let mut hl_id: c_int = 0;
    let mut lead: *const c_char = null();
    let mut in_multispace = false;
    let mut multispace_pos: usize = 0;
    let mut trail: *const c_char = null();

    if cur_w_p_list() {
        list = true;
    }

    if list {
        // find start of trailing whitespace
        if lcs!(trail) != 0 {
            // SAFETY: `s` is NUL-terminated.
            trail = s.wrapping_add(unsafe { strlen(s) });
            // SAFETY: `trail > s`, so `trail[-1]` is inside the string.
            while trail > s
                // SAFETY: as above.
                && nvim_sys::ascii::ascii_iswhite(unsafe { c_int::from(*trail.wrapping_sub(1)) })
            {
                trail = trail.wrapping_sub(1);
            }
        }
        // find end of leading whitespace
        if lcs!(lead) != 0 || !lcs!(leadmultispace).is_null() || lcs!(leadtab1) != 0 {
            lead = s;
            // SAFETY: `lead` stays inside the NUL-terminated string.
            while nvim_sys::ascii::ascii_iswhite(unsafe { c_int::from(*lead) }) {
                lead = lead.wrapping_add(1);
            }
            // in a line full of spaces all of them are treated as trailing
            // SAFETY: as above.
            if unsafe { *lead } == NUL {
                lead = null();
            }
        }
    }

    // output a space for an empty line, otherwise the line will be overwritten
    // SAFETY: `s` is NUL-terminated.
    if unsafe { *s } == NUL && !(list && lcs!(eol) != 0) {
        msg_putchar(c_int::from(b' '));
    }

    while !got_int() {
        let sc: schar_T;
        if n_extra > 0 {
            n_extra -= 1;
            if n_extra == 0 && sc_final != 0 {
                sc = sc_final;
            } else if sc_extra != 0 {
                sc = sc_extra;
            } else {
                assert!(!p_extra.is_null());
                // SAFETY: `p_extra` points into a NUL-terminated buffer with
                // `n_extra` more bytes.
                sc = schar_from_ascii(unsafe { byte_at(p_extra) });
                p_extra = p_extra.wrapping_add(1);
            }
        } else {
            // SAFETY: `s` points into the NUL-terminated string.
            let l = unsafe { sys::utfc_ptr2len(s) };
            if l > 1 {
                // SAFETY: the character's bytes are readable.
                col += unsafe { sys::utf_ptr2cells(s) };
                let mut buf = [0 as c_char; MB_MAXBYTES + 1];
                if l as usize >= MB_MAXBYTES {
                    // SAFETY: `buf` has room for "?" and the NUL.
                    unsafe { sys::xstrlcpy(buf.as_mut_ptr(), c"?".as_ptr(), buf.len()) };
                } else if lcs!(nbsp) != 0
                && list
                // SAFETY: the character's bytes are readable.
                && (unsafe { sys::utf_ptr2char(s) } == 160 || unsafe { sys::utf_ptr2char(s) } == 0x202f)
                {
                    let nbsp = lcs!(nbsp);
                    // SAFETY: `buf` has room for any schar_T.
                    unsafe { sys::schar_get(buf.as_mut_ptr(), nbsp) };
                } else {
                    // SAFETY: `l < MB_MAXBYTES`, so the bytes and the NUL fit.
                    unsafe { core::ptr::copy(s, buf.as_mut_ptr(), l as usize) };
                    buf[l as usize] = NUL;
                }
                // SAFETY: `buf` is NUL-terminated.
                unsafe { msg_puts(buf.as_ptr()) };
                s = s.wrapping_add(l as usize);
                continue;
            }
            hl_id = 0;
            // SAFETY: `s` points into the NUL-terminated string.
            let c = unsafe { byte_at(s) };
            s = s.wrapping_add(1);
            if c >= 0x80 {
                // Illegal byte
                // SAFETY: a character width query.
                col += unsafe { sys::utf_char2cells(c) };
                msg_putchar(c);
                continue;
            }
            sc_extra = 0;
            sc_final = 0;
            if list {
                // SAFETY: `s` is at most one past the NUL.
                let at_s = || unsafe { *s };
                // SAFETY: `s[-2]` is read only when `col > 0`, i.e. after at
                // least two bytes.
                let before = || unsafe { *s.wrapping_sub(2) };
                in_multispace = c == c_int::from(b' ')
                    && (at_s() == b' ' as c_char || (col > 0 && before() == b' ' as c_char));
                if !in_multispace {
                    multispace_pos = 0;
                }
            }
            let n;
            if c == TAB && (!list || lcs!(tab1) != 0) {
                let buf = g!(curbuf).cast::<c_void>().cast_const();
                // SAFETY: `curbuf` is valid; its 'tabstop'.
                let ts = unsafe { *field::<sys::OptInt>(buf, mo::NVIM_MSG_BUF_B_P_TS_OFFSET) };
                // SAFETY: as above; its 'vartabstop' array.
                let vts = unsafe {
                    *field::<*const sys::colnr_T>(buf, mo::NVIM_MSG_BUF_B_P_VTS_ARRAY_OFFSET)
                };
                // tab amount depends on current column
                // SAFETY: `vts` is NULL or the buffer's 'vartabstop' array.
                n_extra = unsafe { sys::tabstop_padding(col, ts, vts) } - 1;
                if !list {
                    sc = schar_from_ascii(c_int::from(b' '));
                    sc_extra = schar_from_ascii(c_int::from(b' '));
                } else {
                    let mut lcs_tab1 = lcs!(tab1);
                    let mut lcs_tab2 = lcs!(tab2);
                    let mut lcs_tab3 = lcs!(tab3);
                    // check if leadtab is set in 'listchars'
                    if !lead.is_null() && s <= lead && lcs!(leadtab1) != 0 {
                        lcs_tab1 = lcs!(leadtab1);
                        lcs_tab2 = lcs!(leadtab2);
                        lcs_tab3 = lcs!(leadtab3);
                    }
                    sc = if n_extra == 0 && lcs_tab3 != 0 {
                        lcs_tab3
                    } else {
                        lcs_tab1
                    };
                    sc_extra = lcs_tab2;
                    sc_final = lcs_tab3;
                    hl_id = HLF_0;
                }
            } else if c == 0 && list && lcs!(eol) != 0 {
                p_extra = c"".as_ptr();
                n_extra = 1;
                sc = lcs!(eol);
                hl_id = HLF_AT;
                s = s.wrapping_sub(1);
            } else if c != 0 && {
                n = nvim_sys::mbyte::ascii2cells(c);
                n > 1
            } {
                n_extra = n - 1;
                // SAFETY: transchar_byte_buf() returns its static buffer with
                // `n` characters.
                p_extra = unsafe { sys::transchar_byte_buf(null(), c) };
                // SAFETY: as above.
                sc = schar_from_ascii(c_int::from(unsafe { *p_extra }));
                p_extra = p_extra.wrapping_add(1);
                // Use special coloring to be able to distinguish <hex> from
                // the same in plain text.
                hl_id = HLF_0;
            } else if c == c_int::from(b' ') {
                if !lead.is_null() && s <= lead && in_multispace && !lcs!(leadmultispace).is_null()
                {
                    let lms = lcs!(leadmultispace);
                    // SAFETY: 'listchars' leadmultispace is a 0-terminated
                    // array and `multispace_pos` is inside it.
                    sc = unsafe { *lms.wrapping_add(multispace_pos) };
                    multispace_pos += 1;
                    let lms = lcs!(leadmultispace);
                    // SAFETY: as above.
                    if unsafe { *lms.wrapping_add(multispace_pos) } == 0 {
                        multispace_pos = 0;
                    }
                    hl_id = HLF_0;
                } else if !lead.is_null() && s <= lead && lcs!(lead) != 0 {
                    sc = lcs!(lead);
                    hl_id = HLF_0;
                } else if !trail.is_null() && s > trail {
                    sc = lcs!(trail);
                    hl_id = HLF_0;
                } else if in_multispace && !lcs!(multispace).is_null() {
                    let ms = lcs!(multispace);
                    // SAFETY: 'listchars' multispace is a 0-terminated array
                    // and `multispace_pos` is inside it.
                    sc = unsafe { *ms.wrapping_add(multispace_pos) };
                    multispace_pos += 1;
                    let ms = lcs!(multispace);
                    // SAFETY: as above.
                    if unsafe { *ms.wrapping_add(multispace_pos) } == 0 {
                        multispace_pos = 0;
                    }
                    hl_id = HLF_0;
                } else if list && lcs!(space) != 0 {
                    sc = lcs!(space);
                    hl_id = HLF_0;
                } else {
                    sc = schar_from_ascii(c_int::from(b' ')); // SPACE!
                }
            } else {
                sc = schar_from_ascii(c);
            }
        }

        if sc == 0 {
            break;
        }

        // TODO(bfredl): this is such baloney. need msg_put_schar
        let mut buf = [0 as c_char; MAX_SCHAR_SIZE];
        // SAFETY: `buf` has room for any schar_T.
        unsafe { sys::schar_get(buf.as_mut_ptr(), sc) };
        // SAFETY: schar_get() NUL-terminated `buf`.
        unsafe { msg_puts_hl(buf.as_ptr(), hl_id, false) };
        col += 1;
    }
    msg_clr_eos();
}

/// Output a string to the screen at position msg_row, msg_col.
/// Update msg_row and msg_col for the next message.
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_puts(s: *const c_char) {
    // SAFETY: `s` is NUL-terminated.
    unsafe { msg_puts_hl(s, 0, false) };
}

/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_puts_title(s: *const c_char) {
    // SAFETY: `s` is NUL-terminated.
    let skip = ui_has_messages() && unsafe { *s } == b'\n' as c_char;
    let s = s.wrapping_add(usize::from(skip));
    // SAFETY: `s` is still inside the NUL-terminated string.
    unsafe { msg_puts_hl(s, HLF_T, false) };
}

/// Show a message in such a way that it always fits in the line.  Cut out a
/// part in the middle and replace it with "..." when necessary.
/// Does not handle multi-byte characters!
///
/// # Safety
/// `longstr` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_outtrans_long(longstr: *const c_char, hl_id: c_int) {
    // SAFETY: `longstr` is NUL-terminated.
    let len = unsafe { strlen(longstr) } as c_int;
    let mut slen = len;
    let room = g!(Columns) - g!(msg_col);
    if !ui_has_messages() && len > room && room >= 20 {
        slen = (room - 3) / 2;
        // SAFETY: `slen < len`, inside the string.
        unsafe { msg_outtrans_len(longstr, slen, hl_id, false) };
        // SAFETY: a NUL-terminated literal.
        unsafe { msg_puts_hl(c"...".as_ptr(), HLF_8, false) };
    }
    // SAFETY: the last `slen` bytes of the string.
    unsafe {
        msg_outtrans_len(
            longstr.wrapping_offset((len - slen) as isize),
            slen,
            hl_id,
            false,
        )
    };
}

/// Basic function for writing a message with highlight id.
///
/// # Safety
/// `s` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_puts_hl(s: *const c_char, hl_id: c_int, hist: bool) {
    // SAFETY: `s` is NUL-terminated.
    unsafe { msg_puts_len(s, -1, hl_id, hist) };
}

/// Write a message with highlight id.
///
/// @param[in]  str  NUL-terminated message string.
/// @param[in]  len  Length of the string or -1.
/// @param[in]  hl_id  Highlight id.
///
/// # Safety
/// `str` is NUL-terminated or has `len` readable bytes without a NUL, and a
/// readable first byte (FUNC_ATTR_NONNULL_ALL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msg_puts_len(str: *const c_char, len: isize, hl_id: c_int, hist: bool) {
    debug_assert!(!str.is_null());
    assert!(
        len < 0
            // SAFETY: `str` has `len` readable bytes.
            || !unsafe { core::slice::from_raw_parts(str.cast::<u8>(), len as usize) }.contains(&0)
    );
    // If redirection is on, also write to the redirection file.
    // SAFETY: caller contract on `str` and `len`.
    unsafe { redir_write(str, len) };

    // Don't print anything when using ":silent cmd" or empty message.
    // SAFETY: the first byte is readable.
    let empty = unsafe { *str } == NUL;
    if g!(msg_silent) != 0 || empty {
        // An empty chunk of a non-empty message is not an "empty" message.
        if empty && ui_has_messages() && !msg_ext_pending() {
            msg_ext_no_fast();
            let save_kind = l!(MSG_EXT_KIND); // In case the ui code emits a different msg kind.
            // SAFETY: a NUL-terminated literal.
            let kind = unsafe { cstr_as_string(c"empty".as_ptr()) };
            // SAFETY: the other arguments are empty values.
            unsafe {
                sys::ui_call_msg_show(
                    kind,
                    array_init(),
                    false,
                    false,
                    false,
                    integer_obj(-1),
                    string_init(),
                )
            };
            lset!(MSG_EXT_KIND, save_kind);
            set!(cmdline_was_last_drawn, false);
        }
        return;
    }

    if hist {
        // SAFETY: caller contract on `str` and `len`.
        unsafe { msg_hist_add(str, len as c_int, hl_id) };
    }

    // When writing something to the screen after it has scrolled, requires a
    // wait-return prompt later.  Needed when scrolling, resetting
    // need_wait_return after some prompt, and then outputting something
    // without scrolling
    // Not needed when only using CR to move the cursor.
    let overflow = !ui_has_messages() && g!(msg_scrolled) > if g!(p_ch) == 0 { 1 } else { 0 };

    // SAFETY: `str` is NUL-terminated or longer than "\r"'s first byte
    // differs; strcmp() stops at the first difference.
    if overflow && !g!(msg_scrolled_ign) && unsafe { strcmp(str, c"\r".as_ptr()) } != 0 {
        set!(need_wait_return, true);
    }
    set!(msg_didany, true); // remember that something was outputted

    // If there is no valid screen, use fprintf so we can see error messages.
    // If termcap is not active, we may be writing in an alternate console
    // window, cursor positioning may not work correctly (window size may be
    // different, e.g. for Win32 console) or we just don't know where the
    // cursor is.
    if msg_use_printf() != 0 && !l!(MSG_SPECIAL_CASE_FOR_LUA_PRINT) {
        let saved_msg_col = g!(msg_col);
        // SAFETY: caller contract on `str` and `len`.
        unsafe { msg_puts_printf(str, len) };
        if g!(headless_mode) {
            set!(msg_col, saved_msg_col);
        }
    }
    let default_chars = read_static((&raw mut sys::default_grid).cast_const()).chars;
    if msg_use_printf() == 0 || (g!(headless_mode) && !default_chars.is_null()) {
        // SAFETY: caller contract on `str` and `len`.
        unsafe { msg_puts_display(str, len as c_int, hl_id, 0) };
    }

    set!(need_fileinfo, false);
}

/// Whether the current ext message has chunks not yet flushed.
fn msg_ext_pending() -> bool {
    let chunks = l!(MSG_EXT_CHUNKS);
    // SAFETY: `chunks` is NULL or the module's live chunk array.
    l!(MSG_EXT_LAST_ATTR) != -1 || (!chunks.is_null() && unsafe { (*chunks).size } > 0)
}

fn msg_ext_emit_chunk() {
    if l!(MSG_EXT_CHUNKS).is_null() {
        msg_ext_init_chunks();
    }
    // Color was changed or a message flushed, end current chunk.
    if l!(MSG_EXT_LAST_ATTR) == -1 {
        return; // no chunk
    }
    let mut chunk = array_init();
    kv_push(
        &mut chunk,
        integer_obj(Integer::from(l!(MSG_EXT_LAST_ATTR))),
    );
    lset!(MSG_EXT_LAST_ATTR, -1);
    // SAFETY: the module's chunk garray; its memory moves into the String.
    let text = unsafe { sys::ga_take_string(&raw mut MSG_EXT_LAST_CHUNK) };
    kv_push(&mut chunk, string_obj(text));
    kv_push(
        &mut chunk,
        integer_obj(Integer::from(l!(MSG_EXT_LAST_HL_ID))),
    );
    let chunks = l!(MSG_EXT_CHUNKS);
    // SAFETY: `chunks` is the module's live chunk array (allocated above).
    kv_push(unsafe { &mut *chunks }, array_obj(chunk));
}

/// `p - base` as C's `(int)(p - base)`, for pointers that may not be in the
/// same object (C computes it anyway, e.g. after jumping to
/// `confirm_buttons`).
fn ptr_diff(p: *const c_char, base: *const c_char) -> isize {
    (p as isize).wrapping_sub(base as isize)
}

/// The display part of msg_puts_len().
/// May be called recursively to display scroll-back text.
///
/// # Safety
/// `str` is NUL-terminated, or has `maxlen` readable bytes.
unsafe fn msg_puts_display(str: *const c_char, maxlen: c_int, hl_id: c_int, recurse: c_int) {
    let mut s = str;
    let mut sb_str = str;
    let mut sb_col = g!(msg_col);
    let attr = if hl_id != 0 {
        // SAFETY: a highlight id lookup, no pointers.
        unsafe { sys::syn_id2attr(hl_id) }
    } else {
        0
    };

    set!(did_wait_return, false);

    if ui_has_messages() {
        if attr != l!(MSG_EXT_LAST_ATTR) {
            msg_ext_emit_chunk();
            lset!(MSG_EXT_LAST_ATTR, attr);
            lset!(MSG_EXT_LAST_HL_ID, hl_id);
        }
        // Concat pieces with the same highlight
        let len = if maxlen < 0 {
            // SAFETY: `str` is NUL-terminated.
            unsafe { strlen(str) }
        } else {
            // SAFETY: `str` has `maxlen` readable bytes or a NUL before.
            unsafe { strnlen(str, maxlen as usize) }
        };
        // SAFETY: the module's chunk garray; `str` has `len` bytes.
        unsafe { sys::ga_concat_len(&raw mut MSG_EXT_LAST_CHUNK, str, len) };

        // Find last newline in the message and calculate the current message column
        // SAFETY: `str` has `len` bytes.
        let lastline = unsafe { sys::xmemrchr(str.cast::<c_void>(), b'\n', len) }.cast::<c_char>();
        let p = if lastline.is_null() {
            str
        } else {
            lastline.cast_const().wrapping_add(1)
        };
        // SAFETY: [p, str + len) is inside the string.
        let col = unsafe { sys::mb_string2cells_len(p, len - (p as usize - str as usize)) };
        set!(
            msg_col,
            if lastline.is_null() { g!(msg_col) } else { 0 } + col
        );

        return;
    }

    let print_attr = hl_combine(hl_attr(HLF_MSG), attr);
    msg_grid_validate();

    set!(cmdline_was_last_drawn, g!(redrawing_cmdline));

    let mut msg_row_pending: c_int = -1;

    loop {
        if g!(msg_col) >= g!(Columns) {
            if g!(p_more) != 0 && recurse == 0 {
                // Store text for scrolling back.
                store_sb_text(&mut sb_str, s, hl_id, &mut sb_col, 1);
            }
            if g!(msg_no_more) && g!(lines_left) == 0 {
                break;
            }

            set!(msg_col, 0);
            set!(msg_row, g!(msg_row) + 1);
            set!(msg_didout, false);
        }

        if g!(msg_row) >= g!(Rows) {
            set!(msg_row, g!(Rows) - 1);

            // When no more prompt and no more room, truncate here
            if g!(msg_no_more) && g!(lines_left) == 0 {
                break;
            }

            if recurse == 0 {
                if msg_row_pending >= 0 {
                    msg_line_flush();
                    msg_row_pending = -1;
                }

                // Scroll the screen up one line.
                msg_scroll_up(true, false);

                inc_msg_scrolled();
                set!(need_wait_return, true); // may need wait_return() in main()
                set!(redraw_cmdline, true);
                if g!(cmdline_row) > 0 {
                    set!(cmdline_row, g!(cmdline_row) - 1);
                }

                // If screen is completely filled and 'more' is set then wait
                // for a character.
                if g!(lines_left) > 0 {
                    set!(lines_left, g!(lines_left) - 1);
                }

                if g!(p_more) != 0
                    && g!(lines_left) == 0
                    && g!(State) != MODE_HITRETURN
                    && !g!(msg_no_more)
                {
                    if do_more_prompt(0) {
                        s = g!(confirm_buttons);
                    }
                    if g!(quit_more) {
                        return;
                    }
                }
            }
        }

        // SAFETY: `s` is inside the string (or `confirm_buttons`) and before
        // its end, so it is readable.
        if !((maxlen < 0 || (ptr_diff(s, str) as c_int) < maxlen) && unsafe { *s } != NUL) {
            break;
        }

        // SAFETY: as above.
        let b = unsafe { byte_at(s) };
        if g!(msg_row) != msg_row_pending && (b >= 0x20 || b == TAB) {
            // TODO(bfredl): this logic is messier that it has to be. What
            // messages really want is its own private linebuf_char buffer.
            if msg_row_pending >= 0 {
                msg_line_flush();
            }
            // SAFETY: `msg_grid_adj` is the C-owned message grid view.
            unsafe { sys::grid_line_start(msg_grid_adj_ptr(), g!(msg_row)) };
            msg_row_pending = g!(msg_row);
        }

        if b >= 0x20 {
            // printable char
            // SAFETY: `s` is readable up to its character's end.
            let mut cw = unsafe { sys::utf_ptr2cells(s) };
            // avoid including composing chars after the end
            let l = if maxlen >= 0 {
                let rest = ptr_diff(str.wrapping_offset(maxlen as isize), s) as c_int;
                // SAFETY: `s` has `rest` readable bytes.
                unsafe { sys::utfc_ptr2len_len(s, rest) }
            } else {
                // SAFETY: `s` points into a NUL-terminated string.
                unsafe { sys::utfc_ptr2len(s) }
            };

            if cw > 1 && g!(msg_col) == g!(Columns) - 1 {
                // Doesn't fit, print a highlighted '>' to fill it up.
                // SAFETY: a one-byte literal.
                unsafe { grid_line_puts(g!(msg_col), c">".as_ptr(), 1, hl_attr(HLF_AT)) };
                cw = 1;
            } else {
                // SAFETY: `s` has `l` readable bytes.
                unsafe { grid_line_puts(g!(msg_col), s, l, print_attr) };
                s = s.wrapping_add(l as usize);
            }
            set!(msg_didout, true); // remember that line is not empty
            set!(msg_col, g!(msg_col) + cw);
        } else {
            let c = b;
            s = s.wrapping_add(1);
            if c == NL {
                // go to next line
                set!(msg_didout, false); // remember that line is empty
                set!(msg_col, 0);
                set!(msg_row, g!(msg_row) + 1);
                if g!(p_more) != 0 && recurse == 0 {
                    // Store text for scrolling back.
                    store_sb_text(&mut sb_str, s, hl_id, &mut sb_col, 1);
                }
            } else if c == CAR {
                // go to column 0
                set!(msg_col, 0);
            } else if c == BS {
                // go to previous char
                if g!(msg_col) != 0 {
                    set!(msg_col, g!(msg_col) - 1);
                }
            } else if c == TAB {
                // translate Tab into spaces
                loop {
                    // SAFETY: a one-byte literal.
                    unsafe { grid_line_puts(g!(msg_col), c" ".as_ptr(), 1, print_attr) };
                    set!(msg_col, g!(msg_col) + 1);

                    if g!(msg_col) == g!(Columns) {
                        break;
                    }
                    if g!(msg_col) & 7 == 0 {
                        break;
                    }
                }
            } else if c == BELL {
                // beep (from ":sh")
                // SAFETY: a beep, no pointers.
                unsafe { sys::vim_beep(BO_FLAG_SHELL) };
            }
        }
    }

    if msg_row_pending >= 0 {
        msg_line_flush();
    }
    msg_cursor_goto(g!(msg_row), g!(msg_col));

    if g!(p_more) != 0 && recurse == 0 {
        store_sb_text(&mut sb_str, s, hl_id, &mut sb_col, 0);
    }

    msg_check();
}

/// `hl_combine_attr(a, b)`
fn hl_combine(a: c_int, b: c_int) -> c_int {
    // SAFETY: attribute lookup, no pointers.
    unsafe { sys::hl_combine_attr(a, b) }
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_line_flush() {
    if g!(cmdmsg_rl) {
        // SAFETY: no pointers.
        unsafe { sys::grid_line_mirror(mg!(cols)) };
    }
    // SAFETY: no pointers.
    unsafe { sys::grid_line_flush_if_valid_row() };
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_cursor_goto(row: c_int, col: c_int) {
    let mut row = row;
    let mut col = col;
    if g!(cmdmsg_rl) {
        col = g!(Columns) - 1 - col;
    }
    // SAFETY: `msg_grid_adj` is the C-owned grid view; row and col are locals.
    let grid = unsafe { sys::grid_adjust(msg_grid_adj_ptr(), &mut row, &mut col) };
    // SAFETY: grid_adjust() returns a live grid.
    let handle = unsafe { (*grid).handle };
    // SAFETY: integers only.
    unsafe { sys::ui_grid_cursor_goto(handle, row, col) };
}

/// @return  true when ":filter pattern" was used and "msg" does not match
///          "pattern".
///
/// # Safety
/// `msg` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn message_filtered(msg: *const c_char) -> bool {
    let cmdmod = &raw mut sys::cmdmod;
    // SAFETY: `cmdmod` is a C-owned global struct; one field is read.
    if unsafe { (*cmdmod).cmod_filter_regmatch.regprog }.is_null() {
        return false;
    }

    // SAFETY: the regmatch lives in the global.
    let regmatch = unsafe { &raw mut (*cmdmod).cmod_filter_regmatch };
    // SAFETY: `msg` is NUL-terminated.
    let is_match = unsafe { sys::vim_regexec(regmatch, msg, 0) };
    // SAFETY: as above, re-read after the call.
    if unsafe { (*cmdmod).cmod_filter_force } {
        is_match
    } else {
        !is_match
    }
}

/// including horizontal separator
#[unsafe(no_mangle)]
pub extern "C" fn msg_scrollsize() -> c_int {
    let p_ch = g!(p_ch);
    g!(msg_scrolled)
        + p_ch as c_int
        + if p_ch > 0 || g!(msg_scrolled) > 1 {
            1
        } else {
            0
        }
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_do_throttle() -> bool {
    msg_use_grid() && (g!(rdb_flags) & RDB_FLAG_NOTHROTTLE) == 0
}

/// Scroll the screen up one line for displaying the next message line.
#[unsafe(no_mangle)]
pub extern "C" fn msg_scroll_up(may_throttle: bool, zerocmd: bool) {
    if may_throttle && msg_do_throttle() {
        mgset!(throttled, true);
    }
    set!(msg_did_scroll, true);
    if g!(msg_grid_pos) > 0 {
        msg_grid_set_pos(g!(msg_grid_pos) - 1, !zerocmd);

        // When displaying the first line with cmdheight=0, we need to draw over
        // the existing last line of the screen.
        if zerocmd && !mg!(chars).is_null() {
            // SAFETY: the grid is allocated, so its first line offset exists.
            let off = unsafe { *mg!(line_offset) };
            // SAFETY: `msg_grid` is the C-owned message grid.
            unsafe { sys::grid_clear_line(msg_grid_ptr(), off, mg!(cols), false) };
        }
    } else {
        // SAFETY: `msg_grid` is the C-owned message grid.
        unsafe { sys::grid_del_lines(msg_grid_ptr(), 0, 1, mg!(rows), 0, mg!(cols)) };
        let dirty = mg!(dirty_col);
        let rows = mg!(rows);
        // SAFETY: `dirty_col` has `rows` entries.
        unsafe { core::ptr::copy(dirty.wrapping_add(1), dirty, (rows - 1) as usize) };
        // SAFETY: as above.
        unsafe { *dirty.wrapping_add((rows - 1) as usize) = 0 };
    }

    grid_clear_adj(g!(Rows) - 1, g!(Rows), 0, g!(Columns), hl_attr(HLF_MSG));
}

/// Send throttled message output to UI clients
///
/// The way message.c uses the grid_xx family of functions is quite inefficient
/// relative to the "gridline" UI protocol used by TUI and modern clients.
/// For instance scrolling is done one line at a time. By throttling drawing
/// on the message grid, we can coalesce scrolling to a single grid_scroll
/// per screen update.
///
/// NB: The bookkeeping is quite messy, and rests on a bunch of poorly
/// documented assumptions. For instance that the message area always grows
/// while being throttled, messages are only being output on the last line
/// etc.
///
/// Probably message scrollback storage should be reimplemented as a
/// file_buffer, and message scrolling in TUI be reimplemented as a modal
/// floating window. Then we get throttling "for free" using standard
/// redraw_later code paths.
#[unsafe(no_mangle)]
pub extern "C" fn msg_scroll_flush() {
    if mg!(throttled) {
        mgset!(throttled, false);
        let pos_delta = l!(MSG_GRID_POS_AT_FLUSH) - g!(msg_grid_pos);
        assert!(pos_delta >= 0);
        let delta = (g!(msg_scrolled) - g!(msg_scrolled_at_flush)).min(mg!(rows));

        if pos_delta > 0 {
            ui_ext_msg_set_pos(g!(msg_grid_pos), true);
        }

        let to_scroll = delta - pos_delta - g!(msg_grid_scroll_discount);
        assert!(to_scroll >= 0);

        // TODO(bfredl): msg_grid_pos should be 0 already when starting scrolling
        // but this sometimes fails in "headless" message printing.
        if to_scroll > 0 && g!(msg_grid_pos) == 0 {
            let handle = mg!(handle);
            // SAFETY: integers only.
            unsafe {
                sys::ui_call_grid_scroll(
                    Integer::from(handle),
                    0,
                    Integer::from(g!(Rows)),
                    0,
                    Integer::from(g!(Columns)),
                    Integer::from(to_scroll),
                    0,
                )
            };
        }

        let mut i = (g!(Rows) - delta.max(1)).max(0);
        while i < g!(Rows) {
            let row = i - g!(msg_grid_pos);
            assert!(row >= 0);
            // SAFETY: `dirty_col` has an entry for every grid row.
            let dirty = unsafe { *mg!(dirty_col).wrapping_add(row as usize) };
            // SAFETY: `msg_grid` is the C-owned message grid.
            unsafe {
                sys::ui_line(
                    msg_grid_ptr(),
                    row,
                    false,
                    0,
                    dirty,
                    mg!(cols),
                    hl_attr(HLF_MSG),
                    false,
                )
            };
            // SAFETY: as above.
            unsafe { *mg!(dirty_col).wrapping_add(row as usize) = 0 };
            i += 1;
        }
    }
    set!(msg_scrolled_at_flush, g!(msg_scrolled));
    set!(msg_grid_scroll_discount, 0);
    lset!(MSG_GRID_POS_AT_FLUSH, g!(msg_grid_pos));
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_reset_scroll() {
    if ui_has_messages() {
        return;
    }
    // TODO(bfredl): some duplicate logic with update_screen(). Later on
    // we should properly disentangle message clear with full screen redraw.
    mgset!(throttled, false);
    // TODO(bfredl): risk for extra flicker i e with
    // "nvim -o has_swap also_has_swap"
    msg_grid_set_pos(g!(Rows) - g!(p_ch) as c_int, false);
    set!(clear_cmdline, true);
    if !mg!(chars).is_null() {
        // non-displayed part of msg_grid is considered invalid.
        let mut i = 0;
        while i < msg_scrollsize().min(mg!(rows)) {
            // SAFETY: `i < rows`, inside the line offset table.
            let off = unsafe { *mg!(line_offset).wrapping_add(i as usize) };
            // SAFETY: `msg_grid` is the C-owned message grid.
            unsafe { sys::grid_clear_line(msg_grid_ptr(), off, mg!(cols), false) };
            i += 1;
        }
    }
    set!(msg_scrolled, 0);
    set!(msg_scrolled_at_flush, 0);
    set!(msg_grid_scroll_discount, 0);
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_ui_refresh() {
    if ui_has(UIExtension::kUIMultigrid) && !mg!(chars).is_null() {
        let (handle, cols, rows) = (mg!(handle), mg!(cols), mg!(rows));
        // SAFETY: integers only.
        unsafe {
            sys::ui_call_grid_resize(
                Integer::from(handle),
                Integer::from(cols),
                Integer::from(rows),
            )
        };
        ui_ext_msg_set_pos(g!(msg_grid_pos), g!(msg_scrolled) != 0);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_ui_flush() {
    if ui_has(UIExtension::kUIMultigrid) && !mg!(chars).is_null() && mg!(pending_comp_index_update)
    {
        ui_ext_msg_set_pos(g!(msg_grid_pos), g!(msg_scrolled) != 0);
    }
}

/// Increment "msg_scrolled".
fn inc_msg_scrolled() {
    // SAFETY: a v: variable lookup.
    let scrollstart = unsafe { sys::get_vim_var_str(VimVarIndex::VV_SCROLLSTART) };
    // SAFETY: v:scrollstart is a NUL-terminated string (never NULL).
    if unsafe { *scrollstart } == NUL {
        let mut p = NvimString {
            data: sourcing_name(),
            size: 0,
        };
        let mut tofree: *mut c_char = null_mut();

        // v:scrollstart is empty, set it to the script/function name and line
        // number
        if p.data.is_null() {
            // SAFETY: a NUL-terminated translation.
            p = unsafe { cstr_as_string(tr(c"Unknown")) };
        } else {
            // SAFETY: the sourcing name is NUL-terminated.
            let tofreesize = unsafe { strlen(p.data) } + 40;
            tofree = xmalloc(tofreesize);
            // SAFETY: the format ("%s line %" PRId64) takes a string and an
            // int64_t; the size is passed.
            p.size = unsafe {
                sys::vim_snprintf_safelen(
                    tofree,
                    tofreesize,
                    tr(c"%s line %ld"),
                    p.data,
                    i64::from(sourcing_lnum()),
                )
            };
            p.data = tofree;
        }
        // SAFETY: `p.data` has `p.size` bytes.
        unsafe { sys::set_vim_var_string(VimVarIndex::VV_SCROLLSTART, p.data, p.size as isize) };
        xfree(tofree);
    }
    set!(msg_scrolled, g!(msg_scrolled) + 1);
    // SAFETY: no pointers.
    unsafe { sys::set_must_redraw(UPD_VALID) };
}

/// Store part of a printed message for displaying when scrolling back.
///
/// @param sb_str  start of string
/// @param s  just after string
/// @param finish  line ends
fn store_sb_text(
    sb_str: &mut *const c_char,
    s: *const c_char,
    hl_id: c_int,
    sb_col: &mut c_int,
    finish: c_int,
) {
    let clear = l!(DO_CLEAR_SB_TEXT);
    if clear == SB_CLEAR_ALL || clear == SB_CLEAR_CMDLINE_DONE {
        clear_sb_text(clear == SB_CLEAR_ALL);
        msg_sb_eol(); // prevent messages from overlapping
        // SAFETY: `*sb_str` is before `s`, inside the displayed string.
        if clear == SB_CLEAR_CMDLINE_DONE && s > *sb_str && unsafe { **sb_str } == b'\n' as c_char {
            *sb_str = sb_str.wrapping_add(1);
        }
        lset!(DO_CLEAR_SB_TEXT, SB_CLEAR_NONE);
    }

    if s > *sb_str {
        let n = s as usize - *sb_str as usize;
        let mp = xmalloc(offset_of!(MsgChunk, sb_text) + n + 1).cast::<MsgChunk>();
        // SAFETY: `mp` was allocated with room for the header fields and
        // `n + 1` text bytes; [sb_str, s) is readable.
        // Each block below writes one field or the text.
        unsafe { (*mp).sb_eol = finish as c_char };
        // SAFETY: as above.
        unsafe { (*mp).sb_msg_col = *sb_col };
        // SAFETY: as above.
        unsafe { (*mp).sb_hl_id = hl_id };
        // SAFETY: as above.
        let text = unsafe { &raw mut (*mp).sb_text }.cast::<c_char>();
        // SAFETY: as above.
        unsafe { core::ptr::copy_nonoverlapping(*sb_str, text, n) };
        // SAFETY: as above.
        unsafe { *text.wrapping_add(n) = NUL };

        let last = l!(LAST_MSGCHUNK);
        if last.is_null() {
            lset!(LAST_MSGCHUNK, mp);
            // SAFETY: `mp` is the new chunk.
            unsafe { (*mp).sb_prev = null_mut() };
        } else {
            // SAFETY: `mp` is the new chunk.
            unsafe { (*mp).sb_prev = last };
            // SAFETY: `last` is a live chunk.
            unsafe { (*last).sb_next = mp };
            lset!(LAST_MSGCHUNK, mp);
        }
        // SAFETY: `mp` is the new chunk.
        unsafe { (*mp).sb_next = null_mut() };
    } else if finish != 0 && !l!(LAST_MSGCHUNK).is_null() {
        // SAFETY: a live chunk.
        unsafe { (*l!(LAST_MSGCHUNK)).sb_eol = 1 };
    }

    *sb_str = s;
    *sb_col = 0;
}

/// Finished showing messages, clear the scroll-back text on the next message.
#[unsafe(no_mangle)]
pub extern "C" fn may_clear_sb_text() {
    msg_ext_ui_flush(); // ensure messages until now are emitted
    lset!(DO_CLEAR_SB_TEXT, SB_CLEAR_ALL);
    lset!(DO_CLEAR_HIST_TEMP, true);
}

/// Starting to edit the command line: do not clear messages now.
#[unsafe(no_mangle)]
pub extern "C" fn sb_text_start_cmdline() {
    if l!(DO_CLEAR_SB_TEXT) == SB_CLEAR_CMDLINE_BUSY {
        // Invoking command line recursively: the previous-level command line
        // doesn't need to be remembered as it will be redrawn when returning
        // to that level.
        sb_text_restart_cmdline();
    } else {
        msg_sb_eol();
        lset!(DO_CLEAR_SB_TEXT, SB_CLEAR_CMDLINE_BUSY);
    }
}

/// Redrawing the command line: clear the last unfinished line.
#[unsafe(no_mangle)]
pub extern "C" fn sb_text_restart_cmdline() {
    // Needed when returning from nested command line.
    lset!(DO_CLEAR_SB_TEXT, SB_CLEAR_CMDLINE_BUSY);

    let last = l!(LAST_MSGCHUNK);
    // SAFETY: `last` is a live chunk when not NULL.
    if last.is_null() || unsafe { (*last).sb_eol } != 0 {
        // No unfinished line: don't clear anything.
        return;
    }

    let mut tofree = msg_sb_start(last);
    // SAFETY: msg_sb_start() of a live chunk is a live chunk.
    let prev = unsafe { (*tofree).sb_prev };
    lset!(LAST_MSGCHUNK, prev);
    if !prev.is_null() {
        // SAFETY: a live chunk.
        unsafe { (*prev).sb_next = null_mut() };
    }
    while !tofree.is_null() {
        // SAFETY: a live chunk, freed right after.
        let tofree_next = unsafe { (*tofree).sb_next };
        xfree(tofree);
        tofree = tofree_next;
    }
}

/// Ending to edit the command line: clear old lines but the last one later.
#[unsafe(no_mangle)]
pub extern "C" fn sb_text_end_cmdline() {
    lset!(DO_CLEAR_SB_TEXT, SB_CLEAR_CMDLINE_DONE);
}

/// Clear any text remembered for scrolling back.
/// When "all" is false keep the last line.
/// Called when redrawing the screen.
#[unsafe(no_mangle)]
pub extern "C" fn clear_sb_text(all: bool) {
    let lastp: *mut *mut MsgChunk = if all {
        &raw mut LAST_MSGCHUNK
    } else {
        let last = l!(LAST_MSGCHUNK);
        if last.is_null() {
            return;
        }
        let start = msg_sb_start(last);
        // SAFETY: a live chunk.
        unsafe { &raw mut (*start).sb_prev }
    };

    loop {
        // SAFETY: `lastp` points to LAST_MSGCHUNK or to a live chunk's
        // sb_prev; every chunk reached through sb_prev is live until freed
        // here.
        let cur = unsafe { *lastp };
        if cur.is_null() {
            break;
        }
        // SAFETY: as above.
        let mp = unsafe { (*cur).sb_prev };
        xfree(cur);
        // SAFETY: as above.
        unsafe { *lastp = mp };
    }
}

/// "g<" command.
#[unsafe(no_mangle)]
pub extern "C" fn show_sb_text() {
    if ui_has_messages() {
        // exarg_T ea = { .arg = "", .skip = true };
        // SAFETY: exarg_T is plain C data; all-zero is its `{ 0 }` value.
        let mut ea: exarg_T = unsafe { core::mem::zeroed() };
        let base = (&raw mut ea).cast::<c_void>().cast_const();
        // SAFETY: the arg field of the local exarg_T.
        unsafe { *field::<*const c_char>(base, mo::NVIM_MSG_EXARG_ARG_OFFSET) = c"".as_ptr() };
        // SAFETY: the skip field of the local exarg_T.
        unsafe { *field::<c_int>(base, mo::NVIM_MSG_EXARG_SKIP_OFFSET) = 1 };
        // SAFETY: `ea` is a valid exarg_T whose arg is only read.
        unsafe { ex_messages(&mut ea) };
        return;
    }
    // Only show something if there is more than one line, otherwise it looks
    // weird, typing a command without output results in one line.
    let mp = msg_sb_start(l!(LAST_MSGCHUNK));
    // SAFETY: `mp` is a live chunk when not NULL.
    if mp.is_null() || unsafe { (*mp).sb_prev }.is_null() {
        // SAFETY: a beep, no pointers.
        unsafe { sys::vim_beep(BO_FLAG_MESS) };
    } else {
        do_more_prompt(c_int::from(b'G'));
        wait_return(0);
    }
}

/// Move to the start of screen line in already displayed text.
fn msg_sb_start(mps: *mut MsgChunk) -> *mut MsgChunk {
    let mut mp = mps;

    // SAFETY: `mp` and its predecessors are live chunks.
    while !mp.is_null() {
        // SAFETY: as above.
        let prev = unsafe { (*mp).sb_prev };
        // SAFETY: as above.
        if prev.is_null() || unsafe { (*prev).sb_eol } != 0 {
            break;
        }
        mp = prev;
    }
    mp
}

/// Mark the last message chunk as finishing the line.
#[unsafe(no_mangle)]
pub extern "C" fn msg_sb_eol() {
    let last = l!(LAST_MSGCHUNK);
    if !last.is_null() {
        // SAFETY: a live chunk.
        unsafe { (*last).sb_eol = 1 };
    }
}

/// Display a screen line from previously displayed text at row "row".
///
/// @return  a pointer to the text for the next line (can be NULL).
fn disp_sb_line(row: c_int, smp: *mut MsgChunk) -> *mut MsgChunk {
    let mut mp = smp;

    loop {
        set!(msg_row, row);
        // SAFETY: `mp` is a live chunk.
        set!(msg_col, unsafe { (*mp).sb_msg_col });
        // SAFETY: as above; its text is NUL-terminated.
        let p = unsafe { &raw const (*mp).sb_text }.cast::<c_char>();
        // SAFETY: as above.
        let hl = unsafe { (*mp).sb_hl_id };
        // SAFETY: as above.
        unsafe { msg_puts_display(p, -1, hl, 1) };
        // SAFETY: the chunk is still live (re-read after the output).
        let e = unsafe { (*mp).sb_eol };
        // SAFETY: as above.
        if e != 0 || unsafe { (*mp).sb_next }.is_null() {
            break;
        }
        // SAFETY: as above.
        mp = unsafe { (*mp).sb_next };
    }

    // SAFETY: as above.
    unsafe { (*mp).sb_next }
}

/// @return  true when messages should be printed to stdout/stderr:
///          - "batch mode" ("silent mode", -es/-Es/-l)
///          - no UI and not embedded
///          - no ext_messages
#[unsafe(no_mangle)]
pub extern "C" fn msg_use_printf() -> c_int {
    // SAFETY: a query, no pointers.
    c_int::from(!g!(embedded_mode) && unsafe { sys::ui_active() } == 0 && !ui_has_messages())
}

/// Print a message when there is no valid screen.
///
/// # Safety
/// `str` is NUL-terminated, or has `maxlen` readable bytes.
unsafe fn msg_puts_printf(str: *const c_char, maxlen: isize) {
    let mut s = str;
    let mut buf = [0 as c_char; 7];

    let on_print = &raw mut sys::on_print;
    // SAFETY: `on_print` is a C-owned global; its type field is read.
    if unsafe { (*on_print).type_ } != CallbackType::kCallbackNone {
        // SAFETY: typval_T is plain C data; all-zero is TV_INITIAL_VALUE
        // (VAR_UNKNOWN, VAR_UNLOCKED).
        let mut argv: [typval_T; 1] = unsafe { core::mem::zeroed() };
        argv[0].v_type = VarType::VAR_STRING;
        argv[0].v_lock = VarLockStatus::VAR_UNLOCKED;
        argv[0].vval.v_string = str.cast_mut();
        // SAFETY: as above.
        let mut rettv: typval_T = unsafe { core::mem::zeroed() };
        // SAFETY: the callback global, one string argument that the callee
        // does not free, and a local return value.
        unsafe { sys::callback_call(on_print, 1, argv.as_mut_ptr(), &mut rettv) };
        // SAFETY: `rettv` was set by callback_call().
        unsafe { sys::tv_clear(&mut rettv) };
        return;
    }

    // SAFETY: `s` stays inside the string (or its first `maxlen` bytes).
    while (maxlen < 0 || ptr_diff(s, str) < maxlen) && unsafe { *s } != NUL {
        // SAFETY: as above.
        let len = unsafe { sys::utf_ptr2len(s) } as usize;
        if !(g!(silent_mode) && g!(p_verbose) == 0) {
            // NL --> CR NL translation (for Unix, not for "--version")
            let mut p = 0;
            // SAFETY: as above.
            let c = unsafe { *s };
            if c == b'\n' as c_char && !g!(info_message) && !g!(silent_mode) && !g!(headless_mode) {
                buf[0] = b'\r' as c_char;
                p = 1;
            }
            // SAFETY: the character's `len` bytes are readable and, with the
            // CR only before a one-byte NL, fit in `buf` with the NUL.
            unsafe { core::ptr::copy_nonoverlapping(s, buf.as_mut_ptr().wrapping_add(p), len) };
            buf[p + len] = NUL;
            if g!(info_message) {
                // SAFETY: "%s" takes one string; `buf` is NUL-terminated.
                unsafe { sys::printf(c"%s".as_ptr(), buf.as_ptr()) };
            } else {
                // SAFETY: as above; `stderr` is the C stream.
                unsafe { sys::fprintf(g!(stderr), c"%s".as_ptr(), buf.as_ptr()) };
            }
        }

        // SAFETY: as above.
        let ch = unsafe { sys::utf_ptr2char(s) };
        // SAFETY: a character property lookup.
        let cw = unsafe { sys::utf_char2cells(ch) };
        // primitive way to compute the current column
        // SAFETY: as above.
        let c = unsafe { *s };
        if c == b'\r' as c_char || c == b'\n' as c_char {
            set!(msg_col, 0);
            set!(msg_didout, false);
        } else {
            set!(msg_col, g!(msg_col) + cw);
            set!(msg_didout, true);
        }
        s = s.wrapping_add(len);
    }
}

/// Show the more-prompt and handle the user response.
/// This takes care of scrolling back and displaying previously displayed text.
/// When at hit-enter prompt "typed_char" is the already typed character,
/// otherwise it's NUL.
///
/// @return  true when jumping ahead to "confirm_buttons".
fn do_more_prompt(typed_char: c_int) -> bool {
    let mut used_typed_char = typed_char;
    let old_state = g!(State);
    let mut c: c_int;
    let mut retval = false;
    let mut to_redraw = false;
    let mut mp_last: *mut MsgChunk = null_mut();
    let mut mp: *mut MsgChunk;
    let rows = || g!(Rows);
    // `mp->sb_prev` for a live chunk.
    let prev = |mp: *mut MsgChunk| {
        // SAFETY: `mp` is a live chunk.
        unsafe { (*mp).sb_prev }
    };

    // Skip more-prompt if no one can answer it: --headless without --embed/UI, or input_unanswerable.
    // SAFETY: queries, no pointers.
    let no_need_more = (g!(headless_mode) && !g!(embedded_mode) && unsafe { sys::ui_active() } == 0)
        // SAFETY: as above.
        || unsafe { sys::input_unanswerable() };

    // We get called recursively when a timer callback outputs a message. In
    // that case don't show another prompt. Also when at the hit-Enter prompt
    // and nothing was typed.
    if no_need_more || l!(MORE_PROMPT_ENTERED) || (g!(State) == MODE_HITRETURN && typed_char == 0) {
        return false;
    }
    lset!(MORE_PROMPT_ENTERED, true);

    if typed_char == c_int::from(b'G') {
        // "g<": Find first line on the last page.
        mp_last = msg_sb_start(l!(LAST_MSGCHUNK));
        let mut i = 0;
        while i < rows() - 2 && !mp_last.is_null() && !prev(mp_last).is_null() {
            mp_last = msg_sb_start(prev(mp_last));
            i += 1;
        }
    }

    set!(State, MODE_ASKMORE);
    // SAFETY: no pointers.
    unsafe { sys::setmouse() };
    if typed_char == 0 {
        msg_moremsg(false);
    }
    loop {
        // Get a typed character directly from the user.
        if used_typed_char != 0 {
            c = used_typed_char; // was typed at hit-enter prompt
            used_typed_char = 0;
        } else {
            // SAFETY: `resize_events` is the C-owned queue.
            c = unsafe { sys::get_keystroke(g!(resize_events)) };
        }

        let mut toscroll: c_int = 0;
        match c {
            // scroll one line back
            BS | K_BS | 0x6b /* 'k' */ | K_UP => toscroll = -1,

            // one extra line
            CAR | NL | 0x6a /* 'j' */ | K_DOWN => toscroll = 1,

            // Up half a page
            0x75 /* 'u' */ => toscroll = -(rows() / 2),

            // Down half a page
            0x64 /* 'd' */ => toscroll = rows() / 2,

            // one page back
            0x62 /* 'b' */ | CTRL_B | K_PAGEUP => toscroll = -(rows() - 1),

            // one extra page
            0x20 /* ' ' */ | 0x66 /* 'f' */ | CTRL_F | K_PAGEDOWN | K_LEFTMOUSE => {
                toscroll = rows() - 1;
            }

            // all the way back to the start
            0x67 /* 'g' */ => toscroll = -999999,

            // all the way to the end
            0x47 /* 'G' */ => {
                toscroll = 999999;
                set!(lines_left, 999999);
            }

            // start new command line / quit
            0x3a /* ':' */ | 0x71 /* 'q' */ | CTRL_C | ESC => {
                if c == c_int::from(b':') && l!(CONFIRM_MSG_USED) == 0 {
                    // Since got_int is set all typeahead will be flushed, but we
                    // want to keep this ':', remember that in a special way.
                    // SAFETY: no pointers.
                    unsafe { sys::typeahead_noflush(c_int::from(b':')) };
                    set!(cmdline_row, rows() - 1); // put ':' on this line
                    set!(skip_redraw, true); // skip redraw once
                    set!(need_wait_return, false); // don't wait in main()
                }
                if l!(CONFIRM_MSG_USED) != 0 {
                    // Jump to the choices of the dialog.
                    retval = true;
                } else {
                    set_got_int(true);
                    set!(quit_more, true);
                }
                // When there is some more output (wrapping line) display that
                // without another prompt.
                set!(lines_left, rows() - 1);
            }

            K_EVENT => {
                // only resize_events are processed here
                // Attempt to redraw the screen. sb_text doesn't support reflow
                // so this only really works for vertical resize.
                // SAFETY: `resize_events` is the C-owned queue.
                unsafe { sys::multiqueue_process_events(g!(resize_events)) };
                to_redraw = true;
            }

            _ => {
                // no valid response
                msg_moremsg(true);
                continue;
            }
        }

        // code assumes we only do one at a time
        assert!((toscroll == 0) || !to_redraw);

        if toscroll != 0 || to_redraw {
            if toscroll < 0 || to_redraw {
                // go to start of last line
                if mp_last.is_null() {
                    mp = msg_sb_start(l!(LAST_MSGCHUNK));
                } else if !prev(mp_last).is_null() {
                    mp = msg_sb_start(prev(mp_last));
                } else {
                    mp = null_mut();
                }

                // go to start of line at top of the screen
                let mut i = 0;
                while i < rows() - 2 && !mp.is_null() && !prev(mp).is_null() {
                    mp = msg_sb_start(prev(mp));
                    i += 1;
                }

                if !mp.is_null() && (!prev(mp).is_null() || to_redraw) {
                    // Find line to be displayed at top
                    let mut i = 0;
                    while i > toscroll {
                        if mp.is_null() || prev(mp).is_null() {
                            break;
                        }
                        mp = msg_sb_start(prev(mp));
                        if mp_last.is_null() {
                            mp_last = msg_sb_start(l!(LAST_MSGCHUNK));
                        } else {
                            mp_last = msg_sb_start(prev(mp_last));
                        }
                        i -= 1;
                    }

                    if toscroll == -1 && !to_redraw {
                        // SAFETY: `msg_grid` is the C-owned message grid.
                        unsafe {
                            sys::grid_ins_lines(msg_grid_ptr(), 0, 1, rows(), 0, g!(Columns))
                        };
                        grid_clear_adj(0, 1, 0, g!(Columns), hl_attr(HLF_MSG));
                        // display line at top
                        disp_sb_line(0, mp);
                    } else {
                        // redisplay all lines
                        // TODO(bfredl): this case is not optimized (though only concerns
                        // event fragmentation, not unnecessary scroll events).
                        grid_clear_adj(0, rows(), 0, g!(Columns), hl_attr(HLF_MSG));
                        let mut i = 0;
                        while !mp.is_null() && i < rows() - 1 {
                            mp = disp_sb_line(i, mp);
                            set!(msg_scrolled, g!(msg_scrolled) + 1);
                            i += 1;
                        }
                        to_redraw = false;
                    }
                    toscroll = 0;
                }
            } else {
                // First display any text that we scrolled back.
                // if p_ch=0 we need to allocate a line for "press enter" messages!
                if g!(cmdline_row) >= rows() && !ui_has_messages() {
                    msg_scroll_up(true, false);
                    set!(msg_scrolled, g!(msg_scrolled) + 1);
                }
                while toscroll > 0 && !mp_last.is_null() {
                    if msg_do_throttle() && !mg!(throttled) {
                        // Tricky: we redraw at one line higher than usual. Therefore
                        // the non-flushed area is one line larger.
                        set!(msg_scrolled_at_flush, g!(msg_scrolled_at_flush) - 1);
                        set!(msg_grid_scroll_discount, g!(msg_grid_scroll_discount) + 1);
                    }
                    // scroll up, display line at bottom
                    msg_scroll_up(true, false);
                    inc_msg_scrolled();
                    grid_clear_adj(rows() - 2, rows() - 1, 0, g!(Columns), hl_attr(HLF_MSG));
                    mp_last = disp_sb_line(rows() - 2, mp_last);
                    toscroll -= 1;
                }
            }

            if toscroll <= 0 {
                // displayed the requested text, more prompt again
                grid_clear_adj(rows() - 1, rows(), 0, g!(Columns), hl_attr(HLF_MSG));
                msg_moremsg(false);
                continue;
            }

            // display more text, return to caller
            set!(lines_left, toscroll);
        }

        break;
    }

    // clear the --more-- message
    grid_clear_adj(rows() - 1, rows(), 0, g!(Columns), hl_attr(HLF_MSG));
    set!(redraw_cmdline, true);
    set!(clear_cmdline, false);
    set!(mode_displayed, false);

    set!(State, old_state);
    // SAFETY: no pointers.
    unsafe { sys::setmouse() };
    if g!(quit_more) {
        set!(msg_row, rows() - 1);
        set!(msg_col, 0);
    }

    lset!(MORE_PROMPT_ENTERED, false);
    retval
}

fn msg_moremsg(full: bool) {
    let attr = hl_combine(hl_attr(HLF_MSG), hl_attr(HLF_M));
    // SAFETY: `msg_grid_adj` is the C-owned message grid view.
    unsafe { sys::grid_line_start(msg_grid_adj_ptr(), g!(Rows) - 1) };
    // SAFETY: a NUL-terminated translation.
    let mut len = unsafe { grid_line_puts(0, tr(c"-- More --"), -1, attr) };
    if full {
        let s = tr(c" SPACE/d/j: screen/page/line down, b/u/k: up, q: quit ");
        // SAFETY: a NUL-terminated translation.
        len += unsafe { grid_line_puts(len, s, -1, attr) };
    }
    // SAFETY: no pointers.
    unsafe { sys::grid_line_cursor_goto(len) };
    // SAFETY: no pointers.
    unsafe { sys::grid_line_flush() };
}

/// Repeat the message for the current mode: MODE_ASKMORE, MODE_EXTERNCMD,
/// or confirm() prompt.
#[unsafe(no_mangle)]
pub extern "C" fn repeat_message() {
    if ui_has_messages() {
        return;
    }

    let state = g!(State);
    if state == MODE_ASKMORE {
        msg_moremsg(true); // display --more-- message again
        set!(msg_row, g!(Rows) - 1);
    } else if (state & MODE_CMDLINE) != 0 && !g!(confirm_msg).is_null() {
        display_confirm_msg(); // display ":confirm" message again
        set!(msg_row, g!(Rows) - 1);
    } else if state == MODE_EXTERNCMD {
        // SAFETY: no pointers.
        unsafe { sys::ui_cursor_goto(g!(msg_row), g!(msg_col)) }; // put cursor back
    } else if state == MODE_HITRETURN || state == MODE_SETWSIZE {
        if g!(msg_row) == g!(Rows) - 1 {
            // Avoid drawing the "hit-enter" prompt below the previous one,
            // overwrite it.  Esp. useful when regaining focus and a
            // FocusGained autocmd exists but didn't draw anything.
            set!(msg_didout, false);
            set!(msg_col, 0);
            msg_clr_eos();
        }
        hit_return_msg(false);
        set!(msg_row, g!(Rows) - 1);
    }
}

/// Clear from current message position to end of screen.
/// Skip this when ":silent" was used, no need to clear for redirection.
#[unsafe(no_mangle)]
pub extern "C" fn msg_clr_eos() {
    if g!(msg_silent) == 0 {
        msg_clr_eos_force();
    }
}

/// Clear from current message position to end of screen.
/// Note: msg_col is not updated, so we remember the end of the message
/// for msg_check().
#[unsafe(no_mangle)]
pub extern "C" fn msg_clr_eos_force() {
    if ui_has_messages() {
        return;
    }
    let msg_startcol = if g!(cmdmsg_rl) { 0 } else { g!(msg_col) };
    let msg_endcol = if g!(cmdmsg_rl) {
        g!(Columns) - g!(msg_col)
    } else {
        g!(Columns)
    };

    // TODO(bfredl): ugly, this state should already been validated at this
    // point. But msg_clr_eos() is called in a lot of places.
    if !mg!(chars).is_null() && g!(msg_row) < g!(msg_grid_pos) {
        msg_grid_validate();
        if g!(msg_row) < g!(msg_grid_pos) {
            set!(msg_row, g!(msg_grid_pos));
        }
    }

    grid_clear_adj(
        g!(msg_row),
        g!(msg_row) + 1,
        msg_startcol,
        msg_endcol,
        hl_attr(HLF_MSG),
    );
    grid_clear_adj(g!(msg_row) + 1, g!(Rows), 0, g!(Columns), hl_attr(HLF_MSG));

    set!(redraw_cmdline, true); // overwritten the command line
    if g!(msg_row) < g!(Rows) - 1 || g!(msg_col) == 0 {
        set!(clear_cmdline, false); // command line has been cleared
        set!(mode_displayed, false); // mode cleared or overwritten
        set!(cmdline_was_last_drawn, false);
    }
}

/// Clear the command line.
#[unsafe(no_mangle)]
pub extern "C" fn msg_clr_cmdline() {
    set!(msg_row, g!(cmdline_row));
    set!(msg_col, 0);
    msg_clr_eos_force();
}

/// end putting a message on the screen
/// call wait_return() if the message does not fit in the available space
///
/// @return  true if wait_return() not called.
#[unsafe(no_mangle)]
pub extern "C" fn msg_end() -> bool {
    // If the string is larger than the window,
    // or the ruler option is set and we run into it,
    // we have to redraw the window.
    // Do not do this if we are abandoning the file or editing the command line.
    if !g!(exiting) && g!(need_wait_return) && (g!(State) & MODE_CMDLINE) == 0 {
        wait_return(0);
        return false;
    }

    // NOTE: ui_flush() used to be called here. This had to be removed, as it
    // inhibited substantial performance improvements. It is assumed that relevant
    // callers invoke ui_flush() before going into CPU busywork, or restricted
    // event processing after displaying a message to the user.
    msg_ext_ui_flush();
    true
}

/// Clear "msg_ext_chunks" before flushing so that ui_flush() does not re-emit
/// the same message recursively.
fn msg_ext_init_chunks() -> *mut Array {
    let tofree = l!(MSG_EXT_CHUNKS);
    // SAFETY: plain zeroed allocation of one Array (ARRAY_DICT_INIT).
    let chunks = unsafe { sys::xcalloc(1, size_of::<Array>()) }.cast::<Array>();
    lset!(MSG_EXT_CHUNKS, chunks);
    set!(msg_col, 0);
    tofree
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_ext_ui_flush() {
    if !ui_has_messages() {
        lset!(MSG_EXT_KIND, null());
        return;
    } else if g!(msg_ext_skip_flush) {
        return;
    }

    msg_ext_emit_chunk();
    // SAFETY: msg_ext_emit_chunk() allocated the chunk array.
    if unsafe { (*l!(MSG_EXT_CHUNKS)).size } > 0 {
        let tofree = msg_ext_init_chunks();

        // SAFETY: the kind and trigger are NULL or NUL-terminated; `*tofree`
        // is a valid Array that the call only reads; the id is a valid Object.
        let kind = unsafe { cstr_as_string(l!(MSG_EXT_KIND)) };
        // SAFETY: as above.
        let trigger = unsafe { cstr_as_string(l!(MSG_EXT_TRIGGER)) };
        // SAFETY: as above.
        let chunks = unsafe { tofree.read() };
        // SAFETY: as above.
        unsafe {
            sys::ui_call_msg_show(
                kind,
                chunks,
                g!(msg_ext_overwrite),
                l!(MSG_EXT_HISTORY),
                l!(MSG_EXT_APPEND),
                l!(MSG_EXT_ID),
                trigger,
            )
        };
        // clear info after emitting message.
        if l!(MSG_EXT_HISTORY) {
            // SAFETY: `chunks` was built with Neovim's allocator.
            unsafe { sys::api_free_array(chunks) };
        } else {
            // Add to history as temporary message for "g<".
            let mut msg = hl_message_init();
            // SAFETY: `tofree` is the chunk array taken above.
            let arr = unsafe { tofree.read() };
            for i in 0..arr.size {
                // SAFETY: each item is an [attr, text, hl_id] Array built by
                // msg_ext_emit_chunk().
                let item = unsafe { arr.items.wrapping_add(i).read() };
                // SAFETY: as above.
                let chunk = unsafe { item.data.array.items };
                // SAFETY: as above.
                let text = unsafe { chunk.wrapping_add(1).read() };
                // SAFETY: as above.
                let hl = unsafe { chunk.wrapping_add(2).read() };
                kv_push(
                    &mut msg,
                    HlMessageChunk {
                        // SAFETY: as above.
                        text: unsafe { text.data.string },
                        // SAFETY: as above.
                        hl_id: unsafe { hl.data.integer } as c_int,
                    },
                );
                xfree(chunk);
            }
            xfree(arr.items);
            msg_hist_add_multihl(msg, true);
        }
        xfree(tofree);
        set!(msg_ext_overwrite, false);
        lset!(MSG_EXT_HISTORY, false);
        lset!(MSG_EXT_APPEND, false);
        set!(msg_ext_fast, true);
        lset!(MSG_EXT_KIND, null());
        // Consume the pre-allocated id, if the message did not get one from msg_multihl().
        let id = l!(MSG_EXT_ID);
        // SAFETY: the union holds an integer when the type says so.
        if id.type_ == K_OBJ_INTEGER && unsafe { id.data.integer } == l!(MSG_ID_NEXT) {
            lset!(MSG_ID_NEXT, l!(MSG_ID_NEXT) + 1);
        }
        lset!(MSG_EXT_ID, integer_obj(l!(MSG_ID_NEXT)));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn msg_ext_flush_showmode() {
    // Showmode messages doesn't interrupt normal message flow, so we use
    // separate event. Still reuse the same chunking logic, for simplicity.
    // This is called unconditionally; check if we are emitting, or have
    // emitted non-empty "content".
    if ui_has_messages() && (l!(MSG_EXT_LAST_ATTR) != -1 || l!(SHOWMODE_CLEAR)) {
        lset!(SHOWMODE_CLEAR, l!(MSG_EXT_LAST_ATTR) != -1);
        msg_ext_emit_chunk();
        let tofree = msg_ext_init_chunks();
        // SAFETY: `tofree` is the chunk array just taken.
        let chunks = unsafe { tofree.read() };
        // SAFETY: `chunks` is a valid Array that the call only reads.
        unsafe { sys::ui_call_msg_showmode(chunks) };
        // SAFETY: `chunks` was built with Neovim's allocator.
        unsafe { sys::api_free_array(chunks) };
        xfree(tofree);
    }
}

/// If the written message runs into the shown command or ruler, we have to
/// wait for hit-return and redraw the window later.
#[unsafe(no_mangle)]
pub extern "C" fn msg_check() {
    if ui_has_messages() {
        return;
    }
    if g!(msg_row) == g!(Rows) - 1 && g!(msg_col) >= g!(sc_col) {
        set!(need_wait_return, true);
        set!(redraw_cmdline, true);
    }
}

/// `fputs(s, fd)`
///
/// # Safety
/// `s` is NUL-terminated and `fd` an open stream.
unsafe fn fputs(s: &CStr, fd: *mut sys::FILE) {
    // SAFETY: caller contract.
    unsafe { sys::fputs(s.as_ptr(), fd) };
}

/// May write a string to the redirection file.
///
/// @param maxlen  if -1, write the whole string, otherwise up to "maxlen" bytes.
///
/// # Safety
/// `str` is NUL-terminated, or has `maxlen` readable bytes.
unsafe fn redir_write(str: *const c_char, maxlen: isize) {
    let mut s = str;

    if maxlen == 0 {
        return;
    }

    // Don't do anything for displaying prompts and the like.
    if g!(redir_off) {
        return;
    }

    // If 'verbosefile' is set prepare for writing in that file.
    if have_verbosefile() && l!(VERBOSE_FD).is_null() {
        verbose_open();
    }

    if redirecting() != 0 {
        // If the string doesn't start with CR or NL, go to msg_col
        // SAFETY: the first byte is readable.
        let c0 = unsafe { *s };
        if c0 != b'\n' as c_char && c0 != b'\r' as c_char {
            while l!(REDIR_COL) < g!(msg_col) {
                let capture = g!(capture_ga);
                if !capture.is_null() {
                    // SAFETY: the capture garray is live while capturing.
                    unsafe { sys::ga_concat_len(capture, c" ".as_ptr(), 1) };
                }
                if g!(redir_reg) != 0 {
                    // SAFETY: one byte of a literal.
                    unsafe { sys::write_reg_contents(g!(redir_reg), c" ".as_ptr(), 1, 1) };
                } else if g!(redir_vname) {
                    // SAFETY: a NUL-terminated literal.
                    unsafe { sys::var_redir_str(c" ".as_ptr(), -1) };
                } else if !g!(redir_fd).is_null() {
                    // SAFETY: `redir_fd` is an open stream.
                    unsafe { fputs(c" ", g!(redir_fd)) };
                }
                if !l!(VERBOSE_FD).is_null() {
                    // SAFETY: the 'verbosefile' stream is open.
                    unsafe { fputs(c" ", l!(VERBOSE_FD)) };
                }
                lset!(REDIR_COL, l!(REDIR_COL) + 1);
            }
        }

        let len = if maxlen == -1 {
            // SAFETY: `s` is NUL-terminated.
            unsafe { strlen(s) }
        } else {
            maxlen as usize
        };
        let capture = g!(capture_ga);
        if !capture.is_null() {
            // SAFETY: the capture garray is live; `str` has `len` bytes.
            unsafe { sys::ga_concat_len(capture, str, len) };
        }
        if g!(redir_reg) != 0 {
            // SAFETY: `s` has `len` bytes.
            unsafe { sys::write_reg_contents(g!(redir_reg), s, len as isize, 1) };
        }
        if g!(redir_vname) {
            // SAFETY: `s` is NUL-terminated or has `maxlen` bytes.
            unsafe { sys::var_redir_str(s, maxlen as c_int) };
        }

        // Write and adjust the current column.
        // SAFETY: `s` stays inside the string (or its first `maxlen` bytes).
        while unsafe { *s } != NUL && (maxlen < 0 || (ptr_diff(s, str) as c_int as isize) < maxlen)
        {
            // SAFETY: as above.
            let c = unsafe { *s };
            if g!(redir_reg) == 0 && !g!(redir_vname) && g!(capture_ga).is_null() {
                let fd = g!(redir_fd);
                if !fd.is_null() {
                    // SAFETY: `redir_fd` is an open stream.
                    unsafe { sys::fputc(c_int::from(c), fd) };
                }
            }
            let vfd = l!(VERBOSE_FD);
            if !vfd.is_null() {
                // SAFETY: the 'verbosefile' stream is open.
                unsafe { sys::fputc(c_int::from(c), vfd) };
            }
            if c == b'\r' as c_char || c == b'\n' as c_char {
                lset!(REDIR_COL, 0);
            } else if c == b'\t' as c_char {
                lset!(REDIR_COL, l!(REDIR_COL) + (8 - l!(REDIR_COL) % 8));
            } else {
                lset!(REDIR_COL, l!(REDIR_COL) + 1);
            }
            s = s.wrapping_add(1);
        }

        if g!(msg_silent) != 0 {
            // should update msg_col
            set!(msg_col, l!(REDIR_COL));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn redirecting() -> c_int {
    c_int::from(
        !g!(redir_fd).is_null()
            || have_verbosefile()
            || g!(redir_reg) != 0
            || g!(redir_vname)
            || !g!(capture_ga).is_null(),
    )
}

/// Before giving verbose message.
/// Must always be called paired with verbose_leave()!
#[unsafe(no_mangle)]
pub extern "C" fn verbose_enter() {
    if have_verbosefile() {
        set!(msg_silent, g!(msg_silent) + 1);
    }
    // Don't set the verbose kind if message continuity is wanted like with last_set_msg().
    if !g!(msg_ext_skip_verbose) {
        let verbose_kind = VERBOSE_KIND.as_ptr();
        if l!(MSG_EXT_KIND) != verbose_kind {
            lset!(PRE_VERBOSE_KIND, l!(MSG_EXT_KIND));
        }
        // SAFETY: a static NUL-terminated kind.
        unsafe { msg_ext_set_kind(verbose_kind) };
    }
    set!(msg_ext_skip_verbose, false);
}

/// After giving verbose message.
/// Must always be called paired with verbose_enter()!
#[unsafe(no_mangle)]
pub extern "C" fn verbose_leave() {
    if have_verbosefile() {
        set!(msg_silent, g!(msg_silent) - 1);
        if g!(msg_silent) < 0 {
            set!(msg_silent, 0);
        }
    }
    let pre = l!(PRE_VERBOSE_KIND);
    if !pre.is_null() {
        // SAFETY: a saved kind, NUL-terminated.
        unsafe { msg_ext_set_kind(pre) };
        lset!(PRE_VERBOSE_KIND, null());
    }
}

/// Like verbose_enter() and set msg_scroll when displaying the message.
#[unsafe(no_mangle)]
pub extern "C" fn verbose_enter_scroll() {
    verbose_enter();
    if !have_verbosefile() {
        // always scroll up, don't overwrite
        set!(msg_scroll, 1);
    }
}

/// Like verbose_leave() and set cmdline_row when displaying the message.
#[unsafe(no_mangle)]
pub extern "C" fn verbose_leave_scroll() {
    verbose_leave();
    if !have_verbosefile() {
        set!(cmdline_row, g!(msg_row));
    }
}

/// Called when 'verbosefile' is set: stop writing to the file.
#[unsafe(no_mangle)]
pub extern "C" fn verbose_stop() {
    let fd = l!(VERBOSE_FD);
    if !fd.is_null() {
        // SAFETY: the 'verbosefile' stream is open; it is not used again.
        unsafe { sys::fclose(fd) };
        lset!(VERBOSE_FD, null_mut());
    }
    lset!(VERBOSE_DID_OPEN, false);
}

/// Open the file 'verbosefile'.
///
/// @return  FAIL or OK.
#[unsafe(no_mangle)]
pub extern "C" fn verbose_open() -> c_int {
    if l!(VERBOSE_FD).is_null() && !l!(VERBOSE_DID_OPEN) {
        // Only give the error message once.
        lset!(VERBOSE_DID_OPEN, true);

        // SAFETY: 'verbosefile' is a NUL-terminated string option.
        let fd = unsafe { sys::os_fopen(g!(p_vfile), c"a".as_ptr()) };
        lset!(VERBOSE_FD, fd);
        if fd.is_null() {
            // SAFETY: e_notopen is a static message id; the format takes one
            // string.
            let m = unsafe { tr_ptr(cmsg!(e_notopen)) };
            // SAFETY: `m` is NUL-terminated; 'verbosefile' too.
            unsafe { sys::semsg(m, g!(p_vfile)) };
            return sys::FAIL as c_int;
        }
    }
    sys::OK as c_int
}

/// Give a warning message (for searching).
/// Use 'w' highlighting and may repeat the message after redrawing
///
/// # Safety
/// `message` is NUL-terminated (FUNC_ATTR_NONNULL_ARG(1)).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn give_warning(message: *const c_char, hl: bool, hist: bool) {
    debug_assert!(!message.is_null());
    // Don't do this for ":silent".
    if g!(msg_silent) != 0 {
        return;
    }

    let save_msg_hist_off = g!(msg_hist_off);
    set!(msg_hist_off, !hist);

    // Don't want a hit-enter prompt here.
    set!(no_wait_return, g!(no_wait_return) + 1);

    // SAFETY: `message` is NUL-terminated; -1 means use strlen().
    unsafe { sys::set_vim_var_string(VimVarIndex::VV_WARNINGMSG, message, -1) };
    xfree(g!(keep_msg));
    set!(keep_msg, null_mut());
    if hl {
        set!(keep_msg_hl_id, HLF_W);
    } else {
        set!(keep_msg_hl_id, 0);
    }

    if l!(MSG_EXT_KIND).is_null() {
        // SAFETY: a static NUL-terminated kind.
        unsafe { msg_ext_set_kind(c"wmsg".as_ptr()) };
    }

    // SAFETY: `message` is NUL-terminated.
    if unsafe { msg(message, g!(keep_msg_hl_id)) } && g!(msg_scrolled) == 0 {
        // SAFETY: as above.
        unsafe { set_keep_msg(message, g!(keep_msg_hl_id)) };
    }
    set!(msg_didout, false); // Overwrite this message.
    set!(msg_nowait, true); // Don't wait for this message.
    set!(msg_col, 0);

    set!(no_wait_return, g!(no_wait_return) - 1);
    set!(msg_hist_off, save_msg_hist_off);
}

/// Advance msg cursor to column "col".
#[unsafe(no_mangle)]
pub extern "C" fn msg_advance(col: c_int) {
    if g!(msg_silent) != 0 {
        // nothing to advance to
        set!(msg_col, col); // for redirection, may fill it up later
        return;
    }
    let col = col.min(g!(Columns) - 1); // not enough room
    while g!(msg_col) < col {
        msg_putchar(c_int::from(b' '));
    }
}

/// Display the ":confirm" message.  Also called from do_dialog() and when screen resized.
#[unsafe(no_mangle)]
pub extern "C" fn display_confirm_msg() {
    // Avoid that 'q' at the more prompt truncates the message here.
    lset!(CONFIRM_MSG_USED, l!(CONFIRM_MSG_USED) + 1);
    if !g!(confirm_msg).is_null() {
        // SAFETY: a static NUL-terminated kind.
        unsafe { msg_ext_set_kind(c"confirm".as_ptr()) };
        // SAFETY: `confirm_msg` is NUL-terminated.
        unsafe { msg_puts_hl(g!(confirm_msg), HLF_M, false) };
    }
    lset!(CONFIRM_MSG_USED, l!(CONFIRM_MSG_USED) - 1);
}

/// Only for legacy UI (`!ui_has(kUIMessages)`): Pause to display a message for `ms` milliseconds.
///
/// TODO(justinmk): Most of these cases may not be needed after "ui2"...
#[unsafe(no_mangle)]
pub extern "C" fn msg_delay(ms: u64, ignoreinput: bool) {
    let mut ms = ms;
    if ui_has_messages() {
        return;
    }

    if g!(nvim_testing) {
        // XXX: Reduce non-functional (UI only) delay in tests/CI.
        ms = 100;
    }

    nvim_sys::dlog!(
        "msg_delay",
        "{} ms{}",
        ms,
        if g!(nvim_testing) {
            " (skipped by NVIM_TEST)"
        } else {
            ""
        }
    );
    // SAFETY: no pointers.
    unsafe { sys::ui_flush() };
    // SAFETY: no pointers.
    unsafe { sys::os_delay(ms, ignoreinput) };
}

/// Check if there should be a delay to allow the user to see a message.
///
/// Used before clearing or redrawing the screen or the command line.
#[unsafe(no_mangle)]
pub extern "C" fn msg_check_for_delay(check_msg_scroll: bool) {
    if (g!(emsg_on_display) || (check_msg_scroll && g!(msg_scroll) != 0))
        && !g!(did_wait_return)
        && g!(emsg_silent) == 0
        && !g!(in_assert_fails)
        && !ui_has_messages()
    {
        msg_delay(1006, true);
        set!(emsg_on_display, false);
        if check_msg_scroll {
            set!(msg_scroll, 0);
        }
    }
}
