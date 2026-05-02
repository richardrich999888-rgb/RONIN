use ed25519_dalek::{Signature as EdSignature, Signer, SigningKey, Verifier, VerifyingKey};
use pqcrypto_dilithium::dilithium3;
use pqcrypto_traits::sign::{DetachedSignature, PublicKey};
use rand::rngs::OsRng;
use std::time::{Duration, Instant};

fn main() {
    println!("============================================================");
    println!("🚀 KAIRON PQC PERFORMANCE BENCHMARK");
    println!("Comparing Dilithium-3 (Post-Quantum) vs Ed25519 (Classical)");
    println!("============================================================");

    let iterations = 1000;
    let message = b"AI-QBFT Consensus Block #42 | Finalizing State 0xabcdef";

    // --- Ed25519 Baseline ---
    println!("\n▶ Benchmarking Ed25519 (Baseline)");
    let bytes = [0u8; 32];
    let signing_key = SigningKey::from_bytes(&bytes);
    let verifying_key = signing_key.verifying_key();

    let start = Instant::now();
    for _ in 0..iterations {
        let _ = signing_key.sign(message);
    }
    let ed_sign_avg = start.elapsed() / iterations;

    let sig = signing_key.sign(message);
    let start = Instant::now();
    for _ in 0..iterations {
        let _ = verifying_key.verify(message, &sig);
    }
    let ed_verify_avg = start.elapsed() / iterations;

    println!("  Sign:   {:>10.2?} / op", ed_sign_avg);
    println!("  Verify: {:>10.2?} / op", ed_verify_avg);

    // --- Dilithium-3 (PQC) ---
    println!("\n▶ Benchmarking Dilithium-3 (KAIRON PQC)");
    let (pk, sk) = dilithium3::keypair();

    let start = Instant::now();
    for _ in 0..iterations {
        let _ = dilithium3::detached_sign(message, &sk);
    }
    let pq_sign_avg = start.elapsed() / iterations;

    let sig = dilithium3::detached_sign(message, &sk);
    let start = Instant::now();
    for _ in 0..iterations {
        let _ = dilithium3::verify_detached_signature(&sig, message, &pk);
    }
    let pq_verify_avg = start.elapsed() / iterations;

    println!("  Sign:   {:>10.2?} / op", pq_sign_avg);
    println!("  Verify: {:>10.2?} / op", pq_verify_avg);

    // --- Summary ---
    let sign_overhead = pq_sign_avg.as_nanos() as f64 / ed_sign_avg.as_nanos() as f64;
    let verify_overhead = pq_verify_avg.as_nanos() as f64 / ed_verify_avg.as_nanos() as f64;

    println!("\n============================================================");
    println!("📊 PERFORMANCE ANALYSIS");
    println!("============================================================");
    println!("  Sign Overhead:   {:.1}x", sign_overhead);
    println!("  Verify Overhead: {:.1}x", verify_overhead);
    println!(
        "  Estimated TPS Capacity (PQC): {:.0}/sec",
        1.0 / pq_verify_avg.as_secs_f64()
    );
    println!("============================================================");

    if pq_verify_avg < Duration::from_millis(1) {
        println!("✅ STABILITY: Dilithium-3 latency is sub-millisecond. MISSION READY.");
    } else {
        println!("⚠️ WARNING: Dilithium-3 latency exceeds 1ms. Monitor capacity.");
    }
}
