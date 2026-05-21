
import { ChronoLattice } from './ChronoLattice';
import * as fs from 'fs/promises';
import * as path from 'path';

async function runBenchmark() {
    console.log("════════════════════════════════════════════════════════════════");
    console.log("   CHRONOLATTICE STORAGE SCALE BENCHMARK");
    console.log("   Scenario: Projecting overhead for Trillion-Token Scale");
    console.log("════════════════════════════════════════════════════════════════");

    const DIR = './.chronodb-benchmark';
    // Cleanup
    try { await fs.rm(DIR, { recursive: true, force: true }); } catch { }

    const lattice = new ChronoLattice({}, 'benchmark', { id: 'bench', role: 'admin', capabilities: new Set() });

    // Override db path hack (since it's private, we just rely on the constructor using the serviceId)
    // Actually the constructor takes serviceId and makes `./.chronodb-${serviceId}`
    // So it will be `./.chronodb-benchmark` which is correct.

    const ITERATIONS = 10000;
    const PAYLOAD_SIZE = 100; // 100 chars (approx 100 tokens of context change?)
    const payload = "x".repeat(PAYLOAD_SIZE);

    console.log(`[1] Recording ${ITERATIONS} operations (Delta Logging)...`);
    const start = Date.now();

    for (let i = 0; i < ITERATIONS; i++) {
        await lattice.record('set', ['data', `key_${i}`], `${payload}_${i}`);

        if (i % 1000 === 0) process.stdout.write('.');
    }
    console.log("\n[2] Operations complete. analyzing storage...");

    // Calculate Directory Size
    async function getDirSize(dir: string): Promise<number> {
        let total = 0;
        const entries = await fs.readdir(dir, { withFileTypes: true });
        for (const e of entries) {
            const p = path.join(dir, e.name);
            if (e.isDirectory()) total += await getDirSize(p);
            else total += (await fs.stat(p)).size;
        }
        return total;
    }

    const totalBytes = await getDirSize(DIR);
    const mbytes = totalBytes / 1024 / 1024;
    const bytesPerOp = totalBytes / ITERATIONS;

    console.log(`\nRESULTS:`);
    console.log(`Total Storage:   ${mbytes.toFixed(2)} MB`);
    console.log(`Count:           ${ITERATIONS} Ops`);
    console.log(`Avg Size/Op:     ${bytesPerOp.toFixed(2)} Bytes (Compressed)`);
    console.log(`Raw Data/Op:     ~${PAYLOAD_SIZE + 50} Bytes`);

    const compressionRatio = (PAYLOAD_SIZE + 50) / bytesPerOp;
    console.log(`Compression:     ${compressionRatio.toFixed(2)}x`);

    // Projection
    console.log(`\nPROJECTION (Trillion Token Context):`);
    console.log(`Assuming 1 State Change per 100 Tokens (Agent Thoughts):`);
    console.log(`Total Ops:       10 Billion`);
    console.log(`Storage Req:     ${(10_000_000_000 * bytesPerOp / 1024 / 1024 / 1024 / 1024).toFixed(2)} TB`);

    console.log(`\nBottleck Analysis:`);
    console.log(`Without compaction, 10B files is impossible.`);
    console.log(`Compaction Strategy: Merge 1000 deltas -> 1 Snapshot.`);
    console.log(`Snapshot Size:   ${(10_000_000_000 / 1000 * bytesPerOp / 1024 / 1024 / 1024).toFixed(2)} GB Metadata`);

    // Cleanup
    try { await fs.rm(DIR, { recursive: true, force: true }); } catch { }
}

runBenchmark().catch(console.error);
