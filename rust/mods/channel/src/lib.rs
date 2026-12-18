//! Rust port of `src/nvim/channel.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/channel.rs.h (cbindgen).
//!
//! Channels: the channel map and ids, allocation and refcounting (with the
//! deferred free), closing parts of a channel, jobs, socket and stdio
//! channels, raw sends, reader callbacks (buffered and streaming), the
//! terminal hooks of pty jobs, ChanOpen/ChanInfo/ChanClose events and the
//! channel info dictionaries.
//!
//! `Channel` stays a C struct (other C modules reach into it); this code uses
//! the bindgen layout. Everything runs on the main thread, like the C code.
//!
//! Only the Linux code is here (plan Q13, `cfg(target_os = "linux")`); channel.c
//! stays whole behind `#ifndef __linux__` for its MSWIN console and ConPTY code.
#![cfg(target_os = "linux")]

use core::ffi::{CStr, c_char, c_int, c_void};
use nvim_mod_event_rstream::{
    rstream_init, rstream_init_fd, rstream_may_close, rstream_start, rstream_start_inner,
    rstream_stop_inner,
};
use nvim_mod_event_stream::stream_may_close;
use nvim_sys::CallbackType::kCallbackNone;
use nvim_sys::ChannelPart::{
    kChannelPartAll, kChannelPartRpc, kChannelPartStderr, kChannelPartStdin, kChannelPartStdout,
};
use nvim_sys::ChannelStdinMode::kChannelStdinPipe;
use nvim_sys::ChannelStreamType::{
    kChannelStreamInternal, kChannelStreamProc, kChannelStreamSocket, kChannelStreamStderr,
    kChannelStreamStdio,
};
use nvim_sys::ObjectType::{
    kObjectTypeArray, kObjectTypeBoolean, kObjectTypeBuffer, kObjectTypeDict, kObjectTypeInteger,
    kObjectTypeString,
};
use nvim_sys::ProcType::kProcTypePty;
use nvim_sys::String as NvimString;
use nvim_sys::VarLockStatus::VAR_UNLOCKED;
use nvim_sys::VarType::{VAR_DICT, VAR_LIST, VAR_NUMBER, VAR_STRING};
use nvim_sys::auto_event::{EVENT_CHANCLOSE, EVENT_CHANOPEN};
use nvim_sys::{
    Arena, Array, Callback, CallbackReader, Channel, Dict, KeyValuePair, LibuvProc, Object, Proc,
    PtyProc, RStream, SocketWatcher, Stream, TerminalOptions, WBuffer, api_free_luaref,
    apply_autocmds, arena_array, arena_dict, arena_finish, arena_mem_free, buf_T, callback_call,
    callback_free, channels, curbuf, dict_T, dup2, e_invarg2, e_invchan, e_invstream,
    e_invstreamrpc, e_jobspawn, e_streamkey, embedded_mode, encode_list_write, exit_on_closed_chan,
    exiting, fcntl, freopen, ga_clear, ga_concat_len, ga_init, get_v_event, gettext, has_event,
    headless_mode, libuv_proc_init, list_T, main_loop, map_del_uint64_t_ptr_t,
    map_put_ref_uint64_t_ptr_t, mh_get_uint64_t, multiqueue_free, multiqueue_new_child,
    multiqueue_put_event, object_to_vim, on_print, os_write, proc_free, proc_spawn, proc_stop,
    pty_proc_close_master, pty_proc_init, pty_proc_resize, pty_proc_resume, pty_proc_tty_name,
    restore_v_event, rpc_close, rpc_free, rpc_init, rpc_start, save_v_event_T, semsg,
    server_owns_pipe_address, shell_free_argv, socket_connect, socket_watcher_accept, stderr,
    terminal_alloc, terminal_buf, terminal_close, terminal_destroy, terminal_receive,
    terminal_set_state, tv_clear, tv_dict_add_dict, tv_dict_add_list, tv_dict_find, tv_dict_free,
    tv_dict_set_keys_readonly, tv_list_alloc, tv_list_append_string, tv_list_unref, typval_T,
    ui_client_attach_to_restarted_server, ui_client_channel_id, uv_strerror, varnumber_T,
    wstream_init, wstream_init_fd, wstream_new_buffer, wstream_write, xcalloc, xfree, xmemdup,
    xstrdup,
};

/// `ChannelPart` in exported signatures (cbindgen.toml renames it back).
type ChannelPartT = nvim_sys::ChannelPart::Type;
/// `ChannelStreamType` in exported signatures.
type ChannelStreamTypeT = nvim_sys::ChannelStreamType::Type;
/// `ChannelStdinMode` in exported signatures.
type ChannelStdinModeT = nvim_sys::ChannelStdinMode::Type;
/// `event_T` in exported signatures.
type EventT = nvim_sys::auto_event::Type;

/// CHAN_STDIO, CHAN_STDERR (channel_defs.h)
const CHAN_STDIO: u64 = 1;
const CHAN_STDERR: u64 = 2;
/// MH_TOMBSTONE (map_defs.h)
const MH_TOMBSTONE: u32 = u32::MAX;
/// LUA_NOREF (lauxlib.h)
const LUA_NOREF: c_int = -2;
/// kListLenMayKnow (typval_defs.h)
const LIST_LEN_MAY_KNOW: isize = -3;
const STDIN_FILENO: c_int = 0;
const STDOUT_FILENO: c_int = 1;
const STDERR_FILENO: c_int = 2;

/// Whether the stdio channel was opened. Main thread only.
static mut DID_STDIO: bool = false;

/// next free id for a job or rpc channel
/// 1 is reserved for stdio channel
/// 2 is reserved for stderr channel
/// Main thread only.
static mut NEXT_CHAN_ID: u64 = CHAN_STDERR + 1;

fn next_chan_id() -> u64 {
    // SAFETY: main thread only (Q6).
    unsafe { (&raw const NEXT_CHAN_ID).read() }
}

fn set_next_chan_id(v: u64) {
    // SAFETY: main thread only (Q6).
    unsafe { (&raw mut NEXT_CHAN_ID).write(v) };
}

/// `_(s)`
///
/// # Safety
/// `s` is NUL-terminated.
unsafe fn tr(s: *const c_char) -> *const c_char {
    // SAFETY: caller contract.
    unsafe { gettext(s) }
}

