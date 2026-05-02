//! Temporal anchoring types for proof freshness.
//!
//! Provides types for anchoring verification proofs to real-world time
//! via hash chains and Timestamp Authority (TSA) signatures (Section 15).
//!
//! ## Invariant
//!
//! A temporal anchor's `anchor_id` is deterministically derived from
//! `COMMIT_SHA256("temporal", prev_hash || proof_hash)`, creating an
//! unforgeable binding between the hash chain and the proof content.

use crate::errors::VCPError;
use core::fmt;

/// A temporal anchor binding a proof to a point in the hash chain.
///
/// Each anchor references its predecessor (via `prev_hash`), creating
/// an append-only chain. TSA timestamps from multiple independent
/// authorities provide wall-clock anchoring.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TemporalAnchor {
    /// Unique identifier for this anchor, derived from content.
    anchor_id: [u8; 32],
    /// Hash of the previous anchor in the chain (zero for genesis).
    prev_hash: [u8; 32],
    /// Monotonically increasing sequence number within the chain.
    sequence: u64,
    /// Hash of the proof this anchor is bound to.
    proof_hash: [u8; 32],
    /// Timestamps from independent TSA providers (milliseconds since epoch).
    tsa_timestamps: Vec<u64>,
}

impl TemporalAnchor {
    /// Creates a new temporal anchor.
    ///
    /// # Arguments
    ///
    /// * `anchor_id` — Content-derived identifier.
    /// * `prev_hash` — Hash of the previous anchor (all zeros for genesis).
    /// * `sequence` — Sequence number (must be 0 for genesis anchors).
    /// * `proof_hash` — Hash of the proof being anchored.
    /// * `tsa_timestamps` — Wall-clock timestamps from TSA providers.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::EmptyInput` if no TSA timestamps are provided.
    pub fn new(
        anchor_id: [u8; 32],
        prev_hash: [u8; 32],
        sequence: u64,
        proof_hash: [u8; 32],
        tsa_timestamps: Vec<u64>,
    ) -> Result<Self, VCPError> {
        if tsa_timestamps.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "temporal_anchor_timestamps",
            });
        }
        Ok(Self {
            anchor_id,
            prev_hash,
            sequence,
            proof_hash,
            tsa_timestamps,
        })
    }

    /// Returns the anchor's content-derived identifier.
    pub fn anchor_id(&self) -> &[u8; 32] {
        &self.anchor_id
    }

    /// Returns the previous anchor's hash.
    pub fn prev_hash(&self) -> &[u8; 32] {
        &self.prev_hash
    }

    /// Returns the sequence number in the hash chain.
    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    /// Returns the hash of the anchored proof.
    pub fn proof_hash(&self) -> &[u8; 32] {
        &self.proof_hash
    }

    /// Returns the TSA timestamps.
    pub fn tsa_timestamps(&self) -> &[u64] {
        &self.tsa_timestamps
    }

    /// Returns the median TSA timestamp as the canonical time for this anchor.
    ///
    /// Median is used instead of mean to resist outlier manipulation.
    pub fn median_timestamp(&self) -> u64 {
        let mut sorted = self.tsa_timestamps.clone();
        sorted.sort_unstable();
        let len = sorted.len();
        if len % 2 == 0 {
            (sorted[len / 2 - 1] + sorted[len / 2]) / 2
        } else {
            sorted[len / 2]
        }
    }

    /// Returns the spread between the earliest and latest TSA timestamp.
    pub fn timestamp_spread(&self) -> u64 {
        let min = self.tsa_timestamps.iter().copied().min().unwrap_or(0);
        let max = self.tsa_timestamps.iter().copied().max().unwrap_or(0);
        max - min
    }

    /// Returns whether this is the genesis anchor (sequence 0, prev_hash all zeros).
    pub fn is_genesis(&self) -> bool {
        self.sequence == 0 && self.prev_hash == [0u8; 32]
    }
}

impl fmt::Display for TemporalAnchor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "TemporalAnchor(seq={}, tsa_count={}, median={})",
            self.sequence,
            self.tsa_timestamps.len(),
            self.median_timestamp()
        )
    }
}

/// A freshness certificate asserting a proof's temporal validity.
///
/// Binds a proof to a time window during which it is considered fresh.
/// After the validity window expires, the proof's trust decays according
/// to the configured decay function (Section 16).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FreshnessCertificate {
    /// The proof this certificate covers.
    proof_id: [u8; 32],
    /// Issuance time (milliseconds since epoch).
    issued_at: u64,
    /// Expiry time (milliseconds since epoch).
    expires_at: u64,
    /// Hash of the temporal anchor chain at issuance.
    anchor_chain_hash: [u8; 32],
}

