/**
 * KAIRON Core - ProofBundle
 * Encapsulates a zkML proof with metadata for submission and verification
 * 
 * Based on PoEMC Specification Section 2.3
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { HLC } from '../types';
import {
    Groth16Proof,
    PublicInputs,
    ProofStatus,
    ThreatClassification,
    AgentProfile
} from './types';

/**
 * ProofBundle - Complete proof package for submission
 * 
 * Contains the cryptographic proof, public inputs, and metadata
 * required for verification and consensus.
 */
export class ProofBundle {
    /** Unique identifier for this proof */
    readonly id: string;

    /** Groth16 proof components */
    readonly proof: Groth16Proof;

    /** Public inputs for verification */
    readonly publicInputs: PublicInputs;

    /** Address/ID of the prover agent */
    readonly proverId: string;

    /** Unique task identifier */
    readonly taskId: string;

    /** Nonce for replay protection */
    readonly nonce: number;

    /** Timestamp of bundle creation */
    readonly createdAt: number;

    /** HLC for causal ordering */
    readonly hlc: HLC;

    /** Digital signature by prover */
    readonly signature: Uint8Array;

    /** Current status */
    private _status: ProofStatus;

    constructor(params: {
        id: string;
        proof: Groth16Proof;
        publicInputs: PublicInputs;
        proverId: string;
        taskId: string;
        nonce: number;
        hlc: HLC;
        signature: Uint8Array;
    }) {
        this.id = params.id;
        this.proof = params.proof;
        this.publicInputs = params.publicInputs;
        this.proverId = params.proverId;
        this.taskId = params.taskId;
        this.nonce = params.nonce;
        this.createdAt = Date.now();
        this.hlc = params.hlc;
        this.signature = params.signature;
        this._status = ProofStatus.PENDING;
    }

    get status(): ProofStatus {
        return this._status;
    }

    /**
     * Update proof status (internal use)
     */
    updateStatus(newStatus: ProofStatus): void {
        this._status = newStatus;
    }

    /**
     * Get hash of this bundle for signing
     */
    getHash(): string {
        const data = JSON.stringify({
            id: this.id,
            taskId: this.taskId,
            targetHash: this.publicInputs.targetHash,
            modelHash: this.publicInputs.modelHash,
            threatScore: this.publicInputs.threatScore,
            nonce: this.nonce,
            timestamp: this.publicInputs.timestamp
        });

        // Simple hash for now - in production use proper crypto
        let hash = 0;
        for (let i = 0; i < data.length; i++) {
            const char = data.charCodeAt(i);
            hash = ((hash << 5) - hash) + char;
            hash = hash & hash;
        }
        return hash.toString(16).padStart(16, '0');
    }

    /**
     * Check if this is a high-severity threat requiring quorum
     */
    isHighSeverity(): boolean {
        return this.publicInputs.threatScore >= 0.7 ||
            this.publicInputs.threatClassification === ThreatClassification.CRITICAL ||
            this.publicInputs.threatClassification === ThreatClassification.MALICIOUS;
    }

    /**
     * Serialize to JSON
     */
    toJSON(): object {
        return {
            id: this.id,
            proof: {
                proofA: Array.from(this.proof.proofA),
                proofB: Array.from(this.proof.proofB),
                proofC: Array.from(this.proof.proofC)
            },
            publicInputs: this.publicInputs,
            proverId: this.proverId,
            taskId: this.taskId,
            nonce: this.nonce,
            createdAt: this.createdAt,
            hlc: this.hlc,
            status: this._status
        };
    }

    /**
     * Create from JSON
     */
    static fromJSON(json: any): ProofBundle {
        const bundle = new ProofBundle({
            id: json.id,
            proof: {
                proofA: new Uint8Array(json.proof.proofA),
                proofB: new Uint8Array(json.proof.proofB),
                proofC: new Uint8Array(json.proof.proofC)
            },
            publicInputs: json.publicInputs,
            proverId: json.proverId,
            taskId: json.taskId,
            nonce: json.nonce,
            hlc: json.hlc,
            signature: new Uint8Array(json.signature || [])
        });
        bundle._status = json.status || ProofStatus.PENDING;
        return bundle;
    }
}

/**
 * Factory for creating proof bundles
 */
export class ProofBundleFactory {
    private nonceCounter: number = 0;

    constructor(private readonly nodeId: string) { }

    /**
     * Create a new proof bundle
     */
    create(params: {
        proof: Groth16Proof;
        publicInputs: PublicInputs;
        taskId: string;
        hlc: HLC;
        signature: Uint8Array;
    }): ProofBundle {
        const id = `proof_${this.nodeId}_${Date.now()}_${this.nonceCounter}`;
        this.nonceCounter++;

        return new ProofBundle({
            id,
            proof: params.proof,
            publicInputs: params.publicInputs,
            proverId: this.nodeId,
            taskId: params.taskId,
            nonce: this.nonceCounter,
            hlc: params.hlc,
            signature: params.signature
        });
    }
}
