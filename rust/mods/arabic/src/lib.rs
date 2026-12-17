//! Rust port of `src/nvim/arabic.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/arabic.rs.h (cbindgen).
//!
//! Arabic shaping: picks the isolated, initial, medial or final presentation
//! form of a letter from its neighbours, and joins LAM + ALEF into one
//! ligature. Authors of the C version: Nadim Shaikli & Isam Bayazidi; Farsi
//! support by Ali Gholami Rudi; further work by Ameretat Reith.

use core::ffi::c_int;

// Unicode values for the Arabic characters the code refers to by name.
const HAMZA: u32 = 0x0621;
const ALEF_MADDA: u32 = 0x0622;
const ALEF_HAMZA_ABOVE: u32 = 0x0623;
const ALEF_HAMZA_BELOW: u32 = 0x0625;
const ALEF: u32 = 0x0627;
const LAM: u32 = 0x0644;
const BYTE_ORDER_MARK: u32 = 0xfeff;

/// One letter and its presentation forms (0 = the letter has no such form).
struct AChar {
    c: u32,
    isolated: u32,
    initial: u32,
    medial: u32,
    final_: u32,
}

const fn ac(c: u32, isolated: u32, initial: u32, medial: u32, final_: u32) -> AChar {
    AChar {
        c,
        isolated,
        initial,
        medial,
        final_,
    }
}

