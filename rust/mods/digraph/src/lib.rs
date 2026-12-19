//! Rust port of `src/nvim/digraph.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/digraph.rs.h (cbindgen).
//!
//! Digraphs (`CTRL-K {char1} {char2}`, `:digraphs`, `digraph_*()`) and the
//! 'keymap' option (`:loadkeymap`). The default table is the C one, in the C
//! order: `:digraphs` and `digraph_getlist()` list it in that order, user
//! digraphs after it. User digraphs live in a `garray_T` of `digr_T` (same
//! layout as C), searched before the defaults. The statics are `static mut`
//! at a fixed address (plan Q8), main thread only; `get_digraph_for_char`
//! still returns its static buffer.
//!
//! `keymap_unload` sizes its `:lunmap` buffer `KMAP_LLEN + 11`, so any key
//! that `:loadkeymap` accepts is unmapped (foundry/DIVERGENCE.md, #28).
//!
//! `buf_T`, `win_T` and `exarg_T` stay opaque to Rust; the fields used here
//! are reached through their C offsets (nvim-sys wrapper.h).

use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr::null_mut;
use nvim_mod_os_input::fast_breakcheck;
use nvim_sys::{
    BoolVarValue, Columns, EvalFuncData, FAIL, LineGetter, OK, VarType, add_to_showcmd, allow_keys,
    buf_T, char2cells, cmdline_star, curbuf, curwin, do_cmdline_cmd, do_map, e_number_exp, emsg,
    emsg_skip, eval_to_string, exarg_T, ga_clear, ga_grow, ga_init, garray_T, getdigits_int,
    getline_equal, getsourceline, gettext, got_int, hlf_T, list_T, listitem_T, mb_cptr2char_adv,
    msg_advance, msg_col, msg_ext_set_kind, msg_outtrans, msg_putchar, no_mapping,
    nvim_cmdhist_consts, nvim_digraph_consts, nvim_digraph_offsets, nvim_list_offsets, p_cpo, p_dg,
    p_enc, plain_vgetc, putcmdline, semsg, skiptowhite, skipwhite, source_runtime,
    status_redraw_curbuf, tv_check_for_opt_bool_arg, tv_get_bool, tv_get_string_buf_chk,
    tv_get_string_chk, tv_list_alloc, tv_list_alloc_ret, tv_list_append_list,
    tv_list_append_string, typval_T, utf_char2bytes, utf8proc_grapheme_break, vim_snprintf, win_T,
    xfree, xmalloc, xmemdupz, xstrdup,
};

type ResultT = c_int;

/// `digr_T`: one digraph. User digraphs are stored in a `garray_T` of these,
/// so the layout is the C one.
#[repr(C)]
#[derive(Clone, Copy)]
struct DigrT {
    char1: u8,
    char2: u8,
    result: ResultT,
}

const fn d(char1: u8, char2: u8, result: ResultT) -> DigrT {
    DigrT {
        char1,
        char2,
        result,
    }
}

/// `kmap_T`: one entry of `b_kmap_ga`.
#[repr(C)]
struct KmapT {
    from: *mut c_char,
    to: *mut c_char,
}

const NUL: c_char = 0;
const ESC: c_int = 0x1b;
const CTRL_H: c_int = 8;
/// K_BS (keycodes.h): `TERMCAP2KEY('k', 'b')`
const K_BS: c_int = -(b'k' as c_int + ((b'b' as c_int) << 8));
const NUMBUFLEN: usize = nvim_cmdhist_consts::NVIM_NUMBUFLEN as usize;
const MB_MAXCHAR: usize = nvim_digraph_consts::NVIM_MB_MAXCHAR as usize;
const MAPTYPE_MAP: c_int = nvim_digraph_consts::NVIM_MAPTYPE_MAP as c_int;
const MAPTYPE_UNMAP: c_int = nvim_digraph_consts::NVIM_MAPTYPE_UNMAP as c_int;
const MODE_LANGMAP: c_int = nvim_digraph_consts::NVIM_MODE_LANGMAP as c_int;
const KEYMAP_INIT: i16 = nvim_digraph_consts::NVIM_KEYMAP_INIT as i16;
const KEYMAP_LOADED: i16 = nvim_digraph_consts::NVIM_KEYMAP_LOADED as i16;
const B_IMODE_LMAP: i64 = nvim_digraph_consts::NVIM_B_IMODE_LMAP as i64;
const HLF_CM: c_int = hlf_T::HLF_CM as c_int;
const HLF_8: c_int = hlf_T::HLF_8 as c_int;
/// KMAP_LLEN: max length of "to" and "from" together
const KMAP_LLEN: usize = 200;

const E_DIGRAPH_MUST_BE_JUST_TWO_CHARACTERS_STR: &CStr =
    c"E1214: Digraph must be just two characters: %s";
const E_DIGRAPH_ARGUMENT_MUST_BE_ONE_CHARACTER_STR: &CStr =
    c"E1215: Digraph must be one character: %s";
const E_DIGRAPH_SETLIST_ARGUMENT_MUST_BE_LIST_OF_LISTS_WITH_TWO_ITEMS: &CStr =
    c"E1216: digraph_setlist() argument must be a list of lists with two items";

/// digraphs added by the user. Main thread only (plan Q8).
static mut USER_DIGRAPHS: garray_T = garray_T {
    ga_len: 0,
    ga_maxlen: 0,
    ga_itemsize: size_of::<DigrT>() as c_int,
    ga_growsize: 10,
    ga_data: null_mut(),
};

/// `do_digraph`'s function-local statics: the character before K_BS, and
/// the last typed character.
static mut BACKSPACED: c_int = 0;
static mut LASTCHAR: c_int = 0;

/// `get_digraph_for_char`'s static return buffer (plan Q8).
static mut DIGRAPH_FOR_CHAR: [c_char; 3] = [0; 3];

// DG_START_* (the #defines inside the C table): where each header of
// `:digraphs!` starts.
const DG_START_LATIN: ResultT = 0xa1;
const DG_START_GREEK: ResultT = 0x0386;
const DG_START_CYRILLIC: ResultT = 0x0401;
const DG_START_HEBREW: ResultT = 0x05d0;
const DG_START_ARABIC: ResultT = 0x060c;
const DG_START_LATIN_EXTENDED: ResultT = 0x1e02;
const DG_START_GREEK_EXTENDED: ResultT = 0x1f00;
const DG_START_PUNCTUATION: ResultT = 0x2002;
const DG_START_SUB_SUPER: ResultT = 0x2070;
const DG_START_CURRENCY: ResultT = 0x20a4;
const DG_START_OTHER1: ResultT = 0x2103;
const DG_START_ROMAN: ResultT = 0x2160;
const DG_START_ARROWS: ResultT = 0x2190;
const DG_START_MATH: ResultT = 0x2200;
const DG_START_TECHNICAL: ResultT = 0x2302;
const DG_START_OTHER2: ResultT = 0x2423;
const DG_START_DRAWING: ResultT = 0x2500;
const DG_START_BLOCK: ResultT = 0x2580;
const DG_START_SHAPES: ResultT = 0x25a0;
const DG_START_SYMBOLS: ResultT = 0x2605;
const DG_START_DINGBATS: ResultT = 0x2713;
const DG_START_CJK_SYMBOLS: ResultT = 0x3000;
const DG_START_HIRAGANA: ResultT = 0x3041;
const DG_START_KATAKANA: ResultT = 0x30a1;
const DG_START_BOPOMOFO: ResultT = 0x3105;
const DG_START_OTHER3: ResultT = 0x3220;

