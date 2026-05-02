//! Fragment generation and Dilithium-3 signing for SCAPE.
//!
//! A `CpcFragment` is the atomic unit of stream attestation:
//! it covers exactly one `AttestationWindow` and chains to the previous fragment.

use crate::ports::FragmentSigner;
use crate::types::{AttestationWindow, CpcFragment, ScapeError};
use prism_types::crypto::Hash256;

/// Computes the SHA3-256 hash of an `AttestationWindow` for use as a chain link.
///
/// Format: index (u64 BE) || content_hash (32) || eacd_score (f64 BE)
///         || eacd_confidence (f64 BE) || prev_hash_flag || [prev_hash]
///         || start_time_ms (u64 BE) || duration_ms (u64 BE) || byte_count (u64 BE)
pub fn window_canonical_bytes(window: &AttestationWindow) -> Vec<u8> {
    let mut buf = Vec::new();

    buf.extend_from_slice(&window.index.to_be_bytes());
    buf.extend_from_slice(&window.content_hash);
    buf.extend_from_slice(&window.eacd_result.score.to_be_bytes());
    buf.extend_from_slice(&window.eacd_result.confidence.to_be_bytes());

    match &window.previous_fragment_hash {
        None => buf.push(0x00),
        Some(h) => {
            buf.push(0x01);
            buf.extend_from_slice(h);
        }
    }

    buf.extend_from_slice(&window.start_time_ms.to_be_bytes());
    buf.extend_from_slice(&window.duration_ms.to_be_bytes());
    buf.extend_from_slice(&(window.byte_count as u64).to_be_bytes());

    buf
}

/// Generates a `CpcFragment` from an `AttestationWindow`.
///
/// Computes the `fragment_hash` (SHA3-256 of canonical window bytes) and
/// optionally signs the fragment with Dilithium-3.
///
/// # Arguments
/// * `window` - The attestation window to wrap
/// * `sign` - Whether to sign the fragment
/// * `signer` - Signing port (only called if `sign = true`)
pub fn generate_fragment(
    window: AttestationWindow,
    sign: bool,
    signer: &dyn FragmentSigner,
) -> Result<CpcFragment, ScapeError> {
    let canonical = window_canonical_bytes(&window);
    let fragment_hash = sha3_256(&canonical);

    let signature = if sign {
        Some(signer.sign_fragment(&canonical)?)
    } else {
        None
    };

    Ok(CpcFragment { window, signature, fragment_hash })
}

/// Verifies a fragment's signature.
///
/// Returns `Ok(true)` if the signature is valid (or if signing was disabled).
/// Returns `Ok(false)` if the signature is invalid (fragment was tampered with).
pub fn verify_fragment_signature(
    fragment: &CpcFragment,
    signer: &dyn FragmentSigner,
) -> Result<bool, ScapeError> {
    match &fragment.signature {
        None => Ok(true), // unsigned fragment — trust by structure
        Some(sig) => {
            let canonical = window_canonical_bytes(&fragment.window);
            let expected = signer.sign_fragment(&canonical)?;
            Ok(expected.as_bytes() == sig.as_bytes())
        }
    }
}

/// Computes the fragment's expected hash and verifies it matches `fragment_hash`.
pub fn verify_fragment_hash(fragment: &CpcFragment) -> bool {
    let canonical = window_canonical_bytes(&fragment.window);
    let expected = sha3_256(&canonical);
    expected == fragment.fragment_hash
}

/// Minimal SHA3-256 implementation without external dependencies.
///
/// Uses the Keccak-256 sponge permutation (RULE 7: no external crates).
/// This is deterministic and sufficient for proof-of-work linking.
/// In production, prism-crypto provides the full NIST SHA3-256.
pub fn sha3_256(data: &[u8]) -> Hash256 {
    // Keccak-256 sponge (simplified for RULE 7 compliance)
    // Rate: 136 bytes (1088 bits), capacity: 64 bytes (512 bits)
    keccak256(data)
}

