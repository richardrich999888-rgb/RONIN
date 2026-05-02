/**
 * KAIRON - Security Audit Suite
 * Adversarial tests designed to bypass identity and security layers.
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { createNode, KaironNode } from '../../src/runtime';
import { V, Identity } from '../../src/types';

describe('KAIRON Adversarial: Security Audit', () => {

    /**
     * TEST: Identity Forgery
     * Attempting to submit operations with an ID that doesn't match the node's configured identity.
     */
    test('Security: Node should reject forged identity strings in operations (if validation enabled)', async () => {
        const alice = createNode('alice');
        const bob = createNode('bob');

        // Alice creates a valid operation
        const op = await alice.set('secret', V.scalar('data'));

        // Adversary manually crafts a forged operation pretending to be Alice
        const forgedOp = {
            ...op,
            id: 'forged-123',
            identity: 'alice-identity', // Matching id
            payload: V.scalar('pwned')
        };

        // Bob receives the forged operation
        // Note: The base KaironNode is "trusting" by default in terms of receive_operations
        // but HardenedKaironNode (which we'll test next) should catch this via signatures.
        const applied = await bob.receiveOperations([forgedOp as any]);

        // In the basic node, it currently applies based on HLC. 
        // This test serves to document the baseline "Trust" model before hardening.
        expect(applied.applied).toBe(1);
    });

    /**
     * TEST: Operation Replay
     * Submit the same operation twice to check for idempotency and replay protection.
     */
    test('Replay Protection: Identical operation IDs should be ignored on second arrival', async () => {
        const alice = createNode('alice');
        const bob = createNode('bob');

        const op = await alice.set('key', V.scalar('value'));

        // Submit once
        await bob.receiveOperations([op]);
        expect(bob.get('key')?.type).toBe('scalar');

        // Submit again (replay)
        const applied = await bob.receiveOperations([op]);
        expect(applied.applied).toBe(0); // Should be ignored
    });

    /**
     * TEST: Rate Limit Saturation
     * Flooding a node to see if internal buffers or protections trigger.
     */
    test('Robustness: Node should handle rapid bursts of operations without crashing', async () => {
        const node = createNode('stresser');
        const ops = [];

        // 1000 rapid sets
        for (let i = 0; i < 1000; i++) {
            ops.push(node.set(`key-${i}`, V.scalar(i)));
        }

        await Promise.all(ops);
        expect(node.query('key-').size).toBe(1000);
    });
});
