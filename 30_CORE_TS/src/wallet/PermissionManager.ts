/**
 * KAIRON Core - PermissionManager
 * Role-based permission management for agent wallets
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    WalletRole,
    Permission,
    KeyPermissions,
    SignerEntry,
    ROLE_PERMISSIONS,
    WalletEvent,
    WalletEventType
} from './types';
import { HLC, createHLC } from '../types';

/**
 * Permission check result
 */
export interface PermissionCheckResult {
    allowed: boolean;
    reason?: string;
    signerRole?: WalletRole;
}

/**
 * PermissionManager - Handles role-based access control
 */
export class PermissionManager {
    private signers: Map<string, SignerEntry> = new Map();
    private customPermissions: Map<string, Set<Permission>> = new Map();
    private events: WalletEvent[] = [];
    private nodeId: string;

    constructor(nodeId: string = 'wallet') {
        this.nodeId = nodeId;
    }

    /**
     * Add a signer with a role
     */
    addSigner(
        address: string,
        publicKey: string,
        role: WalletRole,
        addedBy: string
    ): SignerEntry {
        if (this.signers.has(address)) {
            throw new Error('Signer already exists');
        }

        const entry: SignerEntry = {
            address,
            publicKey,
            role,
            permissions: {
                keyId: address,
                canSubmitProofs: this.roleHasPermission(role, Permission.SUBMIT_THREAT_PROOF),
                canManageStake: this.roleHasPermission(role, Permission.MANAGE_STAKE),
                canParticipateInGovernance: this.roleHasPermission(role, Permission.VOTE_IN_GOVERNANCE),
                canParticipateInQuorum: this.roleHasPermission(role, Permission.PARTICIPATE_IN_QUORUM),
                usageCount: 0
            },
            addedAt: Date.now(),
            addedBy,
            active: true
        };

        this.signers.set(address, entry);
        this.recordEvent(WalletEventType.SIGNER_ADDED, addedBy, { address, role });

        return entry;
    }

    /**
     * Remove a signer
     */
    removeSigner(address: string, removedBy: string): boolean {
        const signer = this.signers.get(address);
        if (!signer) return false;

        signer.active = false;
        this.signers.set(address, signer);
        this.recordEvent(WalletEventType.SIGNER_REMOVED, removedBy, { address });

        return true;
    }

    /**
     * Update signer role
     */
    updateRole(address: string, newRole: WalletRole, updatedBy: string): boolean {
        const signer = this.signers.get(address);
        if (!signer) return false;

        signer.role = newRole;
        signer.permissions.canSubmitProofs = this.roleHasPermission(newRole, Permission.SUBMIT_THREAT_PROOF);
        signer.permissions.canManageStake = this.roleHasPermission(newRole, Permission.MANAGE_STAKE);
        signer.permissions.canParticipateInGovernance = this.roleHasPermission(newRole, Permission.VOTE_IN_GOVERNANCE);
        signer.permissions.canParticipateInQuorum = this.roleHasPermission(newRole, Permission.PARTICIPATE_IN_QUORUM);

        this.signers.set(address, signer);
        return true;
    }

    /**
     * Grant custom permission to a signer
     */
    grantPermission(address: string, permission: Permission, grantedBy: string): boolean {
        if (!this.signers.has(address)) return false;

        let perms = this.customPermissions.get(address);
        if (!perms) {
            perms = new Set();
            this.customPermissions.set(address, perms);
        }

        perms.add(permission);
        this.recordEvent(WalletEventType.PERMISSION_GRANTED, grantedBy, { address, permission });

        return true;
    }

    /**
     * Revoke custom permission from a signer
     */
    revokePermission(address: string, permission: Permission, revokedBy: string): boolean {
        const perms = this.customPermissions.get(address);
        if (!perms) return false;

        perms.delete(permission);
        this.recordEvent(WalletEventType.PERMISSION_REVOKED, revokedBy, { address, permission });

        return true;
    }

    /**
     * Check if a signer has a specific permission
     */
    hasPermission(address: string, permission: Permission): PermissionCheckResult {
        const signer = this.signers.get(address);

        if (!signer) {
            return { allowed: false, reason: 'Signer not found' };
        }

        if (!signer.active) {
            return { allowed: false, reason: 'Signer is inactive', signerRole: signer.role };
        }

        // Check if expired
        if (signer.permissions.expiresAt && Date.now() > signer.permissions.expiresAt) {
            return { allowed: false, reason: 'Permissions expired', signerRole: signer.role };
        }

        // Check usage limit
        if (signer.permissions.usageLimit &&
            signer.permissions.usageCount >= signer.permissions.usageLimit) {
            return { allowed: false, reason: 'Usage limit exceeded', signerRole: signer.role };
        }

        // Check role-based permissions
        if (this.roleHasPermission(signer.role, permission)) {
            return { allowed: true, signerRole: signer.role };
        }

        // Check custom permissions
        const customPerms = this.customPermissions.get(address);
        if (customPerms?.has(permission)) {
            return { allowed: true, signerRole: signer.role };
        }

        return {
            allowed: false,
            reason: `Role ${signer.role} does not have permission ${permission}`,
            signerRole: signer.role
        };
    }

    /**
     * Increment usage count for a signer
     */
    incrementUsage(address: string): void {
        const signer = this.signers.get(address);
        if (signer) {
            signer.permissions.usageCount++;
            this.signers.set(address, signer);
        }
    }

    /**
     * Get all active signers
     */
    getActiveSigners(): SignerEntry[] {
        return Array.from(this.signers.values()).filter(s => s.active);
    }

    /**
     * Get signers by role
     */
    getSignersByRole(role: WalletRole): SignerEntry[] {
        return this.getActiveSigners().filter(s => s.role === role);
    }

    /**
     * Get signer count
     */
    getSignerCount(): number {
        return this.getActiveSigners().length;
    }

    /**
     * Get owner count
     */
    getOwnerCount(): number {
        return this.getSignersByRole(WalletRole.OWNER).length;
    }

    /**
     * Get events
     */
    getEvents(limit: number = 100): WalletEvent[] {
        return this.events.slice(-limit);
    }

    // --- Private Methods ---

    private roleHasPermission(role: WalletRole, permission: Permission): boolean {
        const perms = ROLE_PERMISSIONS.get(role);
        return perms?.includes(permission) ?? false;
    }

    private recordEvent(type: WalletEventType, initiator: string, data: any): void {
        const event: WalletEvent = {
            id: `evt_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`,
            type,
            walletAddress: this.nodeId,
            initiator,
            data,
            timestamp: Date.now(),
            hlc: createHLC(this.nodeId)
        };
        this.events.push(event);

        // Keep only last 1000 events
        if (this.events.length > 1000) {
            this.events = this.events.slice(-1000);
        }
    }
}
