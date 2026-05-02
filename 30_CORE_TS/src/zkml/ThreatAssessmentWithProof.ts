/**
 * KAIRON - Threat Assessment with ZK Proof
 * 
 * Integration layer for ZKML-backed threat assessments
 * 
 * CRITICAL: Verifies proof before using threat score
 * 
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import {
    IZkmlProver,
    ThreatFeatures,
    ModelCommitment,
    ProofResult,
    VerificationResult,
    ThreatClassification
} from './types';
import { IntelligenceGraph } from '../sig/IntelligenceGraph';
import { ConfidenceLevel } from '../sig/types';

/**
 * Threat assessment with ZK proof
 */
export interface ThreatAssessmentWithProof {
    nodeId: string;
    threatScore: number;
    classification: ThreatClassification;
    confidence: ConfidenceLevel;
    proof: ProofResult;
    verification: VerificationResult;
    proverId: string;
    proofId: string;
}

/**
 * Assess threat with ZKML proof and update IntelligenceGraph
 * 
 * CRITICAL: This is the minimal trust path integration point.
 * 
 * Flow:
 * 1. Extract features
 * 2. Generate proof
 * 3. Verify proof (MANDATORY)
 * 4. If verified → update graph
 * 5. If verification fails → HARD FAIL
 */
export class ThreatAssessmentWithProofManager {
    constructor(
        private prover: IZkmlProver,
        private graph: IntelligenceGraph,
        private modelCommitment: ModelCommitment
    ) {
        // Verify prover is production-ready
        if (!prover.isProductionReady()) {
            throw new Error(
                'Prover is not production-ready. ' +
                'Cannot perform ZKML-backed threat assessments.'
            );
        }
    }

    /**
     * Assess threat and update graph (with proof verification)
     * 
     * CRITICAL: Verification is mandatory. Fail-hard on failure.
     */
    async assessAndUpdate(
        nodeId: string,
        features: ThreatFeatures,
        proverId: string = 'ezkl-prover'
    ): Promise<ThreatAssessmentWithProof> {
        // Step 1: Generate proof
        const proofResult = await this.prover.prove(features, this.modelCommitment);

        // Step 2: Verify proof (MANDATORY - FIRST-CLASS)
        let verification: VerificationResult;
        try {
            verification = await this.prover.verify(
                proofResult.proof,
                proofResult.publicInputs,
                this.modelCommitment
            );
        } catch (error) {
            // CRITICAL: Verification failure is fatal
            throw new Error(
                `ZKML proof verification failed - threat assessment REJECTED. ` +
                `Node ${nodeId} will NOT be updated. ` +
                `Error: ${error}`
            );
        }

        // Step 3: Verify verification result
        if (!verification.valid) {
            throw new Error(
                `ZKML proof verification failed - threat assessment REJECTED. ` +
                `Node ${nodeId} will NOT be updated. ` +
                `Verification error: ${verification.error || 'Unknown error'}`
            );
        }

        // Step 4: Only now update graph (proof is verified)
        const proofId = `proof_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`;
        
        const alert = this.graph.updateNodeThreat(
            nodeId,
            proofResult.publicInputs.threatScore,
            proofResult.publicInputs.threatClassification,
            ConfidenceLevel.HIGH, // ZK proofs have high confidence
            proverId,
            proofId
        );

        return {
            nodeId,
            threatScore: proofResult.publicInputs.threatScore,
            classification: proofResult.publicInputs.threatClassification,
            confidence: ConfidenceLevel.HIGH,
            proof: proofResult,
            verification,
            proverId,
            proofId
        };
    }
}
