//! Rust port of `src/nvim/os/input.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/os/input.rs.h (cbindgen).
//!
//! The OS input buffer (keys from UIs and the API), waiting for input while
//! processing events, CursorHold and 'autocompletedelay' timing, CTRL-C
//! detection, mouse clicks (multiclick) and the breakcheck family.
//!
//! All state here is main-thread only, as in C. It lives in `UnsafeCell`
//! statics that are never borrowed across a call that can process events
//! (those can re-enter, e.g. input_enqueue from an RPC request).

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use nvim_mod_os_time::{os_hrtime, os_realtime};
use nvim_sys::String as NvimString;
use nvim_sys::event::{create_event, loop_process_events, loop_process_events_until};
use nvim_sys::{
    Columns, Loop, MultiQueue, Rows, State, VimVarIndex, apply_autocmds, auto_event,
    before_blocking, ch_before_blocking_events, curbuf, current_ui, did_cursorhold, do_profiling,
    get_mode, get_mouse_button, get_real_state, getout, got_int, input_unanswerable,
    ins_compl_active, ins_compl_autocomplete_elapsed, ins_compl_autocomplete_pending, key_extra,
    loop_poll_events, main_loop, mouse_col, mouse_grid, mouse_row, multiqueue_empty,
    multiqueue_process_events, nlua_is_deferred_safe, p_acl, p_mouset, p_ut, prof_input_end,
    prof_input_start, set_vim_var_nr, silent_mode, state_waiting, trans_special,
    trigger_cursorhold, typebuf, typebuf_changed, typebuf_was_filled, uv_guess_handle,
    uv_handle_type,
};

const K_SPECIAL: u8 = 0x80;
const KS_SPECIAL: u8 = 254;
const KS_EXTRA: u8 = 253;
const KS_MODIFIER: u8 = 252;
const KE_FILLER: u8 = b'X';
const MOD_MASK_CTRL: u8 = 0x04;
const MOD_MASK_2CLICK: u8 = 0x20;
const MOD_MASK_3CLICK: u8 = 0x40;
const MOD_MASK_4CLICK: u8 = 0x60;
const MAX_KEY_CODE_LEN: usize = 6;
const CTRL_C: u8 = 3;
/// FSK_KEYCODE (keycodes.h, anonymous enum)
const FSK_KEYCODE: c_int = 0x01;
/// MODE_INSERT (state_defs.h, anonymous enum)
const MODE_INSERT: c_int = 0x10;
/// MODE_MAX_LENGTH (globals.h)
const MODE_MAX_LENGTH: usize = 4;
/// PROF_YES (globals.h)
const PROF_YES: c_int = 1;

const READ_BUFFER_SIZE: usize = 0xfff;
const INPUT_BUFFER_SIZE: usize = (READ_BUFFER_SIZE * 4) + MAX_KEY_CODE_LEN;
const BREAKCHECK_NS: u64 = 20 * 1_000_000; // 20ms.

/// What inbuf_poll() is doing.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum PollState {
    None = 0,
    /// Polling input; the caller processes `main_loop.events`.
    Input = 1,
    /// Waiting for input; nobody processes `main_loop.events`.
    Blocking = 2,
}

/// `input_buffer` with `input_read_pos`/`input_write_pos` as offsets.
struct InputBuffer {
    buf: [u8; INPUT_BUFFER_SIZE],
    read: usize,
    write: usize,
}

/// Main-thread-only C statics (see the module docs).
struct MainThread<T>(UnsafeCell<T>);
// SAFETY: only touched on the main thread.
unsafe impl<T> Sync for MainThread<T> {}

static INPUT: MainThread<InputBuffer> = MainThread(UnsafeCell::new(InputBuffer {
    buf: [0; INPUT_BUFFER_SIZE],
    read: 0,
    write: 0,
}));

/// The input buffer. Callers must not keep the reference across anything that
/// can process events.
fn input() -> &'static mut InputBuffer {
    // SAFETY: main thread only; every caller drops the reference before
    // calling out (see the module docs).
    unsafe { &mut *INPUT.0.get() }
}

static POLLING: AtomicI32 = AtomicI32::new(PollState::None as i32);
/// Time (ns) spent waiting for CursorHold event.
static CURSORHOLD_TIME: MainThread<u64> = MainThread(UnsafeCell::new(0));
/// tb_change_cnt when waiting started
static CURSORHOLD_TB_CHANGE_CNT: AtomicI32 = AtomicI32::new(0);
static BREAKCHECK_COUNT: AtomicU32 = AtomicU32::new(0);

fn polling() -> PollState {
    match POLLING.load(Relaxed) {
        1 => PollState::Input,
        2 => PollState::Blocking,
        _ => PollState::None,
    }
}