/// A C error-message array as a pointer.
macro_rules! msg {
    ($e:ident) => {
        (&raw const $e).cast::<c_char>()
    };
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

/// map_foreach_value(&channels, chan, ...): the bounds are read again on
/// every round, as the C macro does.
fn for_each_channel(mut f: impl FnMut(*mut Channel)) {
    let map = &raw mut channels;
    let mut i = 0;
    // SAFETY: the global channel map; main thread only.
    while i < unsafe { (*map).set.h.n_keys } {
        // SAFETY: as above.
        let values = unsafe { (*map).values };
        // SAFETY: values[0..n_keys] are the map's values.
        f(unsafe { values.wrapping_add(i as usize).read() }.cast::<Channel>());
        i += 1;
    }
}

/// proc_is_stopped (event/proc.h)
fn proc_is_stopped(p: &Proc) -> bool {
    let exited = p.status >= 0;
    exited || p.stopped_time != 0
}

/// tv_list_ref (eval/typval.h): `list_T` stays opaque, so lv_refcount is
/// reached through its C offset.
///
/// # Safety
/// `l` is NULL or a valid list.
unsafe fn tv_list_ref(l: *mut list_T) {
    if l.is_null() {
        return;
    }
    let off = nvim_sys::nvim_list_offsets::NVIM_LIST_LV_REFCOUNT_OFFSET as usize;
    let rc = l.cast::<u8>().wrapping_add(off).cast::<c_int>();
    // SAFETY: caller contract; lv_refcount is an int at this offset.
    let n = unsafe { rc.read() };
    // SAFETY: as above.
    unsafe { rc.write(n + 1) };
}

/// callback_reader_set (channel.h)
fn callback_reader_set(reader: &CallbackReader) -> bool {
    reader.cb.type_ != kCallbackNone || !reader.self_.is_null()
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

/// multiqueue_put(q, handler, args...) (multiqueue.h).
///
/// # Safety
/// `q` is a valid queue; the args stay valid until the handler runs.
unsafe fn mq_put(
    q: *mut nvim_sys::MultiQueue,
    handler: nvim_sys::event::ArgvHandler,
    args: &[*mut c_void],
) {
    // SAFETY: Event is a nullable fn pointer and raw pointers: zero is valid.
    let mut ev: nvim_sys::Event = unsafe { core::mem::zeroed() };
    ev.handler = Some(handler);
    ev.argv[..args.len()].copy_from_slice(args);
    // SAFETY: caller contract.
    unsafe { multiqueue_put_event(q, ev) };
}

/// The main loop's event queue.
fn main_events() -> *mut nvim_sys::MultiQueue {
    // SAFETY: the main loop is initialized before channels; main thread only.
    unsafe { main_loop.events }
}

/// Teardown the module
#[unsafe(no_mangle)]
pub extern "C" fn channel_teardown() {
    for_each_channel(|chan| {
        // SAFETY: a live channel of the map.
        let id = unsafe { (*chan).id };
        // SAFETY: a NULL error out-param.
        unsafe { channel_close(id, kChannelPartAll, core::ptr::null_mut()) };
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn channel_free_all_mem() {
    for_each_channel(|chan| {
        // SAFETY: a live channel of the map; at exit.
        unsafe { channel_destroy(chan) };
    });
    // map_destroy(uint64_t, &channels)
    let map = &raw mut channels;
    // SAFETY: the global map's allocations; main thread only.
    let keys = unsafe { (*map).set.keys };
    // SAFETY: as above.
    unsafe { xfree(keys.cast::<c_void>()) };
    // SAFETY: as above.
    let hash = unsafe { (*map).set.h.hash };
    // SAFETY: as above.
    unsafe { xfree(hash.cast::<c_void>()) };
    // SAFETY: a field of a valid struct (address only).
    let set_p = unsafe { &raw mut (*map).set };
    // SAFETY: SET_INIT is all zero, a valid Set.
    let empty = unsafe { core::mem::zeroed() };
    // SAFETY: the global map's set.
    unsafe { set_p.write(empty) };
    // SAFETY: as above.
    let values = unsafe { (*map).values };
    // SAFETY: as above.
    unsafe { xfree(values.cast::<c_void>()) };
    // SAFETY: as above (XFREE_CLEAR).
    unsafe { (*map).values = core::ptr::null_mut() };

    // SAFETY: the global on_print callback.
    unsafe { callback_free(&raw mut on_print) };
}

/// Closes a channel
///
/// @param id The channel id
/// @return true if successful, false otherwise
///
/// # Safety
/// `error` is NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_close(
    id: u64,
    part: ChannelPartT,
    error: *mut *const c_char,
) -> bool {
    let mut dummy: *const c_char = core::ptr::null();
    let error = if error.is_null() {
        &raw mut dummy
    } else {
        error
    };
    let set_err = |e: *const c_char| {
        // SAFETY: a writable out-param.
        unsafe { error.write(e) };
    };

    let chan = find_channel(id);
    if chan.is_null() {
        if id < next_chan_id() {
            // allow double close, even though we can't say what parts was valid.
            return true;
        }
        set_err(msg!(e_invchan));
        return false;
    }

    // SAFETY: a live channel.
    let is_rpc = unsafe { (*chan).is_rpc };
    let mut close_main = false;
    if part == kChannelPartRpc || part == kChannelPartAll {
        close_main = true;
        if is_rpc {
            // SAFETY: a live rpc channel.
            unsafe { rpc_close(chan) };
        } else if part == kChannelPartRpc {
            set_err(msg!(e_invstream));
            return false;
        }
    } else if (part == kChannelPartStdin || part == kChannelPartStdout) && is_rpc {
        set_err(msg!(e_invstreamrpc));
        return false;
    }

    // SAFETY: as above.
    let st = unsafe { (*chan).streamtype };
    if st == kChannelStreamSocket {
        if !close_main {
            set_err(msg!(e_invstream));
            return false;
        }
        // SAFETY: the socket member is live.
        let s = unsafe { &raw mut (*chan).stream.socket };
        // SAFETY: a valid stream.
        unsafe { rstream_may_close(s) };
    } else if st == kChannelStreamProc {
        // SAFETY: the proc member is live.
        let proc_ = unsafe { &raw mut (*chan).stream.proc_ };
        if part == kChannelPartStdin || close_main {
            // SAFETY: a field of a valid struct (address only).
            let in_p = unsafe { &raw mut (*proc_).in_ };
            // SAFETY: the process's streams.
            unsafe { stream_may_close(in_p) };
        }
        if part == kChannelPartStdout || close_main {
            // SAFETY: a field of a valid struct (address only).
            let out_p = unsafe { &raw mut (*proc_).out };
            // SAFETY: as above.
            unsafe { rstream_may_close(out_p) };
        }
        if part == kChannelPartStderr || part == kChannelPartAll {
            // SAFETY: a field of a valid struct (address only).
            let err_p = unsafe { &raw mut (*proc_).err };
            // SAFETY: as above.
            unsafe { rstream_may_close(err_p) };
        }
        // SAFETY: as above.
        if unsafe { (*proc_).type_ } == kProcTypePty && part == kChannelPartAll {
            // SAFETY: a pty process.
            let pty = unsafe { &raw mut (*chan).stream.pty };
            // SAFETY: as above.
            unsafe { pty_proc_close_master(pty) };
        }
    } else if st == kChannelStreamStdio {
        if part == kChannelPartStdin || close_main {
            // SAFETY: the stdio member is live.
            let s = unsafe { &raw mut (*chan).stream.stdio.in_ };
            // SAFETY: a valid stream.
            unsafe { rstream_may_close(s) };
        }
        if part == kChannelPartStdout || close_main {
            // SAFETY: as above.
            let s = unsafe { &raw mut (*chan).stream.stdio.out };
            // SAFETY: a valid stream.
            unsafe { stream_may_close(s) };
        }
        if part == kChannelPartStderr {
            set_err(msg!(e_invstream));
            return false;
        }
    } else if st == kChannelStreamStderr {
        if part != kChannelPartAll && part != kChannelPartStderr {
            set_err(msg!(e_invstream));
            return false;
        }
        // SAFETY: the err member is live (address only).
        let err = unsafe { &raw mut (*chan).stream.err };
        // SAFETY: as above.
        if !unsafe { (*err).closed } {
            // SAFETY: as above.
            unsafe { (*err).closed = true };
            // Don't close on exit, in case late error messages
            // SAFETY: a C global, main thread only.
            if !unsafe { exiting } {
                // Don't close the file descriptor, as that may cause later writes to stderr
                // to go to an unrelated file. Redirect it to NUL or /dev/null instead.
                // SAFETY: libc's stderr stream.
                let f = unsafe { stderr };
                // SAFETY: NUL-terminated strings and a valid stream.
                unsafe { freopen(c"/dev/null".as_ptr(), c"w".as_ptr(), f) };
            }
            // SAFETY: a live channel.
            unsafe { channel_decref(chan) };
        }
    } else if st == kChannelStreamInternal {
        if !close_main {
            set_err(msg!(e_invstream));
            return false;
        }
        // SAFETY: as above.
        if unsafe { (*chan).term }.is_null() {
            // SAFETY: a live channel.
            unsafe { channel_decref(chan) };
        } else {
            // SAFETY: the internal member is live (address only).
            let internal = unsafe { &raw mut (*chan).stream.internal };
            // SAFETY: as above.
            let cb = unsafe { (*internal).cb };
            // SAFETY: a Lua reference (or LUA_NOREF).
            unsafe { api_free_luaref(cb) };
            // SAFETY: as above.
            unsafe { (*internal).cb = LUA_NOREF };
            // SAFETY: as above.
            unsafe { (*internal).closed = true };
            // SAFETY: a field of a valid struct (address only).
            let term_p = unsafe { &raw mut (*chan).term };
            // SAFETY: the channel's terminal.
            unsafe { terminal_close(term_p, 0) };
            // SAFETY: as above.
            unsafe { (*chan).exit_status = 0 };
        }
    }

    true
}

/// Initializes the module
#[unsafe(no_mangle)]
pub extern "C" fn channel_init() {
    channel_alloc(kChannelStreamStderr);
    // SAFETY: the main loop is initialized.
    unsafe { rpc_init() };
}

/// Allocates a channel.
///
/// Channel is allocated with refcount 1, which should be decreased
/// when the underlying stream closes.
#[unsafe(no_mangle)]
pub extern "C" fn channel_alloc(type_: ChannelStreamTypeT) -> *mut Channel {
    // SAFETY: xcalloc returns zeroed memory or exits.
    let chan = unsafe { xcalloc(1, core::mem::size_of::<Channel>()) }.cast::<Channel>();
    let id = if type_ == kChannelStreamStdio {
        CHAN_STDIO
    } else if type_ == kChannelStreamStderr {
        CHAN_STDERR
    } else {
        let id = next_chan_id();
        set_next_chan_id(id + 1);
        id
    };
    // SAFETY: a valid parent queue.
    let events = unsafe { multiqueue_new_child(main_events()) };
    // SAFETY: a fresh, zeroed channel.
    let c = unsafe { &mut *chan };
    c.id = id;
    c.events = events;
    c.refcount = 1;
    c.exit_status = -1;
    c.streamtype = type_;
    c.detach = type_ != kChannelStreamStdio;
    c.trust = true; // TODO(justinmk): default to false?
    debug_assert!(id <= i64::MAX as u64);
    // pmap_put(uint64_t)(&channels, id, chan)
    // SAFETY: the global channel map; main thread only.
    let slot = unsafe {
        map_put_ref_uint64_t_ptr_t(
            &raw mut channels,
            id,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
        )
    };
    // SAFETY: the map's value slot for `id`.
    unsafe { slot.write(chan.cast::<c_void>()) };
    chan
}

/// # Safety
/// `chan` is a live channel; `ext_source` is NULL or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_create_event(chan: *mut Channel, ext_source: *const c_char) {
    if cfg!(debug_assertions) {
        // SAFETY: caller contract.
        unsafe { log_new_channel(chan, ext_source) };
    }

    // SAFETY: caller contract.
    unsafe { channel_event(chan, EVENT_CHANOPEN) };
}

/// The NVIM_LOG_DEBUG part of channel_create_event.
///
/// # Safety
/// As channel_create_event.
unsafe fn log_new_channel(chan: *mut Channel, ext_source: *const c_char) {
    let source = if ext_source.is_null() {
        // TODO(bfredl): in a future improved traceback solution,
        // external events should be included.
        let iobuff = (&raw mut nvim_sys::IObuff).cast::<c_char>();
        // SAFETY: IObuff has IOSIZE bytes.
        unsafe { nvim_sys::eval_fmt_source_name_line(iobuff, nvim_sys::IOSIZE as usize) };
        iobuff.cast_const()
    } else {
        ext_source
    };

    // SAFETY: caller contract.
    let id = unsafe { (*chan).id };
    let mut arena = Arena {
        cur_blk: core::ptr::null_mut(),
        pos: 0,
        size: 0,
    };
    // SAFETY: a local arena.
    let info = unsafe { channel_info(id, &mut arena) };
    // SAFETY: an all-zero typval_T is TV_INITIAL_VALUE.
    let mut tv: typval_T = unsafe { core::mem::zeroed() };
    // TODO(bfredl): do the conversion in one step. Also would be nice
    // to pretty print top level dict in defined order
    // SAFETY: a valid dict object; a NULL error.
    unsafe { object_to_vim(dict_obj(info), &mut tv, core::ptr::null_mut()) };
    debug_assert!(tv.v_type == VAR_DICT);
    // SAFETY: a dict typval.
    let s = unsafe { nvim_sys::encode_tv2json(&mut tv, core::ptr::null_mut()) };
    // SAFETY: a NUL-terminated string.
    let src = unsafe { lossy(source) };
    // SAFETY: as above.
    let js = unsafe { lossy(s) };
    nvim_sys::ilog!("channel_create_event", "new channel {id} ({src}) : {js}");
    // SAFETY: allocated by encode_tv2json.
    unsafe { xfree(s.cast::<c_void>()) };
    // SAFETY: the local arena.
    let mem = unsafe { arena_finish(&mut arena) };
    // SAFETY: memory taken from the arena.
    unsafe { arena_mem_free(mem) };
}

/// Lossy text of a C string.
///
/// # Safety
/// `p` is NULL or NUL-terminated.
unsafe fn lossy(p: *const c_char) -> String {
    if p.is_null() {
        return "(null)".into();
    }
    // SAFETY: caller contract.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// # Safety
/// `chan` is a live channel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_incref(chan: *mut Channel) {
    // SAFETY: caller contract.
    unsafe { (*chan).refcount += 1 };
}

/// # Safety
/// `chan` is a live channel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_decref(chan: *mut Channel) {
    // SAFETY: caller contract.
    let c = unsafe { &mut *chan };
    if c.refcount == 1 && !c.did_close_event {
        c.did_close_event = true;
        // SAFETY: caller contract.
        unsafe { channel_event(chan, EVENT_CHANCLOSE) };
    }

    // SAFETY: caller contract (channel_event may have touched the channel).
    let c = unsafe { &mut *chan };
    c.refcount -= 1;
    if c.refcount == 0 {
        // delay free, so that libuv is done with the handles
        // SAFETY: the main queue; the event frees the channel.
        unsafe { mq_put(main_events(), free_channel_event, &[chan.cast::<c_void>()]) };
    }
}

/// # Safety
/// `reader` is a valid CallbackReader.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn callback_reader_free(reader: *mut CallbackReader) {
    // SAFETY: a field of a valid struct (address only).
    let cb_p = unsafe { &raw mut (*reader).cb };
    // SAFETY: caller contract.
    unsafe { callback_free(cb_p) };
    // SAFETY: a field of a valid struct (address only).
    let buffer_p = unsafe { &raw mut (*reader).buffer };
    // SAFETY: caller contract.
    unsafe { ga_clear(buffer_p) };
}

/// # Safety
/// `reader` is a valid CallbackReader; `type_` is a static NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn callback_reader_start(reader: *mut CallbackReader, type_: *const c_char) {
    let item = core::mem::size_of::<*mut c_char>() as c_int;
    // SAFETY: a field of a valid struct (address only).
    let buffer_p = unsafe { &raw mut (*reader).buffer };
    // SAFETY: caller contract.
    unsafe { ga_init(buffer_p, item, 32) };
    // SAFETY: caller contract.
    unsafe { (*reader).type_ = type_ };
}

