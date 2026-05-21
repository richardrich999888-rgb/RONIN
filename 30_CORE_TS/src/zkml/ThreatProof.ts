/**
 * KAIRON Core - ThreatProof
 * Integrates zkML proofs with existing ThreatDetector
 * 
 * Bridges KAIRON's ThreatDetector with PoEMC's zkML verification
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { HLC } from '../types';
import { ProofBundle, ProofBundleFactory } from './ProofBundle';
import { IZkmlProver, ThreatFeatures, createProver } from './ZkmlProver';
import { ProofRegistry } from './ProofRegistry';
import {
    ModelCommitment,
    ProverBackend,
    AgentProfile,
    AgentRole,
    ThreatClassification
} from './types';

/**
 * Threat assessment result with optional ZK proof
 */
export interface ThreatAssessment {
    /** Target identifier (contract address, transaction hash, etc.) */
    targetId: string;
    /** Computed threat score (0-1) */
    threatScore: number;
    /** Threat classification */
    classification: ThreatClassification;
    /** Associated proof bundle (if verification enabled) */
    proofBundle?: ProofBundle;
    /** Assessment timestamp */
    timestamp: number;
    /** HLC for causal ordering */
    hlc: HLC;
}

/**
 * ThreatProof configuration
 */
export interface ThreatProofConfig {
    /** Prover backend to use */
    backend: ProverBackend;
    /** Path to ML model */
    modelPath?: string;
    /** Enable proof generation */
    proofsEnabled: boolean;
    /** Agent identity for proof signing */
    agentId: string;
    /** Agent stake amount */
    stakeAmount: bigint;
}

const DEFAULT_CONFIG: ThreatProofConfig = {
    backend: ProverBackend.MOCK,
    proofsEnabled: true,
    agentId: 'default-agent',
    stakeAmount: BigInt(1000)
};

/**
 * ThreatProof - zkML-enabled threat assessment
 * 
 * Extends KAIRON's threat detection with cryptographic proofs
 * for verifiable, decentralized security monitoring.
 */
export class ThreatProof {
    private prover: IZkmlProver;
    private registry: ProofRegistry;
    private bundleFactory: ProofBundleFactory;
    private config: ThreatProofConfig;
    private modelCommitment: ModelCommitment;
    private hlcCounter: number = 0;

    constructor(
        registry: ProofRegistry,
        config: Partial<ThreatProofConfig> = {}
    ) {
        this.config = { ...DEFAULT_CONFIG, ...config };
        this.registry = registry;
        this.prover = createProver(this.config.backend);
        this.bundleFactory = new ProofBundleFactory(this.config.agentId);

        // Default model commitment
        this.modelCommitment = {
            weightHash: 'default_model_hash_' + Date.now().toString(16),
            architectureId: 'threat_detector_v1',
            version: '1.0.0',
            salt: new Uint8Array(16)
        };

        // Register agent with registry
        this.registerAgent();
    }

    /**
     * Initialize the prover with a model
     */
    async initialize(modelPath?: string): Promise<void> {
        const path = modelPath || this.config.modelPath || 'default_threat_model.onnx';
        await this.prover.initialize(path);
        console.log(`[ThreatProof] Initialized with model: ${path}`);
    }

    /**
     * Assess a target for threats with optional ZK proof
     */
    async assessThreat(
        targetId: string,
        features: ThreatFeatures
    ): Promise<ThreatAssessment> {
        const hlc = this.generateHLC();
        const timestamp = Date.now();

        if (!this.config.proofsEnabled) {
            // Basic assessment without proof
            const score = this.computeBasicThreatScore(features);
            return {
                targetId,
                threatScore: score,
                classification: this.classifyThreat(score),
                timestamp,
                hlc
            };
        }

        // Generate ZK proof
        const proofResult = await this.prover.prove(features, this.modelCommitment);

        // Create proof bundle
        const bundle = this.bundleFactory.create({
            proof: proofResult.proof,
            publicInputs: proofResult.publicInputs,
            taskId: `threat_${targetId}_${timestamp}`,
            hlc,
            signature: this.signBundle(proofResult.publicInputs)
        });

        // Submit to registry
        await this.registry.submitProof(bundle);

        return {
            targetId,
            threatScore: proofResult.publicInputs.threatScore,
            classification: proofResult.publicInputs.threatClassification,
            proofBundle: bundle,
            timestamp,
            hlc
        };
    }