/// Sorted by `c` (binary search).
#[rustfmt::skip]
static ACHARS: [AChar; 54] = [
    ac(HAMZA, 0xfe80, 0, 0, 0),
    ac(ALEF_MADDA, 0xfe81, 0, 0, 0xfe82),
    ac(ALEF_HAMZA_ABOVE, 0xfe83, 0, 0, 0xfe84),
    ac(0x0624 /* WAW_HAMZA */, 0xfe85, 0, 0, 0xfe86),
    ac(ALEF_HAMZA_BELOW, 0xfe87, 0, 0, 0xfe88),
    ac(0x0626 /* YEH_HAMZA */, 0xfe89, 0xfe8b, 0xfe8c, 0xfe8a),
    ac(ALEF, 0xfe8d, 0, 0, 0xfe8e),
    ac(0x0628 /* BEH */, 0xfe8f, 0xfe91, 0xfe92, 0xfe90),
    ac(0x0629 /* TEH_MARBUTA */, 0xfe93, 0, 0, 0xfe94),
    ac(0x062a /* TEH */, 0xfe95, 0xfe97, 0xfe98, 0xfe96),
    ac(0x062b /* THEH */, 0xfe99, 0xfe9b, 0xfe9c, 0xfe9a),
    ac(0x062c /* JEEM */, 0xfe9d, 0xfe9f, 0xfea0, 0xfe9e),
    ac(0x062d /* HAH */, 0xfea1, 0xfea3, 0xfea4, 0xfea2),
    ac(0x062e /* KHAH */, 0xfea5, 0xfea7, 0xfea8, 0xfea6),
    ac(0x062f /* DAL */, 0xfea9, 0, 0, 0xfeaa),
    ac(0x0630 /* THAL */, 0xfeab, 0, 0, 0xfeac),
    ac(0x0631 /* REH */, 0xfead, 0, 0, 0xfeae),
    ac(0x0632 /* ZAIN */, 0xfeaf, 0, 0, 0xfeb0),
    ac(0x0633 /* SEEN */, 0xfeb1, 0xfeb3, 0xfeb4, 0xfeb2),
    ac(0x0634 /* SHEEN */, 0xfeb5, 0xfeb7, 0xfeb8, 0xfeb6),
    ac(0x0635 /* SAD */, 0xfeb9, 0xfebb, 0xfebc, 0xfeba),
    ac(0x0636 /* DAD */, 0xfebd, 0xfebf, 0xfec0, 0xfebe),
    ac(0x0637 /* TAH */, 0xfec1, 0xfec3, 0xfec4, 0xfec2),
    ac(0x0638 /* ZAH */, 0xfec5, 0xfec7, 0xfec8, 0xfec6),
    ac(0x0639 /* AIN */, 0xfec9, 0xfecb, 0xfecc, 0xfeca),
    ac(0x063a /* GHAIN */, 0xfecd, 0xfecf, 0xfed0, 0xfece),
    ac(0x0640 /* TATWEEL */, 0, 0x0640, 0x0640, 0x0640),
    ac(0x0641 /* FEH */, 0xfed1, 0xfed3, 0xfed4, 0xfed2),
    ac(0x0642 /* QAF */, 0xfed5, 0xfed7, 0xfed8, 0xfed6),
    ac(0x0643 /* KAF */, 0xfed9, 0xfedb, 0xfedc, 0xfeda),
    ac(LAM, 0xfedd, 0xfedf, 0xfee0, 0xfede),
    ac(0x0645 /* MEEM */, 0xfee1, 0xfee3, 0xfee4, 0xfee2),
    ac(0x0646 /* NOON */, 0xfee5, 0xfee7, 0xfee8, 0xfee6),
    ac(0x0647 /* HEH */, 0xfee9, 0xfeeb, 0xfeec, 0xfeea),
    ac(0x0648 /* WAW */, 0xfeed, 0, 0, 0xfeee),
    ac(0x0649 /* ALEF_MAKSURA */, 0xfeef, 0, 0, 0xfef0),
    ac(0x064a /* YEH */, 0xfef1, 0xfef3, 0xfef4, 0xfef2),
    ac(0x064b /* FATHATAN */, 0xfe70, 0, 0, 0),
    ac(0x064c /* DAMMATAN */, 0xfe72, 0, 0, 0),
    ac(0x064d /* KASRATAN */, 0xfe74, 0, 0, 0),
    ac(0x064e /* FATHA */, 0xfe76, 0, 0xfe77, 0),
    ac(0x064f /* DAMMA */, 0xfe78, 0, 0xfe79, 0),
    ac(0x0650 /* KASRA */, 0xfe7a, 0, 0xfe7b, 0),
    ac(0x0651 /* SHADDA */, 0xfe7c, 0, 0xfe7c, 0),
    ac(0x0652 /* SUKUN */, 0xfe7e, 0, 0xfe7f, 0),
    ac(0x0653 /* MADDA_ABOVE */, 0, 0, 0, 0),
    ac(0x0654 /* HAMZA_ABOVE */, 0, 0, 0, 0),
    ac(0x0655 /* HAMZA_BELOW */, 0, 0, 0, 0),
    ac(0x067e /* PEH */, 0xfb56, 0xfb58, 0xfb59, 0xfb57),
    ac(0x0686 /* TCHEH */, 0xfb7a, 0xfb7c, 0xfb7d, 0xfb7b),
    ac(0x0698 /* JEH */, 0xfb8a, 0, 0, 0xfb8b),
    ac(0x06a9 /* FKAF */, 0xfb8e, 0xfb90, 0xfb91, 0xfb8f),
    ac(0x06af /* GAF */, 0xfb92, 0xfb94, 0xfb95, 0xfb93),
    ac(0x06cc /* FYEH */, 0xfbfc, 0xfbfe, 0xfbff, 0xfbfd),
];

/// The table entry for `c`. Like the C code, `c` is compared as unsigned, so a
/// negative value is never found.
fn find_achar(c: c_int) -> Option<&'static AChar> {
    let c = c as u32;
    ACHARS
        .binary_search_by_key(&c, |a| a.c)
        .ok()
        .map(|i| &ACHARS[i])
}

/// Whether the given letters can be joined: `c1` has a form that connects
/// forward (initial or medial) and `c2` one that connects backward (final or
/// medial).
fn can_join(c1: c_int, c2: c_int) -> bool {
    match (find_achar(c1), find_achar(c2)) {
        (Some(a1), Some(a2)) => {
            (a1.initial != 0 || a1.medial != 0) && (a2.final_ != 0 || a2.medial != 0)
        }
        _ => false,
    }
}

/// Isolated LAM-ALEF ligature for the ALEF variant `hid_c`, 0 if none.
fn chg_c_laa2i(hid_c: c_int) -> u32 {
    match hid_c as u32 {
        ALEF_MADDA => 0xfef5,
        ALEF_HAMZA_ABOVE => 0xfef7,
        ALEF_HAMZA_BELOW => 0xfef9,
        ALEF => 0xfefb,
        _ => 0,
    }
}

