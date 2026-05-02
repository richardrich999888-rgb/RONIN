/**
 * KAIRON - Snarkjs Groth16 Prover Implementation
 *
 * Real zkML prover using snarkjs for Groth16 proof generation and verification.
 * Requires a pre-compiled circuit (circuit.wasm, circuit_final.zkey, verification_key.json).
 *
 * Minimal Trust Path: features -> proof -> verify -> accept/reject
 *
 * CRITICAL: Verification is first-class. Fail-hard on verification failure.
 *
 * Copyright (c) 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import * as fs from 'fs/promises';
import * as path from 'path';

import {
    Groth16Proof,
    PublicInputs,
    ModelCommitment,
    ProverBackend,
    ThreatClassification
} from '../types';

import {
    IZkmlProver,
    ThreatFeatures,
    ProofResult,
    ProverStats,
    VerificationResult
} from '../ZkmlProver';

import { HLC } from '../../types';

// ---------------------------------------------------------------------------
// Types for snarkjs interop (avoids needing @types/snarkjs)
// ---------------------------------------------------------------------------

/** Shape returned by snarkjs.groth16.fullProve */
interface SnarkjsFullProveResult {
    proof: SnarkjsProofObject;
    publicSignals: string[];
}

/** Internal proof representation used by snarkjs */
interface SnarkjsProofObject {
    pi_a: string[];
    pi_b: string[][];
    pi_c: string[];
    protocol: string;
    curve: string;
}

// ---------------------------------------------------------------------------
// SnarkjsProver
// ---------------------------------------------------------------------------

/**
 * Snarkjs Groth16 Prover - Real zkML Implementation
 *
 * STATUS: OPERATIONAL (when snarkjs is installed and circuit artifacts are present)
 *
 * Directory layout expected by initialize(modelPath):
 *   modelPath/
 *     circuit.wasm          - Compiled Circom WASM witness generator
 *     circuit_final.zkey    - Groth16 proving key (phase-2 output)
 *     verification_key.json - Verification key exported from zkey
 */
export class SnarkjsProver implements IZkmlProver {
    readonly backend = ProverBackend.SNARKJS;

    // -- circuit artifacts --------------------------------------------------
    private wasmPath: string | null = null;
    private zkeyPath: string | null = null;
    private verificationKey: Record<string, unknown> | null = null;

    // -- state --------------------------------------------------------------
    private initialized: boolean = false;

    // -- statistics ---------------------------------------------------------
    private stats: ProverStats = {
        proofsGenerated: 0,
        totalProvingTimeMs: 0,
        averageProvingTimeMs: 0,
        circuitsLoaded: 0
    };

    // -----------------------------------------------------------------------
    // IZkmlProver interface
    // -----------------------------------------------------------------------

    /**
     * A SnarkjsProver is production-ready when the circuit has been loaded
     * and the verification key is available.
     */
    isProductionReady(): boolean {
        return this.initialized && this.verificationKey !== null;
    }

    /**
     * Initialize the prover from a directory containing circuit artifacts.
     *
     * Expected files inside `modelPath`:
     *   - circuit.wasm
     *   - circuit_final.zkey
     *   - verification_key.json
     */
    async initialize(modelPath: string): Promise<void> {
        const wasmPath = path.join(modelPath, 'circuit.wasm');
        const zkeyPath = path.join(modelPath, 'circuit_final.zkey');
        const vkPath = path.join(modelPath, 'verification_key.json');

        // Validate that all required files exist
        await this.assertFileExists(wasmPath, 'circuit.wasm');
        await this.assertFileExists(zkeyPath, 'circuit_final.zkey');
        await this.assertFileExists(vkPath, 'verification_key.json');

        // Load verification key
        const vkJson = await fs.readFile(vkPath, 'utf8');
        this.verificationKey = JSON.parse(vkJson) as Record<string, unknown>;

        // Store paths for later use during prove()
        this.wasmPath = wasmPath;
        this.zkeyPath = zkeyPath;

        this.initialized = true;
        this.stats.circuitsLoaded++;
    }

