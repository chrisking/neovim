//! Rust port of `src/nvim/msgpack_rpc/channel.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/msgpack_rpc/channel.rs.h (cbindgen).
//!
//! msgpack-rpc on a channel: requests, notifications and responses on the
//! wire, the call stack of a blocking `rpc_send_call`, dispatch of incoming
//! requests to API handlers (deferred, fast or resize-queued), broadcasts,
//! closing on peer errors, and the client info of `nvim_set_client_info`.
//!
//! `Channel`, `RpcState` and `Unpacker` stay C structs (channel.c and the
//! unpacker own them); this code reaches them through the bindgen layouts.
//! Everything here runs on the main thread, like the C code.
//!
//! Only the Linux code is here (plan Q13, `cfg(target_os = "linux")`); channel.c
//! stays whole behind `#ifndef __linux__` for its MSWIN console handling.
#![cfg(target_os = "linux")]

use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_mod_event_rstream::rstream_start;
use nvim_mod_msgpack_rpc_packer::{mpack_integer, mpack_object, mpack_object_array, mpack_str};
use nvim_sys::ChannelStreamType::{
    kChannelStreamInternal, kChannelStreamProc, kChannelStreamSocket, kChannelStreamStdio,
};
use nvim_sys::ClientType::{
    kClientTypeEmbedder, kClientTypeHost, kClientTypeMsgpackRpc, kClientTypePlugin,
    kClientTypeRemote, kClientTypeUi, kClientTypeUnknown,
};
use nvim_sys::ErrorType::{kErrorTypeException, kErrorTypeNone, kErrorTypeValidation};
use nvim_sys::MessageType::{
    kMessageTypeNotification, kMessageTypeRedrawEvent, kMessageTypeRequest, kMessageTypeResponse,
};
use nvim_sys::ObjectType::{
    kObjectTypeArray, kObjectTypeInteger, kObjectTypeNil, kObjectTypeString,
};
use nvim_sys::String as NvimString;
use nvim_sys::event::{ArgvHandler, create_event, loop_process_events_until};
use nvim_sys::{
    ARENA_BLOCK_SIZE, ApiDispatchWrapper, Arena, ArenaMem, Array, Channel, ChannelCallFrame,
    ChannelPart, Dict, Error, ErrorType, Event, LOGLVL_DBG, LOGLVL_ERR, LOGLVL_INF, MessageType,
    MsgpackRpcRequestHandler, MultiQueue, Object, PackerBuffer, RStream, RemoteUI, RequestEvent,
    RpcState, Stream, Unpacker, WBuffer, alloc_block, api_clear_error, api_free_dict,
    api_free_object, api_set_error, arena_finish, arena_mem_free, arena_string, auto_event,
    ch_before_blocking_events, channel_close, channel_decref, channel_event, channel_incref,
    channels, copy_dict, event_create_oneshot, exit_on_closed_chan, exiting, free_block,
    handle_nvim_error_event, handle_nvim_get_mode, handle_nvim_paste, handle_nvim_ui_try_resize,
    input_blocking, logmsg, main_loop, mh_get_uint64_t, multiqueue_free, multiqueue_new_child,
    multiqueue_put_event, remote_ui_disconnect, remote_ui_flush_pending_data, resize_events, semsg,
    strequal, ui_client_attach_to_restarted_server, ui_client_attached, ui_client_channel_id,
    ui_client_error_exit, ui_client_event_raw_line, ui_client_set_error_exit, unpacker_advance,
    unpacker_init, unpacker_teardown, uv_strerror, wstream_new_buffer, wstream_release_wbuffer,
    wstream_write, xcalloc, xfree, xmalloc, xrealloc,
};

/// `MessageType` in exported signatures (cbindgen.toml renames it back).
type MessageTypeT = MessageType::Type;

/// MH_TOMBSTONE (map_defs.h)
const MH_TOMBSTONE: u32 = u32::MAX;
/// UV_EPIPE
const UV_EPIPE: c_int = nvim_sys::uv_errno_t::UV_EPIPE;
/// The NVIM_LOG_DEBUG markers (only Debug builds log RPC traffic, like C).
const REQ: &str = "[request]  ";
const RES: &str = "[response] ";
const NOT: &str = "[notify]   ";
const ERR: &str = "[error]    ";
const SEND: &str = "->";
const RECV: &str = "<-";

/// `logmsg(level, "RPC: ", NULL, -1, eol, "%s", msg)`.
fn rpc_log(level: c_int, eol: bool, msg: &str) {
    let mut bytes: Vec<u8> = msg.bytes().filter(|&b| b != 0).collect();
    bytes.push(0);
    // SAFETY: "%s" takes one NUL-terminated string; the context is a C string
    // and the function name may be NULL.
    unsafe {
        logmsg(
            level,
            c"RPC: ".as_ptr(),
            core::ptr::null(),
            -1,
            eol,
            c"%s".as_ptr(),
            bytes.as_ptr(),
        )
    };
}

/// Lossy text of a C string, for log messages.
fn lossy(p: *const c_char) -> String {
    if p.is_null() {
        return "(null)".into();
    }
    // SAFETY: callers pass NUL-terminated strings.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn log_request(dir: &str, channel_id: u64, req_id: u32, name: *const c_char) {
    if cfg!(debug_assertions) {
        rpc_log(
            LOGLVL_DBG as c_int,
            false,
            &format!("{dir} {channel_id}: {REQ} id={req_id}: {}\n", lossy(name)),
        );
    }
}

fn log_response(dir: &str, channel_id: u64, kind: &str, req_id: u32) {
    if cfg!(debug_assertions) {
        rpc_log(
            LOGLVL_DBG as c_int,
            false,
            &format!("{dir} {channel_id}: {kind} id={req_id}\n"),
        );
    }
}

fn log_notify(dir: &str, channel_id: u64, name: *const c_char) {
    if cfg!(debug_assertions) {
        rpc_log(
            LOGLVL_DBG as c_int,
            false,
            &format!("{dir} {channel_id}: {NOT} {}\n", lossy(name)),
        );
    }
}

/// `snprintf(buf, 256, ...)`: the message cut to 255 bytes, NUL-terminated.
fn buf256(msg: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = msg.bytes().filter(|&b| b != 0).take(255).collect();
    bytes.push(0);
    bytes
}

/// `api_set_error(err, type, "%s", msg)` with a message formatted in Rust.
///
/// # Safety
/// `err` is a valid Error.
unsafe fn set_error(err: *mut Error, type_: ErrorType::Type, msg: &str) {
    let mut bytes: Vec<u8> = msg.bytes().filter(|&b| b != 0).collect();
    bytes.push(0);
    // SAFETY: caller contract; "%s" takes one NUL-terminated string.
    unsafe { api_set_error(err, type_, c"%s".as_ptr(), bytes.as_ptr()) };
}

/// multiqueue_put(q, handler, args...) (multiqueue.h).
///
/// # Safety
/// `q` is a valid queue; the args stay valid until the handler runs.
unsafe fn mq_put(q: *mut MultiQueue, handler: ArgvHandler, args: &[*mut c_void]) {
    // SAFETY: Event is a nullable fn pointer and raw pointers: zero is valid.
    let mut ev: Event = unsafe { core::mem::zeroed() };
    ev.handler = Some(handler);
    ev.argv[..args.len()].copy_from_slice(args);
    // SAFETY: caller contract.
    unsafe { multiqueue_put_event(q, ev) };
}

/// A handler's address, for comparing handlers as C does (0 for NULL).
fn handler_addr(f: ApiDispatchWrapper) -> usize {
    f.map_or(0, |f| f as usize)
}

/// &channel->rpc
fn rpc_of(channel: *mut Channel) -> *mut RpcState {
    // SAFETY: only the address is computed (no read); callers pass valid channels.
    unsafe { &raw mut (*channel).rpc }
}

