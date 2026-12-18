//! Rust port of `src/nvim/msgpack_rpc/unpacker.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/msgpack_rpc/unpacker.rs.h (cbindgen).
//!
//! libmpack (src/mpack) stays C; this is the code around it: `unpack()` into
//! arena-allocated Objects, the msgpack-rpc header and message state
//! machine, the hand-rolled `redraw`/`grid_line` decoder, and the small
//! readers used by shada (`unpack_string`, `unpack_keydict`, ...).
//!
//! `Unpacker` stays a C struct (embedded in channels). Its `parser` holds the
//! mpack node stack the parse callbacks receive, so the callbacks reach the
//! Unpacker only through raw field pointers, never a `&mut Unpacker` that
//! would alias the node being visited.

use core::ffi::{c_char, c_int, c_void};
use nvim_sys::{
    AdditionalData, AdditionalDataBuilder, Arena, Array, Dict, Error, ErrorType, FieldHashfn,
    Integer, KeyValuePair, MessageType, Object, ObjectType, OptKeySet, String, StringArray,
    Unpacker, api_set_error, arena_finish, arena_mem_free, arena_printf, arena_try_alloc,
    grid_line_buf_attr, grid_line_buf_char, grid_line_buf_size, handle_ui_client_redraw,
    mpack_node_t, mpack_parse, mpack_parser_init, mpack_parser_t, mpack_read, mpack_rtoken,
    mpack_tokbuf_init, mpack_token_t, mpack_token_type_t as T, mpack_unpack_boolean,
    mpack_unpack_float_fast as mpack_unpack_float, mpack_unpack_sint, mpack_unpack_uint,
    msgpack_rpc_get_handler_for, schar_from_buf, ui_client_event_grid_line,
    ui_client_get_redraw_handler, xrealloc, xstrdup,
};

/// Nvim's `String` under a name cbindgen maps back to `String`.
type NvimString = String;
/// `ssize_t`, under a name cbindgen maps back (rust/cbindgen.toml).
type SsizeT = isize;

/// MAX_EXT_LEN (unpacker.h): byte + 8-byte integer.
const MAX_EXT_LEN: usize = 9;
/// MAX_SCHAR_SIZE (types_defs.h).
const MAX_SCHAR_SIZE: u32 = 32;
/// EXT_OBJECT_TYPE_SHIFT and EXT_OBJECT_TYPE_MAX (api/private/defs.h).
const EXT_OBJECT_TYPE_SHIFT: c_int = ObjectType::kObjectTypeBuffer as c_int;
const EXT_OBJECT_TYPE_MAX: c_int = ObjectType::kObjectTypeTabpage as c_int - EXT_OBJECT_TYPE_SHIFT;
/// kUnpackTypeStringArray (api/private/defs.h).
const K_UNPACK_TYPE_STRING_ARRAY: c_int = -1;

/// libmpack status codes (see nvim_mpack_status in nvim-sys/wrapper.h).
const MPACK_OK: c_int = nvim_sys::nvim_mpack_status::NVIM_MPACK_OK;
const MPACK_EOF: c_int = nvim_sys::nvim_mpack_status::NVIM_MPACK_EOF;
const MPACK_EXCEPTION: c_int = nvim_sys::nvim_mpack_status::NVIM_MPACK_EXCEPTION as c_int;
const MPACK_NOMEM: c_int = nvim_sys::nvim_mpack_status::NVIM_MPACK_NOMEM;

const NIL: Object = obj(ObjectType::kObjectTypeNil);

/// An Object of type `t` with an all-zero payload (C's compound literals).
const fn obj(t: ObjectType::Type) -> Object {
    // SAFETY: all-zero bytes are a valid Object payload (plain C data).
    let mut o: Object = unsafe { core::mem::zeroed() };
    o.type_ = t;
    o
}

/// ARENA_EMPTY
const fn arena_empty() -> Arena {
    Arena {
        cur_blk: core::ptr::null_mut(),
        pos: 0,
        size: 0,
    }
}

/// ERROR_SET
fn error_set(e: &Error) -> bool {
    e.type_ != ErrorType::kErrorTypeNone
}

/// The `chunk_ptr` of a CHUNK/STR/BIN/EXT token.
fn chunk_ptr(tok: &mpack_token_t) -> *const c_char {
    // SAFETY: every member of the union is plain data; mpack sets chunk_ptr
    // for these token types (callers check the type).
    unsafe { tok.data.chunk_ptr }
}

/// The low word of an integer token's value.
fn value_lo(tok: &mpack_token_t) -> u32 {
    // SAFETY: as above, for integer and boolean tokens.
    unsafe { tok.data.value.lo }
}

/// Decode a complete msgpack object from `data` into `arena`.
///
/// # Safety
/// `data` holds `size` bytes; `arena` and `err` are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack(
    mut data: *const c_char,
    mut size: usize,
    arena: *mut Arena,
    err: *mut Error,
) -> Object {
    // SAFETY: all-zero is a valid Unpacker (plain C data); C leaves the
    // fields it does not set uninitialized.
    let mut unpacker: Unpacker = unsafe { core::mem::zeroed() };
    let up = &raw mut unpacker;
    // SAFETY: a field of the local `unpacker`.
    let parser = unsafe { &raw mut (*up).parser };
    // SAFETY: the parser inside `unpacker`.
    unsafe { mpack_parser_init(parser, 0) };
    // SAFETY: as above.
    let pd = unsafe { &mut (*parser).data };
    pd.p = up.cast::<c_void>();
    // SAFETY: caller contract.
    let a = unsafe { arena.read() };
    // SAFETY: a field of the local `unpacker`.
    unsafe { (*up).arena = a };

    // SAFETY: the callbacks get this parser, whose data is `unpacker`.
    let result = unsafe {
        mpack_parse(
            parser,
            &mut data,
            &mut size,
            Some(api_parse_enter),
            Some(api_parse_exit),
        )
    };

    // SAFETY: a field of the local `unpacker`.
    let a = unsafe { (*up).arena };
    // SAFETY: caller contract.
    unsafe { arena.write(a) };

    let msg: Option<&core::ffi::CStr> = if result == MPACK_NOMEM {
        Some(c"object was too deep to unpack")
    } else if result == MPACK_EOF {
        Some(c"incomplete msgpack string")
    } else if result != MPACK_OK {
        // MPACK_ERROR, MPACK_EXCEPTION.
        Some(c"invalid msgpack string")
    } else if size != 0 {
        Some(c"trailing data in msgpack string")
    } else {
        None
    };
    if let Some(msg) = msg {
        // SAFETY: a valid Error; the message has no format directives.
        unsafe { api_set_error(err, ErrorType::kErrorTypeException, msg.as_ptr()) };
    }

    // SAFETY: a valid Error.
    if error_set(unsafe { &*err }) {
        NIL
    } else {
        // SAFETY: set by api_parse_enter for the root node.
        unsafe { (*up).result } // Result may be partially initialized.
    }
}

