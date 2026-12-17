//! Rust port of `src/nvim/tui/ugrid.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/tui/ugrid.rs.h (cbindgen).
//!
//! The TUI's copy of the screen. `UGrid` and `UCell` stay C types (ugrid.h):
//! the TUI reads cells directly and through `UGRID_FOREACH_CELL`. `cells` is an
//! array of `height` row pointers, each row `width` cells, all from `xmalloc()`
//! / `xcalloc()`.

use core::ffi::{c_int, c_void};
use nvim_sys::{UCell, UGrid, sattr_T, schar_T, xcalloc, xfree, xmalloc};

/// `schar_from_ascii(' ')`: a cell's text is its UTF-8 bytes in memory order.
const BLANK: schar_T = schar_T::from_ne_bytes([b' ', 0, 0, 0]);

/// Converts a non-negative C int (a row, column or size) to an index.
fn idx(v: c_int) -> usize {
    usize::try_from(v).expect("negative grid index")
}

/// The row pointers of a sized grid.
///
/// # Safety
/// `grid.cells` must hold `grid.height` row pointers (`ugrid_resize()`).
unsafe fn rows<'a>(grid: &UGrid) -> &'a [*mut UCell] {
    if grid.height == 0 {
        // A zero-height grid may still have NULL `cells`, which a slice can't hold.
        return &[];
    }
    // SAFETY: the caller guarantees `cells` holds `height` row pointers.
    unsafe { core::slice::from_raw_parts(grid.cells, idx(grid.height)) }
}

/// The `width` cells that `row` points to.
///
/// # Safety
/// `row` must be a row of a sized grid of `width` columns, with no other
/// reference to it alive.
unsafe fn cells_mut<'a>(row: *mut UCell, width: c_int) -> &'a mut [UCell] {
    // SAFETY: forwarded from the caller.
    unsafe { core::slice::from_raw_parts_mut(row, idx(width)) }
}

/// Frees the rows and the row array, if any, and leaves `cells` NULL.
///
/// # Safety
/// `grid.cells` must be NULL or hold `height` rows from `ugrid_resize()`.
unsafe fn destroy_cells(grid: &mut UGrid) {
    if grid.cells.is_null() {
        return;
    }
    // SAFETY: not NULL, so it holds `height` rows (caller).
    for &row in unsafe { rows(grid) } {
        // SAFETY: each row came from xcalloc() and is freed once.
        unsafe { xfree(row.cast::<c_void>()) };
    }
    // SAFETY: the row array came from xmalloc() and is freed once.
    unsafe { xfree(grid.cells.cast::<c_void>()) };
    grid.cells = core::ptr::null_mut();
}

/// Sets cells `left..=right` of rows `top..=bot` to a blank with `attr`.
///
/// # Safety
/// The grid must be sized and the region must lie inside it.
unsafe fn clear_region(
    grid: &UGrid,
    top: c_int,
    bot: c_int,
    left: c_int,
    right: c_int,
    attr: sattr_T,
) {
    // An empty region (as in C, where the loops just don't run).
    if top > bot || left > right {
        return;
    }
    // SAFETY: the grid is sized (caller).
    let rows = unsafe { rows(grid) };
    for &row in &rows[idx(top)..=idx(bot)] {
        // SAFETY: a row of this grid, used one at a time.
        let cells = unsafe { cells_mut(row, grid.width) };
        for cell in &mut cells[idx(left)..=idx(right)] {
            cell.data = BLANK;
            cell.attr = attr;
        }
    }
}

/// # Safety
/// `grid` must point to a writable `UGrid`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ugrid_init(grid: *mut UGrid) {
    // SAFETY: the caller guarantees `grid` is writable.
    unsafe { (*grid).cells = core::ptr::null_mut() };
}

/// # Safety
/// `grid` must point to a grid set up by `ugrid_init()`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ugrid_free(grid: *mut UGrid) {
    // SAFETY: the caller guarantees `grid` is valid and not aliased during the call.
    let grid = unsafe { &mut *grid };
    // SAFETY: its cells are NULL or owned rows of the current height.
    unsafe { destroy_cells(grid) };
}

