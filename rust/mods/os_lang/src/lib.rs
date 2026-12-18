//! Rust port of `src/nvim/os/lang.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/lang.rs.h (cbindgen).
//!
//! Locale setup, `:language`, and completion of locale names. Only the
//! Linux code is here (plan Q13), gated on target_os = "linux": the
//! Windows (no LC_MESSAGES) and macOS (`lang_init`) code stays in
//! src/nvim/os/lang.c, compiled when __linux__ is not defined. On Linux,
//! `lang_init` has an empty body.

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_sys::{
    LC_ALL, LC_COLLATE, LC_CTYPE, LC_MESSAGES, LC_NUMERIC, LC_TIME, MAXPATHL, VimVarIndex,
    bindtextdomain, buf_init_isk_chartab, curbuf, exarg_T, expand_T, ga_grow, ga_init, garray_T,
    get_cmd_output, get_vim_var_str, gettext, init_isf_chartab, init_isi_chartab, maketitle,
    os_setenv, path_tail, path_tail_with_sep, semsg, set_helplang_default, set_vim_var_string,
    setlocale, skiptowhite, skipwhite, smsg, strncasecmp, strtok_r, textdomain, time_fd, time_msg,
    xfree, xstrdup, xstrlcpy,
};

/// PROJECT_NAME (auto/config.h)
const PROJECT_NAME: &CStr = c"nvim";
/// kShellOptSilent (os/shell.h)
const K_SHELL_OPT_SILENT: c_int = 8;

fn get_locale_val(what: c_int) -> *mut c_char {
    // Obtain the locale value from the libraries.
    // SAFETY: a query (NULL locale) only.
    unsafe { setlocale(what, core::ptr::null()) }
}

/// @return  true when "lang" starts with a valid language name.
///          Rejects NULL, empty string, "C", "C.UTF-8" and others.
fn is_valid_mess_lang(lang: *const c_char) -> bool {
    if lang.is_null() {
        return false;
    }
    // SAFETY: setlocale strings are NUL-terminated; the second byte is read
    // only when the first is a letter (so not the NUL).
    let a = unsafe { *lang } as u8;
    if !a.is_ascii_alphabetic() {
        return false;
    }
    // SAFETY: the first byte is a letter, so the string goes on.
    let b = unsafe { *lang.wrapping_add(1) } as u8;
    b.is_ascii_alphabetic()
}

/// Obtain the current messages language.  Used to set the default for
/// 'helplang'.  May return NULL or an empty string.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn get_mess_lang() -> *mut c_char {
    let p = get_locale_val(LC_MESSAGES as c_int);
    if is_valid_mess_lang(p) {
        p
    } else {
        core::ptr::null_mut()
    }
}

/// Get the language used for messages from the environment.
/// The function may be using NameBuff.
///
/// This uses LC_MESSAGES when available, which it is for most systems we build for
/// except for windows. Then fallback to get the value from the environment
/// ourselves, and use LC_CTYPE as a last resort.
fn get_mess_env() -> *mut c_char {
    get_locale_val(LC_MESSAGES as c_int)
}

/// Set the "v:lang" variable according to the current locale setting.
/// Also do "v:lc_time"and "v:ctype".
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn set_lang_var() {
    for (var, loc) in [
        (VimVarIndex::VV_CTYPE, get_locale_val(LC_CTYPE as c_int)),
        (VimVarIndex::VV_LANG, get_mess_env()),
        (VimVarIndex::VV_LC_TIME, get_locale_val(LC_TIME as c_int)),
        (VimVarIndex::VV_COLLATE, get_locale_val(LC_COLLATE as c_int)),
    ] {
        // SAFETY: a valid v: variable; NUL-terminated or NULL.
        unsafe { set_vim_var_string(var, loc, -1) };
    }
}

