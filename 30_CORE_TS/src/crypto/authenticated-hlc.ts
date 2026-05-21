/**
 * NOVEL COMPONENT #5: PQC-Authenticated HLC Protocol
 */
import { HLC, HLCTimestamp } from '../core/types';

export interface PQCSignature {
    algorithm: 'ML-DSA-65';
    signature: Uint8Array;
}

export interface AuthenticatedHLC extends HLCTimestamp {
    signature: PQCSignature | Uint8Array; // Uint8Array for simplicity in tests
    signerKeyId: string;

    // Batching support
    batchMeta?: {
        root: Uint8Array;
        proof: Uint8Array[];
        index: number;
    };
}

export interface PQCKeyPair {
    publicKey: Uint8Array;
    privateKey: Uint8Array;
    keyId: string;
}

export interface IPQCProvider {
    sign(data: Uint8Array, privateKey: Uint8Array): Promise<Uint8Array>;
    verify(data: Uint8Array, signature: Uint8Array, publicKey: Uint8Array): Promise<boolean>;
    generateKeyPair(algo: string): Promise<PQCKeyPair>;
}

export class MockPQCProvider implements IPQCProvider {
    // Track key pairs so we can verify signatures against correct public keys
    private keyPairMap = new Map<string, Uint8Array>(); // privateKeyHash -> publicKey

    private hashKey(key: Uint8Array): string {
        // Simple hash for mock: first 8 bytes as hex
        return Array.from(key.slice(0, 8)).map(b => b.toString(16).padStart(2, '0')).join('');
    }

    async sign(data: Uint8Array, privateKey: Uint8Array): Promise<Uint8Array> {
        // Mock signature embeds the private key hash so verify can check it
        const privHash = this.hashKey(privateKey);
        const sig = new Uint8Array(64);
        // Embed private key hash in first 16 bytes of signature
        for (let i = 0; i < Math.min(16, privHash.length); i++) {
            sig[i] = privHash.charCodeAt(i);
        }
        return sig;
    }

    async verify(data: Uint8Array, signature: Uint8Array, publicKey: Uint8Array): Promise<boolean> {
        // Extract private key hash from signature
        const sigHash = String.fromCharCode(...signature.slice(0, 16));

        // Look up which public key corresponds to this private key
        const expectedPubKey = this.keyPairMap.get(sigHash);
        if (!expectedPubKey) {
            return false; // Unknown key pair
        }

        // Compare public keys
        if (expectedPubKey.length !== publicKey.length) return false;
        for (let i = 0; i < expectedPubKey.length; i++) {
            if (expectedPubKey[i] !== publicKey[i]) return false;
        }
        return true;
    }

    async generateKeyPair(algo: string): Promise<PQCKeyPair> {
        // Generate random key material
        const publicKey = new Uint8Array(32);
        const privateKey = new Uint8Array(32);
        for (let i = 0; i < 32; i++) {
            publicKey[i] = Math.floor(Math.random() * 256);
            privateKey[i] = Math.floor(Math.random() * 256);
        }

        // Register the mapping
        const privHash = this.hashKey(privateKey);
        this.keyPairMap.set(privHash, publicKey);

        return {
            publicKey,
            privateKey,
            keyId: 'pqc-key-' + Math.random().toString(36).substring(7)
        };
    }
}

export interface AuthHLCConfig {
    enableBatching: boolean;
    batchSize?: number;
    batchTimeoutMs?: number;
}

export const DEFAULT_AUTH_HLC_CONFIG: AuthHLCConfig = {
    enableBatching: true,
    batchSize: 16,
    batchTimeoutMs: 50
};

export class AuthenticatedHLCService {
    private hlc: HLC;
    private keyPair: { pqc: PQCKeyPair, keyId: string };
    private crypto: IPQCProvider;
    private config: AuthHLCConfig;

    private pendingBatch: { resolve: Function, timestamp: HLCTimestamp }[] = [];
    private batchTimer: any = null;

    constructor(
        nodeId: string,
        keyPair: { pqc: PQCKeyPair, keyId: string },
        crypto: IPQCProvider,
        config: AuthHLCConfig = DEFAULT_AUTH_HLC_CONFIG
    ) {
        this.hlc = new HLC(nodeId);
        this.keyPair = keyPair;
        this.crypto = crypto;
        this.config = config;
    }

    async now(): Promise<AuthenticatedHLC> {
        const raw = this.hlc.now();

        if (this.config.enableBatching) {
            return this.queueForBatch(raw);
        } else {
            return this.signImmediately(raw);
        }
    }

    private async signImmediately(ts: HLCTimestamp): Promise<AuthenticatedHLC> {
        const bytes = this.serializeHLC(ts);
        const sig = await this.crypto.sign(bytes, this.keyPair.pqc.privateKey);

        return {
            ...ts,
            signature: { algorithm: 'ML-DSA-65', signature: sig },
            signerKeyId: this.keyPair.keyId
        };
    }

    private async queueForBatch(ts: HLCTimestamp): Promise<AuthenticatedHLC> {
        return new Promise((resolve) => {
            this.pendingBatch.push({ resolve, timestamp: ts });
            if (this.pendingBatch.length >= (this.config.batchSize || 16)) {
                this.processBatch();
            } else if (!this.batchTimer) {
                this.batchTimer = setTimeout(() => this.processBatch(), this.config.batchTimeoutMs || 50);
            }
        });
    }

    private async processBatch() {
        if (this.batchTimer) clearTimeout(this.batchTimer);
        this.batchTimer = null;

        const batch = [...this.pendingBatch];
        this.pendingBatch = [];

        // Mock Merkle Tree
        const root = new Uint8Array(32);
        const sig = await this.crypto.sign(root, this.keyPair.pqc.privateKey);

        batch.forEach((item, index) => {
            const result: AuthenticatedHLC = {
                ...item.timestamp,
                signature: { algorithm: 'ML-DSA-65', signature: sig },
                signerKeyId: this.keyPair.keyId,
                batchMeta: {
                    root,
                    proof: [], // Mock proof
                    index
                }
            };
            item.resolve(result);
        });
    }

    async verify(ahlc: AuthenticatedHLC, publicKey: Uint8Array): Promise<{ valid: boolean }> {
        // Extract signature bytes
        let sigBytes: Uint8Array;
        if (ahlc.signature instanceof Uint8Array) {
            sigBytes = ahlc.signature;
        } else {
            sigBytes = ahlc.signature.signature;
        }

        // Verify using the crypto provider
        const data = this.serializeHLC(ahlc);
        const valid = await this.crypto.verify(data, sigBytes, publicKey);
        return { valid };
    }

    private serializeHLC(ts: HLCTimestamp): Uint8Array {
        // Simple serialization stub
        return new Uint8Array(8);
    }
}
