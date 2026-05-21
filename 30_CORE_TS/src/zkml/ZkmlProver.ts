/**
 * KAIRON Core - ZkmlProver
 * Abstract interface for zkML proof generation backends
 * 
 * Supports multiple backends: EZKL, Risc0, or Mock for testing
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    Groth16Proof,
    PublicInputs,
    ModelCommitment,
    ProverBackend,
    ThreatClassification
} from './types';

/**
 * Input features for threat detection model
 */
export interface ThreatFeatures {
    /** Opcode frequency distribution */
    opcodeFrequencies: Map<string, number>;
    /** Has SELFDESTRUCT opcode */
    hasSelfDestruct: boolean;
    /** Has DELEGATECALL opcode */
    hasDelegateCall: boolean;
    /** Control flow graph complexity */
    cfgComplexity: number;
    /** Number of external calls */
    externalCallCount: number;
    /** Deployer reputation score */
    deployerReputation: number;
    /** Contract bytecode hash */
    bytecodeHash: string;
}

/**
 * Proof generation result
 */
export interface ProofResult {
    proof: Groth16Proof;
    publicInputs: PublicInputs;
    provingTimeMs: number;
    circuitSize: number;
}

/**
 * Verification result
 */
export interface VerificationResult {
    valid: boolean;
    error?: string;
    verificationTimeMs: number;
}

/**
 * Abstract ZkmlProver interface
 * Implementations can use EZKL, Risc0, or other backends
 * 
 * CRITICAL: Verification is first-class. No proof without verification.
 */
export interface IZkmlProver {
    /** Backend type */
    readonly backend: ProverBackend;

    /** Check if this prover is production-ready (not a mock/stub) */
    isProductionReady(): boolean;

    /** Initialize the prover with model */
    initialize(modelPath: string): Promise<void>;

    /** Generate proof for threat assessment */
    prove(features: ThreatFeatures, modelCommitment: ModelCommitment): Promise<ProofResult>;

    /**
     * Verify a proof (FIRST-CLASS API - must be implemented)
     * 
     * CRITICAL: Verification failures are fatal, not logged.
     * A proof that fails verification is invalid and must be rejected.
     */
    verify(proof: Groth16Proof, publicInputs: PublicInputs, modelCommitment: ModelCommitment): Promise<VerificationResult>;

    /** Get prover statistics */
    getStats(): ProverStats;
}

export interface ProverStats {
    proofsGenerated: number;
    totalProvingTimeMs: number;
    averageProvingTimeMs: number;
    circuitsLoaded: number;
}

/**
 * Mock Prover for testing and development
 * 
 * STATUS: TESTING ONLY - NOT FOR PRODUCTION
 * 
 * Generates valid-looking proofs without actual ZK computation.
 * Use only for development and testing. Never claim ZKML capabilities
 * when using this prover.
 */
export class MockZkmlProver implements IZkmlProver {
    readonly backend = ProverBackend.MOCK;
    private stats: ProverStats = {
        proofsGenerated: 0,
        totalProvingTimeMs: 0,
        averageProvingTimeMs: 0,
        circuitsLoaded: 0
    };
    private modelHash: string = '';

    /**
     * Check if this prover is production-ready
     */
    isProductionReady(): boolean {
        return false; // Mock prover is never production-ready
    }

    async initialize(modelPath: string): Promise<void> {
        // Mock initialization
        this.modelHash = `model_${Date.now().toString(16)}`;
        this.stats.circuitsLoaded++;
        // In production, use structured logging instead of console.log
    }

