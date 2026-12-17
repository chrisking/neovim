//! Rust port of `src/nvim/linematch.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/linematch.rs.h (cbindgen).
//!
//! The linematch algorithm (by Jonathon White) finds the alignment of the lines
//! of a diff block across 2 to 8 buffers that matches the most characters. For
//! n buffers it fills an n-dimensional tensor whose sides are the block lengths
//! plus one: each cell keeps the best score of a path from the origin and every
//! equally good step into it. A path from the far corner back to the origin is
//! then picked, preferring the one with the fewest changes of decision. A
//! decision is a bit set of the buffers whose next line is used in that step.
//!
//! The text comes as `mmfile_t` blocks: lines separated by `'\n'`. Like the C
//! code, the iwhite comparison also reads the byte just after a line (its
//! `'\n'`, or the NUL that terminates a Lua string for the last line); see
//! [`matching_chars_iwhite`].

use core::ffi::c_int;
use nvim_sys::{linenr_T, mmfile_t, xmalloc};

/// At most this many buffers.
const LN_MAX_BUFS: usize = 8;
/// Largest decision: all `LN_MAX_BUFS` bits set.
const LN_DECISION_MAX: usize = (1 << LN_MAX_BUFS) - 1;
/// Characters of a line that take part in matching (plus one, see below).
const MATCH_CHAR_MAX_LEN: usize = 800;

/// One cell of the tensor.
#[derive(Clone)]
struct Node {
    /// Total score of the best paths into this cell.
    lev_score: c_int,
    /// Number of equally good steps into this cell, in `choice`/`decision`.
    path_n: usize,
    /// Memo for [`test_charmatch_paths`], by last decision; -1 = not computed.
    choice_mem: [c_int; LN_DECISION_MAX + 1],
    /// The decision of each step into this cell.
    choice: [c_int; LN_DECISION_MAX],
    /// The cell each step comes from (index into the tensor).
    decision: [usize; LN_DECISION_MAX],
    /// Which step the chosen path takes.
    optimal_choice: usize,
}

impl Node {
    const EMPTY: Node = Node {
        lev_score: 0,
        path_n: 0,
        choice_mem: [-1; LN_DECISION_MAX + 1],
        choice: [0; LN_DECISION_MAX],
        decision: [0; LN_DECISION_MAX],
        optimal_choice: 0,
    };
}

/// The `size` bytes of `m` (empty for NULL or a non-positive size).
///
/// # Safety
/// `m.ptr` must be NULL or point to `m.size` readable bytes.
unsafe fn bytes<'a>(m: &mmfile_t) -> &'a [u8] {
    if m.ptr.is_null() || m.size <= 0 {
        return &[];
    }
    // SAFETY: forwarded from the caller.
    unsafe { core::slice::from_raw_parts(m.ptr.cast::<u8>(), m.size as usize) }
}

/// Length of the first line of `s` (up to the first `'\n'`, or all of it).
fn line_len(s: &[u8]) -> usize {
    s.iter().position(|&c| c == b'\n').unwrap_or(s.len())
}

/// Same as [`matching_chars`] but ignore whitespace (spaces and tabs).
///
/// Like the C code, this copies bytes `0..=len` of each line (len capped at
/// `MATCH_CHAR_MAX_LEN - 1`), i.e. one byte past the line: its `'\n'`, which
/// `matching_chars` then stops at, or for a last line without one, the byte
/// after the text. That byte is the NUL of a Lua string from `vim.text.diff()`
/// and counts as a character; diff mode always ends lines with `'\n'`.
///
/// # Safety
/// `m.ptr` must point to `m.size` readable bytes followed by one more readable
/// byte if the first line has no `'\n'`.
unsafe fn matching_chars_iwhite(m1: &mmfile_t, m2: &mmfile_t) -> c_int {
    let mut p = [[0u8; MATCH_CHAR_MAX_LEN]; 2];
    let mut sizes = [0usize; 2];
    for (k, m) in [m1, m2].into_iter().enumerate() {
        // SAFETY: forwarded from the caller.
        let text = unsafe { bytes(m) };
        let slen = (MATCH_CHAR_MAX_LEN - 1).min(line_len(text));
        let mut pi = 0;
        for i in 0..=slen {
            let e = match text.get(i) {
                Some(&e) => e,
                // SAFETY: the byte right after the text, readable (caller).
                None => {
                    // SAFETY: `i == size`: one past the text, still in its allocation.
                    let after = unsafe { m.ptr.cast::<u8>().add(i) };
                    // SAFETY: that byte is readable (caller).
                    unsafe { after.read() }
                }
            };
            if e != b' ' && e != b'\t' {
                p[k][pi] = e;
                pi += 1;
            }
        }
        sizes[k] = pi;
    }
    matching_chars(&p[0][..sizes[0]], &p[1][..sizes[1]])
}

