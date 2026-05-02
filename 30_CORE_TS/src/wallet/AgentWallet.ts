/**
 * KAIRON Core - AgentWallet
 * Unified wallet interface for AI agents
 * 
 * Combines PermissionManager, MultiSigWallet, SessionKeys, and GaslessSponsor
 * into a single EIP-4337 compatible smart wallet abstraction.
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 * 
 * @governanceCritical
 * 
 * This module manages wallet authorization and permissions.
 * Changes to this code require security review.
 * 
 * Security Invariants:
 * - Wallet events are append-only (immutable)
 * - Permission checks are enforced before operations
 * - Multi-sig operations require threshold signatures
 */

import { HLC, createHLC, Identity } from '../types';
import {
    WalletRole,
    Permission,
    MultiSigConfig,
    SessionKeyConfig,
    SponsorConfig,
    UserOperation,
    OperationResult,
    WalletEvent,
    WalletEventType,
    DEFAULT_MULTISIG_CONFIG
} from './types';
import { PermissionManager, PermissionCheckResult } from './PermissionManager';
import { MultiSigWallet, PendingOperation } from './MultiSigWallet';
import { SessionKeyManager, SessionKeyEntry } from './SessionKey';
import { GaslessSponsor, SponsorshipResult } from './GaslessSponsor';
import { WalletEventStore } from '../storage/PersistenceAdapter';

/**
 * Wallet configuration
 */
export interface AgentWalletConfig {
    walletId: string;
    ownerAddress: string;
    ownerPublicKey: string;
    multiSig?: Partial<MultiSigConfig>;
    sessionKey?: Partial<SessionKeyConfig>;
    sponsor?: SponsorConfig;
}

/**
 * AgentWallet - Unified smart wallet for AI agents
 * 
 * Features:
 * - Role-based permission management
 * - Multi-signature operations
 * - Session keys for automated tasks
 * - Gasless transactions via sponsors
 */
export class AgentWallet {
    readonly walletId: string;
    private permissionManager: PermissionManager;
    private multiSig: MultiSigWallet;
    private sessionKeys: SessionKeyManager;
    private gaslessSponsor?: GaslessSponsor;
    private nonce: bigint = BigInt(0);
    private hlc: HLC;
    private readonly eventStore: WalletEventStore;

    /**
     * AgentWallet requires WalletEventStore. Persistence is mandatory.
     * 
     * SECURITY: No fallback. System must fail if persistence is not available.
     * 
     * @param config - Wallet configuration
     * @param eventStore - Required persistence store for wallet events
     * @throws Error if eventStore is not provided
     */
    constructor(config: AgentWalletConfig, eventStore: WalletEventStore) {
        if (!eventStore) {
            throw new Error(
                'AgentWallet requires WalletEventStore. ' +
                'Persistence is mandatory. System cannot operate without persistence.'
            );
        }

        this.walletId = config.walletId;
        this.hlc = createHLC(config.walletId);
        this.eventStore = eventStore;

        // Initialize components
        this.permissionManager = new PermissionManager(config.walletId);
        this.multiSig = new MultiSigWallet(this.permissionManager, config.multiSig);
        this.sessionKeys = new SessionKeyManager(config.sessionKey);

        if (config.sponsor) {
            this.gaslessSponsor = new GaslessSponsor(config.sponsor);
        }

        // Add owner as first signer
        this.permissionManager.addSigner(
            config.ownerAddress,
            config.ownerPublicKey,
            WalletRole.OWNER,
            config.ownerAddress
        );
        
        // Record initial event (async - will complete in init())
        // Cannot await in constructor, so defer to init()
    }

    /**
     * Initialize persistence (load events from storage)
     * 
     * Also records the initial SIGNER_ADDED event for the owner.
     */
    async init(): Promise<void> {
        await this.eventStore.init();
        
        // Record initial event for owner (deferred from constructor)
        await this.recordEvent(WalletEventType.SIGNER_ADDED, this.walletId, {
            address: this.walletId,
            role: WalletRole.OWNER
        });
    }

    // --- Signer Management ---

    /**
     * Add a new signer to the wallet
     */
    addSigner(
        address: string,
        publicKey: string,
        role: WalletRole,
        addedBy: string
    ): PendingOperation | OperationResult {
        // Check if caller can manage signers
        const check = this.permissionManager.hasPermission(addedBy, Permission.MANAGE_SIGNERS);
        if (!check.allowed) {
            return { success: false, error: check.reason, timestamp: Date.now() };
        }

        // For non-owners, require multi-sig
        if (role >= WalletRole.OPERATOR) {
            return this.multiSig.initiateOperation('ADD_SIGNER', { address, publicKey, role }, addedBy, true);
        }

        // Direct add for basic roles
        this.permissionManager.addSigner(address, publicKey, role, addedBy);
        return { success: true, operationHash: `add_${address}`, timestamp: Date.now() };
    }

    /**
     * Remove a signer from the wallet
     */
    removeSigner(address: string, removedBy: string): PendingOperation {
        return this.multiSig.initiateOperation('REMOVE_SIGNER', { address }, removedBy, true);
    }

    // --- Permission Management ---

    /**
     * Check if an address has a permission
     */
    hasPermission(address: string, permission: Permission): PermissionCheckResult {
        return this.permissionManager.hasPermission(address, permission);
    }

    /**
     * Grant custom permission
     */
    grantPermission(address: string, permission: Permission, grantedBy: string): OperationResult {
        const check = this.permissionManager.hasPermission(grantedBy, Permission.UPDATE_PERMISSIONS);
        if (!check.allowed) {
            return { success: false, error: check.reason, timestamp: Date.now() };
        }

        const success = this.permissionManager.grantPermission(address, permission, grantedBy);
        return { success, timestamp: Date.now() };
    }

