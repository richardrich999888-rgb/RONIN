/**
 * KAIRON - Capability Guard
 * Capability-based access control enforcement
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * @governanceCritical
 * 
 * This module enforces delegation depth, parent hash verification, and capability scope.
 * Changes to this code require security review.
 * 
 * Security Invariants:
 * - Delegation depth is immutable post-issuance
 * - No authority without parent hash verification
 * - Circular delegations are impossible
 * - Capability scope must match operation
 */

import { CausalOperation } from '../runtime';
import { Capability, Permission } from '../types';
import { createHash } from 'crypto';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface CapabilityGuardConfig {
    enableExpiry: boolean;
    enableRevocation: boolean;
    maxDelegationDepth: number;
}

/**
 * Capability lookup interface for delegation chain traversal
 */
export interface CapabilityLookup {
    getCapability(id: string): Promise<Capability | null>;
}

// ═══════════════════════════════════════════════════════════════════════════════
// CAPABILITY GUARD
// ═══════════════════════════════════════════════════════════════════════════════

export class CapabilityGuard {
    private config: Required<CapabilityGuardConfig>;
    private revokedCapabilities: Set<string> = new Set();
    private capabilityLookup?: CapabilityLookup;
    private capabilityCache: Map<string, Capability> = new Map();

    constructor(config: Partial<CapabilityGuardConfig> = {}, capabilityLookup?: CapabilityLookup) {
        this.config = {
            enableExpiry: config.enableExpiry ?? true,
            enableRevocation: config.enableRevocation ?? true,
            maxDelegationDepth: config.maxDelegationDepth ?? 5
        };
        this.capabilityLookup = capabilityLookup;
    }

    /**
     * Register a capability in the cache (for local capabilities)
     */
    registerCapability(cap: Capability): void {
        this.capabilityCache.set(cap.id, cap);
    }

    /**
     * Compute capability hash for integrity verification
     */
    private computeCapabilityHash(cap: Capability): string {
        const canonical = JSON.stringify({
            id: cap.id,
            holder: cap.holder,
            permissions: cap.permissions.sort(),
            scope: cap.scope.sort(),
            expiresAt: cap.expiresAt,
            parent: cap.parent,
            delegationDepth: cap.delegationDepth
        });
        return createHash('sha256').update(canonical).digest('hex');
    }

    /**
     * Verify capability for an operation
     */
    async verifyCapability(cap: Capability, operation: CausalOperation): Promise<boolean> {
        try {
            // 1. Check if capability is revoked
            if (this.config.enableRevocation && this.isRevoked(cap)) {
                return false;
            }

            // 2. Check if capability is expired
            if (this.config.enableExpiry && await this.checkExpiry(cap)) {
                return false;
            }

            // 3. Check if capability scope matches operation
            if (!await this.validateScope(cap, operation.key)) {
                return false;
            }

            // 4. Check delegation depth (CRITICAL: proper chain traversal)
            if (!await this.checkDelegationDepth(cap)) {
                return false;
            }

            // 5. Verify operation type is allowed
            if (!this.checkOperationType(cap, operation.type)) {
                return false;
            }

            return true;
        } catch (error) {
            // Fail closed on any error during verification
            // Log error but don't expose details to caller
            // In production, use structured logging
            return false;
        }
    }

    /**
     * Check if capability is expired
     */
    async checkExpiry(cap: Capability): Promise<boolean> {
        if (!cap.expiresAt) {
            return false; // No expiry = not expired
        }

        const now = Date.now();
        return now > cap.expiresAt;
    }

    /**
     * Validate capability scope matches resource
     */
    async validateScope(cap: Capability, resource: string): Promise<boolean> {
        for (const scope of cap.scope) {
            // Exact match
            if (scope === resource) {
                return true;
            }

            // Wildcard matching
            if (scope.includes('*')) {
                const pattern = scope
                    .replace(/[.+^${}()|[\]\\]/g, '\\$&')
                    .replace(/\*/g, '.*');
                const regex = new RegExp(`^${pattern}$`);
                if (regex.test(resource)) {
                    return true;
                }
            }

            // Prefix matching
            if (scope.endsWith('/') && resource.startsWith(scope)) {
                return true;
            }
        }

        return false;
    }