/// Final LAM-ALEF ligature for the ALEF variant `hid_c`, 0 if none.
fn chg_c_laa2f(hid_c: c_int) -> u32 {
    match hid_c as u32 {
        ALEF_MADDA => 0xfef6,
        ALEF_HAMZA_ABOVE => 0xfef8,
        ALEF_HAMZA_BELOW => 0xfefa,
        ALEF => 0xfefc,
        _ => 0,
    }
}

/// An Arabic letter from the table, or the byte order mark.
fn a_is_ok(c: c_int) -> bool {
    find_achar(c).is_some() || c as u32 == BYTE_ORDER_MARK
}

/// [`a_is_ok`], except HAMZA.
fn a_is_valid(c: c_int) -> bool {
    a_is_ok(c) && c as u32 != HAMZA
}

/// Check whether we are dealing with a character that could be regarded as an
/// Arabic combining character, need to check the character before this.
///
/// Only with 'arabicshape' on and 'termbidi' off.
#[unsafe(no_mangle)]
pub extern "C" fn arabic_maycombine(two: c_int) -> bool {
    // SAFETY: reads an option value; options only change on the main thread,
    // which is the one calling this.
    let arshape = unsafe { nvim_sys::p_arshape };
    // SAFETY: as above.
    let tbidi = unsafe { nvim_sys::p_tbidi };
    arshape != 0 && tbidi == 0 && is_alef(two)
}

/// One of the ALEF variants that join with a preceding LAM.
fn is_alef(c: c_int) -> bool {
    matches!(
        c as u32,
        ALEF_MADDA | ALEF_HAMZA_ABOVE | ALEF_HAMZA_BELOW | ALEF
    )
}

/// Check whether we are dealing with Arabic combining characters.
/// Returns false for negative values.
/// Note: these are NOT really composing characters!
#[unsafe(no_mangle)]
pub extern "C" fn arabic_combine(one: c_int, two: c_int) -> bool {
    one as u32 == LAM && arabic_maycombine(two)
}

/// Do Arabic shaping on character `c`. Returns the shaped character.
///
/// - in/out: `c1p` points to the first composing char for `c` (cleared when
///   LAM and ALEF are joined into one ligature).
/// - in: `prev_c` is the previous character (not shaped), `prev_c1` its first
///   composing char; `next_c` is the next character (not shaped).
///
/// A character missing from the table is returned unchanged. That includes the
/// byte order mark, which the C version accepted and then dereferenced NULL for
/// (its only caller never passes it).
///
/// # Safety
/// `c1p` must point to a writable int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arabic_shape(
    c: c_int,
    c1p: *mut c_int,
    prev_c: c_int,
    prev_c1: c_int,
    next_c: c_int,
) -> c_int {
    // Deal only with Arabic character, pass back all others
    if !a_is_ok(c) {
        return c;
    }
    // SAFETY: the caller guarantees `c1p` is a valid, writable int.
    let c1 = unsafe { &mut *c1p };
    shape(c, c1, prev_c, prev_c1, next_c, |a, b| arabic_combine(a, b))
}

