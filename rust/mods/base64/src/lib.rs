//! Rust port of `src/nvim/base64.c`. See foundry/RULES.md.
//!
//! Every function here keeps its C name and signature. C callers see the
//! prototypes through build/include/base64.rs.h (cbindgen).
//!
//! The work is done by [`encode_into`] and [`decode_into`], which are plain Rust
//! and tested here. The `extern "C"` functions only allocate the result with
//! `xmalloc()` (callers free it with `xfree()`) and call them.

use core::ffi::{c_char, c_void};
use nvim_sys::{xfree, xmalloc};

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Index of `c` in [`ALPHABET`], or `None` if it is not a Base64 letter.
fn char_to_index(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Length of the Base64 encoding of `src_len` bytes, padding included.
const fn encoded_len(src_len: usize) -> usize {
    src_len.div_ceil(3) * 4
}

/// Encodes `src` into `dest`, which must be exactly `encoded_len(src.len())` long.
fn encode_into(src: &[u8], dest: &mut [u8]) {
    debug_assert_eq!(dest.len(), encoded_len(src.len()));
    let letter = |v: u32| ALPHABET[(v & 0x3f) as usize];
    for (chunk, out) in src.chunks(3).zip(dest.chunks_mut(4)) {
        let b = |i: usize| chunk.get(i).copied().map_or(0, u32::from);
        let bits = (b(0) << 16) | (b(1) << 8) | b(2);
        out[0] = letter(bits >> 18);
        out[1] = letter(bits >> 12);
        // One input byte gives 2 letters, two give 3; the rest is "=" padding.
        out[2] = if chunk.len() > 1 {
            letter(bits >> 6)
        } else {
            b'='
        };
        out[3] = if chunk.len() > 2 { letter(bits) } else { b'=' };
    }
}

/// Number of trailing "=" (at most 2) and the decoded length, if `src` has a
/// valid Base64 length (a multiple of 4).
fn decoded_len(src: &[u8]) -> Option<(usize, usize)> {
    if !src.len().is_multiple_of(4) {
        return None;
    }
    let pad = src.iter().rev().take(2).take_while(|&&c| c == b'=').count();
    Some((pad, src.len() / 4 * 3 - pad))
}

/// Decodes `src` (whose trailing `pad` bytes are "=") into `dest`, which must be
/// exactly the decoded length. Returns false if `src` is not valid Base64: a
/// letter outside the alphabet (including "=" before the padding), or padding
/// whose leftover bits are not zero.
fn decode_into(src: &[u8], pad: usize, dest: &mut [u8]) -> bool {
    let mut acc: u32 = 0;
    let mut acc_len: u32 = 0;
    let mut out_i = 0;
    for &c in &src[..src.len() - pad] {
        let Some(d) = char_to_index(c) else {
            return false;
        };
        acc = ((acc << 6) & 0xfff) | u32::from(d);
        acc_len += 6;
        if acc_len >= 8 {
            acc_len -= 8;
            // Keeps the low 8 bits, like C's `(char)(acc >> acc_len)`.
            dest[out_i] = (acc >> acc_len) as u8;
            out_i += 1;
        }
    }
    // Each "=" pads 2 leftover bits, which must be zero.
    debug_assert_eq!(acc_len as usize, 2 * pad);
    debug_assert_eq!(out_i, dest.len());
    acc & ((1 << acc_len) - 1) == 0
}

/// Encode a string using Base64.
///
/// Returns a NUL-terminated string allocated with `xmalloc()`.
///
/// # Safety
/// `src` must point to `src_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn base64_encode(src: *const c_char, src_len: usize) -> *mut c_char {
    assert!(!src.is_null());
    // SAFETY: the caller guarantees `src` holds `src_len` bytes, and it is not NULL.
    let src = unsafe { core::slice::from_raw_parts(src.cast::<u8>(), src_len) };
    let out_len = encoded_len(src.len());
    // SAFETY: xmalloc() never returns NULL (it exits Nvim when out of memory).
    let dest = unsafe { xmalloc(out_len + 1) }.cast::<u8>();
    // SAFETY: `dest` was just allocated with `out_len + 1` bytes and nothing else uses it.
    let out = unsafe { core::slice::from_raw_parts_mut(dest, out_len + 1) };
    encode_into(src, &mut out[..out_len]);
    out[out_len] = 0;
    dest.cast()
}