/// Return matching characters between the first lines of `s1` and `s2` whilst
/// respecting sequence order (longest common subsequence). Consider the case
/// of two strings 'AAACCC' and 'CCCAAA', the return value from this function
/// will be 3, either to match the 3 C's, or the 3 A's.
///
/// Examples:
///   matching_chars("aabc", "acba")               -> 2  // 'a' and 'b' in common
///   matching_chars("123hello567", "he123ll567o") -> 8  // '123', 'll' and '567' in common
///   matching_chars("abcdefg", "gfedcba")         -> 1  // all characters in common,
///                                                      // but only at most 1 in sequence
fn matching_chars(m1: &[u8], m2: &[u8]) -> c_int {
    let s1 = &m1[..(MATCH_CHAR_MAX_LEN - 1).min(line_len(m1))];
    let s2 = &m2[..(MATCH_CHAR_MAX_LEN - 1).min(line_len(m2))];
    // Only two rows of the matrix are kept: the previous one and the current one.
    let mut matrix = [[0 as c_int; MATCH_CHAR_MAX_LEN]; 2];
    let mut icur = 1;
    for &c1 in s1 {
        icur = 1 - icur;
        let [r0, r1] = &mut matrix;
        let (e1, e2) = if icur == 0 { (r0, &*r1) } else { (r1, &*r0) };
        for (j, &c2) in s2.iter().enumerate() {
            // skip char in s1
            if e2[j + 1] > e1[j + 1] {
                e1[j + 1] = e2[j + 1];
            }
            // skip char in s2
            if e1[j] > e1[j + 1] {
                e1[j + 1] = e1[j];
            }
            // compare char in s1 and s2
            if c1 == c2 && e2[j] + 1 > e1[j + 1] {
                e1[j + 1] = e2[j] + 1;
            }
        }
    }
    matrix[icur][s2.len()]
}

/// Count the matching characters between every pair of the lines in `sp`
/// (`None` = that buffer takes no line in this step).
///
/// A match of 3 or more lines is scored like a match of 2: the sum over all
/// pairs is scaled by 2 / (number of pairs).
///
/// # Safety
/// Each line must satisfy [`matching_chars_iwhite`]'s requirement.
unsafe fn count_n_matched_chars(sp: &[Option<mmfile_t>], iwhite: bool) -> c_int {
    let mut matched_chars = 0;
    let mut matched = 0;
    for (i, a) in sp.iter().enumerate() {
        for b in &sp[i + 1..] {
            if let (Some(a), Some(b)) = (a, b) {
                matched += 1;
                // TODO(lewis6991): handle whitespace ignoring higher up in the stack
                matched_chars += if iwhite {
                    // SAFETY: forwarded from the caller.
                    unsafe { matching_chars_iwhite(a, b) }
                } else {
                    // SAFETY: forwarded from the caller.
                    let a = unsafe { bytes(a) };
                    // SAFETY: as above.
                    let b = unsafe { bytes(b) };
                    matching_chars(a, b)
                };
            }
        }
    }

    // prioritize a match of 3 (or more lines) equally to a match of 2 lines
    if matched >= 2 {
        matched_chars *= 2;
        matched_chars /= matched;
    }
    matched_chars
}

/// Returns `s` from its line `lnum` (1-based) on. Past the end, the result has
/// a NULL `ptr` and size 0.
#[unsafe(no_mangle)]
pub extern "C" fn fastforward_buf_to_lnum(mut s: mmfile_t, lnum: linenr_T) -> mmfile_t {
    for _ in 0..lnum - 1 {
        // SAFETY: `s` is a valid block of text (`ptr` holds `size` bytes, or is
        // NULL), as for every mmfile_t that C passes here.
        let text = unsafe { bytes(&s) };
        match text.iter().position(|&c| c == b'\n') {
            Some(nl) => {
                // Skip the line and its '\n'.
                // SAFETY: `nl < size`, so `nl + 1` is at most one past the end.
                s.ptr = unsafe { s.ptr.add(nl + 1) };
                s.size -= nl as c_int + 1;
            }
            None => {
                s.ptr = core::ptr::null_mut();
                s.size = 0;
                break;
            }
        }
    }
    s
}