/// # Safety
/// `chan` is a channel no longer in use.
unsafe fn channel_destroy(chan: *mut Channel) {
    // SAFETY: caller contract.
    if unsafe { (*chan).is_rpc } {
        // SAFETY: an rpc channel.
        unsafe { rpc_free(chan) };
    }

    // SAFETY: caller contract.
    if unsafe { (*chan).streamtype } == kChannelStreamProc {
        // SAFETY: the proc member is live.
        let p = unsafe { &raw mut (*chan).stream.proc_ };
        // SAFETY: as above.
        unsafe { proc_free(p) };
    }

    // SAFETY: a field of a valid struct (address only).
    let on_data_p = unsafe { &raw mut (*chan).on_data };
    // SAFETY: caller contract.
    unsafe { callback_reader_free(on_data_p) };
    // SAFETY: a field of a valid struct (address only).
    let on_stderr_p = unsafe { &raw mut (*chan).on_stderr };
    // SAFETY: caller contract.
    unsafe { callback_reader_free(on_stderr_p) };
    // SAFETY: a field of a valid struct (address only).
    let on_exit_p = unsafe { &raw mut (*chan).on_exit };
    // SAFETY: caller contract.
    unsafe { callback_free(on_exit_p) };

    // SAFETY: caller contract.
    let events = unsafe { (*chan).events };
    // SAFETY: the channel's queue.
    unsafe { multiqueue_free(events) };
    // SAFETY: caller contract.
    let addr = unsafe { (*chan).addr };
    // SAFETY: NULL or allocated.
    unsafe { xfree(addr.cast::<c_void>()) };
    // SAFETY: allocated by channel_alloc.
    unsafe { xfree(chan.cast::<c_void>()) };
}

unsafe extern "C" fn free_channel_event(argv: *mut *mut c_void) {
    // SAFETY: argv[0] is the channel given by channel_decref/channel_destroy_early.
    let chan = unsafe { argv.read() }.cast::<Channel>();
    // SAFETY: as above.
    let id = unsafe { (*chan).id };
    // SAFETY: the global channel map; main thread only.
    unsafe { map_del_uint64_t_ptr_t(&raw mut channels, id, core::ptr::null_mut()) };
    // SAFETY: the last reference is gone.
    unsafe { channel_destroy(chan) };
}

/// # Safety
/// `chan` was just allocated by channel_alloc and is not used afterwards.
unsafe fn channel_destroy_early(chan: *mut Channel) {
    let next = next_chan_id() - 1;
    set_next_chan_id(next);
    // SAFETY: caller contract.
    let c = unsafe { &mut *chan };
    if c.id != next {
        // SAFETY: no preconditions.
        unsafe { nvim_sys::abort() };
    }
    // SAFETY: the global channel map; main thread only.
    unsafe { map_del_uint64_t_ptr_t(&raw mut channels, c.id, core::ptr::null_mut()) };
    c.id = 0;

    c.refcount -= 1;
    if c.refcount != 0 {
        // SAFETY: no preconditions.
        unsafe { nvim_sys::abort() };
    }

    // uv will keep a reference to handles until next loop tick, so delay free
    // SAFETY: the main queue; the event frees the channel.
    unsafe { mq_put(main_events(), free_channel_event, &[chan.cast::<c_void>()]) };
}

unsafe extern "C" fn close_cb(_stream: *mut Stream, data: *mut c_void) {
    // SAFETY: the channel set as internal_data.
    unsafe { channel_decref(data.cast::<Channel>()) };
}

