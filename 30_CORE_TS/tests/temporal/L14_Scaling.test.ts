/**
 * ChronoLattice - Layer 14 (Stress & Scaling) Test Suite
 */

import { ChronoLattice } from '../../src/temporal/ChronoLattice';
import { TemporalCapability } from '../../src/temporal/policies/TemporalPolicyEngine';

describe('ChronoLattice L14: Stress & Scaling', () => {
    let lattice: ChronoLattice;
    const LOAD_SIZE = 1000; // 1,000 for standard test, use 10,000 for manual bench

    beforeEach(async () => {
        const serviceId = `stress-${Date.now()}`;
        lattice = new ChronoLattice({}, serviceId);
        await lattice.init();
    });

    test('should handle heavy write load (TPS Bench)', async () => {
        const start = Date.now();

        const operations = [];
        for (let i = 0; i < LOAD_SIZE; i++) {
            operations.push(lattice.record(`key-${i}`, i, 'set', true));
        }

        await Promise.all(operations);
        await lattice.flush();
        const duration = Date.now() - start;
        const tps = (LOAD_SIZE / duration) * 1000;

        console.log(`[Bench] Write Load: ${LOAD_SIZE} records in ${duration}ms (${tps.toFixed(2)} TPS)`);
        expect(tps).toBeGreaterThan(50); // Minimum threshold for local SQLite

        const history = await lattice.getHistory();
        expect(history.length).toBe(LOAD_SIZE);
    }, 30000);

    test('should perform deep rewind efficiently', async () => {
        // 1. Fill Lattice
        const nodes = [];
        for (let i = 0; i < LOAD_SIZE; i++) {
            nodes.push(await lattice.record('counter', i));
        }

        // 2. Measure Rewind to 50% depth
        const targetNodeId = nodes[Math.floor(LOAD_SIZE / 2)]!;
        const start = Date.now();

        await lattice.seek(targetNodeId);

        const duration = Date.now() - start;
        console.log(`[Bench] Deep Rewind (Depth ${LOAD_SIZE / 2}): ${duration}ms`);

        expect(lattice.getState().counter).toBe(Math.floor(LOAD_SIZE / 2));
        expect(duration).toBeLessThan(1000); // Should be very fast for 500 nodes
    }, 30000);

    test('should maintain integrity under concurrent write bursts', async () => {
        const BURST_SIZE = 50;
        const bursts = 10;

        const start = Date.now();
        const promises = [];

        for (let b = 0; b < bursts; b++) {
            for (let i = 0; i < BURST_SIZE; i++) {
                promises.push(lattice.record(`burst-${b}`, i));
            }
        }

        await Promise.all(promises);
        const duration = Date.now() - start;

        console.log(`[Bench] Concurrent Burst: ${BURST_SIZE * bursts} records in ${duration}ms`);

        const history = await lattice.getHistory();
        expect(history.length).toBe(BURST_SIZE * bursts);

        // Final state check
        expect(lattice.getState()[`burst-${bursts - 1}`]).toBe(BURST_SIZE - 1);
    }, 30000);
});
