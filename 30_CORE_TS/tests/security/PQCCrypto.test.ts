/**
 * KAIRON - Post-Quantum Cryptography Tests
 * Tests for real ML-KEM-768 and ML-DSA-65 implementations
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 */

import {
    KyberKeyExchange,
    DilithiumSignature,
    HybridEncryption,
    PQCConfig
} from '../../src/security/PQCCrypto';

describe('KyberKeyExchange (ML-KEM-768)', () => {
    describe('generateKeyPair', () => {
        it('should generate valid key pair with correct sizes', async () => {
            const keyPair = await KyberKeyExchange.generateKeyPair();

            expect(keyPair).toBeDefined();
            expect(keyPair.publicKey).toBeInstanceOf(Uint8Array);
            expect(keyPair.privateKey).toBeInstanceOf(Uint8Array);
            expect(keyPair.algorithm).toBe('ml-kem-768');

            // ML-KEM-768 key sizes
            expect(keyPair.publicKey.length).toBe(1184);
            expect(keyPair.privateKey.length).toBe(2400);
        });

        it('should generate unique key pairs each time', async () => {
            const keyPair1 = await KyberKeyExchange.generateKeyPair();
            const keyPair2 = await KyberKeyExchange.generateKeyPair();

            // Keys should be different
            expect(keyPair1.publicKey).not.toEqual(keyPair2.publicKey);
            expect(keyPair1.privateKey).not.toEqual(keyPair2.privateKey);
        });
    });

    describe('encapsulate/decapsulate', () => {
        it('should produce matching shared secrets', async () => {
            // Generate key pair
            const keyPair = await KyberKeyExchange.generateKeyPair();

            // Encapsulate (sender side)
            const { sharedSecret: senderSecret, ciphertext } =
                await KyberKeyExchange.encapsulate(keyPair.publicKey);

            // Decapsulate (receiver side)
            const receiverSecret =
                await KyberKeyExchange.decapsulate(ciphertext, keyPair.privateKey);

            // Both parties should have the same shared secret
            expect(senderSecret).toEqual(receiverSecret);
            expect(senderSecret.length).toBe(32); // 256-bit shared secret
        });

        it('should produce correct ciphertext size', async () => {
            const keyPair = await KyberKeyExchange.generateKeyPair();
            const { ciphertext } = await KyberKeyExchange.encapsulate(keyPair.publicKey);

            // ML-KEM-768 ciphertext size
            expect(ciphertext.length).toBe(1088);
        });

        it('should produce different shared secrets for different key pairs', async () => {
            const keyPair1 = await KyberKeyExchange.generateKeyPair();
            const keyPair2 = await KyberKeyExchange.generateKeyPair();

            const { sharedSecret: secret1 } =
                await KyberKeyExchange.encapsulate(keyPair1.publicKey);
            const { sharedSecret: secret2 } =
                await KyberKeyExchange.encapsulate(keyPair2.publicKey);

            expect(secret1).not.toEqual(secret2);
        });

        it('should work with multiple encapsulations on same public key', async () => {
            const keyPair = await KyberKeyExchange.generateKeyPair();

            // Multiple encapsulations
            const result1 = await KyberKeyExchange.encapsulate(keyPair.publicKey);
            const result2 = await KyberKeyExchange.encapsulate(keyPair.publicKey);

            // Each encapsulation produces different ciphertext and secret
            expect(result1.sharedSecret).not.toEqual(result2.sharedSecret);
            expect(result1.ciphertext).not.toEqual(result2.ciphertext);

            // But both can be decapsulated correctly
            const decap1 = await KyberKeyExchange.decapsulate(result1.ciphertext, keyPair.privateKey);
            const decap2 = await KyberKeyExchange.decapsulate(result2.ciphertext, keyPair.privateKey);

            expect(decap1).toEqual(result1.sharedSecret);
            expect(decap2).toEqual(result2.sharedSecret);
        });
    });
});

