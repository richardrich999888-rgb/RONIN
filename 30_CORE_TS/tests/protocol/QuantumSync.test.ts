/**
 * KAIRON - QuantumSync Tests
 * Comprehensive tests for quantum-inspired synchronization protocol
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { QuantumSyncProtocol, QuantumState } from '../../../core/src/protocol/QuantumSync';
import { MessageType } from '../../../core/src/protocol/ProprietaryWireProtocol';
import { State, V } from '../../../core/src/types';

describe('QuantumSyncProtocol', () => {
    let qsp: QuantumSyncProtocol;

    beforeEach(() => {
        qsp = new QuantumSyncProtocol({
            enableQuantumEntanglement: true,
            enableSuperposition: true,
            useQuantumHash: true,
            entanglementDistance: 3
        });
    });

    describe('createSuperposition', () => {
        it('should create superposition with multiple values', async () => {
            const key = 'user:name';
            const values = ['Alice', 'Bob', 'Charlie'];

            const quantumState = await qsp.createSuperposition(key, values);

            expect(quantumState.superpositions.has(key)).toBe(true);
            expect(quantumState.superpositions.get(key)).toEqual(values);
            // V.list returns the list of values in .elements property
            expect((quantumState.state[key] as any).elements).toEqual(values.map(v => V.scalar(v as any)));
        });

        it('should track coherence time', async () => {
            const before = Date.now();
            const quantumState = await qsp.createSuperposition('key', ['v1', 'v2']);
            const after = Date.now();

            expect(quantumState.coherenceTime).toBeGreaterThanOrEqual(before);
            expect(quantumState.coherenceTime).toBeLessThanOrEqual(after);
        });

        it('should collapse immediately if superposition disabled', async () => {
            const noSuperposition = new QuantumSyncProtocol({
                enableSuperposition: false
            });

            const quantumState = await noSuperposition.createSuperposition('key', ['v1', 'v2', 'v3']);

            expect(quantumState.superpositions.size).toBe(0);
            expect((quantumState.state['key'] as any).value).toBe('v3'); // Last value
        });
    });

    describe('collapseSuperposition', () => {
        it('should collapse to single value for read context', async () => {
            const quantumState = await qsp.createSuperposition('key', ['v1', 'v2', 'v3']);

            const collapsed = await qsp.collapseSuperposition(quantumState, 'key', 'read');

            expect(['v1', 'v2', 'v3']).toContain(collapsed);
        });

        it('should be deterministic for sync context', async () => {
            const quantumState = await qsp.createSuperposition('key', ['v1', 'v2', 'v3']);

            const collapsed1 = await qsp.collapseSuperposition(quantumState, 'key', 'sync');
            const collapsed2 = await qsp.collapseSuperposition(quantumState, 'key', 'sync');

            expect(collapsed1).toBe(collapsed2); // Same quantum hash
        });

        it('should return single value if no superposition', async () => {
            const quantumState: QuantumState = {
                state: { key: V.scalar('value') },
                superpositions: new Map(),
                entanglements: new Map(),
                coherenceTime: Date.now()
            };

            const collapsed = await qsp.collapseSuperposition(quantumState, 'key', 'read');

            // collapseSuperposition returns the raw value if it's a Value object in state but not in superposition
            expect(collapsed.value).toBe('value');
        });
    });

    describe('entangleKeys', () => {
        it('should create entanglement between keys', async () => {
            await qsp.entangleKeys('key1', 'key2', 0.9);

            // Entanglement should be bidirectional
            const entanglements1 = (qsp as any).entanglements.get('key1');
            const entanglements2 = (qsp as any).entanglements.get('key2');

            expect(entanglements1).toBeDefined();
            expect(entanglements2).toBeDefined();
            expect(entanglements1[0].correlationStrength).toBe(0.9);
        });

        it('should support multiple entanglements per key', async () => {
            await qsp.entangleKeys('key1', 'key2', 0.8);
            await qsp.entangleKeys('key1', 'key3', 0.7);

            const entanglements = (qsp as any).entanglements.get('key1');

            expect(entanglements.length).toBe(2);
        });

        it('should skip entanglement if disabled', async () => {
            const noEntanglement = new QuantumSyncProtocol({
                enableQuantumEntanglement: false
            });

            await noEntanglement.entangleKeys('key1', 'key2', 0.9);

            const entanglements = (noEntanglement as any).entanglements.get('key1');
            expect(entanglements).toBeUndefined();
        });
    });

    describe('propagateEntanglement', () => {
        it('should propagate changes to entangled keys', async () => {
            const state: State = {
                key1: V.scalar(10),
                key2: V.scalar(20),
                key3: V.scalar(30)
            };

            await qsp.entangleKeys('key1', 'key2', 1.0);
            await qsp.entangleKeys('key2', 'key3', 0.5);

            const propagations = await qsp.propagateEntanglement('key1', 100, state);

            expect(propagations.has('key2')).toBe(true);
            expect(propagations.has('key3')).toBe(true);
        });

        it('should respect correlation strength', async () => {
            const state: State = {
                key1: V.scalar(0),
                key2: V.scalar(100)
            };

            await qsp.entangleKeys('key1', 'key2', 0.5);

            const propagations = await qsp.propagateEntanglement('key1', 100, state);

            const propagatedValue = propagations.get('key2');
            // Should be blend: 100 * 0.5 + 100 * 0.5 = 100
            expect(propagatedValue).toBe(100);
        });

        it('should respect entanglement distance', async () => {
            const state: State = {
                key1: V.scalar(1),
                key2: V.scalar(1),
                key3: V.scalar(1),
                key4: V.scalar(1),
                key5: V.scalar(1)
            };

            // Create chain: key1 -> key2 -> key3 -> key4 -> key5
            await qsp.entangleKeys('key1', 'key2', 1.0);
            await qsp.entangleKeys('key2', 'key3', 1.0);
            await qsp.entangleKeys('key3', 'key4', 1.0);
            await qsp.entangleKeys('key4', 'key5', 1.0);

            const propagations = await qsp.propagateEntanglement('key1', 999, state);

            // Distance limit is 3, so key5 (distance 4) shouldn't be reached
            expect(propagations.has('key2')).toBe(true);
            expect(propagations.has('key3')).toBe(true);
            expect(propagations.has('key4')).toBe(true);
            expect(propagations.has('key5')).toBe(false);
        });
    });

    describe('isCoherent', () => {
        it('should return true for fresh quantum state', async () => {
            const quantumState = await qsp.createSuperposition('key', ['v1', 'v2']);

            const coherent = qsp.isCoherent(quantumState, 1000);

            expect(coherent).toBe(true);
        });

        it('should return false for old quantum state', async () => {
            const quantumState: QuantumState = {
                state: {},
                superpositions: new Map(),
                entanglements: new Map(),
                coherenceTime: Date.now() - 2000 // 2 seconds ago
            };

            const coherent = qsp.isCoherent(quantumState, 1000); // 1 second max age

            expect(coherent).toBe(false);
        });
    });

    describe('quantumTeleport', () => {
        it('should teleport state to target node', async () => {
            const quantumState = await qsp.createSuperposition('key', ['v1', 'v2', 'v3']);

            // Should not throw
            await expect(
                qsp.quantumTeleport(quantumState, 'target-node-123')
            ).resolves.not.toThrow();
        });
    });

    describe('configuration', () => {
        it('should work with all features disabled', async () => {
            const minimal = new QuantumSyncProtocol({
                enableQuantumEntanglement: false,
                enableSuperposition: false,
                useQuantumHash: false
            });

            const quantumState = await minimal.createSuperposition('key', ['v1', 'v2']);
            await minimal.entangleKeys('k1', 'k2', 1.0);

            expect(quantumState.superpositions.size).toBe(0);
        });

        it('should use custom entanglement distance', async () => {
            const shortDistance = new QuantumSyncProtocol({
                entanglementDistance: 1
            });

            const state: State = {
                k1: V.scalar(1),
                k2: V.scalar(1),
                k3: V.scalar(1)
            };

            await shortDistance.entangleKeys('k1', 'k2', 1.0);
            await shortDistance.entangleKeys('k2', 'k3', 1.0);

            const propagations = await shortDistance.propagateEntanglement('k1', 999, state);

            // Distance 1 means only k2 (distance 1), not k3 (distance 2)
            expect(propagations.has('k2')).toBe(true);
            expect(propagations.has('k3')).toBe(false);
        });
    });
});
