/**
 * KAIRON - Threat Assessment with Proof Tests
 * 
 * Tests for the integration layer: verify before update
 */

import { ThreatAssessmentWithProofManager } from '../../src/zkml/ThreatAssessmentWithProof';
import { IZkmlProver, ThreatFeatures, ModelCommitment, ProofResult, VerificationResult, Groth16Proof, PublicInputs, ProverBackend, ThreatClassification } from '../../src/zkml/types';
import { IntelligenceGraph } from '../../src/sig/IntelligenceGraph';
import { HLC } from '../../src/types';

describe('Threat Assessment with Proof - Integration', () => {
    let mockProver: IZkmlProver;
    let graph: IntelligenceGraph;
    let manager: ThreatAssessmentWithProofManager;
    const modelCommitment: ModelCommitment = {
        weightHash: 'test_model_hash',
        architectureId: 'threat-detection-v1',
        version: '1.0.0',
        salt: new Uint8Array(32)
    };

    beforeEach(async () => {
        graph = new IntelligenceGraph();
        await graph.addNode('test-node', 'contract');

        // Create mock prover that is "production-ready" for testing
        mockProver = {
            backend: ProverBackend.MOCK,
            isProductionReady: () => true, // Mock as production-ready for integration test
            initialize: async () => {},
            prove: async (features: ThreatFeatures, commitment: ModelCommitment): Promise<ProofResult> => {
                return {
                    proof: {
                        proofA: new Uint8Array(32),
                        proofB: new Uint8Array(64),
                        proofC: new Uint8Array(32)
                    },
                    publicInputs: {
                        targetHash: features.bytecodeHash,
                        modelHash: commitment.weightHash,
                        threatScore: 0.7,
                        threatClassification: ThreatClassification.HIGH_RISK,
                        timestamp: Date.now(),
                        hlc: HLC.now('test-prover')
                    },
                    provingTimeMs: 100,
                    circuitSize: 1000000
                };
            },
            verify: async (proof: Groth16Proof, publicInputs: PublicInputs, commitment: ModelCommitment): Promise<VerificationResult> => {
                // Mock verification - always valid for this test
                return {
                    valid: true,
                    verificationTimeMs: 50
                };
            },
            getStats: () => ({
                proofsGenerated: 0,
                totalProvingTimeMs: 0,
                averageProvingTimeMs: 0,
                circuitsLoaded: 0
            })
        };

        manager = new ThreatAssessmentWithProofManager(mockProver, graph, modelCommitment);
    });

    /**
     * Test: Manager rejects non-production-ready prover
     */
    test('threat_assessment_rejects_non_production_prover', () => {
        const nonProductionProver: IZkmlProver = {
            ...mockProver,
            isProductionReady: () => false
        };

        expect(() => {
            new ThreatAssessmentWithProofManager(nonProductionProver, graph, modelCommitment);
        }).toThrow('not production-ready');
    });

    /**
     * Test: Assess and update succeeds with valid proof
     */
    test('threat_assessment_succeeds_with_valid_proof', async () => {
        const features: ThreatFeatures = {
            opcodeFrequencies: new Map(),
            hasSelfDestruct: true,
            hasDelegateCall: false,
            cfgComplexity: 50,
            externalCallCount: 5,
            deployerReputation: 0.3,
            bytecodeHash: '0xabc123'
        };

        const result = await manager.assessAndUpdate('test-node', features);

        expect(result.verification.valid).toBe(true);
        expect(result.threatScore).toBe(0.7);
        expect(result.classification).toBe(ThreatClassification.HIGH_RISK);

        // Verify graph was updated
        const node = graph.getNode('test-node');
        expect(node?.threatScore).toBe(0.7);
    });

    /**
     * Test: Assess fails if verification fails
     */
    test('threat_assessment_fails_if_verification_fails', async () => {
        const failingProver: IZkmlProver = {
            ...mockProver,
            verify: async () => {
                return {
                    valid: false,
                    error: 'Proof verification failed',
                    verificationTimeMs: 50
                };
            }
        };

        const failingManager = new ThreatAssessmentWithProofManager(failingProver, graph, modelCommitment);

        const features: ThreatFeatures = {
            opcodeFrequencies: new Map(),
            hasSelfDestruct: false,
            hasDelegateCall: false,
            cfgComplexity: 10,
            externalCallCount: 0,
            deployerReputation: 0.5,
            bytecodeHash: '0x123'
        };

        await expect(
            failingManager.assessAndUpdate('test-node', features)
        ).rejects.toThrow('verification failed - threat assessment REJECTED');

        // Verify graph was NOT updated
        const node = graph.getNode('test-node');
        expect(node?.threatScore).toBe(0); // Original score
    });

    /**
     * Test: Assess fails if verification throws
     */
    test('threat_assessment_fails_if_verification_throws', async () => {
        const throwingProver: IZkmlProver = {
            ...mockProver,
            verify: async () => {
                throw new Error('Verification error');
            }
        };

        const throwingManager = new ThreatAssessmentWithProofManager(throwingProver, graph, modelCommitment);

        const features: ThreatFeatures = {
            opcodeFrequencies: new Map(),
            hasSelfDestruct: false,
            hasDelegateCall: false,
            cfgComplexity: 10,
            externalCallCount: 0,
            deployerReputation: 0.5,
            bytecodeHash: '0x123'
        };

        await expect(
            throwingManager.assessAndUpdate('test-node', features)
        ).rejects.toThrow('verification failed - threat assessment REJECTED');

        // Verify graph was NOT updated
        const node = graph.getNode('test-node');
        expect(node?.threatScore).toBe(0);
    });
});
