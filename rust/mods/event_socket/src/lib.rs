//! Rust port of `src/nvim/event/socket.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/socket.rs.h (cbindgen).
//!
//! Listening sockets (`SocketWatcher`, TCP or named pipe) and client
//! connections. `SocketWatcher` and the stream structs stay C (their libuv
//! handles must not move). The libuv requests that C keeps on the stack
//! while the event loop runs (`uv_connect_t`, the connect status and the
//! closed flag) stay in this function's frame the same way; the callbacks
//! reach them only through the raw pointers stored in the requests.

use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_mod_event_stream::{stream_init, stream_may_close};
use nvim_sys::event::{create_event, loop_process_events_until};
use nvim_sys::{
    AF_INET, AF_UNSPEC, AI_NUMERICSERV, Loop, RStream, SocketWatcher, Stream, addrinfo, gettext,
    main_loop, os_path_exists, os_remove, path_tail, sockaddr, sockaddr_in, sockaddr_in6,
    sockaddr_storage, socket_cb, socket_close_cb, try_getdigits, uv_accept, uv_close, uv_connect_t,
    uv_errno_t, uv_freeaddrinfo, uv_getaddrinfo, uv_getaddrinfo_t, uv_handle_t, uv_handle_type,
    uv_listen, uv_loop_t, uv_pipe_bind2, uv_pipe_connect, uv_pipe_init, uv_pipe_t, uv_stream_t,
    uv_strerror, uv_tcp_bind, uv_tcp_connect, uv_tcp_getsockname, uv_tcp_init, uv_tcp_nodelay,
    uv_tcp_t, xfree, xstrdup, xstrlcpy,
};

const SOCK_STREAM: c_int = nvim_sys::__socket_type::SOCK_STREAM as c_int;
const UV_PIPE_NO_TRUNCATE: core::ffi::c_uint =
    nvim_sys::nvim_uv_pipe_flags::NVIM_UV_PIPE_NO_TRUNCATE as core::ffi::c_uint;

/// LOOP_PROCESS_EVENTS_UNTIL(&main_loop, NULL, timeout, cond)
fn wait_main_loop(timeout: i64, cond: impl FnMut() -> bool) {
    // SAFETY: main_loop is initialized before any caller runs; no Rust
    // references into C state are held across the call.
    unsafe { loop_process_events_until(&raw mut main_loop, core::ptr::null_mut(), timeout, cond) };
}

/// Lossy text of a C string, for log messages.
fn lossy(p: *const c_char) -> std::string::String {
    if p.is_null() {
        return "(null)".into();
    }
    // SAFETY: callers pass NUL-terminated strings.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// `_(s)`
fn tr(s: &'static CStr) -> *const c_char {
    // SAFETY: gettext returns `s` or a static translation.
    unsafe { gettext(s.as_ptr()) }
}

/// Checks if an address string looks like a TCP endpoint, and returns the end of the host part.
///
/// @param address Address string
/// @return pointer to the end of the host part of the address, or NULL if it is not a TCP address
///
/// # Safety
/// `address` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn socket_address_tcp_host_end(address: *const c_char) -> *mut c_char {
    if address.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: caller contract.
    let s = unsafe { CStr::from_ptr(address) }.to_bytes();

    // Windows drive letter path: "X:/..." is a local path, not TCP.
    if s.len() >= 3 && s[0].is_ascii_alphabetic() && s[1] == b':' && s[2] == b'/' {
        return core::ptr::null_mut();
    }

    match s.iter().rposition(|&c| c == b':') {
        Some(i) if i != 0 => address.wrapping_add(i).cast_mut(),
        _ => core::ptr::null_mut(),
    }
}