/// MPACK_PARENT_NODE
///
/// # Safety
/// `node` is a node of a parser's stack (the slot before it exists).
unsafe fn parent_node(node: *mut mpack_node_t) -> *mut mpack_node_t {
    // SAFETY: caller contract.
    let prev = unsafe { node.sub(1) };
    // SAFETY: as above.
    if unsafe { (*prev).pos } == usize::MAX {
        core::ptr::null_mut()
    } else {
        prev
    }
}

/// MPACK_THROW, minus the `return`.
///
/// # Safety
/// `parser` is valid.
unsafe fn throw(parser: *mut mpack_parser_t) {
    // SAFETY: caller contract.
    unsafe { (*parser).status = MPACK_EXCEPTION };
}

unsafe extern "C" fn api_parse_enter(parser: *mut mpack_parser_t, node: *mut mpack_node_t) {
    // SAFETY: the parser's data is its Unpacker (unpack, unpacker_init).
    let pd = unsafe { &(*parser).data };
    // SAFETY: as above.
    let p = unsafe { pd.p }.cast::<Unpacker>();
    // SAFETY: the Unpacker's arena (a field pointer, no reference).
    let arena = unsafe { &raw mut (*p).arena };
    let mut result: *mut Object = core::ptr::null_mut();
    let mut key_location: *mut NvimString = core::ptr::null_mut();

    // SAFETY: `node` is on the parser's stack.
    let parent = unsafe { parent_node(node) };
    // SAFETY: the node being entered; distinct from `parent`.
    let n = unsafe { &mut *node };
    if !parent.is_null() {
        // SAFETY: the parent node, distinct from `node`.
        let par = unsafe { &mut *parent };
        match par.tok.type_ {
            T::MPACK_TOKEN_ARRAY => {
                // SAFETY: set to the array Object when the parent was entered.
                let o = unsafe { par.data[0].p }.cast::<Object>();
                // SAFETY: an Array object with `size` items; pos < size.
                let o = unsafe { &*o };
                // SAFETY: an Array object.
                let items = unsafe { o.data.array.items };
                result = items.wrapping_add(par.pos);
            }
            T::MPACK_TOKEN_MAP => {
                // SAFETY: as above, a Dict object.
                let o = unsafe { par.data[0].p }.cast::<Object>();
                // SAFETY: as above.
                let o = unsafe { &*o };
                // SAFETY: a Dict object.
                let items = unsafe { o.data.dict.items };
                let kv: *mut KeyValuePair = items.wrapping_add(par.pos);
                if par.key_visited == 0 {
                    // TODO(bfredl): when implementing interrupt parse on error,
                    // stop parsing here when node is not a STR/BIN
                    // SAFETY: a slot of the dict.
                    unsafe {
                        (*kv).key = NvimString {
                            data: core::ptr::null_mut(),
                            size: 0,
                        }
                    };
                    // SAFETY: as above.
                    key_location = unsafe { &raw mut (*kv).key };
                }
                // SAFETY: as above.
                result = unsafe { &raw mut (*kv).value };
            }
            T::MPACK_TOKEN_STR | T::MPACK_TOKEN_BIN | T::MPACK_TOKEN_EXT => {
                assert!(n.tok.type_ == T::MPACK_TOKEN_CHUNK);
            }
            _ => std::process::abort(),
        }
    } else {
        // SAFETY: the Unpacker's own result slot.
        result = unsafe { &raw mut (*p).result };
    }

    #[cfg(target_pointer_width = "32")]
    {
        // Allocation size (plus arena overhead) would overflow, e.g. array32 header with length 0xffffffff.
        let item_size = if n.tok.type_ == T::MPACK_TOKEN_ARRAY || n.tok.type_ == T::MPACK_TOKEN_MAP
        {
            core::mem::size_of::<KeyValuePair>()
        } else {
            1
        };
        if n.tok.length as usize > usize::MAX / 2 / item_size {
            // SAFETY: the parser calling us.
            unsafe { throw(parser) };
            return;
        }
    }

    match n.tok.type_ {
        T::MPACK_TOKEN_NIL => {
            // SAFETY: `result` is the slot found above (set for non-chunks).
            unsafe { result.write(NIL) };
        }
        T::MPACK_TOKEN_BOOLEAN => {
            let mut o = obj(ObjectType::kObjectTypeBoolean);
            // SAFETY: a token passed by value.
            o.data.boolean = unsafe { mpack_unpack_boolean(n.tok) };
            // SAFETY: as above.
            unsafe { result.write(o) };
        }
        T::MPACK_TOKEN_SINT => {
            let mut o = obj(ObjectType::kObjectTypeInteger);
            // SAFETY: as above.
            o.data.integer = unsafe { mpack_unpack_sint(n.tok) };
            // SAFETY: as above.
            unsafe { result.write(o) };
        }
        T::MPACK_TOKEN_UINT => {
            let mut o = obj(ObjectType::kObjectTypeInteger);
            // SAFETY: as above.
            o.data.integer = unsafe { mpack_unpack_uint(n.tok) } as Integer;
            // SAFETY: as above.
            unsafe { result.write(o) };
        }
        T::MPACK_TOKEN_FLOAT => {
            let mut o = obj(ObjectType::kObjectTypeFloat);
            // SAFETY: as above.
            o.data.floating = unsafe { mpack_unpack_float(n.tok) };
            // SAFETY: as above.
            unsafe { result.write(o) };
        }
        T::MPACK_TOKEN_BIN | T::MPACK_TOKEN_STR => {
            let len = n.tok.length as usize;
            // SAFETY: the Unpacker's arena.
            let mem = unsafe { arena_try_alloc(arena, len + 1, false) }.cast::<c_char>();
            if mem.is_null() {
                // SAFETY: the parser calling us.
                unsafe { throw(parser) };
                return;
            }
            // SAFETY: `mem` holds len + 1 bytes.
            unsafe { mem.wrapping_add(len).write(0) };
            let s = NvimString {
                data: mem,
                size: len,
            };
            if !key_location.is_null() {
                // SAFETY: the dict slot's key.
                unsafe { key_location.write(s) };
            } else {
                let mut o = obj(ObjectType::kObjectTypeString);
                o.data.string = s;
                // SAFETY: as above.
                unsafe { result.write(o) };
            }
            n.data[0].p = mem.cast::<c_void>();
        }
        T::MPACK_TOKEN_EXT => {
            // handled in chunk; but save result location
            // SAFETY: as above.
            unsafe { result.write(NIL) }; // Zero-length ext has no chunk.
            n.data[0].p = result.cast::<c_void>();
        }
        T::MPACK_TOKEN_CHUNK => {
            assert!(!parent.is_null());
            // SAFETY: the parent node, distinct from `node`.
            let par = unsafe { &mut *parent };
            if par.tok.type_ == T::MPACK_TOKEN_STR || par.tok.type_ == T::MPACK_TOKEN_BIN {
                // SAFETY: the parent's arena string (STR/BIN case above).
                let data = unsafe { par.data[0].p }.cast::<c_char>();
                // SAFETY: the chunk fits the string: pos + length <= its length.
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        chunk_ptr(&n.tok),
                        data.wrapping_add(par.pos),
                        n.tok.length as usize,
                    )
                };
            } else {
                // SAFETY: the ext's result slot (EXT case above).
                let res = unsafe { par.data[0].p }.cast::<Object>();

                let endlen = par.pos + n.tok.length as usize;
                if endlen > MAX_EXT_LEN {
                    // SAFETY: the ext's result slot.
                    unsafe { res.write(NIL) };
                    return;
                }
                // SAFETY: the Unpacker's ext_buf; endlen <= MAX_EXT_LEN.
                let ext_buf = unsafe { &raw mut (*p).ext_buf }.cast::<c_char>();
                // SAFETY: as above.
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        chunk_ptr(&n.tok),
                        ext_buf.wrapping_add(par.pos),
                        n.tok.length as usize,
                    )
                };
                if par.pos + (n.tok.length as usize) < par.tok.length as usize {
                    return; // EOF, let's get back to it later
                }
                let mut buf: *const c_char = ext_buf;
                let mut size = par.tok.length as usize;
                // SAFETY: all-zero is a valid token.
                let mut ext_tok: mpack_token_t = unsafe { core::mem::zeroed() };
                // SAFETY: `buf` holds `size` (<= MAX_EXT_LEN) bytes.
                let status = unsafe { mpack_rtoken(&mut buf, &mut size, &mut ext_tok) };
                if status != 0 || ext_tok.type_ != T::MPACK_TOKEN_UINT {
                    // TODO(bfredl): once we fixed memory management, we can set
                    // p->unpack_error and a flag like p->interrupted
                    // SAFETY: the ext's result slot.
                    unsafe { res.write(NIL) };
                    return;
                }
                // SAFETY: an EXT token.
                let ext_type = unsafe { par.tok.data.ext_type };
                if (0..=EXT_OBJECT_TYPE_MAX).contains(&ext_type) {
                    // SAFETY: the ext's result slot.
                    let r = unsafe { &mut *res };
                    r.type_ = (ext_type + EXT_OBJECT_TYPE_SHIFT) as ObjectType::Type;
                    // SAFETY: a UINT token.
                    r.data.integer = unsafe { mpack_unpack_uint(ext_tok) } as i64;
                } else {
                    // SAFETY: as above.
                    unsafe { res.write(NIL) };
                }
            }
        }
        T::MPACK_TOKEN_ARRAY => {
            let len = n.tok.length as usize;
            let items =
                // SAFETY: the Unpacker's arena.
                unsafe { arena_try_alloc(arena, core::mem::size_of::<Object>() * len, true) }
                    .cast::<Object>();
            if items.is_null() {
                // SAFETY: the parser calling us.
                unsafe { throw(parser) };
                return;
            }
            let mut o = obj(ObjectType::kObjectTypeArray);
            o.data.array = Array {
                size: len,
                capacity: len,
                items,
            };
            // SAFETY: as above.
            unsafe { result.write(o) };
            n.data[0].p = result.cast::<c_void>();
        }
        T::MPACK_TOKEN_MAP => {
            let len = n.tok.length as usize;
            let items =
                // SAFETY: the Unpacker's arena.
                unsafe { arena_try_alloc(arena, core::mem::size_of::<KeyValuePair>() * len, true) }
                    .cast::<KeyValuePair>();
            if items.is_null() {
                // SAFETY: the parser calling us.
                unsafe { throw(parser) };
                return;
            }
            let mut o = obj(ObjectType::kObjectTypeDict);
            o.data.dict = Dict {
                size: len,
                capacity: len,
                items,
            };
            // SAFETY: as above.
            unsafe { result.write(o) };
            n.data[0].p = result.cast::<c_void>();
        }
        _ => {}
    }
}