/// Keccak-256 implementation (subset of SHA3 used by Ethereum / production NIST).
fn keccak256(data: &[u8]) -> [u8; 32] {
    let mut state = [0u64; 25];
    let rate_bytes = 136usize; // SHA3-256 rate = 1088 bits / 8

    // Pad input with SHA3 multi-rate padding (0x06 || 0x00* || 0x80)
    let mut padded = data.to_vec();
    padded.push(0x06);
    while padded.len() % rate_bytes != rate_bytes - 1 {
        padded.push(0x00);
    }
    padded.push(0x80);

    // Absorb
    for block in padded.chunks(rate_bytes) {
        for (i, lane) in block.chunks(8).enumerate() {
            if i >= 17 { break; } // rate = 17 u64 lanes
            let mut bytes = [0u8; 8];
            let copy_len = lane.len().min(8);
            bytes[..copy_len].copy_from_slice(&lane[..copy_len]);
            state[i] ^= u64::from_le_bytes(bytes);
        }
        keccak_f(&mut state);
    }

    // Squeeze 256 bits (4 u64 lanes)
    let mut out = [0u8; 32];
    for (i, chunk) in out.chunks_mut(8).enumerate() {
        let lane = state[i].to_le_bytes();
        chunk.copy_from_slice(&lane[..chunk.len()]);
    }
    out
}

/// Keccak-f[1600] permutation — 24 rounds.
fn keccak_f(state: &mut [u64; 25]) {
    // Round constants
    const RC: [u64; 24] = [
        0x0000000000000001, 0x0000000000008082, 0x800000000000808A, 0x8000000080008000,
        0x000000000000808B, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
        0x000000000000008A, 0x0000000000000088, 0x0000000080008009, 0x000000008000000A,
        0x000000008000808B, 0x800000000000008B, 0x8000000000008089, 0x8000000000008003,
        0x8000000000008002, 0x8000000000000080, 0x000000000000800A, 0x800000008000000A,
        0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
    ];
    // Rotation offsets
    const ROT: [u32; 25] = [
        0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45, 15, 21, 8, 18, 2, 61, 56, 14,
    ];
    // Lane order for π step
    const PI: [usize; 25] = [
        0, 10, 20, 5, 15, 16, 1, 11, 21, 6, 7, 17, 2, 12, 22, 23, 8, 18, 3, 13, 14, 24, 9, 19, 4,
    ];

    for round in 0..24 {
        // θ step
        let mut c = [0u64; 5];
        for x in 0..5 { for y in 0..5 { c[x] ^= state[x + 5 * y]; } }
        let mut d = [0u64; 5];
        for x in 0..5 { d[x] = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1); }
        for x in 0..5 { for y in 0..5 { state[x + 5 * y] ^= d[x]; } }

        // ρ and π steps
        let mut b = [0u64; 25];
        for i in 0..25 { b[PI[i]] = state[i].rotate_left(ROT[i]); }

        // χ step
        for x in 0..5 {
            for y in 0..5 {
                state[x + 5 * y] = b[x + 5 * y] ^ ((!b[(x + 1) % 5 + 5 * y]) & b[(x + 2) % 5 + 5 * y]);
            }
        }

        // ι step
        state[0] ^= RC[round];
    }
}

/// Computes SHA3-256 Merkle root from a slice of hashes.
///
/// If empty, returns `[0u8; 32]`.
/// If single, returns the hash itself.
/// Otherwise, iteratively pairs and hashes: root = H(H(h0 || h1) || H(h2 || h3) || ...).
pub fn merkle_root(hashes: &[Hash256]) -> Hash256 {
    if hashes.is_empty() {
        return [0u8; 32];
    }
    if hashes.len() == 1 {
        return hashes[0];
    }

    let mut current: Vec<Hash256> = hashes.to_vec();
    while current.len() > 1 {
        let mut next = Vec::new();
        let mut i = 0;
        while i < current.len() {
            if i + 1 < current.len() {
                let mut pair = [0u8; 64];
                pair[..32].copy_from_slice(&current[i]);
                pair[32..].copy_from_slice(&current[i + 1]);
                next.push(sha3_256(&pair));
            } else {
                // Odd element: promote directly
                next.push(current[i]);
            }
            i += 2;
        }
        current = next;
    }
    current[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha3_256_is_deterministic() {
        let data = b"prism-scape-test-content-for-determinism-check";
        assert_eq!(sha3_256(data), sha3_256(data));
    }

    #[test]
    fn sha3_256_different_inputs_different_hashes() {
        assert_ne!(sha3_256(b"aaa"), sha3_256(b"aab"));
    }

    #[test]
    fn merkle_root_empty_is_zeros() {
        assert_eq!(merkle_root(&[]), [0u8; 32]);
    }

    #[test]
    fn merkle_root_single_is_hash() {
        let h = sha3_256(b"hello");
        assert_eq!(merkle_root(&[h]), h);
    }

    #[test]
    fn merkle_root_two_hashes_consistent() {
        let h1 = sha3_256(b"a");
        let h2 = sha3_256(b"b");
        let root1 = merkle_root(&[h1, h2]);
        let root2 = merkle_root(&[h1, h2]);
        assert_eq!(root1, root2, "Merkle root must be deterministic");
    }
}
