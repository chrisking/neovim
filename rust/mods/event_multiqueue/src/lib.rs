//! Rust port of `src/nvim/event/multiqueue.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/event/multiqueue.rs.h (cbindgen).
//!
//! Multi-level queue used by the event loop. A queue may have a parent; an event
//! put on a child is also visible on the parent:
//!
//! ```text
//!   parent:  [link→c1] [link→c2] [link→c1]       (one link per child event)
//!   c1:      [e1] [e3]
//!   c2:      [e2]
//! ```
//!
//! Taking from the parent follows the oldest link and takes the *head* of that
//! child (so events come out in put order across children). Taking from a child
//! removes that event's link from the parent. `size` counts the items in a
//! queue's own list, links included.
//!
//! `MultiQueue` is opaque to C (event/defs.h only declares it), so the layout
//! below is private. Each queue is a circular doubly-linked list of items, as
//! the C `QUEUE` was, which keeps removal O(1). Queues, items and one-shot data
//! are allocated with `xmalloc()`, since C holds pointers to them (RULES.md 3).
//!
//! Event handlers run while a queue is being processed and may put events on it
//! (or on others), so no Rust reference into a queue is held across a call into
//! C: everything goes through raw pointers.

use core::ffi::{c_int, c_void};
use core::ptr::null_mut;
use nvim_sys::{Event, MultiQueue, PutCallback, xfree, xmalloc};

/// A list node; the head of a queue's list is a `Node` inside the queue.
#[repr(C)]
struct Node {
    next: *mut Node,
    prev: *mut Node,
}

const UNLINKED: Node = Node {
    next: null_mut(),
    prev: null_mut(),
};

/// An entry in a queue's list. `node` is the first field, so a `*mut Node` of
/// an item is also a `*mut Item`.
#[repr(C)]
struct Item {
    node: Node,
    /// The item is a parent's link to the head of child queue `queue`.
    link: bool,
    /// For a link: the child queue.
    queue: *mut Queue,
    /// For an event: the event.
    event: Event,
    /// For an event on a child: its link in the parent, or NULL.
    parent_item: *mut Item,
}

/// What a `MultiQueue *` points to.
#[repr(C)]
struct Queue {
    parent: *mut Queue,
    /// Head of the circular list of items.
    headtail: Node,
    /// Called on the parent (if any) when an item is enqueued in a child.
    on_put: PutCallback,
    data: *mut c_void,
    /// Number of items in `headtail`, including a parent's links to child items.
    size: usize,
}

/// An event that is on several queues and runs once (`event_create_oneshot()`).
#[repr(C)]
struct MulticastEvent {
    event: Event,
    fired: bool,
    refcount: c_int,
}

const NILEVENT: Event = Event {
    handler: None,
    argv: [null_mut(); 10],
};

/// Allocates `value` with `xmalloc()`.
fn alloc<T>(value: T) -> *mut T {
    // SAFETY: xmalloc() never returns NULL (it exits Nvim when out of memory)
    // and its memory is aligned for any type.
    let p = unsafe { xmalloc(size_of::<T>()) }.cast::<T>();
    // SAFETY: freshly allocated and big enough for a T.
    unsafe { p.write(value) };
    p
}

/// Frees memory from [`alloc`].
///
/// # Safety
/// `p` must come from [`alloc`] and not be used afterwards.
unsafe fn free<T>(p: *mut T) {
    // SAFETY: forwarded from the caller.
    unsafe { xfree(p.cast()) };
}

// The list operations of the C `QUEUE` (lib/queue_defs.h).

/// # Safety
/// `h` must be the head of a valid list.
unsafe fn list_empty(h: *const Node) -> bool {
    // SAFETY: valid (caller).
    let next = unsafe { (*h).next };
    core::ptr::eq(next, h)
}

/// Appends `q` to the list headed by `h`.
///
/// # Safety
/// `h` must head a valid list and `q` must be a valid node not on any list.
unsafe fn list_insert_tail(h: *mut Node, q: *mut Node) {
    // SAFETY: `h` is valid (caller).
    let last = unsafe { (*h).prev };
    // SAFETY: `q` is valid (caller).
    unsafe { (*q).next = h };
    // SAFETY: as above.
    unsafe { (*q).prev = last };
    // SAFETY: `last` is a node of the valid list (possibly `h`).
    unsafe { (*last).next = q };
    // SAFETY: `h` is valid.
    unsafe { (*h).prev = q };
}

