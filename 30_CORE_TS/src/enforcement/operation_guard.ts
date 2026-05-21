/**
 * KAIRON - Operation Guard
 * Cryptographic verification of all operations before execution
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { OperationSigner, SignedOperation } from '../security/OperationSigner';
import { createHash } from 'crypto';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface OperationGuardResult {
    valid: boolean;
    reason?: string;
    metadata?: {
        signatureValid: boolean;
        hashValid: boolean;
        depsResolved: boolean;
    };
}

export interface OperationGuardConfig {
    requireSignatures: boolean;
    requireValidHash: boolean;
    requireDepsResolved: boolean;
    signerSecret?: string | Uint8Array;
    nodeId?: string;
}

// ═══════════════════════════════════════════════════════════════════════════════
// OPERATION GUARD
// ═══════════════════════════════════════════════════════════════════════════════

export class OperationGuard {
    private config: Required<OperationGuardConfig>;
    private signer: OperationSigner | null = null;
    private knownOperations: Set<string> = new Set();

    constructor(config: Partial<OperationGuardConfig> = {}) {
        this.config = {
            requireSignatures: config.requireSignatures ?? true,
            requireValidHash: config.requireValidHash ?? true,
            requireDepsResolved: config.requireDepsResolved ?? true,
            signerSecret: config.signerSecret ?? '',
            nodeId: config.nodeId ?? 'default-node'
        };

        if (this.config.requireSignatures && this.config.signerSecret) {
            this.signer = new OperationSigner(this.config.signerSecret, this.config.nodeId);
        }
    }

    /**
     * Verify an operation before execution
     */
    async verify(op: CausalOperation): Promise<OperationGuardResult> {
        const metadata = {
            signatureValid: true,
            hashValid: true,
            depsResolved: true
        };

        // 0. Sanity Checks (Certification Required)
        // Check for future wall-clock (max 10 min skew)
        const now = Date.now();
        const MAX_SKEW_MS = 600000; // 10 minutes

        if (!op.clock) {
            return { valid: false, reason: 'Missing clock in operation', metadata };
        }

        if (op.clock.wallTime > now + MAX_SKEW_MS) {
            return { valid: false, reason: 'Operation wallTime is too far in the future (skew attack)', metadata };
        }

        // Check for negative logical clock
        if (op.clock.logical < 0) {
            return { valid: false, reason: 'Negative logical clock detected', metadata };
        }

        // Check for malformed nodeId
        if (!op.clock.nodeId || op.clock.nodeId.length > 128) {
            return { valid: false, reason: 'Malformed or oversized nodeId', metadata };
        }

        // 1. Verify signature (if required)
        if (this.config.requireSignatures) {
            const signatureValid = await this.verifySignature(op);
            metadata.signatureValid = signatureValid;
            if (!signatureValid) {
                return {
                    valid: false,
                    reason: 'Invalid or missing operation signature',
                    metadata
                };
            }
        }

        // 2. Verify hash (if required)
        if (this.config.requireValidHash) {
            const hashValid = this.verifyHash(op);
            metadata.hashValid = hashValid;
            if (!hashValid) {
                return {
                    valid: false,
                    reason: 'Operation hash does not match content',
                    metadata
                };
            }
        }

        // 3. Verify dependencies (if required)
        if (this.config.requireDepsResolved && op.deps) {
            const depsResolved = await this.verifyDependencies(op);
            metadata.depsResolved = depsResolved;
            if (!depsResolved) {
                return {
                    valid: false,
                    reason: 'Operation dependencies not resolved',
                    metadata
                };
            }
        }

        // Record this operation as known
        this.knownOperations.add(op.id);

        return {
            valid: true,
            metadata
        };
    }

    /**
     * Verify operation signature
     */
    private async verifySignature(op: CausalOperation): Promise<boolean> {
        if (!this.signer) {
            // If signatures required but no signer configured, fail
            return false;
        }

        const signedOp = op as SignedOperation;
        if (!signedOp.signature || !signedOp.signerId) {
            return false;
        }

        try {
            return await this.signer.verify(signedOp);
        } catch (error) {
            return false;
        }
    }

    /**
     * Verify operation hash matches its content
     */
    private verifyHash(op: CausalOperation): boolean {
        try {
            const computedHash = this.computeOperationHash(op);
            return computedHash === op.hash;
        } catch (error) {
            return false;
        }
    }

    /**
     * Verify all dependencies are present
     */
    private async verifyDependencies(op: CausalOperation): Promise<boolean> {
        // Check all dependencies are known operations
        for (const depId of op.deps) {
            if (!this.knownOperations.has(depId)) {
                return false;
            }
        }
        return true;
    }

    /**
     * Compute operation hash (SHA-256)
     */
    private computeOperationHash(op: CausalOperation): string {
        const canonical = {
            id: op.id,
            type: op.type,
            key: op.key,
            payload: op.payload,
            clock: op.clock,
            identity: op.identity,
            deps: (op.deps || []).sort()
        };

        const hash = createHash('sha256');
        hash.update(JSON.stringify(canonical));
        return hash.digest('hex');
    }

    /**
     * Register an operation as known (for dependency tracking)
     */
    registerOperation(opId: string): void {
        this.knownOperations.add(opId);
    }

    /**
     * Batch register operations (for initialization)
     */
    batchRegisterOperations(opIds: string[]): void {
        opIds.forEach(id => this.knownOperations.add(id));
    }

    /**
     * Clear known operations (for testing)
     */
    clearKnownOperations(): void {
        this.knownOperations.clear();
    }

    /**
     * Get statistics
     */
    getStats(): { knownOperations: number } {
        return {
            knownOperations: this.knownOperations.size
        };
    }
}