/// The default digraphs, from RFC1345 (also work for ISO-8859-1 aka latin1),
/// in the C order, ending with a `{ NUL, NUL, NUL }` entry. Only read.
static DIGRAPHDEFAULT: [DigrT; 1367] = [
    // digraphs for Unicode from RFC1345
    // (also work for ISO-8859-1 aka latin1)
    d(b'N', b'U', 0x0a), // LF for NUL
    d(b'S', b'H', 0x01),
    d(b'S', b'X', 0x02),
    d(b'E', b'X', 0x03),
    d(b'E', b'T', 0x04),
    d(b'E', b'Q', 0x05),
    d(b'A', b'K', 0x06),
    d(b'B', b'L', 0x07),
    d(b'B', b'S', 0x08),
    d(b'H', b'T', 0x09),
    d(b'L', b'F', 0x0a),
    d(b'V', b'T', 0x0b),
    d(b'F', b'F', 0x0c),
    d(b'C', b'R', 0x0d),
    d(b'S', b'O', 0x0e),
    d(b'S', b'I', 0x0f),
    d(b'D', b'L', 0x10),
    d(b'D', b'1', 0x11),
    d(b'D', b'2', 0x12),
    d(b'D', b'3', 0x13),
    d(b'D', b'4', 0x14),
    d(b'N', b'K', 0x15),
    d(b'S', b'Y', 0x16),
    d(b'E', b'B', 0x17),
    d(b'C', b'N', 0x18),
    d(b'E', b'M', 0x19),
    d(b'S', b'B', 0x1a),
    d(b'E', b'C', 0x1b),
    d(b'F', b'S', 0x1c),
    d(b'G', b'S', 0x1d),
    d(b'R', b'S', 0x1e),
    d(b'U', b'S', 0x1f),
    d(b'S', b'P', 0x20),
    d(b'N', b'b', 0x23),
    d(b'D', b'O', 0x24),
    d(b'A', b't', 0x40),
    d(b'<', b'(', 0x5b),
    d(b'/', b'/', 0x5c),
    d(b')', b'>', 0x5d),
    d(b'\'', b'>', 0x5e),
    d(b'\'', b'!', 0x60),
    d(b'(', b'!', 0x7b),
    d(b'!', b'!', 0x7c),
    d(b'!', b')', 0x7d),
    d(b'\'', b'?', 0x7e),
    d(b'D', b'T', 0x7f),
    d(b'P', b'A', 0x80),
    d(b'H', b'O', 0x81),
    d(b'B', b'H', 0x82),
    d(b'N', b'H', 0x83),
    d(b'I', b'N', 0x84),
    d(b'N', b'L', 0x85),
    d(b'S', b'A', 0x86),
    d(b'E', b'S', 0x87),
    d(b'H', b'S', 0x88),
    d(b'H', b'J', 0x89),
    d(b'V', b'S', 0x8a),
    d(b'P', b'D', 0x8b),
    d(b'P', b'U', 0x8c),
    d(b'R', b'I', 0x8d),
    d(b'S', b'2', 0x8e),
    d(b'S', b'3', 0x8f),
    d(b'D', b'C', 0x90),
    d(b'P', b'1', 0x91),
    d(b'P', b'2', 0x92),
    d(b'T', b'S', 0x93),
    d(b'C', b'C', 0x94),
    d(b'M', b'W', 0x95),
    d(b'S', b'G', 0x96),
    d(b'E', b'G', 0x97),
    d(b'S', b'S', 0x98),
    d(b'G', b'C', 0x99),
    d(b'S', b'C', 0x9a),
    d(b'C', b'I', 0x9b),
    d(b'S', b'T', 0x9c),
    d(b'O', b'C', 0x9d),
    d(b'P', b'M', 0x9e),
    d(b'A', b'C', 0x9f),
    d(b'N', b'S', 0xa0),
    // DG_START_LATIN
    d(b'!', b'I', 0xa1),
    d(b'~', b'!', 0xa1), // ¡ Vim 5.x compatible
    d(b'C', b't', 0xa2),
    d(b'c', b'|', 0xa2), // ¢ Vim 5.x compatible
    d(b'P', b'd', 0xa3),
    d(b'$', b'$', 0xa3), // £ Vim 5.x compatible
    d(b'C', b'u', 0xa4),
    d(b'o', b'x', 0xa4), // ¤ Vim 5.x compatible
    d(b'Y', b'e', 0xa5),
    d(b'Y', b'-', 0xa5), // ¥ Vim 5.x compatible
    d(b'B', b'B', 0xa6),
    d(b'|', b'|', 0xa6), // ¦ Vim 5.x compatible
    d(b'S', b'E', 0xa7),
    d(b'\'', b':', 0xa8),
    d(b'C', b'o', 0xa9),
    d(b'c', b'O', 0xa9), // © Vim 5.x compatible
    d(b'-', b'a', 0xaa),
    d(b'<', b'<', 0xab),
    d(b'N', b'O', 0xac),
    d(b'-', b',', 0xac), // ¬ Vim 5.x compatible
    d(b'-', b'-', 0xad),
    d(b'R', b'g', 0xae),
    d(b'\'', b'm', 0xaf),
    d(b'-', b'=', 0xaf), // ¯ Vim 5.x compatible
    d(b'D', b'G', 0xb0),
    d(b'~', b'o', 0xb0), // ° Vim 5.x compatible
    d(b'+', b'-', 0xb1),
    d(b'2', b'S', 0xb2),
    d(b'2', b'2', 0xb2), // ² Vim 5.x compatible
    d(b'3', b'S', 0xb3),
    d(b'3', b'3', 0xb3), // ³ Vim 5.x compatible
    d(b'\'', b'\'', 0xb4),
    d(b'M', b'y', 0xb5),
    d(b'P', b'I', 0xb6),
    d(b'p', b'p', 0xb6), // ¶ Vim 5.x compatible
    d(b'.', b'M', 0xb7),
    d(b'~', b'.', 0xb7), // · Vim 5.x compatible
    d(b'\'', b',', 0xb8),
    d(b'1', b'S', 0xb9),
    d(b'1', b'1', 0xb9), // ¹ Vim 5.x compatible
    d(b'-', b'o', 0xba),
    d(b'>', b'>', 0xbb),
    d(b'1', b'4', 0xbc),
    d(b'1', b'2', 0xbd),
    d(b'3', b'4', 0xbe),
    d(b'?', b'I', 0xbf),
    d(b'~', b'?', 0xbf), // ¿ Vim 5.x compatible
    d(b'A', b'!', 0xc0),
    d(b'A', b'`', 0xc0), // À Vim 5.x compatible
    d(b'A', b'\'', 0xc1),
    d(b'A', b'>', 0xc2),
    d(b'A', b'^', 0xc2), // Â Vim 5.x compatible
    d(b'A', b'?', 0xc3),
    d(b'A', b'~', 0xc3), // Ã Vim 5.x compatible
    d(b'A', b':', 0xc4),
    d(b'A', b'"', 0xc4), // Ä Vim 5.x compatible
    d(b'A', b'A', 0xc5),
    d(b'A', b'@', 0xc5), // Å Vim 5.x compatible
    d(b'A', b'E', 0xc6),
    d(b'C', b',', 0xc7),
    d(b'E', b'!', 0xc8),
    d(b'E', b'`', 0xc8), // È Vim 5.x compatible
    d(b'E', b'\'', 0xc9),
    d(b'E', b'>', 0xca),
    d(b'E', b'^', 0xca), // Ê Vim 5.x compatible
    d(b'E', b':', 0xcb),
    d(b'E', b'"', 0xcb), // Ë Vim 5.x compatible
    d(b'I', b'!', 0xcc),
    d(b'I', b'`', 0xcc), // Ì Vim 5.x compatible
    d(b'I', b'\'', 0xcd),
    d(b'I', b'>', 0xce),
    d(b'I', b'^', 0xce), // Î Vim 5.x compatible
    d(b'I', b':', 0xcf),
    d(b'I', b'"', 0xcf), // Ï Vim 5.x compatible
    d(b'D', b'-', 0xd0),
    d(b'N', b'?', 0xd1),
    d(b'N', b'~', 0xd1), // Ñ Vim 5.x compatible
    d(b'O', b'!', 0xd2),
    d(b'O', b'`', 0xd2), // Ò Vim 5.x compatible
    d(b'O', b'\'', 0xd3),
    d(b'O', b'>', 0xd4),
    d(b'O', b'^', 0xd4), // Ô Vim 5.x compatible
    d(b'O', b'?', 0xd5),
    d(b'O', b'~', 0xd5), // Õ Vim 5.x compatible
    d(b'O', b':', 0xd6),
    d(b'*', b'X', 0xd7),
    d(b'/', b'\\', 0xd7), // × Vim 5.x compatible
    d(b'O', b'/', 0xd8),
    d(b'U', b'!', 0xd9),
    d(b'U', b'`', 0xd9), // Ù Vim 5.x compatible
    d(b'U', b'\'', 0xda),
    d(b'U', b'>', 0xdb),
    d(b'U', b'^', 0xdb), // Û Vim 5.x compatible
    d(b'U', b':', 0xdc),
    d(b'Y', b'\'', 0xdd),
    d(b'T', b'H', 0xde),
    d(b'I', b'p', 0xde), // Þ Vim 5.x compatible
    d(b's', b's', 0xdf),
    d(b'a', b'!', 0xe0),
    d(b'a', b'`', 0xe0), // à Vim 5.x compatible
    d(b'a', b'\'', 0xe1),
    d(b'a', b'>', 0xe2),
    d(b'a', b'^', 0xe2), // â Vim 5.x compatible
    d(b'a', b'?', 0xe3),
    d(b'a', b'~', 0xe3), // ã Vim 5.x compatible
    d(b'a', b':', 0xe4),
    d(b'a', b'"', 0xe4), // ä Vim 5.x compatible
    d(b'a', b'a', 0xe5),
    d(b'a', b'@', 0xe5), // å Vim 5.x compatible
    d(b'a', b'e', 0xe6),
    d(b'c', b',', 0xe7),
    d(b'e', b'!', 0xe8),
    d(b'e', b'`', 0xe8), // è Vim 5.x compatible
    d(b'e', b'\'', 0xe9),
    d(b'e', b'>', 0xea),
    d(b'e', b'^', 0xea), // ê Vim 5.x compatible
    d(b'e', b':', 0xeb),
    d(b'e', b'"', 0xeb), // ë Vim 5.x compatible
    d(b'i', b'!', 0xec),
    d(b'i', b'`', 0xec), // ì Vim 5.x compatible
    d(b'i', b'\'', 0xed),
    d(b'i', b'>', 0xee),
    d(b'i', b'^', 0xee), // î Vim 5.x compatible
    d(b'i', b':', 0xef),
    d(b'd', b'-', 0xf0),
    d(b'n', b'?', 0xf1),
    d(b'n', b'~', 0xf1), // ñ Vim 5.x compatible
    d(b'o', b'!', 0xf2),
    d(b'o', b'`', 0xf2), // ò Vim 5.x compatible
    d(b'o', b'\'', 0xf3),
    d(b'o', b'>', 0xf4),
    d(b'o', b'^', 0xf4), // ô Vim 5.x compatible
    d(b'o', b'?', 0xf5),
    d(b'o', b'~', 0xf5), // õ Vim 5.x compatible
    d(b'o', b':', 0xf6),
    d(b'-', b':', 0xf7),
    d(b'o', b'/', 0xf8),
    d(b'u', b'!', 0xf9),
    d(b'u', b'`', 0xf9), // ù Vim 5.x compatible
    d(b'u', b'\'', 0xfa),
    d(b'u', b'>', 0xfb),
    d(b'u', b'^', 0xfb), // û Vim 5.x compatible
    d(b'u', b':', 0xfc),
    d(b'y', b'\'', 0xfd),
    d(b't', b'h', 0xfe),
    d(b'y', b':', 0xff),
    d(b'y', b'"', 0xff), // x XX  Vim 5.x compatible
    d(b'A', b'-', 0x0100),
    d(b'a', b'-', 0x0101),
    d(b'A', b'(', 0x0102),
    d(b'a', b'(', 0x0103),
    d(b'A', b';', 0x0104),
    d(b'a', b';', 0x0105),
    d(b'C', b'\'', 0x0106),
    d(b'c', b'\'', 0x0107),
    d(b'C', b'>', 0x0108),
    d(b'c', b'>', 0x0109),
    d(b'C', b'.', 0x010a),
    d(b'c', b'.', 0x010b),
    d(b'C', b'<', 0x010c),
    d(b'c', b'<', 0x010d),
    d(b'D', b'<', 0x010e),
    d(b'd', b'<', 0x010f),
    d(b'D', b'/', 0x0110),
    d(b'd', b'/', 0x0111),
    d(b'E', b'-', 0x0112),
    d(b'e', b'-', 0x0113),
    d(b'E', b'(', 0x0114),
    d(b'e', b'(', 0x0115),
    d(b'E', b'.', 0x0116),
    d(b'e', b'.', 0x0117),
    d(b'E', b';', 0x0118),
    d(b'e', b';', 0x0119),
    d(b'E', b'<', 0x011a),
    d(b'e', b'<', 0x011b),
    d(b'G', b'>', 0x011c),
    d(b'g', b'>', 0x011d),
    d(b'G', b'(', 0x011e),
    d(b'g', b'(', 0x011f),
    d(b'G', b'.', 0x0120),
    d(b'g', b'.', 0x0121),
    d(b'G', b',', 0x0122),
    d(b'g', b',', 0x0123),
    d(b'H', b'>', 0x0124),
    d(b'h', b'>', 0x0125),
    d(b'H', b'/', 0x0126),
    d(b'h', b'/', 0x0127),
    d(b'I', b'?', 0x0128),
    d(b'i', b'?', 0x0129),
    d(b'I', b'-', 0x012a),
    d(b'i', b'-', 0x012b),
    d(b'I', b'(', 0x012c),
    d(b'i', b'(', 0x012d),
    d(b'I', b';', 0x012e),
    d(b'i', b';', 0x012f),
    d(b'I', b'.', 0x0130),
    d(b'i', b'.', 0x0131),
    d(b'I', b'J', 0x0132),
    d(b'i', b'j', 0x0133),
    d(b'J', b'>', 0x0134),
    d(b'j', b'>', 0x0135),
    d(b'K', b',', 0x0136),
    d(b'k', b',', 0x0137),
    d(b'k', b'k', 0x0138),
    d(b'L', b'\'', 0x0139),
    d(b'l', b'\'', 0x013a),
    d(b'L', b',', 0x013b),
    d(b'l', b',', 0x013c),
    d(b'L', b'<', 0x013d),
    d(b'l', b'<', 0x013e),
    d(b'L', b'.', 0x013f),
    d(b'l', b'.', 0x0140),
    d(b'L', b'/', 0x0141),
    d(b'l', b'/', 0x0142),
    d(b'N', b'\'', 0x0143),
    d(b'n', b'\'', 0x0144),
    d(b'N', b',', 0x0145),
    d(b'n', b',', 0x0146),
    d(b'N', b'<', 0x0147),
    d(b'n', b'<', 0x0148),
    d(b'\'', b'n', 0x0149),
    d(b'N', b'G', 0x014a),
    d(b'n', b'g', 0x014b),
    d(b'O', b'-', 0x014c),
    d(b'o', b'-', 0x014d),
    d(b'O', b'(', 0x014e),
    d(b'o', b'(', 0x014f),
    d(b'O', b'"', 0x0150),
    d(b'o', b'"', 0x0151),
    d(b'O', b'E', 0x0152),
    d(b'o', b'e', 0x0153),
    d(b'R', b'\'', 0x0154),
    d(b'r', b'\'', 0x0155),
    d(b'R', b',', 0x0156),
    d(b'r', b',', 0x0157),
    d(b'R', b'<', 0x0158),
    d(b'r', b'<', 0x0159),
    d(b'S', b'\'', 0x015a),
    d(b's', b'\'', 0x015b),
    d(b'S', b'>', 0x015c),
    d(b's', b'>', 0x015d),
    d(b'S', b',', 0x015e),
    d(b's', b',', 0x015f),
    d(b'S', b'<', 0x0160),
    d(b's', b'<', 0x0161),
    d(b'T', b',', 0x0162),
    d(b't', b',', 0x0163),
    d(b'T', b'<', 0x0164),
    d(b't', b'<', 0x0165),
    d(b'T', b'/', 0x0166),
    d(b't', b'/', 0x0167),
    d(b'U', b'?', 0x0168),
    d(b'u', b'?', 0x0169),
    d(b'U', b'-', 0x016a),
    d(b'u', b'-', 0x016b),
    d(b'U', b'(', 0x016c),
    d(b'u', b'(', 0x016d),
    d(b'U', b'0', 0x016e),
    d(b'u', b'0', 0x016f),
    d(b'U', b'"', 0x0170),
    d(b'u', b'"', 0x0171),
    d(b'U', b';', 0x0172),
    d(b'u', b';', 0x0173),
    d(b'W', b'>', 0x0174),
    d(b'w', b'>', 0x0175),
    d(b'Y', b'>', 0x0176),
    d(b'y', b'>', 0x0177),
    d(b'Y', b':', 0x0178),
    d(b'Z', b'\'', 0x0179),
    d(b'z', b'\'', 0x017a),
    d(b'Z', b'.', 0x017b),
    d(b'z', b'.', 0x017c),
    d(b'Z', b'<', 0x017d),
    d(b'z', b'<', 0x017e),
    d(b'O', b'9', 0x01a0),
    d(b'o', b'9', 0x01a1),
    d(b'O', b'I', 0x01a2),
    d(b'o', b'i', 0x01a3),
    d(b'y', b'r', 0x01a6),
    d(b'U', b'9', 0x01af),
    d(b'u', b'9', 0x01b0),
    d(b'Z', b'/', 0x01b5),
    d(b'z', b'/', 0x01b6),
    d(b'E', b'D', 0x01b7),
    d(b'A', b'<', 0x01cd),
    d(b'a', b'<', 0x01ce),
    d(b'I', b'<', 0x01cf),
    d(b'i', b'<', 0x01d0),
    d(b'O', b'<', 0x01d1),
    d(b'o', b'<', 0x01d2),
    d(b'U', b'<', 0x01d3),
    d(b'u', b'<', 0x01d4),
    d(b'A', b'1', 0x01de),
    d(b'a', b'1', 0x01df),
    d(b'A', b'7', 0x01e0),
    d(b'a', b'7', 0x01e1),
    d(b'A', b'3', 0x01e2),
    d(b'a', b'3', 0x01e3),
    d(b'G', b'/', 0x01e4),
    d(b'g', b'/', 0x01e5),
    d(b'G', b'<', 0x01e6),
    d(b'g', b'<', 0x01e7),
    d(b'K', b'<', 0x01e8),
    d(b'k', b'<', 0x01e9),
    d(b'O', b';', 0x01ea),
    d(b'o', b';', 0x01eb),
    d(b'O', b'1', 0x01ec),
    d(b'o', b'1', 0x01ed),
    d(b'E', b'Z', 0x01ee),
    d(b'e', b'z', 0x01ef),
    d(b'j', b'<', 0x01f0),
    d(b'G', b'\'', 0x01f4),
    d(b'g', b'\'', 0x01f5),
    d(b';', b'S', 0x02bf),
    d(b'\'', b'<', 0x02c7),
    d(b'\'', b'(', 0x02d8),
    d(b'\'', b'.', 0x02d9),
    d(b'\'', b'0', 0x02da),
    d(b'\'', b';', 0x02db),
    d(b'\'', b'"', 0x02dd),
    // DG_START_GREEK
    d(b'A', b'%', 0x0386),
    d(b'E', b'%', 0x0388),
    d(b'Y', b'%', 0x0389),
    d(b'I', b'%', 0x038a),
    d(b'O', b'%', 0x038c),
    d(b'U', b'%', 0x038e),
    d(b'W', b'%', 0x038f),
    d(b'i', b'3', 0x0390),
    d(b'A', b'*', 0x0391),
    d(b'B', b'*', 0x0392),
    d(b'G', b'*', 0x0393),
    d(b'D', b'*', 0x0394),
    d(b'E', b'*', 0x0395),
    d(b'Z', b'*', 0x0396),
    d(b'Y', b'*', 0x0397),
    d(b'H', b'*', 0x0398),
    d(b'I', b'*', 0x0399),
    d(b'K', b'*', 0x039a),
    d(b'L', b'*', 0x039b),
    d(b'M', b'*', 0x039c),
    d(b'N', b'*', 0x039d),
    d(b'C', b'*', 0x039e),
    d(b'O', b'*', 0x039f),
    d(b'P', b'*', 0x03a0),
    d(b'R', b'*', 0x03a1),
    d(b'S', b'*', 0x03a3),
    d(b'T', b'*', 0x03a4),
    d(b'U', b'*', 0x03a5),
    d(b'F', b'*', 0x03a6),
    d(b'X', b'*', 0x03a7),
    d(b'Q', b'*', 0x03a8),
    d(b'W', b'*', 0x03a9),
    d(b'J', b'*', 0x03aa),
    d(b'V', b'*', 0x03ab),
    d(b'a', b'%', 0x03ac),
    d(b'e', b'%', 0x03ad),
    d(b'y', b'%', 0x03ae),
    d(b'i', b'%', 0x03af),
    d(b'u', b'3', 0x03b0),
    d(b'a', b'*', 0x03b1),
    d(b'b', b'*', 0x03b2),
    d(b'g', b'*', 0x03b3),
    d(b'd', b'*', 0x03b4),
    d(b'e', b'*', 0x03b5),
    d(b'z', b'*', 0x03b6),
    d(b'y', b'*', 0x03b7),
    d(b'h', b'*', 0x03b8),
    d(b'i', b'*', 0x03b9),
    d(b'k', b'*', 0x03ba),
    d(b'l', b'*', 0x03bb),
    d(b'm', b'*', 0x03bc),
    d(b'n', b'*', 0x03bd),
    d(b'c', b'*', 0x03be),
    d(b'o', b'*', 0x03bf),
    d(b'p', b'*', 0x03c0),
    d(b'r', b'*', 0x03c1),
    d(b'*', b's', 0x03c2),
    d(b's', b'*', 0x03c3),
    d(b't', b'*', 0x03c4),
    d(b'u', b'*', 0x03c5),
    d(b'f', b'*', 0x03c6),
    d(b'x', b'*', 0x03c7),
    d(b'q', b'*', 0x03c8),
    d(b'w', b'*', 0x03c9),
    d(b'j', b'*', 0x03ca),
    d(b'v', b'*', 0x03cb),
    d(b'o', b'%', 0x03cc),
    d(b'u', b'%', 0x03cd),
    d(b'w', b'%', 0x03ce),
    d(b'\'', b'G', 0x03d8),
    d(b',', b'G', 0x03d9),
    d(b'T', b'3', 0x03da),
    d(b't', b'3', 0x03db),
    d(b'M', b'3', 0x03dc),
    d(b'm', b'3', 0x03dd),
    d(b'K', b'3', 0x03de),
    d(b'k', b'3', 0x03df),
    d(b'P', b'3', 0x03e0),
    d(b'p', b'3', 0x03e1),
    d(b'\'', b'%', 0x03f4),
    d(b'j', b'3', 0x03f5),
    // DG_START_CYRILLIC
    d(b'I', b'O', 0x0401),
    d(b'D', b'%', 0x0402),
    d(b'G', b'%', 0x0403),
    d(b'I', b'E', 0x0404),
    d(b'D', b'S', 0x0405),
    d(b'I', b'I', 0x0406),
    d(b'Y', b'I', 0x0407),
    d(b'J', b'%', 0x0408),
    d(b'L', b'J', 0x0409),
    d(b'N', b'J', 0x040a),
    d(b'T', b's', 0x040b),
    d(b'K', b'J', 0x040c),
    d(b'V', b'%', 0x040e),
    d(b'D', b'Z', 0x040f),
    d(b'A', b'=', 0x0410),
    d(b'B', b'=', 0x0411),
    d(b'V', b'=', 0x0412),
    d(b'G', b'=', 0x0413),
    d(b'D', b'=', 0x0414),
    d(b'E', b'=', 0x0415),
    d(b'Z', b'%', 0x0416),
    d(b'Z', b'=', 0x0417),
    d(b'I', b'=', 0x0418),
    d(b'J', b'=', 0x0419),
    d(b'K', b'=', 0x041a),
    d(b'L', b'=', 0x041b),
    d(b'M', b'=', 0x041c),
    d(b'N', b'=', 0x041d),
    d(b'O', b'=', 0x041e),
    d(b'P', b'=', 0x041f),
    d(b'R', b'=', 0x0420),
    d(b'S', b'=', 0x0421),
    d(b'T', b'=', 0x0422),
    d(b'U', b'=', 0x0423),
    d(b'F', b'=', 0x0424),
    d(b'H', b'=', 0x0425),
    d(b'C', b'=', 0x0426),
    d(b'C', b'%', 0x0427),
    d(b'S', b'%', 0x0428),
    d(b'S', b'c', 0x0429),
    d(b'=', b'"', 0x042a),
    d(b'Y', b'=', 0x042b),
    d(b'%', b'"', 0x042c),
    d(b'J', b'E', 0x042d),
    d(b'J', b'U', 0x042e),
    d(b'J', b'A', 0x042f),
    d(b'a', b'=', 0x0430),
    d(b'b', b'=', 0x0431),
    d(b'v', b'=', 0x0432),
    d(b'g', b'=', 0x0433),
    d(b'd', b'=', 0x0434),
    d(b'e', b'=', 0x0435),
    d(b'z', b'%', 0x0436),
    d(b'z', b'=', 0x0437),
    d(b'i', b'=', 0x0438),
    d(b'j', b'=', 0x0439),
    d(b'k', b'=', 0x043a),
    d(b'l', b'=', 0x043b),
    d(b'm', b'=', 0x043c),
    d(b'n', b'=', 0x043d),
    d(b'o', b'=', 0x043e),
    d(b'p', b'=', 0x043f),
    d(b'r', b'=', 0x0440),
    d(b's', b'=', 0x0441),
    d(b't', b'=', 0x0442),
    d(b'u', b'=', 0x0443),
    d(b'f', b'=', 0x0444),
    d(b'h', b'=', 0x0445),
    d(b'c', b'=', 0x0446),
    d(b'c', b'%', 0x0447),
    d(b's', b'%', 0x0448),
    d(b's', b'c', 0x0449),
    d(b'=', b'\'', 0x044a),
    d(b'y', b'=', 0x044b),
    d(b'%', b'\'', 0x044c),
    d(b'j', b'e', 0x044d),
    d(b'j', b'u', 0x044e),
    d(b'j', b'a', 0x044f),
    d(b'i', b'o', 0x0451),
    d(b'd', b'%', 0x0452),
    d(b'g', b'%', 0x0453),
    d(b'i', b'e', 0x0454),
    d(b'd', b's', 0x0455),
    d(b'i', b'i', 0x0456),
    d(b'y', b'i', 0x0457),
    d(b'j', b'%', 0x0458),
    d(b'l', b'j', 0x0459),
    d(b'n', b'j', 0x045a),
    d(b't', b's', 0x045b),
    d(b'k', b'j', 0x045c),
    d(b'v', b'%', 0x045e),
    d(b'd', b'z', 0x045f),
    d(b'Y', b'3', 0x0462),
    d(b'y', b'3', 0x0463),
    d(b'O', b'3', 0x046a),
    d(b'o', b'3', 0x046b),
    d(b'F', b'3', 0x0472),
    d(b'f', b'3', 0x0473),
    d(b'V', b'3', 0x0474),
    d(b'v', b'3', 0x0475),
    d(b'C', b'3', 0x0480),
    d(b'c', b'3', 0x0481),
    d(b'G', b'3', 0x0490),
    d(b'g', b'3', 0x0491),
    // DG_START_HEBREW
    d(b'A', b'+', 0x05d0),
    d(b'B', b'+', 0x05d1),
    d(b'G', b'+', 0x05d2),
    d(b'D', b'+', 0x05d3),
    d(b'H', b'+', 0x05d4),
    d(b'W', b'+', 0x05d5),
    d(b'Z', b'+', 0x05d6),
    d(b'X', b'+', 0x05d7),
    d(b'T', b'j', 0x05d8),
    d(b'J', b'+', 0x05d9),
    d(b'K', b'%', 0x05da),
    d(b'K', b'+', 0x05db),
    d(b'L', b'+', 0x05dc),
    d(b'M', b'%', 0x05dd),
    d(b'M', b'+', 0x05de),
    d(b'N', b'%', 0x05df),
    d(b'N', b'+', 0x05e0),
    d(b'S', b'+', 0x05e1),
    d(b'E', b'+', 0x05e2),
    d(b'P', b'%', 0x05e3),
    d(b'P', b'+', 0x05e4),
    d(b'Z', b'j', 0x05e5),
    d(b'Z', b'J', 0x05e6),
    d(b'Q', b'+', 0x05e7),
    d(b'R', b'+', 0x05e8),
    d(b'S', b'h', 0x05e9),
    d(b'T', b'+', 0x05ea),
    // DG_START_ARABIC
    d(b',', b'+', 0x060c),
    d(b';', b'+', 0x061b),
    d(b'?', b'+', 0x061f),
    d(b'H', b'\'', 0x0621),
    d(b'a', b'M', 0x0622),
    d(b'a', b'H', 0x0623),
    d(b'w', b'H', 0x0624),
    d(b'a', b'h', 0x0625),
    d(b'y', b'H', 0x0626),
    d(b'a', b'+', 0x0627),
    d(b'b', b'+', 0x0628),
    d(b't', b'm', 0x0629),
    d(b't', b'+', 0x062a),
    d(b't', b'k', 0x062b),
    d(b'g', b'+', 0x062c),
    d(b'h', b'k', 0x062d),
    d(b'x', b'+', 0x062e),
    d(b'd', b'+', 0x062f),
    d(b'd', b'k', 0x0630),
    d(b'r', b'+', 0x0631),
    d(b'z', b'+', 0x0632),
    d(b's', b'+', 0x0633),
    d(b's', b'n', 0x0634),
    d(b'c', b'+', 0x0635),
    d(b'd', b'd', 0x0636),
    d(b't', b'j', 0x0637),
    d(b'z', b'H', 0x0638),
    d(b'e', b'+', 0x0639),
    d(b'i', b'+', 0x063a),
    d(b'+', b'+', 0x0640),
    d(b'f', b'+', 0x0641),
    d(b'q', b'+', 0x0642),
    d(b'k', b'+', 0x0643),
    d(b'l', b'+', 0x0644),
    d(b'm', b'+', 0x0645),
    d(b'n', b'+', 0x0646),
    d(b'h', b'+', 0x0647),
    d(b'w', b'+', 0x0648),
    d(b'j', b'+', 0x0649),
    d(b'y', b'+', 0x064a),
    d(b':', b'+', 0x064b),
    d(b'"', b'+', 0x064c),
    d(b'=', b'+', 0x064d),
    d(b'/', b'+', 0x064e),
    d(b'\'', b'+', 0x064f),
    d(b'1', b'+', 0x0650),
    d(b'3', b'+', 0x0651),
    d(b'0', b'+', 0x0652),
    d(b'a', b'S', 0x0670),
    d(b'p', b'+', 0x067e),
    d(b'v', b'+', 0x06a4),
    d(b'g', b'f', 0x06af),
    d(b'0', b'a', 0x06f0),
    d(b'1', b'a', 0x06f1),
    d(b'2', b'a', 0x06f2),
    d(b'3', b'a', 0x06f3),
    d(b'4', b'a', 0x06f4),
    d(b'5', b'a', 0x06f5),
    d(b'6', b'a', 0x06f6),
    d(b'7', b'a', 0x06f7),
    d(b'8', b'a', 0x06f8),
    d(b'9', b'a', 0x06f9),
    // DG_START_LATIN_EXTENDED
    d(b'B', b'.', 0x1e02),
    d(b'b', b'.', 0x1e03),
    d(b'B', b'_', 0x1e06),
    d(b'b', b'_', 0x1e07),
    d(b'D', b'.', 0x1e0a),
    d(b'd', b'.', 0x1e0b),
    d(b'D', b'_', 0x1e0e),
    d(b'd', b'_', 0x1e0f),
    d(b'D', b',', 0x1e10),
    d(b'd', b',', 0x1e11),
    d(b'F', b'.', 0x1e1e),
    d(b'f', b'.', 0x1e1f),
    d(b'G', b'-', 0x1e20),
    d(b'g', b'-', 0x1e21),
    d(b'H', b'.', 0x1e22),
    d(b'h', b'.', 0x1e23),
    d(b'H', b':', 0x1e26),
    d(b'h', b':', 0x1e27),
    d(b'H', b',', 0x1e28),
    d(b'h', b',', 0x1e29),
    d(b'K', b'\'', 0x1e30),
    d(b'k', b'\'', 0x1e31),
    d(b'K', b'_', 0x1e34),
    d(b'k', b'_', 0x1e35),
    d(b'L', b'_', 0x1e3a),
    d(b'l', b'_', 0x1e3b),
    d(b'M', b'\'', 0x1e3e),
    d(b'm', b'\'', 0x1e3f),
    d(b'M', b'.', 0x1e40),
    d(b'm', b'.', 0x1e41),
    d(b'N', b'.', 0x1e44),
    d(b'n', b'.', 0x1e45),
    d(b'N', b'_', 0x1e48),
    d(b'n', b'_', 0x1e49),
    d(b'P', b'\'', 0x1e54),
    d(b'p', b'\'', 0x1e55),
    d(b'P', b'.', 0x1e56),
    d(b'p', b'.', 0x1e57),
    d(b'R', b'.', 0x1e58),
    d(b'r', b'.', 0x1e59),
    d(b'R', b'_', 0x1e5e),
    d(b'r', b'_', 0x1e5f),
    d(b'S', b'.', 0x1e60),
    d(b's', b'.', 0x1e61),
    d(b'T', b'.', 0x1e6a),
    d(b't', b'.', 0x1e6b),
    d(b'T', b'_', 0x1e6e),
    d(b't', b'_', 0x1e6f),
    d(b'V', b'?', 0x1e7c),
    d(b'v', b'?', 0x1e7d),
    d(b'W', b'!', 0x1e80),
    d(b'W', b'`', 0x1e80), // extra alternative, easier to remember
    d(b'w', b'!', 0x1e81),
    d(b'w', b'`', 0x1e81), // extra alternative, easier to remember
    d(b'W', b'\'', 0x1e82),
    d(b'w', b'\'', 0x1e83),
    d(b'W', b':', 0x1e84),
    d(b'w', b':', 0x1e85),
    d(b'W', b'.', 0x1e86),
    d(b'w', b'.', 0x1e87),
    d(b'X', b'.', 0x1e8a),
    d(b'x', b'.', 0x1e8b),
    d(b'X', b':', 0x1e8c),
    d(b'x', b':', 0x1e8d),
    d(b'Y', b'.', 0x1e8e),
    d(b'y', b'.', 0x1e8f),
    d(b'Z', b'>', 0x1e90),
    d(b'z', b'>', 0x1e91),
    d(b'Z', b'_', 0x1e94),
    d(b'z', b'_', 0x1e95),
    d(b'h', b'_', 0x1e96),
    d(b't', b':', 0x1e97),
    d(b'w', b'0', 0x1e98),
    d(b'y', b'0', 0x1e99),
    d(b'A', b'2', 0x1ea2),
    d(b'a', b'2', 0x1ea3),
    d(b'E', b'2', 0x1eba),
    d(b'e', b'2', 0x1ebb),
    d(b'E', b'?', 0x1ebc),
    d(b'e', b'?', 0x1ebd),
    d(b'I', b'2', 0x1ec8),
    d(b'i', b'2', 0x1ec9),
    d(b'O', b'2', 0x1ece),
    d(b'o', b'2', 0x1ecf),
    d(b'U', b'2', 0x1ee6),
    d(b'u', b'2', 0x1ee7),
    d(b'Y', b'!', 0x1ef2),
    d(b'Y', b'`', 0x1ef2), // extra alternative, easier to remember
    d(b'y', b'!', 0x1ef3),
    d(b'y', b'`', 0x1ef3), // extra alternative, easier to remember
    d(b'Y', b'2', 0x1ef6),
    d(b'y', b'2', 0x1ef7),
    d(b'Y', b'?', 0x1ef8),
    d(b'y', b'?', 0x1ef9),
    // DG_START_GREEK_EXTENDED
    d(b';', b'\'', 0x1f00),
    d(b',', b'\'', 0x1f01),
    d(b';', b'!', 0x1f02),
    d(b',', b'!', 0x1f03),
    d(b'?', b';', 0x1f04),
    d(b'?', b',', 0x1f05),
    d(b'!', b':', 0x1f06),
    d(b'?', b':', 0x1f07),
    // DG_START_PUNCTUATION
    d(b'1', b'N', 0x2002),
    d(b'1', b'M', 0x2003),
    d(b'3', b'M', 0x2004),
    d(b'4', b'M', 0x2005),
    d(b'6', b'M', 0x2006),
    d(b'1', b'T', 0x2009),
    d(b'1', b'H', 0x200a),
    d(b'-', b'1', 0x2010),
    d(b'-', b'N', 0x2013),
    d(b'-', b'M', 0x2014),
    d(b'-', b'3', 0x2015),
    d(b'!', b'2', 0x2016),
    d(b'=', b'2', 0x2017),
    d(b'\'', b'6', 0x2018),
    d(b'\'', b'9', 0x2019),
    d(b'.', b'9', 0x201a),
    d(b'9', b'\'', 0x201b),
    d(b'"', b'6', 0x201c),
    d(b'"', b'9', 0x201d),
    d(b':', b'9', 0x201e),
    d(b'9', b'"', 0x201f),
    d(b'/', b'-', 0x2020),
    d(b'/', b'=', 0x2021),
    d(b'o', b'o', 0x2022),
    d(b'.', b'.', 0x2025),
    d(b',', b'.', 0x2026),
    d(b'%', b'0', 0x2030),
    d(b'1', b'\'', 0x2032),
    d(b'2', b'\'', 0x2033),
    d(b'3', b'\'', 0x2034),
    d(b'4', b'\'', 0x2057),
    d(b'1', b'"', 0x2035),
    d(b'2', b'"', 0x2036),
    d(b'3', b'"', 0x2037),
    d(b'C', b'a', 0x2038),
    d(b'<', b'1', 0x2039),
    d(b'>', b'1', 0x203a),
    d(b':', b'X', 0x203b),
    d(b'\'', b'-', 0x203e),
    d(b'/', b'f', 0x2044),
    // DG_START_SUB_SUPER
    d(b'0', b'S', 0x2070),
    d(b'4', b'S', 0x2074),
    d(b'5', b'S', 0x2075),
    d(b'6', b'S', 0x2076),
    d(b'7', b'S', 0x2077),
    d(b'8', b'S', 0x2078),
    d(b'9', b'S', 0x2079),
    d(b'+', b'S', 0x207a),
    d(b'-', b'S', 0x207b),
    d(b'=', b'S', 0x207c),
    d(b'(', b'S', 0x207d),
    d(b')', b'S', 0x207e),
    d(b'n', b'S', 0x207f),
    d(b'0', b's', 0x2080),
    d(b'1', b's', 0x2081),
    d(b'2', b's', 0x2082),
    d(b'3', b's', 0x2083),
    d(b'4', b's', 0x2084),
    d(b'5', b's', 0x2085),
    d(b'6', b's', 0x2086),
    d(b'7', b's', 0x2087),
    d(b'8', b's', 0x2088),
    d(b'9', b's', 0x2089),
    d(b'+', b's', 0x208a),
    d(b'-', b's', 0x208b),
    d(b'=', b's', 0x208c),
    d(b'(', b's', 0x208d),
    d(b')', b's', 0x208e),
    // DG_START_CURRENCY
    d(b'L', b'i', 0x20a4),
    d(b'P', b't', 0x20a7),
    d(b'W', b'=', 0x20a9),
    d(b'=', b'e', 0x20ac), // euro
    d(b'E', b'u', 0x20ac), // euro
    d(b'=', b'R', 0x20bd), // rouble
    d(b'=', b'P', 0x20bd), // rouble
    // DG_START_OTHER1
    d(b'o', b'C', 0x2103),
    d(b'c', b'o', 0x2105),
    d(b'o', b'F', 0x2109),
    d(b'N', b'0', 0x2116),
    d(b'P', b'O', 0x2117),
    d(b'R', b'x', 0x211e),
    d(b'S', b'M', 0x2120),
    d(b'T', b'M', 0x2122),
    d(b'O', b'm', 0x2126),
    d(b'A', b'O', 0x212b),
    d(b'1', b'3', 0x2153),
    d(b'2', b'3', 0x2154),
    d(b'1', b'5', 0x2155),
    d(b'2', b'5', 0x2156),
    d(b'3', b'5', 0x2157),
    d(b'4', b'5', 0x2158),
    d(b'1', b'6', 0x2159),
    d(b'5', b'6', 0x215a),
    d(b'1', b'8', 0x215b),
    d(b'3', b'8', 0x215c),
    d(b'5', b'8', 0x215d),
    d(b'7', b'8', 0x215e),
    // DG_START_ROMAN
    d(b'1', b'R', 0x2160),
    d(b'2', b'R', 0x2161),
    d(b'3', b'R', 0x2162),
    d(b'4', b'R', 0x2163),
    d(b'5', b'R', 0x2164),
    d(b'6', b'R', 0x2165),
    d(b'7', b'R', 0x2166),
    d(b'8', b'R', 0x2167),
    d(b'9', b'R', 0x2168),
    d(b'a', b'R', 0x2169),
    d(b'b', b'R', 0x216a),
    d(b'c', b'R', 0x216b),
    d(b'1', b'r', 0x2170),
    d(b'2', b'r', 0x2171),
    d(b'3', b'r', 0x2172),
    d(b'4', b'r', 0x2173),
    d(b'5', b'r', 0x2174),
    d(b'6', b'r', 0x2175),
    d(b'7', b'r', 0x2176),
    d(b'8', b'r', 0x2177),
    d(b'9', b'r', 0x2178),
    d(b'a', b'r', 0x2179),
    d(b'b', b'r', 0x217a),
    d(b'c', b'r', 0x217b),
    // DG_START_ARROWS
    d(b'<', b'-', 0x2190),
    d(b'-', b'!', 0x2191),
    d(b'-', b'>', 0x2192),
    d(b'-', b'v', 0x2193),
    d(b'<', b'>', 0x2194),
    d(b'U', b'D', 0x2195),
    d(b'<', b'=', 0x21d0),
    d(b'=', b'>', 0x21d2),
    d(b'=', b'=', 0x21d4),
    // DG_START_MATH
    d(b'F', b'A', 0x2200),
    d(b'd', b'P', 0x2202),
    d(b'T', b'E', 0x2203),
    d(b'/', b'0', 0x2205),
    d(b'D', b'E', 0x2206),
    d(b'N', b'B', 0x2207),
    d(b'(', b'-', 0x2208),
    d(b'-', b')', 0x220b),
    d(b'*', b'P', 0x220f),
    d(b'+', b'Z', 0x2211),
    d(b'-', b'2', 0x2212),
    d(b'-', b'+', 0x2213),
    d(b'*', b'-', 0x2217),
    d(b'O', b'b', 0x2218),
    d(b'S', b'b', 0x2219),
    d(b'R', b'T', 0x221a),
    d(b'0', b'(', 0x221d),
    d(b'0', b'0', 0x221e),
    d(b'-', b'L', 0x221f),
    d(b'-', b'V', 0x2220),
    d(b'P', b'P', 0x2225),
    d(b'A', b'N', 0x2227),
    d(b'O', b'R', 0x2228),
    d(b'(', b'U', 0x2229),
    d(b')', b'U', 0x222a),
    d(b'I', b'n', 0x222b),
    d(b'D', b'I', 0x222c),
    d(b'I', b'o', 0x222e),
    d(b'.', b':', 0x2234),
    d(b':', b'.', 0x2235),
    d(b':', b'R', 0x2236),
    d(b':', b':', 0x2237),
    d(b'?', b'1', 0x223c),
    d(b'C', b'G', 0x223e),
    d(b'?', b'-', 0x2243),
    d(b'?', b'=', 0x2245),
    d(b'?', b'2', 0x2248),
    d(b'=', b'?', 0x224c),
    d(b'.', b'=', 0x2250),
    d(b'H', b'I', 0x2253),
    d(b'!', b'=', 0x2260),
    d(b'=', b'3', 0x2261),
    d(b'=', b'<', 0x2264),
    d(b'>', b'=', 0x2265),
    d(b'<', b'*', 0x226a),
    d(b'*', b'>', 0x226b),
    d(b'!', b'<', 0x226e),
    d(b'!', b'>', 0x226f),
    d(b'(', b'C', 0x2282),
    d(b')', b'C', 0x2283),
    d(b'(', b'_', 0x2286),
    d(b')', b'_', 0x2287),
    d(b'0', b'.', 0x2299),
    d(b'0', b'2', 0x229a),
    d(b'-', b'T', 0x22a5),
    d(b'.', b'P', 0x22c5),
    d(b':', b'3', 0x22ee),
    d(b'.', b'3', 0x22ef),
    // DG_START_TECHNICAL
    d(b'E', b'h', 0x2302),
    d(b'<', b'7', 0x2308),
    d(b'>', b'7', 0x2309),
    d(b'7', b'<', 0x230a),
    d(b'7', b'>', 0x230b),
    d(b'N', b'I', 0x2310),
    d(b'(', b'A', 0x2312),
    d(b'T', b'R', 0x2315),
    d(b'I', b'u', 0x2320),
    d(b'I', b'l', 0x2321),
    d(b'<', b'[', 0x27e8),
    d(b']', b'>', 0x27e9),
    // DG_START_OTHER2
    d(b'V', b's', 0x2423),
    d(b'1', b'h', 0x2440),
    d(b'3', b'h', 0x2441),
    d(b'2', b'h', 0x2442),
    d(b'4', b'h', 0x2443),
    d(b'1', b'j', 0x2446),
    d(b'2', b'j', 0x2447),
    d(b'3', b'j', 0x2448),
    d(b'4', b'j', 0x2449),
    d(b'1', b'.', 0x2488),
    d(b'2', b'.', 0x2489),
    d(b'3', b'.', 0x248a),
    d(b'4', b'.', 0x248b),
    d(b'5', b'.', 0x248c),
    d(b'6', b'.', 0x248d),
    d(b'7', b'.', 0x248e),
    d(b'8', b'.', 0x248f),
    d(b'9', b'.', 0x2490),
    // DG_START_DRAWING
    d(b'h', b'h', 0x2500),
    d(b'H', b'H', 0x2501),
    d(b'v', b'v', 0x2502),
    d(b'V', b'V', 0x2503),
    d(b'3', b'-', 0x2504),
    d(b'3', b'_', 0x2505),
    d(b'3', b'!', 0x2506),
    d(b'3', b'/', 0x2507),
    d(b'4', b'-', 0x2508),
    d(b'4', b'_', 0x2509),
    d(b'4', b'!', 0x250a),
    d(b'4', b'/', 0x250b),
    d(b'd', b'r', 0x250c),
    d(b'd', b'R', 0x250d),
    d(b'D', b'r', 0x250e),
    d(b'D', b'R', 0x250f),
    d(b'd', b'l', 0x2510),
    d(b'd', b'L', 0x2511),
    d(b'D', b'l', 0x2512),
    d(b'L', b'D', 0x2513),
    d(b'u', b'r', 0x2514),
    d(b'u', b'R', 0x2515),
    d(b'U', b'r', 0x2516),
    d(b'U', b'R', 0x2517),
    d(b'u', b'l', 0x2518),
    d(b'u', b'L', 0x2519),
    d(b'U', b'l', 0x251a),
    d(b'U', b'L', 0x251b),
    d(b'v', b'r', 0x251c),
    d(b'v', b'R', 0x251d),
    d(b'V', b'r', 0x2520),
    d(b'V', b'R', 0x2523),
    d(b'v', b'l', 0x2524),
    d(b'v', b'L', 0x2525),
    d(b'V', b'l', 0x2528),
    d(b'V', b'L', 0x252b),
    d(b'd', b'h', 0x252c),
    d(b'd', b'H', 0x252f),
    d(b'D', b'h', 0x2530),
    d(b'D', b'H', 0x2533),
    d(b'u', b'h', 0x2534),
    d(b'u', b'H', 0x2537),
    d(b'U', b'h', 0x2538),
    d(b'U', b'H', 0x253b),
    d(b'v', b'h', 0x253c),
    d(b'v', b'H', 0x253f),
    d(b'V', b'h', 0x2542),
    d(b'V', b'H', 0x254b),
    d(b'F', b'D', 0x2571),
    d(b'B', b'D', 0x2572),
    // DG_START_BLOCK
    d(b'T', b'B', 0x2580),
    d(b'L', b'B', 0x2584),
    d(b'F', b'B', 0x2588),
    d(b'l', b'B', 0x258c),
    d(b'R', b'B', 0x2590),
    d(b'.', b'S', 0x2591),
    d(b':', b'S', 0x2592),
    d(b'?', b'S', 0x2593),
    // DG_START_SHAPES
    d(b'f', b'S', 0x25a0),
    d(b'O', b'S', 0x25a1),
    d(b'R', b'O', 0x25a2),
    d(b'R', b'r', 0x25a3),
    d(b'R', b'F', 0x25a4),
    d(b'R', b'Y', 0x25a5),
    d(b'R', b'H', 0x25a6),
    d(b'R', b'Z', 0x25a7),
    d(b'R', b'K', 0x25a8),
    d(b'R', b'X', 0x25a9),
    d(b's', b'B', 0x25aa),
    d(b'S', b'R', 0x25ac),
    d(b'O', b'r', 0x25ad),
    d(b'U', b'T', 0x25b2),
    d(b'u', b'T', 0x25b3),
    d(b'P', b'R', 0x25b6),
    d(b'T', b'r', 0x25b7),
    d(b'D', b't', 0x25bc),
    d(b'd', b'T', 0x25bd),
    d(b'P', b'L', 0x25c0),
    d(b'T', b'l', 0x25c1),
    d(b'D', b'b', 0x25c6),
    d(b'D', b'w', 0x25c7),
    d(b'L', b'Z', 0x25ca),
    d(b'0', b'm', 0x25cb),
    d(b'0', b'o', 0x25ce),
    d(b'0', b'M', 0x25cf),
    d(b'0', b'L', 0x25d0),
    d(b'0', b'R', 0x25d1),
    d(b'S', b'n', 0x25d8),
    d(b'I', b'c', 0x25d9),
    d(b'F', b'd', 0x25e2),
    d(b'B', b'd', 0x25e3),
    // DG_START_SYMBOLS
    d(b'*', b'2', 0x2605),
    d(b'*', b'1', 0x2606),
    d(b'<', b'H', 0x261c),
    d(b'>', b'H', 0x261e),
    d(b'0', b'u', 0x263a),
    d(b'0', b'U', 0x263b),
    d(b'S', b'U', 0x263c),
    d(b'F', b'm', 0x2640),
    d(b'M', b'l', 0x2642),
    d(b'c', b'S', 0x2660),
    d(b'c', b'H', 0x2661),
    d(b'c', b'D', 0x2662),
    d(b'c', b'C', 0x2663),
    d(b'M', b'd', 0x2669),
    d(b'M', b'8', 0x266a),
    d(b'M', b'2', 0x266b),
    d(b'M', b'b', 0x266d),
    d(b'M', b'x', 0x266e),
    d(b'M', b'X', 0x266f),
    // DG_START_DINGBATS
    d(b'O', b'K', 0x2713),
    d(b'X', b'X', 0x2717),
    d(b'-', b'X', 0x2720),
    // DG_START_CJK_SYMBOLS
    d(b'I', b'S', 0x3000),
    d(b',', b'_', 0x3001),
    d(b'.', b'_', 0x3002),
    d(b'+', b'"', 0x3003),
    d(b'+', b'_', 0x3004),
    d(b'*', b'_', 0x3005),
    d(b';', b'_', 0x3006),
    d(b'0', b'_', 0x3007),
    d(b'<', b'/', 0x3008),
    d(b'/', b'>', 0x3009),
    d(b'<', b'+', 0x300a),
    d(b'>', b'+', 0x300b),
    d(b'<', b'\'', 0x300c),
    d(b'>', b'\'', 0x300d),
    d(b'<', b'"', 0x300e),
    d(b'>', b'"', 0x300f),
    d(b'(', b'"', 0x3010),
    d(b')', b'"', 0x3011),
    d(b'=', b'T', 0x3012),
    d(b'=', b'_', 0x3013),
    d(b'(', b'\'', 0x3014),
    d(b')', b'\'', 0x3015),
    d(b'(', b'I', 0x3016),
    d(b')', b'I', 0x3017),
    d(b'-', b'?', 0x301c),
    // DG_START_HIRAGANA
    d(b'A', b'5', 0x3041),
    d(b'a', b'5', 0x3042),
    d(b'I', b'5', 0x3043),
    d(b'i', b'5', 0x3044),
    d(b'U', b'5', 0x3045),
    d(b'u', b'5', 0x3046),
    d(b'E', b'5', 0x3047),
    d(b'e', b'5', 0x3048),
    d(b'O', b'5', 0x3049),
    d(b'o', b'5', 0x304a),
    d(b'k', b'a', 0x304b),
    d(b'g', b'a', 0x304c),
    d(b'k', b'i', 0x304d),
    d(b'g', b'i', 0x304e),
    d(b'k', b'u', 0x304f),
    d(b'g', b'u', 0x3050),
    d(b'k', b'e', 0x3051),
    d(b'g', b'e', 0x3052),
    d(b'k', b'o', 0x3053),
    d(b'g', b'o', 0x3054),
    d(b's', b'a', 0x3055),
    d(b'z', b'a', 0x3056),
    d(b's', b'i', 0x3057),
    d(b'z', b'i', 0x3058),
    d(b's', b'u', 0x3059),
    d(b'z', b'u', 0x305a),
    d(b's', b'e', 0x305b),
    d(b'z', b'e', 0x305c),
    d(b's', b'o', 0x305d),
    d(b'z', b'o', 0x305e),
    d(b't', b'a', 0x305f),
    d(b'd', b'a', 0x3060),
    d(b't', b'i', 0x3061),
    d(b'd', b'i', 0x3062),
    d(b't', b'U', 0x3063),
    d(b't', b'u', 0x3064),
    d(b'd', b'u', 0x3065),
    d(b't', b'e', 0x3066),
    d(b'd', b'e', 0x3067),
    d(b't', b'o', 0x3068),
    d(b'd', b'o', 0x3069),
    d(b'n', b'a', 0x306a),
    d(b'n', b'i', 0x306b),
    d(b'n', b'u', 0x306c),
    d(b'n', b'e', 0x306d),
    d(b'n', b'o', 0x306e),
    d(b'h', b'a', 0x306f),
    d(b'b', b'a', 0x3070),
    d(b'p', b'a', 0x3071),
    d(b'h', b'i', 0x3072),
    d(b'b', b'i', 0x3073),
    d(b'p', b'i', 0x3074),
    d(b'h', b'u', 0x3075),
    d(b'b', b'u', 0x3076),
    d(b'p', b'u', 0x3077),
    d(b'h', b'e', 0x3078),
    d(b'b', b'e', 0x3079),
    d(b'p', b'e', 0x307a),
    d(b'h', b'o', 0x307b),
    d(b'b', b'o', 0x307c),
    d(b'p', b'o', 0x307d),
    d(b'm', b'a', 0x307e),
    d(b'm', b'i', 0x307f),
    d(b'm', b'u', 0x3080),
    d(b'm', b'e', 0x3081),
    d(b'm', b'o', 0x3082),
    d(b'y', b'A', 0x3083),
    d(b'y', b'a', 0x3084),
    d(b'y', b'U', 0x3085),
    d(b'y', b'u', 0x3086),
    d(b'y', b'O', 0x3087),
    d(b'y', b'o', 0x3088),
    d(b'r', b'a', 0x3089),
    d(b'r', b'i', 0x308a),
    d(b'r', b'u', 0x308b),
    d(b'r', b'e', 0x308c),
    d(b'r', b'o', 0x308d),
    d(b'w', b'A', 0x308e),
    d(b'w', b'a', 0x308f),
    d(b'w', b'i', 0x3090),
    d(b'w', b'e', 0x3091),
    d(b'w', b'o', 0x3092),
    d(b'n', b'5', 0x3093),
    d(b'v', b'u', 0x3094),
    d(b'"', b'5', 0x309b),
    d(b'0', b'5', 0x309c),
    d(b'*', b'5', 0x309d),
    d(b'+', b'5', 0x309e),
    // DG_START_KATAKANA
    d(b'a', b'6', 0x30a1),
    d(b'A', b'6', 0x30a2),
    d(b'i', b'6', 0x30a3),
    d(b'I', b'6', 0x30a4),
    d(b'u', b'6', 0x30a5),
    d(b'U', b'6', 0x30a6),
    d(b'e', b'6', 0x30a7),
    d(b'E', b'6', 0x30a8),
    d(b'o', b'6', 0x30a9),
    d(b'O', b'6', 0x30aa),
    d(b'K', b'a', 0x30ab),
    d(b'G', b'a', 0x30ac),
    d(b'K', b'i', 0x30ad),
    d(b'G', b'i', 0x30ae),
    d(b'K', b'u', 0x30af),
    d(b'G', b'u', 0x30b0),
    d(b'K', b'e', 0x30b1),
    d(b'G', b'e', 0x30b2),
    d(b'K', b'o', 0x30b3),
    d(b'G', b'o', 0x30b4),
    d(b'S', b'a', 0x30b5),
    d(b'Z', b'a', 0x30b6),
    d(b'S', b'i', 0x30b7),
    d(b'Z', b'i', 0x30b8),
    d(b'S', b'u', 0x30b9),
    d(b'Z', b'u', 0x30ba),
    d(b'S', b'e', 0x30bb),
    d(b'Z', b'e', 0x30bc),
    d(b'S', b'o', 0x30bd),
    d(b'Z', b'o', 0x30be),
    d(b'T', b'a', 0x30bf),
    d(b'D', b'a', 0x30c0),
    d(b'T', b'i', 0x30c1),
    d(b'D', b'i', 0x30c2),
    d(b'T', b'U', 0x30c3),
    d(b'T', b'u', 0x30c4),
    d(b'D', b'u', 0x30c5),
    d(b'T', b'e', 0x30c6),
    d(b'D', b'e', 0x30c7),
    d(b'T', b'o', 0x30c8),
    d(b'D', b'o', 0x30c9),
    d(b'N', b'a', 0x30ca),
    d(b'N', b'i', 0x30cb),
    d(b'N', b'u', 0x30cc),
    d(b'N', b'e', 0x30cd),
    d(b'N', b'o', 0x30ce),
    d(b'H', b'a', 0x30cf),
    d(b'B', b'a', 0x30d0),
    d(b'P', b'a', 0x30d1),
    d(b'H', b'i', 0x30d2),
    d(b'B', b'i', 0x30d3),
    d(b'P', b'i', 0x30d4),
    d(b'H', b'u', 0x30d5),
    d(b'B', b'u', 0x30d6),
    d(b'P', b'u', 0x30d7),
    d(b'H', b'e', 0x30d8),
    d(b'B', b'e', 0x30d9),
    d(b'P', b'e', 0x30da),
    d(b'H', b'o', 0x30db),
    d(b'B', b'o', 0x30dc),
    d(b'P', b'o', 0x30dd),
    d(b'M', b'a', 0x30de),
    d(b'M', b'i', 0x30df),
    d(b'M', b'u', 0x30e0),
    d(b'M', b'e', 0x30e1),
    d(b'M', b'o', 0x30e2),
    d(b'Y', b'A', 0x30e3),
    d(b'Y', b'a', 0x30e4),
    d(b'Y', b'U', 0x30e5),
    d(b'Y', b'u', 0x30e6),
    d(b'Y', b'O', 0x30e7),
    d(b'Y', b'o', 0x30e8),
    d(b'R', b'a', 0x30e9),
    d(b'R', b'i', 0x30ea),
    d(b'R', b'u', 0x30eb),
    d(b'R', b'e', 0x30ec),
    d(b'R', b'o', 0x30ed),
    d(b'W', b'A', 0x30ee),
    d(b'W', b'a', 0x30ef),
    d(b'W', b'i', 0x30f0),
    d(b'W', b'e', 0x30f1),
    d(b'W', b'o', 0x30f2),
    d(b'N', b'6', 0x30f3),
    d(b'V', b'u', 0x30f4),
    d(b'K', b'A', 0x30f5),
    d(b'K', b'E', 0x30f6),
    d(b'V', b'a', 0x30f7),
    d(b'V', b'i', 0x30f8),
    d(b'V', b'e', 0x30f9),
    d(b'V', b'o', 0x30fa),
    d(b'.', b'6', 0x30fb),
    d(b'-', b'6', 0x30fc),
    d(b'*', b'6', 0x30fd),
    d(b'+', b'6', 0x30fe),
    // DG_START_BOPOMOFO
    d(b'b', b'4', 0x3105),
    d(b'p', b'4', 0x3106),
    d(b'm', b'4', 0x3107),
    d(b'f', b'4', 0x3108),
    d(b'd', b'4', 0x3109),
    d(b't', b'4', 0x310a),
    d(b'n', b'4', 0x310b),
    d(b'l', b'4', 0x310c),
    d(b'g', b'4', 0x310d),
    d(b'k', b'4', 0x310e),
    d(b'h', b'4', 0x310f),
    d(b'j', b'4', 0x3110),
    d(b'q', b'4', 0x3111),
    d(b'x', b'4', 0x3112),
    d(b'z', b'h', 0x3113),
    d(b'c', b'h', 0x3114),
    d(b's', b'h', 0x3115),
    d(b'r', b'4', 0x3116),
    d(b'z', b'4', 0x3117),
    d(b'c', b'4', 0x3118),
    d(b's', b'4', 0x3119),
    d(b'a', b'4', 0x311a),
    d(b'o', b'4', 0x311b),
    d(b'e', b'4', 0x311c),
    d(b'a', b'i', 0x311e),
    d(b'e', b'i', 0x311f),
    d(b'a', b'u', 0x3120),
    d(b'o', b'u', 0x3121),
    d(b'a', b'n', 0x3122),
    d(b'e', b'n', 0x3123),
    d(b'a', b'N', 0x3124),
    d(b'e', b'N', 0x3125),
    d(b'e', b'r', 0x3126),
    d(b'i', b'4', 0x3127),
    d(b'u', b'4', 0x3128),
    d(b'i', b'u', 0x3129),
    d(b'v', b'4', 0x312a),
    d(b'n', b'G', 0x312b),
    d(b'g', b'n', 0x312c),
    // DG_START_OTHER3
    d(b'1', b'c', 0x3220),
    d(b'2', b'c', 0x3221),
    d(b'3', b'c', 0x3222),
    d(b'4', b'c', 0x3223),
    d(b'5', b'c', 0x3224),
    d(b'6', b'c', 0x3225),
    d(b'7', b'c', 0x3226),
    d(b'8', b'c', 0x3227),
    d(b'9', b'c', 0x3228),
    // code points 0xe000 - 0xefff excluded, they have no assigned
    // characters, only used in proposals.
    d(b'f', b'f', 0xfb00),
    d(b'f', b'i', 0xfb01),
    d(b'f', b'l', 0xfb02),
    d(b'f', b't', 0xfb05),
    d(b's', b't', 0xfb06),
    d(0, 0, 0),
];