/// Set up `watcher` for `endpoint` (a pipe path or "host:port"); TCP hosts
/// are resolved here. Returns 0 or a libuv error.
///
/// # Safety
/// `loop_` and `watcher` are valid; `endpoint` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn socket_watcher_init(
    loop_: *mut Loop,
    watcher: *mut SocketWatcher,
    endpoint: *const c_char,
) -> c_int {
    // SAFETY: caller contract.
    let w = unsafe { &mut *watcher };
    // SAFETY: `addr` holds its full size; `endpoint` is NUL-terminated.
    unsafe { xstrlcpy(w.addr.as_mut_ptr(), endpoint, w.addr.len()) };
    let addr = w.addr.as_mut_ptr();
    // SAFETY: NUL-terminated (xstrlcpy).
    let host_end = unsafe { socket_address_tcp_host_end(addr) };
    // SAFETY: caller contract.
    let uv = unsafe { &raw mut (*loop_).uv };

    if !host_end.is_null() {
        // Split user specified address into two strings, addr (hostname) and port.
        // The port part in watcher->addr will be updated later.
        // SAFETY: points into `addr`.
        unsafe { host_end.write(0) };
        let mut port = host_end.wrapping_add(1);
        let mut iport: i64 = 0; // intmax_t

        let mut cursor = port;
        // SAFETY: a NUL-terminated string; only the local cursor moves.
        let ok = unsafe { try_getdigits(&mut cursor, &mut iport) };
        if !ok || iport < 0 || iport > i64::from(u16::MAX) {
            nvim_sys::elog!("socket_watcher_init", "Invalid port: {}", lossy(port));
            return uv_errno_t::UV_EINVAL;
        }

        // SAFETY: NUL-terminated.
        if unsafe { *port } == 0 {
            // When no port is given, (uv_)getaddrinfo expects NULL otherwise the
            // implementation may attempt to lookup the service by name (and fail)
            port = core::ptr::null_mut();
        }

        // SAFETY: all-zero is valid for a synchronous request and the hints.
        let mut request: uv_getaddrinfo_t = unsafe { core::mem::zeroed() };
        // SAFETY: as above.
        let mut hints: addrinfo = unsafe { core::mem::zeroed() };
        hints.ai_family = AF_UNSPEC as c_int;
        hints.ai_socktype = SOCK_STREAM;

        // SAFETY: a synchronous lookup (no callback).
        let retval = unsafe { uv_getaddrinfo(uv, &mut request, None, addr, port, &hints) };
        if retval != 0 {
            nvim_sys::elog!(
                "socket_watcher_init",
                "Host lookup failed: {}",
                lossy(endpoint)
            );
            return retval;
        }
        // SAFETY: the tcp member of the watcher's union.
        let tcp = unsafe { &mut w.uv.tcp };
        tcp.addrinfo = request.addrinfo;

        // SAFETY: a handle inside the watcher, which stays put.
        unsafe { uv_tcp_init(uv, &mut tcp.handle) };
        // SAFETY: initialized above.
        unsafe { uv_tcp_nodelay(&mut tcp.handle, 1) };
        w.stream = (&raw mut tcp.handle).cast::<uv_stream_t>();
    } else {
        // SAFETY: the pipe member of the watcher's union.
        let pipe = unsafe { &mut w.uv.pipe };
        // SAFETY: a handle inside the watcher, which stays put.
        unsafe { uv_pipe_init(uv, &mut pipe.handle, 0) };
        w.stream = (&raw mut pipe.handle).cast::<uv_stream_t>();
    }

    // SAFETY: the handle just initialized.
    unsafe { (*w.stream).data = watcher.cast::<c_void>() };
    w.cb = None;
    w.close_cb = None;
    w.events = core::ptr::null_mut();
    w.data = core::ptr::null_mut();

    0
}

/// Callback after closing a Stream initialized by socket_connect().
unsafe extern "C" fn connect_close_cb(_stream: *mut Stream, data: *mut c_void) {
    // SAFETY: `data` is the caller's `closed` flag.
    unsafe { data.cast::<bool>().write(true) };
}