    // --- Multi-Sig Operations ---

    /**
     * Initiate a multi-sig operation
     */
    initiateMultiSigOperation(
        operationType: string,
        payload: any,
        initiator: string,
        isAdmin: boolean = false
    ): PendingOperation {
        return this.multiSig.initiateOperation(operationType, payload, initiator, isAdmin);
    }

    /**
     * Sign a pending operation
     */
    signOperation(operationId: string, signerAddress: string, signature: Uint8Array) {
        return this.multiSig.addSignature(operationId, signerAddress, signature);
    }

    /**
     * Execute a multi-sig operation
     */
    async executeMultiSigOperation(operationId: string): Promise<OperationResult> {
        return this.multiSig.executeOperation(operationId);
    }

    /**
     * Get pending operations
     */
    getPendingOperations(): PendingOperation[] {
        return this.multiSig.getPendingOperations();
    }

    // --- Session Keys ---

    /**
     * Create a session key for automated operations
     */
    createSessionKey(
        ownerAddress: string,
        publicKey: string,
        permissions: Permission[],
        validityMs?: number
    ): SessionKeyEntry {
        // Verify owner can create session keys
        const check = this.permissionManager.hasPermission(ownerAddress, Permission.SUBMIT_THREAT_PROOF);
        if (!check.allowed) {
            throw new Error('Not authorized to create session keys');
        }

        const key = this.sessionKeys.createSessionKey(
            ownerAddress, publicKey, permissions, validityMs
        );

        await this.recordEvent(WalletEventType.SESSION_KEY_CREATED, ownerAddress, {
            sessionKeyId: key.id,
            permissions
        });

        return key;
    }

    /**
     * Use a session key for an operation
     */
    useSessionKey(sessionKeyId: string, permission: Permission): { valid: boolean; reason?: string } {
        return this.sessionKeys.useSessionKey(sessionKeyId, permission);
    }

    /**
     * Revoke a session key
     */
    async revokeSessionKey(sessionKeyId: string, revokedBy: string): Promise<boolean> {
        const success = this.sessionKeys.revokeSessionKey(sessionKeyId, revokedBy);
        if (success) {
            await this.recordEvent(WalletEventType.SESSION_KEY_REVOKED, revokedBy, { sessionKeyId });
        }
        return success;
    }

    // --- Gasless Transactions ---

    /**
     * Request gas sponsorship for an operation
     */
    requestSponsorship(
        agentAddress: string,
        operationType: string,
        estimatedGas: bigint
    ): SponsorshipResult {
        if (!this.gaslessSponsor) {
            return { approved: false, reason: 'Gasless sponsorship not configured' };
        }

        const request = this.gaslessSponsor.requestSponsorship(
            agentAddress, operationType, estimatedGas
        );
        return this.gaslessSponsor.evaluateSponsorship(request.id);
    }

    /**
     * Get remaining gas budget
     */
    getRemainingGasBudget(agentAddress: string): bigint {
        if (!this.gaslessSponsor) return BigInt(0);
        return this.gaslessSponsor.getRemainingBudget(agentAddress);
    }

    // --- Nonce & State ---

    /**
     * Get current nonce
     */
    getNonce(): bigint {
        return this.nonce;
    }

    /**
     * Increment nonce (after successful operation)
     */
    incrementNonce(): bigint {
        this.nonce++;
        return this.nonce;
    }

    /**
     * Get wallet HLC
     */
    getHLC(): HLC {
        return this.hlc;
    }

    // --- Query Methods ---

    /**
     * Get all signers
     */
    getSigners() {
        return this.permissionManager.getActiveSigners();
    }

    /**
     * Get signer count
     */
    getSignerCount(): number {
        return this.permissionManager.getSignerCount();
    }

    /**
     * Get multi-sig config
     */
    getMultiSigConfig() {
        return this.multiSig.getConfig();
    }

    /**
     * Get wallet events
     * 
     * Persistence is mandatory - always read from store.
     */
    async getEvents(limit: number = 100): Promise<WalletEvent[]> {
        return await this.eventStore.getEvents(this.walletId, limit);
    }

    /**
     * Get events since timestamp
     * 
     * Persistence is mandatory - always read from store.
     */
    async getEventsSince(since: number): Promise<WalletEvent[]> {
        return await this.eventStore.getEventsSince(this.walletId, since);
    }

    /**
     * Get wallet statistics
     */
    getStats(): {
        signersCount: number;
        ownersCount: number;
        pendingOperations: number;
        activeSessionKeys: number;
        nonce: bigint;
    } {
        return {
            signersCount: this.permissionManager.getSignerCount(),
            ownersCount: this.permissionManager.getOwnerCount(),
            pendingOperations: this.multiSig.getPendingOperations().length,
            activeSessionKeys: this.sessionKeys.getActiveKeyCount(),
            nonce: this.nonce
        };
    }

    // --- Private Methods ---

    private async recordEvent(type: WalletEventType, initiator: string, data: any): Promise<void> {
        this.hlc = createHLC(this.walletId, this.hlc);

        const event: WalletEvent = {
            id: `evt_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`,
            type,
            walletAddress: this.walletId,
            initiator,
            data,
            timestamp: Date.now(),
            hlc: this.hlc
        };

        // Persist event (append-only, idempotent)
        // Persistence is mandatory - no fallback
        try {
            await this.eventStore.appendEvent(this.walletId, event);
        } catch (error) {
            // Fail-closed: If persistence fails, this is a security event
            throw new Error(
                `Wallet event recording failed due to persistence error: ${error}. ` +
                `Event cannot be recorded. This is a security event.`
            );
        }
    }
}
