//! Phase 5 — Multi-Party Verification (MPCV).
//!
//! Simulates multi-validator quorum verification where each validator
//! independently analyzes content with its own Dilithium-3 keypair.
//! Uses real `prism_core::mpcv` and `prism_core::quorum` logic.

use crate::anomaly;
use crate::attestation::Attestation;
use crate::ingest::NormalizedContent;
use prism_core::eacd;
use prism_core::mpcv;
use prism_core::ports::{Hasher, Signer};
use prism_core::quorum::{max_byzantine, quorum_threshold};
use prism_crypto::PrismCrypto;
use prism_types::attestation::ContentAttestation;
use prism_types::crypto::Hash256;
use prism_types::verifier::{AttestationType, VerifierId, VerifyVote};

/// Verification certificate from quorum verification.
#[derive(Clone, Debug)]
pub struct VerificationCertificate {
    /// The content attestation from MPCV
    pub attestation: ContentAttestation,
    /// Whether quorum was reached
    pub quorum_met: bool,
    /// Number of validators that participated
    pub validator_count: usize,
    /// Quorum threshold (2f+1)
    pub quorum_threshold: usize,
    /// Merkle root of the committee
    pub committee_root: Hash256,
}

/// Errors during verification.
#[derive(Clone, Debug)]
pub enum VerificationError {
    QuorumFailed(String),
    AnalysisFailed(String),
}

impl std::fmt::Display for VerificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VerificationError::QuorumFailed(e) => write!(f, "Quorum failed: {}", e),
            VerificationError::AnalysisFailed(e) => write!(f, "Analysis failed: {}", e),
        }
    }
}

/// Verify content with a multi-validator quorum.
///
/// Creates `n_validators` independent validators, each with their own Dilithium-3
/// keypair. Each validator independently:
/// 1. Computes entropy features
/// 2. Applies Bayesian classification
/// 3. Produces a signed vote
///
/// Votes are aggregated using MPCV 2f+1 quorum rules.
pub fn verify_with_quorum(
    content: &NormalizedContent,
    _attestation: &Attestation,
    n_validators: usize,
) -> Result<VerificationCertificate, VerificationError> {
    if n_validators < 4 {
        return Err(VerificationError::QuorumFailed(
            "Need at least 4 validators for BFT (n >= 3f+1, f >= 1)".to_string(),
        ));
    }

    let f = max_byzantine(n_validators);
    let threshold = quorum_threshold(n_validators, f);

    // Create validators, each with their own crypto identity
    let validators: Vec<(PrismCrypto, VerifierId)> = (0..n_validators)
        .map(|_| {
            let crypto = PrismCrypto::new();
            let id = VerifierId::new(crypto.entity_id().as_bytes().to_vec());
            (crypto, id)
        })
        .collect();

    let committee: Vec<VerifierId> = validators.iter().map(|(_, id)| id.clone()).collect();

    // Compute content hash using the first validator's hasher
    let content_hash = validators[0].0.hash(&content.content_bytes);

    // Committee root (hash of all validator IDs)
    let committee_bytes: Vec<u8> = committee
        .iter()
        .flat_map(|id| id.as_bytes().iter().copied())
        .collect();
    let committee_root = validators[0].0.hash(&committee_bytes);

    // Each validator independently analyzes content and votes
    let reference = anomaly::default_reference_distributions();
    let mut votes: Vec<VerifyVote> = Vec::with_capacity(n_validators);

    for (crypto, verifier_id) in &validators {
        // Independent entropy analysis
        let features =
            eacd::compute_entropy_features(&content.content_bytes, content.modality);
        let aes = eacd::compute_aes(&features, content.modality, &reference, content.size);

        // Determine attestation type
        let attestation_type = mpcv::determine_attestation_type(
            aes.score,
            0.7, // natural threshold
            0.3, // AI threshold
            None, // no CPC for content-only verification
            false,
        );

        // Sign the vote
        let vote_data = build_vote_payload(content_hash, &attestation_type);
        let signature = crypto
            .sign(&vote_data)
            .map_err(|e| VerificationError::AnalysisFailed(e))?;

        votes.push(VerifyVote {
            content_hash,
            attestation_type,
            confidence: aes.confidence,
            aes_score: aes.score,
            cpc_valid: None,
            verifier_id: verifier_id.clone(),
            round: 1,
            signature,
        });
    }

    // Aggregate votes using MPCV
    let master_crypto = PrismCrypto::new();
    let attestation = mpcv::aggregate_votes(
        &votes,
        threshold,
        &committee,
        &master_crypto as &dyn Signer,
        &master_crypto as &dyn Hasher,
        committee_root,
        content.timestamp,
    )
    .map_err(|e| VerificationError::QuorumFailed(format!("{:?}", e)))?;

    Ok(VerificationCertificate {
        attestation,
        quorum_met: true,
        validator_count: n_validators,
        quorum_threshold: threshold,
        committee_root,
    })
}

/// Build a signable payload for a vote.
fn build_vote_payload(content_hash: Hash256, attestation_type: &AttestationType) -> Vec<u8> {
    let mut payload = Vec::with_capacity(33);
    payload.extend_from_slice(&content_hash);
    payload.push(match attestation_type {
        AttestationType::Authentic => 0x01,
        AttestationType::Synthetic => 0x02,
        AttestationType::Manipulated => 0x03,
        AttestationType::Uncertain => 0x04,
        AttestationType::NoCertificate => 0x05,
    });
    payload
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attestation;
    use crate::ingest;

    #[test]
    fn test_quorum_verification_succeeds() {
        let content = ingest::ingest_text(
            "Content to verify with multi-party quorum. \
             This text will be analyzed by multiple validators.",
        )
        .unwrap();
        let att = attestation::create_attestation(&content).unwrap();
        let cert = verify_with_quorum(&content, &att, 4).unwrap();

        assert!(cert.quorum_met);
        assert_eq!(cert.validator_count, 4);
        assert_eq!(cert.quorum_threshold, 3); // 2f+1 = 3 for n=4, f=1
        assert!(!cert.attestation.master_signature.is_empty());
    }

    #[test]
    fn test_quorum_requires_minimum_validators() {
        let content = ingest::ingest_text("test").unwrap();
        let att = attestation::create_attestation(&content).unwrap();
        let result = verify_with_quorum(&content, &att, 2);
        assert!(result.is_err());
    }

    #[test]
    fn test_quorum_produces_signed_attestation() {
        let content = ingest::ingest_text("signed attestation test content").unwrap();
        let att = attestation::create_attestation(&content).unwrap();
        let cert = verify_with_quorum(&content, &att, 7).unwrap();

        assert_eq!(cert.quorum_threshold, 5); // 2f+1 = 5 for n=7, f=2
        assert_eq!(cert.attestation.verifier_signatures.len(), 7);
    }
}