/// Checks if a socket is alive by attempting to connect to it.
/// @param loop Event loop
/// @param is_tcp Whether `addr` is a TCP "host:port", else a pipe.
/// @param addr Socket address to probe
/// @param[out] error Reason, if not alive.
/// @return true if socket is alive (connection succeeded), false otherwise
///
/// # Safety
/// `loop_` is valid; `addr` is NUL-terminated; `error` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn socket_alive(
    loop_: *mut Loop,
    is_tcp: bool,
    addr: *const c_char,
    error: *mut *const c_char,
) -> bool {
    // SAFETY: all-zero is C's `RStream stream = { 0 }`.
    let mut stream: RStream = unsafe { core::mem::zeroed() };
    let sp = &raw mut stream;

    // Try to connect with a 500ms timeout (fast failure for dead sockets)
    // SAFETY: caller contract; `stream` outlives the connection.
    let connected = unsafe { socket_connect(loop_, sp, is_tcp, addr, 500, error) };
    if !connected {
        return false;
    }

    // Connection succeeded - socket is alive. Close the probe connection properly.
    let mut closed = false;
    let cp = &raw mut closed;
    // SAFETY: the local stream.
    let s = unsafe { &mut (*sp).s };
    s.internal_close_cb = Some(connect_close_cb);
    s.internal_data = cp.cast::<c_void>();
    // SAFETY: an open stream.
    unsafe { stream_may_close(sp.cast::<Stream>()) };
    // Wait on the main loop; the main loop; `closed` is set from a callback, so read it
    wait_main_loop(-1, || {
        // SAFETY: a local of this frame, written by a libuv callback.
        unsafe { cp.read_volatile() }
    });

    true
}

unsafe extern "C" fn early_server_close_cb(handle: *mut uv_handle_t) {
    // SAFETY: the handle's data is the caller's `closed` flag.
    let closed = unsafe { (*handle).data }.cast::<bool>();
    // SAFETY: as above.
    unsafe { closed.write(true) };
}

