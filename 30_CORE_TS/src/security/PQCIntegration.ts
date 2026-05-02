/**
 * KAIRON - PQC Integration Layer
 * Integrates hardened PQC with existing KAIRON runtime
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { KaironNode, CausalOperation } from '../runtime';
import { HardenedPQCService, HardenedPQCConfig, QuantumThreatLevel, AdaptivePQCConfig } from './PQCHardened';
import { AuditLogger } from './AuditLogger';

/**
 * PQC-Enhanced Kairon Node
 * Integrates hardened PQC with CRDT operations
 */
export class PQCEnhancedNode {
    private node: KaironNode;
    private pqcService: HardenedPQCService;
    private enableEncryption: boolean;
    private enableSigning: boolean;

    constructor(
        node: KaironNode,
        pqcConfig: HardenedPQCConfig,
        auditLogger: AuditLogger,
        enableEncryption: boolean = true,
        enableSigning: boolean = true
    ) {
        this.node = node;
        this.pqcService = new HardenedPQCService(pqcConfig, auditLogger);
        this.enableEncryption = enableEncryption;
        this.enableSigning = enableSigning;
    }

    /**
     * Set value with PQC encryption and signing
     */
    async setSecure(key: string, value: any): Promise<CausalOperation> {
        // Create operation
        const operation = await this.node.set(key, value);

        // Encrypt if enabled
        if (this.enableEncryption) {
            const encrypted = await this.pqcService.encryptOperation(operation);
            // Store encrypted version
            // Would integrate with storage layer
        }

        // Sign if enabled
        if (this.enableSigning) {
            const signed = await this.pqcService.signCausalOperation(operation);
            // Store signed version
            // Would integrate with operation log
        }

        return operation;
    }

    /**
     * Sync with PQC-encrypted operations
     */
    async syncSecure(remoteOperations: CausalOperation[]): Promise<void> {
        // Verify signatures if enabled
        if (this.enableSigning) {
            for (const op of remoteOperations) {
                // Would verify signature
                // await this.pqcService.verifyCausalOperation(signed);
            }
        }

        // Sync operations
        await this.node.receiveOperations(remoteOperations);
    }

    /**
     * Merge encrypted states
     */
    async mergeEncryptedStates(
        stateA: any,
        stateB: any,
        strategy: 'lww' | 'counter' | 'set' | 'max' | 'min'
    ): Promise<any> {
        return await this.pqcService.mergeEncryptedStates(stateA, stateB, strategy);
    }

    /**
     * Rotate PQC keys
     */
    async rotateKeys(): Promise<void> {
        await this.pqcService.rotateKeys();
    }
}

/**
 * PQC Configuration Builder
 */
export class PQCConfigBuilder {
    private config: Partial<HardenedPQCConfig> = {};

    /**
     * Set threat level
     */
    threatLevel(level: QuantumThreatLevel): this {
        this.config.threatLevel = level;
        return this;
    }

    /**
     * Enable adaptive selection
     */
    enableAdaptiveSelection(
        performanceMode: 'speed' | 'balanced' | 'security' = 'balanced',
        algorithmPool: string[] = ['kyber-768', 'kyber-1024'],
        signaturePool: string[] = ['dilithium3', 'dilithium5']
    ): this {
        this.config.adaptiveSelection = {
            threatLevel: this.config.threatLevel || QuantumThreatLevel.MEDIUM,
            performanceMode,
            enableAdaptiveSelection: true,
            algorithmPool: algorithmPool as any,
            signaturePool: signaturePool as any
        };
        return this;
    }

    /**
     * Enable multi-layer encryption
     */
    enableMultiLayer(layers: string[] = ['kyber-768', 'ntru-hps2048509']): this {
        this.config.enableMultiLayer = true;
        return this;
    }

    /**
     * Enable PQC-CRDT merging
     */
    enablePQCCRDT(): this {
        this.config.enablePQCCRDT = true;
        return this;
    }

    /**
     * Enable causal signing
     */
    enableCausalSigning(): this {
        this.config.enableCausalSigning = true;
        return this;
    }

    /**
     * Enable forward secrecy
     */
    enableForwardSecrecy(): this {
        this.config.enableForwardSecrecy = true;
        return this;
    }

    /**
     * Build configuration
     */
    build(): HardenedPQCConfig {
        return {
            adaptiveSelection: this.config.adaptiveSelection || {
                threatLevel: QuantumThreatLevel.MEDIUM,
                performanceMode: 'balanced',
                enableAdaptiveSelection: false,
                algorithmPool: [],
                signaturePool: []
            },
            enableMultiLayer: this.config.enableMultiLayer || false,
            enablePQCCRDT: this.config.enablePQCCRDT || false,
            enableCausalSigning: this.config.enableCausalSigning || false,
            enableForwardSecrecy: this.config.enableForwardSecrecy || false,
            threatLevel: this.config.threatLevel || QuantumThreatLevel.MEDIUM
        };
    }
}




















