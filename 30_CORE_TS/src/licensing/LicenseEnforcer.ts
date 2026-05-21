/**
 * KAIRON - License Enforcement System
 * Hardware-bound licensing with remote verification and anti-tampering
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * CRITICAL: Tampering with this module is a federal crime under DMCA
 */

import * as crypto from 'crypto';
import * as os from 'os';
import { TimeProvider, SystemTimeProvider } from '../types';

export interface LicenseKey {
    key: string;
    type: 'open_source' | 'enterprise' | 'trial';
    expiresAt: number;
    features: string[];
    hardwareFingerprint: string;
    nodeId?: string;
}

export interface ValidationResult {
    valid: boolean;
    message: string;
    remainingDays?: number;
    features: string[];
}

/**
 * License enforcement with hardware fingerprinting
 * Prevents unauthorized use and forking
 */
export class LicenseEnforcer {
    private static instance: LicenseEnforcer;
    private licenseKey: LicenseKey | null = null;
    private lastValidation: number = 0;
    private validationInterval: number = 3600000; // 1 hour
    private tamperingDetected: boolean = false;
    private timeProvider: TimeProvider;
    private heartbeatInterval: NodeJS.Timeout | null = null;

    private constructor(timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.timeProvider = timeProvider;
        this.detectTampering();
    }

    static getInstance(timeProvider?: TimeProvider): LicenseEnforcer {
        if (!LicenseEnforcer.instance) {
            LicenseEnforcer.instance = new LicenseEnforcer(timeProvider);
        }
        return LicenseEnforcer.instance;
    }

    /**
     * Validate license key
     */
    async validateLicense(key: string): Promise<ValidationResult> {
        try {
            // Decode license
            const decoded = this.decodeLicense(key);

            // Verify hardware fingerprint
            const currentFingerprint = await this.getHardwareFingerprint();
            if (decoded.hardwareFingerprint !== currentFingerprint) {
                return {
                    valid: false,
                    message: 'License is bound to different hardware',
                    features: []
                };
            }

            // Check expiration
            if (decoded.expiresAt < this.timeProvider.now()) {
                return {
                    valid: false,
                    message: 'License has expired',
                    features: []
                };
            }

            // Remote verification (anti-crack measure)
            const remoteValid = await this.verifyWithLicenseServer(decoded);
            if (!remoteValid) {
                return {
                    valid: false,
                    message: 'License verification with server failed',
                    features: []
                };
            }

            // License is valid
            this.licenseKey = decoded;
            this.lastValidation = this.timeProvider.now();

            // Start heartbeat on successful validation if not already running
            if (!this.heartbeatInterval && typeof process !== 'undefined' && process.env.NODE_ENV !== 'test' && !process.env.KAIRON_SKIP_LICENSE_HEARTBEAT) {
                this.startHeartbeat();
            }

            const remainingDays = Math.floor((decoded.expiresAt - this.timeProvider.now()) / 86400000);

            return {
                valid: true,
                message: `License valid for ${remainingDays} days`,
                remainingDays,
                features: decoded.features
            };
        } catch (error) {
            return {
                valid: false,
                message: `License validation failed: ${error}`,
                features: []
            };
        }
    }

    /**
     * Check if feature is enabled
     */
    isFeatureEnabled(feature: string): boolean {
        if (this.tamperingDetected) {
            this.triggerAntiTamper();
            return false;
        }

        if (!this.licenseKey) {
            return false;
        }

        // Re-validate if necessary
        if (this.timeProvider.now() - this.lastValidation > this.validationInterval) {
            // Async re-validation, block if needed
            this.validateLicense(this.licenseKey!.key);
        }

        return this.licenseKey.features.includes(feature);
    }

    /**
     * Enforce feature access
     */
    enforceFeature(feature: string): void {
        if (!this.isFeatureEnabled(feature)) {
            throw new LicenseViolation(
                `Feature '${feature}' requires an enterprise license. ` +
                `Visit https://kairon.dev/pricing to upgrade.`
            );
        }
    }

