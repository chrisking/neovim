//! Rust port of `src/nvim/keycodes.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/keycodes.rs.h (cbindgen).
//!
//! The key names table and its perfect hash are generated C
//! (keycode_names.generated.h, static in that header). They stay in the C
//! boundary file src/nvim/keycodes_table.c (plan Q5), which exports
//! `get_special_key_code_hash` and the accessors `keycode_names_count` and
//! `keycode_names_entry`.
//!
//! `mod_mask_table` is exported data that C reads (lua/stdlib.c): it is an
//! immutable static with the C layout, in a read-only section as in C
//! (plan Q2). `get_special_key` returns a static buffer at a fixed address
//! (plan Q8), main thread only.

use core::ffi::{CStr, c_char, c_int, c_uint};
use core::ptr::null_mut;
use nvim_sys::{
    KS_EXTRA, KS_KEY, KS_MODIFIER, KS_SPECIAL, KS_ZERO, MAX_KEY_NAME_LEN, MOD_MASK_2CLICK,
    MOD_MASK_3CLICK, MOD_MASK_4CLICK, MOD_MASK_ALT, MOD_MASK_CMD, MOD_MASK_CTRL, MOD_MASK_META,
    MOD_MASK_MULTI_CLICK, MOD_MASK_SHIFT, String as NvimString, current_sctx, e_invarg, e_usingsid,
    emsg, get_special_key_code_hash, get_var_value, gettext, key_extra, keychord,
    keycode_names_count, keycode_names_entry, modmasktable, scid_T, snprintf, strncasecmp,
    transchar, utf_char2bytes, utf_char2len, utf_ptr2char, utf_ptr2len, utfc_ptr2len,
    utfc_ptr2len_len, uvarnumber_T, vim_isprintc, vim_str2nr, vim_strchr, xmalloc, xrealloc,
};

use nvim_sys::nvim_keycodes_consts as kc;

const NUL: u8 = 0;
const TAB: c_int = 0x09;
const BS: c_int = 0x08;
const DEL: c_int = 0x7f;
const CTRL_V: u8 = 22;
const K_SPECIAL: u8 = nvim_sys::K_SPECIAL as u8;
const KE_FILLER: u8 = b'X';
const MB_MAXBYTES: usize = kc::NVIM_MB_MAXBYTES as usize;

const FSK_KEYCODE: c_int = kc::NVIM_FSK_KEYCODE as c_int;
const FSK_KEEP_X_KEY: c_int = kc::NVIM_FSK_KEEP_X_KEY as c_int;
const FSK_IN_STRING: c_int = kc::NVIM_FSK_IN_STRING as c_int;
const FSK_SIMPLIFY: c_int = kc::NVIM_FSK_SIMPLIFY as c_int;
const REPTERM_FROM_PART: c_int = kc::NVIM_REPTERM_FROM_PART as c_int;
const REPTERM_DO_LT: c_int = kc::NVIM_REPTERM_DO_LT as c_int;
const REPTERM_NO_SPECIAL: c_int = kc::NVIM_REPTERM_NO_SPECIAL as c_int;
const REPTERM_NO_SIMPLIFY: c_int = kc::NVIM_REPTERM_NO_SIMPLIFY as c_int;
const CPO_BSLASH: c_int = kc::NVIM_CPO_BSLASH as c_int;
const STR2NR_ALL: c_int = kc::NVIM_STR2NR_ALL as c_int;

/// `TERMCAP2KEY(a, b)`
const fn termcap2key(a: c_int, b: c_int) -> c_int {
    -(a + (b << 8))
}

/// `KEY2TERMCAP0(x)`
const fn key2termcap0(x: c_int) -> c_int {
    x.wrapping_neg() & 0xff
}

/// `KEY2TERMCAP1(x)`
const fn key2termcap1(x: c_int) -> c_int {
    (((x.wrapping_neg() as c_uint) >> 8) & 0xff) as c_int
}

/// `IS_SPECIAL(c)`
const fn is_special(c: c_int) -> bool {
    c < 0
}

/// `TERMCAP2KEY(KS_EXTRA, ke)`
const fn kx(ke: key_extra::Type) -> c_int {
    termcap2key(KS_EXTRA, ke as c_int)
}

const fn tk(a: u8, b: u8) -> c_int {
    termcap2key(a as c_int, b as c_int)
}

const K_ZERO: c_int = termcap2key(KS_ZERO, KE_FILLER as c_int);
const K_S_TAB: c_int = tk(b'k', b'B');
const K_BS: c_int = tk(b'k', b'b');
const K_DEL: c_int = tk(b'k', b'D');
const K_KDEL: c_int = kx(key_extra::KE_KDEL);
const K_UP: c_int = tk(b'k', b'u');
const K_DOWN: c_int = tk(b'k', b'd');
const K_LEFT: c_int = tk(b'k', b'l');
const K_RIGHT: c_int = tk(b'k', b'r');
const K_HOME: c_int = tk(b'k', b'h');
const K_END: c_int = tk(b'@', b'7');
const K_F1: c_int = tk(b'k', b'1');
const K_F2: c_int = tk(b'k', b'2');
const K_F3: c_int = tk(b'k', b'3');
const K_F4: c_int = tk(b'k', b'4');
const K_XUP: c_int = kx(key_extra::KE_XUP);
const K_XDOWN: c_int = kx(key_extra::KE_XDOWN);
const K_XLEFT: c_int = kx(key_extra::KE_XLEFT);
const K_XRIGHT: c_int = kx(key_extra::KE_XRIGHT);
const K_XHOME: c_int = kx(key_extra::KE_XHOME);
const K_ZHOME: c_int = kx(key_extra::KE_ZHOME);
const K_XEND: c_int = kx(key_extra::KE_XEND);
const K_ZEND: c_int = kx(key_extra::KE_ZEND);
const K_XF1: c_int = kx(key_extra::KE_XF1);
const K_XF2: c_int = kx(key_extra::KE_XF2);
const K_XF3: c_int = kx(key_extra::KE_XF3);
const K_XF4: c_int = kx(key_extra::KE_XF4);
const K_S_XF1: c_int = kx(key_extra::KE_S_XF1);
const K_S_XF2: c_int = kx(key_extra::KE_S_XF2);
const K_S_XF3: c_int = kx(key_extra::KE_S_XF3);
const K_S_XF4: c_int = kx(key_extra::KE_S_XF4);
const K_S_F1: c_int = kx(key_extra::KE_S_F1);
const K_S_F2: c_int = kx(key_extra::KE_S_F2);
const K_S_F3: c_int = kx(key_extra::KE_S_F3);
const K_S_F4: c_int = kx(key_extra::KE_S_F4);

const fn mm(mod_mask: i32, mod_flag: i32, name: u8) -> modmasktable {
    modmasktable {
        mod_mask: mod_mask as u16,
        mod_flag: mod_flag as u16,
        name: name as c_char,
    }
}

/// Some useful tables.
///
/// Exported data, read by lua/stdlib.c. NOTE: when adding an entry, update
/// MAX_KEY_NAME_LEN!
#[unsafe(no_mangle)]
pub static mod_mask_table: [modmasktable; 10] = [
    mm(MOD_MASK_ALT, MOD_MASK_ALT, b'M'),
    mm(MOD_MASK_META, MOD_MASK_META, b'T'),
    mm(MOD_MASK_CTRL, MOD_MASK_CTRL, b'C'),
    mm(MOD_MASK_SHIFT, MOD_MASK_SHIFT, b'S'),
    mm(MOD_MASK_MULTI_CLICK, MOD_MASK_2CLICK, b'2'),
    mm(MOD_MASK_MULTI_CLICK, MOD_MASK_3CLICK, b'3'),
    mm(MOD_MASK_MULTI_CLICK, MOD_MASK_4CLICK, b'4'),
    mm(MOD_MASK_CMD, MOD_MASK_CMD, b'D'),
    // 'A' must be the last one
    mm(MOD_MASK_ALT, MOD_MASK_ALT, b'A'),
    mm(0, 0, NUL),
];