/// The `:digraphs!` section headers: the first result of each section.
const HEADER_TABLE: [(ResultT, Option<&CStr>); 27] = [
    (DG_START_LATIN, Some(c"Latin supplement")),
    (DG_START_GREEK, Some(c"Greek and Coptic")),
    (DG_START_CYRILLIC, Some(c"Cyrillic")),
    (DG_START_HEBREW, Some(c"Hebrew")),
    (DG_START_ARABIC, Some(c"Arabic")),
    (DG_START_LATIN_EXTENDED, Some(c"Latin extended")),
    (DG_START_GREEK_EXTENDED, Some(c"Greek extended")),
    (DG_START_PUNCTUATION, Some(c"Punctuation")),
    (DG_START_SUB_SUPER, Some(c"Super- and subscripts")),
    (DG_START_CURRENCY, Some(c"Currency")),
    (DG_START_OTHER1, Some(c"Other")),
    (DG_START_ROMAN, Some(c"Roman numbers")),
    (DG_START_ARROWS, Some(c"Arrows")),
    (DG_START_MATH, Some(c"Mathematical operators")),
    (DG_START_TECHNICAL, Some(c"Technical")),
    (DG_START_OTHER2, Some(c"Other")),
    (DG_START_DRAWING, Some(c"Box drawing")),
    (DG_START_BLOCK, Some(c"Block elements")),
    (DG_START_SHAPES, Some(c"Geometric shapes")),
    (DG_START_SYMBOLS, Some(c"Symbols")),
    (DG_START_DINGBATS, Some(c"Dingbats")),
    (DG_START_CJK_SYMBOLS, Some(c"CJK symbols and punctuation")),
    (DG_START_HIRAGANA, Some(c"Hiragana")),
    (DG_START_KATAKANA, Some(c"Katakana")),
    (DG_START_BOPOMOFO, Some(c"Bopomofo")),
    (DG_START_OTHER3, Some(c"Other")),
    (0xfffffff, None),
];

