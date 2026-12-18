//! Rust port of `src/nvim/os/stdpaths.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/stdpaths.rs.h (cbindgen).
//!
//! XDG base directories and `$NVIM_APPNAME`. Only the POSIX branches are
//! ported (plan Q13); the Windows defaults never compile here.

use core::ffi::{CStr, c_char, c_void};
use nvim_sys::{
    IOSIZE, IObuff, NameBuff, PathCmpFlags, XDGVarType, concat_fnames_realloc, expand_env_save,
    memchrsub, memcnt, os_env_exists, os_getenv, os_getenv_noalloc, path_equal, path_is_absolute,
    strtok_r, vim_gettempdir, xfree, xmemcpyz, xmemdupz, xrealloc, xstrdup, xstrlcpy,
};

type XDGVarTypeT = XDGVarType::Type;

/// Names of the environment variables, mapped to XDGVarType values
const XDG_ENV_VARS: [&CStr; 7] = [
    c"XDG_CONFIG_HOME",
    c"XDG_DATA_HOME",
    c"XDG_CACHE_HOME",
    c"XDG_STATE_HOME",
    c"XDG_RUNTIME_DIR",
    c"XDG_CONFIG_DIRS",
    c"XDG_DATA_DIRS",
];

/// Defaults for XDGVarType values
///
/// Used in case environment variables contain nothing. Need to be expanded.
const XDG_DEFAULTS: [Option<&CStr>; 7] = [
    Some(c"~/.config"),
    Some(c"~/.local/share"),
    Some(c"~/.cache"),
    Some(c"~/.local/state"),
    None, // Decided by vim_mktempdir().
    Some(c"/etc/xdg/"),
    Some(c"/usr/local/share/:/usr/share/"),
];

/// ENV_SEPSTR on POSIX.
const ENV_SEPSTR: &CStr = c":";

fn name_buff() -> *mut c_char {
    (&raw mut NameBuff).cast::<c_char>()
}

/// Length of a C array, from its address alone.
const fn array_len<T, const N: usize>(_: *const [T; N]) -> usize {
    N
}

/// Gets the value of $NVIM_APPNAME, or "nvim" if not set.
///
/// @param namelike Write "name-like" value (no path separators) in `NameBuff`.
///
/// @return $NVIM_APPNAME value
#[unsafe(no_mangle)]
pub extern "C" fn get_appname(namelike: bool) -> *const c_char {
    let nb = name_buff();
    let size = array_len(&raw const NameBuff); // sizeof(NameBuff)
    // SAFETY: a NUL-terminated name; the value lands in NameBuff.
    let env_val = unsafe { os_getenv_noalloc(c"NVIM_APPNAME".as_ptr()) };

    if env_val.is_null() {
        // SAFETY: NameBuff holds `size` bytes.
        unsafe { xstrlcpy(nb, c"nvim".as_ptr(), size) };
    }

    // TO_SLASH(NameBuff): nothing to do on POSIX.

    if namelike {
        // Appname may be a relative path, replace slashes to make it name-like.
        // SAFETY: NameBuff holds `size` bytes.
        unsafe { memchrsub(nb.cast::<c_void>(), b'/' as c_char, b'-' as c_char, size) };
        // SAFETY: as above.
        unsafe { memchrsub(nb.cast::<c_void>(), b'\\' as c_char, b'-' as c_char, size) };
    }

    nb
}

/// Ensure that APPNAME is valid. Must be a name or relative path.
#[unsafe(no_mangle)]
pub extern "C" fn appname_is_valid() -> bool {
    let appname = get_appname(false);
    // SAFETY: NameBuff is NUL-terminated.
    let name = unsafe { CStr::from_ptr(appname) }.to_bytes();
    let contains = |pat: &[u8]| name.windows(pat.len()).any(|w| w == pat);
    // SAFETY: as above.
    let absolute = unsafe { path_is_absolute(appname) };
    !(absolute
        // TODO(justinmk): on Windows, path_is_absolute says "/" is NOT absolute. Should it?
        || name == b"/"
        || name == b"\\"
        || name == b"."
        || name == b".."
        || contains(b"/..")
        || contains(b"../"))
}