/// Bind and listen. Returns 0 or a libuv error (UV_ENOENT when the
/// socket's directory does not exist).
///
/// # Safety
/// `watcher` was set up by socket_watcher_init.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn socket_watcher_start(
    watcher: *mut SocketWatcher,
    backlog: c_int,
    cb: socket_cb,
) -> c_int {
    // SAFETY: caller contract. Not held across the event loop below.
    let w = unsafe { &mut *watcher };
    w.cb = cb;
    let mut result: c_int = uv_errno_t::UV_EINVAL;

    // SAFETY: the watcher's live handle.
    if unsafe { (*w.stream).type_ } == uv_handle_type::UV_TCP {
        // SAFETY: the tcp member of the union.
        let tcp = unsafe { &mut w.uv.tcp };
        let mut ai = tcp.addrinfo;

        while !ai.is_null() {
            // SAFETY: a node of the getaddrinfo list.
            let a = unsafe { &*ai };
            // SAFETY: the watcher's TCP handle; a resolved address.
            result = unsafe { uv_tcp_bind(&mut tcp.handle, a.ai_addr, 0) };
            if result != 0 {
                ai = a.ai_next;
                continue;
            }
            // SAFETY: the bound handle.
            result = unsafe { uv_listen(w.stream, backlog, Some(connection_cb)) };
            if result == 0 {
                // SAFETY: all-zero is a valid sockaddr_storage.
                let mut sas: sockaddr_storage = unsafe { core::mem::zeroed() };
                let mut namelen = core::mem::size_of::<sockaddr_storage>() as c_int;

                // When the endpoint in socket_watcher_init() didn't specify a port
                // number, a free random port number will be assigned. sin_port will
                // contain 0 in this case, unless uv_tcp_getsockname() is used first.
                // SAFETY: a listening handle; `sas` holds `namelen` bytes.
                unsafe {
                    uv_tcp_getsockname(&tcp.handle, (&raw mut sas).cast::<sockaddr>(), &mut namelen)
                };
                let port: u16 = if sas.ss_family == AF_INET as u16 {
                    // SAFETY: an AF_INET address.
                    unsafe { (*(&raw const sas).cast::<sockaddr_in>()).sin_port }
                } else {
                    // SAFETY: an AF_INET6 address.
                    unsafe { (*(&raw const sas).cast::<sockaddr_in6>()).sin6_port }
                };
                // v:servername uses the string from watcher->addr
                let len = w.addr.iter().position(|&c| c == 0).unwrap_or(w.addr.len());
                let suffix = format!(":{}", u16::from_be(port));
                // snprintf(watcher->addr + len, sizeof - len, ...): truncate, NUL-terminate.
                let room = w.addr.len() - len;
                if room > 0 {
                    let n = suffix.len().min(room - 1);
                    for (i, &b) in suffix.as_bytes()[..n].iter().enumerate() {
                        w.addr[len + i] = b as c_char;
                    }
                    w.addr[len + n] = 0;
                }
                break;
            }
            ai = a.ai_next;
        }
        // SAFETY: the list from socket_watcher_init, freed once.
        unsafe { uv_freeaddrinfo(tcp.addrinfo) };
    } else {
        let addr = w.addr.as_ptr();
        // SAFETY: the watcher's pipe; `addr` is NUL-terminated.
        let alen = unsafe { CStr::from_ptr(addr) }.count_bytes();
        // SAFETY: the pipe member of the union.
        let pipe = unsafe { &raw mut w.uv.pipe.handle };
        // SAFETY: as above.
        result = unsafe { uv_pipe_bind2(pipe, addr, alen, UV_PIPE_NO_TRUNCATE) };

        // If bind failed with EACCES/EADDRINUSE, check if socket is stale
        if result == uv_errno_t::UV_EACCES || result == uv_errno_t::UV_EADDRINUSE {
            // SAFETY: the watcher's handle; its loop's data is the Loop.
            let uvl = unsafe { (*w.stream).loop_ };
            // SAFETY: as above.
            let loop_ = unsafe { (*uvl).data }.cast::<Loop>();

            let mut error: *const c_char = core::ptr::null();
            // SAFETY: a live loop; `addr` is NUL-terminated.
            if !unsafe { socket_alive(loop_, false, addr, &mut error) } {
                // Socket exists but is dead - remove it
                nvim_sys::ilog!(
                    "socket_watcher_start",
                    "Removing stale socket: {}",
                    lossy(addr)
                );
                // SAFETY: as above.
                let rm_result = unsafe { os_remove(addr) };

                if rm_result != 0 {
                    // SAFETY: a libuv error code.
                    let msg = unsafe { uv_strerror(rm_result) };
                    nvim_sys::wlog!(
                        "socket_watcher_start",
                        "Failed to remove stale socket {}: {}",
                        lossy(addr),
                        lossy(msg)
                    );
                } else {
                    // Close and reinit the pipe handle before retrying bind
                    // SAFETY: the pipe handle.
                    let uv_loop: *mut uv_loop_t = unsafe { (*pipe).loop_ };
                    let mut closed = false;
                    let cp = &raw mut closed;
                    // SAFETY: the pipe handle.
                    unsafe { (*pipe).data = cp.cast::<c_void>() };
                    // SAFETY: an open handle; the callback sets `closed`.
                    unsafe { uv_close(pipe.cast::<uv_handle_t>(), Some(early_server_close_cb)) };
                    // Wait on the main loop; the main loop; `closed` is read through its pointer.
                    wait_main_loop(-1, || {
                        // SAFETY: a local of this frame, written by a libuv callback.
                        unsafe { cp.read_volatile() }
                    });

                    // SAFETY: the closed handle, reinitialized in place.
                    unsafe { uv_pipe_init(uv_loop, pipe, 0) };
                    // SAFETY: caller contract; re-borrowed after the loop ran.
                    let w = unsafe { &mut *watcher };
                    w.stream = pipe.cast::<uv_stream_t>();
                    // SAFETY: the new handle.
                    unsafe { (*w.stream).data = watcher.cast::<c_void>() };

                    // Retry bind with fresh handle
                    // SAFETY: as for the first bind.
                    result = unsafe { uv_pipe_bind2(pipe, addr, alen, UV_PIPE_NO_TRUNCATE) };
                }
            } else {
                // Socket is alive - this is a real error
                nvim_sys::elog!(
                    "socket_watcher_start",
                    "Socket already in use by another Nvim instance: {}",
                    lossy(addr)
                );
            }
        }

        if result == 0 {
            // SAFETY: the bound pipe.
            let stream = unsafe { (*watcher).stream };
            // SAFETY: as above.
            result = unsafe { uv_listen(stream, backlog, Some(connection_cb)) };
        }
    }

    assert!(result <= 0); // libuv should return negative error code or zero.
    if result < 0 {
        if result == uv_errno_t::UV_EACCES {
            // Libuv converts ENOENT to EACCES for Windows compatibility, but if
            // the parent directory does not exist, ENOENT would be more accurate.
            // SAFETY: caller contract.
            let addr = unsafe { (*watcher).addr.as_mut_ptr() };
            // SAFETY: NUL-terminated; path_tail points into it.
            let tail = unsafe { path_tail(addr) };
            // SAFETY: points into `addr`.
            unsafe { tail.write(0) };
            // SAFETY: NUL-terminated.
            if !unsafe { os_path_exists(addr) } {
                result = uv_errno_t::UV_ENOENT;
            }
        }
        return result;
    }

    0
}