fn set_polling(p: PollState) {
    POLLING.store(p as i32, Relaxed);
}

fn cursorhold_time() -> u64 {
    // SAFETY: main thread only.
    unsafe { CURSORHOLD_TIME.0.get().read() }
}

fn set_cursorhold_time(t: u64) {
    // SAFETY: main thread only.
    unsafe { CURSORHOLD_TIME.0.get().write(t) };
}

fn main_loop_ptr() -> *mut Loop {
    &raw mut main_loop
}

fn main_loop_events() -> *mut MultiQueue {
    // SAFETY: main_loop is initialized before input is read; main thread only.
    unsafe { main_loop.events }
}

/// `got_int`, read afresh (event callbacks set it).
fn got_int_now() -> bool {
    // SAFETY: a C global, main thread only.
    unsafe { (&raw const got_int).read_volatile() }
}

fn set_got_int() {
    // SAFETY: a C global, main thread only.
    unsafe { got_int = true };
}

unsafe extern "C" fn cursorhold_event(_argv: *mut *mut c_void) {
    // SAFETY: a C global, main thread only.
    let state = unsafe { State };
    let event = if state & MODE_INSERT != 0 {
        auto_event::EVENT_CURSORHOLDI
    } else {
        auto_event::EVENT_CURSORHOLD
    };
    // SAFETY: as above.
    let buf = unsafe { curbuf };
    // SAFETY: an autocmd event for the current buffer, no file names.
    unsafe {
        apply_autocmds(
            event,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            false,
            buf,
        )
    };
    // SAFETY: as above.
    unsafe { did_cursorhold = true };
}

fn create_cursorhold_event(events_enabled: bool) {
    // If events are enabled and the queue has any items, this function should not
    // have been called (`inbuf_poll` would return true).
    // TODO(tarruda): Cursorhold should be implemented as a timer set during the
    // `state_check` callback for the states where it can be triggered.
    // SAFETY: main_loop's queue.
    debug_assert!(!events_enabled || unsafe { multiqueue_empty(main_loop_events()) });
    // SAFETY: main_loop's queue; the event takes no arguments.
    unsafe {
        create_event(
            main_loop_events(),
            cursorhold_event,
            &[core::ptr::null_mut()],
        )
    };
}

fn reset_cursorhold_wait(tb_change_cnt: c_int) {
    set_cursorhold_time(0);
    CURSORHOLD_TB_CHANGE_CNT.store(tb_change_cnt, Relaxed);
}

/// TRY_READ(): reads available input into `buf`, if any (the C macro returned
/// from input_get).
///
/// # Safety
/// `buf` has room for `maxlen` bytes when `maxlen > 0`.
unsafe fn try_read(buf: *mut u8, maxlen: c_int, tb_change_cnt: c_int) -> Option<c_int> {
    if maxlen != 0 && input_available() != 0 {
        reset_cursorhold_wait(tb_change_cnt);
        let to_read = (maxlen as usize).min(input_available());
        let inp = input();
        // SAFETY: caller contract; `to_read` bytes are available.
        unsafe {
            core::ptr::copy_nonoverlapping(inp.buf.as_ptr().wrapping_add(inp.read), buf, to_read)
        };
        inp.read += to_read;
        // This is safe because INPUT_BUFFER_SIZE fits in an int.
        debug_assert!(to_read <= c_int::MAX as usize);
        return Some(to_read as c_int);
    }
    None
}