/// find_channel (channel.h)
fn find_channel(id: u64) -> *mut Channel {
    let map = &raw mut channels;
    // SAFETY: the global channel map (address only).
    let set = unsafe { &raw mut (*map).set };
    // SAFETY: the global channel map; main thread only.
    let k = unsafe { mh_get_uint64_t(set, id) };
    if k == MH_TOMBSTONE {
        return core::ptr::null_mut();
    }
    // SAFETY: as above.
    let values = unsafe { (*map).values };
    // SAFETY: `k` is a live slot of the map.
    unsafe { values.wrapping_add(k as usize).read() }.cast::<Channel>()
}

/// channel_instream (channel.h)
///
/// # Safety
/// `chan` is a valid channel with a stream.
unsafe fn channel_instream(chan: *mut Channel) -> *mut Stream {
    // SAFETY: caller contract.
    let st = unsafe { (*chan).streamtype };
    // Only addresses of union members are taken; streamtype says which is live.
    if st == kChannelStreamProc {
        // SAFETY: caller contract.
        unsafe { &raw mut (*chan).stream.proc_.in_ }
    } else if st == kChannelStreamSocket {
        // SAFETY: caller contract.
        unsafe { &raw mut (*chan).stream.socket.s }
    } else if st == kChannelStreamStdio {
        // SAFETY: caller contract.
        unsafe { &raw mut (*chan).stream.stdio.out }
    } else {
        // SAFETY: no preconditions.
        unsafe { nvim_sys::abort() }
    }
}

/// channel_outstream (channel.h)
///
/// # Safety
/// `chan` is a valid channel with a stream.
unsafe fn channel_outstream(chan: *mut Channel) -> *mut RStream {
    // SAFETY: caller contract.
    let st = unsafe { (*chan).streamtype };
    // Only addresses of union members are taken; streamtype says which is live.
    if st == kChannelStreamProc {
        // SAFETY: caller contract.
        unsafe { &raw mut (*chan).stream.proc_.out }
    } else if st == kChannelStreamSocket {
        // SAFETY: caller contract.
        unsafe { &raw mut (*chan).stream.socket }
    } else if st == kChannelStreamStdio {
        // SAFETY: caller contract.
        unsafe { &raw mut (*chan).stream.stdio.in_ }
    } else {
        // SAFETY: no preconditions.
        unsafe { nvim_sys::abort() }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rpc_init() {
    // SAFETY: the main loop is initialized before this; main thread only.
    let events = unsafe { main_loop.events };
    // SAFETY: a valid parent queue.
    let q = unsafe { multiqueue_new_child(events) };
    // SAFETY: a C global, main thread only.
    unsafe { ch_before_blocking_events = q };
}

/// # Safety
/// `channel` is a valid channel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_start(channel: *mut Channel) {
    // SAFETY: caller contract.
    unsafe { channel_incref(channel) };
    // SAFETY: caller contract.
    unsafe { (*channel).is_rpc = true };
    let rpc = rpc_of(channel);
    // SAFETY: a field of a valid channel.
    unsafe { (*rpc).closed = false };
    // SAFETY: xcalloc returns zeroed memory or exits.
    let unpacker = unsafe { xcalloc(1, core::mem::size_of::<Unpacker>()) }.cast::<Unpacker>();
    // SAFETY: as above.
    unsafe { (*rpc).unpacker = unpacker };
    // SAFETY: a zeroed Unpacker.
    unsafe { unpacker_init(unpacker) };
    // SAFETY: as above.
    unsafe { (*rpc).next_request_id = 1 };
    // SAFETY: as above (ARRAY_DICT_INIT).
    unsafe {
        (*rpc).info = Dict {
            size: 0,
            capacity: 0,
            items: core::ptr::null_mut(),
        }
    };
    // SAFETY: as above (kv_init).
    unsafe {
        (*rpc).call_stack.size = 0;
    }
    // SAFETY: as above.
    unsafe { (*rpc).call_stack.capacity = 0 };
    // SAFETY: as above.
    unsafe { (*rpc).call_stack.items = core::ptr::null_mut() };

    // SAFETY: caller contract.
    if unsafe { (*channel).streamtype } != kChannelStreamInternal {
        // SAFETY: a stream channel.
        let out = unsafe { channel_outstream(channel) };
        if cfg!(debug_assertions) {
            // SAFETY: as above.
            let inp = unsafe { channel_instream(channel) };
            // SAFETY: caller contract.
            let id = unsafe { (*channel).id };
            nvim_sys::dlog!(
                "rpc_start",
                "rpc ch {id} in-stream={inp:p} out-stream={out:p}"
            );
        }
        // SAFETY: a valid stream; the channel outlives it (refcount).
        unsafe { rstream_start(out, Some(receive_msgpack), channel.cast::<c_void>()) };
    }
}

fn find_rpc_channel(id: u64) -> *mut Channel {
    let chan = find_channel(id);
    // SAFETY: a live channel from the map.
    if chan.is_null() || !unsafe { (*chan).is_rpc } || unsafe { (*chan).rpc.closed } {
        return core::ptr::null_mut();
    }
    chan
}

/// Publishes an event to a channel (emits a notification to method `name`).
///
/// @param id Channel id, or 0 to broadcast to all RPC channels.
/// @param name Event name (application-defined)
/// @param args Array of event arguments
/// @return True if the event was sent successfully, false otherwise.
///
/// # Safety
/// `name` is NUL-terminated; `args` is a valid Array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_send_event(id: u64, name: *const c_char, args: Array) -> bool {
    let mut channel: *mut Channel = core::ptr::null_mut();

    if id != 0 {
        channel = find_rpc_channel(id);
        if channel.is_null() {
            return false;
        }
    }

    let chan_id = if channel.is_null() {
        0
    } else {
        // SAFETY: a live channel.
        unsafe { (*channel).id }
    };
    log_notify(SEND, chan_id, name);
    if channel.is_null() {
        // SAFETY: caller contract.
        unsafe { broadcast_event(name, args) };
    } else {
        // SAFETY: one live channel; caller contract.
        unsafe { serialize_request(&mut channel, 1, 0, name, args) };
    }

    true
}