// Shifted key terminal codes and their unshifted equivalent.
// Don't add mouse codes here, they are handled separately!

const MOD_KEYS_ENTRY_SIZE: usize = 5;

const SH: u8 = MOD_MASK_SHIFT as u8;
const CT: u8 = MOD_MASK_CTRL as u8;
const KSX: u8 = KS_EXTRA as u8;

const fn ke(k: key_extra::Type) -> u8 {
    k as u8
}

/// C's `modifier_keys_table` (declared mutable there, but only read).
#[rustfmt::skip]
static MODIFIER_KEYS_TABLE: [u8; 75 * MOD_KEYS_ENTRY_SIZE + 1] = [
    //  mod mask  with modifier                    without modifier
    SH, b'&', b'9',                    b'@', b'1',         // begin
    SH, b'&', b'0',                    b'@', b'2',         // cancel
    SH, b'*', b'1',                    b'@', b'4',         // command
    SH, b'*', b'2',                    b'@', b'5',         // copy
    SH, b'*', b'3',                    b'@', b'6',         // create
    SH, b'*', b'4',                    b'k', b'D',         // delete char
    SH, b'*', b'5',                    b'k', b'L',         // delete line
    SH, b'*', b'7',                    b'@', b'7',         // end
    CT, KSX, ke(key_extra::KE_C_END),  b'@', b'7',         // end
    SH, b'*', b'9',                    b'@', b'9',         // exit
    SH, b'*', b'0',                    b'@', b'0',         // find
    SH, b'#', b'1',                    b'%', b'1',         // help
    SH, b'#', b'2',                    b'k', b'h',         // home
    CT, KSX, ke(key_extra::KE_C_HOME), b'k', b'h',         // home
    SH, b'#', b'3',                    b'k', b'I',         // insert
    SH, b'#', b'4',                    b'k', b'l',         // left arrow
    CT, KSX, ke(key_extra::KE_C_LEFT), b'k', b'l',         // left arrow
    SH, b'%', b'a',                    b'%', b'3',         // message
    SH, b'%', b'b',                    b'%', b'4',         // move
    SH, b'%', b'c',                    b'%', b'5',         // next
    SH, b'%', b'd',                    b'%', b'7',         // options
    SH, b'%', b'e',                    b'%', b'8',         // previous
    SH, b'%', b'f',                    b'%', b'9',         // print
    SH, b'%', b'g',                    b'%', b'0',         // redo
    SH, b'%', b'h',                    b'&', b'3',         // replace
    SH, b'%', b'i',                    b'k', b'r',         // right arr.
    CT, KSX, ke(key_extra::KE_C_RIGHT), b'k', b'r',        // right arr.
    SH, b'%', b'j',                    b'&', b'5',         // resume
    SH, b'!', b'1',                    b'&', b'6',         // save
    SH, b'!', b'2',                    b'&', b'7',         // suspend
    SH, b'!', b'3',                    b'&', b'8',         // undo
    SH, KSX, ke(key_extra::KE_S_UP),   b'k', b'u',         // up arrow
    SH, KSX, ke(key_extra::KE_S_DOWN), b'k', b'd',         // down arrow

    // vt100 F1
    SH, KSX, ke(key_extra::KE_S_XF1),  KSX, ke(key_extra::KE_XF1),
    SH, KSX, ke(key_extra::KE_S_XF2),  KSX, ke(key_extra::KE_XF2),
    SH, KSX, ke(key_extra::KE_S_XF3),  KSX, ke(key_extra::KE_XF3),
    SH, KSX, ke(key_extra::KE_S_XF4),  KSX, ke(key_extra::KE_XF4),

    SH, KSX, ke(key_extra::KE_S_F1),   b'k', b'1',         // F1
    SH, KSX, ke(key_extra::KE_S_F2),   b'k', b'2',
    SH, KSX, ke(key_extra::KE_S_F3),   b'k', b'3',
    SH, KSX, ke(key_extra::KE_S_F4),   b'k', b'4',
    SH, KSX, ke(key_extra::KE_S_F5),   b'k', b'5',
    SH, KSX, ke(key_extra::KE_S_F6),   b'k', b'6',
    SH, KSX, ke(key_extra::KE_S_F7),   b'k', b'7',
    SH, KSX, ke(key_extra::KE_S_F8),   b'k', b'8',
    SH, KSX, ke(key_extra::KE_S_F9),   b'k', b'9',
    SH, KSX, ke(key_extra::KE_S_F10),  b'k', b';',         // F10

    SH, KSX, ke(key_extra::KE_S_F11),  b'F', b'1',
    SH, KSX, ke(key_extra::KE_S_F12),  b'F', b'2',
    SH, KSX, ke(key_extra::KE_S_F13),  b'F', b'3',
    SH, KSX, ke(key_extra::KE_S_F14),  b'F', b'4',
    SH, KSX, ke(key_extra::KE_S_F15),  b'F', b'5',
    SH, KSX, ke(key_extra::KE_S_F16),  b'F', b'6',
    SH, KSX, ke(key_extra::KE_S_F17),  b'F', b'7',
    SH, KSX, ke(key_extra::KE_S_F18),  b'F', b'8',
    SH, KSX, ke(key_extra::KE_S_F19),  b'F', b'9',
    SH, KSX, ke(key_extra::KE_S_F20),  b'F', b'A',

    SH, KSX, ke(key_extra::KE_S_F21),  b'F', b'B',
    SH, KSX, ke(key_extra::KE_S_F22),  b'F', b'C',
    SH, KSX, ke(key_extra::KE_S_F23),  b'F', b'D',
    SH, KSX, ke(key_extra::KE_S_F24),  b'F', b'E',
    SH, KSX, ke(key_extra::KE_S_F25),  b'F', b'F',
    SH, KSX, ke(key_extra::KE_S_F26),  b'F', b'G',
    SH, KSX, ke(key_extra::KE_S_F27),  b'F', b'H',
    SH, KSX, ke(key_extra::KE_S_F28),  b'F', b'I',
    SH, KSX, ke(key_extra::KE_S_F29),  b'F', b'J',
    SH, KSX, ke(key_extra::KE_S_F30),  b'F', b'K',

    SH, KSX, ke(key_extra::KE_S_F31),  b'F', b'L',
    SH, KSX, ke(key_extra::KE_S_F32),  b'F', b'M',
    SH, KSX, ke(key_extra::KE_S_F33),  b'F', b'N',
    SH, KSX, ke(key_extra::KE_S_F34),  b'F', b'O',
    SH, KSX, ke(key_extra::KE_S_F35),  b'F', b'P',
    SH, KSX, ke(key_extra::KE_S_F36),  b'F', b'Q',
    SH, KSX, ke(key_extra::KE_S_F37),  b'F', b'R',

    // TAB pseudo code
    SH, b'k', b'B',                    KSX, ke(key_extra::KE_TAB),

    NUL,
];