/// `_(s)`
fn tr(s: &CStr) -> *const c_char {
    // SAFETY: `s` is NUL-terminated; gettext returns it or a translation.
    unsafe { gettext(s.as_ptr()) }
}

/// A C error-message array as a pointer.
macro_rules! cmsg {
    ($e:ident) => {
        (&raw const $e).cast::<c_char>()
    };
}

/// A field of an opaque C struct, by its offset.
fn field<T>(base: *const c_void, off: u32) -> *mut T {
    base.cast::<u8>()
        .wrapping_add(off as usize)
        .cast_mut()
        .cast::<T>()
}

/// `*p`
///
/// # Safety
/// `p` points to a readable byte.
unsafe fn at(p: *const c_char) -> c_char {
    // SAFETY: caller contract.
    unsafe { p.read() }
}

/// IS_SPECIAL (keycodes.h)
fn is_special(c: c_int) -> bool {
    c < 0
}

/// utf_iscomposing_first (mbyte.h)
fn utf_iscomposing_first(c: c_int) -> bool {
    // SAFETY: utf8proc_grapheme_break only looks at the two code points.
    c >= 128 && !unsafe { utf8proc_grapheme_break(c_int::from(b' '), c) }
}

fn cur_buf() -> *mut buf_T {
    // SAFETY: a C global; main thread only.
    unsafe { (&raw const curbuf).read() }
}