/// [`arabic_shape`] for an Arabic `c`, with the LAM-ALEF test passed in
/// (`arabic_combine`, which depends on two options).
fn shape(
    c: c_int,
    c1: &mut c_int,
    prev_c: c_int,
    prev_c1: c_int,
    next_c: c_int,
    combine: fn(c_int, c_int) -> bool,
) -> c_int {
    let curr_laa = combine(c, *c1);
    let prev_laa = combine(prev_c, prev_c1);

    let curr_c = if curr_laa {
        let shaped = if a_is_valid(prev_c) && can_join(prev_c, LAM as c_int) && !prev_laa {
            chg_c_laa2f(*c1)
        } else {
            chg_c_laa2i(*c1)
        };
        // Remove the composing character
        *c1 = 0;
        shaped
    } else if let Some(curr_a) = find_achar(c) {
        let backward_combine = !prev_laa && can_join(prev_c, c);
        let forward_combine = can_join(c, next_c);
        match (backward_combine, forward_combine) {
            (true, true) => curr_a.medial,
            (true, false) => curr_a.final_,
            (false, true) => curr_a.initial,
            (false, false) => curr_a.isolated,
        }
    } else {
        0
    };

    // Character missing from the table means using original character.
    if curr_c == 0 { c } else { curr_c as c_int }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `arabic_combine()` with 'arabicshape' on and 'termbidi' off.
    fn combine_on(one: c_int, two: c_int) -> bool {
        one as u32 == LAM && is_alef(two)
    }

    fn beh(prev: c_int, prev1: c_int, next: c_int) -> c_int {
        shape(0x0628, &mut 0, prev, prev1, next, combine_on)
    }

    #[test]
    fn table_is_sorted() {
        assert!(ACHARS.windows(2).all(|w| w[0].c < w[1].c));
    }

    #[test]
    fn finds_every_letter_and_nothing_else() {
        for a in &ACHARS {
            assert_eq!(find_achar(a.c as c_int).map(|x| x.c), Some(a.c));
        }
        for c in [-1, 0, 0x0620, 0x0656, 0x06cd, 0xfeff] {
            assert!(find_achar(c).is_none(), "{c:#x}");
        }
    }

    #[test]
    fn shapes_beh() {
        assert_eq!(beh(0, 0, 0), 0xfe8f);
        assert_eq!(beh(0, 0, 0x0628), 0xfe91);
        assert_eq!(beh(0x0628, 0, 0x0628), 0xfe92);
        assert_eq!(beh(0x0628, 0, 0), 0xfe90);
        // A harakah has a medial form but no initial one; that is enough to join.
        assert_eq!(beh(0x064e, 0, 0), 0xfe90);
        // LAM joins forward; LAM-ALEF does not.
        assert_eq!(beh(LAM as c_int, 0, 0), 0xfe90);
        assert_eq!(beh(LAM as c_int, ALEF as c_int, 0), 0xfe8f);
    }

    #[test]
    fn joins_lam_alef() {
        let mut c1 = ALEF as c_int;
        assert_eq!(shape(LAM as c_int, &mut c1, 0, 0, 0, combine_on), 0xfefb);
        assert_eq!(c1, 0);
        let mut c1 = ALEF_MADDA as c_int;
        assert_eq!(
            shape(LAM as c_int, &mut c1, 0x0628, 0, 0, combine_on),
            0xfef6
        );
    }

    #[test]
    fn byte_order_mark_is_returned_unchanged() {
        assert_eq!(shape(0xfeff, &mut 0, 0x0628, 0, 0x0628, combine_on), 0xfeff);
    }

    /// Randomized: over Arabic letters, presentation forms, the BOM and extreme
    /// ints, shaping never panics; a character outside the table comes back
    /// unchanged; a shaped one lands in a presentation-forms block; and the
    /// composing char is cleared exactly when LAM + ALEF combine.
    #[test]
    fn random_contexts_shape_sanely() {
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move || {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            x.wrapping_mul(0x2545_f491_4f6c_dd1d)
        };
        let mut pick = move || -> c_int {
            let r = next();
            match r % 6 {
                0..=2 => 0x0600 + ((r >> 8) % 0x100) as c_int,
                3 => 0xfb50 + ((r >> 8) % 0x4b0) as c_int,
                4 => [0, -1, 0xfeff, 0x0644, c_int::MAX, c_int::MIN][(r >> 8) as usize % 6],
                _ => (r >> 8) as c_int,
            }
        };
        for _ in 0..200_000 {
            let (c, c1, prev, prev1, next_c) = (pick(), pick(), pick(), pick(), pick());
            let mut c1_out = c1;
            let r = shape(c, &mut c1_out, prev, prev1, next_c, combine_on);
            let laa = combine_on(c, c1);
            assert_eq!(c1_out == 0, laa || c1 == 0, "c1 for {c:#x} {c1:#x}");
            if !laa && find_achar(c).is_none() {
                assert_eq!(r, c);
            } else if r != c {
                assert!(
                    (0xfb50..=0xfdff).contains(&r) || (0xfe70..=0xfeff).contains(&r),
                    "{c:#x} -> {r:#x}"
                );
            }
        }
    }
}