/// Starts a job and returns the associated channel
///
/// @param[in]  argv  Arguments vector specifying the command to run,
///                   NULL-terminated
/// @param[in]  exepath  The path to the executable. If NULL, use `argv[0]`.
/// @param[in]  on_stdout  Callback to read the job's stdout
/// @param[in]  on_stderr  Callback to read the job's stderr
/// @param[in]  on_exit  Callback to receive the job's exit status
/// @param[in]  pty  True if the job should run attached to a pty
/// @param[in]  rpc  True to communicate with the job using msgpack-rpc,
///                  `on_stdout` is ignored
/// @param[in]  detach  True if the job should not be killed when nvim exits,
///                     ignored if `pty` is true
/// @param[in]  stdin_mode  Stdin mode. Either kChannelStdinPipe to open a
///                         channel for stdin or kChannelStdinNull to leave
///                         stdin disconnected.
/// @param[in]  cwd  Initial working directory for the job.  Nvim's working
///                  directory if `cwd` is NULL
/// @param[in]  pty_width  Width of the pty, ignored if `pty` is false
/// @param[in]  pty_height  Height of the pty, ignored if `pty` is false
/// @param[in]  env  Nvim's configured environment is used if this is NULL,
///                  otherwise defines all environment variables
/// @param[out]  status_out  0 for invalid arguments, > 0 for the channel id,
///                          < 0 if the job can't start
///
/// @returns [allocated] channel
///
/// # Safety
/// `argv` is an allocated NULL-terminated vector (owned by the job from here);
/// the other pointers are NULL or valid as documented; `status_out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_job_start(
    argv: *mut *mut c_char,
    exepath: *const c_char,
    on_stdout: CallbackReader,
    on_stderr: CallbackReader,
    on_exit: Callback,
    pty: bool,
    rpc: bool,
    overlapped: bool,
    detach: bool,
    stdin_mode: ChannelStdinModeT,
    cwd: *const c_char,
    pty_width: u16,
    pty_height: u16,
    env: *mut dict_T,
    status_out: *mut varnumber_T,
) -> *mut Channel {
    let chan = channel_alloc(kChannelStreamProc);
    // SAFETY: a fresh channel.
    let c = unsafe { &mut *chan };
    c.on_data = on_stdout;
    c.on_stderr = on_stderr;
    c.on_exit = on_exit;

    let lp = &raw mut main_loop;
    if pty {
        if detach {
            // SAFETY: a NUL-terminated message.
            let fmt = unsafe { tr(msg!(e_invarg2)) };
            let detail = c"terminal/pty job cannot be detached";
            // SAFETY: a printf format with one NUL-terminated string.
            unsafe { semsg(fmt, detail.as_ptr()) };
            // SAFETY: caller contract.
            unsafe { shell_free_argv(argv) };
            if !env.is_null() {
                // SAFETY: caller contract.
                unsafe { tv_dict_free(env) };
            }
            // SAFETY: the fresh channel.
            unsafe { channel_destroy_early(chan) };
            // SAFETY: caller contract.
            unsafe { status_out.write(0) };
            return core::ptr::null_mut();
        }
        // SAFETY: the main loop; the channel is the process data.
        c.stream.pty = unsafe { pty_proc_init(lp, chan.cast::<c_void>()) };
        if pty_width > 0 {
            c.stream.pty.width = pty_width;
        }
        if pty_height > 0 {
            c.stream.pty.height = pty_height;
        }
    } else {
        // SAFETY: as above.
        let uv: LibuvProc = unsafe { libuv_proc_init(lp, chan.cast::<c_void>()) };
        c.stream.uv = uv;
    }

    // Both process kinds start with a Proc.
    let proc_: *mut Proc = &raw mut c.stream.proc_;
    // SAFETY: as above.
    let p = unsafe { &mut *proc_ };
    p.argv = argv;
    p.exepath = exepath;
    p.cb = Some(channel_proc_exit_cb);
    p.state_cb = Some(channel_proc_state_cb);
    p.events = c.events;
    p.detach = detach;
    p.cwd = cwd;
    p.env = env;
    p.overlapped = overlapped;

    // SAFETY: argv or exepath is set.
    let exe = unsafe { nvim_sys::event::proc_get_exepath(proc_) };
    // SAFETY: a NUL-terminated path.
    let cmd = unsafe { xstrdup(exe) };
    let (has_out, has_err);
    if p.type_ == kProcTypePty {
        has_out = true;
        has_err = false;
    } else {
        has_out = rpc || callback_reader_set(&c.on_data);
        has_err = callback_reader_set(&c.on_stderr);
        p.fwd_err = c.on_stderr.fwd_err;
    }

    let has_in = stdin_mode == kChannelStdinPipe;

    // SAFETY: a configured process.
    let status = unsafe { proc_spawn(proc_, has_in, has_out, has_err) };
    // SAFETY: as above (the spawn may have updated it).
    let p = unsafe { &mut *proc_ };
    if status != 0 {
        // SAFETY: a libuv error code.
        let e = unsafe { uv_strerror(status) };
        // SAFETY: a NUL-terminated message.
        let fmt = unsafe { tr(msg!(e_jobspawn)) };
        // SAFETY: a printf format with two strings.
        unsafe { semsg(fmt, e, cmd) };
        // SAFETY: allocated above.
        unsafe { xfree(cmd.cast::<c_void>()) };
        if !p.env.is_null() {
            // SAFETY: the job's env dict.
            unsafe { tv_dict_free(p.env) };
        }
        let st = p.status;
        // SAFETY: the fresh channel.
        unsafe { channel_destroy_early(chan) };
        // SAFETY: caller contract.
        unsafe { status_out.write(varnumber_T::from(st)) };
        return core::ptr::null_mut();
    }
    // SAFETY: allocated above.
    unsafe { xfree(cmd.cast::<c_void>()) };
    if !p.env.is_null() {
        // SAFETY: the job's env dict.
        unsafe { tv_dict_free(p.env) };
    }

    if has_in {
        // SAFETY: the process's stdin stream.
        unsafe { wstream_init(&raw mut p.in_, 0) };
    }
    if has_out {
        // SAFETY: the process's stdout stream.
        unsafe { rstream_init(&raw mut p.out) };
    }

    // From here the channel is reached through `chan` only (rpc_start and the
    // streams write to it).
    // SAFETY: a field of a valid struct (address only).
    let on_data_p = unsafe { &raw mut (*chan).on_data };
    // SAFETY: a field of a valid struct (address only).
    let on_stderr_p = unsafe { &raw mut (*chan).on_stderr };
    let (on_data, on_stderr) = (on_data_p, on_stderr_p);
    if rpc {
        // the rpc takes over the in and out streams
        // SAFETY: a live channel.
        unsafe { rpc_start(chan) };
    } else if has_out {
        // SAFETY: the channel's reader.
        unsafe { callback_reader_start(on_data, c"stdout".as_ptr()) };
        // SAFETY: the process's stdout stream (address only).
        let out = unsafe { &raw mut (*proc_).out };
        // SAFETY: the stdout stream; the channel outlives it.
        unsafe { rstream_start(out, Some(on_channel_data), chan.cast::<c_void>()) };
    }

    if has_err {
        // SAFETY: as above.
        unsafe { callback_reader_start(on_stderr, c"stderr".as_ptr()) };
        // SAFETY: a field of a valid struct (address only).
        let err_p = unsafe { &raw mut (*proc_).err };
        // SAFETY: the stderr stream.
        unsafe { rstream_init(err_p) };
        // SAFETY: as above.
        unsafe { rstream_start(err_p, Some(on_job_stderr), chan.cast::<c_void>()) };
    }

    // SAFETY: a live channel.
    let id = unsafe { (*chan).id };
    // SAFETY: caller contract.
    unsafe { status_out.write(id as varnumber_T) };
    chan
}

/// # Safety
/// `address` is NUL-terminated; `error` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_connect(
    tcp: bool,
    address: *const c_char,
    rpc: bool,
    trust: bool,
    on_output: CallbackReader,
    timeout: c_int,
    error: *mut *const c_char,
) -> u64 {
    let channel;

    // SAFETY: caller contract.
    if !tcp && rpc && unsafe { server_owns_pipe_address(address) } {
        // Create a loopback channel. This avoids deadlock if nvim connects to
        // its own named pipe.
        channel = channel_alloc(kChannelStreamInternal);
        // SAFETY: a fresh channel; the internal member (address only).
        let internal = unsafe { &raw mut (*channel).stream.internal };
        // SAFETY: as above.
        unsafe { (*internal).cb = LUA_NOREF };
        // SAFETY: as above.
        unsafe { rpc_start(channel) };
    } else {
        channel = channel_alloc(kChannelStreamSocket);
        // SAFETY: a fresh channel; the socket member.
        let sock = unsafe { &raw mut (*channel).stream.socket };
        // SAFETY: the main loop; caller contract.
        if !unsafe { socket_connect(&raw mut main_loop, sock, tcp, address, timeout, error) } {
            // Don't use channel_destroy_early() as new channels may have been allocated
            // by channel_from_connection() while polling for uv events.
            // SAFETY: as above.
            unsafe { channel_decref(channel) };
            return 0;
        }

        // SAFETY: a connected socket stream.
        let s = unsafe { &raw mut (*sock).s };
        // SAFETY: as above.
        unsafe { (*s).internal_close_cb = Some(close_cb) };
        // SAFETY: as above.
        unsafe { (*s).internal_data = channel.cast::<c_void>() };
        // SAFETY: as above.
        unsafe { wstream_init(s, 0) };
        // SAFETY: as above.
        unsafe { rstream_init(sock) };

        if rpc {
            // SAFETY: a live channel.
            unsafe { rpc_start(channel) };
        } else {
            // SAFETY: a live channel.
            let on_data = unsafe { &raw mut (*channel).on_data };
            // SAFETY: as above.
            unsafe { on_data.write(on_output) };
            // SAFETY: as above.
            unsafe { callback_reader_start(on_data, c"data".as_ptr()) };
            // SAFETY: the socket stream; the channel outlives it.
            unsafe { rstream_start(sock, Some(on_channel_data), channel.cast::<c_void>()) };
        }
    }

    // end:
    // SAFETY: a live channel.
    unsafe { (*channel).trust = trust };
    // SAFETY: as above; a NUL-terminated address.
    unsafe { channel_create_event(channel, address) };
    // SAFETY: as above.
    unsafe { (*channel).id }
}