fn got_int_set() -> bool {
    // SAFETY: a C global; main thread only.
    unsafe { (&raw const got_int).read() }
}

fn msg_column() -> c_int {
    // SAFETY: a C global; main thread only.
    unsafe { (&raw const msg_col).read() }
}

/// `&buf->b_kmap_state`
fn b_kmap_state(buf: *mut buf_T) -> *mut i16 {
    field(
        buf.cast(),
        nvim_digraph_offsets::NVIM_BUF_B_KMAP_STATE_OFFSET,
    )
}

/// `&buf->b_kmap_ga`
fn b_kmap_ga(buf: *mut buf_T) -> *mut garray_T {
    field(buf.cast(), nvim_digraph_offsets::NVIM_BUF_B_KMAP_GA_OFFSET)
}

/// `buf->b_p_keymap`
///
/// # Safety
/// `buf` is a valid buffer.
unsafe fn b_p_keymap(buf: *mut buf_T) -> *mut c_char {
    let p = field::<*mut c_char>(buf.cast(), nvim_digraph_offsets::NVIM_BUF_B_P_KEYMAP_OFFSET);
    // SAFETY: caller contract; b_p_keymap is a char * at this offset.
    unsafe { p.read() }
}

/// `wp->w_buffer`
///
/// # Safety
/// `wp` is a valid window.
unsafe fn w_buffer(wp: *mut win_T) -> *mut buf_T {
    let p = field::<*mut buf_T>(wp.cast(), nvim_digraph_offsets::NVIM_WIN_W_BUFFER_OFFSET);
    // SAFETY: caller contract; w_buffer is a buf_T * at this offset.
    unsafe { p.read() }
}

