/**
 * KAIRON - Build Verification System
 * Ensures builds are from official sources and haven't been tampered with
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import * as crypto from 'crypto';
import * as fs from 'fs';
import * as path from 'path';

export interface BuildManifest {
    version: string;
    buildDate: number;
    gitCommit: string;
    signature: string;
    files: Record<string, string>; // filepath -> checksum
}

/**
 * Build verification to prevent tampered or forked builds
 */
export class BuildVerifier {
    private static manifest: BuildManifest | null = null;
    private static publicKey: string = `
-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA...
(SYNTRIASS LABS RSA-4096 PUBLIC KEY)
...
-----END PUBLIC KEY-----
    `.trim();

    /**
     * Verify build authenticity on startup
     */
    static async verifyBuild(): Promise<boolean> {
        try {
            // Load build manifest
            const manifestPath = path.join(__dirname, '../../build-manifest.json');
            const manifestData = fs.readFileSync(manifestPath, 'utf8');
            this.manifest = JSON.parse(manifestData);

            // Verify signature
            if (!this.manifest || !this.verifySignature(manifestData, this.manifest.signature)) {
                console.error('⚠️  BUILD SIGNATURE INVALID ⚠️');
                console.error('This build may have been tampered with.');
                return false;
            }

            // Verify file checksums
            const filesValid = await this.verifyFileChecksums();
            if (!filesValid) {
                console.error('⚠️  FILE CHECKSUMS INVALID ⚠️');
                console.error('One or more files have been modified.');
                return false;
            }

            console.log('✓ Build verification passed');
            return true;
        } catch (error) {
            console.error('Build verification failed:', error);
            return false;
        }
    }

    /**
     * Verify RSA signature
     */
    private static verifySignature(data: string, signature: string): boolean {
        try {
            const verify = crypto.createVerify('SHA256');
            verify.update(data);
            verify.end();

            return verify.verify(this.publicKey, signature, 'base64');
        } catch {
            return false;
        }
    }

    /**
     * Verify all file checksums
     */
    private static async verifyFileChecksums(): Promise<boolean> {
        if (!this.manifest) return false;

        for (const [filepath, expectedChecksum] of Object.entries(this.manifest.files)) {
            const fullPath = path.join(__dirname, '../..', filepath);

            if (!fs.existsSync(fullPath)) {
                console.error(`Missing file: ${filepath}`);
                return false;
            }

            const actualChecksum = await this.calculateFileChecksum(fullPath);

            if (actualChecksum !== expectedChecksum) {
                console.error(`Checksum mismatch: ${filepath}`);
                return false;
            }
        }

        return true;
    }

    /**
     * Calculate file checksum
     */
    private static async calculateFileChecksum(filepath: string): Promise<string> {
        return new Promise((resolve, reject) => {
            const hash = crypto.createHash('sha256');
            const stream = fs.createReadStream(filepath);

            stream.on('data', (data) => hash.update(data));
            stream.on('end', () => resolve(hash.digest('hex')));
            stream.on('error', reject);
        });
    }

    /**
     * Get build information
     */
    static getBuildInfo(): BuildManifest | null {
        return this.manifest;
    }

    /**
     * Check if build is official
     */
    static isOfficialBuild(): boolean {
        return this.manifest !== null && this.manifest.signature !== '';
    }
}

/**
 * Anti-fork watermark injected at build time
 */
export class AntiForkWatermark {
    static inject(code: string, buildId: string): string {
        // Inject invisible watermark in comments
        const watermark = `\n/* BUILD:${buildId}:SYNTRIASS:${Date.now()} */\n`;
        return watermark + code;
    }

    static detect(code: string): string | null {
        const match = code.match(/\/\* BUILD:([^:]+):SYNTRIASS:(\d+) \*\//);
        return match ? match[1] : null;
    }
}

// Automatically verify build on module load
BuildVerifier.verifyBuild().then(valid => {
    if (!valid) {
        console.warn('⚠️  Running unverified build - some features may be disabled');
    }
});

export default BuildVerifier;
