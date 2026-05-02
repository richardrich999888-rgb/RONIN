//! BM-01: CPC Generation Throughput
//!
//! Measures Content Provenance Certificate generation throughput.
//! Target: >100 certs/sec for production readiness.

use prism_core::{amis, cape};
use prism_crypto::PrismCrypto;
use prism_entropy::PrismEntropy;
use prism_types::certificate::GenerationParams;
use prism_types::content::Modality;
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;
use std::time::Instant;

fn setup() -> (PrismCrypto, prism_types::identity::AIEntityIdentity, PrismEntropy) {
    let crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();

    let auth = Authorization {
        authorizer: b"bench@kairon.dev".to_vec(),
        scope: b"benchmark".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let entity = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        None,
        vec![Capability::TextGeneration],
        &auth,
        &crypto,
        &crypto,
        None,
        &crypto,
        100,
        1000,
    )
    .unwrap();

    (crypto, entity, entropy)
}

#[test]
fn test_bm01_cpc_generation_throughput_1000() {
    let (crypto, entity, entropy) = setup();
    let content: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "bench-model".to_string(),
        prompt_hash: Some([0x42; 32]),
        seed: 42,
        temperature: 0.7,
        extra: vec![],
    };
    let lineage = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: entity.model_lineage_root,
    };

    let n = 1000;
    let start = Instant::now();

    for _ in 0..n {
        cape::generate_cpc(
            &content,
            Modality::Text,
            &params,
            &entity,
            &lineage,
            &crypto,
            &crypto,
            &entropy,
            &crypto,
            1,
        )
        .unwrap();
    }

    let elapsed = start.elapsed();
    let throughput = n as f64 / elapsed.as_secs_f64();
    let avg_ms = elapsed.as_secs_f64() * 1000.0 / n as f64;

    println!("\n  BM-01: CPC Generation Throughput");
    println!("  Certificates: {}", n);
    println!("  Elapsed:      {:.2}s", elapsed.as_secs_f64());
    println!("  Throughput:   {:.0} certs/sec", throughput);
    println!("  Avg latency:  {:.3} ms", avg_ms);

    assert!(
        throughput > 100.0,
        "CPC throughput {:.0} certs/sec below minimum 100",
        throughput
    );
}

#[test]
fn test_bm01_cpc_latency_percentiles() {
    let (crypto, entity, entropy) = setup();
    let content: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "bench-model".to_string(),
        prompt_hash: Some([0x42; 32]),
        seed: 42,
        temperature: 0.7,
        extra: vec![],
    };
    let lineage = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: entity.model_lineage_root,
    };

    let n = 200;
    let mut latencies_us: Vec<u64> = Vec::with_capacity(n);

    for _ in 0..n {
        let start = Instant::now();
        cape::generate_cpc(
            &content,
            Modality::Text,
            &params,
            &entity,
            &lineage,
            &crypto,
            &crypto,
            &entropy,
            &crypto,
            1,
        )
        .unwrap();
        latencies_us.push(start.elapsed().as_micros() as u64);
    }

    latencies_us.sort();
    let p50 = latencies_us[n / 2];
    let p95 = latencies_us[n * 95 / 100];
    let p99 = latencies_us[n * 99 / 100];

    println!("\n  BM-01: CPC Latency Percentiles (n={})", n);
    println!("  P50:  {} us", p50);
    println!("  P95:  {} us", p95);
    println!("  P99:  {} us", p99);

    assert!(
        p99 < 50_000,
        "P99 latency {} us exceeds 50ms threshold",
        p99
    );
}

#[test]
fn test_bm01_cpc_throughput_varying_sizes() {
    let (crypto, entity, entropy) = setup();
    let lineage = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: entity.model_lineage_root,
    };

    let sizes = [256, 1024, 4096, 16384];
    let n = 100;

    println!("\n  BM-01: CPC Throughput by Content Size (n={})", n);

    for &size in &sizes {
        let content: Vec<u8> = (0..size).map(|i| (i % 256) as u8).collect();
        let params = GenerationParams {
            model_id: "bench-model".to_string(),
            prompt_hash: Some([0x42; 32]),
            seed: 42,
            temperature: 0.7,
            extra: vec![],
        };

        let start = Instant::now();
        for _ in 0..n {
            cape::generate_cpc(
                &content,
                Modality::Text,
                &params,
                &entity,
                &lineage,
                &crypto,
                &crypto,
                &entropy,
                &crypto,
                1,
            )
            .unwrap();
        }
        let elapsed = start.elapsed();
        let throughput = n as f64 / elapsed.as_secs_f64();

        println!(
            "  {:>6} bytes: {:>6.0} certs/sec ({:.3} ms avg)",
            size,
            throughput,
            elapsed.as_secs_f64() * 1000.0 / n as f64
        );
    }
}
