//! Quorum logic for AI-QBFT.
//!
//! Implements 2f+1 threshold vote collection with deduplication and
//! committee membership verification. Used by the state machine to
//! determine when sufficient votes have been collected for PREPARE,
//! COMMIT, VIEW_CHANGE, and MODE_TRANSITION phases.
//!
//! ## Quorum Intersection Property
//!
//! Any two quorums of size 2f+1 from a set of n=3f+1 validators
//! must share at least one honest validator. This is the foundation
//! of BFT safety.

use aiqbft_types::consensus::VoteType;
use aiqbft_types::crypto::{DilithiumSignature, Hash256};
use aiqbft_types::validator::{ValidatorId, ValidatorSet};

/// Tracks collected votes for a specific (height, view, block_hash) tuple.
///
/// Handles deduplication: a validator can only vote once per tuple.
/// Rejects votes from non-committee members.
#[derive(Clone, Debug)]
pub struct VoteCollector {
    /// What type of votes we're collecting (Prepare, Commit, etc.).
    vote_type: VoteType,
    /// The height this collector is for.
    height: u64,
    /// The view this collector is for.
    view: u64,
    /// The block hash being voted on (None for ViewChange votes).
    block_hash: Option<Hash256>,
    /// The committee that's allowed to vote.
    committee: ValidatorSet,
    /// Collected votes: validator ID -> signature. Enforces deduplication.
    votes: Vec<(ValidatorId, DilithiumSignature)>,
    /// Set of validator IDs that have already voted (for O(n) dedup).
    voted: Vec<ValidatorId>,
}

/// Error from attempting to add a vote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoteError {
    /// The validator is not a member of the current committee.
    NotCommitteeMember(ValidatorId),
    /// The validator has already cast a vote (duplicate).
    DuplicateVote(ValidatorId),
    /// The vote is for a different height/view than this collector.
    WrongHeightOrView {
        expected_height: u64,
        expected_view: u64,
        got_height: u64,
        got_view: u64,
    },
    /// The vote is for a different block hash.
    WrongBlockHash,
}

impl VoteCollector {
    /// Create a new vote collector.
    ///
    /// # Arguments
    ///
    /// * `vote_type` - Type of votes to collect.
    /// * `height` - Block height.
    /// * `view` - View number.
    /// * `block_hash` - Block hash being voted on (None for ViewChange).
    /// * `committee` - The validator set allowed to vote.
    pub fn new(
        vote_type: VoteType,
        height: u64,
        view: u64,
        block_hash: Option<Hash256>,
        committee: ValidatorSet,
    ) -> Self {
        Self {
            vote_type,
            height,
            view,
            block_hash,
            committee,
            votes: Vec::new(),
            voted: Vec::new(),
        }
    }

    /// Attempt to add a vote from a validator.
    ///
    /// # Arguments
    ///
    /// * `validator_id` - The voting validator.
    /// * `signature` - Their Dilithium-3 signature (already verified by caller).
    /// * `vote_height` - Height claimed in the vote.
    /// * `vote_view` - View claimed in the vote.
    /// * `vote_block_hash` - Block hash claimed in the vote (None for ViewChange).
    ///
    /// # Returns
    ///
    /// `Ok(vote_count)` with the new total vote count, or `Err(VoteError)`.
    pub fn add_vote(
        &mut self,
        validator_id: ValidatorId,
        signature: DilithiumSignature,
        vote_height: u64,
        vote_view: u64,
        vote_block_hash: Option<&Hash256>,
    ) -> Result<usize, VoteError> {
        // Check committee membership.
        if !self.committee.contains(&validator_id) {
            return Err(VoteError::NotCommitteeMember(validator_id));
        }

        // Check height and view match.
        if vote_height != self.height || vote_view != self.view {
            return Err(VoteError::WrongHeightOrView {
                expected_height: self.height,
                expected_view: self.view,
                got_height: vote_height,
                got_view: vote_view,
            });
        }

        // Check block hash matches (if applicable).
        if let Some(expected_hash) = &self.block_hash {
            match vote_block_hash {
                Some(hash) if hash != expected_hash => {
                    return Err(VoteError::WrongBlockHash);
                }
                None => {
                    return Err(VoteError::WrongBlockHash);
                }
                _ => {}
            }
        }

        // Check for duplicate vote.
        if self.voted.contains(&validator_id) {
            return Err(VoteError::DuplicateVote(validator_id));
        }

        // Add the vote.
        self.voted.push(validator_id.clone());
        self.votes.push((validator_id, signature));

        Ok(self.votes.len())
    }

