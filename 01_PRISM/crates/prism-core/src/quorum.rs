//! Quorum logic for PRISM MPCV mechanism.
//!
//! Implements 2f+1 vote collection with deduplication and committee membership
//! validation. Same BFT quorum math as AI-QBFT, applied to content verification.

use prism_types::crypto::Hash256;
use prism_types::verifier::{AttestationType, VerifierId, VerifyVote};

/// Computes the BFT quorum threshold: 2f + 1.
///
/// For a network of `n` verifiers tolerating `f` Byzantine faults,
/// the quorum is 2f + 1. This guarantees that any two quorums
/// overlap in at least one honest verifier.
///
/// # Arguments
/// * `n` - Total number of verifiers
/// * `f` - Maximum number of Byzantine (faulty) verifiers
///
/// # Panics
/// Panics if n <= 2f (BFT safety requires n > 2f, typically n >= 3f+1).
pub fn quorum_threshold(n: usize, f: usize) -> usize {
    assert!(n > 2 * f, "BFT safety requires n > 2f (n={}, f={})", n, f);
    2 * f + 1
}

/// Computes the maximum number of Byzantine faults for a given network size.
///
/// f = floor((n - 1) / 3)
pub fn max_byzantine(n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    (n - 1) / 3
}

/// Collects and validates MPCV verification votes.
///
/// Enforces: committee membership, no duplicate votes, matching content hashes.
pub struct VoteCollector {
    /// Content hash being verified
    content_hash: Hash256,
    /// Committee member IDs for this round
    committee: Vec<VerifierId>,
    /// Collected valid votes (deduplicated by verifier ID)
    votes: Vec<VerifyVote>,
    /// Quorum threshold (2f+1)
    threshold: usize,
}

/// Errors during vote collection.
#[derive(Clone, Debug, PartialEq)]
pub enum VoteError {
    /// The voter is not a member of the committee
    NotCommitteeMember(VerifierId),
    /// This verifier already voted
    DuplicateVote(VerifierId),
    /// The vote's content hash doesn't match the round's content hash
    ContentHashMismatch { expected: Hash256, got: Hash256 },
}

/// Result of counting attestation type votes.
#[derive(Clone, Debug)]
pub struct TypeCounts {
    pub authentic: usize,
    pub synthetic: usize,
    pub manipulated: usize,
    pub uncertain: usize,
    pub no_certificate: usize,
}

impl TypeCounts {
    /// Returns the maximum count among all attestation types.
    pub fn max_count(&self) -> usize {
        self.authentic
            .max(self.synthetic)
            .max(self.manipulated)
            .max(self.uncertain)
            .max(self.no_certificate)
    }

    /// Returns the attestation type with the highest count.
    ///
    /// Ties are broken in order: Uncertain > Manipulated > Synthetic > NoCertificate > Authentic.
    /// (Conservative: prefer uncertain/negative verdicts on ties.)
    pub fn majority_type(&self) -> AttestationType {
        let max = self.max_count();
        if self.uncertain == max {
            AttestationType::Uncertain
        } else if self.manipulated == max {
            AttestationType::Manipulated
        } else if self.synthetic == max {
            AttestationType::Synthetic
        } else if self.no_certificate == max {
            AttestationType::NoCertificate
        } else {
            AttestationType::Authentic
        }
    }
}

impl VoteCollector {
    /// Creates a new vote collector for a verification round.
    ///
    /// # Arguments
    /// * `content_hash` - Hash of the content being verified
    /// * `committee` - VRF-selected committee members for this round
    /// * `threshold` - Quorum threshold (2f+1)
    pub fn new(content_hash: Hash256, committee: Vec<VerifierId>, threshold: usize) -> Self {
        Self {
            content_hash,
            committee,
            votes: Vec::new(),
            threshold,
        }
    }

    /// Adds a vote to the collector.
    ///
    /// Returns Ok(true) if quorum is reached, Ok(false) if more votes needed.
    ///
    /// # Errors
    /// - `NotCommitteeMember` if the voter is not in the committee
    /// - `DuplicateVote` if this verifier already voted
    /// - `ContentHashMismatch` if the vote references a different content hash
    pub fn add_vote(&mut self, vote: VerifyVote) -> Result<bool, VoteError> {
        // Check committee membership
        if !self.committee.contains(&vote.verifier_id) {
            return Err(VoteError::NotCommitteeMember(vote.verifier_id));
        }

        // Check for duplicate
        if self.votes.iter().any(|v| v.verifier_id == vote.verifier_id) {
            return Err(VoteError::DuplicateVote(vote.verifier_id));
        }

        // Check content hash matches
        if vote.content_hash != self.content_hash {
            return Err(VoteError::ContentHashMismatch {
                expected: self.content_hash,
                got: vote.content_hash,
            });
        }

        self.votes.push(vote);
        Ok(self.votes.len() >= self.threshold)
    }

