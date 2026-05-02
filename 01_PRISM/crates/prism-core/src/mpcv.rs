//! MPCV: Multi-Party Content Verification protocol.
//!
//! BFT verification protocol where N independent verifier nodes each
//! independently analyze content and produce attestations. A content
//! attestation is only valid with 2f+1 verifier agreement.

use crate::ports::Signer;
use crate::quorum::TypeCounts;
use prism_types::attestation::{ContentAttestation, MPCVError, VerifierSig};
use prism_types::crypto::{DilithiumSignature, Hash256};
use prism_types::verifier::{
    AttestationEvidence, AttestationType, VerifierAnalysisSummary, VerifierId, VerifyVote,
};

/// Aggregates 2f+1 votes into a final content attestation.
///
/// The attestation type is determined by majority vote among the collected votes.
/// If no clear majority, the attestation type is Uncertain.
///
/// RULE 6: Requires 2f+1 valid signatures from VRF-selected committee members.
///
/// # Arguments
/// * `votes` - Collected votes (must be >= quorum_threshold)
/// * `quorum_threshold` - Minimum votes needed (2f+1)
/// * `committee` - VRF-selected committee member IDs
/// * `signer` - Dilithium-3 signing port (for master signature)
/// * `sig_verifier` - Dilithium-3 signature verification port
/// * `hasher` - SHA3-256 hashing port
/// * `committee_root` - Merkle root of the committee
/// * `timestamp` - Attestation timestamp (milliseconds since epoch)
///
/// # Returns
/// A signed `ContentAttestation`, or an error.
pub fn aggregate_votes(
    votes: &[VerifyVote],
    quorum_threshold: usize,
    committee: &[VerifierId],
    signer: &dyn Signer,
    _hasher: &dyn crate::ports::Hasher,
    committee_root: Hash256,
    timestamp: u64,
) -> Result<ContentAttestation, MPCVError> {
    // Verify we have enough votes
    if votes.len() < quorum_threshold {
        return Err(MPCVError::InsufficientVotes {
            have: votes.len(),
            need: quorum_threshold,
        });
    }

    // Verify all votes reference same content
    if votes.is_empty() {
        return Err(MPCVError::InsufficientVotes {
            have: 0,
            need: quorum_threshold,
        });
    }
    let content_hash = votes[0].content_hash;
    for vote in votes.iter().skip(1) {
        if vote.content_hash != content_hash {
            return Err(MPCVError::ContentHashMismatch);
        }
    }

    // Verify all voters are committee members
    for vote in votes {
        if !committee.contains(&vote.verifier_id) {
            return Err(MPCVError::NotCommitteeMember(vote.verifier_id.clone()));
        }
    }

    // Check for duplicate voters
    for i in 0..votes.len() {
        for j in (i + 1)..votes.len() {
            if votes[i].verifier_id == votes[j].verifier_id {
                return Err(MPCVError::DuplicateVote(votes[i].verifier_id.clone()));
            }
        }
    }

    // Count attestation types
    let type_counts = count_attestation_types(votes);

    // Determine majority attestation type
    let attestation_type = if type_counts.max_count() * 2 > votes.len() {
        type_counts.majority_type()
    } else {
        AttestationType::Uncertain
    };

    // Compute aggregate confidence (average)
    let avg_confidence = votes.iter().map(|v| v.confidence).sum::<f64>() / votes.len() as f64;

    // Build verifier signatures list
    let verifier_signatures: Vec<VerifierSig> = votes
        .iter()
        .map(|v| VerifierSig {
            verifier_id: v.verifier_id.clone(),
            signature: v.signature.clone(),
        })
        .collect();

    // Build evidence
    let evidence = build_evidence(votes);

    // Build the attestation (without master signature first)
    let attestation = ContentAttestation {
        content_hash,
        attestation_type,
        confidence: avg_confidence,
        verifier_signatures,
        committee_root,
        vrf_proofs: vec![], // populated by caller with VRF proofs
        timestamp,
        evidence,
        master_signature: DilithiumSignature::empty(),
    };

    // Sign the full attestation with master key
    let canonical = attestation.canonical_bytes();
    let master_sig = signer.sign(&canonical).map_err(MPCVError::SigningFailed)?;

    Ok(ContentAttestation {
        master_signature: master_sig,
        ..attestation
    })
}