/// Creates an RPC channel from a tcp/pipe socket connection
///
/// @param watcher The SocketWatcher ready to accept the connection
///
/// # Safety
/// `watcher` is a valid listening SocketWatcher.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_from_connection(watcher: *mut SocketWatcher) {
    let channel = channel_alloc(kChannelStreamSocket);
    // SAFETY: a fresh channel; the socket member.
    let sock = unsafe { &raw mut (*channel).stream.socket };
    // SAFETY: caller contract.
    let result = unsafe { socket_watcher_accept(watcher, sock) };
    if result != 0 {
        // SAFETY: a libuv error code.
        let e = unsafe { uv_strerror(result) };
        // SAFETY: a NUL-terminated message.
        let e = unsafe { lossy(e) };
        nvim_sys::elog!(
            "channel_from_connection",
            "Failed to accept connection: {e}"
        );
        // SAFETY: the fresh channel.
        unsafe { channel_destroy_early(channel) };
        return;
    }
    // SAFETY: an accepted socket stream.
    let s = unsafe { &raw mut (*sock).s };
    // SAFETY: as above.
    unsafe { (*s).internal_close_cb = Some(close_cb) };
    // SAFETY: as above.
    unsafe { (*s).internal_data = channel.cast::<c_void>() };
    // SAFETY: as above.
    unsafe { wstream_init(s, 0) };
    // SAFETY: as above.
    unsafe { rstream_init(sock) };
    // SAFETY: a live channel.
    unsafe { rpc_start(channel) };
    // SAFETY: caller contract.
    let addr = unsafe { (*watcher).addr.as_ptr() };
    // SAFETY: a live channel; the watcher's NUL-terminated address.
    unsafe { channel_create_event(channel, addr) };
}

/// Creates an API channel from stdin/stdout. Used when embedding Nvim.
///
/// # Safety
/// `error` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_from_stdio(
    rpc: bool,
    on_output: CallbackReader,
    error: *mut *const c_char,
) -> u64 {
    // SAFETY: C globals, main thread only.
    let (headless, embedded) = (unsafe { headless_mode }, unsafe { embedded_mode });
    if !headless && !embedded {
        // SAFETY: a NUL-terminated message.
        let m = unsafe { tr(c"can only be opened in headless mode".as_ptr()) };
        // SAFETY: caller contract.
        unsafe { error.write(m) };
        return 0;
    }

    // SAFETY: main thread only (Q6).
    if unsafe { (&raw const DID_STDIO).read() } {
        // SAFETY: a NUL-terminated message.
        let m = unsafe { tr(c"channel was already open".as_ptr()) };
        // SAFETY: caller contract.
        unsafe { error.write(m) };
        return 0;
    }
    // SAFETY: as above.
    unsafe { (&raw mut DID_STDIO).write(true) };

    let channel = channel_alloc(kChannelStreamStdio);

    let mut stdin_dup_fd = STDIN_FILENO;
    let mut stdout_dup_fd = STDOUT_FILENO;
    if embedded {
        // Redirect stdout/stdin (the UI channel) to stderr. Use fnctl(F_DUPFD_CLOEXEC) instead of dup()
        // to prevent child processes from inheriting the file descriptors, which are used by UIs to
        // detect when Nvim exits.
        let cmd = nvim_sys::F_DUPFD_CLOEXEC as c_int;
        // SAFETY: standard fds.
        stdin_dup_fd = unsafe { fcntl(STDIN_FILENO, cmd, STDERR_FILENO + 1) };
        // SAFETY: as above.
        stdout_dup_fd = unsafe { fcntl(STDOUT_FILENO, cmd, STDERR_FILENO + 1) };
        // SAFETY: as above.
        unsafe { dup2(STDERR_FILENO, STDOUT_FILENO) };
        // SAFETY: as above.
        unsafe { dup2(STDERR_FILENO, STDIN_FILENO) };
    }
    // SAFETY: a fresh channel; the stdio member.
    let stdio = unsafe { &raw mut (*channel).stream.stdio };
    // SAFETY: a field of a valid struct (address only).
    let in_p = unsafe { &raw mut (*stdio).in_ };
    // SAFETY: the main loop; valid fds.
    unsafe { rstream_init_fd(&raw mut main_loop, in_p, stdin_dup_fd) };
    // SAFETY: a field of a valid struct (address only).
    let out_p = unsafe { &raw mut (*stdio).out };
    // SAFETY: as above.
    unsafe { wstream_init_fd(&raw mut main_loop, out_p, stdout_dup_fd, 0) };

    if rpc {
        // SAFETY: a live channel.
        unsafe { rpc_start(channel) };
    } else {
        // SAFETY: a live channel.
        let on_data = unsafe { &raw mut (*channel).on_data };
        // SAFETY: as above.
        unsafe { on_data.write(on_output) };
        // SAFETY: as above.
        unsafe { callback_reader_start(on_data, c"stdin".as_ptr()) };
        // SAFETY: the stdin stream; the channel outlives it.
        let ins = unsafe { &raw mut (*stdio).in_ };
        // SAFETY: as above.
        unsafe { rstream_start(ins, Some(on_channel_data), channel.cast::<c_void>()) };
    }

    // SAFETY: a live channel.
    unsafe { (*channel).id }
}

/// @param data will be consumed
///
/// # Safety
/// `data` has `len` bytes (allocated if `data_owned`); `error` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_send(
    id: u64,
    data: *mut c_char,
    len: usize,
    data_owned: bool,
    error: *mut *const c_char,
) -> usize {
    let chan = find_channel(id);
    let mut written = 0;
    // The C code's `goto retfree` paths: set the error (if any) and stop.
    let fail = |e: Option<&CStr>| {
        if let Some(e) = e {
            // SAFETY: a NUL-terminated message.
            let m = unsafe { tr(e.as_ptr()) };
            // SAFETY: caller contract.
            unsafe { error.write(m) };
        }
    };

    'retfree: {
        if chan.is_null() {
            // SAFETY: a NUL-terminated message.
            let m = unsafe { tr(msg!(e_invchan)) };
            // SAFETY: caller contract.
            unsafe { error.write(m) };
            break 'retfree;
        }

        // SAFETY: a live channel.
        let st = unsafe { (*chan).streamtype };
        if st == kChannelStreamStderr {
            // SAFETY: the err member is live (address only).
            let err = unsafe { &raw const (*chan).stream.err };
            // SAFETY: as above.
            if unsafe { (*err).closed } {
                fail(Some(c"Can't send data to closed stream"));
                break 'retfree;
            }
            // unbuffered write
            // SAFETY: caller contract.
            let wres = unsafe { os_write(STDERR_FILENO, data, len, false) };
            if wres >= 0 {
                written = wres as usize;
            }
            break 'retfree;
        }

        if st == kChannelStreamInternal {
            // SAFETY: a live channel.
            if unsafe { (*chan).is_rpc } {
                fail(Some(c"Can't send raw data to rpc channel"));
                break 'retfree;
            }
            // SAFETY: as above.
            let term = unsafe { (*chan).term };
            // SAFETY: the internal member is live (address only).
            let internal = unsafe { &raw const (*chan).stream.internal };
            // SAFETY: as above.
            if term.is_null() || unsafe { (*internal).closed } {
                fail(Some(c"Can't send data to closed stream"));
                break 'retfree;
            }
            // SAFETY: the channel's terminal; caller contract.
            unsafe { terminal_receive(term, data, len) };
            written = len;
            break 'retfree;
        }

        // SAFETY: a stream channel.
        let inp = unsafe { channel_instream(chan) };
        // SAFETY: as above.
        if unsafe { (*inp).closed } {
            fail(Some(c"Can't send data to closed stream"));
            break 'retfree;
        }

        // SAFETY: a live channel.
        if unsafe { (*chan).is_rpc } {
            fail(Some(c"Can't send raw data to rpc channel"));
            break 'retfree;
        }

        // write can be delayed indefinitely, so always use an allocated buffer
        let owned = if data_owned {
            data
        } else {
            // SAFETY: caller contract.
            unsafe { xmemdup(data.cast::<c_void>(), len) }.cast::<c_char>()
        };
        // SAFETY: an allocated buffer of `len` bytes, freed by xfree.
        let buf = unsafe { wstream_new_buffer(owned, len, 1, Some(xfree)) };
        // SAFETY: a writable stream.
        return if unsafe { wstream_write(inp, buf) } == 0 {
            len
        } else {
            0
        };
    }

    // retfree:
    if data_owned {
        // SAFETY: caller contract.
        unsafe { xfree(data.cast::<c_void>()) };
    }
    written
}

/// Convert binary byte array to a readfile()-style list
///
/// @param[in]  buf  Array to convert.
/// @param[in]  len  Array length.
///
/// @return [allocated] Converted list.
///
/// # Safety
/// `buf` has `len` bytes.
unsafe fn buffer_to_tv_list(buf: *const c_char, len: usize) -> *mut list_T {
    // SAFETY: no preconditions.
    let l = unsafe { tv_list_alloc(LIST_LEN_MAY_KNOW) };
    // Empty buffer should be represented by [''], encode_list_write() thinks
    // empty list is fine for the case.
    // SAFETY: a fresh list; an empty string.
    unsafe { tv_list_append_string(l, c"".as_ptr(), 0) };
    if len > 0 {
        // SAFETY: caller contract.
        unsafe { encode_list_write(l.cast::<c_void>(), buf, len) };
    }
    l
}

/// # Safety
/// `data` is the channel given to rstream_start; `buf` has `count` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn on_channel_data(
    stream: *mut RStream,
    buf: *const c_char,
    count: usize,
    data: *mut c_void,
    eof: bool,
) -> usize {
    let chan = data.cast::<Channel>();
    // SAFETY: caller contract.
    let reader = unsafe { &raw mut (*chan).on_data };
    // SAFETY: as above.
    let consumed = unsafe { on_channel_output(stream, chan, buf, count, eof, reader) };
    // SAFETY: as above.
    if eof && unsafe { (*chan).streamtype } == kChannelStreamSocket {
        // Peer stopped sending (half-close not supported), close the channel (like receive_msgpack()).
        // Other streams stay open on read-side EOF: a job may read stdin, stdio stdout is writable.
        // SAFETY: as above.
        let id = unsafe { (*chan).id };
        // SAFETY: a NULL error out-param.
        unsafe { channel_close(id, kChannelPartAll, core::ptr::null_mut()) };
    }
    consumed
}

