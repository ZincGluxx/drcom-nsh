//! 256-bit OS-random session token generation and constant-time verification.

use std::hint::black_box;

use crate::framing::ProtoError;

/// Raw entropy length in bytes (256 bits).
pub const TOKEN_BYTES: usize = 32;

/// Hex-encoded token string length in ASCII characters.
pub const TOKEN_HEX_LEN: usize = TOKEN_BYTES * 2;

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

/// Generates a 256-bit cryptographically random session token encoded as
/// 64 lowercase hexadecimal characters.
pub fn generate_session_token() -> Result<String, ProtoError> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::getrandom(&mut bytes).map_err(|err| ProtoError::Random(err.to_string()))?;
    let mut out = String::with_capacity(TOKEN_HEX_LEN);
    for byte in bytes {
        out.push(HEX_LOWER[(byte >> 4) as usize] as char);
        out.push(HEX_LOWER[(byte & 0x0f) as usize] as char);
    }
    Ok(out)
}

/// Compares two session tokens in constant time.
///
/// Always scans the full length of the longer slice and returns `false` if
/// `expected` is empty so an unconfigured host can never accept an empty token.
pub fn verify_token(expected: &str, provided: &str) -> bool {
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    let max_len = a.len().max(b.len());
    let mut diff = a.len() ^ b.len();
    for i in 0..max_len {
        let ab = a.get(i).copied().unwrap_or(0);
        let bb = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(black_box(ab) ^ black_box(bb));
    }
    !a.is_empty() && black_box(diff) == 0
}
