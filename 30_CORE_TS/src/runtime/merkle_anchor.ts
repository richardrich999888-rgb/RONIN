/**
 * KAIRON - Merkle-Anchored Operation Log
 * Provides cryptographic tamper-proof anchoring for operation chains
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { createHash } from 'crypto';
import { CausalOperation } from '../runtime';

/**
 * Merkle Node in the operation tree
 */
export interface MerkleNode {
    hash: string;
    left?: string;
    right?: string;
    operationId?: string;
}

/**
 * Anchor Point - a cryptographic commitment to the log state
 */
export interface AnchorPoint {
    rootHash: string;
    height: number;
    timestamp: number;
    operationCount: number;
    previousAnchor?: string;
}

/**
 * Rolling Hash Entry for each operation
 */
export interface RollingHashEntry {
    operationId: string;
    operationHash: string;
    previousHash: string;
    cumulativeHash: string;
    index: number;
}

/**
 * Merkle Anchor System
 * 
 * Provides:
 * - Rolling hash per operation (chain integrity)
 * - Merkle tree construction for batch proofs
 * - Anchor points for court-defensible tamper evidence
 */
export class MerkleAnchor {
    private rollingHashes: RollingHashEntry[] = [];
    private merkleNodes: Map<string, MerkleNode> = new Map();
    private anchors: AnchorPoint[] = [];
    private currentRoot: string = '';

    /**
     * Add an operation to the anchored log
     */
    appendOperation(operation: CausalOperation): RollingHashEntry {
        const operationHash = this.hashOperation(operation);
        const previousHash = this.rollingHashes.length > 0
            ? this.rollingHashes[this.rollingHashes.length - 1].cumulativeHash
            : '0'.repeat(64); // Genesis

        const cumulativeHash = this.computeHash(`${previousHash}:${operationHash}`);

        const entry: RollingHashEntry = {
            operationId: operation.id,
            operationHash,
            previousHash,
            cumulativeHash,
            index: this.rollingHashes.length
        };

        this.rollingHashes.push(entry);
        return entry;
    }

    /**
     * Build Merkle tree from current operations
     */
    buildMerkleTree(): string {
        if (this.rollingHashes.length === 0) {
            this.currentRoot = '0'.repeat(64);
            return this.currentRoot;
        }

        // Leaf nodes from operation hashes
        let level: string[] = this.rollingHashes.map(e => e.cumulativeHash);

        // Pad to power of 2
        while ((level.length & (level.length - 1)) !== 0) {
            level.push(level[level.length - 1]);
        }

        // Build tree bottom-up
        while (level.length > 1) {
            const nextLevel: string[] = [];
            for (let i = 0; i < level.length; i += 2) {
                const left = level[i];
                const right = level[i + 1];
                const parentHash = this.computeHash(`${left}:${right}`);

                this.merkleNodes.set(parentHash, { hash: parentHash, left, right });
                nextLevel.push(parentHash);
            }
            level = nextLevel;
        }

        this.currentRoot = level[0];
        return this.currentRoot;
    }

    /**
     * Create an anchor point (cryptographic commitment)
     */
    createAnchor(): AnchorPoint {
        const rootHash = this.buildMerkleTree();
        const previousAnchor = this.anchors.length > 0
            ? this.anchors[this.anchors.length - 1].rootHash
            : undefined;

        const anchor: AnchorPoint = {
            rootHash,
            height: this.anchors.length,
            timestamp: Date.now(),
            operationCount: this.rollingHashes.length,
            previousAnchor
        };

        this.anchors.push(anchor);
        return anchor;
    }

    /**
     * Generate Merkle proof for a specific operation
     */
    generateProof(operationId: string): string[] | null {
        const entry = this.rollingHashes.find(e => e.operationId === operationId);
        if (!entry) return null;

        const proof: string[] = [];
        let currentHash = entry.cumulativeHash;

        // Traverse tree to find proof path
        for (const [_, node] of this.merkleNodes) {
            if (node.left === currentHash) {
                proof.push(`R:${node.right}`);
                currentHash = node.hash;
            } else if (node.right === currentHash) {
                proof.push(`L:${node.left}`);
                currentHash = node.hash;
            }
        }

        return proof;
    }

    /**
     * Verify a Merkle proof
     */
    verifyProof(operationHash: string, proof: string[], expectedRoot: string): boolean {
        let currentHash = operationHash;

        for (const step of proof) {
            const [direction, siblingHash] = step.split(':');
            if (direction === 'L') {
                currentHash = this.computeHash(`${siblingHash}:${currentHash}`);
            } else {
                currentHash = this.computeHash(`${currentHash}:${siblingHash}`);
            }
        }

        return currentHash === expectedRoot;
    }

    /**
     * Verify rolling hash chain integrity
     */
    verifyChainIntegrity(): { valid: boolean; brokenAt?: number } {
        for (let i = 1; i < this.rollingHashes.length; i++) {
            const current = this.rollingHashes[i];
            const previous = this.rollingHashes[i - 1];

            if (current.previousHash !== previous.cumulativeHash) {
                return { valid: false, brokenAt: i };
            }

            const expectedCumulative = this.computeHash(
                `${current.previousHash}:${current.operationHash}`
            );
            if (current.cumulativeHash !== expectedCumulative) {
                return { valid: false, brokenAt: i };
            }
        }

        return { valid: true };
    }

    /**
     * Get current Merkle root
     */
    getCurrentRoot(): string {
        return this.currentRoot;
    }

    /**
     * Get all anchor points
     */
    getAnchors(): AnchorPoint[] {
        return [...this.anchors];
    }

    /**
     * Get rolling hash for operation
     */
    getRollingHash(operationId: string): RollingHashEntry | undefined {
        return this.rollingHashes.find(e => e.operationId === operationId);
    }

    // Internal hash helpers
    private hashOperation(operation: CausalOperation): string {
        const canonical = JSON.stringify({
            id: operation.id,
            type: operation.type,
            key: operation.key,
            payload: operation.payload,
            clock: operation.clock,
            deps: operation.deps.sort()
        });
        return this.computeHash(canonical);
    }

    private computeHash(data: string): string {
        return createHash('sha256').update(data).digest('hex');
    }
}