unsafe extern "C" fn api_parse_exit(_parser: *mut mpack_parser_t, _node: *mut mpack_node_t) {}

/// Set up `p` for reading a msgpack-rpc stream.
///
/// # Safety
/// `p` points to writable storage for an Unpacker that stays put.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpacker_init(p: *mut Unpacker) {
    // SAFETY: caller contract.
    let parser = unsafe { &raw mut (*p).parser };
    // SAFETY: as above.
    unsafe { mpack_parser_init(parser, 0) };
    // SAFETY: as above.
    let u = unsafe { &mut *p };
    u.parser.data.p = p.cast::<c_void>();
    // SAFETY: the Unpacker's token buffer.
    unsafe { mpack_tokbuf_init(&raw mut u.reader) };
    u.unpack_error = Error {
        type_: ErrorType::kErrorTypeNone,
        msg: core::ptr::null_mut(),
    };

    u.arena = arena_empty();

    u.has_grid_line_event = false;
}

/// Free the arena of `p`.
///
/// # Safety
/// `p` is an initialized Unpacker.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpacker_teardown(p: *mut Unpacker) {
    // SAFETY: caller contract.
    let arena = unsafe { &raw mut (*p).arena };
    // SAFETY: as above.
    let mem = unsafe { arena_finish(arena) };
    // SAFETY: the blocks just taken from the arena.
    unsafe { arena_mem_free(mem) };
}

