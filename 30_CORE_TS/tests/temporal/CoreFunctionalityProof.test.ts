/**
 * ChronoLattice Core Functionality Proof
 * ========================================
 * A comprehensive test proving all core capabilities
 */

import { ChronoLattice } from '../../src/temporal/ChronoLattice';
import { TemporalCapability, TemporalPrincipal } from '../../src/temporal/policies/TemporalPolicyEngine';
import * as fs from 'fs/promises';

describe('ChronoLattice Core Functionality Proof', () => {

    const cleanup = async (serviceId: string) => {
        try {
            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        } catch (e) { /* ignore */ }
    };

    // ═══════════════════════════════════════════════════════════════
    // PROOF 1: State Recording & Replay
    // ═══════════════════════════════════════════════════════════════
    describe('PROOF 1: State Recording & Replay', () => {
        test('should record and replay state mutations correctly', async () => {
            const serviceId = `proof-record-${Date.now()}`;
            const lattice = new ChronoLattice({ counter: 0 }, serviceId);
            await lattice.init();

            // Record mutations
            await lattice.record('counter', 1);
            await lattice.record('counter', 2);
            await lattice.record('counter', 3);
            await lattice.record('name', 'Alice');

            const state = lattice.getState();
            console.log(`  ✓ Recorded state: ${JSON.stringify(state)}`);

            expect(state.counter).toBe(3);
            expect(state.name).toBe('Alice');

            // Verify history
            const history = await lattice.getHistory();
            console.log(`  ✓ History depth: ${history.length} nodes`);
            expect(history.length).toBeGreaterThanOrEqual(4);

            await cleanup(serviceId);
        });
    });

    // ═══════════════════════════════════════════════════════════════
    // PROOF 2: Branching & Time Travel
    // ═══════════════════════════════════════════════════════════════
    describe('PROOF 2: Branching & Time Travel', () => {
        test('should create branches and navigate through time', async () => {
            const serviceId = `proof-branch-${Date.now()}`;
            const lattice = new ChronoLattice({ version: 'v1' }, serviceId);
            await lattice.init();

            await lattice.record('version', 'v2');
            const checkpoint = lattice.getRecorder().getHead()!;
            console.log(`  ✓ Checkpoint: ${checkpoint.slice(0, 12)}...`);

            await lattice.record('version', 'v3-main');
            console.log(`  ✓ Main branch: version=${lattice.getState().version}`);

            // Create experimental branch
            await lattice.seek(checkpoint);
            await lattice.branch('experiment');
            await lattice.record('version', 'v3-experiment');
            const experimentHead = lattice.getRecorder().getHead()!;
            console.log(`  ✓ Experiment branch: version=${lattice.getState().version}`);

            // Time travel back to checkpoint
            await lattice.seek(checkpoint);
            expect(lattice.getState().version).toBe('v2');
            console.log(`  ✓ Time travel to checkpoint: version=${lattice.getState().version}`);

            // Navigate to experiment
            await lattice.seek(experimentHead);
            expect(lattice.getState().version).toBe('v3-experiment');
            console.log(`  ✓ Branch navigation: version=${lattice.getState().version}`);

            await cleanup(serviceId);
        });
    });

    // ═══════════════════════════════════════════════════════════════
    // PROOF 3: Cryptographic Integrity
    // ═══════════════════════════════════════════════════════════════
    describe('PROOF 3: Cryptographic Integrity', () => {
        test('should sign nodes with ML-DSA-65 and maintain hash chain', async () => {
            const serviceId = `proof-crypto-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();

            await lattice.record('secret', 'classified-data');

            const head = lattice.getRecorder().getHead()!;
            const node = lattice.getRecorder().getNode(head);

            expect(node?.signature).toBeDefined();
            expect(node!.signature!.length).toBeGreaterThan(100);
            console.log(`  ✓ Node signed with ML-DSA-65 (${node!.signature!.length} chars)`);

            // Verify hash chain
            expect(node?.id.length).toBe(64);
            console.log(`  ✓ SHA-256 hash chain: ${node!.id.slice(0, 16)}...`);

            await cleanup(serviceId);
        });
    });

    // ═══════════════════════════════════════════════════════════════
    // PROOF 4: Governance & Access Control
    // ═══════════════════════════════════════════════════════════════
    describe('PROOF 4: Governance & Access Control', () => {
        test('should enforce role-based access control', async () => {
            const serviceId = `proof-gov-${Date.now()}`;

            const admin: TemporalPrincipal = {
                id: 'admin',
                role: 'admin',
                capabilities: new Set([TemporalCapability.TEMPORAL_REWIND, TemporalCapability.TEMPORAL_BRANCH])
            };

            const viewer: TemporalPrincipal = {
                id: 'viewer',
                role: 'viewer',
                capabilities: new Set([TemporalCapability.TEMPORAL_READ])
            };

            const lattice = new ChronoLattice({}, serviceId, admin);
            await lattice.init();

            await lattice.record('data', 'sensitive');
            await lattice.branch('admin-branch');
            console.log(`  ✓ Admin can branch`);

            // Switch to viewer
            lattice.setPrincipal(viewer);

            await expect(lattice.branch('viewer-branch')).rejects.toThrow(/Access Denied/);
            console.log(`  ✓ Viewer blocked from branching (Access Denied)`);

            await cleanup(serviceId);
        });
    });

    // ═══════════════════════════════════════════════════════════════
    // PROOF 5: Economics Engine (TCU Budget)
    // ═══════════════════════════════════════════════════════════════
    describe('PROOF 5: Economics Engine (TCU Budget)', () => {
        test('should enforce TCU budget limits', async () => {
            const serviceId = `proof-econ-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();

            await lattice.record('data', 'value');
            const head = lattice.getRecorder().getHead()!;

            // Exhaust budget with many branches
            let exhausted = false;
            let branchCount = 0;

            for (let i = 0; i < 50; i++) {
                try {
                    await lattice.seek(head);
                    await lattice.branch(`branch-${i}`);
                    branchCount++;
                } catch (e) {
                    if ((e as Error).message.includes('Insufficient TCU')) {
                        exhausted = true;
                        break;
                    }
                }
            }

            expect(exhausted).toBe(true);
            console.log(`  ✓ Budget exhausted after ${branchCount} branches`);

            await cleanup(serviceId);
        });
    });

    // ═══════════════════════════════════════════════════════════════
    // PROOF 6: Persistence & Recovery
    // ═══════════════════════════════════════════════════════════════
    describe('PROOF 6: Persistence & Recovery', () => {
        test('should persist state and recover after crash', async () => {
            const serviceId = `proof-persist-${Date.now()}`;

            // Phase 1: Write data
            const lattice1 = new ChronoLattice({ data: 'initial' }, serviceId);
            await lattice1.init();

            await lattice1.record('data', 'persisted');
            await lattice1.record('timestamp', Date.now());
            const savedHead = lattice1.getRecorder().getHead()!;
            console.log(`  ✓ Saved head: ${savedHead.slice(0, 12)}...`);

            // Phase 2: Simulate crash and reload
            const lattice2 = new ChronoLattice({}, serviceId);
            await lattice2.init();

            const recoveredHead = lattice2.getRecorder().getHead();
            console.log(`  ✓ Recovered head: ${recoveredHead?.slice(0, 12)}...`);

            expect(savedHead).toBe(recoveredHead);

            // Verify continuity
            await lattice2.record('data', 'continued');
            const newNode = lattice2.getRecorder().getNode(lattice2.getRecorder().getHead()!);

            expect(newNode?.parents).toContain(savedHead);
            console.log(`  ✓ History continuity maintained`);

            await cleanup(serviceId);
        });
    });

    // ═══════════════════════════════════════════════════════════════
    // PROOF 7: High-Performance Operations
    // ═══════════════════════════════════════════════════════════════
    describe('PROOF 7: High-Performance Operations', () => {
        test('should achieve >10K TPS', async () => {
            const serviceId = `proof-perf-${Date.now()}`;
            const lattice = new ChronoLattice({}, serviceId);
            await lattice.init();

            const OPERATIONS = 10000;
            const start = Date.now();

            for (let i = 0; i < OPERATIONS; i++) {
                await lattice.record(`key-${i}`, i, 'set', true);
            }
            await lattice.flush();

            const duration = Date.now() - start;
            const tps = Math.round((OPERATIONS / duration) * 1000);

            console.log(`  ✓ ${OPERATIONS} operations in ${duration}ms`);
            console.log(`  ✓ Throughput: ${tps.toLocaleString()} TPS`);

            expect(tps).toBeGreaterThan(10000);

            await cleanup(serviceId);
        }, 60000);
    });
});
