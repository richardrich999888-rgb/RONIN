/**
 * KAIRON Core - AVEG Security Tests
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { AVEGSecurity } from '../../src/aveg/aveg_security';

describe('AVEGSecurity', () => {
    let security: AVEGSecurity;

    beforeEach(async () => {
        security = new AVEGSecurity();
        await security.initialize();
    });

    test('should generate hardware-bound ID and public key', () => {
        const hwId = security.getHardwareId();
        const pubKey = security.getPublicKey();

        expect(hwId.length).toBe(32);
        expect(pubKey.length).toBe(32);
    });

    test('should sign and verify data', () => {
        const data = new Uint8Array([1, 2, 3, 4]);
        const sig = security.sign(data);

        expect(security.verify(data, sig)).toBe(true);

        const invalidData = new Uint8Array([1, 2, 3, 5]);
        expect(security.verify(invalidData, sig)).toBe(false);
    });

    test('should create signed timestamps', () => {
        const signedTs = security.signedTimestamp();
        expect(signedTs.timestamp).toBeGreaterThan(BigInt(0));
        expect(signedTs.signature.length).toBe(32);

        // Verify signature (timestamp is 8 bytes in DataView)
        const tsBuffer = new Uint8Array(8);
        const view = new DataView(tsBuffer.buffer);
        view.setBigUint64(0, signedTs.timestamp, true);

        expect(security.verify(tsBuffer, signedTs.signature)).toBe(true);
    });

    test('should maintain different keys for different hardware IDs', async () => {
        const sec1 = new AVEGSecurity();
        await sec1.initialize();

        const sec2 = new AVEGSecurity();
        await sec2.initialize();

        // High probability of different hardware IDs in simulation
        expect(sec1.getHardwareId()).not.toEqual(sec2.getHardwareId());
        expect(sec1.getPublicKey()).not.toEqual(sec2.getPublicKey());
    });

    test('sign empty buffer', () => {
        const sig = security.sign(new Uint8Array(0));
        expect(sig.length).toBe(32);
        expect(security.verify(new Uint8Array(0), sig)).toBe(true);
    });

    test('verify with tampered signature returns false', () => {
        const data = new Uint8Array([1, 2, 3]);
        const sig = security.sign(data);
        const tampered = new Uint8Array(sig);
        tampered[0] ^= 0xff;
        expect(security.verify(data, tampered)).toBe(false);
    });

    test('verify with wrong-length signature returns false', () => {
        const data = new Uint8Array([1, 2, 3]);
        const sig = security.sign(data);
        expect(security.verify(data, new Uint8Array(16))).toBe(false);
    });

    test('getCapabilities returns expected shape', () => {
        const caps = security.getCapabilities();
        expect(caps).toHaveProperty('hardwareBound');
        expect(caps).toHaveProperty('pqcEnabled');
        expect(caps).toHaveProperty('keyStrength');
        expect(caps.keyStrength).toBe(256);
    });

    test('double initialize does not throw', async () => {
        await security.initialize();
        await expect(security.initialize()).resolves.not.toThrow();
        expect(security.getPublicKey().length).toBe(32);
    });

    test('verify with external publicKey (same instance)', () => {
        const data = new Uint8Array([42]);
        const sig = security.sign(data);
        const pubKey = security.getPublicKey();
        expect(security.verify(data, sig, pubKey)).toBe(true);
    });
});
