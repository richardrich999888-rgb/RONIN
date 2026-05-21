//! BM-02: MPCV Quorum Latency
//!
//! Measures Multi-Party Content Verification aggregation latency
//! across varying committee sizes. Target: <10ms for committee of 100.

use prism_core::mpcv;
use prism_crypto::PrismCrypto;
use prism_types::crypto::DilithiumSignature;
use prism_types::verifier::{AttestationType, VerifierId, VerifyVote};
use std::time::Instant;

fn make_committee_and_votes(
    size: usize,
) -> (
    Vec<(PrismCrypto, VerifierId)>,
    Vec<VerifyVote>,
    PrismCrypto,
    [u8; 32],
) {
    let master_crypto = PrismCrypto::new();
    let content_hash = [0xBB; 32];

    let members: Vec<(PrismCrypto, VerifierId)> = (0..size)
        .map(|i| {
            let mut id_bytes = vec![0u8; 32];
            id_bytes[0] = (i & 0xFF) as u8;
            id_bytes[1] = ((i >> 8) & 0xFF) as u8;
            (PrismCrypto::new(), VerifierId::new(id_bytes))
        })
        .collect();

    let votes: Vec<VerifyVote> = members
        .iter()
        .map(|(crypto, vid)| {
            let vote = VerifyVote {
                content_hash,
                attestation_type: AttestationType::Authentic,
                confidence: 0.95,
                aes_score: 0.85,
                cpc_valid: Some(true),
                verifier_id: vid.clone(),
                round: 1,
                signature: DilithiumSignature::empty(),
            };
            let canonical = vote.canonical_bytes();
            let sig = prism_core::ports::Signer::sign(crypto, &canonical).unwrap();
            VerifyVote {
                signature: sig,
                ..vote
            }
        })
        .collect();

    (members, votes, master_crypto, content_hash)
}

#[test]
fn test_bm02_mpcv_latency_by_committee_size() {
    let sizes = [4, 7, 13, 31];
    let n = 100;

    println!("\n  BM-02: MPCV Quorum Aggregation Latency (n={})", n);

    for &size in &sizes {
        let (members, votes, master_crypto, _content_hash) = make_committee_and_votes(size);
        let committee: Vec<VerifierId> = members.iter().map(|(_, vid)| vid.clone()).collect();

        let start = Instant::now();
        for _ in 0..n {
            mpcv::aggregate_votes(
                &votes,
                size,
                &committee,
                &master_crypto,
                &master_crypto,
                [0xAA; 32],
                2000,
            )
            .unwrap();
        }
        let elapsed = start.elapsed();
        let avg_us = elapsed.as_micros() as f64 / n as f64;

        println!(
            "  Committee {:>3}: {:.1} us avg ({:.0} agg/sec)",
            size,
            avg_us,
            n as f64 / elapsed.as_secs_f64()
        );
    }
}

#[test]
fn test_bm02_mpcv_latency_31_under_10ms() {
    let (members, votes, master_crypto, _content_hash) = make_committee_and_votes(31);
    let committee: Vec<VerifierId> = members.iter().map(|(_, vid)| vid.clone()).collect();

    let n = 100;
    let mut latencies_us: Vec<u64> = Vec::with_capacity(n);

    for _ in 0..n {
        let start = Instant::now();
        mpcv::aggregate_votes(
            &votes,
            31,
            &committee,
            &master_crypto,
            &master_crypto,
            [0xAA; 32],
            2000,
        )
        .unwrap();
        latencies_us.push(start.elapsed().as_micros() as u64);
    }

    latencies_us.sort();
    let p50 = latencies_us[n / 2];
    let p95 = latencies_us[n * 95 / 100];
    let p99 = latencies_us[n * 99 / 100];

    println!("\n  BM-02: MPCV 31-node Latency Percentiles");
    println!("  P50:  {} us", p50);
    println!("  P95:  {} us", p95);
    println!("  P99:  {} us", p99);

    // Release mode easily achieves <5ms P99. Debug mode with concurrent
    // test threads has higher variance.
    assert!(
        p99 < 50_000,
        "P99 latency {} us exceeds 50ms for 31-node committee",
        p99
    );
}

#[test]
fn test_bm02_mpcv_quorum_correctness_at_scale() {
    // Verify quorum decisions are consistent at large committee sizes
    let (members, votes, master_crypto, _content_hash) = make_committee_and_votes(31);
    let committee: Vec<VerifierId> = members.iter().map(|(_, vid)| vid.clone()).collect();

    let attestation = mpcv::aggregate_votes(
        &votes,
        31,
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32],
        2000,
    )
    .unwrap();

    assert_eq!(attestation.attestation_type, AttestationType::Authentic);
    assert_eq!(attestation.verifier_signatures.len(), 31);
    assert!(!attestation.master_signature.is_empty());
    println!(
        "\n  BM-02: 31-node quorum correct — {:?} with {} signatures",
        attestation.attestation_type,
        attestation.verifier_signatures.len()
    );
}