/// Reads OS input into `buf`, and consumes pending events while waiting (if `ms != 0`).
///
/// - Consumes available input received from the OS.
/// - Consumes pending events.
/// - Manages CursorHold events.
/// - Handles EOF conditions.
///
/// Originally based on the Vim `mch_inchar` function.
///
/// @param buf Buffer to store consumed input.
/// @param maxlen Maximum bytes to read into `buf`, or 0 to skip reading.
/// @param ms Timeout in milliseconds. -1 for indefinite wait, 0 for no wait.
/// @param tb_change_cnt Used to detect when typeahead changes.
/// @param events (optional) Events to process.
/// @return Bytes read into buf, or 0 if no input was read
///
/// # Safety
/// `buf` has room for `maxlen` bytes (or `maxlen` is 0); `events` is NULL or a
/// valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn input_get(
    buf: *mut u8,
    maxlen: c_int,
    ms: c_int,
    tb_change_cnt: c_int,
    events: *mut MultiQueue,
) -> c_int {
    debug_assert!((maxlen > 0 && !buf.is_null()) || maxlen == 0);
    // This check is needed so that feeding typeahead from RPC can prevent CursorHold.
    if tb_change_cnt != CURSORHOLD_TB_CHANGE_CNT.load(Relaxed) {
        reset_cursorhold_wait(tb_change_cnt);
    }

    // SAFETY: caller contract.
    if let Some(n) = unsafe { try_read(buf, maxlen, tb_change_cnt) } {
        return n;
    }

    if ms >= 0 {
        // SAFETY: caller contract.
        if !unsafe { inbuf_poll(ms, events) } {
            return 0;
        }
    } else {
        let wait_start = os_hrtime();
        // SAFETY: an option value, main thread only.
        let (ut, acl) = (unsafe { p_ut }, unsafe { p_acl });
        set_cursorhold_time(cursorhold_time().min((ut as u64).wrapping_mul(1_000_000)));
        // When an autocomplete is pending, wake at the sooner of
        // 'autocompletedelay' and 'updatetime' so the delay does not postpone
        // CursorHold.  Once CursorHold has fired, only the delay is left.
        // Gate the injection like trigger_cursorhold() so the deferred key
        // cannot fire while outside Insert mode, but do still fire the key
        // when recording a register (gotchars_add_byte() will ignore it).
        // SAFETY: no preconditions (main thread).
        let delay_pending = unsafe { ins_compl_autocomplete_pending() }
            && acl > 0
            // SAFETY: a C global, main thread only.
            && unsafe { typebuf.tb_len } == 0
            // SAFETY: no preconditions.
            && !unsafe { ins_compl_active() }
            // SAFETY: no preconditions.
            && (unsafe { get_real_state() } & MODE_INSERT) != 0;
        // Measure the delay from when it was armed (the keystroke), so a
        // CursorHold returning in between does not push the popup back.
        let mut wait_time: i64 = ut - (cursorhold_time() / 1_000_000) as i64;
        if delay_pending {
            // SAFETY: no preconditions.
            let delay_left = acl - unsafe { ins_compl_autocomplete_elapsed() };
            wait_time = delay_left.max(0).min(wait_time);
        }
        // SAFETY: caller contract.
        if !unsafe { inbuf_poll(wait_time as c_int, events) } {
            if got_int_now() {
                return 0;
            }
            // SAFETY: a C global, main thread only.
            if unsafe { silent_mode } {
                // Ran out of input: exit silent/batch-mode (-es/-Es).
                // SAFETY: no Rust resources are live (plan Q8).
                unsafe { getout(0) };
            }
            // The 'autocompletedelay' expired: trigger the popup.  When
            // 'updatetime' is shorter, fall through to CursorHold instead.
            if delay_pending
                // SAFETY: no preconditions.
                && unsafe { ins_compl_autocomplete_elapsed() } >= acl
                && (buf.is_null() || maxlen >= 3)
                // SAFETY: no preconditions.
                && !unsafe { typebuf_changed(tb_change_cnt) }
            {
                let key = [K_SPECIAL, KS_EXTRA, key_extra::KE_COMPLETE_DELAY as u8];
                if buf.is_null() {
                    // SAFETY: three bytes.
                    unsafe { input_enqueue_raw(key.as_ptr().cast::<c_char>(), 3) };
                    return 0;
                }
                // SAFETY: caller contract; maxlen >= 3.
                unsafe { core::ptr::copy_nonoverlapping(key.as_ptr(), buf, 3) };
                return 3;
            }
            reset_cursorhold_wait(tb_change_cnt);
            // SAFETY: no preconditions.
            if unsafe { trigger_cursorhold() } && !unsafe { typebuf_changed(tb_change_cnt) } {
                create_cursorhold_event(events == main_loop_events());
            } else {
                // SAFETY: no preconditions.
                unsafe { before_blocking() };
                // SAFETY: caller contract.
                unsafe { inbuf_poll(-1, events) };
            }
        } else {
            set_cursorhold_time(
                cursorhold_time().wrapping_add(os_hrtime().wrapping_sub(wait_start)),
            );
        }
    }

    // If input was put directly in typeahead buffer bail out here.
    // SAFETY: no preconditions.
    if unsafe { typebuf_changed(tb_change_cnt) } {
        return 0;
    }

    // SAFETY: caller contract.
    if let Some(n) = unsafe { try_read(buf, maxlen, tb_change_cnt) } {
        return n;
    }

    // If there are events, return the keys directly
    // SAFETY: caller contract.
    if maxlen != 0 && unsafe { pending_events(events) } {
        // SAFETY: caller contract.
        return unsafe { push_event_key(buf, maxlen) };
    }

    0
}

/// Check if a character is available for reading
#[unsafe(no_mangle)]
pub extern "C" fn os_char_avail() -> bool {
    // SAFETY: no queue.
    unsafe { inbuf_poll(0, core::ptr::null_mut()) }
}