struct MouseEntry {
    /// Code for pseudo mouse event (a KE_ value)
    pseudo_code: key_extra::Type,
    /// Which mouse button is it?
    button: c_int,
    /// Is it a mouse button click event?
    is_click: bool,
    /// Is it a mouse drag event?
    is_drag: bool,
}

const fn me(
    pseudo_code: key_extra::Type,
    button: u32,
    is_click: bool,
    is_drag: bool,
) -> MouseEntry {
    MouseEntry {
        pseudo_code,
        button: button as c_int,
        is_click,
        is_drag,
    }
}

const MOUSE_LEFT: u32 = kc::NVIM_MOUSE_LEFT;
const MOUSE_MIDDLE: u32 = kc::NVIM_MOUSE_MIDDLE;
const MOUSE_RIGHT: u32 = kc::NVIM_MOUSE_RIGHT;
const MOUSE_RELEASE: u32 = kc::NVIM_MOUSE_RELEASE;
const MOUSE_X1: u32 = kc::NVIM_MOUSE_X1;
const MOUSE_X2: u32 = kc::NVIM_MOUSE_X2;

static MOUSE_TABLE: [MouseEntry; 18] = [
    me(key_extra::KE_LEFTMOUSE, MOUSE_LEFT, true, false),
    me(key_extra::KE_LEFTDRAG, MOUSE_LEFT, false, true),
    me(key_extra::KE_LEFTRELEASE, MOUSE_LEFT, false, false),
    me(key_extra::KE_MIDDLEMOUSE, MOUSE_MIDDLE, true, false),
    me(key_extra::KE_MIDDLEDRAG, MOUSE_MIDDLE, false, true),
    me(key_extra::KE_MIDDLERELEASE, MOUSE_MIDDLE, false, false),
    me(key_extra::KE_RIGHTMOUSE, MOUSE_RIGHT, true, false),
    me(key_extra::KE_RIGHTDRAG, MOUSE_RIGHT, false, true),
    me(key_extra::KE_RIGHTRELEASE, MOUSE_RIGHT, false, false),
    me(key_extra::KE_X1MOUSE, MOUSE_X1, true, false),
    me(key_extra::KE_X1DRAG, MOUSE_X1, false, true),
    me(key_extra::KE_X1RELEASE, MOUSE_X1, false, false),
    me(key_extra::KE_X2MOUSE, MOUSE_X2, true, false),
    me(key_extra::KE_X2DRAG, MOUSE_X2, false, true),
    me(key_extra::KE_X2RELEASE, MOUSE_X2, false, false),
    // DRAG without CLICK
    me(key_extra::KE_MOUSEMOVE, MOUSE_RELEASE, false, true),
    // RELEASE without CLICK
    me(key_extra::KE_IGNORE, MOUSE_RELEASE, false, false),
    me(0, 0, false, false),
];

/// `TOUPPER_ASC(c)`
const fn toupper_asc(c: c_int) -> c_int {
    if c < b'a' as c_int || c > b'z' as c_int {
        c
    } else {
        c - (b'a' - b'A') as c_int
    }
}

/// `ASCII_ISALPHA(c)`
const fn ascii_isalpha(c: c_int) -> bool {
    (c >= b'A' as c_int && c <= b'Z' as c_int) || (c >= b'a' as c_int && c <= b'z' as c_int)
}

/// `ascii_isdigit(c)`
const fn ascii_isdigit(c: c_int) -> bool {
    c >= b'0' as c_int && c <= b'9' as c_int
}

/// `ascii_isident(c)`
const fn ascii_isident(c: c_int) -> bool {
    ascii_isalpha(c) || ascii_isdigit(c) || c == b'_' as c_int
}

/// `CTRL_CHR(x)`
const fn ctrl_chr(x: c_int) -> c_int {
    toupper_asc(x) ^ 0x40
}

/// Reads the byte at `p` as C's `char` promoted to int (signed).
///
/// # Safety
/// `p` must be readable.
unsafe fn ch(p: *const c_char) -> c_int {
    // SAFETY: the caller guarantees `p` is readable.
    c_int::from(unsafe { p.read() })
}

/// Reads the byte at `p` as unsigned.
///
/// # Safety
/// `p` must be readable.
unsafe fn ub(p: *const c_char) -> u8 {
    // SAFETY: the caller guarantees `p` is readable.
    unsafe { p.read() as u8 }
}

/// `emsg(_(msg))` for one of the `e_*` message arrays.
fn emsg_tr(msg: *const c_char) {
    // SAFETY: `msg` is a static NUL-terminated message.
    let m = unsafe { gettext(msg) };
    // SAFETY: gettext returns a NUL-terminated string.
    unsafe { emsg(m) };
}

/// Return the modifier mask bit (#MOD_MASK_*) corresponding to mod name
///
/// E.g. 'S' for shift, 'C' for ctrl.
///
/// C: FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn name_to_mod_mask(c: c_int) -> c_int {
    let c = toupper_asc(c);
    for e in mod_mask_table.iter().take_while(|e| e.mod_mask != 0) {
        if c == c_int::from(e.name as u8) {
            return c_int::from(e.mod_flag);
        }
    }
    0
}

/// Check if there is a special key code for "key" with specified modifiers
///
/// @param[in]  key  Initial key code.
/// @param[in,out]  modifiers  Initial modifiers, is adjusted to have simplified
///                            modifiers.
///
/// @return Simplified key code.
///
/// # Safety
/// `modifiers` must be valid (C: FUNC_ATTR_NONNULL_ALL FUNC_ATTR_WARN_UNUSED_RESULT).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn simplify_key(key: c_int, modifiers: *mut c_int) -> c_int {
    debug_assert!(!modifiers.is_null());
    // SAFETY: the caller passes a valid pointer.
    let m = unsafe { &mut *modifiers };
    if *m & (MOD_MASK_SHIFT | MOD_MASK_CTRL) == 0 {
        return key;
    }

    // TAB is a special case.
    if key == TAB && (*m & MOD_MASK_SHIFT) != 0 {
        *m &= !MOD_MASK_SHIFT;
        return K_S_TAB;
    }
    let key0 = key2termcap0(key);
    let key1 = key2termcap1(key);
    let t = &MODIFIER_KEYS_TABLE;
    let mut i = 0;
    while t[i] != NUL {
        if key0 == c_int::from(t[i + 3])
            && key1 == c_int::from(t[i + 4])
            && (*m & c_int::from(t[i])) != 0
        {
            *m &= !c_int::from(t[i]);
            return termcap2key(c_int::from(t[i + 1]), c_int::from(t[i + 2]));
        }
        i += MOD_KEYS_ENTRY_SIZE;
    }
    key
}

/// Inverse of simplify_key().
///
/// # Safety
/// `modifiers` must be valid (C: FUNC_ATTR_NONNULL_ALL FUNC_ATTR_WARN_UNUSED_RESULT).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unsimplify_key(c: c_int, modifiers: *mut c_int) -> c_int {
    debug_assert!(!modifiers.is_null());
    if !is_special(c) {
        return c;
    }

    let t = &MODIFIER_KEYS_TABLE;
    let mut i = 0;
    while t[i] != NUL {
        if key2termcap0(c) == c_int::from(t[i + 1]) && key2termcap1(c) == c_int::from(t[i + 2]) {
            // SAFETY: the caller passes a valid pointer.
            unsafe { *modifiers |= c_int::from(t[i]) };
            return termcap2key(c_int::from(t[i + 3]), c_int::from(t[i + 4]));
        }
        i += MOD_KEYS_ENTRY_SIZE;
    }

    c
}

