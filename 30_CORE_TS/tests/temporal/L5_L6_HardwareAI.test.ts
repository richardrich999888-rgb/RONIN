import { HardwareAbstractionLayer } from '../../src/temporal/hardware/HardwareAbstractionLayer';
import { TrustedTemporalRoot } from '../../src/temporal/hardware/TrustedTemporalRoot';
import { AILearningLattice } from '../../src/temporal/ai/AILearningLattice';
import { ModelLineageGraph } from '../../src/temporal/ai/ModelLineageGraph';

describe('L5 & L6: Hardware & AI Safety (RFC 0005/0006)', () => {
    let ttr: TrustedTemporalRoot;

    beforeAll(async () => {
        const hal = new HardwareAbstractionLayer();
        await hal.initialize();
        ttr = new TrustedTemporalRoot(hal);
    });

    test('Hardware should generate attested checkpoints', async () => {
        const cp = await ttr.createCheckpoint('root-hash-123');
        expect(cp.attestation).toBeDefined();
        expect(cp.counter).toBeGreaterThan(0);
    });

    test('AI Lattice should record navigable training steps', async () => {
        const ai = new AILearningLattice(ttr, 'test-model');
        await ai.init();

        const step1 = await ai.trainStep(1, 0.5, {});
        expect(step1).toBeDefined();

        const step2 = await ai.trainStep(2, 0.4, {});
        expect(step2).toBeDefined();
    });

    test('Lineage Graph should verify provenance', () => {
        const mlg = new ModelLineageGraph();
        mlg.registerArtifact({
            id: 'model-v1',
            version: '1.0',
            trainingLatticeRoot: 'abc',
            trainingHead: 'def',
            safetySignatures: ['sig1']
        });

        expect(mlg.verifyProvenance('model-v1')).toBe(true);
        expect(mlg.verifyProvenance('fake-model')).toBe(false);
    });
});
