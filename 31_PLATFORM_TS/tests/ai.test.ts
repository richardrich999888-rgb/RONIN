/**
 * KAIRON Platform - AI Features Tests
 * Comprehensive tests for AI-powered features
 */

import { ConflictPredictor } from '../src/ai/conflict_predictor';
import { SmartMerge } from '../src/ai/smart_merge';
import { Value, HLC } from '@kairon/core';

describe('ConflictPredictor', () => {
    let predictor: ConflictPredictor;

    beforeEach(() => {
        predictor = new ConflictPredictor();
    });

    describe('predictConflicts', () => {
        it('should predict potential conflicts', async () => {
            const operations = [
                { key: 'user:1', value: { type: 'scalar', value: 'test' } as Value, clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' } },
                { key: 'user:2', value: { type: 'map', entries: new Map() } as Value, clock: { wallTime: Date.now(), logical: 0, nodeId: 'node2' } },
            ];

            const predictions = await predictor.predictConflicts(operations);

            expect(predictions.length).toBeGreaterThan(0);
            expect(predictions.every(p => p.probability >= 0 && p.probability <= 1)).toBe(true);
        });

        it('should suggest merge strategy', async () => {
            const conflict = {
                key: 'user:1',
                local: { type: 'scalar', value: 'local' } as Value,
                remote: { type: 'scalar', value: 'remote' } as Value,
                localClock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                remoteClock: { wallTime: Date.now() - 1000, logical: 0, nodeId: 'node2' },
            };

            const strategy = await predictor.suggestMergeStrategy(conflict);
            expect(['lww', 'merge', 'custom']).toContain(strategy);
        });
    });

    describe('learnFromResolution', () => {
        it('should learn from conflict resolution', async () => {
            const conflict = {
                key: 'user:1',
                local: { type: 'scalar', value: 'local' } as Value,
                remote: { type: 'scalar', value: 'remote' } as Value,
                localClock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                remoteClock: { wallTime: Date.now(), logical: 0, nodeId: 'node2' },
            };

            const resolution = {
                key: 'user:1',
                resolved: { type: 'scalar', value: 'merged' } as Value,
                strategy: 'merge',
            };

            await predictor.learnFromResolution(conflict, resolution);

            const history = predictor.getConflictHistory('user:1');
            expect(history.length).toBe(1);
        });
    });
});

describe('SmartMerge', () => {
    let predictor: ConflictPredictor;
    let smartMerge: SmartMerge;

    beforeEach(() => {
        predictor = new ConflictPredictor();
        smartMerge = new SmartMerge(predictor);
    });

    describe('smartMerge', () => {
        it('should merge scalar values', async () => {
            const context = {
                key: 'user:1',
                local: { type: 'scalar', value: 'local' } as Value,
                remote: { type: 'scalar', value: 'remote' } as Value,
                localClock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                remoteClock: { wallTime: Date.now() - 1000, logical: 0, nodeId: 'node2' },
            };

            const merged = await smartMerge.smartMerge(context);
            expect(merged).toBeDefined();
        });

        it('should merge map values', async () => {
            const localMap = new Map<string, Value>();
            localMap.set('field1', { type: 'scalar', value: 'value1' } as Value);

            const remoteMap = new Map<string, Value>();
            remoteMap.set('field2', { type: 'scalar', value: 'value2' } as Value);

            const context = {
                key: 'user:1',
                local: { type: 'map', entries: localMap } as Value,
                remote: { type: 'map', entries: remoteMap } as Value,
                localClock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                remoteClock: { wallTime: Date.now(), logical: 0, nodeId: 'node2' },
            };

            const merged = await smartMerge.smartMerge(context);
            expect(merged.type).toBe('map');
        });

        it('should merge list values', async () => {
            const context = {
                key: 'user:1',
                local: { type: 'list', elements: [{ type: 'scalar', value: 'item1' } as Value] } as Value,
                remote: { type: 'list', elements: [{ type: 'scalar', value: 'item2' } as Value] } as Value,
                localClock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                remoteClock: { wallTime: Date.now(), logical: 0, nodeId: 'node2' },
            };

            const merged = await smartMerge.smartMerge(context);
            expect(merged.type).toBe('list');
            if (merged.type === 'list') {
                expect(merged.elements.length).toBeGreaterThan(0);
            }
        });
    });
});