/// Unlinks `q` from its list.
///
/// # Safety
/// `q` must be a node of a valid list.
unsafe fn list_remove(q: *mut Node) {
    // SAFETY: valid (caller).
    let prev = unsafe { (*q).prev };
    // SAFETY: valid (caller).
    let next = unsafe { (*q).next };
    // SAFETY: `prev` is a node of the same list.
    unsafe { (*prev).next = next };
    // SAFETY: `next` is a node of the same list.
    unsafe { (*next).prev = prev };
}

/// The head of `this`'s list.
///
/// # Safety
/// `this` must be a valid queue.
unsafe fn head(this: *mut Queue) -> *mut Node {
    // SAFETY: valid (caller); no reference is created.
    unsafe { &raw mut (*this).headtail }
}

/// A new queue with `parent` (or none).
fn new_queue(parent: *mut Queue, on_put: PutCallback, data: *mut c_void) -> *mut MultiQueue {
    let rv = alloc(Queue {
        parent,
        headtail: UNLINKED,
        on_put,
        data,
        size: 0,
    });
    // The empty list's head points to itself, so set it up in place.
    // SAFETY: `rv` is valid.
    let h = unsafe { head(rv) };
    // SAFETY: `h` is inside `rv`.
    unsafe { h.write(Node { next: h, prev: h }) };
    rv.cast()
}

/// The `Queue` behind a C `MultiQueue *`.
fn q(p: *mut MultiQueue) -> *mut Queue {
    p.cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn multiqueue_new(on_put: PutCallback, data: *mut c_void) -> *mut MultiQueue {
    new_queue(null_mut(), on_put, data)
}

/// # Safety
/// `parent` must be a valid queue without a parent (a "root").
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_new_child(parent: *mut MultiQueue) -> *mut MultiQueue {
    // SAFETY: valid (caller).
    let grandparent = unsafe { (*q(parent)).parent };
    assert!(grandparent.is_null()); // parent cannot have a parent, more like a "root"
    new_queue(q(parent), None, null_mut())
}

/// Frees the queue and the items still on it (and their links in the parent).
///
/// # Safety
/// `self_` must be a valid queue; it must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_free(self_: *mut MultiQueue) {
    let this = q(self_);
    assert!(!this.is_null());
    // SAFETY: valid (caller).
    let h = unsafe { head(this) };
    // SAFETY: as above.
    let parent = unsafe { (*this).parent };
    // SAFETY: the list is valid.
    let mut node = unsafe { (*h).next };
    while !core::ptr::eq(node, h) {
        // Read `next` before the node is freed.
        // SAFETY: a node of the list, still allocated.
        let next = unsafe { (*node).next };
        let item = node.cast::<Item>();
        if !parent.is_null() {
            // SAFETY: an event on a child queue has its link in the parent.
            let link = unsafe { (*item).parent_item };
            // SAFETY: the link is a node of the parent's valid list.
            unsafe { list_remove(link.cast()) };
            // SAFETY: the parent is valid.
            unsafe { (*parent).size -= 1 };
            // SAFETY: the link was unlinked and is not used again.
            unsafe { free(link) };
        }
        // SAFETY: a node of this queue's list.
        unsafe { list_remove(node) };
        // SAFETY: unlinked and not used again.
        unsafe { free(item) };
        node = next;
    }
    // SAFETY: the queue is not used afterwards (caller).
    unsafe { free(this) };
}

/// Takes the next event, or a NULL event if the queue is empty.
///
/// # Safety
/// `self_` must be a valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_get(self_: *mut MultiQueue) -> Event {
    // SAFETY: forwarded from the caller.
    if unsafe { multiqueue_empty(self_) } {
        return NILEVENT;
    }
    // SAFETY: valid and not empty.
    unsafe { remove(q(self_)) }
}

/// Puts `event` at the end of the queue (and its link at the end of the
/// parent's), then calls the parent's `on_put`.
///
/// # Safety
/// `self_` must be a valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_put_event(self_: *mut MultiQueue, event: Event) {
    let this = q(self_);
    assert!(!this.is_null());
    // SAFETY: valid (caller).
    unsafe { push(this, event) };
    // SAFETY: valid (caller).
    let parent = unsafe { (*this).parent };
    if !parent.is_null() {
        // SAFETY: the parent of a valid queue is valid.
        let on_put = unsafe { (*parent).on_put };
        // SAFETY: as above.
        let data = unsafe { (*parent).data };
        if let Some(on_put) = on_put {
            // SAFETY: a C callback with the arguments it was registered with.
            unsafe { on_put(parent.cast(), data) };
        }
    }
}

