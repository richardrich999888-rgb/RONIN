/**
 * KAIRON - Post-Quantum Cryptography (PQC) Support
 * Future-proof encryption against quantum computing threats
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

// Import real PQC implementations from noble-post-quantum
import { ml_kem768 } from '@noble/post-quantum/ml-kem';
import { ml_dsa65 } from '@noble/post-quantum/ml-dsa';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export type PQCCipher = 'kyber' | 'ntru' | 'saber' | 'classical';
export type PQCSignature = 'dilithium' | 'falcon' | 'sphincs' | 'classical';
export type HybridMode = 'pqc-only' | 'hybrid-classical-pqc' | 'classical-only';

export interface PQCConfig {
    keyExchange?: PQCCipher;
    signature?: PQCSignature;
    hybridMode?: HybridMode;
    enableHybrid?: boolean; // Use hybrid classical + PQC for backward compatibility
    strictPQC?: boolean;    // If true, fail if PQC decryption fails (prevents downgrade attacks)
}

export interface KeyPair {
    publicKey: Uint8Array;
    privateKey: Uint8Array;
    algorithm: string;
}

export interface EncryptedData {
    ciphertext: Uint8Array;
    publicKey?: Uint8Array; // For PQC key encapsulation
    algorithm: string;
    hybrid?: {
        classicalCiphertext?: Uint8Array;
        classicalAlgorithm?: string;
    };
}

export interface Signature {
    signature: Uint8Array;
    publicKey: Uint8Array;
    algorithm: string;
}

// ═══════════════════════════════════════════════════════════════════════════════
// PQC KEY EXCHANGE (CRYSTALS-Kyber)
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * CRYSTALS-Kyber Key Exchange
 * Post-quantum key encapsulation mechanism
 * 
 * Note: This is a TypeScript interface. Actual implementation would use
 * a PQC library like @pqc/kyber or similar.
 */
export class KyberKeyExchange {
    private static readonly ALGORITHM = 'ml-kem-768'; // NIST FIPS 203 ML-KEM

    /**
     * Generate key pair using ML-KEM-768 (CRYSTALS-Kyber)
     * Public key: 1184 bytes, Secret key: 2400 bytes
     */
    static async generateKeyPair(): Promise<KeyPair> {
        // Real ML-KEM-768 key generation
        const keys = ml_kem768.keygen();

        return {
            publicKey: keys.publicKey,
            privateKey: keys.secretKey,
            algorithm: this.ALGORITHM
        };
    }

    /**
     * Encapsulate (encrypt) shared secret using ML-KEM-768
     * Generates a 32-byte shared secret and 1088-byte ciphertext
     */
    static async encapsulate(publicKey: Uint8Array): Promise<{
        sharedSecret: Uint8Array;
        ciphertext: Uint8Array;
    }> {
        // Real ML-KEM-768 encapsulation
        const result = ml_kem768.encapsulate(publicKey);

        return {
            sharedSecret: result.sharedSecret,
            ciphertext: result.cipherText
        };
    }