/// `buf->b_kmap_state`
///
/// # Safety
/// `buf` is a valid buffer.
unsafe fn kmap_state(buf: *mut buf_T) -> i16 {
    // SAFETY: caller contract.
    unsafe { b_kmap_state(buf).read() }
}

/// `buf->b_kmap_state = v`
///
/// # Safety
/// `buf` is a valid buffer.
unsafe fn set_kmap_state(buf: *mut buf_T, v: i16) {
    // SAFETY: caller contract.
    unsafe { b_kmap_state(buf).write(v) };
}

/// `buf->b_kmap_state = f(buf->b_kmap_state)`
///
/// # Safety
/// `buf` is a valid buffer.
unsafe fn update_kmap_state(buf: *mut buf_T, f: impl FnOnce(i16) -> i16) {
    // SAFETY: caller contract.
    let v = unsafe { kmap_state(buf) };
    // SAFETY: caller contract.
    unsafe { set_kmap_state(buf, f(v)) };
}

/// The user digraph table.
fn user_ga() -> *mut garray_T {
    &raw mut USER_DIGRAPHS
}

/// `user_digraphs.ga_len`
fn user_len() -> c_int {
    // SAFETY: the static; main thread only.
    unsafe { (*user_ga()).ga_len }
}

/// `&((digr_T *)user_digraphs.ga_data)[i]`, for `0 <= i < ga_len`.
fn user_at(i: c_int) -> *mut DigrT {
    // SAFETY: the static; main thread only.
    let data = unsafe { (*user_ga()).ga_data };
    data.cast::<DigrT>().wrapping_add(i as usize)
}

/// A copy of user digraph `i`, `0 <= i < ga_len`.
fn user_get(i: c_int) -> DigrT {
    debug_assert!(i >= 0 && i < user_len());
    // SAFETY: `i` is in bounds of the array.
    unsafe { user_at(i).read() }
}

/// The default digraphs, without the terminating `{ NUL, NUL, NUL }`.
fn defaults() -> impl Iterator<Item = &'static DigrT> {
    DIGRAPHDEFAULT.iter().take_while(|dp| dp.char1 != 0)
}

/// handle digraphs after typing a character
///
/// @return The digraph.
#[unsafe(no_mangle)]
pub extern "C" fn do_digraph(c: c_int) -> c_int {
    let mut c = c;
    let backspaced = &raw mut BACKSPACED;
    let lastchar = &raw mut LASTCHAR;
    // SAFETY: the statics and C globals here are main-thread only (plan Q8).
    let p_dg_on = unsafe { (&raw const p_dg).read() } != 0;
    if c == -1 {
        // init values
        // SAFETY: as above.
        unsafe { backspaced.write(-1) };
    } else if p_dg_on {
        // SAFETY: as above.
        let bs = unsafe { backspaced.read() };
        if bs >= 0 {
            c = digraph_get(bs, c, false);
        }
        // SAFETY: as above.
        unsafe { backspaced.write(-1) };

        // SAFETY: as above.
        let last = unsafe { lastchar.read() };
        if (c == K_BS || c == CTRL_H) && last >= 0 {
            // SAFETY: as above.
            unsafe { backspaced.write(last) };
        }
    }
    // SAFETY: as above.
    unsafe { lastchar.write(c) };
    c
}

/// Find a digraph for "val".  If found return the string to display it.
/// If not found return NULL.
#[unsafe(no_mangle)]
pub extern "C" fn get_digraph_for_char(val_arg: c_int) -> *mut c_char {
    let val = val_arg;
    let user = (0..user_len()).map(user_get);
    let found = user.chain(defaults().copied()).find(|dp| dp.result == val);
    let Some(dp) = found else {
        return null_mut();
    };
    let r = (&raw mut DIGRAPH_FOR_CHAR).cast::<c_char>();
    let bytes = [dp.char1 as c_char, dp.char2 as c_char, NUL];
    // SAFETY: the static return buffer has room for 3 bytes; main thread only.
    unsafe { r.copy_from_nonoverlapping(bytes.as_ptr(), 3) };
    r
}

/// `*p += d`, wrapping like the C counters it is used for.
///
/// # Safety
/// `p` points to a C global int; main thread only.
unsafe fn bump(p: *mut c_int, d: c_int) {
    // SAFETY: caller contract.
    let v = unsafe { p.read() };
    // SAFETY: caller contract.
    unsafe { p.write(v.wrapping_add(d)) };
}

/// `plain_vgetc()` with mappings off and key codes allowed.
fn vgetc_nomap() -> c_int {
    // SAFETY: C globals; main thread only.
    unsafe { bump(&raw mut no_mapping, 1) };
    // SAFETY: as above.
    unsafe { bump(&raw mut allow_keys, 1) };
    // SAFETY: plain_vgetc may run the event loop; nothing is borrowed here.
    let c = unsafe { plain_vgetc() };
    // SAFETY: as above.
    unsafe { bump(&raw mut no_mapping, -1) };
    // SAFETY: as above.
    unsafe { bump(&raw mut allow_keys, -1) };
    c
}

/// Get a digraph.  Used after typing CTRL-K on the command line or in normal
/// mode.
///
/// @param cmdline true when called from the cmdline
///
/// @returns composed character, or NUL when ESC was used.
#[unsafe(no_mangle)]
pub extern "C" fn get_digraph(cmdline: bool) -> c_int {
    let c = vgetc_nomap();

    if c == ESC {
        // ESC cancels CTRL-K
        return 0;
    }

    if is_special(c) {
        // insert special key code
        return c;
    }

    if cmdline {
        // SAFETY: char2cells only looks at the character.
        let cells = unsafe { char2cells(c) };
        // SAFETY: a C global; main thread only.
        let star = unsafe { (&raw const cmdline_star).read() };
        if cells == 1 && c < 128 && star == 0 {
            // SAFETY: called while editing the command line, as in C.
            unsafe { putcmdline(c as c_char, true) };
        }
    } else {
        // SAFETY: as in C; the return value is not needed.
        unsafe { add_to_showcmd(c) };
    }
    let cc = vgetc_nomap();

    if cc != ESC {
        // ESC cancels CTRL-K
        return digraph_get(c, cc, true);
    }
    0
}

/// Lookup the pair "char1", "char2" in the digraph tables.
///
/// @return If no match, return "char2". If "meta_char" is true and "char1"
///         is a space, return "char2" | 0x80.
fn getexactdigraph(char1: c_int, char2: c_int, meta_char: bool) -> c_int {
    if is_special(char1) || is_special(char2) {
        return char2;
    }

    let matches = |dp: &DigrT| c_int::from(dp.char1) == char1 && c_int::from(dp.char2) == char2;

    // Search user digraphs first.
    let mut retval = (0..user_len())
        .map(user_get)
        .find(|dp| matches(dp))
        .map_or(0, |dp| dp.result);

    // Search default digraphs.
    if retval == 0 {
        retval = defaults().find(|dp| matches(dp)).map_or(0, |dp| dp.result);
    }

    if retval == 0 {
        // digraph deleted or not found
        if char1 == c_int::from(b' ') && meta_char {
            // <space> <char> --> meta-char
            return char2 | 0x80;
        }
        return char2;
    }
    retval
}

/// Get digraph.
/// Allow for both char1-char2 and char2-char1
///
/// @return The digraph.
#[unsafe(no_mangle)]
pub extern "C" fn digraph_get(char1: c_int, char2: c_int, meta_char: bool) -> c_int {
    let retval = getexactdigraph(char1, char2, meta_char);
    if retval != char2 || char1 == char2 {
        return retval;
    }
    let retval = getexactdigraph(char2, char1, meta_char);
    if retval == char1 {
        return char2;
    }
    retval
}

/// Add a digraph to the digraph table.
fn registerdigraph(char1: c_int, char2: c_int, n: c_int) {
    // If the digraph already exists, replace "result".
    for i in 0..user_len() {
        let dp = user_get(i);
        if c_int::from(dp.char1) == char1 && c_int::from(dp.char2) == char2 {
            // SAFETY: `i` is in bounds; main thread only.
            unsafe { (*user_at(i)).result = n };
            return;
        }
    }

    // Add a new digraph to the table.
    // SAFETY: the static garray of digr_T; main thread only.
    unsafe { ga_grow(user_ga(), 1) };
    let len = user_len();
    // SAFETY: ga_grow made room for one more item.
    unsafe { user_at(len).write(d(char1 as u8, char2 as u8, n)) };
    // SAFETY: as above.
    unsafe { (*user_ga()).ga_len = len + 1 };
}

/// Check the characters are valid for a digraph.
/// If they are valid, returns true; otherwise, give an error message and
/// returns false.
#[unsafe(no_mangle)]
pub extern "C" fn check_digraph_chars_valid(char1: c_int, char2: c_int) -> bool {
    if char2 == 0 {
        let mut msg = [NUL; MB_MAXCHAR + 1];
        // SAFETY: a character takes at most MB_MAXCHAR bytes.
        let n = unsafe { utf_char2bytes(char1, msg.as_mut_ptr()) };
        msg[n as usize] = NUL;
        let fmt = tr(E_DIGRAPH_MUST_BE_JUST_TWO_CHARACTERS_STR);
        // SAFETY: the format takes one string, `msg` is NUL-terminated.
        unsafe { semsg(fmt, msg.as_ptr()) };
        return false;
    }
    if char1 == ESC || char2 == ESC {
        // SAFETY: a NUL-terminated message.
        unsafe { emsg(tr(c"E104: Escape not allowed in digraph")) };
        return false;
    }
    true
}

/// ascii_isdigit (ascii_defs.h)
fn ascii_isdigit(c: c_char) -> bool {
    (b'0' as c_char..=b'9' as c_char).contains(&c)
}

/// Add the digraphs in the argument to the digraph table.
/// format: {c1}{c2} char {c1}{c2} char ...
///
/// # Safety
/// `str` is a NUL-terminated, writable string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn putdigraph(str: *mut c_char) {
    debug_assert!(!str.is_null());
    let mut str = str;
    // SAFETY: caller contract; `str` stays inside the string (see below).
    while unsafe { at(str) } != NUL {
        // SAFETY: as above.
        str = unsafe { skipwhite(str) };

        // SAFETY: as above.
        if unsafe { at(str) } == NUL {
            return;
        }
        // SAFETY: as above, `str` is not at the NUL.
        let char1 = unsafe { at(str) } as u8;
        str = str.wrapping_add(1);
        // SAFETY: at worst this reads the NUL.
        let char2 = unsafe { at(str) } as u8;
        str = str.wrapping_add(1);

        // When char2 was the NUL, `str` is past it, but this returns.
        if !check_digraph_chars_valid(c_int::from(char1), c_int::from(char2)) {
            return;
        }

        // SAFETY: as above.
        str = unsafe { skipwhite(str) };

        // SAFETY: as above.
        if !ascii_isdigit(unsafe { at(str) }) {
            // SAFETY: a C error message.
            let m = unsafe { gettext(cmsg!(e_number_exp)) };
            // SAFETY: a NUL-terminated message.
            unsafe { emsg(m) };
            return;
        }
        // SAFETY: `str` points at a digit inside the string.
        let n = unsafe { getdigits_int(&raw mut str, true, 0) };

        registerdigraph(c_int::from(char1), c_int::from(char2), n);
    }
}

fn digraph_header(msg: *const c_char) {
    debug_assert!(!msg.is_null());
    if msg_column() > 0 {
        // SAFETY: message output; main thread only.
        unsafe { msg_putchar(c_int::from(b'\n')) };
    }
    // SAFETY: `msg` is a NUL-terminated header.
    unsafe { msg_outtrans(msg, HLF_CM, false) };
    // SAFETY: as above.
    unsafe { msg_putchar(c_int::from(b'\n')) };
}