/// Polls for fast events, and checks for CTRL-C (`got_int`). No-op during |api-fast|.
///
/// Yields to api-fast requests and luv callbacks! Skip it when code is not prepared to "resume"
/// mid-operation (e.g. RE_NOBREAK). |dev-api-fast|
///
/// This invokes a full libuv loop iteration which can be quite costly.
/// Prefer `line_breakcheck()` if called in a busy inner loop.
///
/// Caller must at least check `got_int` before calling this function again.
/// checking for other low-level input state like `input_available()` might
/// also be relevant (i e to throttle idle processing when user input is
/// available)
#[unsafe(no_mangle)]
pub extern "C" fn os_breakcheck() {
    if got_int_now() {
        return;
    }
    // SAFETY: no preconditions.
    if !unsafe { nlua_is_deferred_safe() } {
        return;
    }
    let ml = main_loop_ptr();
    // SAFETY: main_loop, main thread only.
    let (events, closing) = (unsafe { (*ml).events }, unsafe { (*ml).closing });
    if events.is_null() || closing {
        return;
    }

    // SAFETY: main_loop is initialized (it has a queue).
    unsafe { loop_poll_events(ml, 0) };
}

/// Calls os_breakcheck() if main loop has not polled for 20ms.
/// For loops that check per-line or per-command: CTRL-C is caught after ~20ms or 1 iteration.
#[unsafe(no_mangle)]
pub extern "C" fn line_breakcheck() {
    // SAFETY: main_loop, main thread only.
    let poll_time = unsafe { main_loop.poll_time };
    if os_hrtime().wrapping_sub(poll_time) >= BREAKCHECK_NS {
        os_breakcheck();
    }
}

/// Like line_breakcheck(), but reads the clock less frequently.
/// For tight loops where a call does under ~1µs of work (and doesn't run user code).
#[unsafe(no_mangle)]
pub extern "C" fn fast_breakcheck() {
    let n = BREAKCHECK_COUNT.load(Relaxed).wrapping_add(1);
    BREAKCHECK_COUNT.store(n, Relaxed);
    if n & 1023 == 0 {
        // Read the clock every 1024 calls.
        line_breakcheck();
    }
}

/// Test whether a file descriptor refers to a terminal.
///
/// @param fd File descriptor.
/// @return `true` if file descriptor refers to a terminal.
#[unsafe(no_mangle)]
pub extern "C" fn os_isatty(fd: c_int) -> bool {
    // SAFETY: any fd.
    unsafe { uv_guess_handle(fd) == uv_handle_type::UV_TTY }
}

#[unsafe(no_mangle)]
pub extern "C" fn input_available() -> usize {
    let inp = input();
    inp.write - inp.read
}

fn input_space() -> usize {
    INPUT_BUFFER_SIZE - input().write
}

/// Append `size` bytes of raw input (as much as fits).
///
/// # Safety
/// `data` holds `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn input_enqueue_raw(data: *const c_char, size: usize) {
    let inp = input();
    if inp.read > 0 {
        let available = inp.write - inp.read;
        inp.buf.copy_within(inp.read..inp.write, 0);
        inp.read = 0;
        inp.write = available;
    }

    let to_write = size.min(INPUT_BUFFER_SIZE - inp.write);
    // SAFETY: caller contract; `to_write` bytes fit after `write`. `data` may
    // point into the buffer itself (C used memcpy too), never overlapping
    // the free tail.
    unsafe {
        core::ptr::copy(
            data.cast::<u8>(),
            inp.buf.as_mut_ptr().wrapping_add(inp.write),
            to_write,
        )
    };
    inp.write += to_write;
}

/// Enqueue one byte of raw input.
fn enqueue_byte(b: u8) {
    // SAFETY: one byte.
    unsafe { input_enqueue_raw((&raw const b).cast::<c_char>(), 1) };
}