/// # Safety
/// As on_channel_data.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn on_job_stderr(
    stream: *mut RStream,
    buf: *const c_char,
    count: usize,
    data: *mut c_void,
    eof: bool,
) -> usize {
    let chan = data.cast::<Channel>();
    // SAFETY: caller contract.
    let reader = unsafe { &raw mut (*chan).on_stderr };
    // SAFETY: as above.
    unsafe { on_channel_output(stream, chan, buf, count, eof, reader) }
}

/// # Safety
/// `chan` is a live channel and `reader` one of its readers; `buf` has `count` bytes.
unsafe fn on_channel_output(
    _stream: *mut RStream,
    chan: *mut Channel,
    buf: *const c_char,
    count: usize,
    eof: bool,
    reader: *mut CallbackReader,
) -> usize {
    // SAFETY: caller contract.
    let term = unsafe { (*chan).term };
    if !term.is_null() {
        // SAFETY: the channel's terminal; caller contract.
        unsafe { terminal_receive(term, buf, count) };
    }

    if eof {
        // SAFETY: caller contract.
        unsafe { (*reader).eof = true };
    }

    // SAFETY: caller contract.
    if callback_reader_set(unsafe { &*reader }) {
        // SAFETY: a field of a valid struct (address only).
        let buffer_p = unsafe { &raw mut (*reader).buffer };
        // SAFETY: the reader's buffer; caller contract.
        unsafe { ga_concat_len(buffer_p, buf, count) };
        // SAFETY: a live channel.
        unsafe { schedule_channel_event(chan) };
    }

    count
}

/// schedule the necessary callbacks to be invoked as a deferred event
///
/// # Safety
/// `chan` is a live channel.
unsafe fn schedule_channel_event(chan: *mut Channel) {
    // SAFETY: caller contract.
    let c = unsafe { &mut *chan };
    if !c.callback_scheduled {
        if !c.callback_busy {
            // SAFETY: the channel's queue; the event holds a ref.
            unsafe { mq_put(c.events, on_channel_event, &[chan.cast::<c_void>()]) };
            // SAFETY: as above.
            unsafe { channel_incref(chan) };
        }
        // SAFETY: as above.
        unsafe { (*chan).callback_scheduled = true };
    }
}

unsafe extern "C" fn on_channel_event(args: *mut *mut c_void) {
    // SAFETY: args[0] is the channel given by schedule_channel_event.
    let chan = unsafe { args.read() }.cast::<Channel>();

    // SAFETY: the event holds a ref.
    unsafe { (*chan).callback_busy = true };
    // SAFETY: as above.
    unsafe { (*chan).callback_scheduled = false };

    // SAFETY: as above.
    let exit_status = unsafe { (*chan).exit_status };
    // SAFETY: a field of a valid struct (address only).
    let on_data_p = unsafe { &raw mut (*chan).on_data };
    // SAFETY: as above.
    unsafe { channel_reader_callbacks(chan, on_data_p) };
    // SAFETY: a field of a valid struct (address only).
    let on_stderr_p = unsafe { &raw mut (*chan).on_stderr };
    // SAFETY: as above.
    unsafe { channel_reader_callbacks(chan, on_stderr_p) };
    if exit_status > -1 {
        // SAFETY: as above.
        unsafe { channel_callback_call(chan, core::ptr::null_mut()) };
        // SAFETY: as above.
        unsafe { (*chan).exit_status = -1 };
    }

    // SAFETY: as above.
    unsafe { (*chan).callback_busy = false };
    // SAFETY: as above.
    if unsafe { (*chan).callback_scheduled } {
        // further callback was deferred to avoid recursion.
        // SAFETY: as above.
        let events = unsafe { (*chan).events };
        // SAFETY: the channel's queue; the event holds a ref.
        unsafe { mq_put(events, on_channel_event, &[chan.cast::<c_void>()]) };
        // SAFETY: as above.
        unsafe { channel_incref(chan) };
    }

    // SAFETY: the ref of this event.
    unsafe { channel_decref(chan) };
}

/// # Safety
/// `chan` is a live channel and `reader` one of its readers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_reader_callbacks(chan: *mut Channel, reader: *mut CallbackReader) {
    // SAFETY: caller contract.
    let r = unsafe { &mut *reader };
    if r.buffered {
        if r.eof {
            if r.self_.is_null() {
                // SAFETY: caller contract.
                unsafe { channel_callback_call(chan, reader) };
            } else {
                // SAFETY: the reader's dict; a NUL-terminated key.
                if unsafe { tv_dict_find(r.self_, r.type_, -1) }.is_null() {
                    // SAFETY: the reader's buffer.
                    let data = unsafe {
                        buffer_to_tv_list(
                            r.buffer.ga_data.cast::<c_char>(),
                            r.buffer.ga_len as usize,
                        )
                    };
                    // SAFETY: a NUL-terminated key.
                    let klen = unsafe { CStr::from_ptr(r.type_) }.count_bytes();
                    // SAFETY: the reader's dict takes the list.
                    unsafe { tv_dict_add_list(r.self_, r.type_, klen, data) };
                } else {
                    // SAFETY: caller contract.
                    let id = unsafe { (*chan).id };
                    // SAFETY: a NUL-terminated message.
                    let fmt = unsafe { tr(msg!(e_streamkey)) };
                    // SAFETY: a printf format with a string and a uint64_t.
                    unsafe { semsg(fmt, r.type_, id) };
                }
            }
            // SAFETY: caller contract (the callback may have run).
            unsafe { (*reader).eof = false };
        }
    } else {
        let is_eof = r.eof;
        if r.buffer.ga_len > 0 {
            // SAFETY: caller contract.
            unsafe { channel_callback_call(chan, reader) };
        }
        // if the stream reached eof, invoke extra callback with no data
        if is_eof {
            // SAFETY: caller contract.
            unsafe { channel_callback_call(chan, reader) };
            // SAFETY: as above.
            unsafe { (*reader).eof = false };
        }
    }
}

unsafe extern "C" fn channel_proc_exit_cb(proc_: *mut Proc, status: c_int, data: *mut c_void) {
    let chan = data.cast::<Channel>();
    // SAFETY: the process's channel.
    if !unsafe { (*chan).term }.is_null() {
        // SAFETY: a field of a valid struct (address only).
        let term_p = unsafe { &raw mut (*chan).term };
        // SAFETY: as above.
        unsafe { terminal_close(term_p, status) };
    }

    // TODO(justinmk): figure out why rpc_close sometimes(??) isn't called.
    // Theories:
    // - EOF not received in receive_msgpack, then doesn't call chan_close_on_err().
    // - proc_close_handles not tickled by ui_client.c's LOOP_PROCESS_EVENTS?
    // SAFETY: as above.
    let id = unsafe { (*chan).id };
    // SAFETY: C globals, main thread only.
    if !unsafe { exiting } && unsafe { ui_client_channel_id } == id {
        // rpc_close_event() could handle this in principle also for processes, but
        // sometimes it gets called later than this, and we do care about the exit status
        // SAFETY: the exiting process.
        let pstatus = unsafe { (*proc_).status };
        // SAFETY: no preconditions.
        unsafe { ui_client_attach_to_restarted_server(pstatus != 0) };
        // SAFETY: as above.
        if unsafe { ui_client_channel_id } == id {
            // If the current embedded server has exited and no new server is started,
            // the client should exit with the same status.
            // SAFETY: no preconditions.
            unsafe { exit_on_closed_chan(status) };
        }
    }

    // If process did not exit, we only closed the handle of a detached process.
    let exited = status >= 0;
    // SAFETY: as above.
    if exited && unsafe { (*chan).on_exit.type_ } != kCallbackNone {
        // SAFETY: a live channel.
        unsafe { schedule_channel_event(chan) };
    }
    if exited {
        // SAFETY: as above.
        unsafe { (*chan).exit_status = status };
    }

    // SAFETY: the process's ref.
    unsafe { channel_decref(chan) };
}

unsafe extern "C" fn channel_proc_state_cb(_proc: *mut Proc, suspended: bool, data: *mut c_void) {
    let chan = data.cast::<Channel>();
    // SAFETY: the process's channel.
    let term = unsafe { (*chan).term };
    if !term.is_null() {
        // SAFETY: the channel's terminal.
        unsafe { terminal_set_state(term, suspended) };
    }
}

