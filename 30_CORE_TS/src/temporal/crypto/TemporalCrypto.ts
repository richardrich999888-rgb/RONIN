/**
 * ChronoLattice - TemporalCrypto
 * Handles signing and verification for execution histories (RFC 0002 Section 12).
 */

import { DilithiumSigner } from '../../security/PQCModule';

export class TemporalCrypto {
    private signer: DilithiumSigner;
    private keyPair: any;

    constructor() {
        this.signer = new DilithiumSigner('ml-dsa-65');
        console.log('[TemporalCrypto] Initialized with ML-DSA-65');
    }

    /**
     * Initialize keys for the lattice authority
     */
    async initialize() {
        this.keyPair = this.signer.generateKeyPair();
    }

    /**
     * Sign a node hash or Merkle root
     */
    async sign(data: string | Uint8Array): Promise<string> {
        if (!this.keyPair) throw new Error('TemporalCrypto not initialized');

        const buffer = typeof data === 'string' ? new TextEncoder().encode(data) : data;
        const result = this.signer.sign(buffer, this.keyPair.secretKey);

        // Return hex encoded signature
        return Array.from(result.signature)
            .map(b => b.toString(16).padStart(2, '0'))
            .join('');
    }

    /**
     * Verify a signature against a public key
     */
    verify(data: string | Uint8Array, signature: string, publicKey: Uint8Array): boolean {
        const buffer = typeof data === 'string' ? new TextEncoder().encode(data) : data;
        const sigBuffer = new Uint8Array(signature.match(/.{1,2}/g)!.map(byte => parseInt(byte, 16)));

        return this.signer.verify(sigBuffer, buffer, publicKey);
    }

    getPublicKey(): Uint8Array {
        return this.keyPair?.publicKey;
    }
}