/// Accept a pending connection on `watcher` into `stream`.
///
/// # Safety
/// `watcher` is listening; `stream` is storage for a new RStream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn socket_watcher_accept(
    watcher: *mut SocketWatcher,
    stream: *mut RStream,
) -> c_int {
    // SAFETY: caller contract.
    let w = unsafe { &mut *watcher };
    // SAFETY: caller contract.
    let s = unsafe { &mut (*stream).s };
    let client: *mut uv_stream_t;

    // SAFETY: the watcher's live handle.
    if unsafe { (*w.stream).type_ } == uv_handle_type::UV_TCP {
        // The tcp member of the stream's handle union.
        let tcp: *mut uv_tcp_t = &raw mut s.uv.tcp;
        client = tcp.cast::<uv_stream_t>();
        // SAFETY: the watcher's TCP handle.
        let lp = unsafe { w.uv.tcp.handle.loop_ };
        // SAFETY: storage inside the caller's stream.
        unsafe { uv_tcp_init(lp, tcp) };
        // SAFETY: initialized above.
        unsafe { uv_tcp_nodelay(tcp, 1) };
    } else {
        // The pipe member of the stream's handle union.
        let pipe: *mut uv_pipe_t = &raw mut s.uv.pipe;
        client = pipe.cast::<uv_stream_t>();
        // SAFETY: the watcher's pipe handle.
        let lp = unsafe { w.uv.pipe.handle.loop_ };
        // SAFETY: storage inside the caller's stream.
        unsafe { uv_pipe_init(lp, pipe, 0) };
    }

    // SAFETY: a listening server and a fresh client handle.
    let result = unsafe { uv_accept(w.stream, client) };

    if result != 0 {
        // SAFETY: the client handle initialized above.
        unsafe { uv_close(client.cast::<uv_handle_t>(), None) };
        return result;
    }

    // SAFETY: the stream's own handle.
    unsafe { stream_init(core::ptr::null_mut(), stream.cast::<Stream>(), -1, client) };
    0
}

/// Close the listening handle; `cb` runs when it is closed.
///
/// # Safety
/// `watcher` is a started (or initialized) SocketWatcher.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn socket_watcher_close(watcher: *mut SocketWatcher, cb: socket_close_cb) {
    // SAFETY: caller contract.
    let w = unsafe { &mut *watcher };
    w.close_cb = cb;
    // SAFETY: the watcher's open handle.
    unsafe { uv_close(w.stream.cast::<uv_handle_t>(), Some(close_cb)) };
}

unsafe extern "C" fn connection_event(argv: *mut *mut c_void) {
    // SAFETY: argv holds the watcher and the status (connection_cb).
    let argv = unsafe { &*argv.cast::<[*mut c_void; 2]>() };
    let watcher = argv[0].cast::<SocketWatcher>();
    let status = argv[1] as usize as c_int;
    // SAFETY: a live watcher.
    let w = unsafe { &*watcher };
    let (cb, data) = (w.cb, w.data);
    // SAFETY: the watcher's callback, set by socket_watcher_start.
    unsafe { cb.expect("socket watcher without callback")(watcher, status, data) };
}