/// Setup to use the current locale (for ctype() and many other things).
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn init_locale() {
    // SAFETY: setlocale with literal arguments.
    unsafe { setlocale(LC_ALL as c_int, c"".as_ptr()) };

    // Make sure strtod() uses a decimal point, not a comma.
    // SAFETY: as above.
    unsafe { setlocale(LC_NUMERIC as c_int, c"C".as_ptr()) };

    let mut localepath = [0 as c_char; MAXPATHL as usize];
    // snprintf(localepath, sizeof(localepath), "%s", v:progpath)
    // SAFETY: a valid v: variable.
    let progpath = unsafe { get_vim_var_str(VimVarIndex::VV_PROGPATH) };
    // SAFETY: `localepath` holds its length; xstrlcpy truncates like snprintf.
    unsafe { xstrlcpy(localepath.as_mut_ptr(), progpath, localepath.len()) };
    // SAFETY: NUL-terminated; the tail points into it.
    let tail = unsafe { path_tail_with_sep(localepath.as_mut_ptr()) };
    // SAFETY: as above.
    unsafe { tail.write(0) };
    // SAFETY: as above.
    let tail = unsafe { path_tail(localepath.as_ptr()) };
    let used = tail as usize - localepath.as_ptr() as usize;
    // SAFETY: the rest of `localepath` from `tail`.
    unsafe { xstrlcpy(tail, c"share/locale".as_ptr(), localepath.len() - used) };
    // SAFETY: NUL-terminated strings.
    unsafe { bindtextdomain(PROJECT_NAME.as_ptr(), localepath.as_ptr()) };
    // SAFETY: as above.
    unsafe { textdomain(PROJECT_NAME.as_ptr()) };
    // TIME_MSG("locale set")
    // SAFETY: the --startuptime file, main thread only.
    if !unsafe { time_fd }.is_null() {
        // SAFETY: a NUL-terminated message; no start time.
        unsafe { time_msg(c"locale set".as_ptr(), core::ptr::null()) };
    }
}

/// `_(s)`
fn tr(s: &'static CStr) -> *const c_char {
    // SAFETY: gettext returns `s` or a static translation.
    unsafe { gettext(s.as_ptr()) }
}