/// Queue keys (in `<x>` notation) from a UI or the API.
///
/// @return number of bytes of `keys` consumed
#[unsafe(no_mangle)]
pub extern "C" fn input_enqueue(chan_id: u64, keys: NvimString) -> usize {
    // SAFETY: a C global, main thread only.
    unsafe { current_ui = chan_id };

    // If the buffer has been fully drained, rewind the read/write cursors to the
    // start to reclaim tail space. Otherwise a drained-but-not-rewound buffer left
    // pinned within <19 bytes of the top (input_get() advances input_read_pos but
    // never rewinds it) would fail the `input_space() >= 19` gate below forever,
    // silently dropping all further input and freezing the editor.
    {
        let inp = input();
        if inp.read == inp.write {
            inp.read = 0;
            inp.write = 0;
        }
    }
    let old_available = input_available();

    if keys.size > 0 {
        // SAFETY: a v: variable and a number.
        unsafe { set_vim_var_nr(VimVarIndex::VV_USERACTIVE, os_realtime()) };
    }

    let mut ptr: *const c_char = keys.data;
    let end = keys.data.wrapping_add(keys.size);

    while input_space() >= 19 && ptr < end {
        // A "<x>" form occupies at least 1 characters, and produces up
        // to 19 characters (1 + 5 * 3 for the char and 3 for a modifier).
        // In the case of K_SPECIAL (0x80), 3 bytes are escaped and needed,
        // but since the keys are UTF-8, so the first byte cannot be
        // K_SPECIAL (0x80).
        let mut buf = [0u8; 19];
        // Do not simplify the keys here. Simplification will be done later.
        // SAFETY: `ptr..end` is inside `keys`; `buf` has room for 19 bytes.
        let new_size = unsafe {
            trans_special(
                &mut ptr,
                end as usize - ptr as usize,
                buf.as_mut_ptr().cast::<c_char>(),
                FSK_KEYCODE,
                true,
                core::ptr::null_mut(),
            )
        };

        if new_size > 0 {
            // SAFETY: `ptr` is inside the NUL-terminated `keys`; `buf` as above.
            let new_size = unsafe { handle_mouse_event(&mut ptr, &mut buf, new_size) };
            if new_size > 0 {
                // SAFETY: `new_size` <= 19 bytes of `buf`.
                unsafe { input_enqueue_raw(buf.as_ptr().cast::<c_char>(), new_size as usize) };
            }
            continue;
        }

        // SAFETY: ptr < end.
        if unsafe { ptr.read() } == b'<' as c_char {
            let old_ptr = ptr;
            // Invalid or incomplete key sequence, skip until the next '>' or *end.
            loop {
                ptr = ptr.wrapping_add(1);
                // SAFETY: ptr < end here.
                if !(ptr < end && unsafe { ptr.read() } != b'>' as c_char) {
                    break;
                }
            }
            // SAFETY: ptr <= end, and keys is NUL-terminated at end (API strings are).
            if unsafe { ptr.read() } != b'>' as c_char {
                // Incomplete key sequence, return without consuming.
                ptr = old_ptr;
                break;
            }
            ptr = ptr.wrapping_add(1);
            continue;
        }

        // copy the character, escaping K_SPECIAL
        // SAFETY: ptr < end.
        let c = unsafe { ptr.read() } as u8;
        if c == K_SPECIAL {
            enqueue_byte(K_SPECIAL);
            enqueue_byte(KS_SPECIAL);
            enqueue_byte(KE_FILLER);
        } else {
            enqueue_byte(c);
        }
        ptr = ptr.wrapping_add(1);
    }

    let rv = ptr as usize - keys.data as usize;
    process_ctrl_c(old_available);
    rv
}

/// check_multiclick()'s function-local statics.
struct Multiclick {
    num_clicks: c_int,
    code: c_int,
    grid: c_int,
    col: c_int,
    row: c_int,
    /// time of previous mouse click
    time: u64,
}

static MULTICLICK: MainThread<Multiclick> = MainThread(UnsafeCell::new(Multiclick {
    num_clicks: 0,
    code: 0,
    grid: 0,
    col: 0,
    row: 0,
    time: 0,
}));

fn check_multiclick(code: c_int, grid: c_int, row: c_int, col: c_int, skip_event: &mut bool) -> u8 {
    use key_extra::{KE_MOUSEDOWN, KE_MOUSEMOVE, KE_MOUSERIGHT};
    if code >= KE_MOUSEDOWN as c_int && code <= KE_MOUSERIGHT as c_int {
        return 0;
    }
    // SAFETY: main thread only; nothing below calls out while it is held
    // except get_mouse_button/os_hrtime, which don't come back here.
    let o = unsafe { &mut *MULTICLICK.0.get() };

    let no_move = o.grid == grid && o.col == col && o.row == row;
    let (mut is_click, mut is_drag) = (false, false);
    // SAFETY: two writable flags.
    unsafe { get_mouse_button(code, &mut is_click, &mut is_drag) };

    if is_drag && no_move {
        *skip_event = true;
        return 0;
    }

    if is_click {
        // For click events the number of clicks is updated.
        let mouse_time = os_hrtime(); // time of current mouse click (ns)
        // Compute the time elapsed since the previous mouse click.
        let timediff = mouse_time.wrapping_sub(o.time);
        // Convert 'mousetime' from ms to ns.
        // SAFETY: an option value, main thread only.
        let mouset = (unsafe { p_mouset } as u64).wrapping_mul(1_000_000);
        if code == o.code && no_move && timediff < mouset && o.num_clicks != 4 {
            o.num_clicks += 1;
        } else {
            o.num_clicks = 1;
        }
        o.code = code;
        o.time = mouse_time;
    } else if !no_move {
        // For drag and release events the number of clicks is kept.
        // However, if the mouse has moved, the next click should reset the click count.
        o.code = code;
    }

    o.grid = grid;
    o.col = col;
    o.row = row;

    let mut modifiers = 0;
    if code != KE_MOUSEMOVE as c_int {
        if o.num_clicks == 2 {
            modifiers |= MOD_MASK_2CLICK;
        } else if o.num_clicks == 3 {
            modifiers |= MOD_MASK_3CLICK;
        } else if o.num_clicks == 4 {
            modifiers |= MOD_MASK_4CLICK;
        }
    }
    modifiers
}