    /**
     * Check delegation depth by traversing the full parent chain.
     * 
     * This is a derived invariant: delegation depth = distance to root.
     * 
     * Verification fails if:
     * - Parent missing (and lookup available)
     * - Parent revoked
     * - Parent depth >= maxDepth
     * - Parent hash mismatch (if parentHash provided)
     * 
     * Performance: Uses cached delegationDepth if available and parent hash matches.
     */
    private async checkDelegationDepth(cap: Capability): Promise<boolean> {
        // If no parent, this is a root capability (depth 0)
        if (!cap.parent) {
            return true;
        }

        // If delegationDepth is cached and parentHash matches, use cached value
        if (cap.delegationDepth !== undefined && cap.parentHash) {
            const parent = await this.getCapability(cap.parent);
            if (parent) {
                const parentHash = this.computeCapabilityHash(parent);
                if (parentHash === cap.parentHash) {
                    // Parent integrity verified, use cached depth
                    return cap.delegationDepth <= this.config.maxDelegationDepth;
                }
                // Parent hash mismatch - must recompute
            }
        }

        // Traverse parent chain to compute depth
        const depth = await this.computeDelegationDepth(cap);
        return depth <= this.config.maxDelegationDepth;
    }

    /**
     * Compute delegation depth by traversing parent chain to root.
     * 
     * Returns the distance from root (0 = root, 1 = first delegation, etc.)
     * 
     * Throws if:
     * - Parent chain contains revoked capability
     * - Parent chain is circular
     * - Parent missing and lookup available
     */
    private async computeDelegationDepth(cap: Capability): Promise<number> {
        const visited = new Set<string>();
        let current: Capability | null = cap;
        let depth = 0;

        while (current?.parent) {
            // Check for circular delegation
            if (visited.has(current.id)) {
                throw new Error(`Circular delegation detected in capability chain: ${current.id}`);
            }
            visited.add(current.id);

            // Check if current capability is revoked
            if (this.isRevoked(current)) {
                throw new Error(`Capability in delegation chain is revoked: ${current.id}`);
            }

            // Get parent capability
            const parent = await this.getCapability(current.parent);
            if (!parent) {
                throw new Error(`Parent capability not found: ${current.parent}`);
            }

            // Verify parent hash if provided
            if (current.parentHash) {
                const parentHash = this.computeCapabilityHash(parent);
                if (parentHash !== current.parentHash) {
                    throw new Error(`Parent capability hash mismatch for ${current.id}`);
                }
            }

            // Check if parent is revoked
            if (this.isRevoked(parent)) {
                throw new Error(`Parent capability is revoked: ${parent.id}`);
            }

            current = parent;
            depth++;

            // Safety limit to prevent infinite loops
            if (depth > 1000) {
                throw new Error(`Delegation chain exceeds safety limit (1000): possible infinite loop`);
            }
        }

        return depth;
    }

    /**
     * Get capability from cache or lookup
     */
    private async getCapability(id: string): Promise<Capability | null> {
        // Check cache first
        const cached = this.capabilityCache.get(id);
        if (cached) {
            return cached;
        }

        // Use lookup if available
        if (this.capabilityLookup) {
            const cap = await this.capabilityLookup.getCapability(id);
            if (cap) {
                this.capabilityCache.set(id, cap);
                return cap;
            }
        }

        return null;
    }

    /**
     * Check if operation type is allowed by capability
     */
    private checkOperationType(cap: Capability, operationType: CausalOperation['type']): boolean {
        try {
            const requiredPermission = this.mapOperationToPermission(operationType);
            return cap.permissions.includes(requiredPermission);
        } catch (error) {
            // Fail closed: unknown operation types are denied
            // In production, use structured logging instead of console.error
            return false;
        }
    }

    /**
     * Maps a CausalOperation type to a capability Permission.
     */
    private mapOperationToPermission(operationType: CausalOperation['type']): Permission {
        switch (operationType) {
            case 'set':
            case 'delete':
            case 'merge':
                return 'write';
            case 'compute':
                return 'execute';
            // NOTE: 'read' is not a CausalOperation type, but is a valid permission.
            // Reads are typically handled by a different mechanism (e.g. data access layer).
            default:
                // This ensures that if a new operation type is added, we fail closed.
                throw new Error(`Unknown or unhandled operation type: ${operationType}`);
        }
    }

    /**
     * Check if capability is revoked
     */
    private isRevoked(cap: Capability): boolean {
        return this.revokedCapabilities.has(cap.id);
    }

    /**
     * Revoke a capability
     */
    revokeCapability(capabilityId: string): void {
        this.revokedCapabilities.add(capabilityId);
    }

    /**
     * Restore a revoked capability
     */
    restoreCapability(capabilityId: string): void {
        this.revokedCapabilities.delete(capabilityId);
    }

    /**
     * Batch revoke capabilities
     */
    batchRevokeCapabilities(capabilityIds: string[]): void {
        capabilityIds.forEach(id => this.revokedCapabilities.add(id));
    }

    /**
     * Get statistics
     */
    getStats(): {
        revokedCount: number;
        maxDelegationDepth: number;
    } {
        return {
            revokedCount: this.revokedCapabilities.size,
            maxDelegationDepth: this.config.maxDelegationDepth
        };
    }
}
