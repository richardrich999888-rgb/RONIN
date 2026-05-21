/**
 * KAIRON - Signature Verifier
 * Verify signature chains and causal dependencies
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { OperationSigner, SignedOperation } from '../security/OperationSigner';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface ChainVerificationResult {
    valid: boolean;
    totalOperations: number;
    validSignatures: number;
    invalidSignatures: number;
    missingDependencies: string[];
    brokenChains: number;
}

export interface SignatureResults {
    total: number;
    valid: number;
    invalid: number;
    invalidOperationIds: string[];
}

// ═══════════════════════════════════════════════════════════════════════════════
// SIGNATURE VERIFIER
// ═══════════════════════════════════════════════════════════════════════════════

export class SignatureVerifier {
    private signer: OperationSigner;

    constructor(secret: string | Uint8Array, nodeId: string) {
        this.signer = new OperationSigner(secret, nodeId);
    }

    /**
     * Verify entire operation chain
     */
    async verifyChain(ops: CausalOperation[]): Promise<ChainVerificationResult> {
        const result: ChainVerificationResult = {
            valid: true,
            totalOperations: ops.length,
            validSignatures: 0,
            invalidSignatures: 0,
            missingDependencies: [],
            brokenChains: 0
        };

        // Verify all signatures
        const signatureResults = await this.verifyAllSignatures(ops);
        result.validSignatures = signatureResults.valid;
        result.invalidSignatures = signatureResults.invalid;

        // Verify causal dependencies
        const depsValid = this.verifyCausalDependencies(ops);
        result.missingDependencies = depsValid.missing;
        result.brokenChains = depsValid.brokenChains;

        // Chain is valid only if all checks pass
        result.valid = signatureResults.invalid === 0 &&
            result.missingDependencies.length === 0 &&
            result.brokenChains === 0;

        return result;
    }

    /**
     * Verify all operation signatures in batch
     */
    async verifyAllSignatures(ops: CausalOperation[]): Promise<SignatureResults> {
        const results: SignatureResults = {
            total: ops.length,
            valid: 0,
            invalid: 0,
            invalidOperationIds: []
        };

        for (const op of ops) {
            const signedOp = op as SignedOperation;
            if (!signedOp.signature || !signedOp.signerId) {
                results.invalid++;
                results.invalidOperationIds.push(op.id);
                continue;
            }

            try {
                const isValid = await this.signer.verify(signedOp);
                if (isValid) {
                    results.valid++;
                } else {
                    results.invalid++;
                    results.invalidOperationIds.push(op.id);
                }
            } catch (error) {
                results.invalid++;
                results.invalidOperationIds.push(op.id);
            }
        }

        return results;
    }

    /**
     * Verify causal dependency chain
     */
    private verifyCausalDependencies(ops: CausalOperation[]): {
        valid: boolean;
        missing: string[];
        brokenChains: number;
    } {
        const opIds = new Set(ops.map(op => op.id));
        const missing: string[] = [];
        let brokenChains = 0;

        for (const op of ops) {
            for (const depId of op.deps) {
                if (!opIds.has(depId)) {
                    missing.push(depId);
                    brokenChains++;
                }
            }
        }

        return {
            valid: missing.length === 0,
            missing: Array.from(new Set(missing)), // Deduplicate
            brokenChains
        };
    }

    /**
     * Verify single signature
     */
    async verifySignature(op: SignedOperation): Promise<boolean> {
        if (!op.signature || !op.signerId) {
            return false;
        }

        try {
            return await this.signer.verify(op);
        } catch (error) {
            return false;
        }
    }

    /**
     * Build dependency graph
     */
    buildDependencyGraph(ops: CausalOperation[]): Map<string, string[]> {
        const graph = new Map<string, string[]>();

        for (const op of ops) {
            graph.set(op.id, op.deps);
        }

        return graph;
    }

    /**
     * Topological sort of operations
     */
    topologicalSort(ops: CausalOperation[]): CausalOperation[] | null {
        const graph = this.buildDependencyGraph(ops);
        const sorted: CausalOperation[] = [];
        const visited = new Set<string>();
        const temp = new Set<string>();

        const opMap = new Map(ops.map(op => [op.id, op]));

        const visit = (opId: string): boolean => {
            if (temp.has(opId)) {
                // Cycle detected
                return false;
            }
            if (visited.has(opId)) {
                return true;
            }

            temp.add(opId);
            const deps = graph.get(opId) || [];

            for (const depId of deps) {
                if (!visit(depId)) {
                    return false;
                }
            }

            temp.delete(opId);
            visited.add(opId);
            const op = opMap.get(opId);
            if (op) {
                sorted.push(op);
            }

            return true;
        };

        for (const op of ops) {
            if (!visited.has(op.id)) {
                if (!visit(op.id)) {
                    // Cycle detected, cannot sort
                    return null;
                }
            }
        }

        return sorted;
    }
}