/// `sscanf(s, "<%d,%d>%n", &col, &row, &advance)` as glibc does it: returns
/// (col, row, advance) only when the whole pattern matched.
fn scan_mouse_pos(s: &[u8]) -> Option<(c_int, c_int, usize)> {
    /// One `%d`: optional white space, an optional sign, then digits;
    /// glibc converts through a long and stores it truncated to int.
    fn int_at(s: &[u8], mut i: usize) -> Option<(c_int, usize)> {
        while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r') {
            i += 1;
        }
        let neg = match s.get(i) {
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
        while let Some(d) = s.get(i).filter(|c| c.is_ascii_digit()) {
            v = v.saturating_mul(10).saturating_add(i64::from(d - b'0'));
            i += 1;
        }
        if i == start {
            return None;
        }
        let v = if neg { v.saturating_neg() } else { v };
        Some((v as c_int, i))
    }
    if s.first() != Some(&b'<') {
        return None;
    }
    let (col, i) = int_at(s, 1)?;
    if s.get(i) != Some(&b',') {
        return None;
    }
    let (row, i) = int_at(s, i + 1)?;
    if s.get(i) != Some(&b'>') {
        return None;
    }
    Some((col, row, i + 1))
}

/// Mouse event handling code (extract row/col if available and detect multiple clicks)
///
/// # Safety
/// `*ptr` points into a NUL-terminated string.
unsafe fn handle_mouse_event(ptr: &mut *const c_char, buf: &mut [u8; 19], bufsize: u32) -> u32 {
    use key_extra::{
        KE_LEFTMOUSE, KE_MOUSEDOWN, KE_MOUSEMOVE, KE_MOUSERIGHT, KE_RIGHTRELEASE, KE_X1MOUSE,
        KE_X2RELEASE,
    };
    let mut bufsize = bufsize;
    let (mut mouse_code, mut type_) = (0 as c_int, 0 as c_int);

    if bufsize == 3 {
        mouse_code = c_int::from(buf[2]);
        type_ = c_int::from(buf[1]);
    } else if bufsize == 6 {
        // prefixed with K_SPECIAL KS_MODIFIER mod
        mouse_code = c_int::from(buf[5]);
        type_ = c_int::from(buf[4]);
    }

    let in_range = |lo: u32, hi: u32| mouse_code >= lo as c_int && mouse_code <= hi as c_int;
    if type_ != c_int::from(KS_EXTRA)
        || !(in_range(KE_LEFTMOUSE, KE_RIGHTRELEASE)
            || in_range(KE_X1MOUSE, KE_X2RELEASE)
            || in_range(KE_MOUSEDOWN, KE_MOUSERIGHT)
            || mouse_code == KE_MOUSEMOVE as c_int)
    {
        return bufsize;
    }

    // A <[COL],[ROW]> sequence can follow and will set the mouse_row/mouse_col
    // global variables. This is ugly but its how the rest of the code expects to
    // find mouse coordinates, and it would be too expensive to refactor this
    // now.
    // SAFETY: caller contract.
    let rest = unsafe { CStr::from_ptr(*ptr) }.to_bytes();
    if let Some((mut col, mut row, advance)) = scan_mouse_pos(rest) {
        if col >= 0 && row >= 0 {
            // Make sure the mouse position is valid.  Some terminals may
            // return weird values.
            // SAFETY: C globals, main thread only.
            let (columns, rows) = (unsafe { Columns }, unsafe { Rows });
            if col >= columns {
                col = columns - 1;
            }
            if row >= rows {
                row = rows - 1;
            }
            // SAFETY: as above.
            unsafe { mouse_grid = 0 };
            // SAFETY: as above.
            unsafe { mouse_row = row };
            // SAFETY: as above.
            unsafe { mouse_col = col };
        }
        *ptr = ptr.wrapping_add(advance);
    }

    let mut skip_event = false;
    // SAFETY: C globals, main thread only.
    let (g, r, c) = (unsafe { mouse_grid }, unsafe { mouse_row }, unsafe {
        mouse_col
    });
    let modifiers = check_multiclick(mouse_code, g, r, c, &mut skip_event);
    if skip_event {
        return 0;
    }

    if modifiers != 0 {
        if buf[1] != KS_MODIFIER {
            // no modifiers in the buffer yet, shift the bytes 3 positions
            buf.copy_within(0..3, 3);
            // add the modifier sequence
            buf[0] = K_SPECIAL;
            buf[1] = KS_MODIFIER;
            buf[2] = modifiers;
            bufsize += 3;
        } else {
            buf[2] |= modifiers;
        }
    }

    bufsize
}

