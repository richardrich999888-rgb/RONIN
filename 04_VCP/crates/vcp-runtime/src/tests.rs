//! Comprehensive tests for the VCP runtime cognition verification system.
//!
//! Phase 9: Functional tests — deterministic replay, divergence detection, proof validation.
//! Phase 10: Tamper tests — mutating trace/proof fields must cause verification failure.

use crate::divergence::detect_divergence;
use crate::envelope::wrap_execution;
use crate::pipeline::verify_cognition;
use crate::proof::generate_proof;
use crate::replay::replay_trace;
use crate::trace::{record_execution, StepCapture};
use crate::verify::verify_trace;
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;

/// A deterministic executor that produces well-defined outputs based on input and seed.
fn deterministic_executor(input: &[u8], seed: u64) -> Vec<StepCapture> {
    // Simulate a 3-step computation pipeline.
    let mut state = seed;
    let mut captures = Vec::new();

    for i in 0u8..3 {
        let step_input: Vec<u8> = input
            .iter()
            .map(|b| b.wrapping_add(i).wrapping_add(state as u8))
            .collect();

        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);

        let step_output: Vec<u8> = step_input
            .iter()
            .map(|b| b.wrapping_mul(state as u8).wrapping_add(i))
            .collect();

        let step_state = state.to_le_bytes().to_vec();

        captures.push(StepCapture {
            operation: format!("step_{i}"),
            input_data: step_input,
            output_data: step_output,
            state_data: step_state,
        });
    }

    captures
}

/// A different executor that produces different outputs for divergence testing.
fn different_executor(input: &[u8], seed: u64) -> Vec<StepCapture> {
    let mut state = seed.wrapping_add(999);
    let mut captures = Vec::new();

    for i in 0u8..3 {
        let step_input: Vec<u8> = input
            .iter()
            .map(|b| b.wrapping_add(i).wrapping_add(state as u8))
            .collect();

        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);

        let step_output: Vec<u8> = step_input
            .iter()
            .map(|b| b.wrapping_mul(state as u8).wrapping_add(i.wrapping_add(1)))
            .collect();

        let step_state = state.to_le_bytes().to_vec();

        captures.push(StepCapture {
            operation: format!("step_{i}"),
            input_data: step_input,
            output_data: step_output,
            state_data: step_state,
        });
    }

    captures
}

fn test_input() -> Vec<u8> {
    b"hello cognition verification".to_vec()
}

fn test_seed() -> u64 {
    42
}

fn test_signing_key() -> SigningKey {
    // Deterministic key for tests.
    let seed_bytes: [u8; 32] = {
        let mut s = [0u8; 32];
        s[0] = 0xDE;
        s[1] = 0xAD;
        s[2] = 0xBE;
        s[3] = 0xEF;
        s
    };
    SigningKey::from_bytes(&seed_bytes)
}

// ===== PHASE 9: FUNCTIONAL TESTS =====

#[test]
fn test_deterministic_replay() {
    let input = test_input();
    let seed = test_seed();

    // Record execution twice with the same input and seed.
    let trace1 = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let trace2 = wrap_execution(&input, seed, deterministic_executor).unwrap();

    // Both traces must be identical.
    assert_eq!(trace1.trace_id, trace2.trace_id, "trace IDs must match");
    assert_eq!(trace1.input_hash, trace2.input_hash, "input hashes must match");
    assert_eq!(trace1.output_hash, trace2.output_hash, "output hashes must match");
    assert_eq!(trace1.steps.len(), trace2.steps.len(), "step counts must match");

    for (i, (s1, s2)) in trace1.steps.iter().zip(trace2.steps.iter()).enumerate() {
        assert_eq!(s1.output_hash, s2.output_hash, "step {i} output hashes must match");
        assert_eq!(s1.state_hash, s2.state_hash, "step {i} state hashes must match");
    }

    // Replay must match.
    let replay_result = replay_trace(&trace1, &input, deterministic_executor).unwrap();
    assert!(replay_result.matches, "replay must match");
    assert!(replay_result.divergence_point.is_none(), "no divergence expected");
}

#[test]
fn test_divergence_detected() {
    let input = test_input();
    let seed = test_seed();

    // Record with the standard executor.
    let trace_a = wrap_execution(&input, seed, deterministic_executor).unwrap();
    // Record with a different executor (simulates non-determinism or model substitution).
    let trace_b = wrap_execution(&input, seed, different_executor).unwrap();

    // Divergence should be detected.
    let reports = detect_divergence(&trace_a, &trace_b).unwrap();
    assert!(!reports.is_empty(), "divergence must be detected");

    // Replay with wrong executor should also diverge.
    let replay_result = replay_trace(&trace_a, &input, different_executor).unwrap();
    assert!(!replay_result.matches, "replay with different executor must fail");
    assert!(replay_result.divergence_point.is_some(), "divergence point must be reported");
}

