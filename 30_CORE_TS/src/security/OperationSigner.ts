/**
 * KAIRON - Operation Signer
 * Sign and verify operations for integrity and authenticity
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';

export interface SignedOperation extends CausalOperation {
    signature: string;
    signerId: string;
}

export class OperationSigner {
    private secret: Uint8Array;
    private nodeId: string;

    constructor(secret: string | Uint8Array, nodeId: string) {
        if (typeof secret === 'string') {
            // Convert string to bytes
            const encoder = new TextEncoder();
            this.secret = encoder.encode(secret);
        } else {
            this.secret = secret;
        }
        this.nodeId = nodeId;
    }

    /**
     * Sign an operation
     */
    async sign(operation: CausalOperation): Promise<SignedOperation> {
        const canonical = this.createCanonicalRepresentation(operation);
        const signature = await this.computeSignature(canonical);

        return {
            ...operation,
            signature,
            signerId: this.nodeId
        };
    }

    /**
     * Verify operation signature
     */
    async verify(signedOperation: SignedOperation): Promise<boolean> {
        const { signature, signerId, ...operation } = signedOperation;
        const canonical = this.createCanonicalRepresentation(operation);
        const expectedSignature = await this.computeSignature(canonical);

        // Use constant-time comparison to prevent timing attacks
        return this.constantTimeCompare(signature, expectedSignature);
    }

    /**
     * Create canonical representation for signing
     */
    private createCanonicalRepresentation(operation: CausalOperation): string {
        // Sort keys deterministically
        const canonical = {
            id: operation.id,
            type: operation.type,
            key: operation.key,
            payload: operation.payload,
            clock: {
                wallTime: operation.clock.wallTime,
                logical: operation.clock.logical,
                nodeId: operation.clock.nodeId
            },
            identity: operation.identity,
            deps: operation.deps.sort(), // Sort dependencies
            hash: operation.hash
        };

        return JSON.stringify(canonical);
    }

    /**
     * Compute HMAC-SHA256 signature
     */
    private async computeSignature(data: string): Promise<string> {
        const encoder = new TextEncoder();
        const dataBytes = encoder.encode(data);

        const key = await crypto.subtle.importKey(
            'raw',
            this.secret as BufferSource,
            { name: 'HMAC', hash: 'SHA-256' },
            false,
            ['sign']
        );

        const signature = await crypto.subtle.sign('HMAC', key, dataBytes as BufferSource);
        const signatureArray = Array.from(new Uint8Array(signature));
        return signatureArray.map(b => b.toString(16).padStart(2, '0')).join('');
    }

    /**
     * Constant-time string comparison to prevent timing attacks
     */
    private constantTimeCompare(a: string, b: string): boolean {
        if (a.length !== b.length) {
            return false;
        }

        let result = 0;
        for (let i = 0; i < a.length; i++) {
            result |= a.charCodeAt(i) ^ b.charCodeAt(i);
        }

        return result === 0;
    }
}




