    async prove(features: ThreatFeatures, modelCommitment: ModelCommitment): Promise<ProofResult> {
        const startTime = Date.now();

        // Simulate threat score computation
        const threatScore = this.computeThreatScore(features);
        const classification = this.classifyThreat(threatScore);

        // Generate mock proof (32 bytes each for A, B, C)
        const proof: Groth16Proof = {
            proofA: this.randomBytes(32),
            proofB: this.randomBytes(64), // B is larger in Groth16
            proofC: this.randomBytes(32)
        };

        const publicInputs: PublicInputs = {
            targetHash: features.bytecodeHash,
            modelHash: modelCommitment.weightHash,
            threatScore,
            threatClassification: classification,
            timestamp: Date.now(),
            hlc: {
                wallTime: Date.now(),
                logical: 0,
                nodeId: 'mock-prover'
            }
        };

        const provingTimeMs = Date.now() - startTime + Math.random() * 100;

        this.stats.proofsGenerated++;
        this.stats.totalProvingTimeMs += provingTimeMs;
        this.stats.averageProvingTimeMs =
            this.stats.totalProvingTimeMs / this.stats.proofsGenerated;

        return {
            proof,
            publicInputs,
            provingTimeMs,
            circuitSize: 1000000 // Mock 1M constraints
        };
    }

    /**
     * Verify a proof (Mock implementation - always returns valid for testing)
     * 
     * WARNING: This is a mock. In production, use real verification.
     */
    async verify(proof: Groth16Proof, publicInputs: PublicInputs, modelCommitment: ModelCommitment): Promise<VerificationResult> {
        const startTime = Date.now();
        
        // Mock verification: Check proof structure is valid
        if (!proof.proofA || !proof.proofB || !proof.proofC) {
            return {
                valid: false,
                error: 'Invalid proof structure',
                verificationTimeMs: Date.now() - startTime
            };
        }

        // Mock verification: Check public inputs match
        if (!publicInputs.targetHash || !publicInputs.modelHash) {
            return {
                valid: false,
                error: 'Invalid public inputs',
                verificationTimeMs: Date.now() - startTime
            };
        }

        // Mock: Always return valid (for testing only)
        // In production, this would perform actual ZK verification
        return {
            valid: true,
            verificationTimeMs: Date.now() - startTime
        };
    }

    getStats(): ProverStats {
        return { ...this.stats };
    }

    private computeThreatScore(features: ThreatFeatures): number {
        let score = 0;

        // Weight factors based on PoEMC spec
        if (features.hasSelfDestruct) score += 0.3;
        if (features.hasDelegateCall) score += 0.2;
        if (features.cfgComplexity > 100) score += 0.15;
        if (features.externalCallCount > 10) score += 0.1;
        if (features.deployerReputation < 0.3) score += 0.25;

        // Opcode analysis
        const suspiciousOpcodes = ['SELFDESTRUCT', 'DELEGATECALL', 'CREATE2'];
        for (const op of suspiciousOpcodes) {
            if ((features.opcodeFrequencies.get(op) || 0) > 0) {
                score += 0.05;
            }
        }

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

    private randomBytes(length: number): Uint8Array {
        const bytes = new Uint8Array(length);
        for (let i = 0; i < length; i++) {
            bytes[i] = Math.floor(Math.random() * 256);
        }
        return bytes;
    }
}

/**
 * EZKL Prover - Re-exported from ezkl module
 * 
 * STATUS: OPERATIONAL (when EZKL npm package is installed)
 * 
 * See: core/src/zkml/ezkl/EzklProver.ts for implementation
 */
export { EzklProver } from './ezkl/EzklProver';

/**
 * Factory for creating provers
 */
export function createProver(backend: ProverBackend): IZkmlProver {
    switch (backend) {
        case ProverBackend.MOCK:
            return new MockZkmlProver();
        case ProverBackend.EZKL:
            // Import dynamically to avoid errors if EZKL not installed
            try {
                const { EzklProver } = require('./ezkl/EzklProver');
                return new EzklProver();
            } catch (e) {
                throw new Error(
                    'EZKL prover not available. ' +
                    'Install EZKL: npm install ezkl --legacy-peer-deps'
                );
            }
        case ProverBackend.SNARKJS:
            try {
                const { SnarkjsProver } = require('./snarkjs/SnarkjsProver');
                return new SnarkjsProver();
            } catch (e) {
                throw new Error(
                    'Snarkjs prover not available. ' +
                    'Install snarkjs: npm install snarkjs'
                );
            }
        case ProverBackend.RISC0:
            throw new Error(
                'Risc0 integration not yet implemented. ' +
                'This backend is NON-OPERATIONAL. ' +
                'Do not use in production.'
            );
        default:
            return new MockZkmlProver();
    }
}