/// # Safety
/// `chan` is a live channel; `reader` is NULL (exit callback) or one of its readers.
unsafe fn channel_callback_call(chan: *mut Channel, reader: *mut CallbackReader) {
    let cb: *mut Callback;
    // SAFETY: all-zero typvals are valid (VAR_UNKNOWN).
    let mut argv: [typval_T; 4] = unsafe { core::mem::zeroed() };

    argv[0].v_type = VAR_NUMBER;
    argv[0].v_lock = VAR_UNLOCKED;
    // SAFETY: caller contract.
    argv[0].vval.v_number = unsafe { (*chan).id } as varnumber_T;

    if reader.is_null() {
        argv[1].v_type = VAR_NUMBER;
        argv[1].v_lock = VAR_UNLOCKED;
        // SAFETY: caller contract.
        argv[1].vval.v_number = varnumber_T::from(unsafe { (*chan).exit_status });
        // SAFETY: caller contract.
        cb = unsafe { &raw mut (*chan).on_exit };
        argv[2].vval.v_string = c"exit".as_ptr().cast_mut();
    } else {
        // SAFETY: caller contract.
        let r = unsafe { &mut *reader };
        argv[1].v_type = VAR_LIST;
        argv[1].v_lock = VAR_UNLOCKED;
        // SAFETY: the reader's buffer.
        let l = unsafe {
            buffer_to_tv_list(r.buffer.ga_data.cast::<c_char>(), r.buffer.ga_len as usize)
        };
        argv[1].vval.v_list = l;
        // SAFETY: a fresh list.
        unsafe { tv_list_ref(l) };
        // SAFETY: the reader's buffer.
        unsafe { ga_clear(&raw mut r.buffer) };
        cb = &raw mut r.cb;
        argv[2].vval.v_string = r.type_.cast_mut();
    }

    argv[2].v_type = VAR_STRING;
    argv[2].v_lock = VAR_UNLOCKED;

    // SAFETY: TV_INITIAL_VALUE is all zero.
    let mut rettv: typval_T = unsafe { core::mem::zeroed() };
    // SAFETY: a valid callback with three arguments.
    unsafe { callback_call(cb, 3, argv.as_mut_ptr(), &mut rettv) };
    // SAFETY: the callback's result.
    unsafe { tv_clear(&mut rettv) };

    if !reader.is_null() {
        // SAFETY: a list typval.
        let l = unsafe { argv[1].vval.v_list };
        // SAFETY: the list made above.
        unsafe { tv_list_unref(l) };
    }
}

/// Allocate terminal for channel
///
/// Channel `chan` is assumed to be an open pty channel,
/// and `buf` is assumed to be a new, unmodified buffer.
///
/// # Safety
/// As documented.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_terminal_alloc(buf: *mut buf_T, chan: *mut Channel) {
    // SAFETY: caller contract (a pty channel; address only).
    let pty = unsafe { &raw const (*chan).stream.pty };
    // SAFETY: as above.
    let width = unsafe { (*pty).width };
    // SAFETY: as above.
    let height = unsafe { (*pty).height };
    let topts = TerminalOptions {
        data: chan.cast::<c_void>(),
        width,
        height,
        read_pause_cb: Some(term_read_pause),
        write_cb: Some(term_write),
        resize_cb: Some(term_resize),
        resume_cb: Some(term_resume),
        close_cb: Some(term_close),
        force_crlf: false,
    };
    let off = nvim_sys::nvim_field_offsets::NVIM_BUF_B_P_CHANNEL_OFFSET as usize;
    // SAFETY: caller contract.
    let id = unsafe { (*chan).id };
    // SAFETY: 'channel' option of a valid buffer, at its C offset.
    unsafe {
        buf.cast::<u8>()
            .wrapping_add(off)
            .cast::<nvim_sys::OptInt>()
            .write(id as nvim_sys::OptInt)
    };
    // SAFETY: caller contract.
    unsafe { channel_incref(chan) };
    // SAFETY: a new buffer and options for this channel.
    let term = unsafe { terminal_alloc(buf, topts) };
    // SAFETY: caller contract.
    unsafe { (*chan).term = term };
}

unsafe extern "C" fn term_read_pause(pause: bool, data: *mut c_void) {
    let chan = data.cast::<Channel>();
    // SAFETY: the terminal's pty channel.
    let out = unsafe { &raw mut (*chan).stream.proc_.out };
    // SAFETY: as above.
    if unsafe { (*out).s.closed } {
        return;
    }
    if pause {
        // SAFETY: the stdout stream.
        unsafe { rstream_stop_inner(out) };
    } else {
        // SAFETY: as above.
        unsafe { rstream_start_inner(out) };
    }
}

unsafe extern "C" fn term_write(buf: *const c_char, size: usize, data: *mut c_void) {
    let chan = data.cast::<Channel>();
    // SAFETY: the terminal's pty channel.
    let inp = unsafe { &raw mut (*chan).stream.proc_.in_ };
    // SAFETY: as above.
    if unsafe { (*inp).closed } {
        // If the backing stream was closed abruptly, there may be write events
        // ahead of the terminal close event. Just ignore the writes.
        nvim_sys::ilog!("term_write", "write failed: stream is closed");
        return;
    }
    // SAFETY: `buf` has `size` bytes.
    let copy = unsafe { xmemdup(buf.cast::<c_void>(), size) }.cast::<c_char>();
    // SAFETY: an allocated buffer freed by xfree.
    let wbuf: *mut WBuffer = unsafe { wstream_new_buffer(copy, size, 1, Some(xfree)) };
    // SAFETY: the stdin stream.
    unsafe { wstream_write(inp, wbuf) };
}

unsafe extern "C" fn term_resize(width: u16, height: u16, data: *mut c_void) {
    let chan = data.cast::<Channel>();
    // SAFETY: the terminal's pty channel.
    let pty: *mut PtyProc = unsafe { &raw mut (*chan).stream.pty };
    // SAFETY: as above.
    unsafe { pty_proc_resize(pty, width, height) };
}

unsafe extern "C" fn term_resume(data: *mut c_void) {
    let chan = data.cast::<Channel>();
    // SAFETY: the terminal's pty channel.
    let pty = unsafe { &raw mut (*chan).stream.pty };
    // SAFETY: as above.
    unsafe { pty_proc_resume(pty) };
}

unsafe extern "C" fn term_delayed_free(argv: *mut *mut c_void) {
    // SAFETY: argv[0] is the channel given by term_close.
    let chan = unsafe { argv.read() }.cast::<Channel>();
    // SAFETY: the pty channel.
    let p = unsafe { &raw mut (*chan).stream.proc_ };
    // SAFETY: as above.
    let pending = unsafe { (*p).in_.pending_reqs } != 0
        // SAFETY: as above.
        || unsafe { (*p).out.s.pending_reqs } != 0;
    if pending {
        // SAFETY: as above.
        let events = unsafe { (*chan).events };
        // SAFETY: the channel's queue.
        unsafe { mq_put(events, term_delayed_free, &[chan.cast::<c_void>()]) };
        return;
    }

    // SAFETY: as above.
    if !unsafe { (*chan).term }.is_null() {
        // SAFETY: a field of a valid struct (address only).
        let term_p = unsafe { &raw mut (*chan).term };
        // SAFETY: the channel's terminal.
        unsafe { terminal_destroy(term_p) };
    }
    // SAFETY: the terminal's ref.
    unsafe { channel_decref(chan) };
}

unsafe extern "C" fn term_close(data: *mut c_void) {
    let chan = data.cast::<Channel>();
    // SAFETY: the terminal's pty channel.
    let p = unsafe { &raw mut (*chan).stream.proc_ };
    // SAFETY: as above.
    unsafe { proc_stop(p) };
    // SAFETY: as above.
    let events = unsafe { (*chan).events };
    // SAFETY: the channel's queue.
    unsafe { mq_put(events, term_delayed_free, &[data]) };
}

/// # Safety
/// `chan` is a live channel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_event(chan: *mut Channel, event: EventT) {
    // SAFETY: no preconditions.
    if unsafe { has_event(event) } {
        // SAFETY: caller contract.
        unsafe { channel_incref(chan) };
        let ev = event as isize as *mut c_void;
        // SAFETY: the main queue; the event holds a ref.
        unsafe { mq_put(main_events(), set_info_event, &[chan.cast::<c_void>(), ev]) };
    }
}

unsafe extern "C" fn set_info_event(argv: *mut *mut c_void) {
    // SAFETY: argv holds the channel and event given by channel_event.
    let chan = unsafe { argv.read() }.cast::<Channel>();
    // SAFETY: as above.
    let event = unsafe { argv.wrapping_add(1).read() } as isize as EventT;

    // SAFETY: an all-zero save_v_event_T is what get_v_event fills.
    let mut save_v_event: save_v_event_T = unsafe { core::mem::zeroed() };
    // SAFETY: a writable save area.
    let dict = unsafe { get_v_event(&mut save_v_event) };
    let mut arena = Arena {
        cur_blk: core::ptr::null_mut(),
        pos: 0,
        size: 0,
    };
    // SAFETY: the event holds a ref.
    let id = unsafe { (*chan).id };
    // SAFETY: a local arena.
    let info = unsafe { channel_info(id, &mut arena) };
    // SAFETY: an all-zero typval is valid; object_to_vim fills it.
    let mut retval: typval_T = unsafe { core::mem::zeroed() };
    // SAFETY: a valid dict object; a NULL error.
    unsafe { object_to_vim(dict_obj(info), &mut retval, core::ptr::null_mut()) };
    debug_assert!(retval.v_type == VAR_DICT);
    // SAFETY: a dict typval.
    let d = unsafe { retval.vval.v_dict };
    // SAFETY: v:event takes the dict.
    unsafe { tv_dict_add_dict(dict, c"info".as_ptr(), 4, d) };
    // SAFETY: v:event.
    unsafe { tv_dict_set_keys_readonly(dict) };

    // SAFETY: C global, main thread only.
    let cb = unsafe { curbuf };
    // SAFETY: an autocommand event for the current buffer.
    unsafe {
        apply_autocmds(
            event,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            true,
            cb,
        )
    };

    // SAFETY: the dict and save area from get_v_event.
    unsafe { restore_v_event(dict, &mut save_v_event) };
    // SAFETY: the local arena.
    let mem = unsafe { arena_finish(&mut arena) };
    // SAFETY: memory taken from the arena.
    unsafe { arena_mem_free(mem) };
    // SAFETY: the ref of this event.
    unsafe { channel_decref(chan) };
}

