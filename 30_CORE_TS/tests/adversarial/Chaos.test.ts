/**
 * KAIRON - Chaos Engineering Suite
 * Adversarial tests designed to break causality and convergence.
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { createNode, createConnectedNodes, InMemoryPeer } from '../../src/runtime';
import { V, compareHLC, createHLC } from '../../src/types';

describe('KAIRON Adversarial: Chaos Engineering', () => {

    /**
     * TEST: Partial Sync Interruption
     * Simulates a network failure in the middle of a large batch of operations.
     */
    test('Atomicity of Sync: Node should recover from partial receive-operations failure', async () => {
        const alice = createNode('alice');
        const bob = createNode('bob');

        // 1. Generate 100 operations on Alice
        const ops = [];
        for (let i = 0; i < 100; i++) {
            ops.push(await alice.set(`key-${i}`, V.scalar(i)));
        }

        // 2. Create a "Evil Peer" that disconnects halfway
        let callCount = 0;
        const partialPeer = {
            nodeId: 'alice',
            getClock: async () => alice.getClock(),
            getChanges: async (since: any) => {
                callCount++;
                const changes = alice.getChanges(since);
                if (callCount > 0) {
                    // Return only half the changes to simulate a broken pipe/interruption
                    return changes.slice(0, 50);
                }
                return changes;
            },
            sync: async (remoteOps: any) => {
                return bob.receiveOperations(remoteOps);
            }
        };

        // 3. Bob attempts to connect to the flaky peer
        await bob.connect(partialPeer as any).catch(() => { });

        // 4. Bob should have exactly 50 operations, and his clock should be correct for those 50
        const bobKeys = bob.query('key-');
        expect(bobKeys.size).toBe(50);

        // 5. Normal Alice peer connects to Bob to "heal" the state
        const alicePeer = new InMemoryPeer(alice);
        console.log(`Debug: Bob clock: ${JSON.stringify(bob.getClock())}`);
        console.log(`Debug: Alice clock: ${JSON.stringify(alice.getClock())}`);

        const changesForBob = await alicePeer.getChanges(bob.getClock());
        console.log(`Debug: Changes for Bob: ${changesForBob.length}`);

        await bob.connect(alicePeer);

        // 6. Bob should now have all 100 operations
        const finalKeys = bob.query('key-');
        console.log(`Debug: Bob keys after heal: ${finalKeys.size}`);
        if (finalKeys.size !== 100) {
            console.log(`Debug: Bob missing keys: ${100 - finalKeys.size}`);
            // Let's see what keys Bob has
            const keys = Array.from(finalKeys.keys()).sort();
            console.log(`Debug: First key: ${keys[0]}, Last key: ${keys[keys.length - 1]}`);
        }
        expect(finalKeys.size).toBe(100);
        expect((bob.get('key-99') as any).value).toBe(99);
    });

    /**
     * TEST: Extreme Clock Skew
     * Tests resilience against nodes with clocks far in the future or past.
     */
    test('Resilience: Extreme future clock skew should not permanently block convergence', async () => {
        const alice = createNode('alice');
        const bob = createNode('bob');

        // 1. Alice performs normal work
        await alice.set('valid', V.scalar('true'));

        // 2. Bob has a clock from the future (2035)
        const futureTime = new Date('2035-01-01').getTime();
        const futureClock = { wallTime: futureTime, logical: 100, nodeId: 'bob' };

        // Internal clock manipulation (adversarial move)
        (bob as any).store.log.clock = futureClock;

        await bob.set('future-key', V.scalar('from-2035'));

        // 3. Sync
        await alice.connect(new InMemoryPeer(bob));

        // 4. Alice should have the future key, and her clock should have jumped forward
        expect(alice.get('future-key')).toBeDefined();
        expect(alice.getClock().wallTime).toBeGreaterThanOrEqual(futureTime);

        // 5. Alice performs a new operation; it should be > Bob's future clock
        const op = await alice.set('new-key', V.scalar('latest'));
        expect(compareHLC(op.clock, futureClock)).toBe(1);
    });

    /**
     * TEST: Rapid Partition Cycling
     * Flapping connection between nodes while mutations occur.
     */
    test('Convergence: Consistency under rapid network flapping', async () => {
        const nodes = createConnectedNodes(3);
        const [n1, n2, n3] = nodes;

        // 1. Start flapping
        for (let i = 0; i < 10; i++) {
            // Concurrent writes
            await n1.set(`k1-${i}`, V.scalar(i));
            await n2.set(`k2-${i}`, V.scalar(i));
            await n3.set(`k3-${i}`, V.scalar(i));

            // Randomly sync subsets
            if (i % 2 === 0) await n1.connect(new InMemoryPeer(n2));
            if (i % 3 === 0) await n2.connect(new InMemoryPeer(n3));
            if (i % 5 === 0) await n3.connect(new InMemoryPeer(n1));
        }

        // 2. Final settlement sync
        await n1.connect(new InMemoryPeer(n2));
        await n2.connect(new InMemoryPeer(n3));
        await n3.connect(new InMemoryPeer(n1));
        await n1.connect(new InMemoryPeer(n2)); // Double pass for multi-hop convergence

        // 3. All nodes must have same state size
        const size1 = n1.query('').size;
        const size2 = n2.query('').size;
        const size3 = n3.query('').size;

        expect(size1).toBe(30); // 10 from each node
        expect(size1).toBe(size2);
        expect(size2).toBe(size3);

        // 4. Spot check a value
        expect((n1.get('k1-9') as any).value).toBe(9);
        expect((n3.get('k1-9') as any).value).toBe(9);
    });
});