/// Read the message header: [type, (request_id), (method)]. False on EOF
/// (retried from scratch later) or error (`unpack_error` set, state -1).
///
/// # Safety
/// `p` is an initialized Unpacker whose read_ptr holds read_size bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpacker_parse_header(p: *mut Unpacker) -> bool {
    // SAFETY: caller contract.
    let u = unsafe { &mut *p };
    let mut data = u.read_ptr;
    let mut size = u.read_size;

    assert!(!error_set(&u.unpack_error));

    // SAFETY: all-zero is a valid token.
    let mut tok: mpack_token_t = unsafe { core::mem::zeroed() };
    // TODO(bfredl): eliminate p->reader, we can use mpack_rtoken directly
    let r: Result<(), c_int> = (|| {
        let mut next = |tok: &mut mpack_token_t| -> Result<(), c_int> {
            // SAFETY: `data` holds `size` bytes.
            let result = unsafe { mpack_read(&raw mut u.reader, &mut data, &mut size, tok) };
            if result != 0 { Err(result) } else { Ok(()) }
        };
        next(&mut tok)?;
        if tok.type_ != T::MPACK_TOKEN_ARRAY || tok.length < 3 || tok.length > 4 {
            return Err(MPACK_OK);
        }
        let array_length = tok.length;

        next(&mut tok)?;
        if tok.type_ != T::MPACK_TOKEN_UINT {
            return Err(MPACK_OK);
        }
        // SAFETY: a UINT token.
        let ty = unsafe { mpack_unpack_uint(tok) } as u32;
        if if array_length == 3 { ty != 2 } else { ty >= 2 } {
            return Err(MPACK_OK);
        }
        u.type_ = ty as MessageType::Type;
        u.request_id = 0;

        if u.type_ != MessageType::kMessageTypeNotification {
            next(&mut tok)?;
            if tok.type_ != T::MPACK_TOKEN_UINT {
                return Err(MPACK_OK);
            }
            // SAFETY: a UINT token.
            u.request_id = unsafe { mpack_unpack_uint(tok) } as u32;
        }

        if u.type_ != MessageType::kMessageTypeResponse {
            next(&mut tok)?;
            if (tok.type_ != T::MPACK_TOKEN_STR && tok.type_ != T::MPACK_TOKEN_BIN)
                || tok.length > 100
            {
                return Err(MPACK_OK);
            }
            u.method_name_len = tok.length as usize;

            if u.method_name_len > 0 {
                next(&mut tok)?;
                assert!(tok.type_ == T::MPACK_TOKEN_CHUNK);
            }
            if (tok.length as usize) < u.method_name_len {
                return Err(MPACK_EOF);
            }
            let name = if tok.length != 0 {
                chunk_ptr(&tok)
            } else {
                c"".as_ptr()
            };
            // if this fails, p->handler.fn will be NULL
            // SAFETY: `name` holds tok.length bytes.
            u.handler = unsafe {
                msgpack_rpc_get_handler_for(name, tok.length as usize, &raw mut u.unpack_error)
            };
        }
        Ok(())
    })();

    match r {
        Ok(()) => {
            u.read_ptr = data;
            u.read_size = size;
            true
        }
        Err(result) => {
            if result == MPACK_EOF {
                // recover later by retrying from scratch
                // when more data is available.
                // SAFETY: the Unpacker's token buffer.
                unsafe { mpack_tokbuf_init(&raw mut u.reader) };
            } else {
                // SAFETY: the Unpacker's error; no format directives.
                unsafe {
                    api_set_error(
                        &raw mut u.unpack_error,
                        ErrorType::kErrorTypeValidation,
                        c"failed to decode msgpack".as_ptr(),
                    )
                };
                u.state = -1;
            }
            false
        }
    }
}

/// unpacker_closed (unpacker.h): unrecoverable error.
fn unpacker_closed(u: &Unpacker) -> bool {
    u.state < 0
}

// BASIC BITCH STATE MACHINE
//
// With some basic assumptions, we can parse the overall structure of msgpack-rpc
// messages with a hand-rolled FSM of just 3 states (<x> = p->state):
//
// <0>[0, request_id, method_name, <2>args]
// <0>[1, request_id, <1>err, <2>result]
// <0>[2, method_name, <2>args]
//
// The assumption here is that the header of the message, which we define as the
// initial array head, the kind integer, request_id and/or method name (when needed),
// is relatively small, just ~10 bytes + the method name. Thus we can simply refuse
// to advance the stream beyond the header until it can be parsed in its entirety.
//
// Later on, we want to specialize state 2 into more sub-states depending
// on the specific method. "nvim_exec_lua" should just decode direct into lua
// objects. For the moment "redraw/grid_line" uses a hand-rolled decoder,
// to avoid a blizzard of small objects for each screen cell.
//
// <0>[2, "redraw", <10>[<11>["method", <12>[args], <12>[args], ...], <11>[...], ...]]
//
// Where [args] gets unpacked as an Array. Note: first {11} is not saved as a state.
//
// When method is "grid_line", we furthermore decode a cell at a time like:
//
// <0>[2, "redraw", <10>[<11>["grid_line", <14>[g, r, c, [<15>[cell], <15>[cell], ...], <16>wrap]], <11>[...], ...]]
//
// where [cell] is [char, repeat, attr], where 'repeat' and 'attr' is optional