#[unsafe(no_mangle)]
pub extern "C" fn listdigraphs(use_headers: bool) {
    let mut previous: ResultT = 0;

    // SAFETY: a NUL-terminated kind.
    unsafe { msg_ext_set_kind(c"list_cmd".as_ptr()) };
    // SAFETY: message output.
    unsafe { msg_putchar(c_int::from(b'\n')) };

    for dp in defaults() {
        if got_int_set() {
            break;
        }
        // May need to convert the result to 'encoding'.
        let tmp = d(
            dp.char1,
            dp.char2,
            getexactdigraph(c_int::from(dp.char1), c_int::from(dp.char2), false),
        );

        if tmp.result != 0 && tmp.result != c_int::from(tmp.char2) {
            printdigraph(
                &tmp,
                if use_headers {
                    Some(&mut previous)
                } else {
                    None
                },
            );
        }
        fast_breakcheck();
    }

    let mut i = 0;
    while i < user_len() && !got_int_set() {
        if previous >= 0 && use_headers {
            digraph_header(tr(c"Custom"));
        }
        previous = -1;
        printdigraph(&user_get(i), None);
        fast_breakcheck();
        i += 1;
    }
}

/// # Safety
/// `l` is a valid list.
unsafe fn digraph_getlist_appendpair(dp: &DigrT, l: *mut list_T) {
    // SAFETY: a new list.
    let l2 = unsafe { tv_list_alloc(2) };
    // SAFETY: caller contract; `l` takes the reference to `l2`.
    unsafe { tv_list_append_list(l, l2) };

    let mut buf = [NUL; 30];
    buf[0] = dp.char1 as c_char;
    buf[1] = dp.char2 as c_char;
    buf[2] = NUL;
    // SAFETY: `buf` is NUL-terminated.
    unsafe { tv_list_append_string(l2, buf.as_ptr(), -1) };

    // SAFETY: a character takes at most MB_MAXCHAR bytes, `buf` has 30.
    let n = unsafe { utf_char2bytes(dp.result, buf.as_mut_ptr()) };
    buf[n as usize] = NUL;
    // SAFETY: `buf` is NUL-terminated.
    unsafe { tv_list_append_string(l2, buf.as_ptr(), -1) };
}

/// # Safety
/// `rettv` is a writable typval.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn digraph_getlist_common(list_all: bool, rettv: *mut typval_T) {
    let len = (size_of_val(&DIGRAPHDEFAULT) as c_int).wrapping_add(user_len());
    // SAFETY: caller contract.
    unsafe { tv_list_alloc_ret(rettv, len as isize) };
    // SAFETY: caller contract.
    let rettv = unsafe { &*rettv };
    // SAFETY: tv_list_alloc_ret set a list.
    let l = unsafe { rettv.vval.v_list };

    if list_all {
        for dp in defaults() {
            if got_int_set() {
                break;
            }
            let tmp = d(
                dp.char1,
                dp.char2,
                getexactdigraph(c_int::from(dp.char1), c_int::from(dp.char2), false),
            );
            if tmp.result != 0 && tmp.result != c_int::from(tmp.char2) {
                // SAFETY: `l` is the new list.
                unsafe { digraph_getlist_appendpair(&tmp, l) };
            }
        }
    }

    let mut i = 0;
    while i < user_len() && !got_int_set() {
        // SAFETY: `l` is the new list.
        unsafe { digraph_getlist_appendpair(&user_get(i), l) };
        i += 1;
    }
}

fn printdigraph(dp: &DigrT, previous: Option<&mut ResultT>) {
    let mut buf = [NUL; 30];
    let list_width: c_int = 13;

    if dp.result == 0 {
        return;
    }

    if let Some(previous) = previous {
        for i in 0..HEADER_TABLE.len() {
            let (start, Some(header)) = HEADER_TABLE[i] else {
                break;
            };
            if *previous < start && dp.result >= start && dp.result < HEADER_TABLE[i + 1].0 {
                digraph_header(tr(header));
                break;
            }
        }
        *previous = dp.result;
    }
    // SAFETY: a C global; main thread only.
    let columns = unsafe { (&raw const Columns).read() };
    if msg_column() > columns.wrapping_sub(list_width) {
        // SAFETY: message output.
        unsafe { msg_putchar(c_int::from(b'\n')) };
    }

    // Make msg_col a multiple of list_width by using spaces.
    let col = msg_column();
    if col % list_width != 0 {
        // SAFETY: message output.
        unsafe { msg_advance((col / list_width + 1) * list_width) };
    }

    buf[0] = dp.char1 as c_char;
    buf[1] = dp.char2 as c_char;
    buf[2] = b' ' as c_char;
    buf[3] = NUL;
    // SAFETY: `buf` is NUL-terminated.
    unsafe { msg_outtrans(buf.as_ptr(), 0, false) };
    let mut p = 0;

    // add a space to draw a composing char on
    if utf_iscomposing_first(dp.result) {
        buf[p] = b' ' as c_char;
        p += 1;
    }
    // SAFETY: at most MB_MAXCHAR bytes, `buf` has 30.
    p += unsafe { utf_char2bytes(dp.result, buf.as_mut_ptr().wrapping_add(p)) } as usize;

    buf[p] = NUL;
    // SAFETY: `buf` is NUL-terminated.
    unsafe { msg_outtrans(buf.as_ptr(), HLF_8, false) };
    p = 0;
    // SAFETY: char2cells only looks at the character.
    if unsafe { char2cells(dp.result) } == 1 {
        buf[p] = b' ' as c_char;
        p += 1;
    }
    // SAFETY: the size bounds the write to `buf`; the format takes an int.
    unsafe {
        vim_snprintf(
            buf.as_mut_ptr().wrapping_add(p),
            buf.len() - p,
            c" %3d".as_ptr(),
            dp.result,
        )
    };
    // SAFETY: `buf` is NUL-terminated.
    unsafe { msg_outtrans(buf.as_ptr(), 0, false) };
}

/// Get the two digraph characters from a typval.
/// @return OK or FAIL.
///
/// # Safety
/// `arg` is a valid typval.
unsafe fn get_digraph_chars(arg: *const typval_T, char1: &mut c_int, char2: &mut c_int) -> c_int {
    let mut buf_chars = [NUL; NUMBUFLEN];
    // SAFETY: caller contract; `buf_chars` has NUMBUFLEN bytes.
    let chars = unsafe { tv_get_string_buf_chk(arg, buf_chars.as_mut_ptr()) };
    let mut p = chars;

    // SAFETY: `p` walks the NUL-terminated string `chars`.
    if !p.is_null() && unsafe { at(p) } != NUL {
        // SAFETY: as above.
        *char1 = unsafe { mb_cptr2char_adv(&raw mut p) };
        // SAFETY: as above.
        if unsafe { at(p) } != NUL {
            // SAFETY: as above.
            *char2 = unsafe { mb_cptr2char_adv(&raw mut p) };
            // SAFETY: as above.
            if unsafe { at(p) } == NUL {
                if check_digraph_chars_valid(*char1, *char2) {
                    return OK as c_int;
                }
                return FAIL as c_int;
            }
        }
    }
    let fmt = tr(E_DIGRAPH_MUST_BE_JUST_TWO_CHARACTERS_STR);
    // SAFETY: the format takes one string; vim_snprintf prints NULL as C does.
    unsafe { semsg(fmt, chars) };
    FAIL as c_int
}

/// # Safety
/// Both are valid typvals.
unsafe fn digraph_set_common(argchars: *const typval_T, argdigraph: *const typval_T) -> bool {
    let mut char1 = 0;
    let mut char2 = 0;
    // SAFETY: caller contract.
    if unsafe { get_digraph_chars(argchars, &mut char1, &mut char2) } == FAIL as c_int {
        return false;
    }

    let mut buf_digraph = [NUL; NUMBUFLEN];
    // SAFETY: caller contract; `buf_digraph` has NUMBUFLEN bytes.
    let digraph = unsafe { tv_get_string_buf_chk(argdigraph, buf_digraph.as_mut_ptr()) };
    if digraph.is_null() {
        return false;
    }
    let mut p = digraph;
    // SAFETY: `digraph` is NUL-terminated.
    let n = unsafe { mb_cptr2char_adv(&raw mut p) };
    // SAFETY: `p` is still inside the string.
    if unsafe { at(p) } != NUL {
        let fmt = tr(E_DIGRAPH_ARGUMENT_MUST_BE_ONE_CHARACTER_STR);
        // SAFETY: the format takes one string.
        unsafe { semsg(fmt, digraph) };
        return false;
    }

    registerdigraph(char1, char2, n);
    true
}

/// "digraph_get()" function
///
/// # Safety
/// `argvars` and `rettv` are as for every eval function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_digraph_get(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    let rettv = unsafe { &mut *rettv };
    rettv.v_type = VarType::VAR_STRING;
    rettv.vval.v_string = null_mut(); // Return empty string for failure
    // SAFETY: caller contract.
    let digraphs = unsafe { tv_get_string_chk(argvars) };

    if digraphs.is_null() {
        return;
    }
    // SAFETY: a NUL-terminated string.
    if unsafe { CStr::from_ptr(digraphs) }.count_bytes() != 2 {
        let fmt = tr(E_DIGRAPH_MUST_BE_JUST_TWO_CHARACTERS_STR);
        // SAFETY: the format takes one string.
        unsafe { semsg(fmt, digraphs) };
        return;
    }
    // SAFETY: two bytes before the NUL.
    let c0 = c_int::from(unsafe { at(digraphs) });
    // SAFETY: as above.
    let c1 = c_int::from(unsafe { at(digraphs.wrapping_add(1)) });
    let code = digraph_get(c0, c1, false);

    let mut buf = [NUL; NUMBUFLEN];
    // SAFETY: a character takes at most MB_MAXCHAR bytes.
    let n = unsafe { utf_char2bytes(code, buf.as_mut_ptr()) };
    buf[n as usize] = NUL;
    // SAFETY: `buf` is NUL-terminated.
    rettv.vval.v_string = unsafe { xstrdup(buf.as_ptr()) };
}

/// "digraph_getlist()" function
///
/// # Safety
/// `argvars` and `rettv` are as for every eval function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_digraph_getlist(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    if unsafe { tv_check_for_opt_bool_arg(argvars, 0) } == FAIL as c_int {
        return;
    }

    // SAFETY: caller contract.
    let flag_list_all = if unsafe { (*argvars).v_type } == VarType::VAR_UNKNOWN {
        false
    } else {
        // SAFETY: caller contract.
        let flag = unsafe { tv_get_bool(argvars) };
        flag != 0
    };

    // SAFETY: caller contract.
    unsafe { digraph_getlist_common(flag_list_all, rettv) };
}

/// "digraph_set()" function
///
/// # Safety
/// `argvars` and `rettv` are as for every eval function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_digraph_set(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    // SAFETY: caller contract.
    let rettv = unsafe { &mut *rettv };
    rettv.v_type = VarType::VAR_BOOL;
    rettv.vval.v_bool = BoolVarValue::kBoolVarFalse;

    // SAFETY: caller contract: two arguments.
    if !unsafe { digraph_set_common(argvars, argvars.wrapping_add(1)) } {
        return;
    }

    rettv.vval.v_bool = BoolVarValue::kBoolVarTrue;
}

/// `l->lv_first`
///
/// # Safety
/// `l` is a valid list.
unsafe fn tv_list_first(l: *const list_T) -> *mut listitem_T {
    let p = field::<*mut listitem_T>(l.cast(), nvim_list_offsets::NVIM_LIST_LV_FIRST_OFFSET);
    // SAFETY: caller contract; lv_first is a pointer at this offset.
    unsafe { p.read() }
}

/// tv_list_len (eval/typval.h)
///
/// # Safety
/// `l` is NULL or a valid list.
unsafe fn tv_list_len(l: *const list_T) -> c_int {
    if l.is_null() {
        return 0;
    }
    let len = field::<c_int>(l.cast(), nvim_list_offsets::NVIM_LIST_LV_LEN_OFFSET);
    // SAFETY: caller contract; lv_len is an int at this offset.
    unsafe { len.read() }
}

/// `&li->li_tv`
fn item_tv(li: *const listitem_T) -> *mut typval_T {
    // SAFETY: only the address of a field is computed.
    unsafe { (&raw const (*li).li_tv).cast_mut() }
}

/// "digraph_setlist()" function
///
/// # Safety
/// `argvars` and `rettv` are as for every eval function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn f_digraph_setlist(
    argvars: *mut typval_T,
    rettv: *mut typval_T,
    _fptr: EvalFuncData,
) {
    let setlist_error = || {
        let m = tr(E_DIGRAPH_SETLIST_ARGUMENT_MUST_BE_LIST_OF_LISTS_WITH_TWO_ITEMS);
        // SAFETY: a NUL-terminated message.
        unsafe { emsg(m) };
    };
    // SAFETY: caller contract.
    let rettv = unsafe { &mut *rettv };
    rettv.v_type = VarType::VAR_BOOL;
    rettv.vval.v_bool = BoolVarValue::kBoolVarFalse;

    // SAFETY: caller contract.
    let arg = unsafe { &*argvars };
    if arg.v_type != VarType::VAR_LIST {
        setlist_error();
        return;
    }

    // SAFETY: the typval holds a list.
    let pl = unsafe { arg.vval.v_list };
    if pl.is_null() {
        // Empty list always results in success.
        rettv.vval.v_bool = BoolVarValue::kBoolVarTrue;
        return;
    }

    // TV_LIST_ITER_CONST
    // SAFETY: `pl` is a valid list.
    let mut pli = unsafe { tv_list_first(pl) };
    while !pli.is_null() {
        // SAFETY: `pli` is an item of `pl`.
        let tv = unsafe { &*item_tv(pli) };
        if tv.v_type != VarType::VAR_LIST {
            setlist_error();
            return;
        }

        // SAFETY: the item holds a list.
        let l = unsafe { tv.vval.v_list };
        // SAFETY: `l` is NULL or a valid list.
        if l.is_null() || unsafe { tv_list_len(l) } != 2 {
            setlist_error();
            return;
        }

        // SAFETY: `l` has two items.
        let first = unsafe { tv_list_first(l) };
        // SAFETY: as above.
        let second = unsafe { (*first).li_next };
        // SAFETY: both are typvals of items of `l`.
        if !unsafe { digraph_set_common(item_tv(first), item_tv(second)) } {
            return;
        }
        // SAFETY: `pli` is an item of `pl`.
        pli = unsafe { (*pli).li_next };
    }

    rettv.vval.v_bool = BoolVarValue::kBoolVarTrue;
}

