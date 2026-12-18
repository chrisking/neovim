//! Rust port of `src/nvim/os/users.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/users.rs.h (cbindgen).
//!
//! The user-name cache (`ga_users`) is a C-layout `garray_T` in a static, as
//! in C; it is only touched from the main thread. Only the passwd-based
//! (HAVE_PWD_FUNCS) code is ported (plan Q13).

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_sys::{
    FAIL, OK, endpwent, expand_T, ga_clear_strings, ga_grow, ga_init, garray_T, getpwent, getpwnam,
    getpwuid, getuid, os_getenv_noalloc, setpwent, uv_uid_t, xfree, xstrdup, xstrlcpy,
};

struct Users(UnsafeCell<garray_T>);
// SAFETY: only used from the main thread (completion and `~user` expansion),
// like the C static.
unsafe impl Sync for Users {}

/// All user names (for ~user completion as done by shell).
static GA_USERS: Users = Users(UnsafeCell::new(garray_T {
    ga_len: 0,
    ga_maxlen: 0,
    ga_itemsize: 0,
    ga_growsize: 1,
    ga_data: core::ptr::null_mut(),
}));

/// `init_users`'s `lazy_init_done`.
struct Flag(UnsafeCell<bool>);
// SAFETY: main thread only, as above.
unsafe impl Sync for Flag {}
static LAZY_INIT_DONE: Flag = Flag(UnsafeCell::new(false));

fn ga_users() -> *mut garray_T {
    GA_USERS.0.get()
}

/// Add a user name to `users`. Does nothing if the name is NULL or empty.
///
/// # Safety
/// `users` is an initialized garray of `char *`; `user` is NULL or a
/// NUL-terminated string (owned by the array afterwards if `!need_copy`).
unsafe fn add_user(users: *mut garray_T, user: *mut c_char, need_copy: bool) {
    let user_copy = if !user.is_null() && need_copy {
        // SAFETY: `user` is a NUL-terminated string.
        unsafe { xstrdup(user) }
    } else {
        user
    };
    // SAFETY: `user_copy` is non-null and NUL-terminated when read.
    if user_copy.is_null() || unsafe { *user_copy } == 0 {
        if need_copy {
            // SAFETY: NULL or memory from xstrdup above.
            unsafe { xfree(user_copy.cast::<c_void>()) };
        }
        return;
    }
    // GA_APPEND(char *, users, user_copy)
    // SAFETY: `users` is a valid garray (caller contract).
    unsafe { ga_grow(users, 1) };
    // SAFETY: `users` is valid and nothing else refers to it during this call.
    let ga = unsafe { &mut *users };
    // SAFETY: ga_grow made room for one more `char *` at index ga_len.
    let slot = unsafe { ga.ga_data.cast::<*mut c_char>().add(ga.ga_len as usize) };
    // SAFETY: `slot` is in bounds of the grown allocation.
    unsafe { slot.write(user_copy) };
    ga.ga_len += 1;
}

/// The items of an initialized garray of `char *`.
///
/// # Safety
/// `ga` is a valid garray of `char *`, not modified while the slice lives.
unsafe fn names<'a>(ga: *const garray_T) -> &'a [*mut c_char] {
    // SAFETY: caller contract.
    let ga = unsafe { &*ga };
    let (data, len) = (ga.ga_data, ga.ga_len);
    if data.is_null() || len <= 0 {
        return &[];
    }
    // SAFETY: `data` holds `len` initialized `char *` items.
    unsafe { core::slice::from_raw_parts(data.cast::<*mut c_char>(), len as usize) }
}

/// Initialize `users` and fill it with the OS user names. OK, or FAIL if
/// `users` is NULL.
///
/// # Safety
/// `users` is NULL or points to writable storage for a garray_T.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_get_usernames(users: *mut garray_T) -> c_int {
    if users.is_null() {
        return FAIL as c_int;
    }
    // SAFETY: `users` is writable.
    unsafe { ga_init(users, core::mem::size_of::<*mut c_char>() as c_int, 20) };

    // SAFETY: the passwd enumeration has no preconditions; each entry is
    // valid until the next getpwent call, and add_user copies the name.
    unsafe { setpwent() };
    loop {
        // SAFETY: as above.
        let pw = unsafe { getpwent() };
        if pw.is_null() {
            break;
        }
        // SAFETY: `pw` is a valid passwd entry until the next getpwent.
        let name = unsafe { (*pw).pw_name };
        // SAFETY: `users` is initialized; `name` is NULL or NUL-terminated.
        unsafe { add_user(users, name, true) };
    }
    // SAFETY: closes the enumeration opened above.
    unsafe { endpwent() };

    // The $USER environment variable may be a valid remote user name (NIS,
    // LDAP) not already listed by getpwent(), as getpwent() only lists local
    // user names. If $USER is not already listed, check whether it is a valid
    // remote user name using getpwnam() and if it is, add it to the list.
    // SAFETY: the name is a NUL-terminated literal.
    let user_env = unsafe { os_getenv_noalloc(c"USER".as_ptr()) };
    // SAFETY: a non-null result is a NUL-terminated string.
    if !user_env.is_null() && unsafe { *user_env } != 0 {
        // SAFETY: `user_env` is NUL-terminated.
        let want = unsafe { CStr::from_ptr(user_env) };
        // SAFETY: `users` is an initialized garray of `char *`.
        let listed = unsafe { names(users) }
            .iter()
            // SAFETY: every item is a NUL-terminated name.
            .any(|&u| unsafe { CStr::from_ptr(u) } == want);
        if !listed {
            // SAFETY: `user_env` is NUL-terminated.
            let pw = unsafe { getpwnam(user_env) };
            if !pw.is_null() {
                // SAFETY: `pw` is a valid passwd entry.
                let name = unsafe { (*pw).pw_name };
                // SAFETY: `users` is initialized; `name` is NUL-terminated.
                unsafe { add_user(users, name, true) };
            }
        }
    }

    OK as c_int
}