#[test]
fn test_proof_validates() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let trace = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let proof = generate_proof(&trace, &key).unwrap();

    // Verify.
    let result = verify_trace(&trace, &proof).unwrap();
    assert!(result.signature_valid, "signature must be valid");
    assert!(result.merkle_valid, "merkle root must be valid");
    assert!(result.trace_hash_valid, "trace hash must be valid");
    assert!(result.overall, "overall verification must pass");
}

#[test]
fn test_full_pipeline() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let result = verify_cognition(&input, seed, deterministic_executor, &key).unwrap();

    assert!(result.replay.matches, "replay must match");
    assert!(result.verification.overall, "verification must pass");
    assert!(result.verified, "pipeline must be verified");
    assert_eq!(result.trace.steps.len(), 3, "should have 3 steps");
}

#[test]
fn test_empty_captures_rejected() {
    let input = test_input();
    let result = record_execution(&input, 42, vec![]);
    assert!(result.is_err(), "empty captures must be rejected");
}

// ===== PHASE 10: TAMPER TESTS =====

#[test]
fn test_tampered_step_hash_fails() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let mut trace = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let proof = generate_proof(&trace, &key).unwrap();

    // Tamper with a step output hash.
    trace.steps[1].output_hash[0] ^= 0xFF;

    // Verification must fail.
    let result = verify_trace(&trace, &proof).unwrap();
    assert!(!result.merkle_valid, "merkle must be invalid after tampering step");
    assert!(!result.trace_hash_valid, "trace hash must be invalid after tampering step");
    assert!(!result.overall, "overall must fail after tampering step");
}

#[test]
fn test_tampered_output_hash_fails() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let mut trace = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let proof = generate_proof(&trace, &key).unwrap();

    // Tamper with the trace output hash.
    trace.output_hash[0] ^= 0xFF;

    let result = verify_trace(&trace, &proof).unwrap();
    assert!(!result.trace_hash_valid, "trace hash must fail after output tampering");
    assert!(!result.overall, "overall must fail after output tampering");
}

#[test]
fn test_tampered_signature_fails() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let trace = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let mut proof = generate_proof(&trace, &key).unwrap();

    // Tamper with the signature.
    proof.signature[0] ^= 0xFF;

    let result = verify_trace(&trace, &proof).unwrap();
    assert!(!result.signature_valid, "signature must be invalid after tampering");
    assert!(!result.overall, "overall must fail after signature tampering");
}

#[test]
fn test_tampered_merkle_root_fails() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let trace = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let mut proof = generate_proof(&trace, &key).unwrap();

    // Tamper with the Merkle root.
    proof.merkle_root[0] ^= 0xFF;

    let result = verify_trace(&trace, &proof).unwrap();
    assert!(!result.signature_valid, "signature must be invalid (signed over merkle root)");
    assert!(!result.merkle_valid, "merkle must be invalid after root tampering");
    assert!(!result.overall, "overall must fail after merkle root tampering");
}

#[test]
fn test_tampered_trace_id_fails() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let mut trace = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let proof = generate_proof(&trace, &key).unwrap();

    // Tamper with the trace ID.
    trace.trace_id[0] ^= 0xFF;

    let result = verify_trace(&trace, &proof).unwrap();
    assert!(!result.trace_hash_valid, "trace hash must fail after trace_id tampering");
    assert!(!result.overall, "overall must fail after trace_id tampering");
}

#[test]
fn test_different_key_cannot_verify() {
    let input = test_input();
    let seed = test_seed();
    let key = test_signing_key();

    let trace = wrap_execution(&input, seed, deterministic_executor).unwrap();
    let mut proof = generate_proof(&trace, &key).unwrap();

    // Replace with a different key's public key.
    let other_key = SigningKey::generate(&mut OsRng);
    proof.public_key = other_key.verifying_key().to_bytes().to_vec();

    let result = verify_trace(&trace, &proof).unwrap();
    assert!(!result.signature_valid, "different key must fail signature check");
    assert!(!result.overall, "overall must fail with wrong key");
}

#[test]
fn test_divergence_step_count_mismatch() {
    let input = test_input();
    let seed = test_seed();

    let trace_a = wrap_execution(&input, seed, deterministic_executor).unwrap();

    // Create a trace with different step count.
    let short_executor = |input: &[u8], seed: u64| -> Vec<StepCapture> {
        let mut full = deterministic_executor(input, seed);
        full.truncate(2); // Only 2 steps instead of 3.
        full
    };
    let trace_b = wrap_execution(&input, seed, short_executor).unwrap();

    let reports = detect_divergence(&trace_a, &trace_b).unwrap();
    assert!(!reports.is_empty(), "step count mismatch must be detected");
}
