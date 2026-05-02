//! Validator identity and committee types for AI-QBFT.
//!
//! A [`ValidatorId`] uniquely identifies a consensus participant.
//! A [`ValidatorInfo`] bundles a validator's identity with their cryptographic keys.
//! A [`ValidatorSet`] is the ordered set of validators for a given epoch.

use crate::crypto::DilithiumPublicKey;

/// Unique identifier for a validator node.
/// Typically derived as a hash of the validator's Dilithium-3 public key.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ValidatorId(pub Vec<u8>);

impl ValidatorId {
    /// Create a ValidatorId from raw bytes.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Create a ValidatorId from a numeric index (for testing).
    pub fn from_index(index: u32) -> Self {
        Self(index.to_be_bytes().to_vec())
    }
}

/// Full information about a validator, including cryptographic keys.
#[derive(Clone, Debug, PartialEq)]
pub struct ValidatorInfo {
    /// Unique identifier for this validator.
    pub id: ValidatorId,
    /// Dilithium-3 public key used for signature verification.
    pub dilithium_pk: DilithiumPublicKey,
}

/// Ordered set of validators active in a given epoch.
/// The ordering is canonical — all nodes must agree on the same ordering
/// for deterministic leader selection.
#[derive(Clone, Debug, PartialEq)]
pub struct ValidatorSet {
    /// Validators in canonical order. Index positions are used by VAIC.
    pub validators: Vec<ValidatorInfo>,
}

impl ValidatorSet {
    /// Create a new validator set from a list of validators.
    ///
    /// # Arguments
    ///
    /// * `validators` - Ordered list of validator info structs.
    pub fn new(validators: Vec<ValidatorInfo>) -> Self {
        Self { validators }
    }

    /// Number of validators in the set.
    pub fn len(&self) -> usize {
        self.validators.len()
    }

    /// Returns true if the validator set is empty.
    pub fn is_empty(&self) -> bool {
        self.validators.is_empty()
    }

    /// Maximum number of Byzantine faults tolerable: f = floor((n-1)/3).
    pub fn max_byzantine(&self) -> usize {
        if self.validators.is_empty() {
            return 0;
        }
        (self.validators.len() - 1) / 3
    }

    /// Quorum size required for safety.
    ///
    /// Uses `ceil((n + f + 1) / 2)` where `f = floor((n-1)/3)`.
    /// This equals `2f+1` for standard `n=3f+1` committees and is
    /// stricter for non-standard committee sizes (e.g. n=5,6).
    pub fn quorum_size(&self) -> usize {
        if self.validators.is_empty() {
            return 0;
        }
        let f = self.max_byzantine();
        (self.validators.len() + f + 1).div_ceil(2)
    }

    /// Look up a validator by ID. Returns the index and info if found.
    pub fn find_by_id(&self, id: &ValidatorId) -> Option<(usize, &ValidatorInfo)> {
        self.validators
            .iter()
            .enumerate()
            .find(|(_, v)| v.id == *id)
    }

    /// Check if a validator ID is a member of this set.
    pub fn contains(&self, id: &ValidatorId) -> bool {
        self.validators.iter().any(|v| v.id == *id)
    }

    /// Get validator IDs in order.
    pub fn validator_ids(&self) -> Vec<ValidatorId> {
        self.validators.iter().map(|v| v.id.clone()).collect()
    }
}

/// Information about the current committee for a given round.
#[derive(Clone, Debug, PartialEq)]
pub struct CommitteeInfo {
    /// The epoch this committee is active for.
    pub epoch: u64,
    /// The validator set forming the committee.
    pub validator_set: ValidatorSet,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_set(n: usize) -> ValidatorSet {
        let validators = (0..n)
            .map(|i| ValidatorInfo {
                id: ValidatorId::from_index(i as u32),
                dilithium_pk: DilithiumPublicKey(vec![i as u8; 32]),
            })
            .collect();
        ValidatorSet::new(validators)
    }

    #[test]
    fn test_quorum_size_generalized_formula() {
        assert_eq!(make_set(4).quorum_size(), 3);
        assert_eq!(make_set(7).quorum_size(), 5);
        assert_eq!(make_set(10).quorum_size(), 7);

        // Non-standard sizes require a stricter threshold than 2f+1.
        assert_eq!(make_set(5).quorum_size(), 4);
        assert_eq!(make_set(6).quorum_size(), 4);
    }
}
