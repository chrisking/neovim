//! Generated API keysets (`options_keysets.generated.h` & co.) stay C until
//! wave 7 (PORTING.md 5). Rust reads the keyset structs through bindgen and
//! the `KEYSET_OPTIDX_*` indexes through named constants (plan wave 3, Q5).

use crate::OptionalKeys;

/// `HAS_KEY(d, typ, key)` (api/private/helpers.h): whether the keyset field
/// with index `idx` (`KEYSET_OPTIDX_<typ>__<key>`) was set.
#[inline]
pub const fn has_key(is_set: OptionalKeys, idx: u32) -> bool {
    (is_set & (1u64 << idx)) != 0
}