/// Gets the username that owns the current Nvim process. OK if a name was
/// found.
///
/// # Safety
/// `s` is writable for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_get_username(s: *mut c_char, len: usize) -> c_int {
    // SAFETY: getuid has no preconditions.
    let uid = unsafe { getuid() };
    // SAFETY: caller contract.
    unsafe { os_get_uname(uid as uv_uid_t, s, len) }
}

/// Gets the username associated with `uid` into `s`, or `uid` as a number
/// on failure. OK if a username was found, else FAIL.
///
/// # Safety
/// `s` is writable for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_get_uname(uid: uv_uid_t, s: *mut c_char, len: usize) -> c_int {
    // SAFETY: getpwuid has no preconditions; the entry stays valid until the
    // next passwd call.
    let pw = unsafe { getpwuid(uid) };
    let name = if pw.is_null() {
        core::ptr::null_mut()
    } else {
        // SAFETY: a non-null `pw` is a valid passwd entry.
        unsafe { (*pw).pw_name }
    };
    // SAFETY: a non-null pw_name is NUL-terminated.
    if !name.is_null() && unsafe { *name } != 0 {
        // SAFETY: `s` is writable for `len` bytes (caller); `name` NUL-terminated.
        unsafe { xstrlcpy(s, name, len) };
        return OK as c_int;
    }
    // snprintf(s, len, "%d", (int)uid): truncated to len - 1 bytes plus NUL.
    let num = (uid as c_int).to_string();
    if len > 0 {
        let n = num.len().min(len - 1);
        // SAFETY: `s` is writable for `len` bytes (caller) and `n < len`.
        let out = unsafe { core::slice::from_raw_parts_mut(s.cast::<u8>(), n + 1) };
        out[..n].copy_from_slice(&num.as_bytes()[..n]);
        out[n] = 0;
    }
    FAIL as c_int // a number is not a name
}

/// Gets the home directory of user `name`, or NULL. The caller frees it.
///
/// # Safety
/// `name` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_get_userdir(name: *const c_char) -> *mut c_char {
    // SAFETY: a non-null `name` is NUL-terminated.
    if name.is_null() || unsafe { *name } == 0 {
        return core::ptr::null_mut();
    }
    // SAFETY: `name` is NUL-terminated.
    let pw = unsafe { getpwnam(name) };
    if pw.is_null() {
        return core::ptr::null_mut();
    }
    // save the string from the static passwd entry into malloced memory
    // SAFETY: `pw` is a valid passwd entry.
    let dir = unsafe { (*pw).pw_dir };
    // SAFETY: pw_dir is NUL-terminated.
    unsafe { xstrdup(dir) }
}

/// Frees the user-name cache (EXITFREE).
#[unsafe(no_mangle)]
pub extern "C" fn free_users() {
    // SAFETY: GA_USERS is a valid garray of xstrdup'd `char *` items.
    unsafe { ga_clear_strings(ga_users()) };
}

/// Find all user names for user completion. Done only once and then cached.
fn init_users() {
    let done = LAZY_INIT_DONE.0.get();
    // SAFETY: main thread only; no other reference to the flag exists.
    if unsafe { *done } {
        return;
    }
    // SAFETY: as above.
    unsafe { *done = true };
    // SAFETY: GA_USERS is valid storage for a garray_T.
    unsafe { os_get_usernames(ga_users()) };
}

/// Given to ExpandGeneric() to obtain user names.
///
/// # Safety
/// Called by the completion code (main thread). `xp` is unused.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_users(_xp: *mut expand_T, idx: c_int) -> *mut c_char {
    init_users();
    // SAFETY: GA_USERS is an initialized garray of `char *`.
    let list = unsafe { names(ga_users()) };
    usize::try_from(idx)
        .ok()
        .and_then(|i| list.get(i).copied())
        .unwrap_or(core::ptr::null_mut())
}

/// Check whether `name` matches a user name: 0 if not, 1 if it matches the
/// beginning of a user name, 2 if it matches a user name fully.
///
/// # Safety
/// `name` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn match_user(name: *mut c_char) -> c_int {
    // SAFETY: `name` is NUL-terminated.
    let name = unsafe { CStr::from_ptr(name) }.to_bytes();
    let mut result = 0;

    init_users();
    // SAFETY: GA_USERS is an initialized garray of `char *`.
    for &u in unsafe { names(ga_users()) } {
        // SAFETY: every item is a NUL-terminated name.
        let u = unsafe { CStr::from_ptr(u) }.to_bytes();
        if u == name {
            return 2; // full match
        }
        // strncmp(u, name, strlen(name)) == 0
        if u.starts_with(name) {
            result = 1; // partial match
        }
    }
    result
}