/// ":language":  Set the language (locale).
///
/// @param eap
///
/// # Safety
/// `eap` is the command's valid exarg_T.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ex_language(eap: *mut exarg_T) {
    let mut what = LC_ALL as c_int;
    let mut whatstr: &CStr = c"";
    let off = nvim_sys::nvim_exarg_offsets::NVIM_EXARG_ARG_OFFSET as usize;
    // SAFETY: `eap->arg` (a `char *`) at the offset the C compiler computed.
    let arg = unsafe {
        eap.cast::<u8>()
            .wrapping_add(off)
            .cast::<*mut c_char>()
            .read()
    };
    let mut name = arg;

    // Check for "messages {name}", "ctype {name}" or "time {name}" argument.
    // Allow abbreviation, but require at least 3 characters to avoid
    // confusion with a two letter language name "me" or "ct".
    // SAFETY: a NUL-terminated argument.
    let p = unsafe { skiptowhite(arg) };
    // SAFETY: points into the argument.
    let pc = unsafe { *p } as u8;
    let n = p as usize - arg as usize;
    if (pc == 0 || pc == b' ' || pc == b'\t') && n >= 3 {
        for (word, w, ws) in [
            (c"messages", LC_MESSAGES as c_int, c"messages "),
            (c"ctype", LC_CTYPE as c_int, c"ctype "),
            (c"time", LC_TIME as c_int, c"time "),
            (c"collate", LC_COLLATE as c_int, c"collate "),
        ] {
            // SAFETY: both strings hold at least `n` bytes or a NUL before.
            if unsafe { strncasecmp(arg, word.as_ptr(), n as u64) } == 0 {
                what = w;
                // SAFETY: NUL-terminated.
                name = unsafe { skipwhite(p) };
                whatstr = ws;
                break;
            }
        }
    }

    // SAFETY: NUL-terminated.
    if unsafe { *name } == 0 {
        let mut p = if what == LC_MESSAGES as c_int {
            get_mess_env()
        } else {
            // SAFETY: a query.
            unsafe { setlocale(what, core::ptr::null()) }
        };
        // SAFETY: NUL-terminated or NULL.
        if p.is_null() || unsafe { *p } == 0 {
            p = c"Unknown".as_ptr().cast_mut();
        }
        // SAFETY: the format takes two strings.
        unsafe { smsg(0, tr(c"Current %slanguage: \"%s\""), whatstr.as_ptr(), p) };
    } else {
        // SAFETY: NUL-terminated.
        let loc = unsafe { setlocale(what, name) };
        // Make sure strtod() uses a decimal point, not a comma.
        // SAFETY: literal arguments.
        unsafe { setlocale(LC_NUMERIC as c_int, c"C".as_ptr()) };
        if loc.is_null() {
            // SAFETY: the format takes one string.
            unsafe { semsg(tr(c"E197: Cannot set language to \"%s\""), name) };
        } else {
            // Need to do this for GNU gettext, otherwise cached translations
            // will be used again.
            // SAFETY: glibc's counter, main thread only.
            unsafe { nvim_sys::intl::_nl_msg_cat_cntr += 1 };
            // Reset $LC_ALL, otherwise it would overrule everything.
            // SAFETY: NUL-terminated strings.
            unsafe { os_setenv(c"LC_ALL".as_ptr(), c"".as_ptr(), 1) };

            if what != LC_TIME as c_int && what != LC_COLLATE as c_int {
                // Tell gettext() what to translate to.  It apparently doesn't
                // use the currently effective locale.
                if what == LC_ALL as c_int {
                    // SAFETY: as above.
                    unsafe { os_setenv(c"LANG".as_ptr(), name, 1) };

                    // Clear $LANGUAGE because GNU gettext uses it.
                    // SAFETY: as above.
                    unsafe { os_setenv(c"LANGUAGE".as_ptr(), c"".as_ptr(), 1) };
                }
                if what != LC_CTYPE as c_int {
                    // SAFETY: as above.
                    unsafe { os_setenv(c"LC_MESSAGES".as_ptr(), name, 1) };
                    // SAFETY: NUL-terminated.
                    unsafe { set_helplang_default(name) };
                }
            }

            // Set v:lang, v:lc_time, v:collate and v:ctype to the final result.
            set_lang_var();
            // SAFETY: main thread.
            unsafe { maketitle() };
        }
    }

    // TODO(bfredl): isident=@ should not depend on the locale
    // SAFETY: the current buffer, main thread only.
    let buf = unsafe { curbuf };
    // SAFETY: as above.
    unsafe { buf_init_isk_chartab(buf) };
    // SAFETY: main thread.
    unsafe { init_isf_chartab() };
    // SAFETY: main thread.
    unsafe { init_isi_chartab() };
}

struct Locales(UnsafeCell<(*mut *mut c_char, bool)>);
// SAFETY: completion runs on the main thread only, like the C statics.
unsafe impl Sync for Locales {}

/// `locales` (array of all available locales) and `did_init_locales`.
static LOCALES: Locales = Locales(UnsafeCell::new((core::ptr::null_mut(), false)));

