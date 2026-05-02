// using jest globals
import { HLC } from '../../src/core/types';
import {
    createAggregatedGradient,
    addGradientContribution,
    computeStaleness
} from '../../src/crdt/gradient-crdt';

describe('Staleness-Bounded Gradient CRDT', () => {
    const hlc = new HLC('aggregator');

    describe('Staleness Constraints', () => {
        it('should calculate staleness correctly', () => {
            const currentVersion = 10;
            const contribution = {
                contributionId: 'c1',
                contributorId: 'w1',
                modelVersion: 8, // 2 versions behind
                computedAt: hlc.now(),
                sampleCount: 100,
                gradients: [],
                maxStaleness: 5
            };

            const staleness = computeStaleness(contribution, currentVersion);
            expect(staleness).toBe(2);
        });

        it('should reject contributions exceeding max staleness', () => {
            const ts = hlc.now();
            const state = createAggregatedGradient(10, ts); // Version 10

            const staleContribution = {
                contributionId: 'c1',
                contributorId: 'w1',
                modelVersion: 4, // 6 versions behind
                computedAt: hlc.now(),
                sampleCount: 100,
                gradients: [],
                maxStaleness: 5 // Limit is 5
            };

            const result = addGradientContribution(state, staleContribution);

            expect(result.accepted).toBe(false);
            expect(result.reason).toMatch(/Staleness/);
        });

        it('should accept fresh contributions', () => {
            const ts = hlc.now();
            const state = createAggregatedGradient(10, ts);

            const freshContribution = {
                contributionId: 'c2',
                contributorId: 'w1',
                modelVersion: 10,
                computedAt: hlc.now(),
                sampleCount: 100,
                gradients: [{
                    values: new Float32Array([0.1, 0.1]),
                    shape: [2],
                    layerName: 'l1'
                }],
                maxStaleness: 5
            };

            const result = addGradientContribution(state, freshContribution);
            expect(result.accepted).toBe(true);
            expect(result.state.contributionCount).toBe(1);
        });
    });
});