    /// Check if the quorum threshold (2f+1) has been reached.
    pub fn has_quorum(&self) -> bool {
        self.votes.len() >= self.committee.quorum_size()
    }

    /// Get the number of votes collected so far.
    pub fn vote_count(&self) -> usize {
        self.votes.len()
    }

    /// Get the quorum size required (2f+1).
    pub fn quorum_size(&self) -> usize {
        self.committee.quorum_size()
    }

    /// Get the vote type.
    pub fn vote_type(&self) -> VoteType {
        self.vote_type
    }

    /// Get collected votes as (validator_id, signature) pairs.
    pub fn votes(&self) -> &[(ValidatorId, DilithiumSignature)] {
        &self.votes
    }

    /// Get the height this collector is for.
    pub fn height(&self) -> u64 {
        self.height
    }

    /// Get the view this collector is for.
    pub fn view(&self) -> u64 {
        self.view
    }

    /// Get the block hash this collector is for.
    pub fn block_hash(&self) -> Option<&Hash256> {
        self.block_hash.as_ref()
    }
}

/// Compute the quorum size for a given number of validators.
///
/// Uses `ceil((n + f + 1) / 2)` which guarantees quorum intersection
/// (overlap > f) for ANY n >= 3f+1. This equals 2f+1 when n = 3f+1
/// (the standard BFT case for n=4,7,10,100), and is slightly larger
/// when n is not of the form 3f+1 to maintain safety.
///
/// # Arguments
///
/// * `n` - Total number of validators.
///
/// # Returns
///
/// The minimum number of matching votes required for quorum.
///
/// # Panics
///
/// Panics if `n` is 0.
pub fn quorum_for_n(n: usize) -> usize {
    assert!(n > 0, "Validator count must be positive");
    let f = (n - 1) / 3;
    // ceil((n + f + 1) / 2) guarantees any two quorums overlap in > f members.
    // For n = 3f+1 this simplifies to 2f+1 (standard BFT quorum).
    (n + f + 1).div_ceil(2)
}

/// Compute the maximum number of Byzantine faults tolerable for n validators.
///
/// # Arguments
///
/// * `n` - Total number of validators.
///
/// # Returns
///
/// f = floor((n-1)/3).
pub fn max_byzantine_for_n(n: usize) -> usize {
    assert!(n > 0, "Validator count must be positive");
    (n - 1) / 3
}