/// Replaces the cells with `height` zeroed rows of `width` cells.
///
/// # Safety
/// `grid` must point to a grid set up by `ugrid_init()`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ugrid_resize(grid: *mut UGrid, width: c_int, height: c_int) {
    // SAFETY: the caller guarantees `grid` is valid and not aliased during the call.
    let grid = unsafe { &mut *grid };
    // SAFETY: the cells are NULL or owned rows of the current height.
    unsafe { destroy_cells(grid) };
    let nrows = idx(height);
    // SAFETY: xmalloc() never returns NULL (it exits Nvim when out of memory).
    let cells = unsafe { xmalloc(nrows * size_of::<*mut UCell>()) }.cast::<*mut UCell>();
    // SAFETY: `cells` was just allocated for `nrows` row pointers and is not shared.
    let slots = unsafe { core::slice::from_raw_parts_mut(cells.cast(), nrows) };
    for slot in slots {
        // SAFETY: xcalloc() never returns NULL and zeroes the cells.
        let row = unsafe { xcalloc(idx(width), size_of::<UCell>()) }.cast::<UCell>();
        *slot = core::mem::MaybeUninit::new(row);
    }
    grid.cells = cells;
    grid.width = width;
    grid.height = height;
}

/// Sets every cell to a blank with attr 0.
///
/// # Safety
/// `grid` must point to a sized grid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ugrid_clear(grid: *mut UGrid) {
    // SAFETY: the caller guarantees `grid` is valid.
    let grid = unsafe { &*grid };
    // SAFETY: the region is the whole grid.
    unsafe { clear_region(grid, 0, grid.height - 1, 0, grid.width - 1, 0) };
}

/// Sets cells `col..endcol` of `row` to a blank with `attr`.
///
/// # Safety
/// `grid` must point to a sized grid and the chunk must lie inside it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ugrid_clear_chunk(
    grid: *mut UGrid,
    row: c_int,
    col: c_int,
    endcol: c_int,
    attr: sattr_T,
) {
    // SAFETY: the caller guarantees `grid` is valid.
    let grid = unsafe { &*grid };
    // SAFETY: the caller keeps the chunk inside the grid.
    unsafe { clear_region(grid, row, row, col, endcol - 1, attr) };
}

/// # Safety
/// `grid` must point to a writable `UGrid`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ugrid_goto(grid: *mut UGrid, row: c_int, col: c_int) {
    // SAFETY: the caller guarantees `grid` is valid and not aliased during the call.
    let grid = unsafe { &mut *grid };
    grid.row = row;
    grid.col = col;
}

/// Moves cells `left..=right` of rows `top..=bot` by `count` rows: up if
/// `count > 0`, down if `count < 0`. Rows uncovered by the move keep their old
/// contents (the caller clears them).
///
/// # Safety
/// `grid` must point to a sized grid, the region must lie inside it, and
/// `|count|` must not exceed the region's height.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ugrid_scroll(
    grid: *mut UGrid,
    top: c_int,
    bot: c_int,
    left: c_int,
    right: c_int,
    count: c_int,
) {
    // SAFETY: the caller guarantees `grid` is valid.
    let grid = unsafe { &*grid };
    // SAFETY: the grid is sized (caller).
    let rows = unsafe { rows(grid) };
    // Compute start/stop/step for the loop below.
    let (start, stop, step) = if count > 0 {
        (top, bot - count + 1, 1)
    } else {
        (bot, top - count - 1, -1)
    };

    let mut i = start;
    while i != stop {
        assert!(right >= left && left >= 0);
        let cols = idx(left)..=idx(right);
        // With count == 0 a row would be copied onto itself, which changes nothing.
        if count != 0 {
            // SAFETY: rows `i` and `i + count` are in the region (caller) and differ.
            let source = unsafe { cells_mut(rows[idx(i + count)], grid.width) };
            // SAFETY: as above; the two rows are distinct allocations.
            let target = unsafe { cells_mut(rows[idx(i)], grid.width) };
            target[cols.clone()].copy_from_slice(&source[cols]);
        }
        i += step;
    }
}