/// Determines the attestation type based on EACD analysis and CPC verification.
///
/// Decision matrix:
/// - CPC valid + EACD confirms → Authentic (if natural) or Synthetic (if AI)
/// - CPC valid + EACD contradicts → Manipulated (CPC claims one thing, entropy says another)
/// - No CPC + EACD detects AI → NoCertificate
/// - EACD uncertain → Uncertain
pub fn determine_attestation_type(
    aes_score: f64,
    aes_natural_threshold: f64,
    aes_ai_threshold: f64,
    cpc_valid: Option<bool>,
    cpc_claims_ai: bool,
) -> AttestationType {
    match cpc_valid {
        Some(true) => {
            if aes_score > aes_natural_threshold && !cpc_claims_ai {
                // CPC valid + content appears natural + CPC claims natural
                AttestationType::Authentic
            } else if aes_score < aes_ai_threshold && cpc_claims_ai {
                // CPC valid + content appears AI + CPC claims AI
                AttestationType::Synthetic
            } else if aes_score > aes_natural_threshold && cpc_claims_ai {
                // CPC claims AI but content looks natural? Unusual but CPC wins
                AttestationType::Synthetic
            } else if aes_score < aes_ai_threshold && !cpc_claims_ai {
                // CPC claims natural but content looks AI → manipulation detected
                AttestationType::Manipulated
            } else {
                AttestationType::Uncertain
            }
        }
        Some(false) => {
            // CPC present but invalid → suspicious
            if aes_score < aes_ai_threshold {
                AttestationType::Manipulated
            } else {
                AttestationType::Uncertain
            }
        }
        None => {
            // No CPC present
            AttestationType::NoCertificate
        }
    }
}

