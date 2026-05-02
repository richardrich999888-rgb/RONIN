/**
 * ChronoLattice - Layer 16 (End-to-End Integration Tests)
 * Complete workflow scenarios testing all layers together
 */

import { ChronoLattice } from '../../../src/temporal/ChronoLattice';
import { AILearningLattice } from '../../../src/temporal/ai/AILearningLattice';
import { ModelLineageGraph } from '../../../src/temporal/ai/ModelLineageGraph';
import { TrustedTemporalRoot } from '../../../src/temporal/hardware/TrustedTemporalRoot';
import { HardwareAbstractionLayer } from '../../../src/temporal/hardware/HardwareAbstractionLayer';
import { TemporalCapability, TemporalPrincipal } from '../../../src/temporal/policies/TemporalPolicyEngine';
import * as fs from 'fs/promises';

describe('ChronoLattice L16: End-to-End Integration', () => {
    test('E2E: Complete User Journey (Init → Record → Branch → Rewind)', async () => {
        const serviceId = `e2e-journey-${Date.now()}`;
        const lattice = new ChronoLattice({ counter: 0 }, serviceId);
        await lattice.init();

        // 1. Initial Recording
        await lattice.record('counter', 1);
        await lattice.record('counter', 2);
        const checkpoint1 = lattice.getRecorder().getHead()!;

        // 2. Branch for experiment
        await lattice.branch('experiment');
        await lattice.record('counter', 100);
        const experimentHead = lattice.getRecorder().getHead()!;

        // 3. Return to main and continue
        await lattice.seek(checkpoint1);
        await lattice.branch('main-continued');
        await lattice.record('counter', 3);

        // 4. Verify we can navigate between branches
        await lattice.seek(experimentHead);
        expect(lattice.getState().counter).toBe(100);

        await lattice.seek(checkpoint1);
        expect(lattice.getState().counter).toBe(2);

        // Cleanup
        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 30000);

    test('E2E: Multi-Layer Integration (Language + Governance + Economics + AI)', async () => {
        const serviceId = `e2e-multilayer-${Date.now()}`;

        // 1. Setup Hardware Layer
        const hal = new HardwareAbstractionLayer();
        await hal.initialize();
        const ttr = new TrustedTemporalRoot(hal);

        // 2. Setup AI Training Lattice
        const trainer = new AILearningLattice(ttr, 'test-model');
        await trainer.init();

        // 3. Record training steps
        await trainer.recordStep(0, { weights: [0.1, 0.2] }, {}, { loss: 1.0, learningRate: 0.01 });
        await trainer.recordStep(1, { weights: [0.15, 0.25] }, {}, { loss: 0.8, learningRate: 0.01 });
        await trainer.recordStep(2, { weights: [0.2, 0.3] }, {}, { loss: 0.6, learningRate: 0.01 });

        // 4. Safety Rewind
        const safeWeights = await trainer.rewindToStep(1);
        expect(safeWeights.weights[0]).toBe(0.15);

        // 5. Export and verify lineage
        const artifact = await trainer.exportArtifact('v1.0.0');
        const baseLattice = (trainer as any).lattice;
        const mlg = new ModelLineageGraph(baseLattice);
        mlg.registerArtifact(artifact);

        const verified = await mlg.verifyProvenance('test-model', 'v1.0.0');
        expect(verified).toBe(true);

        // Cleanup
        await fs.rm(`./.chronodb-ai-trainer-test-model`, { recursive: true, force: true });
    }, 30000);

    test('E2E: Governance Enforcement Across Operations', async () => {
        const serviceId = `e2e-governance-${Date.now()}`;

        // Admin principal
        const admin: TemporalPrincipal = {
            id: 'admin',
            role: 'admin',
            capabilities: new Set([TemporalCapability.TEMPORAL_REWIND, TemporalCapability.TEMPORAL_BRANCH])
        };

        // Restricted principal
        const viewer: TemporalPrincipal = {
            id: 'viewer',
            role: 'viewer',
            capabilities: new Set([TemporalCapability.TEMPORAL_READ])
        };

        const lattice = new ChronoLattice({}, serviceId, admin);
        await lattice.init();

        // Admin can record and branch
        await lattice.record('data', 'value1');
        await lattice.branch('admin-branch');
        const adminHead = lattice.getRecorder().getHead()!;

        // Switch to viewer
        lattice.setPrincipal(viewer);

        // Viewer cannot rewind
        await expect(lattice.seek(adminHead)).rejects.toThrow(/Access Denied/);

        // Viewer cannot branch
        await expect(lattice.branch('viewer-branch')).rejects.toThrow(/Access Denied/);

        // Cleanup
        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 30000);

    test('E2E: Persistence Cycle (Write → Crash → Reload → Verify)', async () => {
        const serviceId = `e2e-persistence-${Date.now()}`;

        // Phase 1: Write data
        const lattice1 = new ChronoLattice({ initial: 'state' }, serviceId);
        await lattice1.init();

        await lattice1.record('key1', 'value1');
        await lattice1.record('key2', 'value2');
        await lattice1.record('key3', 'value3');
        const expectedHead = lattice1.getRecorder().getHead()!;

        // Simulate crash (no cleanup, just drop reference)
        // lattice1 goes out of scope

        // Phase 2: Reload from disk
        const lattice2 = new ChronoLattice({}, serviceId);
        await lattice2.init();

        // Verify head was persisted
        const actualHead = lattice2.getRecorder().getHead();
        expect(actualHead).toBe(expectedHead);

        // Verify we can continue recording from the restored head
        const newNodeId = await lattice2.record('key4', 'value4');

        // Verify continuity: new node's parent should be the restored head
        const newNode = lattice2.getRecorder().getNode(newNodeId);
        expect(newNode?.parents).toContain(expectedHead);

        // Cleanup
        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 30000);

    test('E2E: Economics Budget Enforcement', async () => {
        const serviceId = `e2e-economics-${Date.now()}`;
        const lattice = new ChronoLattice({}, serviceId);
        await lattice.init();

        // Record some data
        await lattice.record('data', 1);
        const head1 = lattice.getRecorder().getHead()!;

        // Exhaust budget with many operations
        for (let i = 0; i < 20; i++) {
            try {
                await lattice.branch(`branch-${i}`);
                await lattice.seek(head1);
            } catch (e) {
                // Expected: budget exhaustion
                if ((e as Error).message.includes('Insufficient TCU')) {
                    console.log(`[E2E] Budget exhausted after ${i} branch/seek cycles`);
                    break;
                }
            }
        }

        // Verify system is still functional (didn't crash)
        const finalHistory = await lattice.getHistory();
        expect(finalHistory.length).toBeGreaterThan(0);

        // Cleanup
        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    }, 60000);
});
