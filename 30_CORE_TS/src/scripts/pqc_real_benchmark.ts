
import { ml_kem768 } from '@noble/post-quantum/ml-kem';
import { ml_dsa65 } from '@noble/post-quantum/ml-dsa';
import * as crypto from 'crypto'; // For classical comparison

async function runBenchmark() {
    console.log("════════════════════════════════════════════════════════════════");
    console.log("   KAIRON PQC THROUGHPUT BENCHMARK");
    console.log("   Algorithms: ML-KEM-768 (Kyber) & ML-DSA-65 (Dilithium)");
    console.log("════════════════════════════════════════════════════════════════");

    // --- 1. KEY GENERATION ---
    console.log("\n[1] Key Generation (Average of 10)...");

    let start = performance.now();
    for (let i = 0; i < 10; i++) ml_kem768.keygen();
    let kyberKeygenTime = (performance.now() - start) / 10;

    start = performance.now();
    for (let i = 0; i < 10; i++) ml_dsa65.keygen();
    let diliKeygenTime = (performance.now() - start) / 10;

    console.log(`Kyber KeyGen:      ${kyberKeygenTime.toFixed(2)} ms`);
    console.log(`Dilithium KeyGen:  ${diliKeygenTime.toFixed(2)} ms`);


    // --- 2. SIGNING THROUGHPUT ---
    const MSG_SIZE = 100; // Small delta
    const msg = new Uint8Array(MSG_SIZE).fill(1);

    const diliKeys = ml_dsa65.keygen();
    const ITERATIONS = 100; // Expensive, so 100 is enough to get avg

    console.log(`\n[2] Signing Throughput (${ITERATIONS} ops, ${MSG_SIZE}b msg)...`);

    start = performance.now();
    for (let i = 0; i < ITERATIONS; i++) {
        ml_dsa65.sign(diliKeys.secretKey, msg);
    }
    const signDuration = performance.now() - start;
    const signOps = (ITERATIONS / signDuration) * 1000;

    console.log(`Dilithium Sign:    ${(signDuration / ITERATIONS).toFixed(2)} ms/op  (${signOps.toFixed(0)} ops/sec)`);

    // --- 3. VERIFICATION THROUGHPUT ---
    const sig = ml_dsa65.sign(diliKeys.secretKey, msg);

    // Verify once to warm up
    ml_dsa65.verify(diliKeys.publicKey, msg, sig);

    console.log(`\n[3] Verification Throughput (${ITERATIONS} ops)...`);
    start = performance.now();
    for (let i = 0; i < ITERATIONS; i++) {
        ml_dsa65.verify(diliKeys.publicKey, msg, sig);
    }
    const verifyDuration = performance.now() - start;
    const verifyOps = (ITERATIONS / verifyDuration) * 1000;

    console.log(`Dilithium Verify:  ${(verifyDuration / ITERATIONS).toFixed(2)} ms/op  (${verifyOps.toFixed(0)} ops/sec)`);


    // --- 4. ENCAPSULATION (KEY EXCHANGE) ---
    const kyberKeys = ml_kem768.keygen();

    console.log(`\n[4] Encapsulation Throughput (${ITERATIONS} ops)...`);
    start = performance.now();
    for (let i = 0; i < ITERATIONS; i++) {
        ml_kem768.encapsulate(kyberKeys.publicKey);
    }
    const encapDuration = performance.now() - start;
    const encapOps = (ITERATIONS / encapDuration) * 1000;

    console.log(`Kyber Encap:       ${(encapDuration / ITERATIONS).toFixed(2)} ms/op  (${encapOps.toFixed(0)} ops/sec)`);


    // --- 5. CLASSICAL BASELINE (Node Native) ---
    // RSA-2048 Sign (Approximation)
    const { privateKey, publicKey } = crypto.generateKeyPairSync('rsa', { modulusLength: 2048 });

    console.log(`\n[5] Comparison vs Classical (RSA-2048)...`);
    start = performance.now();
    for (let i = 0; i < ITERATIONS; i++) {
        const s = crypto.sign("sha256", Buffer.from(msg), privateKey);
    }
    const rsaDuration = performance.now() - start;
    const rsaOps = (ITERATIONS / rsaDuration) * 1000;

    console.log(`RSA-2048 Sign:     ${(rsaDuration / ITERATIONS).toFixed(2)} ms/op  (${rsaOps.toFixed(0)} ops/sec)`);

    const factor = signDuration / rsaDuration;
    console.log(`\nIMPACT ANALYSIS:`);
    console.log(`PQC Signing is ${factor.toFixed(1)}x slower than RSA-2048.`);

    // --- 6. AGENT ACTION MODELING ---
    // 1 Action = 1 Sign + 1 Verify (Log Check) + 1 Encap (Network)
    const pqcLatency = (signDuration / ITERATIONS) + (verifyDuration / ITERATIONS) + (encapDuration / ITERATIONS);
    const rsaLatency = (rsaDuration / ITERATIONS) * 2; // Rough approx

    console.log(`\nPER-ACTION OVERHEAD:`);
    console.log(`PQC Latency Added: ~${pqcLatency.toFixed(2)} ms per action`);

    if (pqcLatency > 50) {
        console.log(`Status: ⚠️ NOTICEABLE LATENCY (>50ms)`);
    } else {
        console.log(`Status: ✅ NEGLIGIBLE LATENCY (<50ms)`);
    }
}

runBenchmark().catch(console.error);