/// Change <xKey> to <Key>
///
/// C: FUNC_ATTR_CONST FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub extern "C" fn handle_x_keys(key: c_int) -> c_int {
    match key {
        K_XUP => K_UP,
        K_XDOWN => K_DOWN,
        K_XLEFT => K_LEFT,
        K_XRIGHT => K_RIGHT,
        K_XHOME | K_ZHOME => K_HOME,
        K_XEND | K_ZEND => K_END,
        K_XF1 => K_F1,
        K_XF2 => K_F2,
        K_XF3 => K_F3,
        K_XF4 => K_F4,
        K_S_XF1 => K_S_F1,
        K_S_XF2 => K_S_F2,
        K_S_XF3 => K_S_F3,
        K_S_XF4 => K_S_F4,
        _ => key,
    }
}

const KEY_NAME_BUF_LEN: usize = MAX_KEY_NAME_LEN as usize + 1;

/// get_special_key()'s return buffer: one static at a fixed address (plan Q8).
/// Main thread only.
static mut KEY_NAME_STRING: [c_char; KEY_NAME_BUF_LEN] = [0; KEY_NAME_BUF_LEN];

/// Entry `idx` of the generated key names table (keycodes_table.c): the key
/// code, whether it is an alternative name, and the name.
fn key_names_entry(idx: c_int) -> (c_int, bool, NvimString) {
    let mut is_alt = false;
    let mut name = NvimString {
        data: null_mut(),
        size: 0,
    };
    // SAFETY: callers pass 0 <= idx < keycode_names_count(); the out
    // pointers are locals.
    let key = unsafe { keycode_names_entry(idx, &mut is_alt, &mut name) };
    (key, is_alt, name)
}

fn str_at(p: *mut c_char, size: usize) -> NvimString {
    NvimString { data: p, size }
}

/// Gets a key "chord" (key + modifiers) as a string, and optionally as structured `data`.
///
/// # Safety
/// `data` is NULL or valid. The result points to a static buffer that is
/// overwritten by the next call; main thread only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_special_key(
    mut c: c_int,
    mut modifiers: c_int,
    data: *mut keychord,
) -> *mut c_char {
    let base = (&raw mut KEY_NAME_STRING).cast::<c_char>();
    // Built here, then copied into the static buffer; `data` gets pointers
    // into the static buffer, as in C.
    let mut string = [0 as c_char; KEY_NAME_BUF_LEN];
    // SAFETY: `data` is NULL or valid (caller).
    let mut data = unsafe { data.as_mut() };
    let mut is_ascii_ctrl = false;

    string[0] = b'<' as c_char;
    let mut idx: usize = 1;

    // Key that stands for a normal character.
    if is_special(c) && key2termcap0(c) == KS_KEY {
        c = key2termcap1(c);
    }

    // Translate shifted special keys into unshifted keys and set modifier.
    // Same for CTRL and ALT modifiers.
    // SAFETY: `modifiers` is a local.
    c = unsafe { unsimplify_key(c, &mut modifiers) };

    // try to find the key in the special key table
    let table_idx = find_special_key_in_table(c);

    // When not a known special key, and not a printable character, try to
    // extract modifiers.
    // SAFETY: a plain C function of an int.
    if c > 0 && unsafe { utf_char2len(c) } == 1 {
        // SAFETY: a plain C function of an int.
        if table_idx < 0 && !unsafe { vim_isprintc(c) } && c < b' ' as c_int {
            c += b'@' as c_int;
            modifiers |= MOD_MASK_CTRL;

            is_ascii_ctrl = true;
        }
    }

    if let Some(d) = data.as_deref_mut() {
        d.mods = 0;
    }

    // translate the modifier into a string
    for e in mod_mask_table.iter().take_while(|e| e.name as u8 != b'A') {
        if (modifiers & c_int::from(e.mod_mask)) == c_int::from(e.mod_flag) {
            string[idx] = e.name;
            idx += 1;
            string[idx] = b'-' as c_char;
            idx += 1;

            if let Some(d) = data.as_deref_mut() {
                d.mods |= c_int::from(e.mod_flag);
            }
        }
    }

    if table_idx < 0 {
        // unknown special key, may output t_xx
        if is_special(c) {
            if let Some(d) = data.as_deref_mut() {
                d.key_alt = str_at(null_mut(), 0);
                d.key = str_at(base.wrapping_add(idx), 4);
            }

            string[idx] = b't' as c_char;
            string[idx + 1] = b'_' as c_char;
            string[idx + 2] = key2termcap0(c) as u8 as c_char;
            string[idx + 3] = key2termcap1(c) as u8 as c_char;
            idx += 4;
        } else {
            // Not a special key, only modifiers, output directly.
            // SAFETY: a plain C function of an int.
            let len = unsafe { utf_char2len(c) };
            // SAFETY: a plain C function of an int.
            if len == 1 && unsafe { vim_isprintc(c) } {
                if let Some(d) = data.as_deref_mut() {
                    if (b'A' as c_int..=b'Z' as c_int).contains(&c) {
                        d.key_mem = (c as c_char).wrapping_add(32);
                        d.key = str_at(&raw mut d.key_mem, 1);
                        if !is_ascii_ctrl {
                            d.mods |= MOD_MASK_SHIFT;
                        }
                        d.key_alt = str_at(base.wrapping_add(idx), len as usize);
                    } else {
                        d.key_alt = str_at(null_mut(), 0);
                        d.key = str_at(base.wrapping_add(idx), len as usize);
                    }
                }

                string[idx] = c as u8 as c_char;
                idx += 1;
            } else if len > 1 {
                if let Some(d) = data.as_deref_mut() {
                    d.key = str_at(base.wrapping_add(idx), len as usize);
                    d.key_alt = str_at(null_mut(), 0);
                }

                let p = string.as_mut_ptr().wrapping_add(idx);
                // SAFETY: a character is at most 6 bytes and the modifiers
                // take at most 13, so this stays inside `string`.
                idx += unsafe { utf_char2bytes(c, p) } as usize;
            } else {
                // SAFETY: returns a NUL-terminated static buffer.
                let s = unsafe { transchar(c) };
                // SAFETY: `s` is NUL-terminated.
                let s = unsafe { CStr::from_ptr(s) }.to_bytes();

                if let Some(d) = data.as_deref_mut() {
                    d.key_mem = c as c_char;
                    d.key = str_at(&raw mut d.key_mem, 1);
                    d.key_alt = str_at(base.wrapping_add(idx), s.len());
                }

                for &b in s {
                    string[idx] = b as c_char;
                    idx += 1;
                }
            }
        }
    } else {
        // use name of special key
        let (_, _, s) = key_names_entry(table_idx);

        if let Some(d) = data {
            if (0..=0x7f).contains(&c) {
                d.key_mem = c as c_char;
                d.key = str_at(&raw mut d.key_mem, 1);
                d.key_alt = s;
            } else {
                d.key = s;
                d.key_alt = str_at(null_mut(), 0);
            }
        }

        if s.size as c_int + idx as c_int + 2 <= MAX_KEY_NAME_LEN {
            // SAFETY: the name has `size` bytes of static data.
            let name = unsafe { core::slice::from_raw_parts(s.data, s.size) };
            string[idx..idx + s.size].copy_from_slice(name);
            idx += s.size;
        }
    }
    string[idx] = b'>' as c_char;
    idx += 1;
    string[idx] = NUL as c_char;

    // SAFETY: the static buffer has the same type; main thread only.
    unsafe { base.cast::<[c_char; KEY_NAME_BUF_LEN]>().write(string) };
    base
}