/// Index of the tensor cell at `values` (row-major, each side `diff_len + 1`).
fn unwrap_indexes(values: &[c_int], diff_len: &[c_int]) -> usize {
    let mut num_unwrap_scalar: usize = diff_len.iter().map(|&l| l as usize + 1).product();
    let mut path_idx = 0;
    for (&v, &l) in values.iter().zip(diff_len) {
        num_unwrap_scalar /= l as usize + 1;
        path_idx += num_unwrap_scalar * v as usize;
    }
    path_idx
}

/// The inputs and the tensor, shared by the recursive steps.
struct Tensor<'a> {
    blocks: &'a [mmfile_t],
    diff_len: &'a [c_int],
    iwhite: bool,
    nodes: Vec<Node>,
}

impl Tensor<'_> {
    /// Fill every cell, in row-major order (earlier cells first).
    ///
    /// # Safety
    /// `blocks` must hold valid text (see [`matching_chars_iwhite`]).
    unsafe fn populate(&mut self, df_iters: &mut [c_int; LN_MAX_BUFS], ch_dim: usize) {
        let ndiffs = self.diff_len.len();
        if ch_dim == ndiffs {
            let iters = &df_iters[..ndiffs];
            let paths: Vec<usize> = (0..ndiffs).filter(|&j| iters[j] > 0).collect();
            let to = unwrap_indexes(iters, self.diff_len);
            // Any real path scores at least 0, so the first one always wins.
            self.nodes[to].lev_score = -1;
            let mut choice = 0;
            // SAFETY: forwarded from the caller.
            unsafe { self.try_paths(iters, &paths, 0, &mut choice) };
            return;
        }
        for i in 0..=self.diff_len[ch_dim] {
            df_iters[ch_dim] = i;
            // SAFETY: forwarded from the caller.
            unsafe { self.populate(df_iters, ch_dim + 1) };
        }
    }

    /// Try every decision that leads into cell `df_iters` (every non-empty subset
    /// of `paths`, the buffers that have a line before this cell) and keep the
    /// best ones. Subsets are tried with each buffer first taken, then not.
    ///
    /// # Safety
    /// `blocks` must hold valid text (see [`matching_chars_iwhite`]).
    unsafe fn try_paths(
        &mut self,
        df_iters: &[c_int],
        paths: &[usize],
        path_idx: usize,
        choice: &mut c_int,
    ) {
        if path_idx == paths.len() {
            if *choice > 0 {
                let mut from_vals = [0 as c_int; LN_MAX_BUFS];
                let mut lines: [Option<mmfile_t>; LN_MAX_BUFS] = [None; LN_MAX_BUFS];
                for (k, &it) in df_iters.iter().enumerate() {
                    from_vals[k] = it;
                    // get the index at all of the places
                    if *choice & (1 << k) != 0 {
                        from_vals[k] -= 1;
                        let line = fastforward_buf_to_lnum(self.blocks[k], it);
                        lines[k] = (!line.ptr.is_null()).then_some(line);
                    }
                }
                let ndiffs = df_iters.len();
                let from = unwrap_indexes(&from_vals[..ndiffs], self.diff_len);
                let to = unwrap_indexes(df_iters, self.diff_len);
                // SAFETY: forwarded from the caller.
                let matched_chars = unsafe { count_n_matched_chars(&lines[..ndiffs], self.iwhite) };
                let score = self.nodes[from].lev_score + matched_chars;
                let node = &mut self.nodes[to];
                if score > node.lev_score {
                    node.path_n = 1;
                    node.decision[0] = from;
                    node.choice[0] = *choice;
                    node.lev_score = score;
                } else if score == node.lev_score {
                    let k = node.path_n;
                    node.path_n += 1;
                    node.decision[k] = from;
                    node.choice[k] = *choice;
                }
            }
            return;
        }
        let bit = 1 << paths[path_idx];
        *choice |= bit; // set it to 1
        // SAFETY: forwarded from the caller.
        unsafe { self.try_paths(df_iters, paths, path_idx + 1, choice) };
        *choice &= !bit; // set it to 0
        // SAFETY: forwarded from the caller.
        unsafe { self.try_paths(df_iters, paths, path_idx + 1, choice) };
    }

    /// The minimum number of decision changes on a path from `node` back to the
    /// origin, arriving with `lastdecision`; records the best step in the node.
    fn test_charmatch_paths(&mut self, node: usize, lastdecision: c_int) -> usize {
        let last = lastdecision as usize;
        // memoization
        if self.nodes[node].choice_mem[last] == -1 {
            if self.nodes[node].path_n == 0 {
                // we have reached the end of the tree
                self.nodes[node].choice_mem[last] = 0;
            } else {
                let mut minimum_turns = usize::MAX;
                for i in 0..self.nodes[node].path_n {
                    let (next, choice) = (self.nodes[node].decision[i], self.nodes[node].choice[i]);
                    let t = self.test_charmatch_paths(next, choice)
                        + usize::from(lastdecision != choice);
                    if t < minimum_turns {
                        self.nodes[node].optimal_choice = i;
                        minimum_turns = t;
                    }
                }
                self.nodes[node].choice_mem[last] = minimum_turns as c_int;
            }
        }
        self.nodes[node].choice_mem[last] as usize
    }
}