unsafe extern "C" fn connection_cb(handle: *mut uv_stream_t, status: c_int) {
    // SAFETY: the server handle's data is its watcher.
    let watcher = unsafe { (*handle).data }.cast::<SocketWatcher>();
    // SAFETY: a live watcher.
    let events = unsafe { (*watcher).events };
    let st = status as isize as usize as *mut c_void; // (void *)(uintptr_t)status
    // SAFETY: the watcher's queue (or NULL: run now).
    unsafe { create_event(events, connection_event, &[watcher.cast::<c_void>(), st]) };
}

unsafe extern "C" fn close_cb(handle: *mut uv_handle_t) {
    // SAFETY: the server handle's data is its watcher.
    let watcher = unsafe { (*handle).data }.cast::<SocketWatcher>();
    // SAFETY: a live watcher.
    let w = unsafe { &*watcher };
    let (cb, data) = (w.close_cb, w.data);
    if let Some(cb) = cb {
        // SAFETY: the watcher's close callback.
        unsafe { cb(watcher, data) };
    }
}

unsafe extern "C" fn connect_cb(req: *mut uv_connect_t, status: c_int) {
    // SAFETY: the request's data is the caller's status slot.
    let r = unsafe { &*req };
    let ret_status = r.data.cast::<c_int>();
    // SAFETY: socket_connect's `status`, alive while it waits.
    unsafe { ret_status.write(status) };
    let handle = r.handle.cast::<uv_handle_t>();
    if status != 0 {
        // SAFETY: the connecting handle's data is its Stream (stream_init).
        let stream = unsafe { (*handle).data }.cast::<Stream>();
        // SAFETY: as above.
        unsafe { stream_may_close(stream) };
    }
}