/// Sends a method call to a channel
///
/// @param id The channel id
/// @param method_name The method name, an arbitrary string
/// @param args Array with method arguments
/// @param timeout Max milliseconds to wait for the response, or -1 to wait forever.
/// @param[out] error True if the return value is an error
/// @return Whatever the remote method returned
///
/// # Safety
/// `method_name` is NUL-terminated; `args` is valid; `result_mem` and `err` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_send_call(
    id: u64,
    method_name: *const c_char,
    args: Array,
    timeout: c_int,
    result_mem: *mut ArenaMem,
    err: *mut Error,
) -> Object {
    let nil = Object {
        type_: kObjectTypeNil,
        data: zero_data(),
    };
    let mut channel = find_rpc_channel(id);
    if channel.is_null() {
        // SAFETY: caller contract.
        unsafe { set_error(err, kErrorTypeException, &format!("Invalid channel: {id}")) };
        return nil;
    }

    // SAFETY: a live channel.
    unsafe { channel_incref(channel) };
    let rpc = rpc_of(channel);
    // SAFETY: as above.
    let request_id = unsafe { (*rpc).next_request_id };
    // SAFETY: as above.
    unsafe { (*rpc).next_request_id = request_id.wrapping_add(1) };
    // Send the msgpack-rpc request
    // SAFETY: one live channel; caller contract.
    unsafe { serialize_request(&mut channel, 1, request_id, method_name, args) };

    // SAFETY: as above.
    log_request(SEND, unsafe { (*channel).id }, request_id, method_name);

    // Push the frame
    let mut frame = ChannelCallFrame {
        request_id,
        returned: false,
        errored: false,
        result: nil,
        result_mem: core::ptr::null_mut(),
    };
    let frame_p: *mut ChannelCallFrame = &mut frame;
    // SAFETY: the call stack of a live channel; the frame outlives its entry.
    unsafe { call_stack_push(rpc, frame_p) };
    // SAFETY: as above.
    let events = unsafe { (*channel).events };
    let lp = &raw mut main_loop;
    // Response handlers and channel teardown write the frame and `closed`
    // through these pointers while events are processed.
    // SAFETY: both stay valid while the call waits (the channel holds a ref).
    let cond = move || unsafe { (*frame_p).returned } || unsafe { (*rpc).closed };
    // SAFETY: the main loop, a valid queue.
    unsafe { loop_process_events_until(lp, events, i64::from(timeout), cond) };
    // SAFETY: kv_pop; the frame was pushed above.
    unsafe { (*rpc).call_stack.size -= 1 };

    // If frame.returned is true, its memory needs to be freed, so don't return here.
    if !frame.returned {
        // SAFETY: as above.
        if unsafe { (*rpc).closed } {
            // SAFETY: caller contract.
            unsafe { set_error(err, kErrorTypeException, &format!("Invalid channel: {id}")) };
        } else {
            let msg = format!(
                "Request timed out after {timeout} ms: {}",
                lossy(method_name)
            );
            // SAFETY: caller contract.
            unsafe { set_error(err, kErrorTypeException, &msg) };
        }
        // SAFETY: the ref taken above.
        unsafe { channel_decref(channel) };
        return nil;
    }

    if frame.errored {
        if frame.result.type_ == kObjectTypeString {
            // SAFETY: a string object.
            let msg = unsafe { frame.result.data.string.data };
            // SAFETY: caller contract; "%s" takes the NUL-terminated data.
            unsafe { api_set_error(err, kErrorTypeException, c"%s".as_ptr(), msg) };
        } else if frame.result.type_ == kObjectTypeArray {
            // Should be an error in the form [type, message]
            // SAFETY: an array object.
            let array = unsafe { frame.result.data.array };
            // SAFETY: two items when size == 2.
            let item = |i: usize| unsafe { array.items.wrapping_add(i).read() };
            if array.size == 2
                && item(0).type_ == kObjectTypeInteger
                // SAFETY: an integer object.
                && (unsafe { item(0).data.integer } == i64::from(kErrorTypeException)
                    // SAFETY: as above.
                    || unsafe { item(0).data.integer } == i64::from(kErrorTypeValidation))
                && item(1).type_ == kObjectTypeString
            {
                // SAFETY: an integer object (checked above).
                let t = unsafe { item(0).data.integer };
                // SAFETY: a string object (checked above).
                let s = unsafe { item(1).data.string.data };
                // SAFETY: caller contract; "%s" takes a NUL-terminated string.
                unsafe { api_set_error(err, t as ErrorType::Type, c"%s".as_ptr(), s) };
            } else {
                // SAFETY: caller contract.
                unsafe {
                    api_set_error(
                        err,
                        kErrorTypeException,
                        c"%s".as_ptr(),
                        c"unknown error".as_ptr(),
                    )
                };
            }
        } else {
            // SAFETY: caller contract.
            unsafe {
                api_set_error(
                    err,
                    kErrorTypeException,
                    c"%s".as_ptr(),
                    c"unknown error".as_ptr(),
                )
            };
        }

        // frame.result was allocated in an arena
        // SAFETY: the arena memory of the response.
        unsafe { arena_mem_free(frame.result_mem) };
        frame.result_mem = core::ptr::null_mut();
    }

    // SAFETY: the ref taken above.
    unsafe { channel_decref(channel) };

    // SAFETY: caller contract.
    unsafe { result_mem.write(frame.result_mem) };

    if frame.errored { nil } else { frame.result }
}

/// An all-zero Object payload (with type nil, the payload is unused).
fn zero_data() -> nvim_sys::object__bindgen_ty_1 {
    // SAFETY: a union of integers, floats and pointers: all zero bits is valid.
    unsafe { core::mem::zeroed() }
}

/// kv_push(rpc->call_stack, frame)
///
/// # Safety
/// `rpc` is a valid RpcState.
unsafe fn call_stack_push(rpc: *mut RpcState, frame: *mut ChannelCallFrame) {
    // SAFETY: caller contract.
    let cs = unsafe { &raw mut (*rpc).call_stack };
    // SAFETY: as above.
    let size = unsafe { (*cs).size };
    // SAFETY: as above.
    let cap = unsafe { (*cs).capacity };
    if size == cap {
        let newcap = if cap != 0 { cap << 1 } else { 8 };
        // SAFETY: as above.
        let items = unsafe { (*cs).items };
        let bytes = core::mem::size_of::<*mut ChannelCallFrame>() * newcap;
        // SAFETY: NULL or an allocation of the call stack.
        let items = unsafe { xrealloc(items.cast::<c_void>(), bytes) };
        // SAFETY: as above.
        unsafe { (*cs).capacity = newcap };
        // SAFETY: as above.
        unsafe { (*cs).items = items.cast::<*mut ChannelCallFrame>() };
    }
    // SAFETY: as above.
    let items = unsafe { (*cs).items };
    // SAFETY: `size` < capacity.
    unsafe { items.wrapping_add(size).write(frame) };
    // SAFETY: as above.
    unsafe { (*cs).size = size + 1 };
}

/// kv_A(rpc->call_stack, i)
///
/// # Safety
/// `rpc` is a valid RpcState and `i` < its call stack size.
unsafe fn call_stack_at(rpc: *mut RpcState, i: usize) -> *mut ChannelCallFrame {
    // SAFETY: caller contract.
    let items = unsafe { (*rpc).call_stack.items };
    // SAFETY: caller contract.
    unsafe { items.wrapping_add(i).read() }
}

unsafe extern "C" fn receive_msgpack(
    stream: *mut RStream,
    rbuf: *const c_char,
    c: usize,
    data: *mut c_void,
    eof: bool,
) -> usize {
    let channel = data.cast::<Channel>();
    // SAFETY: the channel given to rstream_start.
    unsafe { channel_incref(channel) };
    let mut consumed = 0;

    // SAFETY: as above.
    let id = unsafe { (*channel).id };
    nvim_sys::dlog!(
        "receive_msgpack",
        "ch {id}: parsing {c} bytes from msgpack Stream: {stream:p}"
    );

    if c > 0 {
        // SAFETY: as above.
        let p = unsafe { (*channel).rpc.unpacker };
        // SAFETY: the channel's unpacker.
        unsafe { (*p).read_ptr = rbuf };
        // SAFETY: as above.
        unsafe { (*p).read_size = c };
        // SAFETY: a live rpc channel.
        unsafe { parse_msgpack(channel) };

        // SAFETY: as above.
        if !unsafe { unpacker_closed(p) } {
            // SAFETY: as above.
            consumed = c - unsafe { (*p).read_size };
        }
    }

    if eof {
        let buf = buf256(&format!("ch {id} was closed by the peer"));
        // SAFETY: a live channel; a NUL-terminated message.
        unsafe { chan_close_on_err(channel, buf.as_ptr().cast::<c_char>(), LOGLVL_INF as c_int) };
    }

    // SAFETY: the ref taken above.
    unsafe { channel_decref(channel) };
    consumed
}

/// unpacker_closed (unpacker.h): unrecoverable error.
///
/// # Safety
/// `p` is a valid Unpacker.
unsafe fn unpacker_closed(p: *const Unpacker) -> bool {
    // SAFETY: caller contract.
    (unsafe { (*p).state }) < 0
}

/// # Safety
/// `rpc` is a valid RpcState.
unsafe fn find_call_frame(rpc: *mut RpcState, request_id: u32) -> *mut ChannelCallFrame {
    // SAFETY: caller contract.
    let size = unsafe { (*rpc).call_stack.size };
    for i in 0..size {
        // SAFETY: kv_Z(call_stack, i), inside the stack.
        let frame = unsafe { call_stack_at(rpc, size - i - 1) };
        // SAFETY: a frame on a waiting rpc_send_call's stack.
        if unsafe { (*frame).request_id } == request_id {
            return frame;
        }
    }
    core::ptr::null_mut()
}

