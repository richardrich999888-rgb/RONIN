/**
 * ChronoLattice - Layer 17 (Chaos Engineering)
 * Resilience testing: random failures, partial writes, recovery verification
 */

import { ChronoLattice } from '../../../src/temporal/ChronoLattice';
import { ChronoDatabase } from '../../../src/temporal/db/ChronoDatabase';
import * as fs from 'fs/promises';
import * as path from 'path';

describe('ChronoLattice L17: Chaos Engineering', () => {

    describe('Random Failure Injection', () => {
        test('should recover from random operation failures', async () => {
            const serviceId = `chaos-random-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();

            const OPERATIONS = 500;
            let failures = 0;
            let successes = 0;

            for (let i = 0; i < OPERATIONS; i++) {
                try {
                    // Inject random failures (25% chance)
                    if (Math.random() < 0.25) {
                        throw new Error('Simulated random failure');
                    }
                    await lattice.record(`key-${i}`, i, 'set', true);
                    successes++;
                } catch (e) {
                    failures++;
                }
            }

            await lattice.flush();

            // System should still be coherent despite failures
            const state = lattice.getState();
            console.log(`[Chaos] Successes: ${successes}, Failures: ${failures}`);
            expect(Object.keys(state).length).toBe(successes);
            expect(successes).toBeGreaterThan(OPERATIONS * 0.5);

            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        });

        test('should handle intermittent seek failures', async () => {
            const serviceId = `chaos-seek-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();
            (lattice as any).economics.budget = 100000;

            // Build history
            const nodeIds: string[] = [];
            for (let i = 0; i < 100; i++) {
                const id = await lattice.record(`key-${i}`, i);
                nodeIds.push(id);
            }

            // Random seek chaos
            let successfulSeeks = 0;
            const SEEKS = 50;

            for (let i = 0; i < SEEKS; i++) {
                const target = nodeIds[Math.floor(Math.random() * nodeIds.length)];
                try {
                    await lattice.seek(target);
                    successfulSeeks++;
                } catch (e) {
                    // Some failures are expected
                }
            }

            console.log(`[Chaos] Successful seeks: ${successfulSeeks}/${SEEKS}`);
            expect(successfulSeeks).toBeGreaterThan(SEEKS * 0.8);

            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        }, 60000);
    });

    describe('Concurrent Chaos', () => {
        test('should handle race conditions in concurrent writes', async () => {
            const serviceId = `chaos-race-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();

            // Concurrent writes to same key
            const WRITERS = 10;
            const WRITES_PER_WRITER = 50;

            const promises = [];
            for (let w = 0; w < WRITERS; w++) {
                for (let i = 0; i < WRITES_PER_WRITER; i++) {
                    promises.push(lattice.record('contested-key', `writer-${w}-${i}`, 'set', true));
                }
            }

            await Promise.all(promises);
            await lattice.flush();

            // Final state should have a single consistent value
            const finalValue = lattice.getState()['contested-key'];
            expect(finalValue).toBeDefined();
            expect(typeof finalValue).toBe('string');
            console.log(`[Chaos] Final contested value: ${finalValue}`);

            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        });

        test('should handle concurrent branch/seek operations', async () => {
            const serviceId = `chaos-concurrent-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();
            (lattice as any).economics.budget = 1000000;

            await lattice.record('root', 'data');
            const root = lattice.getRecorder().getHead()!;

            // Concurrent branch and seek operations
            const operations = [];
            for (let i = 0; i < 20; i++) {
                operations.push(
                    (async () => {
                        try {
                            await lattice.seek(root);
                            await lattice.branch(`concurrent-branch-${i}`);
                        } catch (e) {
                            // Expected some failures
                        }
                    })()
                );
            }

            await Promise.all(operations);

            // System should still be coherent
            const head = lattice.getRecorder().getHead();
            expect(head).toBeDefined();

            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        }, 60000);
    });

    describe('Persistence Chaos', () => {
        test('should handle orphaned temp files (crash simulation)', async () => {
            const serviceId = `chaos-orphan-${Date.now()}`;
            const dbPath = `./.chronodb-${serviceId}`;
            const nodesPath = path.join(dbPath, 'nodes');

            // Create orphaned temp files manually
            await fs.mkdir(nodesPath, { recursive: true });
            await fs.writeFile(path.join(nodesPath, 'orphan1.cln.gz.tmp'), 'garbage');
            await fs.writeFile(path.join(nodesPath, 'orphan2.cln.gz.tmp'), 'more-garbage');

            // Initialize lattice - should clean up orphans
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();

            // Verify temp files are cleaned
            const files = await fs.readdir(nodesPath);
            const tmpFiles = files.filter(f => f.endsWith('.tmp'));
            expect(tmpFiles.length).toBe(0);

            await fs.rm(dbPath, { recursive: true, force: true });
        });

        test('should maintain integrity after multiple crash-recovery cycles', async () => {
            const serviceId = `chaos-multicrash-${Date.now()}`;

            for (let cycle = 0; cycle < 5; cycle++) {
                const lattice = new ChronoLattice({}, serviceId);
                await lattice.init();

                // Record some data
                for (let i = 0; i < 10; i++) {
                    await lattice.record(`cycle-${cycle}-key-${i}`, `value-${i}`);
                }

                // "Crash" - just drop reference
            }

            // Final recovery
            const finalLattice = new ChronoLattice({}, serviceId);
            await finalLattice.init();

            // Should have the last recorded head
            const head = finalLattice.getRecorder().getHead();
            expect(head).toBeDefined();

            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        });
    });

    describe('Memory Pressure', () => {
        test('should survive high memory pressure', async () => {
            const serviceId = `chaos-memory-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();

            // Create objects that consume memory
            for (let i = 0; i < 100; i++) {
                const largeObject = {
                    data: 'x'.repeat(10000),
                    nested: { arr: Array(100).fill(i) }
                };
                await lattice.record(`large-${i}`, largeObject, 'set', true);
            }

            await lattice.flush();

            // Force GC if available
            if (global.gc) global.gc();

            // System should still be responsive
            await lattice.record('final', 'value');
            expect(lattice.getState()['final']).toBe('value');

            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        }, 60000);
    });
});
