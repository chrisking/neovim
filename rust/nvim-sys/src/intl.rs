//! GNU gettext's message-catalog counter, which glibc exports but declares
//! in no header (C declares it locally under HAVE_NL_MSG_CAT_CNTR).

use core::ffi::c_int;

unsafe extern "C" {
    /// Bumped to make gettext drop its cached translations.
    pub static mut _nl_msg_cat_cntr: c_int;
}
