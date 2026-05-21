// using jest globals
import {
    computeFieldDivergence,
    computeTotalDivergence,
    DEFAULT_DIVERGENCE_CONFIG
} from '../../src/protocols/divergence-sync';

describe('Divergence-Adaptive Sync', () => {
    describe('Metric Computation', () => {
        it('should calculate numeric divergence', () => {
            const d = computeFieldDivergence(100, 110); // 10% change
            expect(d).toBeCloseTo(0.0909, 2);
        });

        it('should calculate array divergence (Jaccard)', () => {
            const a = [1, 2, 3];
            const b = [2, 3, 4]; // Intersection {2,3}, Union {1,2,3,4} -> 2/4 match -> 0.5 divergence
            const d = computeFieldDivergence(a, b);
            expect(d).toBe(0.5);
        });

        it('should be zero for identical states', () => {
            const obj = { x: 1, y: [1, 2] };
            const d = computeTotalDivergence(obj, obj, DEFAULT_DIVERGENCE_CONFIG);
            expect(d).toBe(0);
        });
    });
});