/// Moves every event of `src`, in order, to the end of `dest`.
///
/// # Safety
/// `dest` and `src` must be valid queues.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_move_events(dest: *mut MultiQueue, src: *mut MultiQueue) {
    // SAFETY: valid (caller), each time round the loop.
    while !unsafe { multiqueue_empty(src) } {
        // SAFETY: as above.
        let event = unsafe { multiqueue_get(src) };
        // SAFETY: as above.
        unsafe { multiqueue_put_event(dest, event) };
    }
}

/// Runs every event (including ones that handlers put on the queue meanwhile)
/// until the queue is empty.
///
/// # Safety
/// `self_` must be a valid queue that stays valid while its handlers run.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_process_events(self_: *mut MultiQueue) {
    assert!(!self_.is_null());
    // SAFETY: valid (caller), each time round the loop.
    while !unsafe { multiqueue_empty(self_) } {
        // SAFETY: as above; not empty.
        let mut event = unsafe { remove(q(self_)) };
        if let Some(handler) = event.handler {
            // SAFETY: a C handler called with the argv it was created with.
            unsafe { handler(event.argv.as_mut_ptr()) };
        }
    }
}

/// Drops every event without running it.
///
/// # Safety
/// `self_` must be a valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_purge_events(self_: *mut MultiQueue) {
    assert!(!self_.is_null());
    // SAFETY: valid (caller), each time round the loop.
    while !unsafe { multiqueue_empty(self_) } {
        // SAFETY: as above; not empty.
        unsafe { remove(q(self_)) };
    }
}

/// # Safety
/// `self_` must be a valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_empty(self_: *mut MultiQueue) -> bool {
    let this = q(self_);
    assert!(!this.is_null());
    // SAFETY: valid (caller).
    let h = unsafe { head(this) };
    // SAFETY: the head of a valid list.
    unsafe { list_empty(h) }
}

/// # Safety
/// `self_` must be a valid, empty queue; `new_parent` a valid queue or NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_replace_parent(
    self_: *mut MultiQueue,
    new_parent: *mut MultiQueue,
) {
    // SAFETY: forwarded from the caller.
    assert!(unsafe { multiqueue_empty(self_) });
    // SAFETY: valid (caller).
    unsafe { (*q(self_)).parent = q(new_parent) };
}

/// Gets the count of all events currently in the queue.
///
/// # Safety
/// `self_` must be a valid queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn multiqueue_size(self_: *mut MultiQueue) -> usize {
    // SAFETY: valid (caller).
    unsafe { (*q(self_)).size }
}

/// The event of `item`, removing it (with `remove`) from where it lives.
///
/// For a link: takes the head event of the linked child queue. For an event
/// with a link in the parent: removes that link.
///
/// # Safety
/// `item` must be an item of a valid queue (already unlinked from it).
unsafe fn item_get_event(item: *mut Item, remove: bool) -> Event {
    assert!(!item.is_null());
    // SAFETY: valid (caller).
    if unsafe { (*item).link } {
        // get the next node in the linked queue
        // SAFETY: a link's queue is a valid child queue.
        let linked = unsafe { (*item).queue };
        // SAFETY: as above.
        let lh = unsafe { head(linked) };
        // SAFETY: as above.
        assert!(!unsafe { list_empty(lh) });
        // SAFETY: not empty, so the head's next is an item.
        let child = unsafe { (*lh).next }.cast::<Item>();
        // SAFETY: a valid event item.
        let ev = unsafe { (*child).event };
        // remove the child node
        if remove {
            // SAFETY: a node of the child's list.
            unsafe { list_remove(child.cast()) };
            // SAFETY: valid child queue.
            unsafe { (*linked).size -= 1 };
            // SAFETY: unlinked and not used again.
            unsafe { free(child) };
        }
        ev
    } else {
        // remove the corresponding link node in the parent queue
        // SAFETY: valid (caller).
        let link = unsafe { (*item).parent_item };
        if remove && !link.is_null() {
            // SAFETY: the link is a node of the parent's valid list.
            unsafe { list_remove(link.cast()) };
            // The link's queue is the child; its parent holds the link.
            // SAFETY: a valid link item.
            let child = unsafe { (*link).queue };
            // SAFETY: a valid child queue.
            let parent = unsafe { (*child).parent };
            // SAFETY: a valid parent queue.
            unsafe { (*parent).size -= 1 };
            // SAFETY: unlinked and not used again.
            unsafe { free(link) };
            // SAFETY: valid (caller).
            unsafe { (*item).parent_item = null_mut() };
        }
        // SAFETY: valid (caller).
        unsafe { (*item).event }
    }
}