/// @return  String representing the key "chord" (key + modifiers).
///
/// # Safety
/// As for `get_special_key`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_special_key_name(c: c_int, modifiers: c_int) -> *mut c_char {
    // SAFETY: NULL data; same contract.
    unsafe { get_special_key(c, modifiers, null_mut()) }
}

/// Try translating a <> name ("keycode").
///
/// @param[in,out]  srcp  Source from which <> are translated. Is advanced to
///                       after the <> name if there is a match.
/// @param[in]  src_len  Length of the srcp.
/// @param[out]  dst  Location where translation result will be kept. It must
///                   be at least 19 bytes per "<x>" form.
/// @param[in]  flags  FSK_ values
/// @param[in]  escape_ks  escape K_SPECIAL bytes in the character
/// @param[out]  did_simplify  found <C-H>, etc.
///
/// @return Number of characters added to dst, zero for no match.
///
/// # Safety
/// As for `find_special_key`; `dst` must have room for the translation.
/// C: FUNC_ATTR_NONNULL_ARG(1, 3) FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trans_special(
    srcp: *mut *const c_char,
    src_len: usize,
    dst: *mut c_char,
    flags: c_int,
    escape_ks: bool,
    did_simplify: *mut bool,
) -> c_uint {
    debug_assert!(!srcp.is_null() && !dst.is_null());
    let mut modifiers: c_int = 0;
    // SAFETY: the caller's contract is find_special_key's.
    let key = unsafe { find_special_key(srcp, src_len, &mut modifiers, flags, did_simplify) };
    if key == 0 {
        return 0;
    }

    // SAFETY: `dst` has room (caller).
    unsafe { special_to_buf(key, modifiers, escape_ks, dst) }
}

/// Put the character sequence for "key" with "modifiers" into "dst" and return
/// the resulting length.
/// When "escape_ks" is true escape K_SPECIAL bytes in the character.
/// The sequence is not NUL terminated.
/// This is how characters in a string are encoded.
///
/// # Safety
/// `dst` must have room for the sequence (at most 3 + 3 * MB_MAXBYTES bytes).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn special_to_buf(
    key: c_int,
    modifiers: c_int,
    escape_ks: bool,
    dst: *mut c_char,
) -> c_uint {
    let mut dlen: usize = 0;
    let put = |dlen: &mut usize, b: u8| {
        let p = dst.wrapping_add(*dlen);
        // SAFETY: `dst` has room (caller).
        unsafe { p.write(b as c_char) };
        *dlen += 1;
    };

    // Put the appropriate modifier in a string.
    if modifiers != 0 {
        put(&mut dlen, K_SPECIAL);
        put(&mut dlen, KS_MODIFIER as u8);
        put(&mut dlen, modifiers as u8);
    }

    if is_special(key) {
        put(&mut dlen, K_SPECIAL);
        put(&mut dlen, key2termcap0(key) as u8);
        put(&mut dlen, key2termcap1(key) as u8);
    } else if escape_ks {
        // SAFETY: `dst + dlen` has room (caller).
        let after = unsafe { add_char2buf(key, dst.wrapping_add(dlen)) };
        let off = (after as isize).wrapping_sub(dst as isize);
        assert!(off >= 0 && off as u64 <= u64::from(c_uint::MAX));
        dlen = off as usize;
    } else {
        // SAFETY: `dst + dlen` has room (caller).
        dlen += unsafe { utf_char2bytes(key, dst.wrapping_add(dlen)) } as c_uint as usize;
    }

    dlen as c_uint
}

/// Try translating a <> name
///
/// @param[in,out]  srcp  Translated <> name. Is advanced to after the <> name.
/// @param[in]  src_len  srcp length.
/// @param[out]  modp  Location where information about modifiers is saved.
/// @param[in]  flags  FSK_ values
/// @param[out]  did_simplify  FSK_SIMPLIFY and found <C-H>, etc.
///
/// @return Key and modifiers or 0 if there is no match.
///
/// # Safety
/// `*srcp` points to `src_len` readable bytes followed by a NUL (like C,
/// this reads a few bytes past `src_len` in places). `modp` is valid,
/// `did_simplify` is NULL or valid.
/// C: FUNC_ATTR_WARN_UNUSED_RESULT FUNC_ATTR_NONNULL_ARG(1, 3).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn find_special_key(
    srcp: *mut *const c_char,
    src_len: usize,
    modp: *mut c_int,
    flags: c_int,
    did_simplify: *mut bool,
) -> c_int {
    debug_assert!(!srcp.is_null() && !modp.is_null());
    // SAFETY: `srcp` is valid (caller).
    let start = unsafe { *srcp };
    // Positions are offsets from `start`; `end` is the last byte.
    let end = (src_len as isize).wrapping_sub(1);
    let in_string = flags & FSK_IN_STRING != 0;
    let at = |i: isize| start.wrapping_offset(i);
    // SAFETY: every `b(i)` below reads at most a few bytes past the last
    // position checked against `end`, inside the caller's string, as in C.
    let b = |i: isize| unsafe { ch(at(i)) };
    let mut l: c_int = 0;

    if src_len == 0 {
        return 0;
    }

    let mut src: isize = 0;
    if b(0) != b'<' as c_int {
        return 0;
    }
    if b(1) == b'*' as c_int {
        // <*xxx>: do not simplify
        src += 1;
    }

    // Find end of modifier list
    let mut last_dash = src;
    let mut bp = src + 1;
    while bp <= end && (b(bp) == b'-' as c_int || ascii_isident(b(bp))) {
        if b(bp) == b'-' as c_int {
            last_dash = bp;
            if bp < end {
                // SAFETY: `bp + 1 <= end` is inside the source.
                l = unsafe { utfc_ptr2len_len(at(bp + 1), (end - bp) as c_int + 1) };
                // Anything accepted, like <C-?>.
                // <C-"> or <M-"> are not special in strings as " is
                // the string delimiter. With a backslash it works: <M-\">
                if end - bp > l as isize
                    && !(in_string && b(bp + 1) == b'"' as c_int)
                    && b(bp + l as isize + 1) == b'>' as c_int
                {
                    bp += l as isize;
                } else if end - bp > 2
                    && in_string
                    && b(bp + 1) == b'\\' as c_int
                    && b(bp + 2) == b'"' as c_int
                    && b(bp + 3) == b'>' as c_int
                {
                    bp += 2;
                }
            }
        }
        if end - bp > 3 && b(bp) == b't' as c_int && b(bp + 1) == b'_' as c_int {
            bp += 3; // skip t_xx, xx may be '-' or '>'
        } else if end - bp > 4
            // SAFETY: `bp + 4 <= end` is inside the source.
            && unsafe { strncasecmp(at(bp), c"char-".as_ptr(), 5) } == 0
        {
            // SAFETY: a NUL-terminated string; `l` is a local.
            unsafe {
                vim_str2nr(
                    at(bp + 5),
                    null_mut(),
                    &mut l,
                    STR2NR_ALL,
                    null_mut(),
                    null_mut(),
                    0,
                    true,
                    null_mut(),
                )
            };
            if l == 0 {
                emsg_tr((&raw const e_invarg).cast());
                return 0;
            }
            bp += l as isize + 5;
            break;
        }
        bp += 1;
    }

    if bp <= end && b(bp) == b'>' as c_int {
        // found matching '>'
        let mut key: c_int;
        let end_of_name = bp + 1;

        // Which modifiers are given?
        let mut modifiers: c_int = 0x0;
        bp = src + 1;
        while bp < last_dash {
            if b(bp) != b'-' as c_int {
                let bit = name_to_mod_mask(c_int::from(b(bp) as u8));
                if bit == 0x0 {
                    break; // Illegal modifier name
                }
                modifiers |= bit;
            }
            bp += 1;
        }

        // Legal modifier name.
        if bp >= last_dash {
            // SAFETY: NUL-terminated strings (strncasecmp stops at a NUL).
            if unsafe { strncasecmp(at(last_dash + 1), c"char-".as_ptr(), 5) } == 0
                && ascii_isdigit(b(last_dash + 6))
            {
                // <Char-123> or <Char-033> or <Char-0x33>
                let mut n: uvarnumber_T = 0;
                // SAFETY: a NUL-terminated string; `l` and `n` are locals.
                unsafe {
                    vim_str2nr(
                        at(last_dash + 6),
                        null_mut(),
                        &mut l,
                        STR2NR_ALL,
                        null_mut(),
                        &mut n,
                        0,
                        true,
                        null_mut(),
                    )
                };
                if l == 0 {
                    emsg_tr((&raw const e_invarg).cast());
                    return 0;
                }
                key = n as c_int;
            } else {
                let mut off: isize = 1;

                // Modifier with single letter, or special key name.
                if in_string
                    && b(last_dash + 1) == b'\\' as c_int
                    && b(last_dash + 2) == b'"' as c_int
                {
                    // Special case for a double-quoted string
                    off = 2;
                    l = 2;
                } else {
                    // SAFETY: a NUL-terminated string.
                    l = unsafe { utfc_ptr2len(at(last_dash + 1)) };
                }
                if modifiers != 0 && b(last_dash + l as isize + 1) == b'>' as c_int {
                    // SAFETY: a NUL-terminated string.
                    key = unsafe { utf_ptr2char(at(last_dash + off)) };
                } else {
                    // SAFETY: a NUL-terminated string.
                    key = unsafe { get_special_key_code(at(last_dash + off)) };
                    if flags & FSK_KEEP_X_KEY == 0 {
                        key = handle_x_keys(key);
                    }
                }
            }

            // get_special_key_code() may return NUL for invalid
            // special key name.
            if key != NUL as c_int {
                // Only use a modifier when there is no special key code that
                // includes the modifier.
                // SAFETY: `modifiers` is a local.
                key = unsafe { simplify_key(key, &mut modifiers) };

                if flags & FSK_KEYCODE == 0 {
                    // don't want keycode, use single byte code
                    if key == K_BS {
                        key = BS;
                    } else if key == K_DEL || key == K_KDEL {
                        key = DEL;
                    }
                }

                // Normal Key with modifier:
                // Try to make a single byte code (except for Alt/Meta modifiers).
                if !is_special(key) {
                    key = extract_modifiers(
                        key,
                        &mut modifiers,
                        flags & FSK_SIMPLIFY != 0,
                        did_simplify,
                    );
                }

                // SAFETY: `modp` is valid (caller).
                unsafe { *modp = modifiers };
                // SAFETY: `srcp` is valid (caller).
                unsafe { *srcp = at(end_of_name) };
                return key;
            }
        }
    }
    0
}

