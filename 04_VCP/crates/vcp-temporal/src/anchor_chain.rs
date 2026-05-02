//! Temporal anchor chain construction and management.
//!
//! A `TemporalAnchorChain` maintains an append-only hash chain of
//! `TemporalAnchor` entries. Each anchor's ID is derived from
//! `COMMIT_SHA256("temporal", prev_hash || proof_hash)`.
//!
//! ## Invariants
//!
//! - Sequence numbers are strictly monotonically increasing.
//! - Each anchor's `prev_hash` matches the previous anchor's `anchor_id`.
//! - The genesis anchor has `prev_hash = [0; 32]` and `sequence = 0`.
//! - TSA timestamps must be non-decreasing across anchors (causal ordering).

use vcp_commitment::domain_sha256::commit_sha256;
use vcp_types::errors::VCPError;
use vcp_types::temporal::TemporalAnchor;

/// An append-only chain of temporal anchors.
///
/// Maintains the invariant that each anchor is hash-linked to its
/// predecessor, creating an unforgeable causal ordering.
#[derive(Debug, Clone)]
pub struct TemporalAnchorChain {
    anchors: Vec<TemporalAnchor>,
}

impl TemporalAnchorChain {
    /// Creates a new chain with a genesis anchor.
    ///
    /// The genesis anchor has `prev_hash = [0; 32]`, `sequence = 0`.
    ///
    /// # Arguments
    ///
    /// * `proof_hash` — Hash of the first proof to anchor.
    /// * `tsa_timestamps` — TSA timestamps for the genesis anchor.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::EmptyInput` if no timestamps are provided.
    pub fn new_genesis(
        proof_hash: [u8; 32],
        tsa_timestamps: Vec<u64>,
    ) -> Result<Self, VCPError> {
        let prev_hash = [0u8; 32];
        let anchor_id = compute_anchor_id(&prev_hash, &proof_hash)?;

        let anchor = TemporalAnchor::new(
            anchor_id,
            prev_hash,
            0,
            proof_hash,
            tsa_timestamps,
        )?;

        Ok(Self {
            anchors: vec![anchor],
        })
    }

    /// Appends a new anchor to the chain.
    ///
    /// The new anchor's `prev_hash` is set to the current tail's `anchor_id`,
    /// and the sequence number is incremented.
    ///
    /// # Arguments
    ///
    /// * `proof_hash` — Hash of the proof to anchor.
    /// * `tsa_timestamps` — TSA timestamps for this anchor.
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if no timestamps are provided.
    pub fn append(
        &mut self,
        proof_hash: [u8; 32],
        tsa_timestamps: Vec<u64>,
    ) -> Result<(), VCPError> {
        let tail = self.anchors.last().unwrap();
        let prev_hash = *tail.anchor_id();
        let sequence = tail.sequence() + 1;
        let anchor_id = compute_anchor_id(&prev_hash, &proof_hash)?;

        let anchor = TemporalAnchor::new(
            anchor_id,
            prev_hash,
            sequence,
            proof_hash,
            tsa_timestamps,
        )?;

        self.anchors.push(anchor);
        Ok(())
    }

    /// Returns the anchors in the chain.
    pub fn anchors(&self) -> &[TemporalAnchor] {
        &self.anchors
    }

    /// Returns the chain length.
    pub fn len(&self) -> usize {
        self.anchors.len()
    }

    /// Returns true if the chain is empty (should never happen after construction).
    pub fn is_empty(&self) -> bool {
        self.anchors.is_empty()
    }

    /// Returns the tail (most recent) anchor.
    pub fn tail(&self) -> &TemporalAnchor {
        self.anchors.last().unwrap()
    }

    /// Returns the genesis (first) anchor.
    pub fn genesis(&self) -> &TemporalAnchor {
        self.anchors.first().unwrap()
    }

    /// Returns the hash of the entire chain (tail's anchor_id).
    pub fn chain_hash(&self) -> &[u8; 32] {
        self.tail().anchor_id()
    }
}

/// Computes a temporal anchor ID: `COMMIT_SHA256("temporal", prev_hash || proof_hash)`.
fn compute_anchor_id(
    prev_hash: &[u8; 32],
    proof_hash: &[u8; 32],
) -> Result<[u8; 32], VCPError> {
    let mut data = Vec::with_capacity(64);
    data.extend_from_slice(prev_hash);
    data.extend_from_slice(proof_hash);
    commit_sha256("temporal", &data)
}