/// # Safety
/// `channel` is a live rpc channel with input in its unpacker.
unsafe fn parse_msgpack(channel: *mut Channel) {
    // SAFETY: caller contract.
    let p = unsafe { (*channel).rpc.unpacker };
    // SAFETY: as above.
    let id = unsafe { (*channel).id };
    let rpc = rpc_of(channel);
    let mut buf = Vec::new();
    let mut err: *const c_char = core::ptr::null(); // Peer sent invalid data.
    let mut loglevel = LOGLVL_ERR as c_int;
    // SAFETY: the channel's unpacker.
    while unsafe { unpacker_advance(p) } {
        // SAFETY: as above.
        let ptype = unsafe { (*p).type_ };
        if ptype == kMessageTypeRedrawEvent {
            // SAFETY: a C global, main thread only.
            if unsafe { ui_client_attached } {
                // SAFETY: as above.
                if unsafe { (*p).has_grid_line_event } {
                    // SAFETY: a field of a valid struct (address only).
                    let grid_line_event_p = unsafe { &raw mut (*p).grid_line_event };
                    // SAFETY: the decoded grid_line event.
                    unsafe { ui_client_event_raw_line(grid_line_event_p) };
                    // SAFETY: as above.
                    unsafe { (*p).has_grid_line_event = false };
                } else {
                    // SAFETY: as above.
                    let handler = unsafe { (*p).ui_handler.fn_ };
                    // SAFETY: as above.
                    let result = unsafe { (*p).result };
                    if let Some(f) = handler
                        && result.type_ == kObjectTypeArray
                    {
                        // SAFETY: an array object.
                        let arr = unsafe { result.data.array };
                        // SAFETY: given to its UI handler.
                        unsafe { f(arr) };
                    }
                }
            }
            // SAFETY: a field of a valid struct (address only).
            let arena_p = unsafe { &raw mut (*p).arena };
            // SAFETY: the unpacker's arena.
            let mem = unsafe { arena_finish(arena_p) };
            // SAFETY: memory taken from the arena.
            unsafe { arena_mem_free(mem) };
        } else if ptype == kMessageTypeResponse {
            // SAFETY: as above.
            let request_id = unsafe { (*p).request_id };
            // SAFETY: a live rpc channel.
            let frame = unsafe { find_call_frame(rpc, request_id) };
            // SAFETY: as above.
            if frame.is_null() && request_id < unsafe { (*rpc).next_request_id } {
                // Late response to a timed-out request! Drop it.
                nvim_sys::dlog!(
                    "parse_msgpack",
                    "ch {id}: discarding response id={request_id}"
                );
                // SAFETY: a field of a valid struct (address only).
                let arena_p = unsafe { &raw mut (*p).arena };
                // SAFETY: the unpacker's arena.
                let mem = unsafe { arena_finish(arena_p) };
                // SAFETY: memory taken from the arena.
                unsafe { arena_mem_free(mem) };
                continue;
            }
            // SAFETY: as above.
            let client_type = unsafe { (*rpc).client_type };
            // SAFETY: as above.
            let size = unsafe { (*rpc).call_stack.size };
            if frame.is_null()
                || (client_type != kClientTypeMsgpackRpc
                    // SAFETY: kv_last; a non-null frame means the stack is not empty.
                    && frame != unsafe { call_stack_at(rpc, size - 1) })
            {
                buf = buf256(&format!(
                    "ch {id} (type={}) returned a response with an unknown request id {request_id}. Ensure the client is properly synchronized",
                    client_type as u32
                ));
                err = buf.as_ptr().cast::<c_char>();
                break;
            }
            // SAFETY: a frame of a waiting rpc_send_call.
            let f = unsafe { &mut *frame };
            f.returned = true;
            // SAFETY: as above.
            let error = unsafe { (*p).error };
            f.errored = error.type_ != kObjectTypeNil;

            if f.errored {
                f.result = error;
                // TODO(bfredl): p->result should not even be decoded
                // api_free_object(p->result);
            } else {
                // SAFETY: as above.
                f.result = unsafe { (*p).result };
            }
            // SAFETY: a field of a valid struct (address only).
            let arena_p = unsafe { &raw mut (*p).arena };
            // SAFETY: the unpacker's arena.
            f.result_mem = unsafe { arena_finish(arena_p) };
            log_response(RECV, id, if f.errored { ERR } else { RES }, request_id);
        } else {
            // SAFETY: as above.
            let name = unsafe { (*p).handler.name };
            if ptype == kMessageTypeNotification {
                log_notify(RECV, id, name);
            } else {
                // SAFETY: as above.
                log_request(RECV, id, unsafe { (*p).request_id }, name);
            }

            // SAFETY: as above.
            let res = unsafe { (*p).result };
            if res.type_ != kObjectTypeArray {
                err = c"msgpack-rpc request args must be an array".as_ptr();
                break;
            }
            // SAFETY: an array object.
            let arg = unsafe { res.data.array };
            // SAFETY: a live channel and its unpacker.
            unsafe { handle_request(channel, p, arg) };
        }
    }

    // SAFETY: as above.
    if unsafe { unpacker_closed(p) } {
        // SAFETY: as above.
        err = unsafe { (*p).unpack_error.msg };
        loglevel = LOGLVL_INF as c_int;
    }
    if !err.is_null() {
        // SAFETY: a C global, main thread only.
        if id == unsafe { ui_client_channel_id } {
            // Server sent invalid (malicious?) data.
            // SAFETY: a printf format with one NUL-terminated string.
            unsafe {
                ui_client_set_error_exit(1, c"Server sent invalid msgpack-rpc: %s".as_ptr(), err)
            };
        }
        // SAFETY: a live channel; a NUL-terminated message.
        unsafe { chan_close_on_err(channel, err, loglevel) };
        // SAFETY: a field of a valid struct (address only).
        let unpack_error_p = unsafe { &raw mut (*p).unpack_error };
        // SAFETY: as above.
        unsafe { api_clear_error(unpack_error_p) };
    }
    drop(buf);
}