/// Try to include modifiers (except alt/meta) in the key.
/// Changes "Shift-a" to 'A', "Ctrl-@" to <Nul>, etc.
/// @param[in]  simplify  if false, don't do Ctrl
/// @param[out]  did_simplify  set when it is not NULL and "simplify" is true and
///                            Ctrl is removed from modifiers
fn extract_modifiers(
    mut key: c_int,
    modp: &mut c_int,
    simplify: bool,
    did_simplify: *mut bool,
) -> c_int {
    let mut modifiers = *modp;

    if (modifiers & MOD_MASK_SHIFT) != 0 && ascii_isalpha(key) {
        key = toupper_asc(key);
        // With <C-S-a> we keep the shift modifier.
        // With <S-a>, <A-S-a> and <S-A> we don't keep the shift modifier.
        if modifiers & MOD_MASK_CTRL == 0 {
            modifiers &= !MOD_MASK_SHIFT;
        }
    }

    // <C-H> and <C-h> mean the same thing, always use "H"
    if (modifiers & MOD_MASK_CTRL) != 0 && ascii_isalpha(key) {
        key = toupper_asc(key);
    }

    if simplify
        && (modifiers & MOD_MASK_CTRL) != 0
        && ((key >= b'?' as c_int && key <= b'_' as c_int) || ascii_isalpha(key))
    {
        key = ctrl_chr(key);
        modifiers &= !MOD_MASK_CTRL;
        if key == NUL as c_int {
            // <C-@> is <Nul>
            key = K_ZERO;
        }
        // SAFETY: NULL or valid (find_special_key's caller).
        if let Some(d) = unsafe { did_simplify.as_mut() } {
            *d = true;
        }
    }

    *modp = modifiers;
    key
}

/// Try to find key "c" in the special key table.
/// @return  the index when found, -1 when not found.
#[unsafe(no_mangle)]
pub extern "C" fn find_special_key_in_table(c: c_int) -> c_int {
    // SAFETY: no arguments; returns the table size.
    let n = unsafe { keycode_names_count() };
    for i in 0..n {
        let (key, is_alt, _) = key_names_entry(i);
        if c == key && !is_alt {
            return i;
        }
    }

    -1
}

/// Find the special key with the given name
///
/// @param[in]  name  Name of the special. Does not have to end with NUL, it is
///                   assumed to end before the first non-idchar. If name starts
///                   with "t_" the next two characters are interpreted as
///                   a termcap name.
///
/// @return Key code or 0 if not found.
///
/// # Safety
/// `name` is a readable string that ends at a non-idchar (e.g. NUL).
/// C: FUNC_ATTR_NONNULL_ALL FUNC_ATTR_PURE FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_special_key_code(name: *const c_char) -> c_int {
    debug_assert!(!name.is_null());
    // SAFETY: the reads below stop at the first NUL or non-idchar, as in C.
    let n = |i: usize| unsafe { ub(name.wrapping_add(i)) };
    if n(0) == b't' && n(1) == b'_' && n(2) != NUL && n(3) != NUL {
        return termcap2key(c_int::from(n(2)), c_int::from(n(3)));
    }

    let mut len = 0;
    // SAFETY: as above.
    while ascii_isident(unsafe { ch(name.wrapping_add(len)) }) {
        len += 1;
    }

    // SAFETY: `name` has `len` readable bytes.
    let idx = unsafe { get_special_key_code_hash(name, len) };
    if idx >= 0 { key_names_entry(idx).0 } else { 0 }
}

/// Look up the given mouse code to return the relevant information in the other arguments.
/// @return  which button is down or was released.
///
/// # Safety
/// `is_click` and `is_drag` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_mouse_button(
    code: c_int,
    is_click: *mut bool,
    is_drag: *mut bool,
) -> c_int {
    for e in MOUSE_TABLE.iter().take_while(|e| e.pseudo_code != 0) {
        if code == e.pseudo_code as c_int {
            // SAFETY: valid pointers (caller).
            unsafe { *is_click = e.is_click };
            // SAFETY: valid pointers (caller).
            unsafe { *is_drag = e.is_drag };
            return e.button;
        }
    }
    0 // Shouldn't get here
}

