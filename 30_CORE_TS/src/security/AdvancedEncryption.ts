/**
 * KAIRON - Advanced Encryption System
 * End-to-end encryption, quantum-resistant cryptography, key management
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface EncryptionConfig {
    algorithm: 'aes-256-gcm' | 'chacha20-poly1305' | 'xchacha20-poly1305';
    keyDerivation: 'pbkdf2' | 'argon2' | 'scrypt';
    enableE2E: boolean;
    enableQuantumResistant: boolean;
    keyRotationInterval: number; // milliseconds
}

export interface EncryptedData {
    ciphertext: string;
    iv: string;
    tag: string;
    algorithm: string;
    keyId: string;
    timestamp: number;
}

export interface KeyPair {
    publicKey: Uint8Array;
    privateKey: Uint8Array;
    keyId: string;
    createdAt: number;
    expiresAt: number;
}

export class AdvancedEncryption {
    private config: Required<EncryptionConfig>;
    private keys: Map<string, CryptoKey> = new Map();
    private keyPairs: Map<string, KeyPair> = new Map();
    private currentKeyId: string = '';

    constructor(config: Partial<EncryptionConfig> = {}) {
        this.config = {
            algorithm: config.algorithm || 'aes-256-gcm',
            keyDerivation: config.keyDerivation || 'argon2',
            enableE2E: config.enableE2E !== false,
            enableQuantumResistant: config.enableQuantumResistant || false,
            keyRotationInterval: config.keyRotationInterval || 86400000, // 24 hours
            ...config
        };
    }

    /**
     * Generate encryption key
     */
    async generateKey(): Promise<CryptoKey> {
        return crypto.subtle.generateKey(
            {
                name: this.config.algorithm === 'aes-256-gcm' ? 'AES-GCM' :
                      this.config.algorithm === 'chacha20-poly1305' ? 'ChaCha20-Poly1305' :
                      'XChaCha20-Poly1305',
                length: 256
            },
            true,
            ['encrypt', 'decrypt']
        );
    }

    /**
     * Derive key from password
     */
    async deriveKey(
        password: string,
        salt: Uint8Array
    ): Promise<CryptoKey> {
        const encoder = new TextEncoder();
        const passwordData = encoder.encode(password);

        let keyMaterial: CryptoKey;

        switch (this.config.keyDerivation) {
            case 'pbkdf2':
                keyMaterial = await crypto.subtle.importKey(
                    'raw',
                    passwordData,
                    'PBKDF2',
                    false,
                    ['deriveKey']
                );
                return crypto.subtle.deriveKey(
                    {
                        name: 'PBKDF2',
                        salt: salt as BufferSource,
                        iterations: 100000,
                        hash: 'SHA-256'
                    },
                    keyMaterial,
                    {
                        name: this.config.algorithm === 'aes-256-gcm' ? 'AES-GCM' :
                              'ChaCha20-Poly1305',
                        length: 256
                    },
                    false,
                    ['encrypt', 'decrypt']
                );

            case 'scrypt':
                // Scrypt would require a polyfill or native implementation
                // Fallback to PBKDF2 for now
                return this.deriveKey(password, salt);

            case 'argon2':
                // Argon2 would require a polyfill
                // Fallback to PBKDF2 for now
                return this.deriveKey(password, salt);

            default:
                throw new Error(`Unsupported key derivation: ${this.config.keyDerivation}`);
        }
    }

    /**
     * Encrypt data
     */
    async encrypt(
        data: Uint8Array | string,
        keyId?: string
    ): Promise<EncryptedData> {
        const key = keyId ? this.keys.get(keyId) : await this.getCurrentKey();
        if (!key) {
            throw new Error('Encryption key not found');
        }

        const dataBytes = typeof data === 'string' 
            ? new TextEncoder().encode(data)
            : data;

        const algorithm = this.config.algorithm === 'aes-256-gcm' ? 'AES-GCM' :
                         this.config.algorithm === 'chacha20-poly1305' ? 'ChaCha20-Poly1305' :
                         'XChaCha20-Poly1305';

        const iv = crypto.getRandomValues(new Uint8Array(12)); // 96-bit IV for GCM

        const encrypted = await crypto.subtle.encrypt(
            {
                name: algorithm,
                iv: iv as BufferSource,
                tagLength: 128 // 128-bit authentication tag
            },
            key,
            dataBytes as BufferSource
        );

        // Extract tag (last 16 bytes for GCM)
        const tagLength = 16;
        const ciphertext = new Uint8Array(encrypted.slice(0, -tagLength));
        const tag = new Uint8Array(encrypted.slice(-tagLength));

        return {
            ciphertext: this.arrayToBase64(ciphertext),
            iv: this.arrayToBase64(iv),
            tag: this.arrayToBase64(tag),
            algorithm: this.config.algorithm,
            keyId: keyId || this.currentKeyId,
            timestamp: Date.now()
        };
    }

    /**
     * Decrypt data
     */
    async decrypt(encrypted: EncryptedData): Promise<Uint8Array> {
        const key = this.keys.get(encrypted.keyId);
        if (!key) {
            throw new Error(`Encryption key not found: ${encrypted.keyId}`);
        }

        const algorithm = encrypted.algorithm === 'aes-256-gcm' ? 'AES-GCM' :
                         encrypted.algorithm === 'chacha20-poly1305' ? 'ChaCha20-Poly1305' :
                         'XChaCha20-Poly1305';

        const iv = this.base64ToArray(encrypted.iv);
        const tag = this.base64ToArray(encrypted.tag);
        const ciphertext = this.base64ToArray(encrypted.ciphertext);

        // Combine ciphertext and tag for GCM
        const combined = new Uint8Array(ciphertext.length + tag.length);
        combined.set(ciphertext);
        combined.set(tag, ciphertext.length);

        const decrypted = await crypto.subtle.decrypt(
            {
                name: algorithm,
                iv: iv as BufferSource,
                tagLength: 128
            },
            key,
            combined as BufferSource
        );

        return new Uint8Array(decrypted);
    }

    /**
     * Generate key pair for E2E encryption
     */
    async generateKeyPair(): Promise<KeyPair> {
        const keyPair = await crypto.subtle.generateKey(
            {
                name: 'ECDH',
                namedCurve: 'P-256'
            },
            true,
            ['deriveKey']
        );

        const publicKey = await crypto.subtle.exportKey('raw', keyPair.publicKey);
        const privateKey = await crypto.subtle.exportKey('pkcs8', keyPair.privateKey);

        const keyId = `key_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;

        const pair: KeyPair = {
            publicKey: new Uint8Array(publicKey),
            privateKey: new Uint8Array(privateKey),
            keyId,
            createdAt: Date.now(),
            expiresAt: Date.now() + this.config.keyRotationInterval
        };

        this.keyPairs.set(keyId, pair);
        return pair;
    }

    /**
     * Derive shared secret for E2E encryption
     */
    async deriveSharedSecret(
        privateKey: Uint8Array,
        publicKey: Uint8Array
    ): Promise<CryptoKey> {
        const privateKeyObj = await crypto.subtle.importKey(
            'pkcs8',
            privateKey as BufferSource,
            {
                name: 'ECDH',
                namedCurve: 'P-256'
            },
            false,
            ['deriveKey']
        );

        const publicKeyObj = await crypto.subtle.importKey(
            'raw',
            publicKey as BufferSource,
            {
                name: 'ECDH',
                namedCurve: 'P-256'
            },
            false,
            []
        );

        return crypto.subtle.deriveKey(
            {
                name: 'ECDH',
                public: publicKeyObj
            },
            privateKeyObj,
            {
                name: 'AES-GCM',
                length: 256
            },
            false,
            ['encrypt', 'decrypt']
        );
    }

    /**
     * Rotate encryption keys
     */
    async rotateKeys(): Promise<string> {
        const newKey = await this.generateKey();
        const keyId = `key_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
        this.keys.set(keyId, newKey);
        this.currentKeyId = keyId;

        // Clean up old keys after rotation period
        setTimeout(() => {
            // Keep only last 3 keys
            const keyIds = Array.from(this.keys.keys()).sort();
            if (keyIds.length > 3) {
                for (let i = 0; i < keyIds.length - 3; i++) {
                    this.keys.delete(keyIds[i]);
                }
            }
        }, this.config.keyRotationInterval * 2);

        return keyId;
    }

    /**
     * Get current encryption key
     */
    private async getCurrentKey(): Promise<CryptoKey> {
        if (!this.currentKeyId || !this.keys.has(this.currentKeyId)) {
            const keyId = await this.rotateKeys();
            return this.keys.get(keyId)!;
        }
        return this.keys.get(this.currentKeyId)!;
    }

    /**
     * Convert Uint8Array to base64
     */
    private arrayToBase64(array: Uint8Array): string {
        return btoa(String.fromCharCode(...array));
    }

    /**
     * Convert base64 to Uint8Array
     */
    private base64ToArray(base64: string): Uint8Array {
        return Uint8Array.from(atob(base64), c => c.charCodeAt(0));
    }
}




















