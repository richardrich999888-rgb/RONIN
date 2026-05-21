//! Cryptographic primitive types for AI-QBFT.
//!
//! These are opaque byte-array wrappers. The actual cryptographic operations
//! (signing, verification, VRF computation) live in the `aiqbft-crypto` adapter crate.
//! Core logic accesses crypto only through trait objects defined in `ports.rs`.

/// Fixed-size byte array for Dilithium-3 public keys.
/// Dilithium-3 (NIST Level 3): public key is 1952 bytes.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DilithiumPublicKey(pub Vec<u8>);

impl core::fmt::Debug for DilithiumPublicKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "DilithiumPK({}..)", hex_prefix(&self.0))
    }
}

/// Dilithium-3 signature. Variable length but typically ~3293 bytes.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DilithiumSignature(pub Vec<u8>);

impl core::fmt::Debug for DilithiumSignature {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "DilithiumSig({}..)", hex_prefix(&self.0))
    }
}

/// VRF output — the pseudorandom value derived from a VRF evaluation.
/// Used for leader selection weight computation.
#[derive(Clone, Debug, PartialEq)]
pub struct VrfOutput(pub Vec<u8>);

impl VrfOutput {
    /// Convert VRF output bytes to a normalized f64 in [0, 1].
    ///
    /// Takes the first 8 bytes as a big-endian u64, then divides by u64::MAX.
    /// This is deterministic and uniform for cryptographic VRF outputs.
    ///
    /// # Panics
    ///
    /// Panics if the VRF output has fewer than 8 bytes.
    pub fn to_f64_normalized(&self) -> f64 {
        assert!(
            self.0.len() >= 8,
            "VRF output must be at least 8 bytes, got {}",
            self.0.len()
        );
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.0[..8]);
        let val = u64::from_be_bytes(bytes);
        // Normalize to [0, 1]. We add 1.0 to denominator conceptually but
        // u64::MAX as f64 is close enough for leader selection purposes.
        val as f64 / u64::MAX as f64
    }
}

/// VRF proof — allows any verifier to confirm the VRF output was computed correctly
/// from the signer's secret key and the input seed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VrfProof(pub Vec<u8>);

/// SHA-256 hash digest, used for block hashes, Merkle roots, etc.
pub type Hash256 = [u8; 32];

/// Helper: hex-encode the first 4 bytes for debug display.
fn hex_prefix(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(4)
        .map(|b| format!("{:02x}", b))
        .collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vrf_output_normalized_range() {
        // All zeros -> 0.0
        let zero = VrfOutput(vec![0u8; 8]);
        assert_eq!(zero.to_f64_normalized(), 0.0);

        // All 0xFF -> ~1.0
        let max = VrfOutput(vec![0xFF; 8]);
        let val = max.to_f64_normalized();
        assert!(val > 0.999 && val <= 1.0);

        // Mid-range
        let mid = VrfOutput(vec![0x80, 0, 0, 0, 0, 0, 0, 0]);
        let val = mid.to_f64_normalized();
        assert!(val > 0.49 && val < 0.51);
    }

    #[test]
    #[should_panic(expected = "VRF output must be at least 8 bytes")]
    fn test_vrf_output_too_short() {
        let short = VrfOutput(vec![0u8; 4]);
        short.to_f64_normalized();
    }
}