    /**
     * Generate a Groth16 proof for the given threat features.
     *
     * Steps:
     *  1. Convert ThreatFeatures to circuit input signals.
     *  2. Run snarkjs groth16.fullProve (witness + prove in one call).
     *  3. Extract proof components and build PublicInputs.
     *  4. Self-verify the proof before returning.
     *  5. Update prover statistics.
     */
    async prove(
        features: ThreatFeatures,
        modelCommitment: ModelCommitment
    ): Promise<ProofResult> {
        if (!this.initialized || !this.wasmPath || !this.zkeyPath) {
            throw new Error(
                'Snarkjs prover not initialized. Call initialize() first.'
            );
        }

        const snarkjs = await this.loadSnarkjs();
        const startTime = Date.now();

        // 1. Build circuit input signals from ThreatFeatures
        const inputSignals = this.featuresToInputSignals(features);

        // 2. Generate witness + proof in a single call
        const { proof: snarkjsProof, publicSignals } =
            (await snarkjs.groth16.fullProve(
                inputSignals,
                this.wasmPath,
                this.zkeyPath
            )) as SnarkjsFullProveResult;

        // 3. Convert proof components to Uint8Array-based Groth16Proof
        const proof: Groth16Proof = {
            proofA: this.proofToUint8Array(snarkjsProof.pi_a),
            proofB: this.proofToUint8Array(snarkjsProof.pi_b.flat()),
            proofC: this.proofToUint8Array(snarkjsProof.pi_c)
        };

        // 4. Derive threat score from the first public signal (circuit output)
        //    The circuit is expected to output a quantised score in [0, 1000].
        const rawScore = parseInt(publicSignals[0] ?? '0', 10);
        const threatScore = Math.min(1, Math.max(0, rawScore / 1000));
        const threatClassification = this.classifyThreat(threatScore);

        // 5. Build PublicInputs
        const publicInputs: PublicInputs = {
            targetHash: features.bytecodeHash,
            modelHash: modelCommitment.weightHash,
            threatScore,
            threatClassification,
            timestamp: Date.now(),
            hlc: {
                wallTime: Date.now(),
                logical: 0,
                nodeId: 'snarkjs-prover'
            } as HLC
        };

        // 6. Compute circuit size from public signals length
        const circuitSize = publicSignals.length;

        // 7. Self-verify the proof before returning
        const selfVerification = await this.verify(
            proof,
            publicInputs,
            modelCommitment
        );
        if (!selfVerification.valid) {
            throw new Error(
                'Snarkjs self-verification failed after proof generation. ' +
                'Error: ' + (selfVerification.error ?? 'unknown') + '. ' +
                'Proof is invalid and will not be returned.'
            );
        }

        // 8. Update stats
        const provingTimeMs = Date.now() - startTime;
        this.stats.proofsGenerated++;
        this.stats.totalProvingTimeMs += provingTimeMs;
        this.stats.averageProvingTimeMs =
            this.stats.totalProvingTimeMs / this.stats.proofsGenerated;

        return {
            proof,
            publicInputs,
            provingTimeMs,
            circuitSize
        };
    }

    /**
     * Verify a Groth16 proof using snarkjs.
     *
     * Reconstructs the snarkjs proof format from the Uint8Array-based
     * Groth16Proof and calls snarkjs.groth16.verify.
     */
    async verify(
        proof: Groth16Proof,
        publicInputs: PublicInputs,
        _modelCommitment: ModelCommitment
    ): Promise<VerificationResult> {
        const startTime = Date.now();

        if (!this.verificationKey) {
            return {
                valid: false,
                error: 'Verification key not loaded. Call initialize() first.',
                verificationTimeMs: Date.now() - startTime
            };
        }

        try {
            const snarkjs = await this.loadSnarkjs();

            // Reconstruct snarkjs proof from Uint8Array components
            const pi_a = this.uint8ArrayToStrings(proof.proofA, 3);
            const pi_b_flat = this.uint8ArrayToStrings(proof.proofB, 6);
            const pi_c = this.uint8ArrayToStrings(proof.proofC, 3);

            const snarkjsProof: SnarkjsProofObject = {
                pi_a,
                pi_b: [
                    [pi_b_flat[0], pi_b_flat[1]],
                    [pi_b_flat[2], pi_b_flat[3]],
                    [pi_b_flat[4], pi_b_flat[5]]
                ],
                pi_c,
                protocol: 'groth16',
                curve: 'bn128'
            };

            // Reconstruct public signals from PublicInputs
            const publicSignals = this.publicInputsToSignals(publicInputs);

            // Run verification
            const isValid: boolean = await snarkjs.groth16.verify(
                this.verificationKey,
                publicSignals,
                snarkjsProof
            );

            return {
                valid: isValid,
                error: isValid ? undefined : 'Proof verification returned false',
                verificationTimeMs: Date.now() - startTime
            };
        } catch (error) {
            return {
                valid: false,
                error: 'Verification error: ' + (error instanceof Error ? error.message : String(error)),
                verificationTimeMs: Date.now() - startTime
            };
        }
    }

    /**
     * Return a snapshot of prover statistics.
     */
    getStats(): ProverStats {
        return { ...this.stats };
    }

    // -----------------------------------------------------------------------
    // Helper methods
    // -----------------------------------------------------------------------

