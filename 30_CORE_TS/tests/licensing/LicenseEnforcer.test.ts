/**
 * KAIRON - LicenseEnforcer Tests
 * Comprehensive tests for license enforcement system
 */

import { LicenseEnforcer, LicenseKey, LicenseViolation } from '../../../core/src/licensing/LicenseEnforcer';

describe('LicenseEnforcer', () => {
    let enforcer: LicenseEnforcer;

    beforeEach(() => {
        enforcer = LicenseEnforcer.getInstance();
    });

    describe('validateLicense', () => {
        it('should accept valid license with correct hardware fingerprint', async () => {
            // Get current hardware fingerprint
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            const validLicense: LicenseKey = {
                key: 'test-key',
                type: 'enterprise',
                expiresAt: Date.now() + 86400000, // 1 day from now
                features: ['gpu_acceleration', 'cloud_sync'],
                hardwareFingerprint: fingerprint
            };

            const encoded = Buffer.from(JSON.stringify(validLicense)).toString('base64');

            const result = await enforcer.validateLicense(encoded);

            expect(result.valid).toBe(true);
            expect(result.features).toContain('gpu_acceleration');
            expect(result.features).toContain('cloud_sync');
        });

        it('should reject license with wrong hardware fingerprint', async () => {
            const invalidLicense: LicenseKey = {
                key: 'test-key',
                type: 'enterprise',
                expiresAt: Date.now() + 86400000,
                features: ['gpu_acceleration'],
                hardwareFingerprint: 'wrong-fingerprint-12345'
            };

            const encoded = Buffer.from(JSON.stringify(invalidLicense)).toString('base64');

            const result = await enforcer.validateLicense(encoded);

            expect(result.valid).toBe(false);
            expect(result.message).toContain('different hardware');
        });

        it('should reject expired license', async () => {
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            const expiredLicense: LicenseKey = {
               key: 'test-key',
                type: 'trial',
                expiresAt: Date.now() - 86400000, // 1 day ago
                features: [],
                hardwareFingerprint: fingerprint
            };

            const encoded = Buffer.from(JSON.stringify(expiredLicense)).toString('base64');

            const result = await enforcer.validateLicense(encoded);

            expect(result.valid).toBe(false);
            expect(result.message).toContain('expired');
        });

        it('should reject malformed license', async () => {
            const result = await enforcer.validateLicense('not-a-valid-base64-license');

            expect(result.valid).toBe(false);
        });
    });

    describe('isFeatureEnabled', () => {
        it('should return true for enabled features', async () => {
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            const license: LicenseKey = {
                key: 'test-key',
                type: 'enterprise',
                expiresAt: Date.now() + 86400000,
                features: ['gpu_acceleration', 'quantum_sync'],
                hardwareFingerprint: fingerprint
            };

            const encoded = Buffer.from(JSON.stringify(license)).toString('base64');
            await enforcer.validateLicense(encoded);

            expect(enforcer.isFeatureEnabled('gpu_acceleration')).toBe(true);
            expect(enforcer.isFeatureEnabled('quantum_sync')).toBe(true);
        });

        it('should return false for disabled features', async () => {
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            const license: LicenseKey = {
                key: 'test-key',
                type: 'open_source',
                expiresAt: Date.now() + 86400000,
                features: ['basic_sync'],
                hardwareFingerprint: fingerprint
            };

            const encoded = Buffer.from(JSON.stringify(license)).toString('base64');
            await enforcer.validateLicense(encoded);

            expect(enforcer.isFeatureEnabled('gpu_acceleration')).toBe(false);
            expect(enforcer.isFeatureEnabled('quantum_sync')).toBe(false);
        });

        it('should return false if no license is active', () => {
            const newEnforcer = Object.create(LicenseEnforcer.prototype);
            expect(newEnforcer.isFeatureEnabled('any_feature')).toBe(false);
        });
    });

    describe('enforceFeature', () => {
        it('should not throw for enabled features', async () => {
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            const license: LicenseKey = {
                key: 'test-key',
                type: 'enterprise',
                expiresAt: Date.now() + 86400000,
                features: ['vector_search'],
                hardwareFingerprint: fingerprint
            };

            const encoded = Buffer.from(JSON.stringify(license)).toString('base64');
            await enforcer.validateLicense(encoded);

            expect(() => enforcer.enforceFeature('vector_search')).not.toThrow();
        });

        it('should throw LicenseViolation for disabled features', async () => {
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            const license: LicenseKey = {
                key: 'test-key',
                type: 'open_source',
                expiresAt: Date.now() + 86400000,
                features: [],
                hardwareFingerprint: fingerprint
            };

            const encoded = Buffer.from(JSON.stringify(license)).toString('base64');
            await enforcer.validateLicense(encoded);

            expect(() => enforcer.enforceFeature('gpu_acceleration')).toThrow(LicenseViolation);
        });

        it('should include upgrade link in error message', async () => {
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            const license: LicenseKey = {
                key: 'test-key',
                type: 'open_source',
                expiresAt: Date.now() + 86400000,
                features: [],
                hardwareFingerprint: fingerprint
            };

            const encoded = Buffer.from(JSON.stringify(license)).toString('base64');
            await enforcer.validateLicense(encoded);

            try {
                enforcer.enforceFeature('cloud_sync');
                fail('Should have thrown');
            } catch (error) {
                expect(error).toBeInstanceOf(LicenseViolation);
                expect((error as Error).message).toContain('kairon.dev/pricing');
            }
        });
    });

    describe('hardware fingerprinting', () => {
        it('should generate consistent fingerprint', async () => {
            const fp1 = await (enforcer as any).getHardwareFingerprint();
            const fp2 = await (enforcer as any).getHardwareFingerprint();

            expect(fp1).toBe(fp2);
        });

        it('should generate non-empty fingerprint', async () => {
            const fingerprint = await (enforcer as any).getHardwareFingerprint();

            expect(fingerprint).toBeTruthy();
            expect(fingerprint.length).toBeGreaterThan(0);
        });
    });

    describe('singleton pattern', () => {
        it('should return same instance', () => {
            const enforcer1 = LicenseEnforcer.getInstance();
            const enforcer2 = LicenseEnforcer.getInstance();

            expect(enforcer1).toBe(enforcer2);
        });
    });
});