/// @return  an array of strings for all available locales + NULL for the
///          last element or,
///          NULL in case of error.
fn find_locales() -> *mut *mut c_char {
    // SAFETY: all-zero is valid storage for ga_init to fill.
    let mut locales_ga: garray_T = unsafe { core::mem::zeroed() };
    let mut saveptr: *mut c_char = core::ptr::null_mut();

    // Find all available locales by running command "locale -a".  If this
    // doesn't work we won't have completion.
    // SAFETY: get_cmd_output does not modify the command.
    let locale_a = unsafe {
        get_cmd_output(
            c"locale -a".as_ptr().cast_mut(),
            core::ptr::null_mut(),
            K_SHELL_OPT_SILENT,
            core::ptr::null_mut(),
        )
    };
    if locale_a.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: a local garray.
    unsafe {
        ga_init(
            &mut locales_ga,
            core::mem::size_of::<*mut c_char>() as c_int,
            20,
        )
    };

    // Transform locale_a string where each locale is separated by "\n"
    // into an array of locale strings.
    // SAFETY: an owned, NUL-terminated, writable string.
    let mut loc = unsafe { strtok_r(locale_a, c"\n".as_ptr(), &mut saveptr) };

    while !loc.is_null() {
        // SAFETY: a token of `locale_a`.
        let copy = unsafe { xstrdup(loc) };
        // GA_APPEND(char *, &locales_ga, loc)
        // SAFETY: the local garray.
        unsafe { ga_grow(&mut locales_ga, 1) };
        let slot = locales_ga
            .ga_data
            .cast::<*mut c_char>()
            .wrapping_add(locales_ga.ga_len as usize);
        // SAFETY: ga_grow made room at ga_len.
        unsafe { slot.write(copy) };
        locales_ga.ga_len += 1;
        // SAFETY: continues the tokenization.
        loc = unsafe { strtok_r(core::ptr::null_mut(), c"\n".as_ptr(), &mut saveptr) };
    }
    // SAFETY: allocated by get_cmd_output.
    unsafe { xfree(locale_a.cast::<c_void>()) };
    // Guarantee that .ga_data is NULL terminated
    // SAFETY: the local garray.
    unsafe { ga_grow(&mut locales_ga, 1) };
    let slot = locales_ga
        .ga_data
        .cast::<*mut c_char>()
        .wrapping_add(locales_ga.ga_len as usize);
    // SAFETY: room at ga_len.
    unsafe { slot.write(core::ptr::null_mut()) };
    locales_ga.ga_data.cast::<*mut c_char>()
}

/// Lazy initialization of all available locales.
fn init_locales() {
    // SAFETY: main thread only.
    let st = unsafe { &mut *LOCALES.0.get() };
    if st.1 {
        return;
    }

    st.1 = true;
    st.0 = find_locales();
}

/// Free the locale list (EXITFREE).
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn free_locales() {
    // SAFETY: main thread only.
    let st = unsafe { &mut *LOCALES.0.get() };
    if st.0.is_null() {
        return;
    }

    let mut i = 0;
    loop {
        // SAFETY: a NULL-terminated array from find_locales.
        let s = unsafe { *st.0.wrapping_add(i) };
        if s.is_null() {
            break;
        }
        // SAFETY: xstrdup'd in find_locales.
        unsafe { xfree(s.cast::<c_void>()) };
        i += 1;
    }
    // SAFETY: the array's own allocation.
    unsafe { xfree(st.0.cast::<c_void>()) };
    st.0 = core::ptr::null_mut();
}

/// `locales[idx]` (NULL if there are none).
fn locale_at(idx: c_int) -> *mut c_char {
    init_locales();
    // SAFETY: main thread only.
    let l = unsafe { (*LOCALES.0.get()).0 };
    if l.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: ExpandGeneric stops at the NULL terminator, so idx is in range.
    unsafe { *l.wrapping_offset(idx as isize) }
}

/// Function given to ExpandGeneric() to obtain the possible arguments of the
/// ":language" command.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn get_lang_arg(_xp: *mut expand_T, idx: c_int) -> *mut c_char {
    match idx {
        0 => c"messages".as_ptr().cast_mut(),
        1 => c"ctype".as_ptr().cast_mut(),
        2 => c"time".as_ptr().cast_mut(),
        3 => c"collate".as_ptr().cast_mut(),
        _ => locale_at(idx - 4),
    }
}

/// Function given to ExpandGeneric() to obtain the available locales.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn get_locales(_xp: *mut expand_T, idx: c_int) -> *mut c_char {
    locale_at(idx)
}

/// Platform locale setup; nothing to do on Linux (the macOS code stays in C).
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn lang_init() {}
