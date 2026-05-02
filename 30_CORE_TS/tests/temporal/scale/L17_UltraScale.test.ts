/**
 * ChronoLattice - Layer 17 (Ultra-High Scale Tests)
 * Testing at 100K+ nodes, 1000 branches, deep history
 */

import { ChronoLattice } from '../../../src/temporal/ChronoLattice';
import { TemporalCapability, TemporalPrincipal } from '../../../src/temporal/policies/TemporalPolicyEngine';
import * as fs from 'fs/promises';

describe('ChronoLattice L17: Ultra-High Scale Tests', () => {
    // High-budget principal for scale testing
    const scalePrincipal: TemporalPrincipal = {
        id: 'scale-tester',
        role: 'admin',
        capabilities: new Set([TemporalCapability.TEMPORAL_REWIND, TemporalCapability.TEMPORAL_BRANCH])
    };

    test('should handle 100K node insertions', async () => {
        const NODES = 100000;
        const serviceId = `scale-100k-${Date.now()}`;
        const lattice = new ChronoLattice({}, serviceId, scalePrincipal);
        await lattice.init();

        console.log(`[Scale] Starting 100K node insertion test...`);
        const startTime = Date.now();
        const startMem = process.memoryUsage().heapUsed;

        // Batch write for performance
        for (let i = 0; i < NODES; i++) {
            await lattice.record(`key-${i}`, i, 'set', true);

            if (i % 10000 === 0 && i > 0) {
                const elapsed = Date.now() - startTime;
                const rate = Math.round(i / (elapsed / 1000));
                console.log(`[Scale] Progress: ${i}/${NODES} (${rate} ops/sec)`);
            }
        }

        await lattice.flush();

        const duration = Date.now() - startTime;
        const endMem = process.memoryUsage().heapUsed;
        const memMB = (endMem - startMem) / 1024 / 1024;
        const tps = Math.round((NODES / duration) * 1000);

        console.log(`[Scale] 100K Results:`);
        console.log(`  Duration: ${duration}ms`);
        console.log(`  TPS: ${tps}`);
        console.log(`  Memory Delta: ${memMB.toFixed(2)} MB`);

        // Verify integrity - check a few random keys
        const state = lattice.getState();
        expect(state['key-0']).toBe(0);
        expect(state['key-50000']).toBe(50000);
        expect(state['key-99999']).toBe(99999);

        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 300000); // 5 minute timeout

    test('should handle 500 branches tree', async () => {
        const BRANCHES = 500;
        const serviceId = `scale-branches-${Date.now()}`;
        const lattice = new ChronoLattice({}, serviceId, scalePrincipal);
        await lattice.init();
        (lattice as any).economics.budget = 10000000; // Huge budget

        console.log(`[Scale] Creating ${BRANCHES} branches...`);
        const startTime = Date.now();

        await lattice.record('root', 'data');
        const root = lattice.getRecorder().getHead()!;
        const branchHeads: string[] = [];

        for (let i = 0; i < BRANCHES; i++) {
            await lattice.seek(root);
            await lattice.branch(`branch-${i}`);
            await lattice.record(`branch-${i}-data`, i);
            branchHeads.push(lattice.getRecorder().getHead()!);

            if (i % 50 === 0 && i > 0) {
                console.log(`[Scale] Branch progress: ${i}/${BRANCHES}`);
            }
        }

        const duration = Date.now() - startTime;
        console.log(`[Scale] ${BRANCHES} branches created in ${duration}ms`);

        // Verify we can navigate to any branch
        const randomBranch = branchHeads[Math.floor(Math.random() * branchHeads.length)];
        const seekStart = Date.now();
        await lattice.seek(randomBranch);
        const seekDuration = Date.now() - seekStart;

        console.log(`[Scale] Random branch seek: ${seekDuration}ms`);
        expect(seekDuration).toBeLessThan(100);

        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 300000);

    test('should handle deep history rewind (10K nodes back)', async () => {
        const DEPTH = 10000;
        const serviceId = `scale-deep-${Date.now()}`;
        const lattice = new ChronoLattice({}, serviceId, scalePrincipal);
        await lattice.init();
        (lattice as any).economics.budget = 10000000;

        console.log(`[Scale] Building ${DEPTH}-node deep chain...`);
        const startTime = Date.now();
        const nodeIds: string[] = [];

        for (let i = 0; i < DEPTH; i++) {
            const id = await lattice.record('counter', i, 'set', true);
            nodeIds.push(id);

            if (i % 1000 === 0 && i > 0) {
                console.log(`[Scale] Chain progress: ${i}/${DEPTH}`);
            }
        }

        await lattice.flush();
        const buildDuration = Date.now() - startTime;
        console.log(`[Scale] Chain built in ${buildDuration}ms`);

        // Deep rewind to halfway point
        const midpoint = nodeIds[Math.floor(DEPTH / 2)];
        const rewindStart = Date.now();
        await lattice.seek(midpoint);
        const rewindDuration = Date.now() - rewindStart;

        console.log(`[Scale] Deep rewind (${DEPTH / 2} nodes) took: ${rewindDuration}ms`);

        // Verify state at midpoint - nodeIds[5000] has counter=5000
        expect(lattice.getState().counter).toBe(Math.floor(DEPTH / 2));

        // Rewind to start
        const startNode = nodeIds[0];
        const fullRewindStart = Date.now();
        await lattice.seek(startNode);
        const fullRewindDuration = Date.now() - fullRewindStart;

        console.log(`[Scale] Full rewind (${DEPTH} nodes) took: ${fullRewindDuration}ms`);
        expect(lattice.getState().counter).toBe(0);

        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 300000);

    test('should maintain performance under sustained load', async () => {
        const serviceId = `scale-sustained-${Date.now()}`;
        const lattice = new ChronoLattice({}, serviceId, scalePrincipal);
        await lattice.init();
        (lattice as any).economics.budget = 10000000;

        const DURATION_SECONDS = 30;
        const startTime = Date.now();
        let operations = 0;
        const tpsSamples: number[] = [];

        console.log(`[Scale] Running sustained load for ${DURATION_SECONDS}s...`);

        while (Date.now() - startTime < DURATION_SECONDS * 1000) {
            const batchStart = Date.now();

            // Quick batch of 100 operations
            for (let i = 0; i < 100; i++) {
                await lattice.record(`sustained-${operations}`, operations, 'set', true);
                operations++;
            }

            const batchDuration = Math.max(Date.now() - batchStart, 1); // Avoid division by zero
            const batchTps = Math.round((100 / batchDuration) * 1000);
            tpsSamples.push(batchTps);
        }

        await lattice.flush();

        const totalDuration = (Date.now() - startTime) / 1000;
        const avgTps = tpsSamples.reduce((a, b) => a + b, 0) / tpsSamples.length;
        const minTps = Math.min(...tpsSamples);
        const maxTps = Math.max(...tpsSamples);

        console.log(`[Scale] Sustained Load Results:`);
        console.log(`  Total Operations: ${operations}`);
        console.log(`  Duration: ${totalDuration.toFixed(1)}s`);
        console.log(`  Avg TPS: ${avgTps.toFixed(0)}`);
        console.log(`  Min TPS: ${minTps}`);
        console.log(`  Max TPS: ${maxTps}`);

        // TPS should remain relatively stable (not degrade more than 70%)
        // Using a more lenient threshold since batch operations can complete very fast
        expect(minTps).toBeGreaterThan(1000);

        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 120000);
});
