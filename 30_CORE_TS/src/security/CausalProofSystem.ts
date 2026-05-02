/**
 * KAIRON - Causal Proof System (CPS)
 * Cryptographic proofs of causal operation ordering
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HLC } from '../types';

export interface CausalProof {
    rootHash: string;
    operationHashes: string[];
    merkleProof: MerkleProof;
    timestamp: number;
    nodeId: string;
    verified: boolean;
}

export interface MerkleProof {
    path: Array<{ hash: string; position: 'left' | 'right' }>;
    leafHash: string;
    rootHash: string;
}

export interface OperationProof {
    operationId: string;
    operationHash: string;
    causalDeps: string[];
    hlc: HLC;
    merkleProof: MerkleProof;
    signature?: string;
}

export interface BatchProof {
    proofId: string;
    operations: OperationProof[];
    rootHash: string;
    timestamp: number;
    batchSize: number;
}

export class CausalProofSystem {
    private merkleTree: Map<string, MerkleNode> = new Map();
    private operationProofs: Map<string, OperationProof> = new Map();
    private batchProofs: Map<string, BatchProof> = new Map();

    /**
     * Generate proof for a single operation
     */
    generateOperationProof(
        operationId: string,
        operationHash: string,
        causalDeps: string[],
        hlc: HLC,
        signature?: string
    ): OperationProof {
        // Create Merkle tree if needed
        this.ensureMerkleTree(operationId, operationHash);

        // Generate Merkle proof
        const merkleProof = this.generateMerkleProof(operationId);

        const proof: OperationProof = {
            operationId,
            operationHash,
            causalDeps,
            hlc,
            merkleProof,
            signature
        };

        this.operationProofs.set(operationId, proof);
        return proof;
    }

    /**
     * Generate batch proof for multiple operations
     */
    generateBatchProof(operationIds: string[]): BatchProof {
        const operations: OperationProof[] = [];
        
        for (const opId of operationIds) {
            const proof = this.operationProofs.get(opId);
            if (proof) {
                operations.push(proof);
            }
        }

        // Create batch Merkle tree
        const batchRootHash = this.createBatchMerkleTree(operations);

        const batchProof: BatchProof = {
            proofId: `batch_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            operations,
            rootHash: batchRootHash,
            timestamp: Date.now(),
            batchSize: operations.length
        };

        this.batchProofs.set(batchProof.proofId, batchProof);
        return batchProof;
    }

    /**
     * Verify operation proof
     */
    verifyOperationProof(proof: OperationProof): boolean {
        // Verify Merkle proof
        if (!this.verifyMerkleProof(proof.merkleProof)) {
            return false;
        }

        // Verify causal dependencies
        if (!this.verifyCausalDeps(proof)) {
            return false;
        }

        // Verify signature if present
        if (proof.signature && !this.verifySignature(proof)) {
            return false;
        }

        return true;
    }

    /**
     * Verify batch proof
     */
    verifyBatchProof(batchProof: BatchProof): boolean {
        // Verify all operations in batch
        for (const op of batchProof.operations) {
            if (!this.verifyOperationProof(op)) {
                return false;
            }
        }

        // Verify batch root hash
        const computedRoot = this.computeBatchRoot(batchProof.operations);
        if (computedRoot !== batchProof.rootHash) {
            return false;
        }

        return true;
    }

    /**
     * Verify causal ordering without full operation log
     */
    verifyCausalOrdering(proofs: OperationProof[]): boolean {
        // Build causal graph
        const causalGraph = this.buildCausalGraph(proofs);

        // Check for cycles (would indicate invalid causal ordering)
        if (this.hasCycle(causalGraph)) {
            return false;
        }

        // Verify HLC ordering matches causal graph
        for (const proof of proofs) {
            for (const depId of proof.causalDeps) {
                const depProof = proofs.find(p => p.operationId === depId);
                if (depProof) {
                    if (!this.hlcBefore(depProof.hlc, proof.hlc)) {
                        return false;
                    }
                }
            }
        }

        return true;
    }

    /**
     * Generate zero-knowledge proof (simplified)
     */
    generateZKProof(proof: OperationProof, revealFields: string[]): any {
        // Simplified ZK proof - would use actual ZK protocol in production
        return {
            proofType: 'zk',
            operationId: proof.operationId,
            revealedFields: revealFields,
            commitment: this.hashString(JSON.stringify(proof)),
            timestamp: Date.now()
        };
    }

    // Private helper methods

    private ensureMerkleTree(operationId: string, operationHash: string): void {
        if (!this.merkleTree.has(operationId)) {
            const node: MerkleNode = {
                hash: operationHash,
                left: null,
                right: null,
                parent: null
            };
            this.merkleTree.set(operationId, node);
            this.rebuildMerkleTree();
        }
    }

    private rebuildMerkleTree(): void {
        // Rebuild Merkle tree from all operations
        const nodes = Array.from(this.merkleTree.values());
        if (nodes.length === 0) return;

        // Build tree bottom-up
        let currentLevel = nodes;
        while (currentLevel.length > 1) {
            const nextLevel: MerkleNode[] = [];
            for (let i = 0; i < currentLevel.length; i += 2) {
                const left = currentLevel[i];
                const right = currentLevel[i + 1] || left;
                const parent: MerkleNode = {
                    hash: this.hashPair(left.hash, right.hash),
                    left,
                    right,
                    parent: null
                };
                left.parent = parent;
                right.parent = parent;
                nextLevel.push(parent);
            }
            currentLevel = nextLevel;
        }
    }

    private generateMerkleProof(operationId: string): MerkleProof {
        const node = this.merkleTree.get(operationId);
        if (!node) {
            throw new Error(`Operation ${operationId} not found in Merkle tree`);
        }

        const path: Array<{ hash: string; position: 'left' | 'right' }> = [];
        let current = node;

        while (current.parent) {
            const parent = current.parent;
            if (parent.left === current) {
                path.push({ hash: parent.right!.hash, position: 'right' });
            } else {
                path.push({ hash: parent.left!.hash, position: 'left' });
            }
            current = parent;
        }

        return {
            path,
            leafHash: node.hash,
            rootHash: current.hash
        };
    }

    private verifyMerkleProof(proof: MerkleProof): boolean {
        let currentHash = proof.leafHash;

        for (const step of proof.path) {
            if (step.position === 'left') {
                currentHash = this.hashPair(step.hash, currentHash);
            } else {
                currentHash = this.hashPair(currentHash, step.hash);
            }
        }

        return currentHash === proof.rootHash;
    }

    private verifyCausalDeps(proof: OperationProof): boolean {
        // Verify all dependencies exist and are valid
        for (const depId of proof.causalDeps) {
            const depProof = this.operationProofs.get(depId);
            if (!depProof) {
                return false;
            }
            // Verify dependency HLC is before this operation's HLC
            if (!this.hlcBefore(depProof.hlc, proof.hlc)) {
                return false;
            }
        }
        return true;
    }

    private verifySignature(proof: OperationProof): boolean {
        // Simplified - would use actual signature verification
        return proof.signature !== undefined && proof.signature.length > 0;
    }

    private buildCausalGraph(proofs: OperationProof[]): Map<string, string[]> {
        const graph = new Map<string, string[]>();
        
        for (const proof of proofs) {
            graph.set(proof.operationId, proof.causalDeps);
        }
        
        return graph;
    }

    private hasCycle(graph: Map<string, string[]>): boolean {
        const visited = new Set<string>();
        const recStack = new Set<string>();

        const dfs = (node: string): boolean => {
            if (recStack.has(node)) {
                return true; // Cycle detected
            }
            if (visited.has(node)) {
                return false;
            }

            visited.add(node);
            recStack.add(node);

            const deps = graph.get(node) || [];
            for (const dep of deps) {
                if (dfs(dep)) {
                    return true;
                }
            }

            recStack.delete(node);
            return false;
        };

        for (const node of graph.keys()) {
            if (!visited.has(node)) {
                if (dfs(node)) {
                    return true;
                }
            }
        }

        return false;
    }

    private hlcBefore(a: HLC, b: HLC): boolean {
        if (a.wallTime < b.wallTime) return true;
        if (a.wallTime > b.wallTime) return false;
        if (a.logical < b.logical) return true;
        if (a.logical > b.logical) return false;
        return a.nodeId < b.nodeId;
    }

    private createBatchMerkleTree(operations: OperationProof[]): string {
        if (operations.length === 0) {
            return this.hashString('');
        }

        const hashes = operations.map(op => op.operationHash);
        return this.buildMerkleRoot(hashes);
    }

    private buildMerkleRoot(hashes: string[]): string {
        if (hashes.length === 1) {
            return hashes[0];
        }

        const nextLevel: string[] = [];
        for (let i = 0; i < hashes.length; i += 2) {
            const left = hashes[i];
            const right = hashes[i + 1] || left;
            nextLevel.push(this.hashPair(left, right));
        }

        return this.buildMerkleRoot(nextLevel);
    }

    private computeBatchRoot(operations: OperationProof[]): string {
        const hashes = operations.map(op => op.operationHash);
        return this.buildMerkleRoot(hashes);
    }

    private hashPair(a: string, b: string): string {
        return this.hashString(`${a}:${b}`);
    }

    private hashString(str: string): string {
        // Simplified - would use crypto.subtle.digest in production
        let hash = 0;
        for (let i = 0; i < str.length; i++) {
            const char = str.charCodeAt(i);
            hash = ((hash << 5) - hash) + char;
            hash = hash & hash;
        }
        return Math.abs(hash).toString(16).padStart(8, '0');
    }

    /**
     * Get proof statistics
     */
    getStats(): {
        totalProofs: number;
        totalBatches: number;
        averageBatchSize: number;
    } {
        const batches = Array.from(this.batchProofs.values());
        const totalOps = batches.reduce((sum, b) => sum + b.batchSize, 0);
        const avgBatchSize = batches.length > 0 ? totalOps / batches.length : 0;

        return {
            totalProofs: this.operationProofs.size,
            totalBatches: this.batchProofs.size,
            averageBatchSize: avgBatchSize
        };
    }
}

interface MerkleNode {
    hash: string;
    left: MerkleNode | null;
    right: MerkleNode | null;
    parent: MerkleNode | null;
}




















