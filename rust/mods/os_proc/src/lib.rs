//! Rust port of `src/nvim/os/proc.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/proc.rs.h (cbindgen).
//!
//! Only the Linux code is here (plan Q13): `os_proc_children` reads
//! `/proc/<pid>/task/<pid>/children`. The Windows (Toolhelp32) and
//! Apple/BSD (sysctl) code, and the Windows-only `os_proc_info`, stay in
//! src/nvim/os/proc.c behind their `#ifdef`s.

use core::ffi::c_int;
use nvim_sys::{SIGINT, SIGKILL, SIGTERM, uv_errno_t, uv_kill, xmalloc};

/// Kills process group where `pid` is the process group leader.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn os_proc_tree_kill(pid: c_int, sig: c_int) -> bool {
    assert!(sig == SIGINT as c_int || sig == SIGTERM as c_int || sig == SIGKILL as c_int);
    if pid == 0 {
        // Never kill self (pid=0).
        return false;
    }
    nvim_sys::ilog!(
        "os_proc_tree_kill",
        "sending {} to PID {}",
        if sig == SIGINT as c_int {
            "SIGINT"
        } else if sig == SIGTERM as c_int {
            "SIGTERM"
        } else {
            "SIGKILL"
        },
        pid.wrapping_neg()
    );
    // SAFETY: uv_kill only sends a signal.
    unsafe { uv_kill(pid.wrapping_neg(), sig) == 0 }
}

/// The integers `fscanf(fp, "%d", ...)` reads in a loop: stops at the end or
/// at the first thing that is not a (signed) decimal number.
fn scan_ints(data: &[u8]) -> Vec<c_int> {
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        while i < data.len() && data[i].is_ascii_whitespace() {
            i += 1;
        }
        let neg = match data.get(i) {
            Some(b'-') => {
                i += 1;
                true
            }
            Some(b'+') => {
                i += 1;
                false
            }
            _ => false,
        };
        let start = i;
        let mut v: i64 = 0;
        while i < data.len() && data[i].is_ascii_digit() {
            // strtol saturates at LONG_MAX; %d then stores the low bits.
            v = v
                .saturating_mul(10)
                .saturating_add(i64::from(data[i] - b'0'));
            i += 1;
        }
        if i == start {
            return out;
        }
        out.push((if neg { v.wrapping_neg() } else { v }) as c_int);
    }
}

/// Gets the process ids of the immediate children of process `ppid`.
///
/// @param ppid Process to inspect.
/// @param[out,allocated] proc_list Child process ids.
/// @param[out] proc_count Number of child processes.
/// @return 0 on success, 1 if process not found, 2 on other error.
///
/// # Safety
/// `proc_list` and `proc_count` are valid for writes.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_proc_children(
    ppid: c_int,
    proc_list: *mut *mut c_int,
    proc_count: *mut usize,
) -> c_int {
    if ppid < 0 {
        return 2;
    }

    // SAFETY: caller contract.
    unsafe { proc_list.write(core::ptr::null_mut()) };
    // SAFETY: as above.
    unsafe { proc_count.write(0) };

    // Collect processes whose parent matches `ppid`.
    // Rationale: children are defined in thread with same ID of process.
    let path = format!("/proc/{ppid}/task/{ppid}/children");
    let Ok(data) = std::fs::read(path) else {
        return 2; // Process not found, or /proc/…/children not supported.
    };
    let pids = scan_ints(&data);

    let mut temp: *mut c_int = core::ptr::null_mut();
    if !pids.is_empty() {
        // SAFETY: xmalloc returns room for the ids or exits.
        temp = unsafe { xmalloc(core::mem::size_of_val(pids.as_slice())) }.cast::<c_int>();
        // SAFETY: `temp` holds pids.len() ints.
        unsafe { core::ptr::copy_nonoverlapping(pids.as_ptr(), temp, pids.len()) };
    }
    // SAFETY: caller contract.
    unsafe { proc_count.write(pids.len()) };
    // SAFETY: as above.
    unsafe { proc_list.write(temp) };
    0
}

/// Return true if process `pid` is running.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn os_proc_running(pid: c_int) -> bool {
    // SAFETY: signal 0 only checks that `pid` exists.
    let err = unsafe { uv_kill(pid, 0) };
    // If there is no error the process must be running.
    if err == 0 {
        return true;
    }
    // If the error is ESRCH then the process is not running.
    if err == uv_errno_t::UV_ESRCH {
        return false;
    }
    // If the process is running and owned by another user we get EPERM.  With
    // other errors the process might be running, assuming it is then.
    true
}

#[cfg(test)]
mod tests {
    use super::scan_ints;

    #[test]
    fn scans_like_fscanf_d() {
        assert_eq!(scan_ints(b""), Vec::<i32>::new());
        assert_eq!(scan_ints(b"12 34 "), vec![12, 34]);
        assert_eq!(scan_ints(b"\n 7\t-8 +9"), vec![7, -8, 9]);
        assert_eq!(scan_ints(b"5 x 6"), vec![5]);
        assert_eq!(scan_ints(b"5- 6"), vec![5]);
    }
}
