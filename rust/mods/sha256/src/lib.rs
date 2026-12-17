//! Rust port of `src/nvim/sha256.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/sha256.rs.h (cbindgen).
//!
//! FIPS-180-2 SHA-256. The context struct (`context_sha256_T`) stays owned by C
//! (sha256.h): callers keep it on their stack between start/update/finish. The
//! hashing is done by the safe functions [`start`], [`update`] and [`finish`],
//! which the `extern "C"` functions wrap and the tests below call directly.

use core::ffi::c_char;
use core::sync::atomic::{AtomicBool, Ordering};
use nvim_sys::{SHA256_BUFFER_SIZE, SHA256_SUM_SIZE, context_sha256_T};

const BLOCK: usize = SHA256_BUFFER_SIZE as usize;
const SUM: usize = SHA256_SUM_SIZE as usize;

const K: [u32; 64] = [
    0x428A2F98, 0x71374491, 0xB5C0FBCF, 0xE9B5DBA5, 0x3956C25B, 0x59F111F1, 0x923F82A4, 0xAB1C5ED5,
    0xD807AA98, 0x12835B01, 0x243185BE, 0x550C7DC3, 0x72BE5D74, 0x80DEB1FE, 0x9BDC06A7, 0xC19BF174,
    0xE49B69C1, 0xEFBE4786, 0x0FC19DC6, 0x240CA1CC, 0x2DE92C6F, 0x4A7484AA, 0x5CB0A9DC, 0x76F988DA,
    0x983E5152, 0xA831C66D, 0xB00327C8, 0xBF597FC7, 0xC6E00BF3, 0xD5A79147, 0x06CA6351, 0x14292967,
    0x27B70A85, 0x2E1B2138, 0x4D2C6DFC, 0x53380D13, 0x650A7354, 0x766A0ABB, 0x81C2C92E, 0x92722C85,
    0xA2BFE8A1, 0xA81A664B, 0xC24B8B70, 0xC76C51A3, 0xD192E819, 0xD6990624, 0xF40E3585, 0x106AA070,
    0x19A4C116, 0x1E376C08, 0x2748774C, 0x34B0BCB5, 0x391C0CB3, 0x4ED8AA4A, 0x5B9CCA4F, 0x682E6FF3,
    0x748F82EE, 0x78A5636F, 0x84C87814, 0x8CC70208, 0x90BEFFFA, 0xA4506CEB, 0xBEF9A3F7, 0xC67178F2,
];

const H0: [u32; 8] = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
];

fn start(ctx: &mut context_sha256_T) {
    ctx.total = [0, 0];
    ctx.state = H0;
}

/// Hashes one 64-byte block into `state`.
fn process(state: &mut [u32; 8], data: &[u8; BLOCK]) {
    let mut w = [0u32; 64];
    for (t, word) in data.as_chunks::<4>().0.iter().enumerate() {
        w[t] = u32::from_be_bytes(*word);
    }
    for t in 16..64 {
        let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
        let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
        w[t] = s1
            .wrapping_add(w[t - 7])
            .wrapping_add(s0)
            .wrapping_add(w[t - 16]);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for t in 0..64 {
        let s3 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let f1 = g ^ (e & (f ^ g));
        let temp1 = h
            .wrapping_add(s3)
            .wrapping_add(f1)
            .wrapping_add(K[t])
            .wrapping_add(w[t]);
        let s2 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let f0 = (a & b) | (c & (a | b));
        let temp2 = s2.wrapping_add(f0);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }
    for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

fn update(ctx: &mut context_sha256_T, mut input: &[u8]) {
    let length = input.len();
    if length == 0 {
        return;
    }

    let mut left = (ctx.total[0] as usize) & (BLOCK - 1);

    // The byte count is kept in 64 bits as two u32 halves. Like the C code, only
    // the low 32 bits of `length` are added, and the carry test compares with the
    // full `length`.
    ctx.total[0] = ctx.total[0].wrapping_add(length as u32);
    if (ctx.total[0] as usize) < length {
        ctx.total[1] = ctx.total[1].wrapping_add(1);
    }

    let fill = BLOCK - left;
    if left != 0 && length >= fill {
        ctx.buffer[left..].copy_from_slice(&input[..fill]);
        let block = ctx.buffer;
        process(&mut ctx.state, &block);
        input = &input[fill..];
        left = 0;
    }

    let (blocks, rest) = input.as_chunks::<BLOCK>();
    for block in blocks {
        process(&mut ctx.state, block);
    }
    ctx.buffer[left..left + rest.len()].copy_from_slice(rest);
}

fn finish(ctx: &mut context_sha256_T) -> [u8; SUM] {
    let high = (ctx.total[0] >> 29) | (ctx.total[1] << 3);
    let low = ctx.total[0] << 3;
    let mut msglen = [0u8; 8];
    msglen[..4].copy_from_slice(&high.to_be_bytes());
    msglen[4..].copy_from_slice(&low.to_be_bytes());

    let last = (ctx.total[0] & 0x3F) as usize;
    let padn = if last < 56 { 56 - last } else { 120 - last };
    let mut padding = [0u8; BLOCK];
    padding[0] = 0x80;
    update(ctx, &padding[..padn]);
    update(ctx, &msglen);

    let mut digest = [0u8; SUM];
    for (out, s) in digest.as_chunks_mut::<4>().0.iter_mut().zip(ctx.state) {
        out.copy_from_slice(&s.to_be_bytes());
    }
    digest
}

/// Writes the lowercase hex of `sum` into `out` (`2 * SUM` bytes).
fn hex(sum: &[u8; SUM], out: &mut [u8]) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    for (pair, byte) in out.as_chunks_mut::<2>().0.iter_mut().zip(sum) {
        pair[0] = DIGITS[usize::from(byte >> 4)];
        pair[1] = DIGITS[usize::from(byte & 0xf)];
    }
}

/// Hex digest of `buf` followed by `salt` (if any).
fn digest_hex(buf: &[u8], salt: Option<&[u8]>) -> [u8; 2 * SUM] {
    let mut ctx = context_sha256_T {
        total: [0; 2],
        state: [0; 8],
        buffer: [0; BLOCK],
    };
    start(&mut ctx);
    update(&mut ctx, buf);
    if let Some(salt) = salt {
        update(&mut ctx, salt);
    }
    let mut out = [0u8; 2 * SUM];
    hex(&finish(&mut ctx), &mut out);
    out
}

/// Builds a slice from a C pointer and length; NULL is allowed when `len` is 0.
///
/// # Safety
/// If `len > 0`, `p` must point to `len` readable bytes that outlive `'a`.
unsafe fn bytes<'a>(p: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        // SAFETY: forwarded from the caller; `len > 0` so `p` is a real buffer.
        unsafe { core::slice::from_raw_parts(p, len) }
    }
}