/// Remove duplicate directories in the given XDG directory.
/// @param[in]  List of directories possibly with duplicates
/// @param[out]  List of directories without duplicates
///
/// Returns NULL when `ret` holds no directory at all, as C's empty
/// StringBuilder did.
unsafe fn xdg_remove_duplicate(ret: *mut c_char, sep: &CStr) -> *mut c_char {
    let mut data: Vec<*mut c_char> = Vec::new();
    let mut saveptr: *mut c_char = core::ptr::null_mut();

    // SAFETY: `ret` is an owned, NUL-terminated, writable string.
    let mut token = unsafe { strtok_r(ret, sep.as_ptr(), &mut saveptr) };
    while !token.is_null() {
        // Check if the directory is not already in the list
        let is_duplicate = data.iter().any(|&d| {
            // SAFETY: tokens of `ret`, NUL-terminated.
            unsafe { path_equal(d, token, PathCmpFlags::kPathCmpLiteral) }
        });
        // If it's not a duplicate, add it to the list
        if !is_duplicate {
            data.push(token);
        }
        // SAFETY: continues the tokenization of `ret`.
        token = unsafe { strtok_r(core::ptr::null_mut(), sep.as_ptr(), &mut saveptr) };
    }

    let mut result: Vec<u8> = Vec::new();
    for (i, &d) in data.iter().enumerate() {
        if i != 0 {
            result.extend_from_slice(sep.to_bytes());
        }
        // SAFETY: a token of `ret`.
        result.extend_from_slice(unsafe { CStr::from_ptr(d) }.to_bytes());
    }

    let out = if data.is_empty() {
        core::ptr::null_mut()
    } else {
        // SAFETY: copies `result` into a new NUL-terminated allocation.
        unsafe { xmemdupz(result.as_ptr().cast::<c_void>(), result.len()) }.cast::<c_char>()
    };
    // SAFETY: owned by this function.
    unsafe { xfree(ret.cast::<c_void>()) };
    out
}

/// Return XDG variable value
///
/// @param[in]  idx  XDG variable to use.
///
/// @return [allocated] variable value.
#[unsafe(no_mangle)]
pub extern "C" fn stdpaths_get_xdg_var(idx: XDGVarTypeT) -> *mut c_char {
    let i = usize::try_from(idx).expect("stdpaths_get_xdg_var: invalid XDGVarType");
    let env = XDG_ENV_VARS[i];
    let fallback = XDG_DEFAULTS[i];

    // SAFETY: a NUL-terminated name.
    let mut env_val = unsafe { os_getenv(env.as_ptr()) };

    // SAFETY: as above.
    if env_val.is_null() && unsafe { os_env_exists(env.as_ptr(), false) } {
        // SAFETY: a NUL-terminated literal.
        env_val = unsafe { xstrdup(c"".as_ptr()) };
    }
    // TO_SLASH(env_val): nothing to do on POSIX.

    let mut ret: *mut c_char = core::ptr::null_mut();
    if !env_val.is_null() {
        ret = env_val;
    } else if let Some(fallback) = fallback {
        // SAFETY: expand_env_save only reads its argument.
        ret = unsafe { expand_env_save(fallback.as_ptr().cast_mut()) };
    } else if idx == XDGVarType::kXDGRuntimeDir {
        // Special-case: stdpath('run') is defined at startup.
        // SAFETY: returns a static NUL-terminated buffer or NULL.
        let mut tmp = unsafe { vim_gettempdir() };
        if tmp.is_null() {
            tmp = c"/tmp/".as_ptr().cast_mut();
        }
        // SAFETY: NUL-terminated.
        let len = unsafe { CStr::from_ptr(tmp) }.count_bytes();
        // Trim trailing slash.
        let n = if len >= 2 { len - 1 } else { 0 };
        // SAFETY: `tmp` holds `len` >= `n` bytes.
        ret = unsafe { xmemdupz(tmp.cast::<c_void>(), n) }.cast::<c_char>();
    }

    if (idx == XDGVarType::kXDGDataDirs || idx == XDGVarType::kXDGConfigDirs) && !ret.is_null() {
        // SAFETY: `ret` is owned and NUL-terminated.
        ret = unsafe { xdg_remove_duplicate(ret, ENV_SEPSTR) };
    }

    ret
}