    /// Returns true if quorum has been reached.
    pub fn has_quorum(&self) -> bool {
        self.votes.len() >= self.threshold
    }

    /// Returns the number of collected votes.
    pub fn vote_count(&self) -> usize {
        self.votes.len()
    }

    /// Returns the collected votes.
    pub fn votes(&self) -> &[VerifyVote] {
        &self.votes
    }

    /// Counts votes by attestation type.
    pub fn count_types(&self) -> TypeCounts {
        let mut counts = TypeCounts {
            authentic: 0,
            synthetic: 0,
            manipulated: 0,
            uncertain: 0,
            no_certificate: 0,
        };

        for vote in &self.votes {
            match vote.attestation_type {
                AttestationType::Authentic => counts.authentic += 1,
                AttestationType::Synthetic => counts.synthetic += 1,
                AttestationType::Manipulated => counts.manipulated += 1,
                AttestationType::Uncertain => counts.uncertain += 1,
                AttestationType::NoCertificate => counts.no_certificate += 1,
            }
        }

        counts
    }

    /// Determines the majority attestation type.
    ///
    /// Returns the type with strict majority (> n/2), or Uncertain if no majority.
    pub fn majority_attestation(&self) -> AttestationType {
        let counts = self.count_types();
        let total = self.votes.len();

        if total == 0 {
            return AttestationType::Uncertain;
        }

        // Check for strict majority (> n/2)
        if counts.max_count() * 2 > total {
            counts.majority_type()
        } else {
            AttestationType::Uncertain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_types::crypto::DilithiumSignature;

    fn make_verifier_ids(n: usize) -> Vec<VerifierId> {
        (0..n).map(|i| VerifierId::new(vec![i as u8])).collect()
    }

    fn make_vote(
        content_hash: Hash256,
        verifier_id: VerifierId,
        attestation_type: AttestationType,
    ) -> VerifyVote {
        VerifyVote {
            content_hash,
            attestation_type,
            confidence: 0.8,
            aes_score: 0.5,
            cpc_valid: Some(true),
            verifier_id,
            round: 1,
            signature: DilithiumSignature::new(vec![0xAA; 32]),
        }
    }

    #[test]
    fn test_2f_plus_1_quorum_for_various_n() {
        // n=4, f=1: quorum=3
        assert_eq!(quorum_threshold(4, 1), 3);
        // n=7, f=2: quorum=5
        assert_eq!(quorum_threshold(7, 2), 5);
        // n=10, f=3: quorum=7
        assert_eq!(quorum_threshold(10, 3), 7);
        // n=100, f=33: quorum=67
        assert_eq!(quorum_threshold(100, 33), 67);
    }

    #[test]
    fn test_max_byzantine() {
        assert_eq!(max_byzantine(4), 1); // f=1 for n=4
        assert_eq!(max_byzantine(7), 2); // f=2 for n=7
        assert_eq!(max_byzantine(10), 3); // f=3 for n=10
        assert_eq!(max_byzantine(100), 33); // f=33 for n=100
        assert_eq!(max_byzantine(1), 0); // f=0 for n=1
        assert_eq!(max_byzantine(0), 0); // f=0 for n=0
    }

    #[test]
    #[should_panic(expected = "BFT safety requires n > 2f")]
    fn test_quorum_threshold_panics_on_invalid() {
        quorum_threshold(2, 1); // n=2, f=1 -> 2 <= 2*1, invalid
    }

    #[test]
    fn test_vote_collector_reaches_quorum() {
        let committee = make_verifier_ids(4);
        let content_hash = [0xAB; 32];
        let threshold = quorum_threshold(4, 1);
        let mut collector = VoteCollector::new(content_hash, committee.clone(), threshold);

        // First two votes: no quorum
        assert!(!collector
            .add_vote(make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Synthetic
            ))
            .unwrap());
        assert!(!collector
            .add_vote(make_vote(
                content_hash,
                committee[1].clone(),
                AttestationType::Synthetic
            ))
            .unwrap());

        // Third vote: quorum reached (2f+1 = 3)
        assert!(collector
            .add_vote(make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Synthetic
            ))
            .unwrap());

        assert!(collector.has_quorum());
        assert_eq!(collector.vote_count(), 3);
    }

