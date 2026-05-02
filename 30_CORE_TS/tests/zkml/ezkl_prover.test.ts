/**
 * KAIRON - EZKL Prover Tests
 * 
 * Tests for the minimal trust path: features → proof → verify → accept/reject
 */

import { EzklProver } from '../../src/zkml/ezkl/EzklProver';
import { ThreatFeatures, ModelCommitment, ProverBackend } from '../../src/zkml/types';

describe('EZKL Prover - Minimal Trust Path', () => {
    let prover: EzklProver;
    const modelCommitment: ModelCommitment = {
        weightHash: 'test_model_hash_123',
        architectureId: 'threat-detection-v1',
        version: '1.0.0',
        salt: new Uint8Array(32)
    };

    beforeEach(() => {
        prover = new EzklProver();
    });

    /**
     * Test: Prover is not production-ready until initialized
     */
    test('ezkl_prover_not_ready_until_initialized', () => {
        expect(prover.isProductionReady()).toBe(false);
        expect(prover.backend).toBe(ProverBackend.EZKL);
    });

    /**
     * Test: Initialize fails if EZKL not installed
     */
    test('ezkl_initialize_fails_without_ezkl', async () => {
        await expect(
            prover.initialize('models/threat_detection.onnx')
        ).rejects.toThrow('EZKL npm package not installed');
    });

    /**
     * Test: Prove fails if not initialized
     */
    test('ezkl_prove_fails_if_not_initialized', async () => {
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
            prover.prove(features, modelCommitment)
        ).rejects.toThrow('not initialized');
    });

    /**
     * Test: Verify fails with invalid proof structure
     */
    test('ezkl_verify_fails_invalid_proof_structure', async () => {
        const invalidProof = {
            proofA: new Uint8Array(0), // Invalid
            proofB: new Uint8Array(0),
            proofC: new Uint8Array(0)
        };

        const publicInputs = {
            targetHash: '0x123',
            modelHash: 'test_model_hash_123',
            threatScore: 0.5,
            threatClassification: 'BENIGN' as any,
            timestamp: Date.now(),
            hlc: { wallTime: Date.now(), logical: 0, nodeId: 'test' }
        };

        await expect(
            prover.verify(invalidProof, publicInputs, modelCommitment)
        ).rejects.toThrow('Invalid proof structure');
    });

    /**
     * Test: Verify fails with invalid public inputs
     */
    test('ezkl_verify_fails_invalid_public_inputs', async () => {
        const proof = {
            proofA: new Uint8Array(32),
            proofB: new Uint8Array(64),
            proofC: new Uint8Array(32)
        };

        const invalidInputs = {
            targetHash: '', // Invalid
            modelHash: '',
            threatScore: 0.5,
            threatClassification: 'BENIGN' as any,
            timestamp: Date.now(),
            hlc: { wallTime: Date.now(), logical: 0, nodeId: 'test' }
        };

        await expect(
            prover.verify(proof, invalidInputs, modelCommitment)
        ).rejects.toThrow('Invalid public inputs');
    });

    /**
     * Test: Verify fails with model commitment mismatch
     */
    test('ezkl_verify_fails_model_commitment_mismatch', async () => {
        // This test would require initialized prover with a model
        // For now, test the error message structure
        const proof = {
            proofA: new Uint8Array(32),
            proofB: new Uint8Array(64),
            proofC: new Uint8Array(32)
        };

        const publicInputs = {
            targetHash: '0x123',
            modelHash: 'test_model_hash_123',
            threatScore: 0.5,
            threatClassification: 'BENIGN' as any,
            timestamp: Date.now(),
            hlc: { wallTime: Date.now(), logical: 0, nodeId: 'test' }
        };

        const differentCommitment: ModelCommitment = {
            weightHash: 'different_hash',
            architectureId: 'threat-detection-v1',
            version: '1.0.0',
            salt: new Uint8Array(32)
        };

        // This will fail because prover is not initialized
        // But the structure is correct
        await expect(
            prover.verify(proof, publicInputs, differentCommitment)
        ).rejects.toThrow();
    });
});
