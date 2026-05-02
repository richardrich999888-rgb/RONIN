/**
 * KAIRON - Hardened KaironNode with Enhanced Features
 * Integrates Causal Proof System, Self-Healing, and Multi-Dimensional Conflict Resolution
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value, HLC, Identity, V } from '../types';
import { KaironNode, CausalOperation, PeerConnection, SyncResult } from '../runtime';
import { CausalProofSystem, OperationProof, BatchProof } from '../security/CausalProofSystem';
import { SelfHealingState, SelfHealingConfig, ConflictPrediction, HealingAction } from './SelfHealingState';
import { MultiDimensionalConflictResolution, MDCRConfig, ConflictAnalysis, ResolutionResult } from './MultiDimensionalConflictResolution';
import { MLEngine } from '../ai/MLEngine';
import { AuditLogger, AuditEventType } from '../security/AuditLogger';
import { RateLimiter } from '../security/RateLimiter';
import { OperationSigner } from '../security/OperationSigner';
import { InputValidator } from '../security/InputValidator';

export interface HardenedNodeConfig {
    // Core settings
    nodeId: string;
    identity: Identity;

    // Feature flags
    enableProofs: boolean;
    enableSelfHealing: boolean;
    enableMDCR: boolean;
    enableML: boolean;
    enableSigning: boolean;
    enableRateLimiting: boolean;

    // Security settings
    signingSecret?: string;
    maxOperationsPerSecond?: number;
    maxOperationsPerMinute?: number;
    maxKeyLength?: number;
    maxValueSize?: number; // bytes

    // Self-healing settings
    selfHealingConfig?: Partial<SelfHealingConfig>;

    // MDCR settings
    mdcrConfig?: Partial<MDCRConfig>;

    // Resource limits
    maxOperations?: number;
    maxPeers?: number;
    maxPendingOperations?: number;

    // Logging
    enableAuditLogging?: boolean;
    auditLogger?: AuditLogger;
}

export interface OperationResult {
    operation: CausalOperation;
    proof?: OperationProof;
    prediction?: ConflictPrediction;
    healingActions?: HealingAction[];
}

export interface SyncResultEnhanced extends SyncResult {
    proofs?: BatchProof[];
    conflicts?: ConflictAnalysis[];
    resolutions?: ResolutionResult[];
    healingActions?: HealingAction[];
}

export class HardenedKaironNode {
    private node: KaironNode;
    private config: Required<HardenedNodeConfig>;

    // Enhanced features
    private proofSystem?: CausalProofSystem;
    private selfHealing?: SelfHealingState;
    private mdcr?: MultiDimensionalConflictResolution;
    private mlEngine?: MLEngine;
    private signer?: OperationSigner;
    private rateLimiter?: RateLimiter;
    private auditLogger: AuditLogger;
    private validator: InputValidator;

    // Resource tracking
    private operationCount: number = 0;
    private operationTimestamps: number[] = [];
    private peerCount: number = 0;

    constructor(config: HardenedNodeConfig) {
        // Validate configuration
        this.validateConfig(config);

        // Create base node
        this.node = new KaironNode(config.nodeId, config.identity);

        // Set defaults
        this.config = {
            nodeId: config.nodeId,
            identity: config.identity,
            enableProofs: config.enableProofs ?? true,
            enableSelfHealing: config.enableSelfHealing ?? true,
            enableMDCR: config.enableMDCR ?? true,
            enableML: config.enableML ?? true,
            enableSigning: config.enableSigning ?? true,
            enableRateLimiting: config.enableRateLimiting ?? true,
            signingSecret: config.signingSecret ?? '',
            maxOperationsPerSecond: config.maxOperationsPerSecond ?? 1000,
            maxOperationsPerMinute: config.maxOperationsPerMinute ?? 10000,
            maxKeyLength: config.maxKeyLength ?? 1000,
            maxValueSize: config.maxValueSize ?? 10 * 1024 * 1024, // 10MB
            maxOperations: config.maxOperations ?? 100000,
            maxPeers: config.maxPeers ?? 100,
            maxPendingOperations: config.maxPendingOperations ?? 10000,
            enableAuditLogging: config.enableAuditLogging ?? true,
            auditLogger: config.auditLogger ?? new AuditLogger(),
            selfHealingConfig: config.selfHealingConfig ?? {},
            mdcrConfig: config.mdcrConfig ?? {}
        };

        this.auditLogger = this.config.auditLogger;

        // Initialize input validator
        this.validator = new InputValidator({
            maxKeyLength: this.config.maxKeyLength,
            maxValueSize: this.config.maxValueSize
        });

        // Initialize enhanced features
        this.initializeFeatures();

        // Log initialization
        this.auditLogger.logSecurityEvent(
            'NODE_INITIALIZED',
            `Hardened node ${config.nodeId} initialized with features: proofs=${this.config.enableProofs}, healing=${this.config.enableSelfHealing}, mdcr=${this.config.enableMDCR}`,
            config.nodeId
        );
    }

    /**
     * Validate configuration
     */
    private validateConfig(config: HardenedNodeConfig): void {
        if (!config.nodeId || typeof config.nodeId !== 'string') {
            throw new Error('nodeId must be a non-empty string');
        }
        if (config.nodeId.length > 255) {
            throw new Error('nodeId exceeds maximum length (255 characters)');
        }
        if (!config.identity) {
            throw new Error('identity is required');
        }
        if (config.maxKeyLength && config.maxKeyLength < 1) {
            throw new Error('maxKeyLength must be at least 1');
        }
        if (config.maxValueSize && config.maxValueSize < 1) {
            throw new Error('maxValueSize must be at least 1');
        }
        if (config.maxOperations && config.maxOperations < 1) {
            throw new Error('maxOperations must be at least 1');
        }
    }

    /**
     * Initialize enhanced features
     */
    private initializeFeatures(): void {
        // Initialize Causal Proof System
        if (this.config.enableProofs) {
            this.proofSystem = new CausalProofSystem();
        }

        // Initialize ML Engine
        if (this.config.enableML) {
            this.mlEngine = new MLEngine({
                enablePredictiveConflicts: this.config.enableSelfHealing,
                enableAnomalyDetection: true,
                enableAutoOptimization: true
            });
        }

        // Initialize Self-Healing State
        if (this.config.enableSelfHealing && this.mlEngine) {
            this.selfHealing = new SelfHealingState(
                {
                    enablePredictiveHealing: true,
                    enableMLPredictions: true,
                    conflictThreshold: 0.7,
                    healingInterval: 60000,
                    ...this.config.selfHealingConfig
                },
                this.mlEngine
            );
        }

        // Initialize Multi-Dimensional Conflict Resolution
        if (this.config.enableMDCR && this.mlEngine) {
            this.mdcr = new MultiDimensionalConflictResolution(
                {
                    enableMLResolution: true,
                    enableSemanticAnalysis: true,
                    enableUserContext: true,
                    learningRate: 0.1,
                    minConfidence: 0.6,
                    ...this.config.mdcrConfig
                },
                this.mlEngine
            );
        }

        // Initialize Operation Signer
        if (this.config.enableSigning && this.config.signingSecret) {
            this.signer = new OperationSigner(this.config.signingSecret, this.config.nodeId);
        }

        // Initialize Rate Limiter
        if (this.config.enableRateLimiting) {
            this.rateLimiter = new RateLimiter({
                requestsPerSecond: this.config.maxOperationsPerSecond!,
                requestsPerMinute: this.config.maxOperationsPerMinute!
            });
        }
    }

    /**
     * Validate key
     */
    private validateKey(key: string): void {
        const result = this.validator.validateKey(key);
        if (!result.valid) {
            throw new Error(`Invalid key: ${result.errors.join(', ')}`);
        }
        if (result.warnings.length > 0) {
            this.auditLogger.log(
                AuditEventType.SECURITY_EVENT,
                { warnings: result.warnings, key },
                this.config.nodeId
            );
        }
    }

    /**
     * Validate value
     */
    private validateValue(value: Value): void {
        const result = this.validator.validateValue(value);
        if (!result.valid) {
            throw new Error(`Invalid value: ${result.errors.join(', ')}`);
        }
        if (result.warnings.length > 0) {
            this.auditLogger.log(
                AuditEventType.SECURITY_EVENT,
                { warnings: result.warnings },
                this.config.nodeId
            );
        }
    }

    /**
     * Check rate limits
     */
    private async checkRateLimit(): Promise<void> {
        if (!this.rateLimiter) return;

        const result = this.rateLimiter.isAllowed(this.config.nodeId);
        if (!result.allowed) {
            this.auditLogger.logSecurityEvent(
                'RATE_LIMIT_EXCEEDED',
                `Rate limit exceeded: retry after ${result.retryAfter}s`,
                this.config.nodeId
            );
            throw new Error(`Rate limit exceeded: retry after ${result.retryAfter}s`);
        }
    }

    /**
     * Track operation
     */
    private trackOperation(): void {
        this.operationCount++;
        const now = Date.now();
        this.operationTimestamps.push(now);

        // Clean old timestamps (keep last minute)
        this.operationTimestamps = this.operationTimestamps.filter(
            ts => now - ts < 60000
        );

        // Check resource limits
        if (this.operationCount > this.config.maxOperations!) {
            throw new Error(`Maximum operations limit reached (${this.config.maxOperations})`);
        }
    }

    /**
     * Set value with enhanced features
     */
    async set(key: string, value: Value): Promise<OperationResult> {
        try {
            // Validate inputs
            this.validateKey(key);
            this.validateValue(value);

            // Check rate limits
            await this.checkRateLimit();

            // Track operation
            this.trackOperation();

            // Predict conflicts if self-healing enabled
            let prediction: ConflictPrediction | undefined;
            let healingActions: HealingAction[] = [];

            if (this.selfHealing) {
                const currentState = this.getCurrentState();
                const operations = [{
                    id: 'pending',
                    type: 'set' as const,
                    key,
                    payload: value,
                    clock: this.node.getClock(),
                    identity: this.config.identity.id,
                    deps: [],
                    hash: ''
                }];

                const predictions = await this.selfHealing.predictConflicts(
                    operations as any,
                    currentState
                );

                if (predictions.length > 0) {
                    prediction = predictions[0];
                    healingActions = await this.selfHealing.healState(predictions, currentState);
                }
            }

            // Execute operation
            const operation = await this.node.set(key, value);

            // Sign operation if signing enabled
            if (this.signer) {
                await this.signer.sign(operation as any);
            }

            // Generate proof if proofs enabled
            let proof: OperationProof | undefined;
            if (this.proofSystem) {
                proof = this.proofSystem.generateOperationProof(
                    operation.id,
                    operation.hash,
                    operation.deps,
                    operation.clock,
                    undefined // signature would be added here
                );
            }

            // Log operation
            this.auditLogger.log(
                AuditEventType.OPERATION,
                { opType: 'SET', key, operationId: operation.id, hasProof: !!proof },
                this.config.nodeId
            );

            return {
                operation,
                proof,
                prediction,
                healingActions
            };
        } catch (error) {
            this.auditLogger.logSecurityEvent(
                'OPERATION_FAILED',
                `Set operation failed: ${error instanceof Error ? error.message : String(error)}`,
                this.config.nodeId
            );
            throw error;
        }
    }

    /**
     * Get value
     */
    get(key: string): Value | undefined {
        try {
            this.validateKey(key);
            return this.node.get(key);
        } catch (error) {
            this.auditLogger.logSecurityEvent(
                'OPERATION_FAILED',
                `Get operation failed: ${error instanceof Error ? error.message : String(error)}`,
                this.config.nodeId
            );
            throw error;
        }
    }

    /**
     * Delete value with enhanced features
     */
    async delete(key: string): Promise<OperationResult> {
        try {
            this.validateKey(key);
            await this.checkRateLimit();
            this.trackOperation();

            const operation = await this.node.delete(key);

            // Sign operation if signing enabled
            if (this.signer) {
                await this.signer.sign(operation as any);
            }

            // Generate proof if proofs enabled
            let proof: OperationProof | undefined;
            if (this.proofSystem) {
                proof = this.proofSystem.generateOperationProof(
                    operation.id,
                    operation.hash,
                    operation.deps,
                    operation.clock
                );
            }

            this.auditLogger.log(
                AuditEventType.OPERATION,
                { opType: 'DELETE', key, operationId: operation.id },
                this.config.nodeId
            );

            return { operation, proof };
        } catch (error) {
            this.auditLogger.logSecurityEvent(
                'OPERATION_FAILED',
                `Delete operation failed: ${error instanceof Error ? error.message : String(error)}`,
                this.config.nodeId
            );
            throw error;
        }
    }

    /**
     * Merge value with enhanced conflict resolution
     */
    async merge(key: string, value: Value, strategy: string = 'lww'): Promise<OperationResult> {
        try {
            this.validateKey(key);
            this.validateValue(value);
            await this.checkRateLimit();
            this.trackOperation();

            // Use MDCR if enabled and conflict detected
            if (this.mdcr) {
                const currentState = this.getCurrentState();
                const existingOps = this.node.getChanges({ wallTime: 0, logical: 0, nodeId: '' });
                const keyOps = existingOps.filter(op => op.key === key);

                if (keyOps.length > 0) {
                    // Analyze conflict
                    const analysis = await this.mdcr.analyzeConflict(
                        key,
                        [...keyOps, {
                            id: 'pending',
                            type: 'merge' as const,
                            key,
                            payload: value,
                            clock: this.node.getClock(),
                            identity: this.config.identity.id,
                            deps: [],
                            hash: ''
                        }] as any,
                        currentState
                    );

                    // Resolve conflict
                    if (analysis.confidence > 0.6) {
                        const resolution = await this.mdcr.resolveConflict(analysis);
                        // Use resolved strategy
                        strategy = resolution.strategy;
                    }
                }
            }

            const operation = await this.node.merge(key, value, strategy);

            // Sign operation if signing enabled
            if (this.signer) {
                await this.signer.sign(operation as any);
            }

            // Generate proof if proofs enabled
            let proof: OperationProof | undefined;
            if (this.proofSystem) {
                proof = this.proofSystem.generateOperationProof(
                    operation.id,
                    operation.hash,
                    operation.deps,
                    operation.clock
                );
            }

            this.auditLogger.log(
                AuditEventType.OPERATION,
                { opType: 'MERGE', key, operationId: operation.id, strategy },
                this.config.nodeId
            );

            return { operation, proof };
        } catch (error) {
            this.auditLogger.logSecurityEvent(
                'OPERATION_FAILED',
                `Merge operation failed: ${error instanceof Error ? error.message : String(error)}`,
                this.config.nodeId
            );
            throw error;
        }
    }

    /**
     * Receive operations with enhanced conflict resolution
     */
    async receiveOperations(ops: CausalOperation[]): Promise<SyncResultEnhanced> {
        try {
            // Validate operations and verify signatures
            for (const op of ops) {
                this.validateKey(op.key);
                this.validateValue(op.payload);

                // Critical Security Fix: Verify signatures if signing is enabled
                if (this.config.enableSigning && this.signer) {
                    const signedOp = op as any;
                    if (!signedOp.signature) {
                        this.auditLogger.logSecurityEvent('SIGNATURE_MISSING', `Missing signature for operation ${op.id}`, this.config.nodeId);
                        throw new Error(`Security verification failed: Operation ${op.id} is not signed`);
                    }

                    const isValid = await this.signer.verify(signedOp);
                    if (!isValid) {
                        this.auditLogger.logSecurityEvent('SIGNATURE_INVALID', `Invalid signature for operation ${op.id}`, this.config.nodeId);
                        throw new Error(`Security verification failed: Operation ${op.id} has invalid signature`);
                    }
                }
            }

            // Verify proofs if enabled (simplified - would need proper access in production)
            // Note: Proof verification would be done through proper API in production

            // Predict conflicts
            let predictions: ConflictPrediction[] = [];
            let healingActions: HealingAction[] = [];

            if (this.selfHealing) {
                const currentState = this.getCurrentState();
                predictions = await this.selfHealing.predictConflicts(ops as any, currentState);
                if (predictions.length > 0) {
                    healingActions = await this.selfHealing.healState(predictions, currentState);
                }
            }

            // Resolve conflicts using MDCR
            let conflicts: ConflictAnalysis[] = [];
            let resolutions: ResolutionResult[] = [];

            if (this.mdcr) {
                const currentState = this.getCurrentState();
                for (const op of ops) {
                    const existingOps = this.node.getChanges({ wallTime: 0, logical: 0, nodeId: '' });
                    const keyOps = existingOps.filter(existing => existing.key === op.key);

                    if (keyOps.length > 0) {
                        const analysis = await this.mdcr.analyzeConflict(
                            op.key,
                            [...keyOps, op] as any,
                            currentState
                        );
                        conflicts.push(analysis);

                        if (analysis.confidence > 0.6) {
                            const resolution = await this.mdcr.resolveConflict(analysis);
                            resolutions.push(resolution);
                        }
                    }
                }
            }

            // Receive operations
            const result = await this.node.receiveOperations(ops);

            // Record conflicts for learning
            if (this.selfHealing && conflicts.length > 0) {
                for (const conflict of conflicts) {
                    this.selfHealing.recordConflict(
                        conflict.key,
                        'concurrent_modification',
                        conflict.recommendedStrategy,
                        conflict.operations as any
                    );
                }
            }

            // Generate batch proof if proofs enabled
            let proofs: BatchProof[] | undefined;
            if (this.proofSystem && ops.length > 0) {
                const batchProof = this.proofSystem.generateBatchProof(ops.map(op => op.id));
                proofs = [batchProof];
            }

            return {
                ...result,
                proofs,
                conflicts,
                resolutions,
                healingActions
            };
        } catch (error) {
            this.auditLogger.logSecurityEvent(
                'SYNC_FAILED',
                `Receive operations failed: ${error instanceof Error ? error.message : String(error)}`,
                this.config.nodeId
            );
            throw error;
        }
    }

    /**
     * Connect to peer with enhanced security
     */
    async connect(peer: PeerConnection): Promise<void> {
        try {
            // Check peer limit
            if (this.peerCount >= this.config.maxPeers!) {
                throw new Error(`Maximum peer limit reached (${this.config.maxPeers})`);
            }

            await this.node.connect(peer);
            this.peerCount++;

            this.auditLogger.logSecurityEvent(
                'PEER_CONNECTED',
                `Connected to peer ${peer.nodeId}`,
                this.config.nodeId
            );
        } catch (error) {
            this.auditLogger.logSecurityEvent(
                'PEER_CONNECTION_FAILED',
                `Failed to connect to peer: ${error instanceof Error ? error.message : String(error)}`,
                this.config.nodeId
            );
            throw error;
        }
    }

    /**
     * Get current state as Map
     */
    private getCurrentState(): Map<string, Value> {
        const state = new Map<string, Value>();
        // Query all keys (using prefix query with empty prefix)
        const allKeys = this.node.query('');
        for (const [key, value] of allKeys) {
            state.set(key, value);
        }
        return state;
    }

    /**
     * Get statistics
     */
    getStats(): {
        operationCount: number;
        operationsPerMinute: number;
        peerCount: number;
        pendingOperations: number;
        proofStats?: any;
        healingStats?: any;
    } {
        const now = Date.now();
        const recentOps = this.operationTimestamps.filter(ts => now - ts < 60000).length;

        return {
            operationCount: this.operationCount,
            operationsPerMinute: recentOps,
            peerCount: this.peerCount,
            pendingOperations: this.node.getPendingCount(),
            proofStats: this.proofSystem?.getStats(),
            healingStats: this.selfHealing?.getStats()
        };
    }

    /**
     * Get node ID
     */
    getNodeId(): string {
        return this.config.nodeId;
    }

    /**
     * Get base node (for compatibility)
     */
    getBaseNode(): KaironNode {
        return this.node;
    }

    /**
     * Cleanup resources
     */
    destroy(): void {
        if (this.selfHealing) {
            this.selfHealing.destroy();
        }
        this.auditLogger.logSecurityEvent(
            'NODE_DESTROYED',
            `Node ${this.config.nodeId} destroyed`,
            this.config.nodeId
        );
    }
}