/// Verifies the hash chain integrity of a `TemporalAnchorChain`.
///
/// Checks:
/// 1. Genesis anchor has `prev_hash = [0; 32]` and `sequence = 0`.
/// 2. Each subsequent anchor has correct `prev_hash` and incrementing sequence.
/// 3. Each anchor's `anchor_id` matches recomputed value.
///
/// # Returns
///
/// `Ok(true)` if the chain is valid, `Err` on structural violations.
pub fn verify_chain_integrity(chain: &TemporalAnchorChain) -> Result<bool, VCPError> {
    let anchors = chain.anchors();

    if anchors.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "verify_chain_integrity",
        });
    }

    // Check genesis.
    let genesis = &anchors[0];
    if !genesis.is_genesis() {
        return Ok(false);
    }

    // Verify genesis anchor_id.
    let expected_id = compute_anchor_id(genesis.prev_hash(), genesis.proof_hash())?;
    if genesis.anchor_id() != &expected_id {
        return Ok(false);
    }

    // Check each subsequent anchor.
    for i in 1..anchors.len() {
        let prev = &anchors[i - 1];
        let curr = &anchors[i];

        // Sequence must increment.
        if curr.sequence() != prev.sequence() + 1 {
            return Err(VCPError::TemporalChainBroken {
                sequence: curr.sequence(),
            });
        }

        // prev_hash must link to previous anchor_id.
        if curr.prev_hash() != prev.anchor_id() {
            return Err(VCPError::TemporalChainBroken {
                sequence: curr.sequence(),
            });
        }

        // anchor_id must match content.
        let expected_id = compute_anchor_id(curr.prev_hash(), curr.proof_hash())?;
        if curr.anchor_id() != &expected_id {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Verifies that TSA timestamps are non-decreasing across anchors.
///
/// Uses median timestamps to compare anchors, since median is resistant
/// to outlier manipulation.
pub fn verify_temporal_ordering(chain: &TemporalAnchorChain) -> Result<bool, VCPError> {
    let anchors = chain.anchors();
    for i in 1..anchors.len() {
        if anchors[i].median_timestamp() < anchors[i - 1].median_timestamp() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Verifies TSA timestamp consensus within each anchor.
///
/// For each anchor, the spread between earliest and latest TSA timestamp
/// must not exceed `tolerance_ms`.
pub fn verify_tsa_consensus(
    chain: &TemporalAnchorChain,
    tolerance_ms: u64,
) -> Result<bool, VCPError> {
    for anchor in chain.anchors() {
        if anchor.timestamp_spread() > tolerance_ms {
            return Err(VCPError::TimestampConsensusExceeded {
                spread_ms: anchor.timestamp_spread(),
                tolerance_ms,
            });
        }
    }
    Ok(true)
}

/// Verifies that each anchor has at least `min_count` TSA timestamps.
pub fn verify_min_tsa_count(
    chain: &TemporalAnchorChain,
    min_count: usize,
) -> Result<bool, VCPError> {
    for anchor in chain.anchors() {
        if anchor.tsa_timestamps().len() < min_count {
            return Err(VCPError::InsufficientTimestamps {
                actual: anchor.tsa_timestamps().len(),
                required: min_count,
            });
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genesis_chain_creation() {
        let chain = TemporalAnchorChain::new_genesis(
            [0xAA; 32],
            vec![1000, 1001, 1002],
        )
        .unwrap();
        assert_eq!(chain.len(), 1);
        assert!(chain.genesis().is_genesis());
        assert_eq!(chain.genesis().sequence(), 0);
    }

    #[test]
    fn append_creates_linked_chain() {
        let mut chain = TemporalAnchorChain::new_genesis(
            [0xAA; 32],
            vec![1000],
        )
        .unwrap();
        chain.append([0xBB; 32], vec![2000]).unwrap();
        chain.append([0xCC; 32], vec![3000]).unwrap();

        assert_eq!(chain.len(), 3);
        assert_eq!(chain.anchors()[0].sequence(), 0);
        assert_eq!(chain.anchors()[1].sequence(), 1);
        assert_eq!(chain.anchors()[2].sequence(), 2);

        // Each anchor's prev_hash links to predecessor.
        assert_eq!(
            chain.anchors()[1].prev_hash(),
            chain.anchors()[0].anchor_id()
        );
        assert_eq!(
            chain.anchors()[2].prev_hash(),
            chain.anchors()[1].anchor_id()
        );
    }

    #[test]
    fn verify_integrity_valid_chain() {
        let mut chain = TemporalAnchorChain::new_genesis([1; 32], vec![100]).unwrap();
        chain.append([2; 32], vec![200]).unwrap();
        chain.append([3; 32], vec![300]).unwrap();
        assert!(verify_chain_integrity(&chain).unwrap());
    }

    #[test]
    fn verify_integrity_single_anchor() {
        let chain = TemporalAnchorChain::new_genesis([0xFF; 32], vec![500]).unwrap();
        assert!(verify_chain_integrity(&chain).unwrap());
    }

    #[test]
    fn anchor_id_deterministic() {
        let chain1 = TemporalAnchorChain::new_genesis([0xAA; 32], vec![1000]).unwrap();
        let chain2 = TemporalAnchorChain::new_genesis([0xAA; 32], vec![2000]).unwrap();
        // Same proof_hash and prev_hash → same anchor_id regardless of timestamps.
        assert_eq!(chain1.genesis().anchor_id(), chain2.genesis().anchor_id());
    }

    #[test]
    fn anchor_id_differs_with_proof_hash() {
        let chain1 = TemporalAnchorChain::new_genesis([0xAA; 32], vec![1000]).unwrap();
        let chain2 = TemporalAnchorChain::new_genesis([0xBB; 32], vec![1000]).unwrap();
        assert_ne!(chain1.genesis().anchor_id(), chain2.genesis().anchor_id());
    }

    #[test]
    fn verify_temporal_ordering_valid() {
        let mut chain = TemporalAnchorChain::new_genesis([1; 32], vec![100, 101]).unwrap();
        chain.append([2; 32], vec![200, 201]).unwrap();
        chain.append([3; 32], vec![300, 301]).unwrap();
        assert!(verify_temporal_ordering(&chain).unwrap());
    }

    #[test]
    fn verify_temporal_ordering_equal_ok() {
        let mut chain = TemporalAnchorChain::new_genesis([1; 32], vec![100]).unwrap();
        chain.append([2; 32], vec![100]).unwrap(); // Same timestamp is OK.
        assert!(verify_temporal_ordering(&chain).unwrap());
    }

    #[test]
    fn verify_temporal_ordering_backwards_fails() {
        let mut chain = TemporalAnchorChain::new_genesis([1; 32], vec![200]).unwrap();
        chain.append([2; 32], vec![100]).unwrap(); // Goes backward.
        assert!(!verify_temporal_ordering(&chain).unwrap());
    }

    #[test]
    fn verify_tsa_consensus_within_tolerance() {
        let mut chain = TemporalAnchorChain::new_genesis([1; 32], vec![1000, 1020, 1010]).unwrap();
        chain.append([2; 32], vec![2000, 2015]).unwrap();
        // Spread for first: 20ms, second: 15ms. Tolerance: 50ms.
        assert!(verify_tsa_consensus(&chain, 50).unwrap());
    }

    #[test]
    fn verify_tsa_consensus_exceeded() {
        let chain = TemporalAnchorChain::new_genesis(
            [1; 32],
            vec![1000, 2000], // Spread = 1000ms
        )
        .unwrap();
        let result = verify_tsa_consensus(&chain, 500);
        assert!(result.is_err());
        match result.unwrap_err() {
            VCPError::TimestampConsensusExceeded { spread_ms, tolerance_ms } => {
                assert_eq!(spread_ms, 1000);
                assert_eq!(tolerance_ms, 500);
            }
            e => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn verify_min_tsa_count_sufficient() {
        let chain = TemporalAnchorChain::new_genesis(
            [1; 32],
            vec![100, 101, 102],
        )
        .unwrap();
        assert!(verify_min_tsa_count(&chain, 3).unwrap());
    }

    #[test]
    fn verify_min_tsa_count_insufficient() {
        let chain = TemporalAnchorChain::new_genesis([1; 32], vec![100]).unwrap();
        let result = verify_min_tsa_count(&chain, 3);
        assert!(result.is_err());
        match result.unwrap_err() {
            VCPError::InsufficientTimestamps { actual, required } => {
                assert_eq!(actual, 1);
                assert_eq!(required, 3);
            }
            e => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn chain_hash_is_tail_anchor_id() {
        let mut chain = TemporalAnchorChain::new_genesis([1; 32], vec![100]).unwrap();
        chain.append([2; 32], vec![200]).unwrap();
        assert_eq!(chain.chain_hash(), chain.tail().anchor_id());
    }

    #[test]
    fn genesis_rejects_empty_timestamps() {
        let result = TemporalAnchorChain::new_genesis([1; 32], vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn append_rejects_empty_timestamps() {
        let mut chain = TemporalAnchorChain::new_genesis([1; 32], vec![100]).unwrap();
        let result = chain.append([2; 32], vec![]);
        assert!(result.is_err());
    }
}
