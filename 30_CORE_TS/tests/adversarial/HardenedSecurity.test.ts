/**
 * KAIRON - Hardened Security Adversarial Suite
 * Proving bypasses in the hardened layer.
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { HardenedKaironNode } from '../../src/runtime/HardenedKaironNode';
import { V } from '../../src/types';
import { OperationSigner } from '../../src/security/OperationSigner';

describe('KAIRON Adversarial: Hardened Security Bypass', () => {

    /**
     * TEST: Signature Bypass (Forgery)
     * Demonstrates that the current HardenedKaironNode accepts operations even if they are not signed,
     * or if they are signed with an invalid signature, because it missing the verification call.
     */
    test('Security Vulnerability: HardenedNode should reject unsigned/forged operations from remote', async () => {
        // 1. Setup Alice (Hardened) and Bob (Hardened) with different secrets
        const alice = new HardenedKaironNode({
            nodeId: 'alice',
            identity: { id: 'alice-id', publicKey: 'alice-pk', claims: new Map() },
            enableSigning: true,
            signingSecret: 'alice-secret-key',
            enableProofs: false,
            enableSelfHealing: false,
            enableMDCR: false,
            enableML: false,
            enableRateLimiting: false
        });

        const bob = new HardenedKaironNode({
            nodeId: 'bob',
            identity: { id: 'bob-id', publicKey: 'bob-pk', claims: new Map() },
            enableSigning: true,
            signingSecret: 'bob-secret-key', // Different secret!
            enableProofs: false,
            enableSelfHealing: false,
            enableMDCR: false,
            enableML: false,
            enableRateLimiting: false
        });

        // 2. Alice creates a valid signed operation
        const { operation: aliceOp } = await alice.set('key', V.scalar('alice-data'));

        // 3. ADVERSARY: Create a fake operation pretending to be Alice but with MALICIOUS data
        // and NO valid signature (or just a fake one).
        const forgedOp = {
            ...aliceOp,
            id: 'forged-id-666',
            payload: V.scalar('MALICIOUS_FORGED_DATA'),
            signature: 'fake-signature-123',
            signerId: 'alice'
        };

        // 4. Bob receives the forged operation
        // EXPECTATION: Bob should reject this because the signature matches neither his nor is it verifiable.
        // ACTUAL: Bob throws a Security verification failed error.
        await expect(bob.receiveOperations([forgedOp as any]))
            .rejects.toThrow('Security verification failed');
    });

    /**
     * TEST: Rate Limit Bypass
     * Testing if rapid parallel calls can bypass the RateLimiter.
     */
    test('Security: RateLimiter should block rapid bursts across parallel calls', async () => {
        const node = new HardenedKaironNode({
            nodeId: 'limited',
            identity: { id: 'user', publicKey: 'pk', claims: new Map() },
            enableRateLimiting: true,
            maxOperationsPerSecond: 5,
            maxOperationsPerMinute: 60,
            enableSigning: false,
            enableProofs: false,
            enableSelfHealing: false,
            enableMDCR: false,
            enableML: false
        });

        const promises = [];
        for (let i = 0; i < 10; i++) {
            promises.push(node.set(`k-${i}`, V.scalar(i)).catch(e => e));
        }

        const results = await Promise.all(promises);
        const failures = results.filter(r => r instanceof Error && r.message.includes('Rate limit exceeded'));

        expect(failures.length).toBeGreaterThan(0);
    });
});