/// Advance the state machine: true when a whole message (or redraw call)
/// is ready.
///
/// # Safety
/// `p` is an initialized Unpacker whose read_ptr holds read_size bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpacker_advance(p: *mut Unpacker) -> bool {
    // SAFETY: caller contract; parse callbacks reach `p` only through raw
    // pointers while mpack_parse runs (see the crate docs), and no reference
    // made here is used across such a call.
    let state = unsafe { (*p).state };
    assert!(state >= 0);
    // SAFETY: as above.
    unsafe { (*p).has_grid_line_event = false };
    if state == 0 {
        // SAFETY: as above.
        if !unsafe { unpacker_parse_header(p) } {
            return false;
        }
        // SAFETY: as above.
        let u = unsafe { &mut *p };
        let is_redraw =
            u.handler.fn_.map(|f| f as *const ()) == Some(handle_ui_client_redraw as *const ());
        if u.type_ == MessageType::kMessageTypeNotification && is_redraw {
            u.type_ = MessageType::kMessageTypeRedrawEvent;
            u.state = 10;
        } else {
            u.state = if u.type_ == MessageType::kMessageTypeResponse {
                1
            } else {
                2
            };
            u.arena = arena_empty();
        }
    }

    let mut skip_parse = false;
    // SAFETY: as above.
    let state = unsafe { (*p).state };
    if state >= 10 && state != 13 {
        // SAFETY: as above.
        if !unsafe { unpacker_parse_redraw(p) } {
            // SAFETY: as above.
            let u = unsafe { &mut *p };
            if unpacker_closed(u) {
                // SAFETY: the Unpacker's error; no format directives.
                unsafe {
                    api_set_error(
                        &raw mut u.unpack_error,
                        ErrorType::kErrorTypeValidation,
                        c"failed to parse redraw event".as_ptr(),
                    )
                };
            }
            return false;
        }

        // SAFETY: as above.
        let u = unsafe { &mut *p };
        if u.state == 16 {
            // grid_line event already unpacked
            u.has_grid_line_event = true;
            skip_parse = true; // goto done
        } else {
            assert!(u.state == 12);
            // unpack other ui events using mpack_parse()
            u.arena = arena_empty();
            u.state = 13;
        }
    }

    loop {
        if !skip_parse {
            // rerun:
            // SAFETY: fields of the Unpacker (pointers, no references).
            let parser = unsafe { &raw mut (*p).parser };
            // SAFETY: as above.
            let read_ptr = unsafe { &raw mut (*p).read_ptr };
            // SAFETY: as above.
            let read_size = unsafe { &raw mut (*p).read_size };
            // SAFETY: the Unpacker's parser and read cursor.
            let result = unsafe {
                mpack_parse(
                    parser,
                    read_ptr,
                    read_size,
                    Some(api_parse_enter),
                    Some(api_parse_exit),
                )
            };

            if result == MPACK_EOF {
                return false;
            } else if result != MPACK_OK {
                // SAFETY: as above.
                let u = unsafe { &mut *p };
                // SAFETY: the Unpacker's error; no format directives.
                unsafe {
                    api_set_error(
                        &raw mut u.unpack_error,
                        ErrorType::kErrorTypeValidation,
                        c"failed to parse msgpack".as_ptr(),
                    )
                };
                u.state = -1;
                return false;
            }
        }
        skip_parse = false;

        // done:
        // SAFETY: as above.
        let u = unsafe { &mut *p };
        match u.state {
            1 => {
                u.error = u.result;
                u.state = 2;
                // goto rerun
            }
            2 => {
                u.state = 0;
                return true;
            }
            13 | 16 => {
                u.ncalls -= 1;
                if u.ncalls > 0 {
                    u.state = if u.state == 16 { 14 } else { 12 };
                } else if u.nevents > 0 {
                    u.state = 11;
                } else {
                    u.state = 0;
                }
                return true;
            }
            _ => std::process::abort(),
        }
    }
}

