//! Cryptographic primitive types for PRISM.
//!
//! Opaque byte wrappers following the AI-QBFT pattern. No cryptographic logic here —
//! actual signing/verification lives in prism-crypto (Phase 2).

/// SHA3-256 hash output — 32 bytes.
pub type Hash256 = [u8; 32];

/// Dilithium-3 (ML-DSA-65) public key.
///
/// NIST Level 3 post-quantum digital signature public key.
/// Standard size: 1952 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DilithiumPublicKey(pub Vec<u8>);

impl DilithiumPublicKey {
    /// Creates a new public key from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Returns the raw bytes of the public key.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Dilithium-3 (ML-DSA-65) digital signature.
///
/// Variable-length PQC signature (typically ~3293 bytes for Dilithium-3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DilithiumSignature(pub Vec<u8>);

impl DilithiumSignature {
    /// Creates a new signature from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Creates an empty placeholder signature (to be filled after signing).
    pub fn empty() -> Self {
        Self(Vec::new())
    }

    /// Returns true if this is an empty placeholder signature.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the raw bytes of the signature.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// VRF (Verifiable Random Function) output.
///
/// Used for committee selection and VRF-based timestamps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VrfOutput(pub Vec<u8>);

impl VrfOutput {
    /// Creates a new VRF output from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Normalizes the VRF output to a float in [0, 1).
    ///
    /// Takes the first 8 bytes as a big-endian u64, divides by u64::MAX.
    /// Deterministic for the same input bytes.
    pub fn to_f64_normalized(&self) -> f64 {
        if self.0.len() < 8 {
            return 0.0;
        }
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.0[..8]);
        let val = u64::from_be_bytes(bytes);
        val as f64 / u64::MAX as f64
    }

    /// Returns the raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// VRF proof — proves the VRF output was correctly computed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VrfProof(pub Vec<u8>);

impl VrfProof {
    /// Creates a new VRF proof from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Returns the raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Perceptual hash of content (modality-specific).
///
/// Survives reasonable transforms (compression, resize) while changing
/// if content is materially altered. Compared via Hamming distance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerceptualHash(pub Vec<u8>);

impl PerceptualHash {
    /// Creates a new perceptual hash from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Returns the raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Computes the Hamming distance between two perceptual hashes.
    ///
    /// Counts the number of differing bits. Lower distance = more similar content.
    pub fn hamming_distance(&self, other: &Self) -> u32 {
        let min_len = self.0.len().min(other.0.len());
        let max_len = self.0.len().max(other.0.len());
        let mut distance: u32 = 0;

        // Count differing bits in overlapping region
        for i in 0..min_len {
            distance += (self.0[i] ^ other.0[i]).count_ones();
        }

        // Extra bytes in the longer hash count as all-different bits
        distance += ((max_len - min_len) * 8) as u32;
        distance
    }
}