/// Finds an optimal alignment of the lines of a diff block in `blocks` (one
/// per buffer, `diff_len[k]` lines each). Returns the decisions from the first
/// lines to the last.
///
/// # Safety
/// Each block must hold valid text (see [`matching_chars_iwhite`]).
unsafe fn linematch(blocks: &[mmfile_t], diff_len: &[c_int], iwhite: bool) -> Vec<c_int> {
    let ndiffs = blocks.len();
    assert!(ndiffs <= LN_MAX_BUFS);
    assert!(diff_len.iter().all(|&l| l >= 0));
    let memsize: usize = diff_len.iter().map(|&l| l as usize + 1).product();

    let mut t = Tensor {
        blocks,
        diff_len,
        iwhite,
        nodes: vec![Node::EMPTY; memsize],
    };
    let mut df_iters = [0; LN_MAX_BUFS];
    // SAFETY: forwarded from the caller.
    unsafe { t.populate(&mut df_iters, 0) };

    let mut node = unwrap_indexes(diff_len, diff_len);
    t.test_charmatch_paths(node, 0);
    let mut decisions = Vec::new();
    while t.nodes[node].path_n > 0 {
        let j = t.nodes[node].optimal_choice;
        decisions.push(t.nodes[node].choice[j]);
        node = t.nodes[node].decision[j];
    }
    decisions.reverse();
    decisions
}