/// Decode the next piece of a `redraw` notification; see the state
/// machine above. False on EOF (retried later) or error (state -1).
///
/// # Safety
/// `p` is an initialized Unpacker whose read_ptr holds read_size bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpacker_parse_redraw(p: *mut Unpacker) -> bool {
    // SAFETY: caller contract; nothing called here reaches the Unpacker.
    let u = unsafe { &mut *p };
    let mut data = u.read_ptr;
    let mut size = u.read_size;
    // SAFETY: all-zero is a valid token.
    let mut tok: mpack_token_t = unsafe { core::mem::zeroed() };

    // Rejects a token of the wrong type, or a length (e.g. array count) that exceeds int.
    macro_rules! next_type {
        ($typ:expr) => {{
            let typ = $typ;
            // SAFETY: `data` holds `size` bytes.
            let result = unsafe { mpack_rtoken(&mut data, &mut size, &mut tok) };
            if result == MPACK_EOF {
                return false;
            } else if result != 0
                || tok.length > c_int::MAX as u32
                || (tok.type_ != typ
                    && !(typ == T::MPACK_TOKEN_STR && tok.type_ == T::MPACK_TOKEN_BIN)
                    && !(typ == T::MPACK_TOKEN_SINT && tok.type_ == T::MPACK_TOKEN_UINT))
            {
                u.state = -1;
                return false;
            }
        }};
    }

    let mut label = u.state;
    loop {
        match label {
            10 => {
                next_type!(T::MPACK_TOKEN_ARRAY);
                u.nevents = tok.length as c_int;
                label = 11; // FALLTHROUGH
            }
            11 => {
                next_type!(T::MPACK_TOKEN_ARRAY);
                u.ncalls = tok.length as c_int;

                let was = u.ncalls;
                u.ncalls -= 1;
                if was == 0 {
                    u.state = -1;
                    return false;
                }

                next_type!(T::MPACK_TOKEN_STR);
                if tok.length > 100 {
                    // Too long for any event name (same limit as method names).
                    u.state = -1;
                    return false;
                } else if tok.length as usize > size {
                    return false;
                }

                // SAFETY: `data` holds tok.length bytes; NULL error is allowed.
                u.ui_handler = unsafe {
                    ui_client_get_redraw_handler(data, tok.length as usize, core::ptr::null_mut())
                };
                // SAFETY: within the buffer (checked above).
                data = unsafe { data.add(tok.length as usize) };
                size -= tok.length as usize;

                u.nevents -= 1;
                u.read_ptr = data;
                u.read_size = size;
                let is_grid_line = u.ui_handler.fn_.map(|f| f as *const ())
                    == Some(ui_client_event_grid_line as *const ());
                if !is_grid_line {
                    u.state = 12;
                    return true;
                } else {
                    u.state = 14;
                    u.arena = arena_empty();
                }
                label = 14; // FALLTHROUGH
            }
            14 => {
                next_type!(T::MPACK_TOKEN_ARRAY);
                let eventarrsize = tok.length as c_int;
                if eventarrsize != 5 {
                    u.state = -1;
                    return false;
                }

                for i in 0..3 {
                    next_type!(T::MPACK_TOKEN_UINT);
                    u.grid_line_event.args[i] = value_lo(&tok) as c_int;
                }

                next_type!(T::MPACK_TOKEN_ARRAY);
                let g = &mut u.grid_line_event;
                g.ncells = tok.length as c_int;
                g.icell = 0;
                g.coloff = 0;
                g.cur_attr = -1;

                u.read_ptr = data;
                u.read_size = size;
                u.state = 15;
                label = 15; // FALLTHROUGH
            }
            15 => {
                while u.grid_line_event.icell != u.grid_line_event.ncells {
                    assert!(u.grid_line_event.icell < u.grid_line_event.ncells);

                    next_type!(T::MPACK_TOKEN_ARRAY);
                    let cellarrsize = tok.length as c_int;
                    if !(1..=3).contains(&cellarrsize) {
                        u.state = -1;
                        return false;
                    }

                    next_type!(T::MPACK_TOKEN_STR);
                    let len = tok.length as usize;
                    if tok.length >= MAX_SCHAR_SIZE {
                        // Too long for schar_from_buf().
                        u.state = -1;
                        return false;
                    } else if len > size {
                        return false;
                    }
                    // SAFETY: `data` holds `size` >= len bytes.
                    let cell = unsafe { core::slice::from_raw_parts(data.cast::<u8>(), len) };
                    if len > 0 && cell[0] == 0xFF {
                        // schar_T glyph-index marker.
                        u.state = -1;
                        return false;
                    } else if cell.contains(&0) {
                        // NUL disallowed by schar_from_buf().
                        u.state = -1;
                        return false;
                    }

                    let cellbuf = data;
                    let cellsize = len;
                    // SAFETY: within the buffer.
                    data = unsafe { data.add(cellsize) };
                    size -= cellsize;

                    if cellarrsize >= 2 {
                        next_type!(T::MPACK_TOKEN_SINT);
                        u.grid_line_event.cur_attr = value_lo(&tok) as c_int;
                    }

                    let mut repeat: c_int = 1;
                    if cellarrsize >= 3 {
                        next_type!(T::MPACK_TOKEN_UINT);
                        repeat = value_lo(&tok) as c_int;
                    }

                    let g = &mut u.grid_line_event;
                    g.clear_width = 0;
                    if g.icell == g.ncells - 1 && cellsize == 1 && cell[0] == b' ' && repeat > 1 {
                        g.clear_width = repeat;
                    } else {
                        // SAFETY: `cellbuf` holds `cellsize` bytes.
                        let sc = unsafe { schar_from_buf(cellbuf, cellsize) };
                        for _ in 0..repeat {
                            // SAFETY: the UI client's grid_line buffers.
                            let bufsize = unsafe { grid_line_buf_size };
                            if g.coloff >= bufsize as c_int {
                                u.state = -1;
                                return false;
                            }
                            let col = g.coloff as usize;
                            // SAFETY: col < grid_line_buf_size, the length of both buffers.
                            let chars = unsafe { grid_line_buf_char };
                            // SAFETY: as above.
                            let attrs = unsafe { grid_line_buf_attr };
                            // SAFETY: col < grid_line_buf_size, the length of both buffers.
                            unsafe { chars.wrapping_add(col).write(sc) };
                            // SAFETY: as above.
                            unsafe { attrs.wrapping_add(col).write(g.cur_attr) };
                            g.coloff += 1;
                        }
                    }

                    u.read_ptr = data;
                    u.read_size = size;
                    u.grid_line_event.icell += 1;
                }
                u.state = 16;
                label = 16; // FALLTHROUGH
            }
            16 => {
                next_type!(T::MPACK_TOKEN_BOOLEAN);
                // SAFETY: a BOOLEAN token.
                u.grid_line_event.wrap = unsafe { mpack_unpack_boolean(tok) };
                u.read_ptr = data;
                u.read_size = size;
                return true;
            }
            12 => return true,
            _ => std::process::abort(),
        }
    }
}

/// Requires a complete string. safe to use e.g. in shada as we have loaded a
/// complete shada item into a linear buffer.
///
/// Data and size are preserved in cause of failure.
///
/// @return "data" is NULL only when failure (non-null data and size=0 for
/// valid empty string)
///
/// # Safety
/// `*data` holds `*size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack_string(data: *mut *const c_char, size: *mut usize) -> NvimString {
    // SAFETY: caller contract.
    let mut data2 = unsafe { data.read() };
    // SAFETY: caller contract.
    let mut size2 = unsafe { size.read() };
    // SAFETY: all-zero is a valid token.
    let mut tok: mpack_token_t = unsafe { core::mem::zeroed() };

    // TODO(bfredl): this code is hot a f, specialize!
    // SAFETY: `data2` holds `size2` bytes.
    let result = unsafe { mpack_rtoken(&mut data2, &mut size2, &mut tok) };
    let none = NvimString {
        data: core::ptr::null_mut(),
        size: 0,
    };
    if result != 0 || (tok.type_ != T::MPACK_TOKEN_STR && tok.type_ != T::MPACK_TOKEN_BIN) {
        return none;
    }
    if size2 < tok.length as usize {
        // result = MPACK_EOF;
        return none;
    }
    // SAFETY: caller contract; within the buffer.
    unsafe { data.write(data2.wrapping_add(tok.length as usize)) };
    // SAFETY: caller contract.
    unsafe { size.write(size2 - tok.length as usize) };
    NvimString {
        data: data2.cast_mut(),
        size: tok.length as usize,
    }
}