/// Queue a mouse event from a UI.
#[unsafe(no_mangle)]
pub extern "C" fn input_enqueue_mouse(
    code: c_int,
    modifier: u8,
    grid: c_int,
    row: c_int,
    col: c_int,
) {
    let mut skip_event = false;
    let modifier = modifier | check_multiclick(code, grid, row, col, &mut skip_event);
    if skip_event {
        return;
    }
    let mut buf = [0u8; 7];
    let mut p = 0;
    if modifier != 0 {
        buf[0] = K_SPECIAL;
        buf[1] = KS_MODIFIER;
        buf[2] = modifier;
        p = 3;
    }
    buf[p] = K_SPECIAL;
    buf[p + 1] = KS_EXTRA;
    buf[p + 2] = code as u8;

    // SAFETY: C globals, main thread only.
    unsafe { mouse_grid = grid };
    // SAFETY: as above.
    unsafe { mouse_row = row };
    // SAFETY: as above.
    unsafe { mouse_col = col };

    let written = 3 + p;
    // SAFETY: `written` bytes of `buf`.
    unsafe { input_enqueue_raw(buf.as_ptr().cast::<c_char>(), written) };
}

/// @return true if the main loop is blocked and waiting for input.
#[unsafe(no_mangle)]
pub extern "C" fn input_blocking() -> bool {
    polling() == PollState::Blocking
}

/// Whether Nvim is waiting for user input.
#[unsafe(no_mangle)]
pub extern "C" fn input_waiting() -> bool {
    // SAFETY: a C global, main thread only.
    (unsafe { state_waiting }) && polling() != PollState::None
}

/// inbuf_poll()'s `did_log`: log once (the interrupt may be caught...).
static DID_LOG: AtomicBool = AtomicBool::new(false);

/// Checks for (but does not read) available input, and consumes `main_loop.events` while waiting.
/// Stops waiting on interrupt (`got_int`).
///
/// @param ms Timeout in milliseconds. -1 for indefinite wait, 0 for no wait.
/// @param events (optional) Queue to check for pending events.
/// @return true if input or events are available.
///
/// # Safety
/// `events` is NULL or a valid queue.
unsafe fn inbuf_poll(ms: c_int, events: *mut MultiQueue) -> bool {
    // SAFETY: caller contract.
    if unsafe { os_input_ready(events) } {
        return true;
    }

    if ms == 0 {
        let prev = polling(); // Save/restore, in case of nested wait.
        set_polling(PollState::Input);
        // SAFETY: main_loop is initialized; nothing is held across the call.
        unsafe { loop_process_events(main_loop_ptr(), core::ptr::null_mut(), 0) };
        set_polling(prev);
        // SAFETY: caller contract.
        return unsafe { os_input_ready(events) };
    }

    // SAFETY: a C global, main thread only.
    let profiling = || unsafe { do_profiling } == PROF_YES;
    if profiling() {
        // SAFETY: no preconditions.
        unsafe { prof_input_start() };
    }

    set_polling(if events == main_loop_events() {
        PollState::Input
    } else {
        PollState::Blocking
    });
    if polling() == PollState::Blocking {
        // The pending input provoked a blocking wait. Do special events now. #6247
        // SAFETY: a C global, main thread only.
        let q = unsafe { ch_before_blocking_events };
        // SAFETY: the channel module's queue.
        unsafe { multiqueue_process_events(q) };
    }
    if cfg!(debug_assertions) {
        nvim_sys::dlog!(
            "inbuf_poll",
            "blocking... events={}",
            if events.is_null() { "false" } else { "true" }
        );
    }
    let until = move || {
        // SAFETY: caller contract.
        (unsafe { os_input_ready(events) })
            || got_int_now()
            // SAFETY: no preconditions.
            || unsafe { input_unanswerable() }
    };
    // SAFETY: main_loop is initialized; nothing is held across the wait.
    unsafe {
        loop_process_events_until(main_loop_ptr(), core::ptr::null_mut(), i64::from(ms), until)
    };
    set_polling(PollState::None);

    if profiling() {
        // SAFETY: no preconditions.
        unsafe { prof_input_end() };
    }

    // SAFETY: no preconditions; caller contract.
    if !got_int_now() && unsafe { input_unanswerable() } && !unsafe { os_input_ready(events) } {
        // Nvim is exiting: instead of waiting forever, dismiss the prompt and interrupt the code that
        // prompted. Skips remaining exit autocmds.
        if !DID_LOG.swap(true, Relaxed) {
            let mut mode = [0 as c_char; MODE_MAX_LENGTH];
            // SAFETY: a buffer of MODE_MAX_LENGTH bytes.
            unsafe { get_mode(mode.as_mut_ptr()) };
            // SAFETY: get_mode NUL-terminates.
            let mode = unsafe { CStr::from_ptr(mode.as_ptr()) };
            nvim_sys::wlog!(
                "inbuf_poll",
                "Interrupted prompt (mode={}): user input is unlikely",
                mode.to_string_lossy()
            );
        }
        set_got_int();
    }

    // SAFETY: caller contract.
    unsafe { os_input_ready(events) }
}

