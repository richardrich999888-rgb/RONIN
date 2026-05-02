/**
 * KAIRON - MLEngine Tests
 * Comprehensive tests for AI/ML integration layer
 */

import { MLEngine, ConflictPrediction, AnomalyScore } from '../../../core/src/ai/MLEngine';
import { CausalOperation } from '../../../core/src/runtime';
import { V } from '../../../core/src/types';

describe('MLEngine', () => {
    let mlEngine: MLEngine;

    beforeEach(() => {
        mlEngine = new MLEngine({
            enablePredictiveConflicts: true,
            enableAnomalyDetection: true,
            enableAutoOptimization: true,
            predictionThreshold: 0.7
        });
    });

    describe('predictConflicts', () => {
        it('should predict conflicts for same key operations', async () => {
            const newOp: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'user:123:name',
                payload: V.scalar('Alice'),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const existingOp: CausalOperation = {
                id: 'op2',
                type: 'set',
                key: 'user:123:name',
                payload: V.scalar('Bob'),
                clock: { wallTime: Date.now(), logical: 2, nodeId: 'node2' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const predictions = await mlEngine.predictConflicts(newOp, [existingOp]);

            expect(predictions).toHaveLength(1);
            expect(predictions[0].conflictProbability).toBeGreaterThan(0.9);
            expect(predictions[0].suggestedResolution).toBe('lww');
        });

        it('should predict conflicts for related keys', async () => {
            const newOp: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'user:123:profile',
                payload: V.map({ name: V.scalar('Alice') }),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const existingOp: CausalOperation = {
                id: 'op2',
                type: 'set',
                key: 'user:123:settings',
                payload: V.map({ theme: V.scalar('dark') }),
                clock: { wallTime: Date.now(), logical: 2, nodeId: 'node2' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const predictions = await mlEngine.predictConflicts(newOp, [existingOp]);

            expect(predictions.length).toBeGreaterThanOrEqual(0);
            if (predictions.length > 0) {
                expect(predictions[0].conflictProbability).toBeGreaterThan(0);
            }
        });

        it('should suggest counter for numeric values', async () => {
            const newOp: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'counter:likes',
                payload: V.scalar(10),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const existingOp: CausalOperation = {
                id: 'op2',
                type: 'set',
                key: 'counter:likes',
                payload: V.scalar(15),
                clock: { wallTime: Date.now(), logical: 2, nodeId: 'node2' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const predictions = await mlEngine.predictConflicts(newOp, [existingOp]);

            expect(predictions[0].suggestedResolution).toBe('counter');
        });

        it('should suggest set merge for arrays', async () => {
            const newOp: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'tags',
                payload: V.list([V.scalar('a'), V.scalar('b')]),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const existingOp: CausalOperation = {
                id: 'op2',
                type: 'set',
                key: 'tags',
                payload: V.list([V.scalar('b'), V.scalar('c')]),
                clock: { wallTime: Date.now(), logical: 2, nodeId: 'node2' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const predictions = await mlEngine.predictConflicts(newOp, [existingOp]);

            expect(predictions[0].suggestedResolution).toBe('set');
        });
    });

    describe('detectAnomalies', () => {
        it('should detect size anomalies', async () => {
            const normalOp: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'data',
                payload: V.scalar('small'),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            // Establish baseline
            await mlEngine.detectAnomalies(normalOp, {});

            // Large payload
            const largeOp: CausalOperation = {
                id: 'op2',
                type: 'set',
                key: 'data',
                payload: V.scalar('x'.repeat(10000)),
                clock: { wallTime: Date.now(), logical: 2, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const anomaly = await mlEngine.detectAnomalies(largeOp, {});

            expect(anomaly.factors.sizeAnomaly).toBeGreaterThan(0);
        });

        it('should detect frequency anomalies', async () => {
            const key = 'test:key';

            // Simulate rapid operations
            for (let i = 0; i < 150; i++) {
                const op: CausalOperation = {
                    id: `op${i}`,
                    type: 'set',
                    key,
                    payload: V.scalar(i),
                    clock: { wallTime: Date.now(), logical: i, nodeId: 'node1' },
                    deps: [],
                    identity: 'test-identity',
                    hash: ''
                };

                await mlEngine.detectAnomalies(op, {});
            }

            // Check last operation
            const op: CausalOperation = {
                id: 'op-final',
                type: 'set',
                key,
                payload: V.scalar(999),
                clock: { wallTime: Date.now(), logical: 151, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const anomaly = await mlEngine.detectAnomalies(op, {});

            expect(anomaly.factors.frequencyAnomaly).toBeGreaterThan(0);
        });

        it('should return composite anomaly score', async () => {
            const op: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'test',
                payload: V.scalar('value'),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const anomaly = await mlEngine.detectAnomalies(op, {});

            expect(anomaly.score).toBeGreaterThanOrEqual(0);
            expect(anomaly.score).toBeLessThanOrEqual(1);
            expect(anomaly.factors).toHaveProperty('sizeAnomaly');
            expect(anomaly.factors).toHaveProperty('frequencyAnomaly');
            expect(anomaly.factors).toHaveProperty('patternAnomaly');
            expect(anomaly.factors).toHaveProperty('temporalAnomaly');
        });
    });

    describe('predict (generic)', () => {
        it('should perform generic inference on input', async () => {
            const input = { data: [1, 2, 3] };
            const result = await mlEngine.predict(input);

            expect(result).toHaveProperty('prediction');
            expect(result.prediction).toEqual(input);
            expect(result).toHaveProperty('confidence');
            expect(result.confidence).toBeGreaterThan(0.9);
        });
    });

    describe('suggestOptimizations', () => {
        it('should suggest caching for hot keys', async () => {
            const state = {
                'hot:key1': V.scalar('value1'),
                'hot:key2': V.scalar('value2'),
                'cold:key': V.scalar('value3')
            };

            // Simulate frequent access to hot keys
            for (let i = 0; i < 60; i++) {
                const op: CausalOperation = {
                    id: `op${i}`,
                    type: 'set',
                    key: 'hot:key1',
                    payload: V.scalar(`value${i}`),
                    clock: { wallTime: Date.now(), logical: i, nodeId: 'node1' },
                    deps: [],
                    identity: 'test-identity',
                    hash: ''
                };
                await mlEngine.detectAnomalies(op, state);
            }

            const optimizations = await mlEngine.suggestOptimizations(state);

            const cacheOptimization = optimizations.find(o => o.action === 'cache');
            expect(cacheOptimization).toBeDefined();
            if (cacheOptimization) {
                expect(cacheOptimization.expectedImprovement).toBeGreaterThan(0);
            }
        });

        it('should suggest compression for large values', async () => {
            const state = {
                'large:data': V.scalar('x'.repeat(2000)),
                'small:data': V.scalar('y')
            };

            const optimizations = await mlEngine.suggestOptimizations(state);

            const compressOptimization = optimizations.find(o => o.action === 'compress');
            expect(compressOptimization).toBeDefined();
            if (compressOptimization) {
                expect(compressOptimization.target).toBe('large:data');
            }
        });

        it('should return sorted optimizations by improvement', async () => {
            const state = {
                'key1': V.scalar('x'.repeat(3000)),
                'key2': V.scalar('y'.repeat(2000)),
                'key3': V.scalar('small')
            };

            const optimizations = await mlEngine.suggestOptimizations(state);

            // Verify sorted by expectedImprovement descending
            for (let i = 1; i < optimizations.length; i++) {
                expect(optimizations[i - 1].expectedImprovement)
                    .toBeGreaterThanOrEqual(optimizations[i].expectedImprovement);
            }
        });
    });

    describe('configuration', () => {
        it('should respect disabled features', async () => {
            const disabledML = new MLEngine({
                enablePredictiveConflicts: false,
                enableAnomalyDetection: false,
                enableAutoOptimization: false
            });

            const op: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'key',
                payload: V.scalar('value'),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const predictions = await disabledML.predictConflicts(op, [op]);
            const anomaly = await disabledML.detectAnomalies(op, {});
            const optimizations = await disabledML.suggestOptimizations({});

            expect(predictions).toHaveLength(0);
            expect(anomaly.score).toBe(0);
            expect(optimizations).toHaveLength(0);
        });

        it('should use custom prediction threshold', async () => {
            const strictML = new MLEngine({
                predictionThreshold: 0.95
            });

            const op1: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'key',
                payload: V.scalar('value1'),
                clock: { wallTime: Date.now(), logical: 1, nodeId: 'node1' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const op2: CausalOperation = {
                id: 'op2',
                type: 'set',
                key: 'different:key',
                payload: V.scalar('value2'),
                clock: { wallTime: Date.now(), logical: 2, nodeId: 'node2' },
                deps: [],
                identity: 'test-identity',
                hash: ''
            };

            const predictions = await strictML.predictConflicts(op1, [op2]);

            // With high threshold, should filter out low-probability predictions
            expect(predictions.every(p => p.conflictProbability >= 0.95)).toBe(true);
        });
    });
});