describe('DilithiumSignature (ML-DSA-65)', () => {
    describe('generateKeyPair', () => {
        it('should generate valid key pair with correct sizes', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();

            expect(keyPair).toBeDefined();
            expect(keyPair.publicKey).toBeInstanceOf(Uint8Array);
            expect(keyPair.privateKey).toBeInstanceOf(Uint8Array);
            expect(keyPair.algorithm).toBe('ml-dsa-65');

            // ML-DSA-65 key sizes
            expect(keyPair.publicKey.length).toBe(1952);
            expect(keyPair.privateKey.length).toBe(4032);
        });

        it('should generate unique key pairs each time', async () => {
            const keyPair1 = await DilithiumSignature.generateKeyPair();
            const keyPair2 = await DilithiumSignature.generateKeyPair();

            expect(keyPair1.publicKey).not.toEqual(keyPair2.publicKey);
            expect(keyPair1.privateKey).not.toEqual(keyPair2.privateKey);
        });
    });

    describe('sign', () => {
        it('should produce valid signature', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();
            const message = new TextEncoder().encode('Hello, Post-Quantum World!');

            const signature = await DilithiumSignature.sign(message, keyPair.privateKey);

            expect(signature).toBeInstanceOf(Uint8Array);
            // ML-DSA-65 signature size (approximately 3309 bytes)
            expect(signature.length).toBeGreaterThan(3000);
            expect(signature.length).toBeLessThan(3500);
        });

        it('should produce different signatures for different messages', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();
            const message1 = new TextEncoder().encode('Message 1');
            const message2 = new TextEncoder().encode('Message 2');

            const signature1 = await DilithiumSignature.sign(message1, keyPair.privateKey);
            const signature2 = await DilithiumSignature.sign(message2, keyPair.privateKey);

            expect(signature1).not.toEqual(signature2);
        });
    });

    describe('verify', () => {
        it('should verify valid signature', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();
            const message = new TextEncoder().encode('Authentic message');

            const signature = await DilithiumSignature.sign(message, keyPair.privateKey);
            const isValid = await DilithiumSignature.verify(
                message, signature, keyPair.publicKey
            );

            expect(isValid).toBe(true);
        });

        it('should reject tampered message', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();
            const originalMessage = new TextEncoder().encode('Original message');
            const tamperedMessage = new TextEncoder().encode('Tampered message');

            const signature = await DilithiumSignature.sign(originalMessage, keyPair.privateKey);
            const isValid = await DilithiumSignature.verify(
                tamperedMessage, signature, keyPair.publicKey
            );

            expect(isValid).toBe(false);
        });

        it('should reject wrong public key', async () => {
            const keyPair1 = await DilithiumSignature.generateKeyPair();
            const keyPair2 = await DilithiumSignature.generateKeyPair();
            const message = new TextEncoder().encode('Test message');

            const signature = await DilithiumSignature.sign(message, keyPair1.privateKey);
            const isValid = await DilithiumSignature.verify(
                message, signature, keyPair2.publicKey
            );

            expect(isValid).toBe(false);
        });

        it('should reject corrupted signature', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();
            const message = new TextEncoder().encode('Test message');

            const signature = await DilithiumSignature.sign(message, keyPair.privateKey);

            // Corrupt the signature
            const corruptedSignature = new Uint8Array(signature);
            corruptedSignature[0] ^= 0xFF;
            corruptedSignature[100] ^= 0xFF;

            const isValid = await DilithiumSignature.verify(
                message, corruptedSignature, keyPair.publicKey
            );

            expect(isValid).toBe(false);
        });
    });

    describe('sign/verify round-trip', () => {
        it('should work with empty message', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();
            const emptyMessage = new Uint8Array(0);

            const signature = await DilithiumSignature.sign(emptyMessage, keyPair.privateKey);
            const isValid = await DilithiumSignature.verify(
                emptyMessage, signature, keyPair.publicKey
            );

            expect(isValid).toBe(true);
        });

        it('should work with large message', async () => {
            const keyPair = await DilithiumSignature.generateKeyPair();
            const largeMessage = new Uint8Array(64 * 1024); // 64KB (max for crypto.getRandomValues)
            crypto.getRandomValues(largeMessage);

            const signature = await DilithiumSignature.sign(largeMessage, keyPair.privateKey);
            const isValid = await DilithiumSignature.verify(
                largeMessage, signature, keyPair.publicKey
            );

            expect(isValid).toBe(true);
        });
    });
});

describe('Integration', () => {
    it('should combine ML-KEM for key exchange and ML-DSA for signing', async () => {
        // Alice generates both key pairs
        const aliceKem = await KyberKeyExchange.generateKeyPair();
        const aliceDsa = await DilithiumSignature.generateKeyPair();

        // Bob generates key pairs
        const bobKem = await KyberKeyExchange.generateKeyPair();
        const bobDsa = await DilithiumSignature.generateKeyPair();

        // Bob encapsulates to Alice's KEM public key
        const { sharedSecret, ciphertext } =
            await KyberKeyExchange.encapsulate(aliceKem.publicKey);

        // Bob signs the ciphertext to prove authenticity
        const signature = await DilithiumSignature.sign(ciphertext, bobDsa.privateKey);

        // Alice verifies Bob's signature
        const isAuthentic = await DilithiumSignature.verify(
            ciphertext, signature, bobDsa.publicKey
        );
        expect(isAuthentic).toBe(true);

        // Alice decapsulates to get the same shared secret
        const aliceSecret = await KyberKeyExchange.decapsulate(
            ciphertext, aliceKem.privateKey
        );

        // Both parties now have the same shared secret for symmetric encryption
        expect(aliceSecret).toEqual(sharedSecret);
    });
});