/// Handles requests and notifications received on the channel.
///
/// # Safety
/// `channel` is a live rpc channel and `p` its unpacker, holding a request or
/// notification whose arguments are `args`.
unsafe fn handle_request(channel: *mut Channel, p: *mut Unpacker, args: Array) {
    // SAFETY: caller contract.
    let ptype = unsafe { (*p).type_ };
    debug_assert!(ptype == kMessageTypeRequest || ptype == kMessageTypeNotification);

    // SECURITY: reject API calls from an untrusted peer. Else a malicious (remote) server could run
    // arbitrary code in the local process.
    // SAFETY: as above.
    let handler_fn = handler_addr(unsafe { (*p).handler.fn_ });
    // SAFETY: as above.
    if !unsafe { (*channel).trust }
        && handler_fn != 0
        && handler_fn != handler_addr(Some(handle_nvim_error_event))
    {
        // SAFETY: as above.
        let name = unsafe { (*p).handler.name };
        // SAFETY: as above (address only).
        let unpack_error = unsafe { &raw mut (*p).unpack_error };
        let fmt = c"Rejected API call from untrusted peer: %s";
        // SAFETY: the unpacker's error; a printf format with a NUL-terminated name.
        unsafe { api_set_error(unpack_error, kErrorTypeException, fmt.as_ptr(), name) };
        // SAFETY: as above.
        unsafe { (*p).handler.fn_ = None };
    }

    // SAFETY: as above.
    if unsafe { (*p).handler.fn_ }.is_none() {
        // SAFETY: as above.
        let handler = unsafe { (*p).handler };
        // SAFETY: as above.
        let request_id = unsafe { (*p).request_id };
        // SAFETY: as above.
        let msg = unsafe { (*p).unpack_error.msg };
        // SAFETY: a live channel; a NUL-terminated message.
        unsafe { send_error(channel, handler, ptype, request_id, msg) };
        // SAFETY: a field of a valid struct (address only).
        let unpack_error_p = unsafe { &raw mut (*p).unpack_error };
        // SAFETY: as above.
        unsafe { api_clear_error(unpack_error_p) };
        // SAFETY: a field of a valid struct (address only).
        let arena_p = unsafe { &raw mut (*p).arena };
        // SAFETY: the unpacker's arena.
        let mem = unsafe { arena_finish(arena_p) };
        // SAFETY: memory taken from the arena.
        unsafe { arena_mem_free(mem) };
        return;
    }

    // SAFETY: xmalloc returns a RequestEvent-sized block or exits.
    let evdata = unsafe { xmalloc(core::mem::size_of::<RequestEvent>()) }.cast::<RequestEvent>();
    // SAFETY: caller contract.
    let handler = unsafe { (*p).handler };
    // SAFETY: as above.
    let request_id = unsafe { (*p).request_id };
    // SAFETY: as above; the arena moves into the event (ARENA_EMPTY left behind).
    let used_mem = unsafe { (*p).arena };
    let ev = RequestEvent {
        type_: ptype,
        channel,
        handler,
        args,
        request_id,
        used_mem,
    };
    // SAFETY: a fresh block.
    unsafe { evdata.write(ev) };
    // SAFETY: as above.
    unsafe {
        (*p).arena = Arena {
            cur_blk: core::ptr::null_mut(),
            pos: 0,
            size: 0,
        }
    };
    // SAFETY: a live channel.
    unsafe { channel_incref(channel) };
    if handler.fast {
        let is_get_mode = handler_addr(handler.fn_) == handler_addr(Some(handle_nvim_get_mode));

        // SAFETY: no preconditions.
        if is_get_mode && !unsafe { input_blocking() } {
            // Defer the event to a special queue used by os/input.c. #6247
            // SAFETY: a C global, main thread only.
            let q = unsafe { ch_before_blocking_events };
            // SAFETY: the queue made by rpc_init; the event owns evdata.
            unsafe { mq_put(q, request_event, &[evdata.cast::<c_void>()]) };
        } else {
            // Invoke immediately.
            let mut argv = [evdata.cast::<c_void>()];
            // SAFETY: argv[0] is the event data.
            unsafe { request_event(argv.as_mut_ptr()) };
        }
    } else {
        let is_resize = handler_addr(handler.fn_) == handler_addr(Some(handle_nvim_ui_try_resize));
        // SAFETY: as above.
        let events = unsafe { (*channel).events };
        if is_resize {
            // SAFETY: Event is a nullable fn pointer and raw pointers: zero is valid.
            let mut ev: Event = unsafe { core::mem::zeroed() };
            ev.handler = Some(request_event);
            ev.argv[0] = evdata.cast::<c_void>();
            // SAFETY: an event for two queues.
            let ev = unsafe { event_create_oneshot(ev, 2) };
            // SAFETY: the channel's queue.
            unsafe { multiqueue_put_event(events, ev) };
            // SAFETY: a C global, main thread only.
            let rq = unsafe { resize_events };
            // SAFETY: a valid queue.
            unsafe { multiqueue_put_event(rq, ev) };
        } else {
            // SAFETY: the channel's queue; the event owns evdata.
            unsafe { mq_put(events, request_event, &[evdata.cast::<c_void>()]) };
            if cfg!(debug_assertions) {
                // SAFETY: as above.
                let (name, len) = unsafe { (handler.name, (*p).method_name_len) };
                // SAFETY: the handler name has at least method_name_len bytes ("%.*s").
                let bytes = unsafe { core::slice::from_raw_parts(name.cast::<u8>(), len) };
                let s = String::from_utf8_lossy(bytes.split(|&b| b == 0).next().unwrap_or(&[]));
                nvim_sys::dlog!("handle_request", "RPC: scheduled {s}");
            }
        }
    }
}

/// Handles a message, depending on the type:
///   - Request: invokes method and writes the response (or error).
///   - Notification: invokes method (emits `nvim_error_event` on error).
unsafe extern "C" fn request_event(argv: *mut *mut c_void) {
    // SAFETY: argv[0] is the RequestEvent made by handle_request.
    let e = unsafe { argv.read() }.cast::<RequestEvent>();
    // SAFETY: the event is ours alone until it is freed below.
    let ev = unsafe { &mut *e };
    let channel = ev.channel;
    let handler = ev.handler;
    let mut error = Error {
        type_: kErrorTypeNone,
        msg: core::ptr::null_mut(),
    };
    // SAFETY: the event holds a ref on the channel.
    if !unsafe { (*channel).rpc.closed } {
        // SAFETY: as above.
        let id = unsafe { (*channel).id };
        let f = handler
            .fn_
            .expect("handle_request queues only requests with a handler");
        // SAFETY: an API dispatch wrapper with its arguments and arena.
        let mut result = unsafe { f(id, ev.args, &raw mut ev.used_mem, &mut error) };
        if ev.type_ == kMessageTypeRequest || error.type_ != kErrorTypeNone {
            // Send the response.
            // SAFETY: a live channel; valid error and result.
            unsafe {
                serialize_response(
                    channel,
                    handler,
                    ev.type_,
                    ev.request_id,
                    &mut error,
                    &mut result,
                )
            };
        }
        if handler.ret_alloc {
            // SAFETY: an allocated result (ret_alloc).
            unsafe { api_free_object(result) };
        }
    } // else: channel was closed, abort any pending requests

    // free_ret:
    // e->args (and possibly result) are allocated in an arena
    // SAFETY: the event's arena.
    let mem = unsafe { arena_finish(&raw mut ev.used_mem) };
    // SAFETY: memory taken from the arena.
    unsafe { arena_mem_free(mem) };
    // SAFETY: the ref taken in handle_request.
    unsafe { channel_decref(channel) };
    // SAFETY: allocated by handle_request; `ev` is not used after this.
    unsafe { xfree(e.cast::<c_void>()) };
    // SAFETY: a valid Error.
    unsafe { api_clear_error(&mut error) };
}

/// # Safety
/// `buffer` is a valid WBuffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_write_raw(id: u64, buffer: *mut WBuffer) -> bool {
    let channel = find_rpc_channel(id);
    if channel.is_null() {
        // SAFETY: caller contract.
        unsafe { wstream_release_wbuffer(buffer) };
        return false;
    }

    // SAFETY: a live channel; caller contract.
    unsafe { channel_write(channel, buffer) }
}

/// # Safety
/// `channel` is a live rpc channel; `buffer` is a valid WBuffer.
unsafe fn channel_write(channel: *mut Channel, buffer: *mut WBuffer) -> bool {
    let mut err = 0;

    // SAFETY: caller contract.
    if unsafe { (*channel).rpc.closed } {
        // SAFETY: caller contract.
        unsafe { wstream_release_wbuffer(buffer) };
        return false;
    }

    // SAFETY: caller contract.
    if unsafe { (*channel).streamtype } == kChannelStreamInternal {
        // SAFETY: as above.
        unsafe { channel_incref(channel) };
        // SAFETY: as above.
        let events = unsafe { (*channel).events };
        // SAFETY: the event holds a ref on the channel and owns the buffer.
        unsafe {
            create_event(
                events,
                internal_read_event,
                &[channel.cast::<c_void>(), buffer.cast::<c_void>()],
            )
        };
    } else {
        // SAFETY: a stream channel.
        let inp = unsafe { channel_instream(channel) };
        // SAFETY: as above.
        err = unsafe { wstream_write(inp, buffer) };
    }

    if err != 0 {
        // If the write failed for any reason, close the channel
        // SAFETY: as above.
        let id = unsafe { (*channel).id };
        // SAFETY: a libuv error code.
        let e = lossy(unsafe { uv_strerror(err) });
        let buf = buf256(&format!(
            "ch {id}: stream write failed: {e}. RPC canceled; closing channel"
        ));
        // UV_EPIPE can happen if pipe is closed by peer and shouldn't be an error.
        let level = if err == UV_EPIPE {
            LOGLVL_INF
        } else {
            LOGLVL_ERR
        } as c_int;
        // SAFETY: a live channel; a NUL-terminated message.
        unsafe { chan_close_on_err(channel, buf.as_ptr().cast::<c_char>(), level) };
    }

    err == 0
}