/// Set up key mapping tables for the 'keymap' option.
///
/// @return NULL if OK, an error message for failure.  This only needs to be
///         used when setting the option, not later when the value has already
///         been checked.
///
/// # Safety
/// `curbuf` is a valid buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn keymap_init() -> *mut c_char {
    let buf = cur_buf();
    // SAFETY: caller contract.
    unsafe { update_kmap_state(buf, |s| s & !KEYMAP_INIT) };

    // SAFETY: caller contract.
    let keymap = unsafe { b_p_keymap(buf) };
    // SAFETY: an option value is a NUL-terminated string.
    if unsafe { at(keymap) } == NUL {
        // Stop any active keymap and clear the table.  Also remove
        // b:keymap_name, as no keymap is active now.
        // SAFETY: caller contract.
        unsafe { keymap_unload() };
        // SAFETY: a NUL-terminated command.
        unsafe { do_cmdline_cmd(c"unlet! b:keymap_name".as_ptr()) };
    } else {
        // Source the keymap file.  It will contain a ":loadkeymap" command
        // which will call ex_loadkeymap() below.
        // SAFETY: a C global; 'encoding' is always set.
        let enc = unsafe { (&raw const p_enc).read() };
        // SAFETY: both are NUL-terminated.
        let klen = unsafe { CStr::from_ptr(keymap) }.count_bytes();
        // SAFETY: as above.
        let elen = unsafe { CStr::from_ptr(enc) }.count_bytes();
        let buflen = klen + elen + 14;
        // SAFETY: xmalloc never returns NULL.
        let fname = unsafe { xmalloc(buflen) }.cast::<c_char>();

        // try finding "keymap/'keymap'_'encoding'.vim"  in 'runtimepath'
        // SAFETY: bounded by buflen; two string arguments.
        unsafe { vim_snprintf(fname, buflen, c"keymap/%s_%s.vim".as_ptr(), keymap, enc) };

        // SAFETY: `fname` is NUL-terminated. Sourcing runs arbitrary
        // Vimscript; nothing is borrowed across it.
        if unsafe { source_runtime(fname, 0) } == FAIL as c_int {
            // try finding "keymap/'keymap'.vim" in 'runtimepath'
            // SAFETY: as above, but the option is re-read: sourcing may have
            // changed it.
            let keymap = unsafe { b_p_keymap(cur_buf()) };
            // SAFETY: bounded by buflen; one string argument.
            unsafe { vim_snprintf(fname, buflen, c"keymap/%s.vim".as_ptr(), keymap) };

            // SAFETY: as above.
            if unsafe { source_runtime(fname, 0) } == FAIL as c_int {
                // SAFETY: allocated above.
                unsafe { xfree(fname.cast()) };
                return c"E544: Keymap file not found".as_ptr().cast_mut();
            }
        }
        // SAFETY: allocated above.
        unsafe { xfree(fname.cast()) };
    }

    null_mut()
}

/// `eap->ea_getline(0, eap->cookie, 0, true)`
///
/// # Safety
/// `eap` is a valid exarg_T with a line getter.
unsafe fn next_line(eap: *mut exarg_T) -> *mut c_char {
    let getline = field::<LineGetter>(
        eap.cast(),
        nvim_digraph_offsets::NVIM_EXARG_EA_GETLINE_OFFSET,
    );
    let cookie = field::<*mut c_void>(eap.cast(), nvim_digraph_offsets::NVIM_EXARG_COOKIE_OFFSET);
    // SAFETY: caller contract.
    let getline = unsafe { getline.read() }.expect("ea_getline");
    // SAFETY: caller contract.
    let cookie = unsafe { cookie.read() };
    // SAFETY: the line getter of this command, called as C does.
    unsafe { getline(0, cookie, 0, true) }
}

/// `strlen(s)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn strlen(s: *const c_char) -> usize {
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(s) }.count_bytes()
}

/// `p_cpo = v`
fn set_p_cpo(v: *mut c_char) {
    // SAFETY: a C global; main thread only.
    unsafe { p_cpo = v };
}

/// ":loadkeymap" command: load the following lines as the keymap.
///
/// # Safety
/// `eap` is a valid exarg_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ex_loadkeymap(eap: *mut exarg_T) {
    let mut buf = [NUL; KMAP_LLEN + 11];
    // SAFETY: a C global; main thread only.
    let save_cpo = unsafe { (&raw const p_cpo).read() };

    let getline = field::<LineGetter>(
        eap.cast(),
        nvim_digraph_offsets::NVIM_EXARG_EA_GETLINE_OFFSET,
    );
    let cookie = field::<*mut c_void>(eap.cast(), nvim_digraph_offsets::NVIM_EXARG_COOKIE_OFFSET);
    // SAFETY: caller contract.
    let getline = unsafe { getline.read() };
    // SAFETY: caller contract.
    let cookie = unsafe { cookie.read() };
    // SAFETY: compares the line getter with getsourceline, as C does.
    if !unsafe { getline_equal(getline, cookie, Some(getsourceline)) } {
        // SAFETY: a NUL-terminated message.
        unsafe { emsg(tr(c"E105: Using :loadkeymap not in a sourced file")) };
        return;
    }

    let skip = field::<c_int>(eap.cast(), nvim_digraph_offsets::NVIM_EXARG_SKIP_OFFSET);
    // SAFETY: caller contract.
    if unsafe { skip.read() } != 0 {
        // The rest of the script is the keymap, read it and throw it away.
        loop {
            // SAFETY: caller contract.
            let line = unsafe { next_line(eap) };
            if line.is_null() {
                break;
            }
            // SAFETY: the getter returns an allocated line.
            unsafe { xfree(line.cast()) };
        }
        return;
    }

    // Stop any active keymap and clear the table.
    // SAFETY: curbuf is valid while a command runs.
    unsafe { keymap_unload() };

    let cb = cur_buf();
    // SAFETY: as above.
    unsafe { set_kmap_state(cb, 0) };
    let ga = b_kmap_ga(cb);
    // SAFETY: the buffer's keymap garray.
    unsafe { ga_init(ga, size_of::<KmapT>() as c_int, 20) };

    // Set 'cpoptions' to "C" to avoid line continuation.
    set_p_cpo(c"C".as_ptr().cast_mut());

    // Get each line of the sourced file, break at the end.
    loop {
        // SAFETY: caller contract.
        let line = unsafe { next_line(eap) };

        if line.is_null() {
            break;
        }

        // SAFETY: `line` is NUL-terminated.
        let mut p = unsafe { skipwhite(line) };

        // SAFETY: as above.
        let c = unsafe { at(p) };
        if c != b'"' as c_char && c != NUL {
            // GA_APPEND_VIA_PTR(kmap_T, &curbuf->b_kmap_ga)
            // SAFETY: the keymap garray of kmap_T.
            unsafe { ga_grow(ga, 1) };
            // SAFETY: as above.
            let len = unsafe { (*ga).ga_len };
            // SAFETY: as above.
            let kp = unsafe { (*ga).ga_data }
                .cast::<KmapT>()
                .wrapping_add(len as usize);
            // SAFETY: as above.
            unsafe { (*ga).ga_len = len + 1 };

            // SAFETY: `p` is inside `line`.
            let s = unsafe { skiptowhite(p) };
            // SAFETY: `p..s` is inside `line`.
            let n = unsafe { s.offset_from_unsigned(p) };
            // SAFETY: as above.
            let from = unsafe { xmemdupz(p.cast(), n) }.cast::<c_char>();
            // SAFETY: as above.
            p = unsafe { skipwhite(s) };
            // SAFETY: as above.
            let s = unsafe { skiptowhite(p) };
            // SAFETY: as above.
            let n = unsafe { s.offset_from_unsigned(p) };
            // SAFETY: as above.
            let to = unsafe { xmemdupz(p.cast(), n) }.cast::<c_char>();
            // SAFETY: ga_grow made room for this item.
            unsafe { kp.write(KmapT { from, to }) };

            // SAFETY: both are NUL-terminated copies.
            let from_len = unsafe { strlen(from) };
            // SAFETY: as above.
            let to_len = unsafe { strlen(to) };
            let too_long = from_len + to_len >= KMAP_LLEN;
            let (from_empty, to_empty) = (from_len == 0, to_len == 0);
            if too_long || from_empty || to_empty {
                if to_empty {
                    // SAFETY: a NUL-terminated message.
                    unsafe { emsg(tr(c"E791: Empty keymap entry")) };
                }
                // SAFETY: allocated above.
                unsafe { xfree(from.cast()) };
                // SAFETY: allocated above.
                unsafe { xfree(to.cast()) };
                // SAFETY: the item appended above is dropped again.
                unsafe { (*ga).ga_len -= 1 };
            }
        }
        // SAFETY: the getter returns an allocated line.
        unsafe { xfree(line.cast()) };
    }

    // setup ":lmap" to map the keys
    let ga = b_kmap_ga(cur_buf());
    let mut i = 0;
    // SAFETY: the keymap garray.
    while i < unsafe { (*ga).ga_len } {
        // SAFETY: `i < ga_len`.
        let kp = unsafe { (*ga).ga_data }
            .cast::<KmapT>()
            .wrapping_add(i as usize);
        // SAFETY: as above.
        let KmapT { from, to } = unsafe { kp.read() };
        // SAFETY: bounded by the size of `buf`; two string arguments.
        unsafe {
            vim_snprintf(
                buf.as_mut_ptr(),
                buf.len(),
                c"<buffer> %s %s".as_ptr(),
                from,
                to,
            )
        };
        // SAFETY: `buf` is a NUL-terminated mapping argument.
        unsafe { do_map(MAPTYPE_MAP, buf.as_mut_ptr(), MODE_LANGMAP, false) };
        i += 1;
    }

    set_p_cpo(save_cpo);

    let cb = cur_buf();
    // SAFETY: curbuf is valid.
    unsafe { update_kmap_state(cb, |s| s | KEYMAP_LOADED) };
    // SAFETY: a redraw request.
    unsafe { status_redraw_curbuf() };
}

/// Frees the buf_T.b_kmap_ga field of a buffer.
///
/// # Safety
/// `kmap_ga` is a valid garray of kmap_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn keymap_ga_clear(kmap_ga: *mut garray_T) {
    // SAFETY: caller contract.
    let ga = unsafe { &*kmap_ga };
    let kp = ga.ga_data.cast::<KmapT>();
    for i in 0..ga.ga_len.max(0) as usize {
        // SAFETY: `i < ga_len`.
        let e = unsafe { kp.wrapping_add(i).read() };
        // SAFETY: allocated by ex_loadkeymap.
        unsafe { xfree(e.from.cast()) };
        // SAFETY: as above.
        unsafe { xfree(e.to.cast()) };
    }
}

/// Stop using 'keymap'.
///
/// # Safety
/// `curbuf` is a valid buffer.
unsafe fn keymap_unload() {
    // "<buffer> " plus a "from" of up to KMAP_LLEN bytes (as accepted by
    // keymap_init()) plus NUL.
    let mut buf = [NUL; KMAP_LLEN + 11];
    // SAFETY: a C global; main thread only.
    let save_cpo = unsafe { (&raw const p_cpo).read() };

    let cb = cur_buf();
    // SAFETY: caller contract.
    if unsafe { kmap_state(cb) } & KEYMAP_LOADED == 0 {
        return;
    }

    // Set 'cpoptions' to "C" to avoid line continuation.
    set_p_cpo(c"C".as_ptr().cast_mut());

    // clear the ":lmap"s
    let ga = b_kmap_ga(cb);
    // SAFETY: the keymap garray.
    let kp = unsafe { (*ga).ga_data }.cast::<KmapT>();

    let mut i = 0;
    // SAFETY: as above.
    while i < unsafe { (*ga).ga_len } {
        // SAFETY: `i < ga_len`.
        let from = unsafe { (*kp.wrapping_add(i as usize)).from };
        // SAFETY: bounded by the size of `buf`; one string argument.
        unsafe { vim_snprintf(buf.as_mut_ptr(), buf.len(), c"<buffer> %s".as_ptr(), from) };
        // SAFETY: `buf` is a NUL-terminated mapping argument.
        unsafe { do_map(MAPTYPE_UNMAP, buf.as_mut_ptr(), MODE_LANGMAP, false) };
        i += 1;
    }
    // SAFETY: the keymap garray.
    unsafe { keymap_ga_clear(ga) };

    set_p_cpo(save_cpo);

    // SAFETY: as above.
    unsafe { ga_clear(ga) };
    // SAFETY: caller contract.
    unsafe { update_kmap_state(cb, |s| s & !KEYMAP_LOADED) };
    // SAFETY: a redraw request.
    unsafe { status_redraw_curbuf() };
}

/// Get the value to show for the language mappings, active 'keymap'.
///
/// @param fmt  format string containing one %s item
/// @param buf  buffer for the result
/// @param len  length of buffer
///
/// # Safety
/// `wp` is a valid window, `fmt` a format with one `%s`, `buf` has `len`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_keymap_str(
    wp: *mut win_T,
    fmt: *mut c_char,
    buf: *mut c_char,
    len: c_int,
) -> c_int {
    // SAFETY: caller contract.
    let wbuf = unsafe { w_buffer(wp) };
    let iminsert = field::<i64>(
        wbuf.cast(),
        nvim_digraph_offsets::NVIM_BUF_B_P_IMINSERT_OFFSET,
    );
    // SAFETY: b_p_iminsert is an OptInt (int64_t) at this offset.
    if unsafe { iminsert.read() } != B_IMODE_LMAP {
        return 0;
    }

    let old_curbuf = cur_buf();
    // SAFETY: a C global; main thread only.
    let old_curwin = unsafe { (&raw const curwin).read() };
    let mut to_evaluate = *b"b:keymap_name\0";

    // SAFETY: C globals; main thread only.
    unsafe { curbuf = wbuf };
    // SAFETY: as above.
    unsafe { curwin = wp };
    // SAFETY: as above.
    unsafe { bump(&raw mut emsg_skip, 1) };
    // SAFETY: a NUL-terminated expression.
    let s = unsafe { eval_to_string(to_evaluate.as_mut_ptr().cast(), false, false) };
    let mut p = s;
    // SAFETY: as above.
    unsafe { bump(&raw mut emsg_skip, -1) };
    // SAFETY: as above.
    unsafe { curbuf = old_curbuf };
    // SAFETY: as above.
    unsafe { curwin = old_curwin };
    // SAFETY: `p` is NULL or a NUL-terminated string.
    if p.is_null() || unsafe { at(p) } == NUL {
        // SAFETY: `wp` is valid (caller contract), and so is its buffer.
        let wbuf = unsafe { w_buffer(wp) };
        // SAFETY: as above.
        if unsafe { kmap_state(wbuf) } & KEYMAP_LOADED != 0 {
            // SAFETY: as above.
            p = unsafe { b_p_keymap(wbuf) };
        } else {
            p = c"lang".as_ptr().cast_mut();
        }
    }
    // SAFETY: caller contract: `fmt` takes one string, `buf` has `len` bytes.
    let mut plen = unsafe { vim_snprintf(buf, len as usize, fmt, p) };
    // SAFETY: allocated by eval_to_string, or NULL.
    unsafe { xfree(s.cast()) };
    if plen < 0 || plen > len.wrapping_sub(1) {
        // SAFETY: caller contract.
        unsafe { buf.write(NUL) };
        plen = 0;
    }

    plen
}
