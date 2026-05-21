/**
 * KAIRON Core - MultiSigWallet
 * Multi-signature wallet with threshold signing
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    MultiSigConfig,
    DEFAULT_MULTISIG_CONFIG,
    WalletRole,
    SignatureType,
    OperationResult
} from './types';
import { PermissionManager } from './PermissionManager';

/**
 * Pending operation requiring multiple signatures
 */
export interface PendingOperation {
    id: string;
    operationType: string;
    payload: any;
    requiredSignatures: number;
    signatures: Map<string, Uint8Array>;
    createdAt: number;
    expiresAt: number;
    executed: boolean;
    initiator: string;
}

/**
 * Signature data
 */
export interface SignatureData {
    signerAddress: string;
    signatureType: SignatureType;
    signature: Uint8Array;
    timestamp: number;
}

/**
 * MultiSigWallet - Multi-signature signing mechanism
 */
export class MultiSigWallet {
    private pendingOps: Map<string, PendingOperation> = new Map();
    private executedOps: Set<string> = new Set();
    private permissionManager: PermissionManager;
    private config: MultiSigConfig;
    private opCounter: number = 0;

    constructor(
        permissionManager: PermissionManager,
        config: Partial<MultiSigConfig> = {}
    ) {
        this.permissionManager = permissionManager;
        this.config = { ...DEFAULT_MULTISIG_CONFIG, ...config };
    }

    /**
     * Initiate a new operation requiring multi-sig
     */
    initiateOperation(
        operationType: string,
        payload: any,
        initiatorAddress: string,
        isAdminOp: boolean = false
    ): PendingOperation {
        // Check signer count
        const signerCount = this.permissionManager.getSignerCount();
        if (signerCount === 0) {
            throw new Error('No signers configured');
        }

        this.opCounter++;
        const requiredSigs = isAdminOp ? this.config.adminThreshold : this.config.threshold;

        // Ensure we don't require more than available
        const actualRequired = Math.min(requiredSigs, signerCount);

        const operation: PendingOperation = {
            id: `op_${this.opCounter}_${Date.now()}`,
            operationType,
            payload,
            requiredSignatures: actualRequired,
            signatures: new Map(),
            createdAt: Date.now(),
            expiresAt: Date.now() + (isAdminOp ? this.config.adminTimeLockMs : 24 * 60 * 60 * 1000),
            executed: false,
            initiator: initiatorAddress
        };

        this.pendingOps.set(operation.id, operation);
        console.log(`[MultiSigWallet] Operation ${operation.id} initiated by ${initiatorAddress}, requires ${actualRequired} signatures`);

        return operation;
    }

    /**
     * Add a signature to a pending operation
     */
    addSignature(
        operationId: string,
        signerAddress: string,
        signature: Uint8Array
    ): { added: boolean; signaturesCollected: number; ready: boolean } {
        const operation = this.pendingOps.get(operationId);

        if (!operation) {
            throw new Error('Operation not found');
        }

        if (operation.executed) {
            throw new Error('Operation already executed');
        }

        if (Date.now() > operation.expiresAt) {
            throw new Error('Operation expired');
        }

        // Verify signer is active
        const signers = this.permissionManager.getActiveSigners();
        const isValidSigner = signers.some(s => s.address === signerAddress);

        if (!isValidSigner) {
            throw new Error('Invalid signer');
        }

        // Check if already signed
        if (operation.signatures.has(signerAddress)) {
            return {
                added: false,
                signaturesCollected: operation.signatures.size,
                ready: operation.signatures.size >= operation.requiredSignatures
            };
        }

        // Add signature
        operation.signatures.set(signerAddress, signature);
        this.pendingOps.set(operationId, operation);

        const ready = operation.signatures.size >= operation.requiredSignatures;
        console.log(`[MultiSigWallet] Signature added: ${operation.signatures.size}/${operation.requiredSignatures}`);

        return {
            added: true,
            signaturesCollected: operation.signatures.size,
            ready
        };
    }

    /**
     * Execute an operation if enough signatures collected
     */
    async executeOperation(operationId: string): Promise<OperationResult> {
        const operation = this.pendingOps.get(operationId);

        if (!operation) {
            return { success: false, error: 'Operation not found', timestamp: Date.now() };
        }

        if (operation.executed) {
            return { success: false, error: 'Already executed', timestamp: Date.now() };
        }

        if (Date.now() > operation.expiresAt) {
            return { success: false, error: 'Operation expired', timestamp: Date.now() };
        }

        if (operation.signatures.size < operation.requiredSignatures) {
            return {
                success: false,
                error: `Need ${operation.requiredSignatures} signatures, have ${operation.signatures.size}`,
                timestamp: Date.now()
            };
        }

        // Mark as executed
        operation.executed = true;
        this.pendingOps.set(operationId, operation);
        this.executedOps.add(operationId);

        console.log(`[MultiSigWallet] Operation ${operationId} executed successfully`);

        return {
            success: true,
            operationHash: operationId,
            timestamp: Date.now()
        };
    }

    /**
     * Cancel a pending operation
     */
    cancelOperation(operationId: string, cancelledBy: string): boolean {
        const operation = this.pendingOps.get(operationId);

        if (!operation || operation.executed) {
            return false;
        }

        // Only initiator or owner can cancel
        const signers = this.permissionManager.getSignersByRole(WalletRole.OWNER);
        const isOwner = signers.some(s => s.address === cancelledBy);

        if (operation.initiator !== cancelledBy && !isOwner) {
            throw new Error('Only initiator or owner can cancel');
        }

        this.pendingOps.delete(operationId);
        console.log(`[MultiSigWallet] Operation ${operationId} cancelled`);

        return true;
    }

    /**
     * Get pending operations
     */
    getPendingOperations(): PendingOperation[] {
        const now = Date.now();
        return Array.from(this.pendingOps.values())
            .filter(op => !op.executed && op.expiresAt > now);
    }

    /**
     * Get operation by ID
     */
    getOperation(operationId: string): PendingOperation | undefined {
        return this.pendingOps.get(operationId);
    }

    /**
     * Update thresholds
     */
    updateThresholds(threshold: number, adminThreshold: number): void {
        const signerCount = this.permissionManager.getSignerCount();

        if (threshold > signerCount || adminThreshold > signerCount) {
            throw new Error('Threshold cannot exceed signer count');
        }

        if (threshold < 1 || adminThreshold < 1) {
            throw new Error('Threshold must be at least 1');
        }

        this.config.threshold = threshold;
        this.config.adminThreshold = adminThreshold;
    }

    /**
     * Get current configuration
     */
    getConfig(): MultiSigConfig {
        return { ...this.config };
    }

    /**
     * Clean up expired operations
     */
    cleanupExpired(): number {
        const now = Date.now();
        let cleaned = 0;

        for (const [id, op] of this.pendingOps) {
            if (op.expiresAt < now && !op.executed) {
                this.pendingOps.delete(id);
                cleaned++;
            }
        }

        return cleaned;
    }
}