/// Return Nvim-specific XDG directory subpath.
///
/// Windows: Uses "…/$NVIM_APPNAME-data" for kXDGDataHome to avoid storing
/// configuration and data files in the same path. #4403
///
/// @param[in]  idx  XDG directory to use.
///
/// @return [allocated] "{xdg_directory}/$NVIM_APPNAME"
#[unsafe(no_mangle)]
pub extern "C" fn get_xdg_home(idx: XDGVarTypeT) -> *mut c_char {
    let mut dir = stdpaths_get_xdg_var(idx);
    let appname = get_appname(false);
    // SAFETY: NameBuff is NUL-terminated.
    let appname_len = unsafe { CStr::from_ptr(appname) }.count_bytes();
    assert!(appname_len < (IOSIZE as usize - c"-data".to_bytes_with_nul().len()));

    if !dir.is_null() {
        let io = (&raw mut IObuff).cast::<c_void>();
        // SAFETY: IObuff holds IOSIZE > appname_len bytes.
        unsafe { xmemcpyz(io, appname.cast::<c_void>(), appname_len) };
        // SAFETY: `dir` is owned; IObuff is NUL-terminated.
        dir = unsafe { concat_fnames_realloc(dir, io.cast::<c_char>(), true) };
    }
    dir
}

fn user_subpath(idx: XDGVarTypeT, fname: *const c_char) -> *mut c_char {
    // SAFETY: get_xdg_home never returns NULL for the *Home kinds (they all
    // have a fallback); `fname` is NUL-terminated (caller contract).
    unsafe { concat_fnames_realloc(get_xdg_home(idx), fname, true) }
}

/// Return subpath of $XDG_CACHE_HOME
///
/// @param[in]  fname  New component of the path.
///
/// @return [allocated] `$XDG_CACHE_HOME/$NVIM_APPNAME/{fname}`
///
/// # Safety
/// `fname` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stdpaths_user_cache_subpath(fname: *const c_char) -> *mut c_char {
    user_subpath(XDGVarType::kXDGCacheHome, fname)
}

/// Return subpath of $XDG_CONFIG_HOME
///
/// @param[in]  fname  New component of the path.
///
/// @return [allocated] `$XDG_CONFIG_HOME/$NVIM_APPNAME/{fname}`
///
/// # Safety
/// `fname` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stdpaths_user_conf_subpath(fname: *const c_char) -> *mut c_char {
    user_subpath(XDGVarType::kXDGConfigHome, fname)
}

/// Return subpath of $XDG_DATA_HOME
///
/// @param[in]  fname  New component of the path.
///
/// @return [allocated] `$XDG_DATA_HOME/$NVIM_APPNAME/{fname}`
///
/// # Safety
/// `fname` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stdpaths_user_data_subpath(fname: *const c_char) -> *mut c_char {
    user_subpath(XDGVarType::kXDGDataHome, fname)
}

/// Return subpath of $XDG_STATE_HOME
///
/// @param[in]  fname  New component of the path.
/// @param[in]  trailing_pathseps  Amount of trailing path separators to add.
/// @param[in]  escape_commas  If true, all commas will be escaped.
///
/// @return [allocated] `$XDG_STATE_HOME/$NVIM_APPNAME/{fname}`.
///
/// # Safety
/// `fname` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stdpaths_user_state_subpath(
    fname: *const c_char,
    trailing_pathseps: usize,
    escape_commas: bool,
) -> *mut c_char {
    let mut ret = user_subpath(XDGVarType::kXDGStateHome, fname);
    // SAFETY: an owned NUL-terminated string.
    let mut len = unsafe { CStr::from_ptr(ret) }.count_bytes();
    let numcommas = if escape_commas {
        // SAFETY: `ret` holds `len` bytes.
        unsafe { memcnt(ret.cast::<c_void>(), b',' as c_char, len) }
    } else {
        0
    };
    if numcommas != 0 || trailing_pathseps != 0 {
        let mut newlen = len + numcommas + trailing_pathseps;
        // SAFETY: owned; grows to newlen + 1 bytes.
        ret = unsafe { xrealloc(ret.cast::<c_void>(), newlen + 1) }.cast::<c_char>();
        // SAFETY: `ret` holds newlen + 1 bytes from here on.
        let buf = unsafe { core::slice::from_raw_parts_mut(ret.cast::<u8>(), newlen + 1) };
        buf[newlen] = 0;

        buf[len + numcommas..len + numcommas + trailing_pathseps].fill(b'/');
        newlen -= trailing_pathseps;

        // As in C, the loop tests the (constant) comma count, so it runs until
        // len reaches 0 rather than stopping after the last comma.
        while numcommas != 0 && len > 0 {
            newlen -= 1;
            len -= 1;
            buf[newlen] = buf[len];
            if buf[newlen] == b',' {
                newlen -= 1;
                buf[newlen] = b'\\';
            }
        }
    }
    ret
}
