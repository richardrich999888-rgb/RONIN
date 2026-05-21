//! SC-03: Education Essay Detection
//!
//! University receives student essays. KAIRON's EACD entropy analysis
//! distinguishes human-written from LLM-generated submissions.

use crate::content_samples::{self, GroundTruth};
use prism_core::eacd;
use prism_detection::EntropyCorrelationDetector;
use prism_types::content::Modality;
use prism_types::entropy::Classification;

#[test]
fn test_sc03_human_essay_classified() {
    let detector = EntropyCorrelationDetector::new();
    let human_essays: Vec<_> = content_samples::human_text_samples()
        .into_iter()
        .filter(|s| s.industry == "education")
        .collect();

    assert!(human_essays.len() >= 2, "Need at least 2 human essays");

    for essay in &human_essays {
        let result =
            prism_core::ports::DetectionPort::analyze(&detector, &essay.content, essay.content_type)
                .unwrap();

        // Human essays must NOT be classified as AI-Generated
        assert_ne!(
            result.aes.classification,
            Classification::AiGenerated,
            "Human essay '{}' was wrongly classified as AI (score={})",
            essay.id,
            result.aes.score
        );
    }
}

#[test]
fn test_sc03_llm_essay_classified() {
    let detector = EntropyCorrelationDetector::new();
    let ai_essays: Vec<_> = content_samples::ai_text_samples()
        .into_iter()
        .filter(|s| s.industry == "education")
        .collect();

    assert!(ai_essays.len() >= 2, "Need at least 2 AI essays");

    for essay in &ai_essays {
        let result =
            prism_core::ports::DetectionPort::analyze(&detector, &essay.content, essay.content_type)
                .unwrap();

        // AI essays should NOT be classified as Natural
        assert_ne!(
            result.aes.classification,
            Classification::Natural,
            "AI essay '{}' was wrongly classified as Natural (score={})",
            essay.id,
            result.aes.score
        );
    }
}

#[test]
fn test_sc03_entropy_features_differ_human_vs_ai() {
    let human_essays: Vec<_> = content_samples::human_text_samples()
        .into_iter()
        .filter(|s| s.industry == "education")
        .collect();
    let ai_essays: Vec<_> = content_samples::ai_text_samples()
        .into_iter()
        .filter(|s| s.industry == "education")
        .collect();

    // Compute average entropy features for each group
    let human_features: Vec<_> = human_essays
        .iter()
        .map(|s| eacd::compute_entropy_features(&s.content, Modality::Text))
        .collect();
    let ai_features: Vec<_> = ai_essays
        .iter()
        .map(|s| eacd::compute_entropy_features(&s.content, Modality::Text))
        .collect();

    // Average global entropy should differ
    let human_avg_global: f64 =
        human_features.iter().map(|f| f.global).sum::<f64>() / human_features.len() as f64;
    let ai_avg_global: f64 =
        ai_features.iter().map(|f| f.global).sum::<f64>() / ai_features.len() as f64;

    // The feature vectors should be measurably different
    let global_diff = (human_avg_global - ai_avg_global).abs();
    assert!(
        global_diff > 0.001,
        "Global entropy should differ between human ({:.4}) and AI ({:.4}) text",
        human_avg_global,
        ai_avg_global
    );

    // Print feature comparison for customer visibility
    println!("\n  SC-03: Entropy Feature Comparison (Education Essays)");
    println!("  ─────────────────────────────────────────────────────");
    println!(
        "  Human avg global entropy: {:.4} bits/byte",
        human_avg_global
    );
    println!(
        "  AI    avg global entropy: {:.4} bits/byte",
        ai_avg_global
    );
    println!("  Difference:              {:.4}", global_diff);
}

#[test]
fn test_sc03_accuracy_across_all_essay_samples() {
    let detector = EntropyCorrelationDetector::new();
    let all_essays: Vec<_> = content_samples::all_samples()
        .into_iter()
        .filter(|s| s.industry == "education")
        .collect();

    let mut correct = 0;
    let mut total = 0;

    for essay in &all_essays {
        let result =
            prism_core::ports::DetectionPort::analyze(&detector, &essay.content, essay.content_type)
                .unwrap();

        total += 1;
        let is_correct = match (&essay.ground_truth, &result.aes.classification) {
            (GroundTruth::Human, Classification::Natural) => true,
            (GroundTruth::Ai, Classification::AiGenerated) => true,
            (_, Classification::Uncertain) => true, // Uncertain is acceptable
            _ => false,
        };
        if is_correct {
            correct += 1;
        }
    }

    let accuracy = correct as f64 / total as f64 * 100.0;
    println!(
        "\n  SC-03 Education Accuracy: {:.1}% ({}/{} correct)",
        accuracy, correct, total
    );

    // Conservative assertion: at least half should be correct or uncertain
    assert!(
        accuracy >= 50.0,
        "Education accuracy {:.1}% below minimum 50%",
        accuracy
    );
}