/// # Safety
/// `ctx` must point to a writable `context_sha256_T`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sha256_start(ctx: *mut context_sha256_T) {
    // SAFETY: the caller guarantees `ctx` is valid and not aliased during the call.
    start(unsafe { &mut *ctx });
}

/// # Safety
/// `ctx` must point to a context set up by `sha256_start()`; `input` must point
/// to `length` readable bytes (it may be NULL if `length` is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sha256_update(
    ctx: *mut context_sha256_T,
    input: *const u8,
    length: usize,
) {
    // SAFETY: the caller guarantees `input` holds `length` bytes.
    let input = unsafe { bytes(input, length) };
    // SAFETY: the caller guarantees `ctx` is valid and not aliased during the call.
    update(unsafe { &mut *ctx }, input);
}

/// # Safety
/// `ctx` must point to a context set up by `sha256_start()`; `digest` must point
/// to `SHA256_SUM_SIZE` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sha256_finish(ctx: *mut context_sha256_T, digest: *mut u8) {
    // SAFETY: the caller guarantees `ctx` is valid and not aliased during the call.
    let sum = finish(unsafe { &mut *ctx });
    // SAFETY: the caller guarantees `digest` has room for SHA256_SUM_SIZE bytes.
    unsafe { core::ptr::copy_nonoverlapping(sum.as_ptr(), digest, SUM) };
}

/// The result buffer of `sha256_bytes()`: hex digest plus NUL. C callers get a
/// pointer into it that stays valid until the next call, as in the C version.
static mut HEXIT: [u8; BLOCK + 1] = [0; BLOCK + 1];

/// Gets the hex digest of `buf[buf_len]`, followed by `salt[salt_len]` if `salt`
/// is not NULL.
///
/// Returns a pointer to a static NUL-terminated buffer, overwritten by the next
/// call. Runs `sha256_self_test()` first, like the C version.
///
/// # Safety
/// `buf` must point to `buf_len` readable bytes and `salt` (if not NULL) to
/// `salt_len`. Must only be called from the main thread (static result buffer).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sha256_bytes(
    buf: *const u8,
    buf_len: usize,
    salt: *const u8,
    salt_len: usize,
) -> *const c_char {
    sha256_self_test();
    // SAFETY: the caller guarantees `buf` holds `buf_len` bytes.
    let buf = unsafe { bytes(buf, buf_len) };
    let salt = if salt.is_null() {
        None
    } else {
        // SAFETY: `salt` is not NULL, and the caller guarantees it holds `salt_len` bytes.
        Some(unsafe { bytes(salt, salt_len) })
    };
    let hex = digest_hex(buf, salt);
    let out = &raw mut HEXIT;
    // SAFETY: only the main thread calls this, and no reference into HEXIT lives
    // across calls (callers copy the string before calling again).
    let out = unsafe { &mut *out };
    out[..2 * SUM].copy_from_slice(&hex);
    out[2 * SUM] = 0;
    out.as_ptr().cast()
}

