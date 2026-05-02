// using jest globals
import { AuthenticatedHLCService, MockPQCProvider } from '../../src/crypto/authenticated-hlc';

describe('PQC-Authenticated HLC Protocol', () => {
    const crypto = new MockPQCProvider();

    describe('Signature Generation & Verification', () => {
        it('should generate valid PQC signature', async () => {
            const keyPair = await crypto.generateKeyPair('ML-DSA-65');
            const service = new AuthenticatedHLCService(
                'node-1',
                { pqc: keyPair, keyId: 'k1' },
                crypto,
                { enableBatching: false }
            );

            const authHlc = await service.now();
            expect(authHlc.signature).toBeDefined();
            expect(authHlc.signerKeyId).toBe('k1');

            const isValid = await service.verify(authHlc, keyPair.publicKey);
            expect(isValid.valid).toBe(true);
        });

        it('should fail verification with wrong key', async () => {
            const keyPair1 = await crypto.generateKeyPair('ML-DSA-65');
            const keyPair2 = await crypto.generateKeyPair('ML-DSA-65');

            const service = new AuthenticatedHLCService(
                'node-1',
                { pqc: keyPair1, keyId: 'k1' },
                crypto,
                { enableBatching: false }
            );

            const authHlc = await service.now();

            // Verify with wrong public key
            const isValid = await service.verify(authHlc, keyPair2.publicKey);
            expect(isValid.valid).toBe(false);
        });
    });

    describe('Batching Optimization', () => {
        it('should produce batched signatures', async () => {
            const keyPair = await crypto.generateKeyPair('ML-DSA-65');
            const service = new AuthenticatedHLCService(
                'node-1',
                { pqc: keyPair, keyId: 'k1' },
                crypto,
                { enableBatching: true, batchSize: 2 } // Small batch size
            );

            // Trigger batch
            const p1 = service.now();
            const p2 = service.now();

            const [h1, h2] = await Promise.all([p1, p2]);

            expect(h1.batchMeta).toBeDefined();
            expect(h2.batchMeta).toBeDefined();
            expect(h1.batchMeta?.root).toEqual(h2.batchMeta?.root); // Same batch root
        });
    });
});
