/**
 * KAIRON Platform - Encryption
 * Encryption at rest and in transit
 */

import * as crypto from 'crypto';

export interface EncryptionConfig {
    algorithm: string;
    keyLength: number;
}

export class EncryptionService {
    private algorithm: string = 'aes-256-gcm';
    private keyLength: number = 32;

    /**
     * Encrypt data
     */
    async encrypt(data: Buffer | string, key: Buffer): Promise<{ encrypted: Buffer; iv: Buffer; authTag: Buffer }> {
        const iv = crypto.randomBytes(16);
        const cipher = crypto.createCipheriv(this.algorithm, key, iv);

        const dataBuffer = typeof data === 'string' ? Buffer.from(data, 'utf-8') : data;
        const encrypted = Buffer.concat([cipher.update(dataBuffer), cipher.final()]);
        const authTag = cipher.getAuthTag();

        return { encrypted, iv, authTag };
    }

    /**
     * Decrypt data
     */
    async decrypt(
        encrypted: Buffer,
        key: Buffer,
        iv: Buffer,
        authTag: Buffer
    ): Promise<Buffer> {
        const decipher = crypto.createDecipheriv(this.algorithm, key, iv);
        decipher.setAuthTag(authTag);

        const decrypted = Buffer.concat([
            decipher.update(encrypted),
            decipher.final(),
        ]);

        return decrypted;
    }

    /**
     * Generate encryption key
     */
    generateKey(): Buffer {
        return crypto.randomBytes(this.keyLength);
    }

    /**
     * Derive key from password
     */
    async deriveKeyFromPassword(password: string, salt: Buffer): Promise<Buffer> {
        return new Promise((resolve, reject) => {
            crypto.pbkdf2(password, salt, 100000, this.keyLength, 'sha256', (err, derivedKey) => {
                if (err) reject(err);
                else resolve(derivedKey);
            });
        });
    }

    /**
     * Hash data (one-way)
     */
    hash(data: string | Buffer): string {
        const hash = crypto.createHash('sha256');
        hash.update(data);
        return hash.digest('hex');
    }

    /**
     * Generate salt
     */
    generateSalt(): Buffer {
        return crypto.randomBytes(16);
    }
}





