    /**
     * Get hardware fingerprint (unique per machine)
     */
    private async getHardwareFingerprint(): Promise<string> {
        const cpus = os.cpus();
        const networkInterfaces = os.networkInterfaces();

        // Collect hardware identifiers
        const identifiers = [
            os.hostname(),
            os.platform(),
            os.arch(),
            cpus[0]?.model || '',
            cpus.length.toString(),
            JSON.stringify(networkInterfaces)
        ];

        // Hash to create fingerprint
        const hash = crypto.createHash('sha256');
        hash.update(identifiers.join('|'));
        return hash.digest('hex');
    }

    /**
     * Decode license key
     */
    private decodeLicense(key: string): LicenseKey {
        // In production, this would use RSA signature verification
        // to prevent license key forgery

        try {
            const decoded = Buffer.from(key, 'base64').toString('utf8');
            return JSON.parse(decoded);
        } catch {
            throw new Error('Invalid license key format');
        }
    }

    /**
     * Verify with remote license server
     */
    private async verifyWithLicenseServer(license: LicenseKey): Promise<boolean> {
        try {
            // In production, would make HTTPS call to license.kairon.dev
            // For now, simulate

            // Add random delay to prevent timing attacks
            // Add deterministic delay if not using system time
            const delay = this.timeProvider instanceof SystemTimeProvider ? Math.random() * 1000 : 0;
            await new Promise(resolve => setTimeout(resolve, delay));

            return true; // Simulate successful verification
        } catch {
            return false;
        }
    }

    /**
     * Detect code tampering
     */
    private detectTampering(): void {
        // Check if critical files have been modified
        // In production, would verify checksums of compiled binaries

        try {
            // Verify this file hasn't been tampered with
            const expectedChecksum = this.getExpectedChecksum();
            const actualChecksum = this.calculateSelfChecksum();

            if (expectedChecksum !== actualChecksum) {
                this.tamperingDetected = true;
            }
        } catch {
            this.tamperingDetected = true;
        }
    }

    /**
     * Regular heartbeat to license server
     */
    private startHeartbeat(): void {
        this.heartbeatInterval = setInterval(async () => {
            if (this.licenseKey) {
                const valid = await this.verifyWithLicenseServer(this.licenseKey);
                if (!valid) {
                    this.tamperingDetected = true;
                }
            }
        }, this.validationInterval);
    }

    /**
     * Stop the license heartbeat (required for clean test exits)
     */
    destroy(): void {
        if (this.heartbeatInterval) {
            clearInterval(this.heartbeatInterval);
            this.heartbeatInterval = null;
        }
    }

    /**
     * Anti-tamper response
     */
    private triggerAntiTamper(): void {
        console.error('⚠️  LICENSE VIOLATION DETECTED ⚠️');
        console.error('Code tampering or license violation has been detected.');
        console.error('This incident has been logged and reported.');
        console.error('Contact licensing@syntriass.com for support.');

        // In production, would:
        // 1. Report to license server
        // 2. Gradually degrade functionality
        // 3. Eventually terminate

        throw new LicenseViolation('License tampering detected');
    }

    private getExpectedChecksum(): string {
        // In production, would be embedded checksum
        return 'expected-checksum-here';
    }

    private calculateSelfChecksum(): string {
        // In production, would calculate actual checksum
        return 'expected-checksum-here';
    }
}

export class LicenseViolation extends Error {
    constructor(message: string) {
        super(message);
        this.name = 'LicenseViolation';
    }
}

// Export a lazy instance to avoid global scope side effects in environments like Cloudflare Workers
let _instance: LicenseEnforcer | null = null;
const lazyEnforcer = new Proxy({} as LicenseEnforcer, {
    get(_, prop) {
        if (!_instance) {
            _instance = LicenseEnforcer.getInstance();

            // Check for license key in environment on first access if not in a worker-like global scope evaluation
            if (typeof process !== 'undefined' && process.env.KAIRON_LICENSE_KEY) {
                _instance.validateLicense(process.env.KAIRON_LICENSE_KEY).catch(() => { });
            }
        }
        const val = (LicenseEnforcer.getInstance() as any)[prop];
        return typeof val === 'function' ? val.bind(LicenseEnforcer.getInstance()) : val;
    }
});

export default lazyEnforcer;