/// Takes the head item of a non-empty queue and returns its event.
///
/// # Safety
/// `this` must be a valid, non-empty queue.
unsafe fn remove(this: *mut Queue) -> Event {
    // SAFETY: valid (caller).
    let h = unsafe { head(this) };
    // SAFETY: as above.
    assert!(!unsafe { list_empty(h) });
    // SAFETY: as above.
    assert!(unsafe { (*this).size } > 0);
    // SAFETY: not empty, so the head's next is an item.
    let first = unsafe { (*h).next };
    // SAFETY: a node of this list.
    unsafe { list_remove(first) };
    let item = first.cast::<Item>();
    // Only a parent queue has link-nodes.
    // SAFETY: valid item.
    let is_link = unsafe { (*item).link };
    // SAFETY: valid queue.
    let parent = unsafe { (*this).parent };
    assert!(!is_link || parent.is_null());
    // SAFETY: an item just unlinked from a valid queue.
    let ev = unsafe { item_get_event(item, true) };
    // SAFETY: valid queue.
    unsafe { (*this).size -= 1 };
    // SAFETY: unlinked and not used again.
    unsafe { free(item) };
    ev
}

/// Appends `event` to `this`, and a link to it to the parent's list.
///
/// # Safety
/// `this` must be a valid queue.
unsafe fn push(this: *mut Queue, event: Event) {
    let item = alloc(Item {
        node: UNLINKED,
        link: false,
        queue: null_mut(),
        event,
        parent_item: null_mut(),
    });
    // SAFETY: valid queue.
    let h = unsafe { head(this) };
    // SAFETY: the head of a valid list, and a new node.
    unsafe { list_insert_tail(h, item.cast()) };
    // SAFETY: valid queue.
    let parent = unsafe { (*this).parent };
    if !parent.is_null() {
        // push link node to the parent queue
        let link = alloc(Item {
            node: UNLINKED,
            link: true,
            queue: this,
            event: NILEVENT,
            parent_item: null_mut(),
        });
        // SAFETY: valid item.
        unsafe { (*item).parent_item = link };
        // SAFETY: the parent of a valid queue is valid.
        let ph = unsafe { head(parent) };
        // SAFETY: the head of a valid list, and a new node.
        unsafe { list_insert_tail(ph, link.cast()) };
        // SAFETY: valid parent queue.
        unsafe { (*parent).size += 1 };
    }
    // SAFETY: valid queue.
    unsafe { (*this).size += 1 };
}

/// An event that runs `ev` once, the first time any of its `num` copies is
/// processed; the last copy frees it.
#[unsafe(no_mangle)]
pub extern "C" fn event_create_oneshot(ev: Event, num: c_int) -> Event {
    let data = alloc(MulticastEvent {
        event: ev,
        fired: false,
        refcount: num,
    });
    let mut argv = [null_mut(); 10];
    argv[0] = data.cast();
    Event {
        handler: Some(multiqueue_oneshot_event),
        argv,
    }
}

/// Handler of a one-shot event; `argv[0]` is its `MulticastEvent`.
///
/// # Safety
/// `argv` must be the argv of an event from `event_create_oneshot()`.
unsafe extern "C" fn multiqueue_oneshot_event(argv: *mut *mut c_void) {
    // SAFETY: argv[0] is the MulticastEvent (caller).
    let data = unsafe { *argv }.cast::<MulticastEvent>();
    // SAFETY: valid until its refcount drops to 0 below.
    if !unsafe { (*data).fired } {
        // SAFETY: as above.
        unsafe { (*data).fired = true };
        // SAFETY: as above.
        let handler = unsafe { (*data).event.handler };
        if let Some(handler) = handler {
            // Like C, pass the argv stored in `data`.
            // SAFETY: valid; no reference is created.
            let argv = unsafe { &raw mut (*data).event.argv };
            // SAFETY: a C handler called with the argv it was created with.
            unsafe { handler(argv.cast()) };
        }
    }
    // SAFETY: still valid: this copy holds a reference.
    let refcount = unsafe { (*data).refcount } - 1;
    // SAFETY: as above.
    unsafe { (*data).refcount = refcount };
    if refcount == 0 {
        // SAFETY: the last copy; not used again.
        unsafe { free(data) };
    }
}