unsafe extern "C" fn internal_read_event(argv: *mut *mut c_void) {
    // SAFETY: argv holds the channel and buffer given by channel_write.
    let channel = unsafe { argv.read() }.cast::<Channel>();
    // SAFETY: as above.
    let buffer = unsafe { argv.wrapping_add(1).read() }.cast::<WBuffer>();
    // SAFETY: the event holds a ref on the channel.
    let p = unsafe { (*channel).rpc.unpacker };

    // SAFETY: a valid buffer.
    let data = unsafe { (*buffer).data };
    // SAFETY: as above.
    let size = unsafe { (*buffer).size };
    // SAFETY: the channel's unpacker.
    unsafe { (*p).read_ptr = data };
    // SAFETY: as above.
    unsafe { (*p).read_size = size };
    // SAFETY: as above.
    if !unsafe { unpacker_closed(p) } {
        // SAFETY: a live rpc channel.
        unsafe { parse_msgpack(channel) };

        // SAFETY: as above.
        if unsafe { (*p).read_size } != 0 {
            // This should not happen, as WBuffer is one single serialized message.
            // SAFETY: as above.
            if !unsafe { (*channel).rpc.closed } {
                // SAFETY: a live channel; a NUL-terminated message.
                unsafe {
                    chan_close_on_err(
                        channel,
                        c"internal channel: internal error".as_ptr(),
                        LOGLVL_ERR as c_int,
                    )
                };
            }
        }
    }

    // end:
    // SAFETY: the ref taken by channel_write.
    unsafe { channel_decref(channel) };
    // SAFETY: the buffer given by channel_write.
    unsafe { wstream_release_wbuffer(buffer) };
}

/// # Safety
/// `chan` is a live channel; `err` is NUL-terminated.
unsafe fn send_error(
    chan: *mut Channel,
    handler: MsgpackRpcRequestHandler,
    type_: MessageTypeT,
    id: u32,
    err: *const c_char,
) {
    let mut e = Error {
        type_: kErrorTypeNone,
        msg: core::ptr::null_mut(),
    };
    // SAFETY: a valid Error; "%s" takes a NUL-terminated string.
    unsafe { api_set_error(&mut e, kErrorTypeException, c"%s".as_ptr(), err) };
    let mut nil = Object {
        type_: kObjectTypeNil,
        data: zero_data(),
    };
    // SAFETY: caller contract.
    unsafe { serialize_response(chan, handler, type_, id, &mut e, &mut nil) };
    // SAFETY: as above.
    unsafe { api_clear_error(&mut e) };
}

/// Calls `f` on each channel of the global map (map_foreach_value).
fn for_each_channel(mut f: impl FnMut(*mut Channel) -> bool) -> bool {
    let map = &raw mut channels;
    // SAFETY: the global channel map; main thread only.
    let n = unsafe { (*map).set.h.n_keys };
    for i in 0..n as usize {
        // SAFETY: the global channel map.
        let values = unsafe { (*map).values };
        // SAFETY: values[0..n_keys] are the map's values.
        let chan = unsafe { values.wrapping_add(i).read() }.cast::<Channel>();
        if f(chan) {
            return true;
        }
    }
    false
}

/// Broadcasts a notification to all RPC channels.
///
/// # Safety
/// `name` is NUL-terminated; `args` is valid.
unsafe fn broadcast_event(name: *const c_char, args: Array) {
    let mut chans: Vec<*mut Channel> = Vec::with_capacity(4);
    for_each_channel(|channel| {
        // SAFETY: a live channel of the map.
        if unsafe { (*channel).is_rpc } {
            chans.push(channel);
        }
        false
    });

    if !chans.is_empty() {
        // SAFETY: live channels; caller contract.
        unsafe { serialize_request(chans.as_mut_ptr(), chans.len(), 0, name, args) };
    }
}

/// Checks if an open RPC channel has detach=false.
fn has_undetached_rpc_chan() -> bool {
    for_each_channel(|chan| {
        // SAFETY: a live channel of the map.
        let c = unsafe { &*chan };
        c.is_rpc && !c.rpc.closed && !c.detach
    })
}

/// Mark rpc state as closed, and release its reference to the channel.
/// Don't call this directly, call channel_close(id, kChannelPartRpc, &error)
///
/// # Safety
/// `channel` is a live rpc channel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_close(channel: *mut Channel) {
    // SAFETY: caller contract.
    if unsafe { (*channel).rpc.closed } {
        return;
    }

    // SAFETY: as above.
    unsafe { (*channel).rpc.closed = true };

    // Scheduled to avoid running UILeave autocommands in a libuv handler.
    // SAFETY: the main loop; main thread only.
    let fast_events = unsafe { main_loop.fast_events };
    // SAFETY: the fast-events queue; the channel ref of the rpc state goes with the event.
    unsafe { mq_put(fast_events, rpc_close_event, &[channel.cast::<c_void>()]) };
}

unsafe extern "C" fn rpc_close_event(argv: *mut *mut c_void) {
    // SAFETY: argv[0] is the channel given by rpc_close.
    let channel = unsafe { argv.read() }.cast::<Channel>();
    debug_assert!(!channel.is_null());

    // SAFETY: the rpc state's ref.
    unsafe { channel_decref(channel) };

    // SAFETY: the channel is freed only after this event (deferred free).
    let c = unsafe { &*channel };
    let (id, streamtype, detach) = (c.id, c.streamtype, c.detach);

    // No more I/O can happen on this channel. Remove UI if there is one attached.
    // Do this here instead of in rpc_free() which isn't always called on exit, so that
    // UILeave events behave consistently.
    // SAFETY: a channel id; a NULL error.
    unsafe { remote_ui_disconnect(id, core::ptr::null_mut(), false) };

    // SAFETY: C globals, main thread only.
    let ui_chan = unsafe { ui_client_channel_id };
    let is_ui_client = ui_chan != 0 && id == ui_chan;
    if is_ui_client {
        // SAFETY: as above.
        if !unsafe { exiting } && streamtype != kChannelStreamProc {
            // SAFETY: no preconditions.
            unsafe { ui_client_attach_to_restarted_server(false) };
        }
        // SAFETY: as above.
        if unsafe { ui_client_channel_id } != id {
            // Attached to new server. Don't exit.
            return;
        }
        // SAFETY: as above.
        if streamtype == kChannelStreamProc && unsafe { ui_client_error_exit } < 0 {
            // Wait for the embedded server to exit instead of exiting immediately,
            // as it's necessary to get the server's exit code in on_proc_exit().
            return;
        }
        // SAFETY: no preconditions.
        unsafe { exit_on_closed_chan(0) };
    } else if !detach && !has_undetached_rpc_chan() {
        // SAFETY: no preconditions.
        unsafe { exit_on_closed_chan(0) };
    }
}

/// # Safety
/// `channel` is a channel whose rpc state was started.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_free(channel: *mut Channel) {
    let rpc = rpc_of(channel);
    // SAFETY: caller contract.
    let unpacker = unsafe { (*rpc).unpacker };
    // SAFETY: the unpacker made by rpc_start.
    unsafe { unpacker_teardown(unpacker) };
    // SAFETY: as above.
    unsafe { xfree(unpacker.cast::<c_void>()) };

    // kv_destroy
    // SAFETY: caller contract.
    let items = unsafe { (*rpc).call_stack.items };
    // SAFETY: the call stack's allocation.
    unsafe { xfree(items.cast::<c_void>()) };
    // SAFETY: as above.
    unsafe { (*rpc).call_stack.size = 0 };
    // SAFETY: as above.
    unsafe { (*rpc).call_stack.capacity = 0 };
    // SAFETY: as above.
    unsafe { (*rpc).call_stack.items = core::ptr::null_mut() };
    // SAFETY: as above.
    let info = unsafe { (*rpc).info };
    // SAFETY: the channel's client info.
    unsafe { api_free_dict(info) };
}

