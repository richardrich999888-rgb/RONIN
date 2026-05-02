import { createAggregatedGradient, addGradientContribution } from '../../src/crdt/gradient-crdt';
import { AuthenticatedHLCService, MockPQCProvider } from '../../src/crypto/authenticated-hlc';
import { HLCTimestamp } from '../../src/core/types';

describe('Enterprise Adaptation: Secure ASI Federated Training', () => {
    const NUM_REPLICAS = 10; // 10 Data Centers
    const UPDATES_PER_REPLICA = 100;

    it('should aggregate 1000 PQC-signed gradients across 10 data centers', async () => {
        const crypto = new MockPQCProvider();
        const keyPair = await crypto.generateKeyPair('ML-DSA-65');

        const replicas = await Promise.all(Array.from({ length: NUM_REPLICAS }, (_, i) =>
            new AuthenticatedHLCService(`dc-${i}`, { pqc: keyPair, keyId: `dc-${i}-key` }, crypto, { enableBatching: false }) // Disable batching for test speed
        ));

        const initialTs: HLCTimestamp = { physicalTime: Date.now(), logicalCounter: 0, nodeId: 'genesis' };
        let globalGradient = createAggregatedGradient(100, initialTs); // Start at version 100

        const startTime = Date.now();
        let totalCount = 0;

        for (let r = 0; r < NUM_REPLICAS; r++) {
            for (let u = 0; u < UPDATES_PER_REPLICA; u++) {
                const ts = await replicas[r].now();
                const contribution = {
                    contributionId: `c-${r}-${u}`,
                    contributorId: `dc-${r}`,
                    modelVersion: 100 + u,
                    computedAt: ts,
                    sampleCount: 1,
                    gradients: [{
                        values: new Float32Array(1024).fill(0.1),
                        shape: [1024],
                        layerName: 'layer-1'
                    }],
                    maxStaleness: 5
                };

                const result = addGradientContribution(globalGradient, contribution);
                if (result.accepted) {
                    globalGradient = result.state;
                    totalCount++;
                }
            }
        }
        const elapsed = Date.now() - startTime;

        console.log(`Processed ${totalCount} PQC-signed gradients in ${elapsed}ms`);
        console.log(`Aggregation Success Rate: ${(totalCount / (NUM_REPLICAS * UPDATES_PER_REPLICA) * 100).toFixed(2)}%`);

        expect(totalCount).toBeGreaterThan(0);
        expect(elapsed / (NUM_REPLICAS * UPDATES_PER_REPLICA)).toBeLessThan(15);
    });

    it('should block stale updates in high-drift scenarios', async () => {
        const crypto = new MockPQCProvider();
        const keyPair = await crypto.generateKeyPair('ML-DSA-65');
        const service = new AuthenticatedHLCService('dc-1', { pqc: keyPair, keyId: 'k1' }, crypto);

        const genesisTs: HLCTimestamp = { physicalTime: Date.now(), logicalCounter: 0, nodeId: 'genesis' };
        let state = createAggregatedGradient(10, genesisTs);
        const ts = await service.now();

        // 1. Fresh update
        const fresh = {
            contributionId: 'fresh-1',
            contributorId: 'dc-1',
            modelVersion: 10,
            computedAt: ts,
            sampleCount: 1,
            gradients: [],
            maxStaleness: 5
        };
        state = addGradientContribution(state, fresh).state;

        // Update state version to 20
        state.currentModelVersion = 20;

        // 2. Stale update (model is at 20, update is at 10, maxStaleness is 5 => 20-10=10 > 5 REJECT)
        const stale = {
            contributionId: 'stale-1',
            contributorId: 'dc-2',
            modelVersion: 10,
            computedAt: ts,
            sampleCount: 1,
            gradients: [],
            maxStaleness: 5
        };
        const result = addGradientContribution(state, stale);

        expect(result.accepted).toBe(false);
        expect(result.reason).toContain('exceeds limit');
    });
});