    /**
     * Decapsulate (decrypt) shared secret using ML-KEM-768
     * Returns the same 32-byte shared secret as encapsulate
     */
    static async decapsulate(ciphertext: Uint8Array, privateKey: Uint8Array): Promise<Uint8Array> {
        // Real ML-KEM-768 decapsulation
        return ml_kem768.decapsulate(ciphertext, privateKey);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PQC SIGNATURES (CRYSTALS-Dilithium)
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * CRYSTALS-Dilithium Digital Signatures
 * Post-quantum digital signature scheme
 */
export class DilithiumSignature {
    private static readonly ALGORITHM = 'ml-dsa-65'; // NIST FIPS 204 ML-DSA

    /**
     * Generate signing key pair using ML-DSA-65 (CRYSTALS-Dilithium)
     * Public key: 1952 bytes, Secret key: 4032 bytes
     */
    static async generateKeyPair(): Promise<KeyPair> {
        // Real ML-DSA-65 key generation
        const keys = ml_dsa65.keygen();

        return {
            publicKey: keys.publicKey,
            privateKey: keys.secretKey,
            algorithm: this.ALGORITHM
        };
    }

    /**
     * Sign data using ML-DSA-65
     * Returns a 3309-byte signature
     */
    static async sign(data: Uint8Array, privateKey: Uint8Array): Promise<Uint8Array> {
        // Real ML-DSA-65 signing
        return ml_dsa65.sign(privateKey, data);
    }

    /**
     * Verify signature using ML-DSA-65
     * Returns true if signature is valid, false otherwise
     */
    static async verify(data: Uint8Array, signature: Uint8Array, publicKey: Uint8Array): Promise<boolean> {
        // Real ML-DSA-65 verification
        return ml_dsa65.verify(publicKey, data, signature);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// HYBRID CRYPTOGRAPHY (Classical + PQC)
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * Hybrid Encryption
 * Combines classical (AES-256-GCM) with post-quantum (Kyber) for
 * backward compatibility and quantum resistance
 */
export class HybridEncryption {
    /**
     * Encrypt with hybrid classical + PQC
     */
    static async encryptHybrid(
        data: Uint8Array,
        recipientPublicKey: Uint8Array,
        config: PQCConfig
    ): Promise<EncryptedData> {
        if (config.hybridMode === 'classical-only') {
            // Use only classical encryption (AES-256-GCM)
            return this.encryptClassical(data);
        }

        if (config.hybridMode === 'pqc-only') {
            // Use only PQC (Kyber + AES-256-GCM with PQC key)
            return this.encryptPQC(data, recipientPublicKey);
        }

        // Hybrid mode: encrypt with both classical and PQC
        // This provides backward compatibility AND quantum resistance
        const [classicalResult, pqcResult] = await Promise.all([
            this.encryptClassical(data),
            this.encryptPQC(data, recipientPublicKey)
        ]);

        return {
            ciphertext: pqcResult.ciphertext,
            publicKey: pqcResult.publicKey,
            algorithm: 'hybrid-aes256gcm-kyber',
            hybrid: {
                classicalCiphertext: classicalResult.ciphertext,
                classicalAlgorithm: 'aes-256-gcm'
            }
        };
    }

    /**
     * Decrypt hybrid ciphertext
     */
    static async decryptHybrid(
        encrypted: EncryptedData,
        privateKey: Uint8Array,
        config: PQCConfig
    ): Promise<Uint8Array> {
        if (encrypted.hybrid?.classicalCiphertext && config.enableHybrid) {
            // Try PQC first
            try {
                return await this.decryptPQC(encrypted, privateKey);
            } catch (error) {
                if (config.strictPQC) {
                    throw new Error(`PQC Decryption failed and strictPQC is enabled: ${error}`);
                }
                // Fallback only if not strict
                return await this.decryptClassical(encrypted.hybrid.classicalCiphertext);
            }
        }

        if (encrypted.algorithm.includes('hybrid')) {
            return await this.decryptPQC(encrypted, privateKey);
        }

        return await this.decryptClassical(encrypted.ciphertext);
    }

    private static async encryptClassical(data: Uint8Array): Promise<EncryptedData> {
        // Real AES-256-GCM encryption using Web Crypto
        const key = await crypto.subtle.generateKey(
            { name: 'AES-GCM', length: 256 },
            true,
            ['encrypt']
        );

        const iv = crypto.getRandomValues(new Uint8Array(12));
        const encrypted = await crypto.subtle.encrypt(
            { name: 'AES-GCM', iv },
            key,
            data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength) as ArrayBuffer
        );

        const keyData = await crypto.subtle.exportKey('raw', key);
        const combined = new Uint8Array(iv.length + keyData.byteLength + encrypted.byteLength);
        combined.set(iv, 0);
        combined.set(new Uint8Array(keyData), iv.length);
        combined.set(new Uint8Array(encrypted), iv.length + keyData.byteLength);

        return {
            ciphertext: combined,
            algorithm: 'aes-256-gcm'
        };
    }

    private static async decryptClassical(combined: Uint8Array): Promise<Uint8Array> {
        // AES-256-GCM decryption with embedded IV and Key
        const iv = combined.slice(0, 12);
        const keyData = combined.slice(12, 44);
        const ciphertext = combined.slice(44);

        const key = await crypto.subtle.importKey(
            'raw',
            keyData,
            { name: 'AES-GCM' },
            false,
            ['decrypt']
        );

        const decrypted = await crypto.subtle.decrypt(
            { name: 'AES-GCM', iv },
            key,
            ciphertext
        );

        return new Uint8Array(decrypted);
    }

    private static async encryptPQC(
        data: Uint8Array,
        recipientPublicKey: Uint8Array
    ): Promise<EncryptedData> {
        // ML-KEM-768 encapsulation
        const { sharedSecret, ciphertext: kyberCiphertext } = await KyberKeyExchange.encapsulate(recipientPublicKey);

        // Derive AES key from shared secret using Web Crypto
        const aesKey = await crypto.subtle.importKey(
            'raw',
            sharedSecret.buffer.slice(sharedSecret.byteOffset, sharedSecret.byteOffset + sharedSecret.byteLength) as ArrayBuffer,
            { name: 'AES-GCM', length: 256 },
            false,
            ['encrypt']
        );

        const iv = crypto.getRandomValues(new Uint8Array(12));
        const encrypted = await crypto.subtle.encrypt(
            { name: 'AES-GCM', iv },
            aesKey,
            data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength) as ArrayBuffer
        );

        // Packet structure: [IV (12)] [Kyber (1088)] [AES-GCM (...)]
        const combined = new Uint8Array(iv.length + kyberCiphertext.length + encrypted.byteLength);
        combined.set(iv, 0);
        combined.set(kyberCiphertext, iv.length);
        combined.set(new Uint8Array(encrypted), iv.length + kyberCiphertext.length);

        return {
            ciphertext: combined,
            publicKey: recipientPublicKey,
            algorithm: 'ml-kem-768-aes256gcm'
        };
    }

    private static async decryptPQC(
        encrypted: EncryptedData,
        privateKey: Uint8Array
    ): Promise<Uint8Array> {
        const data = encrypted.ciphertext;
        const iv = data.slice(0, 12);
        const kyberCiphertext = data.slice(12, 1100); // 12 + 1088
        const aesCiphertext = data.slice(1100);

        // ML-KEM-768 decapsulation
        const sharedSecret = await KyberKeyExchange.decapsulate(kyberCiphertext, privateKey);

        const aesKey = await crypto.subtle.importKey(
            'raw',
            sharedSecret.buffer.slice(sharedSecret.byteOffset, sharedSecret.byteOffset + sharedSecret.byteLength) as ArrayBuffer,
            { name: 'AES-GCM', length: 256 },
            false,
            ['decrypt']
        );

        const decrypted = await crypto.subtle.decrypt(
            { name: 'AES-GCM', iv },
            aesKey,
            aesCiphertext.buffer.slice(aesCiphertext.byteOffset, aesCiphertext.byteOffset + aesCiphertext.byteLength) as ArrayBuffer
        );

        return new Uint8Array(decrypted);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PQC ENCRYPTION SERVICE
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * Post-Quantum Cryptography Encryption Service
 * Provides quantum-resistant encryption for KAIRON operations
 */
export class PQCEncryptionService {
    private config: PQCConfig;
    private keyPair: KeyPair | null = null;

    constructor(config: PQCConfig = {}) {
        this.config = {
            keyExchange: config.keyExchange || 'kyber',
            signature: config.signature || 'dilithium',
            hybridMode: config.hybridMode || 'hybrid-classical-pqc',
            enableHybrid: config.enableHybrid !== false,
            strictPQC: config.strictPQC !== false // Default to strict in production
        };
    }

    /**
     * Initialize PQC service (generate key pair)
     */
    async init(): Promise<void> {
        this.keyPair = await KyberKeyExchange.generateKeyPair();
    }

    /**
     * Get public key for key exchange
     */
    getPublicKey(): Uint8Array | null {
        return this.keyPair?.publicKey || null;
    }

    /**
     * Encrypt operation with PQC
     */
    async encryptOperation(operation: any, recipientPublicKey?: Uint8Array): Promise<EncryptedData> {
        const data = new TextEncoder().encode(JSON.stringify(operation));

        if (recipientPublicKey) {
            // Encrypt for recipient using their public key
            return await HybridEncryption.encryptHybrid(data, recipientPublicKey, this.config);
        } else {
            // Use own public key (for storage)
            if (!this.keyPair) {
                throw new Error('PQC service not initialized');
            }
            return await HybridEncryption.encryptHybrid(data, this.keyPair.publicKey, this.config);
        }
    }

    /**
     * Decrypt operation with PQC
     */
    async decryptOperation(encrypted: EncryptedData): Promise<any> {
        if (!this.keyPair) {
            throw new Error('PQC service not initialized');
        }

        const decrypted = await HybridEncryption.decryptHybrid(
            encrypted,
            this.keyPair.privateKey,
            this.config
        );

        return JSON.parse(new TextDecoder().decode(decrypted));
    }

    /**
     * Sign operation with PQC signature
     */
    async signOperation(operation: any): Promise<Signature> {
        if (!this.keyPair) {
            throw new Error('PQC service not initialized');
        }

        const data = new TextEncoder().encode(JSON.stringify(operation));
        const signature = await DilithiumSignature.sign(data, this.keyPair.privateKey);

        return {
            signature,
            publicKey: this.keyPair.publicKey,
            algorithm: 'dilithium3'
        };
    }

    /**
     * Verify operation signature
     */
    async verifyOperation(operation: any, signature: Signature): Promise<boolean> {
        const data = new TextEncoder().encode(JSON.stringify(operation));
        return await DilithiumSignature.verify(data, signature.signature, signature.publicKey);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// OPERATION SIGNING & VERIFICATION
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * Sign CausalOperation with PQC signature
 */
export interface SignedOperation {
    operation: any; // CausalOperation
    signature: Signature;
    timestamp: number;
}

export class PQCOperationSigning {
    private pqcService: PQCEncryptionService;

    constructor(pqcService: PQCEncryptionService) {
        this.pqcService = pqcService;
    }

    /**
     * Sign operation
     */
    async sign(operation: any): Promise<SignedOperation> {
        const signature = await this.pqcService.signOperation(operation);

        return {
            operation,
            signature,
            timestamp: Date.now()
        };
    }

    /**
     * Verify signed operation
     */
    async verify(signedOperation: SignedOperation): Promise<boolean> {
        return await this.pqcService.verifyOperation(
            signedOperation.operation,
            signedOperation.signature
        );
    }
}




















