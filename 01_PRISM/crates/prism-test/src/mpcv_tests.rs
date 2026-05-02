//! MPCV integration tests: multi-party verification with real signatures.

use prism_core::mpcv;
use prism_crypto::PrismCrypto;
use prism_types::crypto::DilithiumSignature;
use prism_types::verifier::{AttestationType, VerifierId, VerifyVote};

fn make_verifier(id: u8) -> (PrismCrypto, VerifierId) {
    let crypto = PrismCrypto::new();
    let vid = VerifierId::new(vec![id; 32]);
    (crypto, vid)
}

fn make_vote(
    verifier_id: &VerifierId,
    crypto: &PrismCrypto,
    content_hash: [u8; 32],
    attestation_type: AttestationType,
    round: u64,
) -> VerifyVote {
    let vote = VerifyVote {
        content_hash,
        attestation_type,
        confidence: 0.9,
        aes_score: 0.85,
        cpc_valid: Some(true),
        verifier_id: verifier_id.clone(),
        round,
        signature: DilithiumSignature::empty(), // Will be signed below
    };

    // Sign the vote with real Dilithium-3
    let canonical = vote.canonical_bytes();
    let sig = prism_core::ports::Signer::sign(crypto, &canonical).unwrap();

    VerifyVote {
        signature: sig,
        ..vote
    }
}

#[test]
fn test_aggregate_votes_quorum_reached() {
    let (c1, v1) = make_verifier(1);
    let (c2, v2) = make_verifier(2);
    let (c3, v3) = make_verifier(3);
    let master_crypto = PrismCrypto::new();

    let content_hash = [0x42; 32];
    let committee = vec![v1.clone(), v2.clone(), v3.clone()];

    let votes = vec![
        make_vote(&v1, &c1, content_hash, AttestationType::Authentic, 1),
        make_vote(&v2, &c2, content_hash, AttestationType::Authentic, 1),
        make_vote(&v3, &c3, content_hash, AttestationType::Authentic, 1),
    ];

    let attestation = mpcv::aggregate_votes(
        &votes,
        3, // quorum = 2f+1 = 3 for n=3
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32], // committee root
        1000,
    )
    .unwrap();

    assert_eq!(attestation.attestation_type, AttestationType::Authentic);
    assert_eq!(attestation.content_hash, content_hash);
    assert!(!attestation.master_signature.is_empty());
}

#[test]
fn test_aggregate_votes_insufficient_quorum() {
    let (c1, v1) = make_verifier(1);
    let master_crypto = PrismCrypto::new();

    let content_hash = [0x42; 32];
    let committee = vec![v1.clone(), VerifierId::new(vec![2; 32]), VerifierId::new(vec![3; 32])];

    let votes = vec![
        make_vote(&v1, &c1, content_hash, AttestationType::Authentic, 1),
    ];

    let result = mpcv::aggregate_votes(
        &votes,
        3,
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32],
        1000,
    );

    assert!(result.is_err());
}

#[test]
fn test_aggregate_votes_mixed_types_majority_wins() {
    let (c1, v1) = make_verifier(1);
    let (c2, v2) = make_verifier(2);
    let (c3, v3) = make_verifier(3);
    let master_crypto = PrismCrypto::new();

    let content_hash = [0x42; 32];
    let committee = vec![v1.clone(), v2.clone(), v3.clone()];

    let votes = vec![
        make_vote(&v1, &c1, content_hash, AttestationType::Synthetic, 1),
        make_vote(&v2, &c2, content_hash, AttestationType::Synthetic, 1),
        make_vote(&v3, &c3, content_hash, AttestationType::Authentic, 1),
    ];

    let attestation = mpcv::aggregate_votes(
        &votes,
        3,
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32],
        1000,
    )
    .unwrap();

    assert_eq!(attestation.attestation_type, AttestationType::Synthetic);
}

#[test]
fn test_aggregate_votes_duplicate_voter_rejected() {
    let (c1, v1) = make_verifier(1);
    let master_crypto = PrismCrypto::new();

    let content_hash = [0x42; 32];
    let committee = vec![v1.clone(), VerifierId::new(vec![2; 32])];

    let votes = vec![
        make_vote(&v1, &c1, content_hash, AttestationType::Authentic, 1),
        make_vote(&v1, &c1, content_hash, AttestationType::Authentic, 1), // duplicate
    ];

    let result = mpcv::aggregate_votes(
        &votes,
        2,
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32],
        1000,
    );

    assert!(result.is_err());
}

#[test]
fn test_aggregate_votes_non_committee_member_rejected() {
    let (c1, v1) = make_verifier(1);
    let (c2, v2) = make_verifier(2);
    let master_crypto = PrismCrypto::new();

    let content_hash = [0x42; 32];
    let committee = vec![v1.clone()]; // Only v1 is in committee

    let votes = vec![
        make_vote(&v1, &c1, content_hash, AttestationType::Authentic, 1),
        make_vote(&v2, &c2, content_hash, AttestationType::Authentic, 1), // not in committee
    ];

    let result = mpcv::aggregate_votes(
        &votes,
        2,
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32],
        1000,
    );

    assert!(result.is_err());
}
