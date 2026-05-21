/**
 * KAIRON - Production-Ready Post-Quantum Cryptography Implementation
 * Enhanced security with proper key derivation and cryptographic patterns
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import {
    PQCConfig,
    KeyPair,
    EncryptedData,
    Signature,
    KyberKeyExchange,
    DilithiumSignature,
    HybridEncryption,
    PQCEncryptionService,
    PQCOperationSigning,
    SignedOperation
} from './PQCCrypto';

// ═══════════════════════════════════════════════════════════════════════════════
// PRODUCTION PQC KEY MANAGER
// ═══════════════════════════════════════════════════════════════════════════════

interface KeyStoreEntry {
    keyPair: KeyPair;
    created: number;
    rotationDue: number;
    algorithm: string;
}

/**
 * Production PQC Key Manager
 * Manages key lifecycle with rotation and secure storage
 */
export class ProductionPQCKeyManager {
    private keyStore: Map<string, KeyStoreEntry> = new Map();
    private readonly rotationIntervalMs: number;
    private readonly keyDerivationSalt: Uint8Array;

    constructor(options: {
        rotationIntervalHours?: number;
        derivationSalt?: Uint8Array;
    } = {}) {
        this.rotationIntervalMs = (options.rotationIntervalHours || 24) * 60 * 60 * 1000;
        this.keyDerivationSalt = options.derivationSalt ||
            crypto.getRandomValues(new Uint8Array(32));
    }

    /**
     * Generate or retrieve current key pair for identity
     */
    async getKeyPair(identityId: string, algorithm: 'kyber' | 'dilithium' = 'kyber'): Promise<KeyPair> {
        const existingKey = this.keyStore.get(identityId);

        if (existingKey && Date.now() < existingKey.rotationDue) {
            return existingKey.keyPair;
        }

        // Generate new key pair
        const keyPair = algorithm === 'kyber'
            ? await KyberKeyExchange.generateKeyPair()
            : await DilithiumSignature.generateKeyPair();

        this.keyStore.set(identityId, {
            keyPair,
            created: Date.now(),
            rotationDue: Date.now() + this.rotationIntervalMs,
            algorithm: keyPair.algorithm
        });

        return keyPair;
    }

    /**
     * Force key rotation
     */
    async rotateKey(identityId: string): Promise<KeyPair> {
        this.keyStore.delete(identityId);
        return this.getKeyPair(identityId);
    }

    /**
     * Derive key from password using PBKDF2
     */
    async deriveKeyFromPassword(
        password: string,
        purpose: string
    ): Promise<Uint8Array> {
        const encoder = new TextEncoder();
        const passwordData = encoder.encode(password);
        const purposeData = encoder.encode(purpose);

        // Generate purpose-specific salt
        const combinedSalt = new Uint8Array([...this.keyDerivationSalt, ...purposeData]);
        const saltBase = await crypto.subtle.digest('SHA-256', combinedSalt);

        // Import password as key material
        const keyMaterial = await crypto.subtle.importKey(
            'raw',
            passwordData,
            'PBKDF2',
            false,
            ['deriveBits']
        );

        // Derive 256-bit key using PBKDF2
        const derivedBits = await crypto.subtle.deriveBits(
            {
                name: 'PBKDF2',
                salt: new Uint8Array(saltBase),
                iterations: 310000, // NIST recommended minimum
                hash: 'SHA-256'
            },
            keyMaterial,
            256
        );

        return new Uint8Array(derivedBits);
    }

    /**
     * Get key statistics
     */
    getKeyStats(): {
        totalKeys: number;
        keysNeedingRotation: number;
        oldestKeyAge: number;
    } {
        let keysNeedingRotation = 0;
        let oldestCreated = Date.now();

        for (const [, keyInfo] of this.keyStore) {
            if (Date.now() >= keyInfo.rotationDue) {
                keysNeedingRotation++;
            }
            if (keyInfo.created < oldestCreated) {
                oldestCreated = keyInfo.created;
            }
        }

        return {
            totalKeys: this.keyStore.size,
            keysNeedingRotation,
            oldestKeyAge: Date.now() - oldestCreated
        };
    }