/// Decode a Base64 encoded string.
///
/// The returned string is NOT null-terminated, because the decoded string may
/// contain embedded NULs: `*out_lenp` gets its length. Returns NULL (and sets
/// `*out_lenp` to 0) if `src` is invalid. The result is allocated with `xmalloc()`.
///
/// # Safety
/// `src` must point to `src_len` readable bytes; `out_lenp` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn base64_decode(
    src: *const c_char,
    src_len: usize,
    out_lenp: *mut usize,
) -> *mut c_char {
    assert!(!src.is_null());
    assert!(!out_lenp.is_null());
    // SAFETY: the caller guarantees `src` holds `src_len` bytes, and it is not NULL.
    let src = unsafe { core::slice::from_raw_parts(src.cast::<u8>(), src_len) };

    let mut result: *mut c_char = core::ptr::null_mut();
    let mut len = 0;
    if let Some((pad, out_len)) = decoded_len(src) {
        // SAFETY: xmalloc() never returns NULL (it exits Nvim when out of memory).
        let dest = unsafe { xmalloc(out_len) }.cast::<u8>();
        // SAFETY: `dest` was just allocated with `out_len` bytes and nothing else uses it.
        let out = unsafe { core::slice::from_raw_parts_mut(dest, out_len) };
        if decode_into(src, pad, out) {
            result = dest.cast();
            len = out_len;
        } else {
            // SAFETY: `dest` came from xmalloc() and is not used after this.
            unsafe { xfree(dest.cast::<c_void>()) };
        }
    }
    // SAFETY: the caller guarantees `out_lenp` is writable, and it is not NULL.
    unsafe { *out_lenp = len };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(s: &[u8]) -> Vec<u8> {
        let mut out = vec![0; encoded_len(s.len())];
        encode_into(s, &mut out);
        out
    }

    fn decode(s: &[u8]) -> Option<Vec<u8>> {
        let (pad, len) = decoded_len(s)?;
        let mut out = vec![0; len];
        decode_into(s, pad, &mut out).then_some(out)
    }

    #[test]
    fn rfc4648_vectors() {
        let cases: [(&[u8], &[u8]); 7] = [
            (b"", b""),
            (b"f", b"Zg=="),
            (b"fo", b"Zm8="),
            (b"foo", b"Zm9v"),
            (b"foob", b"Zm9vYg=="),
            (b"fooba", b"Zm9vYmE="),
            (b"foobar", b"Zm9vYmFy"),
        ];
        for (plain, enc) in cases {
            assert_eq!(encode(plain), enc);
            assert_eq!(decode(enc).as_deref(), Some(plain));
        }
    }

    #[test]
    fn round_trips_every_byte_and_length() {
        let all: Vec<u8> = (0..=255).collect();
        for n in 0..all.len() {
            assert_eq!(decode(&encode(&all[..n])).as_deref(), Some(&all[..n]));
        }
    }

    #[test]
    fn rejects_invalid_input() {
        for bad in [
            &b"Zg="[..],
            b"Z===",
            b"Zg=a",
            b"Zh==",
            b"Zm9=",
            b"Zm-v",
            b"====",
        ] {
            assert_eq!(decode(bad), None, "{:?}", core::str::from_utf8(bad));
        }
    }

    /// xorshift64*: deterministic random input with no extra dependency.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// Randomized: decoding never panics and accepts exactly the canonical encodings,
    /// i.e. `decode(s) == Some(x)` iff `encode(x) == s`. Inputs are valid encodings
    /// with 0-3 random byte edits, biased to the alphabet, '=' and the tail.
    #[test]
    fn decode_accepts_exactly_canonical_encodings() {
        const CHARSET: &[u8] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/==\0-_ \n\xff";
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let (mut accepted, mut rejected) = (0, 0);
        for _ in 0..200_000 {
            let plain: Vec<u8> = (0..rng.below(20)).map(|_| rng.next() as u8).collect();
            let mut s = encode(&plain);
            for _ in 0..rng.below(4) {
                match rng.below(4) {
                    0 => s.push(CHARSET[rng.below(CHARSET.len())]),
                    1 if !s.is_empty() => {
                        s.pop();
                    }
                    _ if !s.is_empty() => {
                        // Edit near the end half the time, where the padding rules live.
                        let i = if rng.below(2) == 0 {
                            s.len() - 1 - rng.below(s.len().min(4))
                        } else {
                            rng.below(s.len())
                        };
                        s[i] = CHARSET[rng.below(CHARSET.len())];
                    }
                    _ => {}
                }
            }
            match decode(&s) {
                Some(x) => {
                    assert_eq!(encode(&x), s, "accepted non-canonical {s:?}");
                    accepted += 1;
                }
                None => {
                    assert_ne!(s, encode(&plain), "rejected the encoding of {plain:?}");
                    rejected += 1;
                }
            }
        }
        // Both outcomes must be well represented for the test to mean anything.
        assert!(
            accepted > 20_000 && rejected > 20_000,
            "{accepted} / {rejected}"
        );
    }
}