/// @return -1 if not an array or EOF. otherwise size of valid array
///
/// # Safety
/// `*data` holds `*size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack_array(data: *mut *const c_char, size: *mut usize) -> SsizeT {
    // TODO(bfredl): this code is hot, specialize!
    // SAFETY: all-zero is a valid token.
    let mut tok: mpack_token_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract.
    let result = unsafe { mpack_rtoken(data, size, &mut tok) };
    if result != 0 || tok.type_ != T::MPACK_TOKEN_ARRAY {
        return -1;
    }
    tok.length as SsizeT
}

/// does not keep "data" untouched on failure
///
/// # Safety
/// `*data` holds `*size` bytes; `res` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack_integer(
    data: *mut *const c_char,
    size: *mut usize,
    res: *mut Integer,
) -> bool {
    // SAFETY: all-zero is a valid token.
    let mut tok: mpack_token_t = unsafe { core::mem::zeroed() };
    // SAFETY: caller contract.
    let result = unsafe { mpack_rtoken(data, size, &mut tok) };
    if result != 0 {
        return false;
    }
    // SAFETY: caller contract.
    unsafe { unpack_uint_or_sint(tok, res) }
}

/// Store an integer token's value in `res`; false for other tokens.
///
/// # Safety
/// `res` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack_uint_or_sint(tok: mpack_token_t, res: *mut Integer) -> bool {
    if tok.type_ == T::MPACK_TOKEN_UINT {
        // SAFETY: a UINT token; caller contract.
        let v = unsafe { mpack_unpack_uint(tok) } as Integer;
        // SAFETY: caller contract.
        unsafe { res.write(v) };
        true
    } else if tok.type_ == T::MPACK_TOKEN_SINT {
        // SAFETY: a SINT token; caller contract.
        let v = unsafe { mpack_unpack_sint(tok) } as Integer;
        // SAFETY: caller contract.
        unsafe { res.write(v) };
        true
    } else {
        false
    }
}

unsafe extern "C" fn parse_nop(_parser: *mut mpack_parser_t, _node: *mut mpack_node_t) {}

/// Skip one msgpack object; returns the mpack_parse status.
///
/// # Safety
/// `*data` holds `*size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack_skip(data: *mut *const c_char, size: *mut usize) -> c_int {
    // SAFETY: all-zero is valid storage for mpack_parser_init to fill.
    let mut parser: mpack_parser_t = unsafe { core::mem::zeroed() };
    // SAFETY: a local parser.
    unsafe { mpack_parser_init(&mut parser, 0) };

    // SAFETY: caller contract; the callbacks do nothing.
    unsafe { mpack_parse(&mut parser, data, size, Some(parse_nop), Some(parse_nop)) }
}

/// kv_concat_len: append `len` bytes, growing like kv_ensure_space.
///
/// # Safety
/// `v` is a valid kvec; `src` holds `len` bytes.
unsafe fn kv_concat_len(v: &mut AdditionalDataBuilder, src: *const c_char, len: usize) {
    if len > 0 {
        assert!(len <= usize::MAX - v.size);
        if v.capacity < v.size + len {
            // kv_roundup32
            let mut x = v.size + len;
            x -= 1;
            x |= x >> 1;
            x |= x >> 2;
            x |= x >> 4;
            x |= x >> 8;
            x |= x >> 16;
            x += 1;
            v.capacity = x;
            // SAFETY: the kvec's own allocation (or NULL).
            v.items = unsafe { xrealloc(v.items.cast::<c_void>(), v.capacity) }.cast::<c_char>();
        }
        assert!(!v.items.is_null());
        // SAFETY: room for `len` more bytes; `src` is a separate buffer.
        unsafe { core::ptr::copy_nonoverlapping(src, v.items.wrapping_add(v.size), len) };
        v.size += len;
    }
}

/// Append one raw item to the shada "additional data" blob.
///
/// # Safety
/// `ad` is a valid kvec; `data` holds `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn push_additional_data(
    ad: *mut AdditionalDataBuilder,
    data: *const c_char,
    size: usize,
) {
    // SAFETY: caller contract.
    let ad = unsafe { &mut *ad };
    if ad.size == 0 {
        let init = [0u8; core::mem::size_of::<AdditionalDataHeader>()];
        // SAFETY: a local buffer.
        unsafe { kv_concat_len(ad, init.as_ptr().cast::<c_char>(), init.len()) };
    }
    let a = ad.items.cast::<AdditionalDataHeader>();
    // SAFETY: the header written above; the kvec may be unaligned for it,
    // so read and write it unaligned.
    let mut hdr = unsafe { a.read_unaligned() };
    hdr.nitems += 1;
    hdr.nbytes = hdr.nbytes.wrapping_add(size as u32);
    // SAFETY: as above.
    unsafe { a.write_unaligned(hdr) };
    // SAFETY: caller contract.
    unsafe { kv_concat_len(ad, data, size) };
}

/// The fixed part of C's `AdditionalData` (whose `char data[]` bindgen
/// cannot express): two counters in front of the raw items.
#[repr(C)]
#[derive(Clone, Copy)]
struct AdditionalDataHeader {
    nitems: u32,
    nbytes: u32,
}
const _: () =
    assert!(core::mem::size_of::<AdditionalDataHeader>() == core::mem::size_of::<AdditionalData>());

/// `arena_printf(NULL, fmt, (int)key.size, key.data).data`
fn key_error(fmt: &core::ffi::CStr, key: &NvimString) -> *mut c_char {
    // SAFETY: `fmt` takes one "%.*s" (an int and a char pointer).
    unsafe {
        arena_printf(
            core::ptr::null_mut(),
            fmt.as_ptr(),
            key.size as c_int,
            key.data,
        )
    }
    .data
}

/// `xstrdup(s)`
fn dup(s: &core::ffi::CStr) -> *mut c_char {
    // SAFETY: a NUL-terminated literal.
    unsafe { xstrdup(s.as_ptr()) }
}