/// Converts the last CTRL-C in the input enqueued after `start` into an interrupt: consumes it and
/// all input before it (typeahead), and sets `got_int`. Unless input_waiting(): then it's a key.
fn process_ctrl_c(start: usize) {
    if input_waiting() {
        return;
    }

    let inp = input();
    let avail = &inp.buf[inp.read..inp.write];
    // Reverse-search input for CTRL-C.
    for i in (start..avail.len()).rev() {
        let c = avail[i];
        if c == CTRL_C
            || (c == b'C'
                && i >= 3
                && avail[i - 3] == K_SPECIAL
                && avail[i - 2] == KS_MODIFIER
                && avail[i - 1] == MOD_MASK_CTRL)
        {
            inp.read += i + 1;
            set_got_int();
            return;
        }
    }
}

/// push_event_key()'s `key_idx`.
static KEY_IDX: AtomicU32 = AtomicU32::new(0);

/// Pushes bytes from the "event" key sequence (KE_EVENT) partially between calls to input_get when
/// `maxlen < 3`.
///
/// # Safety
/// `buf` has room for `maxlen` (> 0) bytes.
unsafe fn push_event_key(buf: *mut u8, maxlen: c_int) -> c_int {
    const KEY: [u8; 3] = [K_SPECIAL, KS_EXTRA, key_extra::KE_EVENT as u8];
    let mut key_idx = KEY_IDX.load(Relaxed) as usize;
    let mut buf_idx: c_int = 0;

    loop {
        // SAFETY: caller contract; buf_idx < maxlen.
        unsafe { buf.wrapping_add(buf_idx as usize).write(KEY[key_idx]) };
        buf_idx += 1;
        key_idx = (key_idx + 1) % 3;
        if !(key_idx > 0 && buf_idx < maxlen) {
            break;
        }
    }
    KEY_IDX.store(key_idx as u32, Relaxed);

    buf_idx
}

/// Check if there's pending input already in typebuf or `events`
///
/// # Safety
/// `events` is NULL or a valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn os_input_ready(events: *mut MultiQueue) -> bool {
    // SAFETY: a C global, main thread only.
    (unsafe { typebuf_was_filled }) // API call filled typeahead
        || input_available() != 0 // Input buffer filled
        // SAFETY: caller contract.
        || unsafe { pending_events(events) } // Events must be processed
}

/// # Safety
/// `events` is NULL or a valid queue.
unsafe fn pending_events(events: *mut MultiQueue) -> bool {
    // SAFETY: caller contract.
    !events.is_null() && !unsafe { multiqueue_empty(events) }
}

#[cfg(test)]
mod tests {
    use super::scan_mouse_pos;

    #[test]
    fn mouse_pos_like_sscanf() {
        assert_eq!(scan_mouse_pos(b"<3,4>"), Some((3, 4, 5)));
        assert_eq!(scan_mouse_pos(b"<3,4>rest"), Some((3, 4, 5)));
        assert_eq!(scan_mouse_pos(b"< 3, -4>"), Some((3, -4, 8)));
        assert_eq!(scan_mouse_pos(b"<+12,0>"), Some((12, 0, 7)));
        assert_eq!(scan_mouse_pos(b"<3,4"), None);
        assert_eq!(scan_mouse_pos(b"<3 ,4>"), None);
        assert_eq!(scan_mouse_pos(b"<,4>"), None);
        assert_eq!(scan_mouse_pos(b"x<3,4>"), None);
        assert_eq!(scan_mouse_pos(b""), None);
    }
}