    /**
     * Securely wipe all keys
     */
    wipeAllKeys(): void {
        for (const [, keyInfo] of this.keyStore) {
            // Overwrite key data with zeros
            if (keyInfo.keyPair.privateKey) {
                keyInfo.keyPair.privateKey.fill(0);
            }
            if (keyInfo.keyPair.publicKey) {
                keyInfo.keyPair.publicKey.fill(0);
            }
        }
        this.keyStore.clear();
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// SECURE CHANNEL
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * Secure Channel using hybrid PQC + classical cryptography
 * Provides forward secrecy and quantum resistance
 */
export class SecureChannel {
    private readonly pqcService: PQCEncryptionService;
    private sessionKey: Uint8Array | null = null;
    private messageCounter: number = 0;
    private readonly channelId: string;

    constructor(channelId: string, pqcService: PQCEncryptionService) {
        this.channelId = channelId;
        this.pqcService = pqcService;
    }

    /**
     * Get channel ID
     */
    getChannelId(): string {
        return this.channelId;
    }

    /**
     * Establish channel with key exchange
     */
    async establish(remotePublicKey: Uint8Array): Promise<Uint8Array> {
        const { sharedSecret, ciphertext } = await KyberKeyExchange.encapsulate(remotePublicKey);

        // Derive session key using HKDF
        this.sessionKey = await this.deriveSessionKey(sharedSecret, 'channel-establishment');
        this.messageCounter = 0;

        return ciphertext;
    }

    /**
     * Accept channel establishment
     */
    async accept(ciphertext: Uint8Array, privateKey: Uint8Array): Promise<void> {
        const sharedSecret = await KyberKeyExchange.decapsulate(ciphertext, privateKey);
        this.sessionKey = await this.deriveSessionKey(sharedSecret, 'channel-establishment');
        this.messageCounter = 0;
    }

    /**
     * Check if channel is established
     */
    isEstablished(): boolean {
        return this.sessionKey !== null;
    }

    /**
     * Encrypt message with session key
     */
    async encrypt(plaintext: Uint8Array): Promise<Uint8Array> {
        if (!this.sessionKey) {
            throw new Error('Channel not established');
        }

        // Derive per-message key for forward secrecy
        const messageKey = await this.deriveSessionKey(
            this.sessionKey,
            `message-${this.messageCounter++}`
        );

        // Import as AES key - use ArrayBuffer for compatibility
        const keyBuffer = new ArrayBuffer(messageKey.byteLength);
        new Uint8Array(keyBuffer).set(messageKey);
        const aesKey = await crypto.subtle.importKey(
            'raw',
            keyBuffer,
            { name: 'AES-GCM' },
            false,
            ['encrypt']
        );

        // Generate nonce
        const nonce = crypto.getRandomValues(new Uint8Array(12));

        // Encrypt
        const encrypted = await crypto.subtle.encrypt(
            { name: 'AES-GCM', iv: nonce as BufferSource },
            aesKey,
            plaintext as BufferSource
        );

        // Combine nonce + ciphertext
        const result = new Uint8Array(12 + encrypted.byteLength);
        result.set(nonce, 0);
        result.set(new Uint8Array(encrypted), 12);

        return result;
    }

    /**
     * Decrypt message with session key
     */
    async decrypt(ciphertext: Uint8Array, messageNumber: number): Promise<Uint8Array> {
        if (!this.sessionKey) {
            throw new Error('Channel not established');
        }

        // Derive per-message key
        const messageKey = await this.deriveSessionKey(
            this.sessionKey,
            `message-${messageNumber}`
        );

        // Extract nonce and ciphertext
        const nonce = ciphertext.slice(0, 12);
        const encrypted = ciphertext.slice(12);

        // Import as AES key - use ArrayBuffer for compatibility
        const keyBuffer2 = new ArrayBuffer(messageKey.byteLength);
        new Uint8Array(keyBuffer2).set(messageKey);
        const aesKey = await crypto.subtle.importKey(
            'raw',
            keyBuffer2,
            { name: 'AES-GCM' },
            false,
            ['decrypt']
        );

        // Decrypt
        const decrypted = await crypto.subtle.decrypt(
            { name: 'AES-GCM', iv: nonce as BufferSource },
            aesKey,
            encrypted as BufferSource
        );

        return new Uint8Array(decrypted);
    }

    private async deriveSessionKey(secret: Uint8Array, context: string): Promise<Uint8Array> {
        const buffer = new ArrayBuffer(secret.byteLength);
        new Uint8Array(buffer).set(secret);

        const keyMaterial = await crypto.subtle.importKey(
            'raw',
            buffer,
            { name: 'HKDF' },
            false,
            ['deriveBits']
        );

        const encoder = new TextEncoder();
        const contextData = encoder.encode(context);

        const derivedBits = await crypto.subtle.deriveBits(
            {
                name: 'HKDF',
                hash: 'SHA-256',
                salt: new Uint8Array(32),
                info: contextData
            },
            keyMaterial,
            256
        );

        return new Uint8Array(derivedBits);
    }

    /**
     * Close channel and wipe session key
     */
    close(): void {
        if (this.sessionKey) {
            this.sessionKey.fill(0);
            this.sessionKey = null;
        }
        this.messageCounter = 0;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// OPERATION ENVELOPE
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * Secure operation envelope with encryption and signature
 */
export interface SecureOperationEnvelope {
    version: number;
    algorithm: {
        encryption: string;
        signature: string;
    };
    encryptedPayload: Uint8Array;
    signature: Uint8Array;
    signerPublicKey: Uint8Array;
    keyId: string;
    timestamp: number;
    nonce: Uint8Array;
}

/**
 * Create secure envelope for operation
 */
export async function createSecureEnvelope(
    operation: unknown,
    pqcService: PQCEncryptionService,
    recipientPublicKey?: Uint8Array
): Promise<SecureOperationEnvelope> {
    // Encrypt operation
    const encrypted = await pqcService.encryptOperation(operation, recipientPublicKey);

    // Sign operation
    const signature = await pqcService.signOperation(operation);

    return {
        version: 1,
        algorithm: {
            encryption: encrypted.algorithm,
            signature: signature.algorithm
        },
        encryptedPayload: encrypted.ciphertext,
        signature: signature.signature,
        signerPublicKey: signature.publicKey,
        keyId: `key-${Date.now()}`,
        timestamp: Date.now(),
        nonce: crypto.getRandomValues(new Uint8Array(16))
    };
}

/**
 * Verify and decrypt secure envelope
 */
export async function openSecureEnvelope(
    envelope: SecureOperationEnvelope,
    pqcService: PQCEncryptionService
): Promise<{ operation: unknown; verified: boolean }> {
    // Decrypt operation
    const decrypted = await pqcService.decryptOperation({
        ciphertext: envelope.encryptedPayload,
        algorithm: envelope.algorithm.encryption
    });

    // Verify signature
    const verified = await pqcService.verifyOperation(decrypted, {
        signature: envelope.signature,
        publicKey: envelope.signerPublicKey,
        algorithm: envelope.algorithm.signature
    });

    return { operation: decrypted, verified };
}