// currently only used for shada, so not re-entrant like unpacker_parse_redraw
/// Decode a msgpack map into the keyset `retval`, using `hashy` to find
/// fields. Unknown keys go to `ad` (if not NULL).
///
/// # Safety
/// `retval` is a keyset that `hashy` describes; `*data` holds `*size`
/// bytes; `error` is valid for writes; `ad` is NULL or a valid kvec.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unpack_keydict(
    retval: *mut c_void,
    hashy: FieldHashfn,
    ad: *mut AdditionalDataBuilder,
    data: *mut *const c_char,
    size: *mut usize,
    error: *mut *mut c_char,
) -> bool {
    let ks = retval.cast::<OptKeySet>();
    // SAFETY: all-zero is a valid token.
    let mut tok: mpack_token_t = unsafe { core::mem::zeroed() };

    // SAFETY: caller contract.
    let result = unsafe { mpack_rtoken(data, size, &mut tok) };
    if result != 0 || tok.type_ != T::MPACK_TOKEN_MAP {
        // SAFETY: caller contract.
        unsafe { error.write(dup(c"is not a dict")) };
        return false;
    }

    let map_size = tok.length as usize;
    let hashy = hashy.expect("unpack_keydict: no hash function");

    for _ in 0..map_size {
        // SAFETY: caller contract.
        let item_start = unsafe { data.read() };
        // TODO(bfredl): we could specialize a hot path for FIXSTR here
        // SAFETY: caller contract.
        let key = unsafe { unpack_string(data, size) };
        if key.data.is_null() {
            // SAFETY: caller contract; no format directives.
            let e = unsafe {
                arena_printf(
                    core::ptr::null_mut(),
                    c"has key value which is not a string".as_ptr(),
                )
            };
            // SAFETY: caller contract.
            unsafe { error.write(e.data) };
            return false;
        } else if key.size == 0 {
            // SAFETY: as above.
            let e = unsafe { arena_printf(core::ptr::null_mut(), c"has empty key".as_ptr()) };
            // SAFETY: caller contract.
            unsafe { error.write(e.data) };
            return false;
        }
        // SAFETY: the keyset's hash function; `key` holds key.size bytes.
        let field = unsafe { hashy(key.data, key.size) };

        if field.is_null() {
            // SAFETY: caller contract.
            let status = unsafe { unpack_skip(data, size) };
            if status != 0 {
                return false;
            }

            if !ad.is_null() {
                // SAFETY: caller contract.
                let end = unsafe { data.read() };
                let n = end as usize - item_start as usize;
                // SAFETY: `item_start` holds the `n` bytes just consumed.
                unsafe { push_additional_data(ad, item_start, n) };
            }
            continue;
        }
        // SAFETY: a static KeySetLink entry.
        let field = unsafe { &*field };

        assert!(field.opt_index >= 0);
        let flag: u64 = 1u64 << field.opt_index;
        // SAFETY: every keyset starts with OptKeySet.
        let is_set = unsafe { &mut (*ks).is_set_ };
        if *is_set & flag != 0 {
            // SAFETY: caller contract.
            unsafe { error.write(dup(c"duplicate key")) };
            return false;
        }
        *is_set |= flag;

        // SAFETY: the field's offset inside the keyset.
        let mem = unsafe { retval.cast::<u8>().add(field.ptr_off) };
        match field.type_ {
            t if t == ObjectType::kObjectTypeBoolean as c_int => {
                // SAFETY: caller contract.
                let d = unsafe { data.read() };
                // SAFETY: caller contract.
                let s = unsafe { size.read() };
                // SAFETY: `d` holds `s` bytes (read only when s > 0).
                let b = if s == 0 { 0 } else { (unsafe { *d }) as u8 };
                if s == 0 || (b & 0xfe) != 0xc2 {
                    let msg = c"has %.*s key value which is not a boolean";
                    // SAFETY: caller contract.
                    unsafe { error.write(key_error(msg, &key)) };
                    return false;
                }
                // SAFETY: a Boolean field; `d` holds at least one byte.
                unsafe { mem.cast::<bool>().write(b & 0x01 != 0) };
                // SAFETY: caller contract; one byte consumed.
                unsafe { data.write(d.wrapping_add(1)) };
                // SAFETY: as above.
                unsafe { size.write(s - 1) };
            }
            t if t == ObjectType::kObjectTypeInteger as c_int => {
                // SAFETY: caller contract; an Integer field.
                if !unsafe { unpack_integer(data, size, mem.cast::<Integer>()) } {
                    let msg = c"has %.*s key value which is not an integer";
                    // SAFETY: caller contract.
                    unsafe { error.write(key_error(msg, &key)) };
                    return false;
                }
            }
            t if t == ObjectType::kObjectTypeString as c_int => {
                // SAFETY: caller contract.
                let val = unsafe { unpack_string(data, size) };
                if val.data.is_null() {
                    let msg = c"has %.*s key value which is not a binary";
                    // SAFETY: caller contract.
                    unsafe { error.write(key_error(msg, &key)) };
                    return false;
                }
                // SAFETY: a String field.
                unsafe { mem.cast::<NvimString>().write(val) };
            }
            K_UNPACK_TYPE_STRING_ARRAY => {
                // SAFETY: caller contract.
                let len = unsafe { unpack_array(data, size) };
                if len < 0 {
                    let msg = c"has %.*s key with non-array value";
                    // SAFETY: caller contract.
                    unsafe { error.write(key_error(msg, &key)) };
                    return false;
                }
                // SAFETY: a StringArray field.
                let a = unsafe { &mut *mem.cast::<StringArray>() };
                for _ in 0..len as usize {
                    // SAFETY: caller contract.
                    let item = unsafe { unpack_string(data, size) };
                    if item.data.is_null() {
                        let msg = c"has %.*s array with non-binary value";
                        // SAFETY: caller contract.
                        unsafe { error.write(key_error(msg, &key)) };
                        return false;
                    }
                    // kv_push
                    if a.size == a.capacity {
                        a.capacity = if a.capacity != 0 { a.capacity << 1 } else { 8 };
                        // SAFETY: the array's own allocation (or NULL).
                        a.items = unsafe {
                            xrealloc(
                                a.items.cast::<c_void>(),
                                core::mem::size_of::<NvimString>() * a.capacity,
                            )
                        }
                        .cast::<NvimString>();
                    }
                    // SAFETY: size < capacity.
                    unsafe { a.items.wrapping_add(a.size).write(item) };
                    a.size += 1;
                }
            }
            _ => std::process::abort(), // not supported
        }
    }

    true
}