/// Encode `<key>` notation into Nvim's internal key representation. (Does NOT process raw terminal
/// escape sequences, despite the legacy "termcode" terminology.)
///
/// Parses keycode notation like `<C-Up>`, `<CR>`, `<Esc>`, `<F1>`, `<Leader>`, `<SID>`, and emits
/// the corresponding K_SPECIAL byte sequences. Used for the lhs/rhs of mappings, the rhs of menu
/// commands, and feedkeys input. K_SPECIAL by itself is replaced by K_SPECIAL KS_SPECIAL KE_FILLER.
///
/// Also handles `<C-v>` / backslash literal escapes (per 'cpoptions'), `<Leader>`/`<LocalLeader>`
/// expansion, `<SID>` script-id substitution, and (unless REPTERM_NO_SIMPLIFY) simplifications like
/// `<C-H>` => 0x08.
///
/// When "flags" has REPTERM_FROM_PART, trailing <C-v> is included, otherwise it is removed (to make
/// ":map xx ^V" map xx to nothing). When cpo_val contains kCpoBslash, a backslash can be used in
/// place of <C-v>. All other <C-v> characters are removed.
///
/// @param[in]  from  What characters to replace.
/// @param[in]  from_len  Length of the "from" argument.
/// @param[out]  bufp  Location where results were saved in case of success (allocated).
///                    If `*bufp` is non-NULL, it will be used directly,
///                    and is assumed to be 128 bytes long (enough for transcoding LHS of mapping),
///                    and will be set to NULL in case of failure.
/// @param[in]  sid_arg  Script ID to use for <SID>, or 0 to use current_sctx
/// @param[in]  flags  REPTERM_FROM_PART    see above
///                    REPTERM_DO_LT        also translate <lt>
///                    REPTERM_NO_SPECIAL   do not accept <key> notation
///                    REPTERM_NO_SIMPLIFY  do not simplify <C-H> into 0x08, etc.
/// @param[out]  did_simplify  set when some <C-H> code was simplified, unless it is NULL.
/// @param[in]  cpo_val  The value of 'cpoptions' to use. Only kCpoBslash matters.
///
/// @return  The same as what `*bufp` is set to.
///
/// # Safety
/// `from` has `from_len` readable bytes followed by a NUL; `bufp` is valid
/// and `*bufp` is NULL or a 128-byte buffer; `did_simplify` is NULL or
/// valid; `cpo_val` is a C string. C: FUNC_ATTR_NONNULL_ARG(1, 3, 7).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn replace_termcodes(
    from: *const c_char,
    from_len: usize,
    bufp: *mut *mut c_char,
    sid_arg: scid_T,
    flags: c_int,
    did_simplify: *mut bool,
    cpo_val: *const c_char,
) -> *mut c_char {
    debug_assert!(!from.is_null() && !bufp.is_null() && !cpo_val.is_null());
    let mut dlen: usize = 0;
    // Positions are offsets from `from`; `end` is the last byte.
    let end = (from_len as isize).wrapping_sub(1);
    let at = |i: isize| from.wrapping_offset(i);

    // backslash is a special character
    // SAFETY: a C string.
    let do_backslash = unsafe { vim_strchr(cpo_val, CPO_BSLASH) }.is_null();
    let do_special = flags & REPTERM_NO_SPECIAL == 0;

    // SAFETY: `bufp` is valid (caller).
    let allocated = unsafe { *bufp }.is_null();

    // Allocate space for the translation.  Worst case a single character is
    // replaced by 6 bytes (shifted special key), plus a NUL at the end.
    let buf_len: usize = if allocated { from_len * 6 + 1 } else { 128 };
    // buffer for resulting string
    let result: *mut c_char = if allocated {
        // SAFETY: plain allocation.
        unsafe { xmalloc(buf_len) }.cast()
    } else {
        // SAFETY: `bufp` is valid (caller).
        unsafe { *bufp }
    };

    // Writes one byte at result[dlen]. There is room as in C: the 6x worst
    // case for an allocated buffer, `dlen + 64 <= 128` for the caller's.
    let put = |dlen: &mut usize, b: c_char| {
        let p = result.wrapping_add(*dlen);
        // SAFETY: inside `result` (see above).
        unsafe { p.write(b) };
        *dlen += 1;
    };

    let mut src: isize = 0;

    // Copy each byte from *from to result[dlen]
    while src <= end {
        if !allocated && dlen + 64 > buf_len {
            return null_mut();
        }
        // Check for special <> keycodes, like "<C-S-LeftMouse>"
        if do_special
            && ((flags & REPTERM_DO_LT) != 0
                || ((end - src) >= 3
                    // SAFETY: `src + 3 <= end` is inside `from`.
                    && unsafe { core::slice::from_raw_parts(at(src).cast::<u8>(), 4) } != b"<lt>"))
        {
            // Change <SID>Func to K_SNR <script-nr> _Func.  This name is used
            // for script-local user functions.
            // (room: 5 * 6 = 30 bytes; needed: 3 + <nr> + 1 <= 14)
            // SAFETY: `src + 4 <= end` is inside `from`.
            if end - src >= 4 && unsafe { strncasecmp(at(src), c"<SID>".as_ptr(), 5) } == 0 {
                // SAFETY: a C global; main thread only.
                let cur_sid = unsafe { (&raw const current_sctx).read() }.sc_sid;
                if sid_arg < 0 || (sid_arg == 0 && cur_sid <= 0) {
                    emsg_tr((&raw const e_usingsid).cast());
                } else {
                    let sid = if sid_arg != 0 { sid_arg } else { cur_sid };
                    src += 5;
                    put(&mut dlen, K_SPECIAL as c_char);
                    put(&mut dlen, KS_EXTRA as u8 as c_char);
                    put(&mut dlen, key_extra::KE_SNR as c_char);
                    let p = result.wrapping_add(dlen);
                    // SAFETY: `p` has `buf_len - dlen` bytes; "%d" takes an int.
                    let n = unsafe { snprintf(p, (buf_len - dlen) as _, c"%d".as_ptr(), sid) };
                    // strlen() of what snprintf wrote, as in C.
                    dlen += (n.max(0) as usize).min(buf_len - dlen - 1);
                    put(&mut dlen, b'_' as c_char);
                    continue;
                }
            }

            let fsk = FSK_KEYCODE
                | if flags & REPTERM_NO_SIMPLIFY != 0 {
                    0
                } else {
                    FSK_SIMPLIFY
                };
            let mut s = at(src);
            // SAFETY: `s` has `end - src + 1` bytes; `result + dlen` has room
            // for one key (as in C).
            let slen = unsafe {
                trans_special(
                    &mut s,
                    (end - src) as usize + 1,
                    result.wrapping_add(dlen),
                    fsk,
                    true,
                    did_simplify,
                )
            };
            src = (s as isize).wrapping_sub(from as isize);
            if slen != 0 {
                dlen += slen as usize;
                continue;
            }
        }

        if do_special {
            // Replace <Leader> by the value of "mapleader".
            // Replace <LocalLeader> by the value of "maplocalleader".
            // If "mapleader" or "maplocalleader" isn't set use a backslash.
            let is_leader = end - src >= 7
                // SAFETY: `src + 7 <= end` is inside `from`.
                && unsafe { strncasecmp(at(src), c"<Leader>".as_ptr(), 8) } == 0;
            let (len, p): (isize, *mut c_char) = if is_leader {
                // SAFETY: a C string name.
                (8, unsafe { get_var_value(c"g:mapleader".as_ptr()) })
            } else if end - src >= 12
                // SAFETY: `src + 12 <= end` is inside `from`.
                && unsafe { strncasecmp(at(src), c"<LocalLeader>".as_ptr(), 13) } == 0
            {
                // SAFETY: a C string name.
                (13, unsafe { get_var_value(c"g:maplocalleader".as_ptr()) })
            } else {
                (0, null_mut())
            };

            if len != 0 {
                // Allow up to 8 * 6 characters for "mapleader".
                let s: &[u8] = if p.is_null() {
                    b"\\"
                } else {
                    // SAFETY: a variable's string value, NUL-terminated.
                    let v = unsafe { CStr::from_ptr(p) }.to_bytes();
                    if v.is_empty() || v.len() > 8 * 6 {
                        b"\\"
                    } else {
                        v
                    }
                };
                for &c in s {
                    put(&mut dlen, c as c_char);
                }
                src += len;
                continue;
            }
        }

        // Remove CTRL-V and ignore the next character.
        // For "from" side the CTRL-V at the end is included, for the "to"
        // part it is removed.
        // If 'cpoptions' does not contain 'B', also accept a backslash.
        // SAFETY: `src <= end` is inside `from`.
        let key = unsafe { ub(at(src)) };
        if key == CTRL_V || (do_backslash && key == b'\\') {
            src += 1; // skip CTRL-V or backslash
            if src > end {
                if flags & REPTERM_FROM_PART != 0 {
                    put(&mut dlen, key as c_char);
                }
                break;
            }
        }

        // skip multibyte char correctly
        // SAFETY: `src <= end` is inside `from`.
        let mut i = unsafe { utfc_ptr2len_len(at(src), (end - src) as c_int + 1) };
        while i > 0 {
            // If the character is K_SPECIAL, replace it with K_SPECIAL
            // KS_SPECIAL KE_FILLER.
            // SAFETY: inside the character just measured.
            let c = unsafe { ub(at(src)) };
            if c == K_SPECIAL {
                put(&mut dlen, K_SPECIAL as c_char);
                put(&mut dlen, KS_SPECIAL as u8 as c_char);
                put(&mut dlen, KE_FILLER as c_char);
            } else {
                put(&mut dlen, c as c_char);
            }
            src += 1;
            i -= 1;
        }
    }
    // The NUL; `dlen` is then the size including it.
    put(&mut dlen, NUL as c_char);

    if allocated {
        // SAFETY: `result` came from xmalloc.
        let r = unsafe { xrealloc(result.cast(), dlen) };
        // SAFETY: `bufp` is valid (caller).
        unsafe { *bufp = r.cast() };
    }

    // SAFETY: `bufp` is valid (caller).
    unsafe { *bufp }
}