/// Closes a channel after receiving fatal error, and logs a message.
///
/// # Safety
/// `channel` is a live rpc channel; `msg` is NUL-terminated.
unsafe fn chan_close_on_err(channel: *mut Channel, msg: *const c_char, loglevel: c_int) {
    // SAFETY: "%s" takes a NUL-terminated string; the context is a C string.
    unsafe {
        logmsg(
            loglevel,
            c"RPC: ".as_ptr(),
            core::ptr::null(),
            -1,
            true,
            c"%s".as_ptr(),
            msg,
        )
    };
    let rpc = rpc_of(channel);
    // SAFETY: caller contract.
    let size = unsafe { (*rpc).call_stack.size };
    for i in 0..size {
        // SAFETY: inside the call stack.
        let frame = unsafe { call_stack_at(rpc, i) };
        // SAFETY: a frame of a waiting rpc_send_call.
        let f = unsafe { &mut *frame };
        if f.returned {
            continue; // Don't overwrite an already received result. #24214
        }
        f.returned = true;
        f.errored = true;
        // SAFETY: as above.
        let unpacker = unsafe { (*rpc).unpacker };
        // SAFETY: the channel's unpacker (address only).
        let arena = unsafe { &raw mut (*unpacker).arena };
        // SAFETY: a NUL-terminated message.
        let len = unsafe { CStr::from_ptr(msg) }.count_bytes();
        let s = NvimString {
            data: msg.cast_mut(),
            size: len,
        };
        // SAFETY: the unpacker's arena; a valid string (CSTR_TO_ARENA_OBJ).
        let data = unsafe { arena_string(arena, s) };
        f.result = Object {
            type_: kObjectTypeString,
            data: string_data(data),
        };
        // SAFETY: as above.
        f.result_mem = unsafe { arena_finish(arena) };
    }

    // SAFETY: as above.
    let id = unsafe { (*channel).id };
    // SAFETY: a channel id; a NULL error out-param.
    unsafe { channel_close(id, ChannelPart::kChannelPartRpc, core::ptr::null_mut()) };

    // LOG(loglevel, "RPC: %s", msg)
    // SAFETY: a printf format with one NUL-terminated string.
    unsafe {
        logmsg(
            loglevel,
            core::ptr::null(),
            c"chan_close_on_err".as_ptr(),
            line!() as c_int,
            true,
            c"RPC: %s".as_ptr(),
            msg,
        )
    };
}

/// The payload of STRING_OBJ(s).
fn string_data(s: NvimString) -> nvim_sys::object__bindgen_ty_1 {
    let mut d = zero_data();
    d.string = s;
    d
}

/// # Safety
/// `chans` has `nchans` live rpc channels; `method` is NUL-terminated; `args` is valid.
unsafe fn serialize_request(
    chans: *mut *mut Channel,
    nchans: usize,
    request_id: u32,
    method: *const c_char,
    args: Array,
) {
    // SAFETY: an all-zero PackerBuffer is valid before init.
    let mut packer: PackerBuffer = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract.
    unsafe { packer_buffer_init_channels(chans, nchans, &mut packer) };

    let mut head = Vec::with_capacity(16);
    container_header(if request_id != 0 { 4 } else { 3 }, &mut head);
    head.push(if request_id != 0 { 0 } else { 2 });

    if request_id != 0 {
        uint_bytes(request_id, &mut head);
    }
    // SAFETY: a fresh block of ARENA_BLOCK_SIZE bytes holds the header.
    unsafe { put_raw(&mut packer, &head) };

    // SAFETY: a NUL-terminated method name (cstr_as_string).
    let len = unsafe { CStr::from_ptr(method) }.count_bytes();
    // SAFETY: the packer and a valid string.
    unsafe {
        mpack_str(
            NvimString {
                data: method.cast_mut(),
                size: len,
            },
            &mut packer,
        )
    };
    // SAFETY: caller contract.
    unsafe { mpack_object_array(args, &mut packer) };

    // SAFETY: as above.
    unsafe { packer_buffer_finish_channels(&mut packer) };
}

/// Writes `bytes` at packer.ptr (the mpack_w writes of packer.h: no bounds
/// check, the caller knows there is room).
///
/// # Safety
/// `packer.ptr` has room for `bytes`.
unsafe fn put_raw(packer: &mut PackerBuffer, bytes: &[u8]) {
    // SAFETY: caller contract.
    unsafe {
        core::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), packer.ptr, bytes.len())
    };
    packer.ptr = packer.ptr.wrapping_add(bytes.len());
}

/// mpack_uint (packer.h)
fn uint_bytes(val: u32, out: &mut Vec<u8>) {
    if val > 0xffff {
        out.push(0xce);
        out.extend_from_slice(&val.to_be_bytes());
    } else if val > 0xff {
        out.push(0xcd);
        out.extend_from_slice(&(val as u16).to_be_bytes());
    } else if val > 0x7f {
        out.push(0xcc);
        out.push(val as u8);
    } else {
        out.push(val as u8);
    }
}

/// mpack_array (packer.h)
fn container_header(len: u32, out: &mut Vec<u8>) {
    if len < 0x10 {
        out.push(0x90 | len as u8);
    } else if len < 0x10000 {
        out.push(0xdc);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(0xdd);
        out.extend_from_slice(&len.to_be_bytes());
    }
}

/// mpack_integer as bytes (through the ported packer).
fn integer_bytes(i: i64, out: &mut Vec<u8>) {
    let mut buf = [0u8; 9];
    let mut p = buf.as_mut_ptr().cast::<c_char>();
    // SAFETY: mpack_integer writes at most 9 bytes.
    unsafe { mpack_integer(&mut p, i) };
    let n = p as usize - buf.as_ptr() as usize;
    out.extend_from_slice(&buf[..n]);
}