/// The standard FIPS-180-2 test vectors.
const SELF_TEST: [(&[u8], usize, &[u8; 64]); 3] = [
    (
        b"abc",
        1,
        b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    ),
    (
        b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
        1,
        b"248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
    ),
    // One million 'a': 1000 updates of 1000 bytes.
    (
        &[b'a'; 1000],
        1000,
        b"cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
    ),
];

static SELF_TESTED: AtomicBool = AtomicBool::new(false);
static FAILURES: AtomicBool = AtomicBool::new(false);

/// Perform a test on the SHA256 algorithm, once.
///
/// Returns true if it found no failures (now or on the first call).
#[unsafe(no_mangle)]
pub extern "C" fn sha256_self_test() -> bool {
    if SELF_TESTED.swap(true, Ordering::Relaxed) {
        return !FAILURES.load(Ordering::Relaxed);
    }
    for (msg, times, expected) in SELF_TEST {
        let mut ctx = context_sha256_T {
            total: [0; 2],
            state: [0; 8],
            buffer: [0; BLOCK],
        };
        start(&mut ctx);
        for _ in 0..times {
            update(&mut ctx, msg);
        }
        let mut out = [0u8; 2 * SUM];
        hex(&finish(&mut ctx), &mut out);
        if &out != expected {
            FAILURES.store(true, Ordering::Relaxed);
        }
    }
    !FAILURES.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_of(parts: &[&[u8]]) -> String {
        let mut ctx = context_sha256_T {
            total: [0; 2],
            state: [0; 8],
            buffer: [0; BLOCK],
        };
        start(&mut ctx);
        for p in parts {
            update(&mut ctx, p);
        }
        let mut out = [0u8; 2 * SUM];
        hex(&finish(&mut ctx), &mut out);
        String::from_utf8(out.to_vec()).unwrap()
    }

    #[test]
    fn self_test_passes() {
        assert!(sha256_self_test());
        assert!(sha256_self_test());
    }

    #[test]
    fn empty_and_known_vectors() {
        assert_eq!(
            hex_of(&[]),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_of(&[b"The quick brown fox jumps over the lazy dog"]),
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
        );
    }

    #[test]
    fn split_updates_match_one_update() {
        let data: Vec<u8> = (0..300u32).map(|i| (i * 7 + 3) as u8).collect();
        let whole = hex_of(&[&data]);
        for cut in [0, 1, 55, 56, 63, 64, 65, 128, 200, 299, 300] {
            assert_eq!(hex_of(&[&data[..cut], &data[cut..]]), whole, "cut at {cut}");
        }
    }

    #[test]
    fn salt_is_appended() {
        assert_eq!(digest_hex(b"ab", Some(b"c")), digest_hex(b"abc", None));
    }

    /// Every length 0..=200 (all the padding cases, 55/56/64 included), checked
    /// against Python's hashlib: the SHA-256 of the 201 hex digests, concatenated.
    /// `hashlib.sha256(b"".join(hashlib.sha256(bytes((i*7+3)&255 for i in
    /// range(n))).hexdigest().encode() for n in range(201))).hexdigest()`
    #[test]
    fn every_length_to_200_matches_hashlib() {
        let data: Vec<u8> = (0..200u32).map(|i| (i * 7 + 3) as u8).collect();
        let all: String = (0..=200).map(|n| hex_of(&[&data[..n]])).collect();
        assert_eq!(
            hex_of(&[all.as_bytes()]),
            "530566f39d545b371e5360fbfe251c0da6410ba297e67392dfaec0cb575d67ed"
        );
    }

    /// Randomized: any split of the input into updates gives the same digest.
    #[test]
    fn random_splits_match_one_update() {
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move |n: usize| {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            (x.wrapping_mul(0x2545_f491_4f6c_dd1d) % n as u64) as usize
        };
        for _ in 0..2_000 {
            let data: Vec<u8> = (0..next(700)).map(|_| next(256) as u8).collect();
            let whole = hex_of(&[&data]);
            let mut parts: Vec<&[u8]> = Vec::new();
            let mut rest = &data[..];
            while !rest.is_empty() {
                let (a, b) = rest.split_at(next(rest.len().min(130) + 1));
                parts.push(a);
                rest = b;
            }
            assert_eq!(
                hex_of(&parts),
                whole,
                "{} bytes in {} parts",
                data.len(),
                parts.len()
            );
        }
    }
}