    /**
     * Dynamically import snarkjs so the module does not fail at load time
     * when snarkjs is not installed.
     */
    private async loadSnarkjs(): Promise<any> {
        try {
            const snarkjs = await import('snarkjs');
            return snarkjs;
        } catch {
            throw new Error(
                'snarkjs is not installed. ' +
                'Install it with: npm install snarkjs'
            );
        }
    }

    /**
     * Assert that a file exists, throwing a descriptive error if not.
     */
    private async assertFileExists(
        filePath: string,
        friendlyName: string
    ): Promise<void> {
        try {
            await fs.access(filePath);
        } catch {
            throw new Error(
                'Required circuit artifact not found: ' + friendlyName +
                ' (expected at ' + filePath + ')'
            );
        }
    }

    /**
     * Convert ThreatFeatures to the input signal object expected by the
     * Circom circuit.
     *
     * Each signal value is wrapped in a single-element array as required by
     * snarkjs for non-array signals.
     */
    private featuresToInputSignals(
        features: ThreatFeatures
    ): Record<string, number[]> {
        return {
            hasSelfDestruct: [features.hasSelfDestruct ? 1 : 0],
            hasDelegateCall: [features.hasDelegateCall ? 1 : 0],
            cfgComplexity: [features.cfgComplexity],
            externalCallCount: [features.externalCallCount],
            deployerReputation: [
                Math.round(features.deployerReputation * 1000)
            ]
        };
    }

    /**
     * Convert a snarkjs string array (big-integer field element strings) to
     * a compact Uint8Array for storage / transport.
     *
     * Each string is converted to a 32-byte big-endian representation.
     */
    proofToUint8Array(arr: string[]): Uint8Array {
        const ELEMENT_SIZE = 32; // 256-bit field elements
        const buf = new Uint8Array(arr.length * ELEMENT_SIZE);

        for (let i = 0; i < arr.length; i++) {
            const hex = BigInt(arr[i]).toString(16).padStart(ELEMENT_SIZE * 2, '0');
            for (let j = 0; j < ELEMENT_SIZE; j++) {
                buf[i * ELEMENT_SIZE + j] = parseInt(
                    hex.substring(j * 2, j * 2 + 2),
                    16
                );
            }
        }

        return buf;
    }

    /**
     * Reverse of proofToUint8Array: read `count` 32-byte big-endian field
     * elements from a Uint8Array and return them as decimal strings.
     */
    uint8ArrayToStrings(buf: Uint8Array, count: number): string[] {
        const ELEMENT_SIZE = 32;
        const result: string[] = [];

        for (let i = 0; i < count; i++) {
            let hex = '';
            for (let j = 0; j < ELEMENT_SIZE; j++) {
                const byteIndex = i * ELEMENT_SIZE + j;
                const byte = byteIndex < buf.length ? buf[byteIndex] : 0;
                hex += byte.toString(16).padStart(2, '0');
            }
            result.push(BigInt('0x' + hex).toString(10));
        }

        return result;
    }

    /**
     * Classify a normalised threat score [0, 1] into a ThreatClassification.
     *
     * Uses the same thresholds as MockZkmlProver for consistency.
     */
    private classifyThreat(score: number): ThreatClassification {
        if (score >= 0.9) return ThreatClassification.MALICIOUS;
        if (score >= 0.8) return ThreatClassification.CRITICAL;
        if (score >= 0.6) return ThreatClassification.HIGH_RISK;
        if (score >= 0.4) return ThreatClassification.MEDIUM_RISK;
        if (score >= 0.2) return ThreatClassification.LOW_RISK;
        return ThreatClassification.BENIGN;
    }

    /**
     * Reconstruct the public signals array from a PublicInputs object.
     *
     * The signal ordering must match what the circuit emits. Convention:
     *   [0] threat score (quantised 0-1000)
     *   [1] target hash  (as decimal string of first 31 bytes)
     *   [2] model hash   (as decimal string of first 31 bytes)
     *   [3] timestamp
     */
    private publicInputsToSignals(publicInputs: PublicInputs): string[] {
        const scoreQuantised = Math.round(publicInputs.threatScore * 1000);
        const targetHashNum = this.hashToFieldElement(publicInputs.targetHash);
        const modelHashNum = this.hashToFieldElement(publicInputs.modelHash);

        return [
            scoreQuantised.toString(),
            targetHashNum,
            modelHashNum,
            publicInputs.timestamp.toString()
        ];
    }

    /**
     * Convert a hex hash string to a decimal field element string.
     *
     * Truncates to 31 bytes (248 bits) to fit within the BN128 scalar field.
     */
    private hashToFieldElement(hexHash: string): string {
        const clean = hexHash.startsWith('0x') ? hexHash.slice(2) : hexHash;
        // Truncate to 31 bytes (62 hex chars) to stay within field
        const truncated = clean.substring(0, 62).padEnd(62, '0');
        return BigInt('0x' + truncated).toString(10);
    }
}
