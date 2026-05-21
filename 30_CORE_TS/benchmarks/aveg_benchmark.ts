/**
 * KAIRON Core - AVEG Performance Benchmark
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { HardwareManager } from '../src/hardware/hardware_manager';
import { AVEGHLC } from '../src/aveg/aveg_hlc';
import { AVEGSecurity } from '../src/aveg/aveg_security';
import { performance } from 'perf_hooks';

async function runBenchmark() {
    console.log('🚀 Starting AVEG Performance Benchmark...\n');

    // Setup
    const hw = new HardwareManager({
        aveg: { enabled: true },
        preferAVEG: true
    });
    await hw.initialize();

    const iterations = 1_000_000;

    // 1. HLC Timestamp Generation
    console.log(`⏱️  Benchmarking HLC (High-Res vs Date.now) - ${iterations.toLocaleString()} ops`);

    const hlc = (hw as any).aveg.getHLC() as AVEGHLC;

    const startHLC = performance.now();
    for (let i = 0; i < iterations; i++) {
        hlc.now('node1');
    }
    const endHLC = performance.now();
    const avegOpsPerSec = iterations / ((endHLC - startHLC) / 1000);

    // Standard Date.now() comparison
    const startDate = performance.now();
    for (let i = 0; i < iterations; i++) {
        Date.now();
    }
    const endDate = performance.now();
    const standardOpsPerSec = iterations / ((endDate - startDate) / 1000);

    console.log(`   AVEG HLC: ${avegOpsPerSec.toLocaleString('en-US', { maximumFractionDigits: 0 })} ops/sec`);
    console.log(`   Std Date: ${standardOpsPerSec.toLocaleString('en-US', { maximumFractionDigits: 0 })} ops/sec`);
    console.log(`   Factor:   x ${(avegOpsPerSec / standardOpsPerSec).toFixed(2)} (Hardware vs V8 built-in)`);


    // 2. Security Signatures (Simulated PQC-HMAC vs Native)
    console.log(`\n🔐 Benchmarking Security Signatures - 10,000 ops`);
    const signOps = 10_000;
    const data = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]);
    const security = (hw as any).aveg.getSecurity() as AVEGSecurity;

    const startSign = performance.now();
    for (let i = 0; i < signOps; i++) {
        security.sign(data);
    }
    const endSign = performance.now();
    const signOpsPerSec = signOps / ((endSign - startSign) / 1000);

    console.log(`   AVEG Sign: ${signOpsPerSec.toLocaleString('en-US', { maximumFractionDigits: 0 })} ops/sec`);
    console.log(`   Latency:   ${((endSign - startSign) / signOps * 1000).toFixed(2)} µs per signature`);


    // 3. Zero-Copy Arena Allocation
    console.log(`\n💾 Benchmarking Zero-Copy Arena Allocation - ${iterations.toLocaleString()} ops`);
    const arena = (hw as any).aveg.getArena();

    const startAlloc = performance.now();
    for (let i = 0; i < iterations; i++) {
        try {
            arena.allocate(16);
        } catch (e) {
            arena.reset(); // Reset if full to continue bench
            arena.allocate(16);
        }
    }
    const endAlloc = performance.now();
    const allocOpsPerSec = iterations / ((endAlloc - startAlloc) / 1000);

    // Standard Comparison (new Uint8Array)
    const startStdAlloc = performance.now();
    for (let i = 0; i < iterations; i++) {
        new Uint8Array(16);
    }
    const endStdAlloc = performance.now();
    const stdAllocOpsPerSec = iterations / ((endStdAlloc - startStdAlloc) / 1000);

    console.log(`   AVEG Arena: ${allocOpsPerSec.toLocaleString('en-US', { maximumFractionDigits: 0 })} ops/sec`);
    console.log(`   Std Alloc:  ${stdAllocOpsPerSec.toLocaleString('en-US', { maximumFractionDigits: 0 })} ops/sec`);
    console.log(`   Factor:     x ${(allocOpsPerSec / stdAllocOpsPerSec).toFixed(2)}`);

    console.log('\n✅ Benchmark Complete.');
}

runBenchmark().catch(console.error);