/// # Safety
/// `channel` is a live rpc channel; `err` and `arg` are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn serialize_response(
    channel: *mut Channel,
    handler: MsgpackRpcRequestHandler,
    type_: MessageTypeT,
    response_id: u32,
    err: *mut Error,
    arg: *mut Object,
) {
    let mut channel = channel;
    // SAFETY: caller contract.
    let err_set = unsafe { (*err).type_ } != kErrorTypeNone;
    if err_set && type_ == kMessageTypeNotification {
        if handler_addr(handler.fn_) == handler_addr(Some(handle_nvim_paste)) {
            // TODO(bfredl): this is pretty much ad-hoc. maybe TUI and UI:s should be
            // allowed to ask nvim to just scream directly in the users face
            // instead of sending nvim_error_event, in general.
            // SAFETY: caller contract.
            let msg = unsafe { (*err).msg };
            // SAFETY: a printf format with one NUL-terminated string.
            unsafe { semsg(c"paste: %s".as_ptr(), msg) };
            // SAFETY: caller contract.
            unsafe { api_clear_error(err) };
        } else {
            // SAFETY: caller contract.
            let e = unsafe { err.read() };
            let (etype, emsg) = (e.type_, e.msg);
            let mut d0 = zero_data();
            d0.integer = i64::from(etype);
            // SAFETY: a NUL-terminated message (CSTR_AS_OBJ).
            let len = unsafe { CStr::from_ptr(emsg) }.count_bytes();
            let mut items = [
                Object {
                    type_: kObjectTypeInteger,
                    data: d0,
                },
                Object {
                    type_: kObjectTypeString,
                    data: string_data(NvimString {
                        data: emsg,
                        size: len,
                    }),
                },
            ];
            let args = Array {
                size: 2,
                capacity: 2,
                items: items.as_mut_ptr(),
            };
            // SAFETY: one live channel; a temporary array.
            unsafe { serialize_request(&mut channel, 1, 0, c"nvim_error_event".as_ptr(), args) };
        }
        return;
    }

    // SAFETY: an all-zero PackerBuffer is valid before init.
    let mut packer: PackerBuffer = unsafe { core::mem::zeroed() };
    // SAFETY: one live channel.
    unsafe { packer_buffer_init_channels(&mut channel, 1, &mut packer) };

    let mut head = Vec::with_capacity(32);
    container_header(4, &mut head);
    head.push(1);
    uint_bytes(response_id, &mut head);

    if err_set {
        // error represented by a [type, message] array
        container_header(2, &mut head);
        // SAFETY: caller contract.
        integer_bytes(i64::from(unsafe { (*err).type_ }), &mut head);
        // SAFETY: a fresh block of ARENA_BLOCK_SIZE bytes holds the header.
        unsafe { put_raw(&mut packer, &head) };
        // SAFETY: caller contract; a NUL-terminated message.
        let msg = unsafe { (*err).msg };
        // SAFETY: as above.
        let len = unsafe { CStr::from_ptr(msg) }.count_bytes();
        // SAFETY: the packer and a valid string.
        unsafe {
            mpack_str(
                NvimString {
                    data: msg,
                    size: len,
                },
                &mut packer,
            )
        };
        // Nil result
        // SAFETY: mpack_str leaves room for at least one byte (mpack_check_buffer).
        unsafe { put_raw(&mut packer, &[0xc0]) };
    } else {
        // Nil error
        head.push(0xc0);
        // SAFETY: as above.
        unsafe { put_raw(&mut packer, &head) };
        // Return value
        // SAFETY: caller contract.
        unsafe { mpack_object(arg, &mut packer) };
    }

    // SAFETY: as above.
    unsafe { packer_buffer_finish_channels(&mut packer) };

    // SAFETY: caller contract.
    let chan_id = unsafe { (*channel).id };
    log_response(SEND, chan_id, if err_set { ERR } else { RES }, response_id);
}

/// # Safety
/// `chans` has `nchans` live channels.
unsafe fn packer_buffer_init_channels(
    chans: *mut *mut Channel,
    nchans: usize,
    packer: *mut PackerBuffer,
) {
    for i in 0..nchans {
        // SAFETY: caller contract.
        let chan = unsafe { chans.wrapping_add(i).read() };
        // SAFETY: as above.
        let ui: *mut RemoteUI = unsafe { (*chan).rpc.ui };
        // SAFETY: the channel's remote UI.
        if !ui.is_null() && unsafe { (*ui).incomplete_event } {
            // SAFETY: as above.
            unsafe { remote_ui_flush_pending_data(ui) };
        }
    }
    // SAFETY: returns an ARENA_BLOCK_SIZE block or exits.
    let start = unsafe { alloc_block() }.cast::<c_char>();
    // SAFETY: caller contract.
    let pk = unsafe { &mut *packer };
    pk.startptr = start;
    pk.ptr = start;
    pk.endptr = start.wrapping_add(ARENA_BLOCK_SIZE as usize);
    pk.packer_flush = Some(channel_flush_callback);
    pk.anydata = chans.cast::<c_void>();
    pk.anyint = nchans as i64;
}

/// # Safety
/// `packer` was set up by packer_buffer_init_channels.
unsafe fn packer_buffer_finish_channels(packer: *mut PackerBuffer) {
    // SAFETY: caller contract.
    let pk = unsafe { &mut *packer };
    let len = pk.ptr as usize - pk.startptr as usize;
    if len > 0 {
        let refs = pk.anyint as usize;
        // SAFETY: the block holds `len` bytes; one ref per channel; free_block frees it.
        let buf = unsafe { wstream_new_buffer(pk.startptr, len, refs, Some(free_block)) };
        let chans = pk.anydata.cast::<*mut Channel>();
        for i in 0..pk.anyint {
            // SAFETY: caller contract; `i` < nchans.
            let chan = unsafe { chans.wrapping_add(i as usize).read() };
            // SAFETY: a live channel; the buffer has a ref for it.
            unsafe { channel_write(chan, buf) };
        }
    } else {
        // SAFETY: the block from alloc_block.
        unsafe { free_block(pk.startptr.cast::<c_void>()) };
    }
}

unsafe extern "C" fn channel_flush_callback(packer: *mut PackerBuffer) {
    // SAFETY: the packer calls this on a packer set up by packer_buffer_init_channels.
    unsafe { packer_buffer_finish_channels(packer) };
    // SAFETY: as above.
    let chans = unsafe { (*packer).anydata };
    // SAFETY: as above.
    let n = unsafe { (*packer).anyint };
    // SAFETY: the same channels again.
    unsafe { packer_buffer_init_channels(chans.cast::<*mut Channel>(), n as usize, packer) };
}

/// # Safety
/// `info` is a valid Dict, owned by the channel afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_set_client_info(id: u64, info: Dict) {
    let chan = find_rpc_channel(id);
    if chan.is_null() {
        // SAFETY: no preconditions.
        unsafe { nvim_sys::abort() };
    }

    // SAFETY: a live rpc channel.
    let old_info = unsafe { (*chan).rpc.info };
    // SAFETY: the channel's client info.
    unsafe { api_free_dict(old_info) };
    // SAFETY: as above.
    unsafe { (*chan).rpc.info = info };

    // Parse "type" on "info" and set "client_type"
    // SAFETY: as above.
    let type_ = unsafe { get_client_info(chan, c"type".as_ptr()) };
    let eq = |s: &CStr| {
        // SAFETY: NUL-terminated strings.
        unsafe { strequal(type_, s.as_ptr()) }
    };
    let client_type = if type_.is_null() || eq(c"remote") {
        kClientTypeRemote
    } else if eq(c"msgpack-rpc") {
        kClientTypeMsgpackRpc
    } else if eq(c"ui") {
        kClientTypeUi
    } else if eq(c"embedder") {
        kClientTypeEmbedder
    } else if eq(c"host") {
        kClientTypeHost
    } else if eq(c"plugin") {
        kClientTypePlugin
    } else {
        kClientTypeUnknown
    };
    // SAFETY: as above.
    unsafe { (*chan).rpc.client_type = client_type };

    // SAFETY: as above.
    unsafe { channel_event(chan, auto_event::EVENT_CHANINFO) };
}

/// # Safety
/// `chan` is a live rpc channel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rpc_client_info(chan: *mut Channel) -> Dict {
    // SAFETY: caller contract.
    let info = unsafe { (*chan).rpc.info };
    // SAFETY: a valid dict; a NULL arena allocates.
    unsafe { copy_dict(info, core::ptr::null_mut()) }
}

/// # Safety
/// `chan` is a live channel; `key` is NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_client_info(chan: *mut Channel, key: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    if !unsafe { (*chan).is_rpc } {
        return core::ptr::null();
    }
    // SAFETY: as above.
    let info = unsafe { (*chan).rpc.info };
    for i in 0..info.size {
        // SAFETY: inside the dict.
        let kv = unsafe { info.items.wrapping_add(i).read() };
        // SAFETY: NUL-terminated strings.
        if unsafe { strequal(key, kv.key.data) } && kv.value.type_ == kObjectTypeString {
            // SAFETY: a string object.
            return unsafe { kv.value.data.string.data };
        }
    }

    core::ptr::null()
}

#[unsafe(no_mangle)]
pub extern "C" fn rpc_free_all_mem() {
    // SAFETY: a C global, main thread only.
    let q = unsafe { ch_before_blocking_events };
    // SAFETY: the queue made by rpc_init; at exit.
    unsafe { multiqueue_free(q) };
}
