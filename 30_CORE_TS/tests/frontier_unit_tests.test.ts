/**
 * KAIRON - Frontier Unit Tests
 * Rigorous verification of post-classical modules
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { ChronoLattice } from '../src/temporal/ChronoLattice';
import { NeuromorphicPulsedLattice } from '../src/hardware/NeuromorphicPulsedLattice';
import { QuantumEntropyLog } from '../src/temporal/QuantumEntropyLog';
import { BCIInterlink } from '../src/enforcement/BCIInterlink';

describe('KAIRON Frontier Modules', () => {
    let lattice: ChronoLattice;

    beforeEach(async () => {
        lattice = new ChronoLattice();
        await lattice.init();
    });

    describe('NeuromorphicPulsedLattice', () => {
        it('should accumulate potential and fire reconcile when threshold is breached', async () => {
            const neuro = new NeuromorphicPulsedLattice(lattice);
            const op = { id: 'op1', key: 'test', type: 'set', payload: 'val', clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' }, deps: [], hash: 'h1', identity: 'id1' };

            // Pulse 1: 0.5 (threshold 0.85)
            const fired1 = await neuro.pulse(op as any, 0.5);
            expect(fired1).toBe(false);
            expect(neuro.getGlobalExcitation()).toBe(0.5);

            // Pulse 2: 0.5 (total 1.0 > 0.85)
            const fired2 = await neuro.pulse(op as any, 0.5);
            expect(fired2).toBe(true);
            expect(neuro.getGlobalExcitation()).toBe(0); // Should reset after fire
        });

        it('should maintain pulse history for temporal auditing', async () => {
            const neuro = new NeuromorphicPulsedLattice(lattice);
            const op = { id: 'op1', key: 'test', type: 'set', payload: 'val', clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' }, deps: [], hash: 'h1', identity: 'id1' };

            await neuro.pulse(op as any, 0.1);
            await neuro.pulse(op as any, 0.1);

            expect(neuro.getPulseHistory().length).toBe(2);
            expect(neuro.getPulseHistory()[0].magnitude).toBe(0.1);
        });
    });

    describe('QuantumEntropyLog', () => {
        it('should make a non-deterministic choice from available options', async () => {
            const quantum = new QuantumEntropyLog();
            const options = ['A', 'B', 'C'];

            const choice = await quantum.makeSovereignChoice(options, 'test_context');
            expect(options).toContain(choice);
            expect(quantum.getHistory().length).toBe(1);
        });

        it('should generate a verifiable entropy signature', async () => {
            const quantum = new QuantumEntropyLog();
            const choice = await quantum.makeSovereignChoice(['A'], 'test');
            const choiceId = quantum.getHistory()[0].choiceId;

            expect(quantum.verifyChoice(choiceId)).toBe(true);
            expect(quantum.verifyChoice('fake_id')).toBe(false);
        });
    });

    describe('BCIInterlink', () => {
        const identity = { id: 'user1', publicKey: 'pk1', claims: new Map() };

        it('should register and verify a neural command pattern', () => {
            const bci = new BCIInterlink();
            const pattern = { patternId: 'p1', thoughtSignature: 'hash1', intent: 'SET' as const, confidence: 0.98 };

            bci.registerPattern(identity as any, pattern);

            const valid = bci.verifyNeuralCommand(identity as any, { patternId: 'p1', intent: 'SET', confidence: 0.98 });
            const invalidConfidence = bci.verifyNeuralCommand(identity as any, { patternId: 'p1', intent: 'SET', confidence: 0.90 });
            const invalidIntent = bci.verifyNeuralCommand(identity as any, { patternId: 'p1', intent: 'DELETE', confidence: 0.98 });

            expect(valid).toBe(true);
            expect(invalidConfidence).toBe(false);
            expect(invalidIntent).toBe(false);
        });
    });
});