/// Algorithm to find an optimal alignment of lines of a diff block with 2 or
/// more (at most 8) files; see the module documentation.
///
/// `diff_blk[k]` is the text of buffer `k` from the first line of the block,
/// `diff_len[k]` its number of lines. Stores in `*decisions` a new array (from
/// `xmalloc()`, freed by the caller) of the decisions along the path, and
/// returns its length.
///
/// # Safety
/// `diff_blk` and `diff_len` must hold `ndiffs` entries, each block valid text
/// (see [`matching_chars_iwhite`]); `decisions` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn linematch_nbuffers(
    diff_blk: *mut *const mmfile_t,
    diff_len: *const c_int,
    ndiffs: usize,
    decisions: *mut *mut c_int,
    iwhite: bool,
) -> usize {
    assert!(ndiffs <= LN_MAX_BUFS);
    let mut blocks = [mmfile_t {
        ptr: core::ptr::null_mut(),
        size: 0,
    }; LN_MAX_BUFS];
    let lens: &[c_int] = if ndiffs == 0 {
        &[]
    } else {
        // SAFETY: the caller guarantees `diff_len` holds `ndiffs` ints.
        unsafe { core::slice::from_raw_parts(diff_len, ndiffs) }
    };
    if ndiffs > 0 {
        // SAFETY: the caller guarantees `diff_blk` holds `ndiffs` pointers.
        let ptrs = unsafe { core::slice::from_raw_parts(diff_blk, ndiffs) };
        for (block, &p) in blocks.iter_mut().zip(ptrs) {
            // SAFETY: each pointer is to a valid mmfile_t (caller).
            *block = unsafe { *p };
        }
    }
    // SAFETY: forwarded from the caller.
    let path = unsafe { linematch(&blocks[..ndiffs], lens, iwhite) };

    // The C version allocated room for the sum of the block lengths, which a
    // path never exceeds.
    let room: usize = lens.iter().map(|&l| l as usize).sum();
    debug_assert!(path.len() <= room);
    // SAFETY: xmalloc() never returns NULL (it exits Nvim when out of memory).
    let out = unsafe { xmalloc(size_of::<c_int>() * room) }.cast::<c_int>();
    // SAFETY: `out` holds `room >= path.len()` ints and is not shared.
    unsafe { core::ptr::copy_nonoverlapping(path.as_ptr(), out, path.len()) };
    // SAFETY: the caller guarantees `decisions` is writable.
    unsafe { *decisions = out };
    path.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(s: &'static [u8]) -> mmfile_t {
        mmfile_t {
            ptr: s.as_ptr().cast_mut().cast(),
            size: s.len() as c_int,
        }
    }

    #[test]
    fn matching_chars_examples() {
        assert_eq!(matching_chars(b"aabc", b"acba"), 2);
        assert_eq!(matching_chars(b"123hello567", b"he123ll567o"), 8);
        assert_eq!(matching_chars(b"abcdefg", b"gfedcba"), 1);
        assert_eq!(matching_chars(b"AAACCC\nX", b"CCCAAA"), 3);
        assert_eq!(matching_chars(b"", b"abc"), 0);
    }

    #[test]
    fn iwhite_ignores_blanks_and_reads_the_terminator() {
        assert_eq!(
            // SAFETY: both texts end in '\n'.
            unsafe { matching_chars_iwhite(&mm(b"a b\tc\n"), &mm(b"abc\n")) },
            3
        );
        // Without a '\n' the byte after the text counts: a NUL on both sides.
        let a = mmfile_t {
            size: 1,
            ..mm(b"x\0")
        };
        let b = mmfile_t {
            size: 1,
            ..mm(b"x\0")
        };
        // SAFETY: one readable byte follows each text.
        assert_eq!(unsafe { matching_chars_iwhite(&a, &b) }, 2);
    }

    #[test]
    fn fastforward() {
        let s = mm(b"one\ntwo\nthree\n");
        let line = |n| {
            let r = fastforward_buf_to_lnum(s, n);
            // SAFETY: a suffix of `s` or empty.
            (r.size, unsafe { bytes(&r) }.to_vec())
        };
        assert_eq!(line(1), (14, b"one\ntwo\nthree\n".to_vec()));
        assert_eq!(line(3), (6, b"three\n".to_vec()));
        assert_eq!(line(4), (0, b"".to_vec()));
        assert!(fastforward_buf_to_lnum(s, 5).ptr.is_null());
    }

    #[test]
    fn two_buffers_align_by_characters() {
        // "abc" pairs with "abX"; "zzz" has no partner.
        let a = mm(b"zzz\nabc\n");
        let b = mm(b"abX\n");
        // SAFETY: every line ends in '\n'.
        let d = unsafe { linematch(&[a, b], &[2, 1], false) };
        assert_eq!(d, vec![0b01, 0b11]);
    }

    /// Randomized: for 2-4 buffers of random short lines (blanks, repeats and
    /// empty lines included), with and without iwhite, the path never panics,
    /// every decision moves at least one buffer, and buffer k moves exactly
    /// `diff_len[k]` times.
    #[test]
    fn random_blocks_give_a_complete_path() {
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move |n: usize| {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            (x.wrapping_mul(0x2545_f491_4f6c_dd1d) % n as u64) as usize
        };
        const CHARS: &[u8] = b"aab c\t";
        for _ in 0..3_000 {
            let n = 2 + next(3);
            let max_lines = if n == 2 { 7 } else { 4 };
            let texts: Vec<Vec<u8>> = (0..n)
                .map(|_| {
                    let mut t = Vec::new();
                    for _ in 0..next(max_lines + 1) {
                        t.extend((0..next(6)).map(|_| CHARS[next(CHARS.len())]));
                        t.push(b'\n');
                    }
                    t
                })
                .collect();
            let blocks: Vec<mmfile_t> = texts
                .iter()
                .map(|t| mmfile_t {
                    ptr: t.as_ptr().cast_mut().cast(),
                    size: t.len() as c_int,
                })
                .collect();
            let lens: Vec<c_int> = texts
                .iter()
                .map(|t| t.iter().filter(|&&c| c == b'\n').count() as c_int)
                .collect();
            let iwhite = next(2) == 0;
            // SAFETY: every line ends in '\n'; `texts` outlives the call.
            let path = unsafe { linematch(&blocks, &lens, iwhite) };
            for &d in &path {
                assert!(d > 0 && d < 1 << n, "decision {d:#b} for {n} buffers");
            }
            for (k, &len) in lens.iter().enumerate() {
                let moves = path.iter().filter(|&&d| d & (1 << k) != 0).count();
                assert_eq!(moves as c_int, len, "buffer {k} in {texts:?} -> {path:?}");
            }
        }
    }
}