/// Unlike terminal_running(), this returns false immediately after stopping a job.
/// However, this always returns false for nvim_open_term() terminals.
#[unsafe(no_mangle)]
pub extern "C" fn channel_job_running(id: u64) -> bool {
    let chan = find_channel(id);
    if chan.is_null() {
        return false;
    }
    // SAFETY: a live channel.
    if unsafe { (*chan).streamtype } != kChannelStreamProc {
        return false;
    }
    // SAFETY: the proc member is live (address only).
    let p = unsafe { &raw const (*chan).stream.proc_ };
    // SAFETY: as above.
    !proc_is_stopped(unsafe { &*p })
}

/// An all-zero Object payload.
fn zero_data() -> nvim_sys::object__bindgen_ty_1 {
    // SAFETY: a union of integers, floats and pointers: all zero bits is valid.
    unsafe { core::mem::zeroed() }
}

/// DICT_OBJ(d)
fn dict_obj(d: Dict) -> Object {
    let mut data = zero_data();
    data.dict = d;
    Object {
        type_: kObjectTypeDict,
        data,
    }
}

/// ARRAY_OBJ(a)
fn array_obj(a: Array) -> Object {
    let mut data = zero_data();
    data.array = a;
    Object {
        type_: kObjectTypeArray,
        data,
    }
}

/// INTEGER_OBJ(i) and BUFFER_OBJ(h) (the same payload)
fn integer_obj(type_: nvim_sys::ObjectType::Type, i: i64) -> Object {
    let mut data = zero_data();
    data.integer = i;
    Object { type_, data }
}

/// BOOLEAN_OBJ(b)
fn boolean_obj(b: bool) -> Object {
    let mut data = zero_data();
    data.boolean = b;
    Object {
        type_: kObjectTypeBoolean,
        data,
    }
}

/// cstr_as_string(s) (NULL gives a NULL string)
///
/// # Safety
/// `s` is NULL or NUL-terminated.
unsafe fn cstr_as_string(s: *const c_char) -> NvimString {
    if s.is_null() {
        return NvimString {
            data: core::ptr::null_mut(),
            size: 0,
        };
    }
    // SAFETY: caller contract.
    let size = unsafe { CStr::from_ptr(s) }.count_bytes();
    NvimString {
        data: s.cast_mut(),
        size,
    }
}

/// CSTR_AS_OBJ(s)
///
/// # Safety
/// As cstr_as_string.
unsafe fn cstr_obj(s: *const c_char) -> Object {
    let mut data = zero_data();
    // SAFETY: caller contract.
    data.string = unsafe { cstr_as_string(s) };
    Object {
        type_: kObjectTypeString,
        data,
    }
}

/// PUT_C(dict, key, value): push without a capacity check (arena_dict sized it).
///
/// # Safety
/// `d` has room for one more item; `key` is a static NUL-terminated string.
unsafe fn put_c(d: &mut Dict, key: &'static CStr, value: Object) {
    debug_assert!(d.size < d.capacity);
    let kv = KeyValuePair {
        key: NvimString {
            data: key.as_ptr().cast_mut(),
            size: key.count_bytes(),
        },
        value,
    };
    // SAFETY: caller contract.
    unsafe { d.items.wrapping_add(d.size).write(kv) };
    d.size += 1;
}

/// ADD_C(array, item)
///
/// # Safety
/// `a` has room for one more item.
unsafe fn add_c(a: &mut Array, item: Object) {
    debug_assert!(a.size < a.capacity);
    // SAFETY: caller contract.
    unsafe { a.items.wrapping_add(a.size).write(item) };
    a.size += 1;
}

/// # Safety
/// `arena` is a valid arena.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_info(id: u64, arena: *mut Arena) -> Dict {
    let chan = find_channel(id);
    if chan.is_null() {
        return Dict {
            size: 0,
            capacity: 0,
            items: core::ptr::null_mut(),
        };
    }
    // SAFETY: a live channel.
    let c = unsafe { &*chan };

    // SAFETY: the caller's arena.
    let mut info = unsafe { arena_dict(arena, 10) };
    // SAFETY: room for 10 items; at most 9 are added.
    unsafe {
        put_c(
            &mut info,
            c"id",
            integer_obj(kObjectTypeInteger, c.id as i64),
        )
    };

    let stream_desc: &'static CStr;
    let st = c.streamtype;
    if st == kChannelStreamProc {
        stream_desc = c"job";
        // SAFETY: the proc member is live.
        let p = unsafe { &c.stream.proc_ };
        if p.type_ == kProcTypePty {
            let pty = &raw const c.stream.pty;
            // SAFETY: as above.
            let name = unsafe { pty_proc_tty_name(pty.cast_mut()) };
            // SAFETY: a NUL-terminated name (CSTR_TO_ARENA_OBJ).
            let name_s = unsafe { cstr_as_string(name) };
            // SAFETY: the caller's arena.
            let s = unsafe { nvim_sys::arena_string(arena, name_s) };
            let mut data = zero_data();
            data.string = s;
            // SAFETY: room as above.
            unsafe {
                put_c(
                    &mut info,
                    c"pty",
                    Object {
                        type_: kObjectTypeString,
                        data,
                    },
                )
            };
        }

        let args = p.argv;
        let mut argv = Array {
            size: 0,
            capacity: 0,
            items: core::ptr::null_mut(),
        };
        if !args.is_null() {
            let mut n = 0;
            // SAFETY: a NULL-terminated vector.
            while !unsafe { args.wrapping_add(n).read() }.is_null() {
                n += 1;
            }
            // SAFETY: the caller's arena.
            argv = unsafe { arena_array(arena, n) };
            for i in 0..n {
                // SAFETY: inside the vector.
                let a = unsafe { args.wrapping_add(i).read() };
                // SAFETY: a NUL-terminated argument.
                let o = unsafe { cstr_obj(a) };
                // SAFETY: room for `n` items.
                unsafe { add_c(&mut argv, o) };
            }
        }
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"argv", array_obj(argv)) };
    } else if st == kChannelStreamStdio {
        stream_desc = c"stdio";
    } else if st == kChannelStreamStderr {
        stream_desc = c"stderr";
    } else {
        if st == kChannelStreamInternal {
            // SAFETY: room as above.
            unsafe { put_c(&mut info, c"internal", boolean_obj(true)) };
        }
        stream_desc = c"socket";
    }
    // SAFETY: a NUL-terminated static description.
    let o = unsafe { cstr_obj(stream_desc.as_ptr()) };
    // SAFETY: room as above.
    unsafe { put_c(&mut info, c"stream", o) };
    if !c.addr.is_null() {
        // SAFETY: a NUL-terminated address.
        let o = unsafe { cstr_obj(c.addr) };
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"addr", o) };
    }

    let mode_desc: &'static CStr;
    if c.is_rpc {
        mode_desc = c"rpc";
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"client", dict_obj(c.rpc.info)) };
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"detach", boolean_obj(c.detach)) };
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"trust", boolean_obj(c.trust)) };
    } else if !c.term.is_null() {
        mode_desc = c"terminal";
        // SAFETY: the channel's terminal.
        let b = i64::from(unsafe { terminal_buf(c.term) });
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"buf", integer_obj(kObjectTypeBuffer, b)) };
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"buffer", integer_obj(kObjectTypeBuffer, b)) };
        let exitcode = integer_obj(kObjectTypeInteger, i64::from(c.exit_status));
        // SAFETY: room as above.
        unsafe { put_c(&mut info, c"exitcode", exitcode) };
    } else {
        mode_desc = c"bytes";
    }
    // SAFETY: a NUL-terminated static description.
    let o = unsafe { cstr_obj(mode_desc.as_ptr()) };
    // SAFETY: room as above.
    unsafe { put_c(&mut info, c"mode", o) };

    info
}

/// # Safety
/// `arena` is a valid arena.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn channel_all_info(arena: *mut Arena) -> Array {
    // order the items in the array by channel number, for Determinism™
    let map = &raw mut channels;
    // SAFETY: the global channel map; main thread only.
    let n = unsafe { (*map).set.h.size } as usize;
    let mut ids: Vec<i64> = Vec::with_capacity(n);
    let mut i = 0;
    // SAFETY: as above (map_foreach_key).
    while i < unsafe { (*map).set.h.n_keys } {
        // SAFETY: as above.
        let keys = unsafe { (*map).set.keys };
        // SAFETY: keys[0..n_keys] are the map's keys.
        ids.push(unsafe { keys.wrapping_add(i as usize).read() } as i64);
        i += 1;
    }
    ids.sort_unstable();

    // SAFETY: the caller's arena.
    let mut ret = unsafe { arena_array(arena, ids.len()) };
    for id in ids {
        // SAFETY: the caller's arena.
        let info = unsafe { channel_info(id as u64, arena) };
        // SAFETY: room for one item per id.
        unsafe { add_c(&mut ret, dict_obj(info)) };
    }
    ret
}
