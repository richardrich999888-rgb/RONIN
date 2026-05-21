/**
 * ChronoLattice - Layer 16 (Heavy Load Stress Tests)
 * Production-scale load testing with 10K+ nodes
 */

import { ChronoLattice } from '../../../src/temporal/ChronoLattice';
import { TemporalCapability, TemporalPrincipal } from '../../../src/temporal/policies/TemporalPolicyEngine';
import * as fs from 'fs/promises';

describe('ChronoLattice L16: Heavy Load Stress Tests', () => {
    const HEAVY_LOAD = 10000; // 10K nodes for production simulation
    let lattice: ChronoLattice;
    const serviceId = `stress-heavy-${Date.now()}`;
    const dbPath = `./.chronodb-${serviceId}`;

    // High-budget principal for stress testing
    const stressPrincipal: TemporalPrincipal = {
        id: 'stress-tester',
        role: 'admin',
        capabilities: new Set([TemporalCapability.TEMPORAL_REWIND, TemporalCapability.TEMPORAL_BRANCH])
    };

    beforeAll(async () => {
        lattice = new ChronoLattice({}, serviceId, stressPrincipal);
        await lattice.init();
        // Boost economics budget for stress testing
        (lattice as any).economics.budget = 100000;
    });

    afterAll(async () => {
        await fs.rm(dbPath, { recursive: true, force: true });
    });

    test('should handle 10K sequential writes without corruption', async () => {
        console.log(`[Stress] Starting 10K sequential write test...`);
        const startTime = Date.now();
        const startMem = process.memoryUsage().heapUsed;

        for (let i = 0; i < HEAVY_LOAD; i++) {
            await lattice.record(`key-${i}`, { value: i, timestamp: Date.now() }, 'set', true);

            if (i % 1000 === 0 && i > 0) {
                console.log(`[Stress] Progress: ${i}/${HEAVY_LOAD} nodes recorded`);
            }
        }

        await lattice.flush();

        const duration = Date.now() - startTime;
        const endMem = process.memoryUsage().heapUsed;
        const memDelta = (endMem - startMem) / 1024 / 1024; // MB
        const tps = (HEAVY_LOAD / duration) * 1000;

        console.log(`[Stress] 10K Write Results:`);
        console.log(`  Duration: ${duration}ms`);
        console.log(`  TPS: ${tps.toFixed(2)}`);
        console.log(`  Memory Delta: ${memDelta.toFixed(2)} MB`);

        // Verify integrity
        const history = await lattice.getHistory();
        expect(history.length).toBe(HEAVY_LOAD);
        expect(tps).toBeGreaterThan(100); // Minimum acceptable TPS
    }, 120000); // 2 min timeout

    test('should handle deep branch tree (100 branches)', async () => {
        const BRANCH_COUNT = 100;
        console.log(`[Stress] Creating ${BRANCH_COUNT} branches...`);

        const rootHead = lattice.getRecorder().getHead()!;
        const branchHeads: string[] = [];

        for (let i = 0; i < BRANCH_COUNT; i++) {
            await lattice.seek(rootHead);
            await lattice.branch(`branch-${i}`);
            await lattice.record(`branch-${i}-data`, i);
            branchHeads.push(lattice.getRecorder().getHead()!);

            if (i % 10 === 0 && i > 0) {
                console.log(`[Stress] Created ${i}/${BRANCH_COUNT} branches`);
            }
        }

        // Verify we can seek to any branch
        const randomBranch = branchHeads[Math.floor(Math.random() * branchHeads.length)];
        const seekStart = Date.now();
        await lattice.seek(randomBranch);
        const seekDuration = Date.now() - seekStart;

        console.log(`[Stress] Random branch seek took: ${seekDuration}ms`);
        expect(seekDuration).toBeLessThan(100); // Should be fast even with 100 branches
    }, 180000); // 3 min timeout

    test('should handle concurrent write bursts without data loss', async () => {
        const BURST_SIZE = 100;
        const CONCURRENT_WRITERS = 50;

        console.log(`[Stress] Launching ${CONCURRENT_WRITERS} concurrent writers...`);
        const startTime = Date.now();

        const promises = [];
        for (let w = 0; w < CONCURRENT_WRITERS; w++) {
            for (let i = 0; i < BURST_SIZE; i++) {
                promises.push(
                    lattice.record(`writer-${w}-item-${i}`, { writer: w, item: i }, 'set', true)
                );
            }
        }

        await Promise.all(promises);
        await lattice.flush();

        const duration = Date.now() - startTime;
        const totalOps = BURST_SIZE * CONCURRENT_WRITERS;
        const tps = (totalOps / duration) * 1000;

        console.log(`[Stress] Concurrent Burst Results:`);
        console.log(`  Total Operations: ${totalOps}`);
        console.log(`  Duration: ${duration}ms`);
        console.log(`  TPS: ${tps.toFixed(2)}`);

        const history = await lattice.getHistory();
        expect(history.length).toBeGreaterThanOrEqual(totalOps);
    }, 120000);

    test('should not leak memory over 1000 operations', async () => {
        const ITERATIONS = 1000;
        const memSnapshots: number[] = [];

        for (let i = 0; i < ITERATIONS; i++) {
            await lattice.record(`leak-test-${i}`, Math.random(), 'set', true);

            if (i % 100 === 0) {
                if (global.gc) global.gc(); // Force GC if available
                memSnapshots.push(process.memoryUsage().heapUsed / 1024 / 1024);
            }
        }

        await lattice.flush();

        // Check for linear memory growth (leak indicator)
        const firstQuarter = memSnapshots.slice(0, Math.floor(memSnapshots.length / 4));
        const lastQuarter = memSnapshots.slice(-Math.floor(memSnapshots.length / 4));

        const avgFirst = firstQuarter.reduce((a, b) => a + b, 0) / firstQuarter.length;
        const avgLast = lastQuarter.reduce((a, b) => a + b, 0) / lastQuarter.length;
        const growth = ((avgLast - avgFirst) / avgFirst) * 100;

        console.log(`[Stress] Memory Growth: ${growth.toFixed(2)}%`);
        console.log(`  Initial Avg: ${avgFirst.toFixed(2)} MB`);
        console.log(`  Final Avg: ${avgLast.toFixed(2)} MB`);

        // Allow some growth but flag if excessive
        expect(growth).toBeLessThan(200); // Less than 200% growth
    }, 120000);
});