/// Add character "c" to buffer "s"
///
/// Escapes the special meaning of K_SPECIAL, handles multi-byte
/// characters.
///
/// @param[in]  c  Character to add.
/// @param[out]  s  Buffer to add to. Must have at least MB_MAXBYTES + 1 bytes.
///
/// @return Pointer to after the added bytes.
///
/// # Safety
/// `s` must have room for the escaped character.
/// C: FUNC_ATTR_NONNULL_ALL FUNC_ATTR_WARN_UNUSED_RESULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn add_char2buf(c: c_int, s: *mut c_char) -> *mut c_char {
    debug_assert!(!s.is_null());
    let mut temp = [0 as c_char; MB_MAXBYTES + 1];
    // SAFETY: `temp` has MB_MAXBYTES + 1 bytes.
    let len = unsafe { utf_char2bytes(c, temp.as_mut_ptr()) };
    let mut d = s;
    let mut put = |b: u8| {
        // SAFETY: `s` has room (caller).
        unsafe { d.write(b as c_char) };
        d = d.wrapping_add(1);
    };
    for &t in temp.iter().take(len.max(0) as usize) {
        let c = t as u8;
        // Need to escape K_SPECIAL like in the typeahead buffer.
        if c == K_SPECIAL {
            put(K_SPECIAL);
            put(KS_SPECIAL as u8);
            put(KE_FILLER);
        } else {
            put(c);
        }
    }
    d
}

/// Copy "p" to allocated memory, escaping K_SPECIAL so that the result
/// can be put in the typeahead buffer.
///
/// # Safety
/// `p` must be a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_strsave_escape_ks(p: *mut c_char) -> *mut c_char {
    // Need a buffer to hold up to three times as much.  Four in case of an
    // illegal utf-8 byte:
    // 0xc0 -> 0xc3 - 0x80 -> 0xc3 K_SPECIAL KS_SPECIAL KE_FILLER
    // SAFETY: `p` is a C string.
    let n = unsafe { CStr::from_ptr(p) }.count_bytes();
    // SAFETY: plain allocation.
    let res: *mut c_char = unsafe { xmalloc(n * 4 + 1) }.cast();
    let mut d = res;
    let mut s = p;
    // SAFETY: `s` stays inside `p`, and `s[1]`/`s[2]` are read only after
    // the byte before them was not NUL.
    let rd = |s: *mut c_char, i: usize| unsafe { ub(s.wrapping_add(i)) };
    while rd(s, 0) != NUL {
        if rd(s, 0) == K_SPECIAL && rd(s, 1) != NUL && rd(s, 2) != NUL {
            // Copy special key unmodified.
            for _ in 0..3 {
                let b = rd(s, 0);
                // SAFETY: `d` stays inside `res` (4 bytes per input byte).
                unsafe { d.write(b as c_char) };
                d = d.wrapping_add(1);
                s = s.wrapping_add(1);
            }
        } else {
            // Add character, possibly multi-byte to destination, escaping
            // K_SPECIAL. Be careful, it can be an illegal byte!
            // SAFETY: `s` is a C string.
            let c = unsafe { utf_ptr2char(s) };
            // SAFETY: `d` has room (see above).
            d = unsafe { add_char2buf(c, d) };
            // SAFETY: `s` is a C string.
            s = s.wrapping_add(unsafe { utf_ptr2len(s) } as usize);
        }
    }
    // SAFETY: `d` stays inside `res`.
    unsafe { d.write(0) };

    res
}

/// Remove escaping from K_SPECIAL characters.  Reverse of
/// vim_strsave_escape_ks().  Works in-place.
/// Returns the number of bytes in the unescaped string.
///
/// # Safety
/// `p` must be a writable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vim_unescape_ks(p: *mut c_char) -> usize {
    let mut s = p.cast::<u8>();
    let mut d = p.cast::<u8>();
    // SAFETY: `s` stays inside the string, and `s[1]`/`s[2]` are read only
    // after the byte before them matched (so was not NUL).
    let rd = |s: *mut u8, i: usize| unsafe { s.wrapping_add(i).read() };

    while rd(s, 0) != NUL {
        if rd(s, 0) == K_SPECIAL && rd(s, 1) == KS_SPECIAL as u8 && rd(s, 2) == KE_FILLER {
            // SAFETY: `d <= s`, inside the string.
            unsafe { d.write(K_SPECIAL) };
            d = d.wrapping_add(1);
            s = s.wrapping_add(3);
        } else {
            let b = rd(s, 0);
            // SAFETY: `d <= s`, inside the string.
            unsafe { d.write(b) };
            d = d.wrapping_add(1);
            s = s.wrapping_add(1);
        }
    }
    // SAFETY: `d <= s`, inside the string.
    unsafe { d.write(NUL) };
    (d as usize) - (p as usize)
}