    #[test]
    fn test_duplicate_vote_ignored() {
        let committee = make_verifier_ids(4);
        let content_hash = [0xAB; 32];
        let mut collector = VoteCollector::new(content_hash, committee.clone(), 3);

        collector
            .add_vote(make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ))
            .unwrap();

        let result = collector.add_vote(make_vote(
            content_hash,
            committee[0].clone(),
            AttestationType::Authentic,
        ));
        assert_eq!(result, Err(VoteError::DuplicateVote(committee[0].clone())));
        assert_eq!(collector.vote_count(), 1);
    }

    #[test]
    fn test_vote_from_non_committee_rejected() {
        let committee = make_verifier_ids(4);
        let outsider = VerifierId::new(vec![99]);
        let content_hash = [0xAB; 32];
        let mut collector = VoteCollector::new(content_hash, committee, 3);

        let result = collector.add_vote(make_vote(
            content_hash,
            outsider.clone(),
            AttestationType::Authentic,
        ));
        assert_eq!(result, Err(VoteError::NotCommitteeMember(outsider)));
    }

    #[test]
    fn test_content_hash_mismatch_rejected() {
        let committee = make_verifier_ids(4);
        let content_hash = [0xAB; 32];
        let wrong_hash = [0xCD; 32];
        let mut collector = VoteCollector::new(content_hash, committee.clone(), 3);

        let result = collector.add_vote(make_vote(
            wrong_hash,
            committee[0].clone(),
            AttestationType::Authentic,
        ));
        assert_eq!(
            result,
            Err(VoteError::ContentHashMismatch {
                expected: content_hash,
                got: wrong_hash,
            })
        );
    }

    #[test]
    fn test_majority_attestation_clear_majority() {
        let committee = make_verifier_ids(4);
        let content_hash = [0xAB; 32];
        let mut collector = VoteCollector::new(content_hash, committee.clone(), 3);

        // 3 Synthetic votes out of 3 = clear majority
        collector
            .add_vote(make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Synthetic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[1].clone(),
                AttestationType::Synthetic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Synthetic,
            ))
            .unwrap();

        assert_eq!(collector.majority_attestation(), AttestationType::Synthetic);
    }

    #[test]
    fn test_majority_attestation_no_majority_gives_uncertain() {
        let committee = make_verifier_ids(4);
        let content_hash = [0xAB; 32];
        let mut collector = VoteCollector::new(content_hash, committee.clone(), 3);

        // 1 each of 3 types = no majority
        collector
            .add_vote(make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[1].clone(),
                AttestationType::Synthetic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Manipulated,
            ))
            .unwrap();

        // No type has > n/2 votes
        assert_eq!(collector.majority_attestation(), AttestationType::Uncertain);
    }

    #[test]
    fn test_majority_attestation_with_authentic_majority() {
        let committee = make_verifier_ids(5);
        let content_hash = [0xAB; 32];
        let f = max_byzantine(5);
        let threshold = quorum_threshold(5, f);
        let mut collector = VoteCollector::new(content_hash, committee.clone(), threshold);

        // 3 Authentic, 2 Synthetic -> Authentic majority
        collector
            .add_vote(make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[1].clone(),
                AttestationType::Authentic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Authentic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[3].clone(),
                AttestationType::Synthetic,
            ))
            .unwrap();
        collector
            .add_vote(make_vote(
                content_hash,
                committee[4].clone(),
                AttestationType::Synthetic,
            ))
            .unwrap();

        assert_eq!(collector.majority_attestation(), AttestationType::Authentic);
    }

    #[test]
    fn test_quorum_intersection_property() {
        // BFT quorum intersection: any two quorums of size 2f+1 from n=3f+1
        // share at least one honest node (f+1 overlap, at least 1 honest).
        for n in [4, 7, 10, 13, 100] {
            let f = max_byzantine(n);
            let q = quorum_threshold(n, f);
            // Two quorums of size q from n: overlap = 2q - n
            let overlap = 2 * q - n;
            assert!(
                overlap > f,
                "quorum overlap ({}) must exceed f ({}) for n={}",
                overlap,
                f,
                n
            );
        }
    }
}