/// Connect `stream` to `address` (a pipe path or "host:port"), waiting up
/// to `timeout` ms. On failure `*error` is set to a translated message.
///
/// # Safety
/// `loop_` is valid; `stream` is storage for a new RStream; `address` is
/// NUL-terminated; `error` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn socket_connect(
    loop_: *mut Loop,
    stream: *mut RStream,
    is_tcp: bool,
    address: *const c_char,
    timeout: c_int,
    error: *mut *const c_char,
) -> bool {
    let mut success = false;
    let mut closed = false;
    let mut status: c_int = 0;
    // SAFETY: all-zero is valid storage for a request libuv fills in.
    let mut req: uv_connect_t = unsafe { core::mem::zeroed() };
    let closed_p = &raw mut closed;
    let status_p = &raw mut status;
    req.data = status_p.cast::<c_void>();
    let req_p = &raw mut req;

    // SAFETY: caller contract.
    let s = unsafe { &raw mut (*stream).s };
    // SAFETY: the tcp member of the stream's handle union.
    let tcp: *mut uv_tcp_t = unsafe { &raw mut (*s).uv.tcp };
    // SAFETY: all-zero is valid for a synchronous request.
    let mut addr_req: uv_getaddrinfo_t = unsafe { core::mem::zeroed() };
    addr_req.addrinfo = core::ptr::null_mut();
    let mut ai: *const addrinfo = core::ptr::null();
    let mut addr: *mut c_char = core::ptr::null_mut();
    // SAFETY: caller contract.
    let uv = unsafe { &raw mut (*loop_).uv };

    'cleanup: {
        if is_tcp {
            // SAFETY: NUL-terminated.
            addr = unsafe { xstrdup(address) };
            // SAFETY: as above.
            let a = unsafe { CStr::from_ptr(addr) }.to_bytes();
            let Some(i) = a.iter().rposition(|&c| c == b':') else {
                // SAFETY: caller contract.
                unsafe { error.write(tr(c"tcp address must be host:port")) };
                break 'cleanup;
            };
            let host_end = addr.wrapping_add(i);
            // SAFETY: inside `addr`.
            unsafe { host_end.write(0) };

            // SAFETY: all-zero hints, then the C initializer's fields.
            let mut hints: addrinfo = unsafe { core::mem::zeroed() };
            hints.ai_family = AF_UNSPEC as c_int;
            hints.ai_socktype = SOCK_STREAM;
            hints.ai_flags = AI_NUMERICSERV as c_int;
            // SAFETY: a synchronous lookup (no callback).
            let retval = unsafe {
                uv_getaddrinfo(
                    uv,
                    &mut addr_req,
                    None,
                    addr,
                    host_end.wrapping_add(1),
                    &hints,
                )
            };
            if retval != 0 {
                // SAFETY: caller contract.
                unsafe { error.write(tr(c"failed to lookup host or port")) };
                break 'cleanup;
            }
            ai = addr_req.addrinfo;
        }

        loop {
            let uv_stream: *mut uv_stream_t = if is_tcp {
                // tcp_retry:
                // SAFETY: storage inside the caller's stream.
                unsafe { uv_tcp_init(uv, tcp) };
                // SAFETY: initialized above.
                unsafe { uv_tcp_nodelay(tcp, 1) };
                // SAFETY: a node of the lookup result.
                let sa = unsafe { (*ai).ai_addr };
                // SAFETY: `req` lives in this frame until connect_cb or close.
                unsafe { uv_tcp_connect(req_p, tcp, sa, Some(connect_cb)) };
                tcp.cast::<uv_stream_t>()
            } else {
                // SAFETY: the pipe member of the stream's handle union.
                let pipe: *mut uv_pipe_t = unsafe { &raw mut (*s).uv.pipe };
                // SAFETY: storage inside the caller's stream.
                unsafe { uv_pipe_init(uv, pipe, 0) };
                // SAFETY: as above.
                unsafe { uv_pipe_connect(req_p, pipe, address, Some(connect_cb)) };
                pipe.cast::<uv_stream_t>()
            };
            // SAFETY: the stream's own handle.
            unsafe { stream_init(core::ptr::null_mut(), s, -1, uv_stream) };
            // SAFETY: as above.
            unsafe { (*s).internal_close_cb = Some(connect_close_cb) };
            // SAFETY: as above.
            unsafe { (*s).internal_data = closed_p.cast::<c_void>() };
            // SAFETY: a local.
            unsafe { closed_p.write(false) };
            // SAFETY: a local.
            unsafe { status_p.write(1) };
            // Wait on the main loop; the main loop; `status` is set from connect_cb.
            wait_main_loop(i64::from(timeout), || {
                // SAFETY: a local of this frame, written by a libuv callback.
                (unsafe { status_p.read_volatile() }) != 1
            });
            // SAFETY: a local.
            if unsafe { status_p.read_volatile() } == 0 {
                success = true;
                break;
            }
            // SAFETY: the stream initialized above.
            unsafe { stream_may_close(s) };
            // Wait for the close callback to arrive before retrying or returning, otherwise
            // it may lead to a hang or stack-use-after-return.
            // Wait on the main loop; the main loop; `closed` is set from connect_close_cb.
            wait_main_loop(-1, || {
                // SAFETY: a local of this frame, written by a libuv callback.
                unsafe { closed_p.read_volatile() }
            });

            let next = if is_tcp {
                // SAFETY: a node of the lookup result.
                unsafe { (*ai).ai_next }
            } else {
                core::ptr::null_mut()
            };
            if is_tcp && !next.is_null() {
                ai = next;
                // goto tcp_retry
            } else {
                // SAFETY: caller contract.
                unsafe { error.write(tr(c"connection refused")) };
                break;
            }
        }
    }

    // cleanup:
    // SAFETY: the stream's own fields.
    unsafe { (*s).internal_close_cb = None };
    // SAFETY: as above.
    unsafe { (*s).internal_data = core::ptr::null_mut() };
    // SAFETY: xstrdup'd above (or NULL).
    unsafe { xfree(addr.cast::<c_void>()) };
    // SAFETY: the lookup result (or NULL).
    unsafe { uv_freeaddrinfo(addr_req.addrinfo) };
    success
}

// `s` is the first member, so an RStream pointer is also its Stream pointer.
const _: () = assert!(core::mem::offset_of!(RStream, s) == 0);