    /**
     * Assess a smart contract bytecode
     */
    async assessContract(
        contractAddress: string,
        bytecode: Uint8Array
    ): Promise<ThreatAssessment> {
        // Extract features from bytecode
        const features = this.extractBytecodeFeatures(bytecode, contractAddress);
        return this.assessThreat(contractAddress, features);
    }

    /**
     * Get prover statistics
     */
    getProverStats() {
        return this.prover.getStats();
    }

    /**
     * Get registry statistics
     */
    getRegistryStats() {
        return this.registry.getStats();
    }

    // --- Private Methods ---

    private registerAgent(): void {
        const profile: AgentProfile = {
            identity: {
                id: this.config.agentId,
                publicKey: 'mock_public_key_' + this.config.agentId,
                claims: new Map()
            },
            role: AgentRole.THREAT_MONITOR,
            reputationScore: 1000,
            stakedAmount: this.config.stakeAmount,
            registeredAt: Date.now(),
            lastActiveAt: Date.now()
        };
        this.registry.registerAgent(profile);
    }

    private generateHLC(): HLC {
        this.hlcCounter++;
        return {
            wallTime: Date.now(),
            logical: this.hlcCounter,
            nodeId: this.config.agentId
        };
    }

    private computeBasicThreatScore(features: ThreatFeatures): number {
        let score = 0;
        if (features.hasSelfDestruct) score += 0.3;
        if (features.hasDelegateCall) score += 0.2;
        if (features.cfgComplexity > 100) score += 0.15;
        if (features.externalCallCount > 10) score += 0.1;
        if (features.deployerReputation < 0.3) score += 0.25;
        return Math.min(1, Math.max(0, score));
    }

    private classifyThreat(score: number): ThreatClassification {
        if (score >= 0.9) return ThreatClassification.MALICIOUS;
        if (score >= 0.8) return ThreatClassification.CRITICAL;
        if (score >= 0.6) return ThreatClassification.HIGH_RISK;
        if (score >= 0.4) return ThreatClassification.MEDIUM_RISK;
        if (score >= 0.2) return ThreatClassification.LOW_RISK;
        return ThreatClassification.BENIGN;
    }

    private signBundle(publicInputs: any): Uint8Array {
        // Simplified signing - in production would use Ed25519
        const data = JSON.stringify(publicInputs);
        const signature = new Uint8Array(64);
        for (let i = 0; i < 64; i++) {
            signature[i] = data.charCodeAt(i % data.length) ^ 0x55;
        }
        return signature;
    }

    private extractBytecodeFeatures(bytecode: Uint8Array, address: string): ThreatFeatures {
        // Simplified bytecode analysis
        const opcodeFrequencies = new Map<string, number>();
        let hasSelfDestruct = false;
        let hasDelegateCall = false;

        // EVM opcode detection (simplified)
        for (let i = 0; i < bytecode.length; i++) {
            const op = bytecode[i];
            if (op === 0xFF) hasSelfDestruct = true; // SELFDESTRUCT
            if (op === 0xF4) hasDelegateCall = true; // DELEGATECALL

            const opName = `OP_${op.toString(16).toUpperCase()}`;
            opcodeFrequencies.set(opName, (opcodeFrequencies.get(opName) || 0) + 1);
        }

        return {
            opcodeFrequencies,
            hasSelfDestruct,
            hasDelegateCall,
            cfgComplexity: bytecode.length / 100, // Simplified
            externalCallCount: opcodeFrequencies.get('OP_F1') || 0, // CALL
            deployerReputation: 0.5, // Default, would look up in production
            bytecodeHash: this.hashBytecode(bytecode)
        };
    }

    private hashBytecode(bytecode: Uint8Array): string {
        // Simple hash for demonstration
        let hash = 0;
        for (let i = 0; i < bytecode.length; i++) {
            hash = ((hash << 5) - hash) + bytecode[i];
            hash = hash & hash;
        }
        return '0x' + Math.abs(hash).toString(16).padStart(16, '0');
    }
}
