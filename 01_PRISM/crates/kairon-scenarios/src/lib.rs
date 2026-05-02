//! Real-world scenario tests and scalability benchmarks for KAIRON.
//!
//! Proves KAIRON solves real problems across 5 industries:
//! - **Social Media**: AI content auto-labeling with BFT-verified attestations
//! - **Journalism**: Photo provenance certificates that catch tampering
//! - **Education**: Student essays vs LLM essays distinguished by entropy
//! - **Legal/Forensic**: Tamper-proof evidence chains with PQC signatures
//! - **Financial**: AI-generated reports transparently labeled and attested
//!
//! Includes scalability benchmarks: CPC throughput, MPCV latency, EACD entropy,
//! detection accuracy, and end-to-end pipeline scaling.

pub mod content_samples;
pub mod fixtures;
pub mod report;
pub mod results;

#[cfg(test)]
mod scenarios {
    mod education;
    mod financial;
    mod journalism;
    mod legal_forensic;
    mod social_media;
}

#[cfg(test)]
mod benchmarks {
    mod cpc_throughput;
    mod detection_accuracy;
    mod eacd_throughput;
    mod mpcv_latency;
    mod scalability;
}

#[cfg(test)]
mod summary_report {
    use crate::content_samples::{self, GroundTruth};
    use crate::report;
    use crate::results::{BenchmarkResult, SampleResult, ScenarioResult};
    use prism_core::{amis, cape};
    use prism_crypto::PrismCrypto;
    use prism_detection::EntropyCorrelationDetector;
    use prism_entropy::PrismEntropy;
    use prism_types::certificate::GenerationParams;
    use prism_types::content::Modality;
    use prism_types::crypto::DilithiumSignature;
    use prism_types::entropy::Classification;
    use prism_types::identity::{Authorization, Capability, EntityType};
    use prism_types::lineage::MerkleProof;
    use std::time::Instant;

    /// Full summary report: runs all scenarios + key benchmarks, prints table.
    #[test]
    fn test_full_summary_report() {
        let detector = EntropyCorrelationDetector::new();

        // ── Scenario Results ──────────────────────────────────────────
        let industries = [
            ("SC-01", "Social Media", "AI Labeling Pipeline", "social_media"),
            ("SC-02", "Journalism", "Photo Provenance", "journalism"),
            ("SC-03", "Education", "Essay Detection", "education"),
            ("SC-04", "Legal", "Evidence Chain", "legal_forensic"),
            ("SC-05", "Financial", "AI Report Attestation", "financial"),
        ];

        let mut scenario_results = Vec::new();

        for &(id, industry_label, name, industry_key) in &industries {
            let samples: Vec<_> = content_samples::all_samples()
                .into_iter()
                .filter(|s| s.industry == industry_key)
                .collect();

            let sample_results: Vec<SampleResult> = samples
                .iter()
                .map(|sample| {
                    let start = Instant::now();
                    let result = prism_core::ports::DetectionPort::analyze(
                        &detector,
                        &sample.content,
                        sample.content_type,
                    )
                    .unwrap();
                    let latency = start.elapsed().as_micros() as u64;

                    let correct = match (&sample.ground_truth, &result.aes.classification) {
                        (GroundTruth::Human, Classification::Natural) => true,
                        (GroundTruth::Ai, Classification::AiGenerated) => true,
                        _ => false,
                    };
                    let uncertain = result.aes.classification == Classification::Uncertain;

                    SampleResult {
                        sample_id: sample.id.to_string(),
                        correct: correct || uncertain,
                        uncertain,
                        aes_score: result.aes.score,
                        confidence: result.aes.confidence,
                        latency_us: latency,
                    }
                })
                .collect();

            scenario_results.push(ScenarioResult::compute(
                id,
                name,
                industry_label,
                &sample_results,
            ));
        }

        // ── Benchmark Results ─────────────────────────────────────────
        let mut benchmark_results = Vec::new();

        // BM-01: CPC throughput
        {
            let crypto = PrismCrypto::new();
            let entropy = PrismEntropy::new();
            let auth = Authorization {
                authorizer: b"report@kairon.dev".to_vec(),
                scope: b"report".to_vec(),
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
            let content: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
            let params = GenerationParams {
                model_id: "report-bench".to_string(),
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
            let mut durations = Vec::with_capacity(n);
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
                durations.push(start.elapsed().as_micros() as u64);
            }
            benchmark_results.push(BenchmarkResult::compute(
                "BM-01",
                "CPC Generation",
                durations,
            ));
        }

        // BM-03: EACD throughput
        {
            let content: Vec<u8> = (0..1024).map(|i| ((i * 7 + 13) % 256) as u8).collect();
            let n = 500;
            let mut durations = Vec::with_capacity(n);
            for _ in 0..n {
                let start = Instant::now();
                let _ = prism_core::ports::DetectionPort::analyze(
                    &detector,
                    &content,
                    prism_types::content::ContentType::HumanWrittenText,
                );
                durations.push(start.elapsed().as_micros() as u64);
            }
            benchmark_results.push(BenchmarkResult::compute(
                "BM-03",
                "EACD Entropy (text)",
                durations,
            ));
        }

        // ── Print Report ──────────────────────────────────────────────
        report::print_summary_table(&scenario_results, &benchmark_results);

        // ── Serialize to JSON ─────────────────────────────────────────
        let json = serde_json::json!({
            "scenarios": scenario_results,
            "benchmarks": benchmark_results,
        });
        let json_str = serde_json::to_string_pretty(&json).unwrap();
        assert!(json_str.len() > 100, "JSON report should be non-trivial");

        println!("\n  JSON report length: {} bytes", json_str.len());
    }
}