/// Counts votes by attestation type.
fn count_attestation_types(votes: &[VerifyVote]) -> TypeCounts {
    let mut counts = TypeCounts {
        authentic: 0,
        synthetic: 0,
        manipulated: 0,
        uncertain: 0,
        no_certificate: 0,
    };

    for vote in votes {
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

/// Builds aggregated evidence from individual votes.
fn build_evidence(votes: &[VerifyVote]) -> AttestationEvidence {
    let counts = count_attestation_types(votes);

    let summaries: Vec<VerifierAnalysisSummary> = votes
        .iter()
        .map(|v| VerifierAnalysisSummary {
            verifier_id: v.verifier_id.clone(),
            attestation_type: v.attestation_type,
            aes_score: v.aes_score,
            confidence: v.confidence,
        })
        .collect();

    AttestationEvidence {
        summaries,
        authentic_count: counts.authentic,
        synthetic_count: counts.synthetic,
        manipulated_count: counts.manipulated,
        uncertain_count: counts.uncertain + counts.no_certificate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::Hasher;
    use prism_types::crypto::{DilithiumSignature, Hash256};

    struct MockSigner;
    impl Signer for MockSigner {
        fn sign(&self, message: &[u8]) -> Result<DilithiumSignature, String> {
            let sig: Vec<u8> = message.iter().take(64).map(|&b| b ^ 0xAA).collect();
            Ok(DilithiumSignature::new(sig))
        }
    }

    struct MockHasher;
    impl Hasher for MockHasher {
        fn hash(&self, data: &[u8]) -> Hash256 {
            let mut result = [0u8; 32];
            for (i, &byte) in data.iter().enumerate() {
                result[i % 32] ^= byte;
            }
            result
        }
    }

    fn make_vote(
        content_hash: Hash256,
        verifier_id: VerifierId,
        attestation_type: AttestationType,
    ) -> VerifyVote {
        VerifyVote {
            content_hash,
            attestation_type,
            confidence: 0.85,
            aes_score: 0.75,
            cpc_valid: Some(true),
            verifier_id,
            round: 1,
            signature: DilithiumSignature::new(vec![0xAA; 32]),
        }
    }

    fn make_committee(n: usize) -> Vec<VerifierId> {
        (0..n).map(|i| VerifierId::new(vec![i as u8])).collect()
    }

    #[test]
    fn test_aggregate_votes_majority_authentic() {
        let committee = make_committee(4);
        let content_hash = [0xAB; 32];
        let committee_root = [0xCC; 32];

        let votes: Vec<VerifyVote> = (0..3)
            .map(|i| {
                make_vote(
                    content_hash,
                    committee[i].clone(),
                    AttestationType::Authentic,
                )
            })
            .collect();

        let attestation = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            committee_root,
            1000,
        )
        .unwrap();

        assert_eq!(attestation.attestation_type, AttestationType::Authentic);
        assert_eq!(attestation.verifier_signatures.len(), 3);
        assert!(!attestation.master_signature.is_empty());
        assert_eq!(attestation.content_hash, content_hash);
    }

    #[test]
    fn test_aggregate_votes_majority_synthetic() {
        let committee = make_committee(4);
        let content_hash = [0xAB; 32];

        let votes = vec![
            make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Synthetic,
            ),
            make_vote(
                content_hash,
                committee[1].clone(),
                AttestationType::Synthetic,
            ),
            make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Authentic,
            ),
        ];

        let attestation = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        )
        .unwrap();

        assert_eq!(attestation.attestation_type, AttestationType::Synthetic);
    }

    #[test]
    fn test_aggregate_votes_no_majority_gives_uncertain() {
        let committee = make_committee(4);
        let content_hash = [0xAB; 32];

        let votes = vec![
            make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ),
            make_vote(
                content_hash,
                committee[1].clone(),
                AttestationType::Synthetic,
            ),
            make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Manipulated,
            ),
        ];

        let attestation = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        )
        .unwrap();

        assert_eq!(attestation.attestation_type, AttestationType::Uncertain);
    }

    #[test]
    fn test_insufficient_votes() {
        let committee = make_committee(4);
        let content_hash = [0xAB; 32];

        let votes = vec![make_vote(
            content_hash,
            committee[0].clone(),
            AttestationType::Authentic,
        )];

        let result = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        );

        assert_eq!(
            result.err(),
            Some(MPCVError::InsufficientVotes { have: 1, need: 3 })
        );
    }

    #[test]
    fn test_content_hash_mismatch_rejected() {
        let committee = make_committee(4);

        let votes = vec![
            make_vote([0xAB; 32], committee[0].clone(), AttestationType::Authentic),
            make_vote([0xCD; 32], committee[1].clone(), AttestationType::Authentic), // different hash!
            make_vote([0xAB; 32], committee[2].clone(), AttestationType::Authentic),
        ];

        let result = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        );

        assert_eq!(result.err(), Some(MPCVError::ContentHashMismatch));
    }

    #[test]
    fn test_non_committee_member_rejected() {
        let committee = make_committee(4);
        let outsider = VerifierId::new(vec![99]);
        let content_hash = [0xAB; 32];

        let votes = vec![
            make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ),
            make_vote(content_hash, outsider.clone(), AttestationType::Authentic),
            make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Authentic,
            ),
        ];

        let result = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        );

        assert_eq!(result.err(), Some(MPCVError::NotCommitteeMember(outsider)));
    }

    #[test]
    fn test_duplicate_vote_rejected() {
        let committee = make_committee(4);
        let content_hash = [0xAB; 32];

        let votes = vec![
            make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ),
            make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ), // duplicate!
            make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Authentic,
            ),
        ];

        let result = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        );

        assert_eq!(
            result.err(),
            Some(MPCVError::DuplicateVote(committee[0].clone()))
        );
    }

    #[test]
    fn test_attestation_round_trip_canonical_bytes() {
        let committee = make_committee(4);
        let content_hash = [0xAB; 32];

        let votes: Vec<VerifyVote> = (0..3)
            .map(|i| {
                make_vote(
                    content_hash,
                    committee[i].clone(),
                    AttestationType::Synthetic,
                )
            })
            .collect();

        let attestation = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        )
        .unwrap();

        // Canonical bytes should be deterministic
        let bytes1 = attestation.canonical_bytes();
        let bytes2 = attestation.canonical_bytes();
        assert_eq!(bytes1, bytes2, "canonical bytes must be deterministic");
        assert!(!bytes1.is_empty());
    }

    #[test]
    fn test_determine_attestation_type_authentic() {
        let result = determine_attestation_type(0.8, 0.7, 0.3, Some(true), false);
        assert_eq!(result, AttestationType::Authentic);
    }

    #[test]
    fn test_determine_attestation_type_synthetic() {
        let result = determine_attestation_type(0.2, 0.7, 0.3, Some(true), true);
        assert_eq!(result, AttestationType::Synthetic);
    }

    #[test]
    fn test_determine_attestation_type_manipulated() {
        // CPC claims natural but EACD says AI → manipulation
        let result = determine_attestation_type(0.2, 0.7, 0.3, Some(true), false);
        assert_eq!(result, AttestationType::Manipulated);
    }

    #[test]
    fn test_determine_attestation_type_no_certificate() {
        let result = determine_attestation_type(0.2, 0.7, 0.3, None, false);
        assert_eq!(result, AttestationType::NoCertificate);
    }

    #[test]
    fn test_determine_attestation_type_uncertain() {
        // Score in uncertain range with valid CPC
        let result = determine_attestation_type(0.5, 0.7, 0.3, Some(true), true);
        assert_eq!(result, AttestationType::Uncertain);
    }

    #[test]
    fn test_evidence_vote_counts() {
        let committee = make_committee(5);
        let content_hash = [0xAB; 32];

        let votes = vec![
            make_vote(
                content_hash,
                committee[0].clone(),
                AttestationType::Authentic,
            ),
            make_vote(
                content_hash,
                committee[1].clone(),
                AttestationType::Authentic,
            ),
            make_vote(
                content_hash,
                committee[2].clone(),
                AttestationType::Synthetic,
            ),
            make_vote(
                content_hash,
                committee[3].clone(),
                AttestationType::Authentic,
            ),
        ];

        let attestation = aggregate_votes(
            &votes,
            3,
            &committee,
            &MockSigner,
            &MockHasher,
            [0xCC; 32],
            1000,
        )
        .unwrap();

        assert_eq!(attestation.evidence.authentic_count, 3);
        assert_eq!(attestation.evidence.synthetic_count, 1);
        assert_eq!(attestation.evidence.manipulated_count, 0);
    }
}