/// Verify the quorum intersection property: any two quorums of size 2f+1
/// from n validators must overlap in at least one honest validator.
///
/// This is a mathematical proof check: for n >= 3f+1 and quorum = 2f+1,
/// two quorums share at least (2*(2f+1) - n) = (4f+2 - 3f - 1) = f+1 members.
/// Since at most f are Byzantine, at least one shared member is honest.
///
/// # Arguments
///
/// * `n` - Total validators.
/// * `f` - Maximum Byzantine faults.
///
/// # Returns
///
/// `true` if the quorum intersection property holds.
pub fn verify_quorum_intersection(n: usize, f: usize) -> bool {
    if n == 0 || f >= n {
        return false;
    }
    let quorum = quorum_for_n(n);
    // Two quorums of size `quorum` from `n` members overlap in at least
    // 2*quorum - n members. We need this overlap > f (at least one honest).
    let overlap = (2 * quorum).saturating_sub(n);
    overlap > f
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiqbft_types::crypto::DilithiumPublicKey;
    use aiqbft_types::validator::ValidatorInfo;

    fn make_validator_set(n: usize) -> ValidatorSet {
        let validators = (0..n)
            .map(|i| ValidatorInfo {
                id: ValidatorId::from_index(i as u32),
                dilithium_pk: DilithiumPublicKey(vec![i as u8; 32]),
            })
            .collect();
        ValidatorSet::new(validators)
    }

    fn make_sig(val: u8) -> DilithiumSignature {
        DilithiumSignature(vec![val; 32])
    }

    #[test]
    fn test_2f_plus_1_quorum_for_n_4_7_10_100() {
        // n=4: f=1, quorum=3
        assert_eq!(quorum_for_n(4), 3);
        assert_eq!(max_byzantine_for_n(4), 1);

        // n=7: f=2, quorum=5
        assert_eq!(quorum_for_n(7), 5);
        assert_eq!(max_byzantine_for_n(7), 2);

        // n=10: f=3, quorum=7
        assert_eq!(quorum_for_n(10), 7);
        assert_eq!(max_byzantine_for_n(10), 3);

        // n=100: f=33, quorum=67
        assert_eq!(quorum_for_n(100), 67);
        assert_eq!(max_byzantine_for_n(100), 33);
    }

    #[test]
    fn test_quorum_intersection_property() {
        // For all valid n, quorum intersection must hold.
        for n in 1..=100 {
            let f = max_byzantine_for_n(n);
            if n >= 3 * f + 1 {
                assert!(
                    verify_quorum_intersection(n, f),
                    "Quorum intersection failed for n={}, f={}",
                    n,
                    f
                );
            }
        }
    }

    #[test]
    fn test_duplicate_vote_ignored() {
        let committee = make_validator_set(4);
        let block_hash = [0xAA; 32];
        let mut collector =
            VoteCollector::new(VoteType::Prepare, 1, 0, Some(block_hash), committee);

        let vid = ValidatorId::from_index(0);
        let sig = make_sig(0);

        // First vote succeeds.
        let result = collector.add_vote(vid.clone(), sig.clone(), 1, 0, Some(&block_hash));
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 1);

        // Duplicate vote is rejected.
        let result = collector.add_vote(vid.clone(), sig, 1, 0, Some(&block_hash));
        assert_eq!(result, Err(VoteError::DuplicateVote(vid)));
        assert_eq!(collector.vote_count(), 1);
    }

    #[test]
    fn test_vote_from_non_committee_member_rejected() {
        let committee = make_validator_set(4);
        let block_hash = [0xBB; 32];
        let mut collector =
            VoteCollector::new(VoteType::Prepare, 1, 0, Some(block_hash), committee);

        // Validator 99 is not in the committee.
        let outsider = ValidatorId::from_index(99);
        let sig = make_sig(99);

        let result = collector.add_vote(outsider.clone(), sig, 1, 0, Some(&block_hash));
        assert_eq!(result, Err(VoteError::NotCommitteeMember(outsider)));
        assert_eq!(collector.vote_count(), 0);
    }

    #[test]
    fn test_quorum_reached_at_2f_plus_1() {
        let committee = make_validator_set(4); // f=1, quorum=3
        let block_hash = [0xCC; 32];
        let mut collector = VoteCollector::new(VoteType::Commit, 5, 0, Some(block_hash), committee);

        // Add 2 votes: no quorum yet.
        for i in 0..2 {
            let vid = ValidatorId::from_index(i);
            collector
                .add_vote(vid, make_sig(i as u8), 5, 0, Some(&block_hash))
                .unwrap();
        }
        assert!(!collector.has_quorum());
        assert_eq!(collector.vote_count(), 2);

        // Add 3rd vote: quorum reached (2f+1 = 3).
        let vid = ValidatorId::from_index(2);
        collector
            .add_vote(vid, make_sig(2), 5, 0, Some(&block_hash))
            .unwrap();
        assert!(collector.has_quorum());
        assert_eq!(collector.vote_count(), 3);
    }

    #[test]
    fn test_wrong_height_or_view_rejected() {
        let committee = make_validator_set(4);
        let block_hash = [0xDD; 32];
        let mut collector =
            VoteCollector::new(VoteType::Prepare, 10, 2, Some(block_hash), committee);

        let vid = ValidatorId::from_index(0);

        // Wrong height.
        let result = collector.add_vote(vid.clone(), make_sig(0), 11, 2, Some(&block_hash));
        assert!(matches!(result, Err(VoteError::WrongHeightOrView { .. })));

        // Wrong view.
        let result = collector.add_vote(vid, make_sig(0), 10, 3, Some(&block_hash));
        assert!(matches!(result, Err(VoteError::WrongHeightOrView { .. })));
    }

    #[test]
    fn test_wrong_block_hash_rejected() {
        let committee = make_validator_set(4);
        let block_hash = [0xEE; 32];
        let wrong_hash = [0xFF; 32];
        let mut collector = VoteCollector::new(VoteType::Commit, 1, 0, Some(block_hash), committee);

        let vid = ValidatorId::from_index(0);
        let result = collector.add_vote(vid, make_sig(0), 1, 0, Some(&wrong_hash));
        assert_eq!(result, Err(VoteError::WrongBlockHash));
    }
}