impl FreshnessCertificate {
    /// Creates a new freshness certificate.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` if `expires_at <= issued_at`.
    pub fn new(
        proof_id: [u8; 32],
        issued_at: u64,
        expires_at: u64,
        anchor_chain_hash: [u8; 32],
    ) -> Result<Self, VCPError> {
        if expires_at <= issued_at {
            return Err(VCPError::InvalidConfigValue {
                parameter: "expires_at",
                value: expires_at.to_string(),
                min: (issued_at + 1).to_string(),
                max: u64::MAX.to_string(),
            });
        }
        Ok(Self {
            proof_id,
            issued_at,
            expires_at,
            anchor_chain_hash,
        })
    }

    /// Returns the proof ID this certificate covers.
    pub fn proof_id(&self) -> &[u8; 32] {
        &self.proof_id
    }

    /// Returns the issuance timestamp.
    pub fn issued_at(&self) -> u64 {
        self.issued_at
    }

    /// Returns the expiry timestamp.
    pub fn expires_at(&self) -> u64 {
        self.expires_at
    }

    /// Returns the anchor chain hash at issuance.
    pub fn anchor_chain_hash(&self) -> &[u8; 32] {
        &self.anchor_chain_hash
    }

    /// Returns the validity duration in milliseconds.
    pub fn validity_duration_ms(&self) -> u64 {
        self.expires_at - self.issued_at
    }

    /// Returns whether the certificate is still valid at the given time.
    pub fn is_valid_at(&self, now_ms: u64) -> bool {
        now_ms >= self.issued_at && now_ms < self.expires_at
    }

    /// Returns the age of the certificate in milliseconds, or `None` if `now` is before issuance.
    pub fn age_ms(&self, now_ms: u64) -> Option<u64> {
        now_ms.checked_sub(self.issued_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporal_anchor_valid() {
        let anchor = TemporalAnchor::new(
            [1; 32],
            [0; 32],
            0,
            [2; 32],
            vec![1000, 1001, 1002],
        ).unwrap();
        assert_eq!(anchor.sequence(), 0);
        assert!(anchor.is_genesis());
    }

    #[test]
    fn temporal_anchor_rejects_empty_timestamps() {
        let result = TemporalAnchor::new([1; 32], [0; 32], 0, [2; 32], vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn temporal_anchor_median_odd() {
        let anchor = TemporalAnchor::new(
            [1; 32], [0; 32], 0, [2; 32],
            vec![100, 200, 300],
        ).unwrap();
        assert_eq!(anchor.median_timestamp(), 200);
    }

    #[test]
    fn temporal_anchor_median_even() {
        let anchor = TemporalAnchor::new(
            [1; 32], [0; 32], 0, [2; 32],
            vec![100, 200, 300, 400],
        ).unwrap();
        assert_eq!(anchor.median_timestamp(), 250);
    }

    #[test]
    fn temporal_anchor_spread() {
        let anchor = TemporalAnchor::new(
            [1; 32], [0; 32], 0, [2; 32],
            vec![1000, 1050, 1020],
        ).unwrap();
        assert_eq!(anchor.timestamp_spread(), 50);
    }

    #[test]
    fn temporal_anchor_non_genesis() {
        let anchor = TemporalAnchor::new(
            [1; 32], [0xFF; 32], 5, [2; 32],
            vec![1000],
        ).unwrap();
        assert!(!anchor.is_genesis());
    }

    #[test]
    fn freshness_certificate_valid() {
        let cert = FreshnessCertificate::new(
            [1; 32],
            1000,
            2000,
            [2; 32],
        ).unwrap();
        assert_eq!(cert.validity_duration_ms(), 1000);
        assert!(cert.is_valid_at(1500));
        assert!(!cert.is_valid_at(2000)); // Expiry is exclusive.
        assert!(!cert.is_valid_at(999));
    }

    #[test]
    fn freshness_certificate_rejects_backwards_expiry() {
        let result = FreshnessCertificate::new([1; 32], 2000, 1000, [2; 32]);
        assert!(result.is_err());
    }

    #[test]
    fn freshness_certificate_rejects_equal_times() {
        let result = FreshnessCertificate::new([1; 32], 1000, 1000, [2; 32]);
        assert!(result.is_err());
    }

    #[test]
    fn freshness_certificate_age() {
        let cert = FreshnessCertificate::new([1; 32], 1000, 2000, [2; 32]).unwrap();
        assert_eq!(cert.age_ms(1500), Some(500));
        assert_eq!(cert.age_ms(1000), Some(0));
        assert_eq!(cert.age_ms(999), None);
    }
}
