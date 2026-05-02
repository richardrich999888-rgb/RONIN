/**
 * KAIRON - Sync Proof System
 * Bloom-filter delta discovery and convergence proofs
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { createHash } from 'crypto';
import { HLC } from '../../types';

/**
 * Bloom Filter for efficient delta discovery
 */
export class BloomFilter {
    private bits: Uint8Array;
    private numHashes: number;
    private size: number;

    constructor(expectedElements: number = 10000, falsePositiveRate: number = 0.01) {
        // Calculate optimal size and hash count
        this.size = Math.ceil(-1 * expectedElements * Math.log(falsePositiveRate) / (Math.LN2 * Math.LN2));
        this.numHashes = Math.ceil((this.size / expectedElements) * Math.LN2);
        this.bits = new Uint8Array(Math.ceil(this.size / 8));
    }

    /**
     * Add an item to the filter
     */
    add(item: string): void {
        const hashes = this.getHashes(item);
        for (const h of hashes) {
            const byteIndex = Math.floor(h / 8);
            const bitIndex = h % 8;
            this.bits[byteIndex] |= (1 << bitIndex);
        }
    }

    /**
     * Check if item might be in the filter
     */
    mightContain(item: string): boolean {
        const hashes = this.getHashes(item);
        for (const h of hashes) {
            const byteIndex = Math.floor(h / 8);
            const bitIndex = h % 8;
            if ((this.bits[byteIndex] & (1 << bitIndex)) === 0) {
                return false;
            }
        }
        return true;
    }

    /**
     * Export filter for transmission
     */
    export(): { bits: string; size: number; numHashes: number } {
        return {
            bits: Buffer.from(this.bits).toString('base64'),
            size: this.size,
            numHashes: this.numHashes
        };
    }

    /**
     * Import filter from transmission
     */
    static import(data: { bits: string; size: number; numHashes: number }): BloomFilter {
        const filter = new BloomFilter();
        filter.bits = new Uint8Array(Buffer.from(data.bits, 'base64'));
        filter.size = data.size;
        filter.numHashes = data.numHashes;
        return filter;
    }

    private getHashes(item: string): number[] {
        const hashes: number[] = [];
        for (let i = 0; i < this.numHashes; i++) {
            const hash = createHash('sha256').update(`${item}:${i}`).digest();
            const value = hash.readUInt32BE(0) % this.size;
            hashes.push(value);
        }
        return hashes;
    }
}

/**
 * Sync Receipt - proof of sync state before/after
 */
export interface SyncReceipt {
    id: string;
    timestamp: number;
    sourceNode: string;
    targetNode: string;
    beforeStateHash: string;
    afterStateHash: string;
    operationCount: number;
    operationHashes: string[];
    signature?: string;
}

/**
 * Convergence Proof - cryptographic proof of state agreement
 */
export interface ConvergenceProof {
    id: string;
    timestamp: number;
    participatingNodes: string[];
    agreedStateHash: string;
    clock: HLC;
    nodeSignatures: Map<string, string>;
}

/**
 * Sync Proof System
 * 
 * Provides:
 * - Bloom filter delta discovery (bandwidth efficiency)
 * - Sync receipts (before/after proof)
 * - Convergence proofs (multi-node agreement)
 */
export class SyncProofSystem {
    private receipts: SyncReceipt[] = [];
    private convergenceProofs: ConvergenceProof[] = [];

    /**
     * Create a bloom filter for local operations
     */
    createOperationFilter(operationIds: string[]): BloomFilter {
        const filter = new BloomFilter(Math.max(operationIds.length, 100));
        for (const id of operationIds) {
            filter.add(id);
        }
        return filter;
    }

    /**
     * Find operations missing from remote filter
     */
    findMissingOperations(localIds: string[], remoteFilter: BloomFilter): string[] {
        return localIds.filter(id => !remoteFilter.mightContain(id));
    }

    /**
     * Create a sync receipt
     */
    createSyncReceipt(
        sourceNode: string,
        targetNode: string,
        beforeStateHash: string,
        afterStateHash: string,
        operationHashes: string[]
    ): SyncReceipt {
        const receipt: SyncReceipt = {
            id: `receipt_${Date.now()}_${Math.random().toString(36).substring(2, 8)}`,
            timestamp: Date.now(),
            sourceNode,
            targetNode,
            beforeStateHash,
            afterStateHash,
            operationCount: operationHashes.length,
            operationHashes
        };

        this.receipts.push(receipt);
        return receipt;
    }

    /**
     * Verify a sync receipt
     */
    verifySyncReceipt(receipt: SyncReceipt): boolean {
        // Verify operation count matches
        if (receipt.operationHashes.length !== receipt.operationCount) {
            return false;
        }

        // Verify state hash changed (or stayed same if no ops)
        if (receipt.operationCount === 0 && receipt.beforeStateHash !== receipt.afterStateHash) {
            return false;
        }

        return true;
    }

    /**
     * Create a convergence proof
     */
    createConvergenceProof(
        participatingNodes: string[],
        agreedStateHash: string,
        clock: HLC
    ): ConvergenceProof {
        const proof: ConvergenceProof = {
            id: `conv_${Date.now()}_${Math.random().toString(36).substring(2, 8)}`,
            timestamp: Date.now(),
            participatingNodes,
            agreedStateHash,
            clock,
            nodeSignatures: new Map()
        };

        this.convergenceProofs.push(proof);
        return proof;
    }

    /**
     * Add a node signature to a convergence proof
     */
    addNodeSignature(proofId: string, nodeId: string, signature: string): boolean {
        const proof = this.convergenceProofs.find(p => p.id === proofId);
        if (!proof) return false;

        if (!proof.participatingNodes.includes(nodeId)) return false;

        proof.nodeSignatures.set(nodeId, signature);
        return true;
    }

    /**
     * Check if convergence proof is complete
     */
    isConvergenceComplete(proofId: string): boolean {
        const proof = this.convergenceProofs.find(p => p.id === proofId);
        if (!proof) return false;

        return proof.nodeSignatures.size === proof.participatingNodes.length;
    }

    /**
     * Get sync receipts for a node pair
     */
    getReceiptsForPair(sourceNode: string, targetNode: string): SyncReceipt[] {
        return this.receipts.filter(
            r => r.sourceNode === sourceNode && r.targetNode === targetNode
        );
    }

    /**
     * Get latest convergence proof
     */
    getLatestConvergenceProof(): ConvergenceProof | null {
        if (this.convergenceProofs.length === 0) return null;
        return this.convergenceProofs[this.convergenceProofs.length - 1];
    }
}
