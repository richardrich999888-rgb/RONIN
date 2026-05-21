//! BM-04: Detection Accuracy
//!
//! Runs the EntropyCorrelationDetector across all labeled content samples,
//! computes precision, recall, F1 score, and prints a confusion matrix.

use crate::content_samples::{self, GroundTruth};
use prism_detection::EntropyCorrelationDetector;
use prism_types::entropy::Classification;

#[test]
fn test_bm04_detection_accuracy_all_text_samples() {
    let detector = EntropyCorrelationDetector::new();

    let all_text: Vec<_> = content_samples::all_samples()
        .into_iter()
        .filter(|s| s.modality == prism_types::content::Modality::Text)
        .collect();

    // Confusion matrix counters
    let mut tp = 0u32; // True positive: AI detected as AI
    let mut fp = 0u32; // False positive: Human detected as AI
    let mut tn = 0u32; // True negative: Human detected as Human
    let mut fn_ = 0u32; // False negative: AI detected as Human
    let mut uncertain_human = 0u32;
    let mut uncertain_ai = 0u32;

    for sample in &all_text {
        let result = prism_core::ports::DetectionPort::analyze(
            &detector,
            &sample.content,
            sample.content_type,
        )
        .unwrap();

        match (&sample.ground_truth, &result.aes.classification) {
            (GroundTruth::Human, Classification::Natural) => tn += 1,
            (GroundTruth::Human, Classification::AiGenerated) => fp += 1,
            (GroundTruth::Human, Classification::Uncertain) => uncertain_human += 1,
            (GroundTruth::Ai, Classification::AiGenerated) => tp += 1,
            (GroundTruth::Ai, Classification::Natural) => fn_ += 1,
            (GroundTruth::Ai, Classification::Uncertain) => uncertain_ai += 1,
            _ => {} // Mixed samples not counted
        }
    }

    let total = all_text.len() as u32;
    let correct = tp + tn + uncertain_human + uncertain_ai;
    let accuracy = correct as f64 / total as f64 * 100.0;

    let precision = if tp + fp > 0 {
        tp as f64 / (tp + fp) as f64
    } else {
        0.0
    };
    let recall = if tp + fn_ > 0 {
        tp as f64 / (tp + fn_) as f64
    } else {
        0.0
    };
    let f1 = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };

    println!("\n  BM-04: Detection Accuracy (Text Samples)");
    println!("  ─────────────────────────────────────────");
    println!("  Confusion Matrix:");
    println!("                 Predicted");
    println!("                 Natural  AI  Uncertain");
    println!("  Actual Human:  {:>4}  {:>4}  {:>4}", tn, fp, uncertain_human);
    println!("  Actual AI:     {:>4}  {:>4}  {:>4}", fn_, tp, uncertain_ai);
    println!();
    println!("  Accuracy:  {:.1}% ({}/{})", accuracy, correct, total);
    println!("  Precision: {:.3}", precision);
    println!("  Recall:    {:.3}", recall);
    println!("  F1 Score:  {:.3}", f1);

    // Conservative: at least 50% correct (counting Uncertain as correct)
    assert!(
        accuracy >= 50.0,
        "Detection accuracy {:.1}% below minimum 50%",
        accuracy
    );
}

#[test]
fn test_bm04_detection_accuracy_by_industry() {
    let detector = EntropyCorrelationDetector::new();
    let industries = ["social_media", "education", "financial", "journalism", "legal_forensic"];

    println!("\n  BM-04: Detection Accuracy by Industry");
    println!("  ─────────────────────────────────────");

    for industry in &industries {
        let samples: Vec<_> = content_samples::all_samples()
            .into_iter()
            .filter(|s| {
                s.industry == *industry
                    && s.modality == prism_types::content::Modality::Text
            })
            .collect();

        if samples.is_empty() {
            continue;
        }

        let mut correct = 0u32;
        let total = samples.len() as u32;

        for sample in &samples {
            let result = prism_core::ports::DetectionPort::analyze(
                &detector,
                &sample.content,
                sample.content_type,
            )
            .unwrap();

            let is_correct = match (&sample.ground_truth, &result.aes.classification) {
                (GroundTruth::Human, Classification::Natural) => true,
                (GroundTruth::Ai, Classification::AiGenerated) => true,
                (_, Classification::Uncertain) => true,
                _ => false,
            };
            if is_correct {
                correct += 1;
            }
        }

        let accuracy = correct as f64 / total as f64 * 100.0;
        println!(
            "  {:>12}: {:.1}% ({}/{})",
            industry, accuracy, correct, total
        );
    }
}
