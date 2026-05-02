/**
 * KAIRON Core - ProofRegistry
 * Off-chain registry for zkML proofs with verification and consensus
 * 
 * Based on PoEMC Specification Section 2.3
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { HLC } from '../types';
import { ProofBundle } from './ProofBundle';
import {
    ProofStatus,
    VerificationResult,
    AgentProfile,
    ThreatClassification
} from './types';

/**
 * Quorum vote for high-severity threats
 */
interface QuorumVote {
    voterId: string;
    voterStake: bigint;
    supportsAssessment: boolean;
    votedAt: number;
}

/**
 * Proof entry in the registry
 */
interface ProofEntry {
    bundle: ProofBundle;
    verificationResult?: VerificationResult;
    quorumVotes: QuorumVote[];
    finalizedAt?: number;
    rewardPaid: boolean;
}

/**
 * Registry configuration
 */
export interface ProofRegistryConfig {
    /** Minimum stake to submit proofs */
    minStakeToSubmit: bigint;
    /** Quorum threshold for high-severity threats (0-1) */
    quorumThreshold: number;
    /** Review period in milliseconds */
    reviewPeriodMs: number;
    /** High severity threat score threshold */
    highSeverityThreshold: number;
}

const DEFAULT_CONFIG: ProofRegistryConfig = {
    minStakeToSubmit: BigInt(100),
    quorumThreshold: 0.67, // 2/3 supermajority
    reviewPeriodMs: 24 * 60 * 60 * 1000, // 24 hours
    highSeverityThreshold: 0.7
};

/**
 * ProofRegistry - Central registry for zkML proofs
 * 
 * Handles proof submission, verification, quorum consensus,
 * and finalization based on PoEMC spec.
 */
export class ProofRegistry {
    private proofs: Map<string, ProofEntry> = new Map();
    private proofsByTask: Map<string, string[]> = new Map();
    private proofsByProver: Map<string, string[]> = new Map();
    private processedNonces: Set<string> = new Set();
    private agents: Map<string, AgentProfile> = new Map();
    private config: ProofRegistryConfig;

    constructor(config: Partial<ProofRegistryConfig> = {}) {
        this.config = { ...DEFAULT_CONFIG, ...config };
    }

    /**
     * Register an agent with the registry
     */
    registerAgent(profile: AgentProfile): void {
        this.agents.set(profile.identity.id, profile);
    }

    /**
     * Submit a proof bundle for verification
     */
    async submitProof(bundle: ProofBundle): Promise<VerificationResult> {
        // 1. Replay protection
        const nonceKey = `${bundle.proverId}_${bundle.nonce}`;
        if (this.processedNonces.has(nonceKey)) {
            return {
                isValid: false,
                status: ProofStatus.REJECTED,
                verifiedAt: Date.now(),
                errorMessage: 'Replay detected: nonce already used'
            };
        }

        // 2. Check prover stake
        const agent = this.agents.get(bundle.proverId);
        if (!agent || agent.stakedAmount < this.config.minStakeToSubmit) {
            return {
                isValid: false,
                status: ProofStatus.REJECTED,
                verifiedAt: Date.now(),
                errorMessage: 'Insufficient stake to submit proofs'
            };
        }

        // 3. Verify signature (simplified - would use crypto in production)
        if (!this.verifySignature(bundle)) {
            return {
                isValid: false,
                status: ProofStatus.REJECTED,
                verifiedAt: Date.now(),
                errorMessage: 'Invalid signature'
            };
        }

        // 4. Verify ZK proof (simplified - would use actual verifier)
        const proofValid = await this.verifyZkProof(bundle);
        if (!proofValid) {
            return {
                isValid: false,
                status: ProofStatus.REJECTED,
                verifiedAt: Date.now(),
                errorMessage: 'ZK proof verification failed'
            };
        }

        // 5. Mark nonce as used
        this.processedNonces.add(nonceKey);

        // 6. Determine if quorum review is needed
        const needsQuorum = bundle.isHighSeverity();
        const status = needsQuorum ? ProofStatus.PENDING : ProofStatus.VERIFIED;
        bundle.updateStatus(status);

        // 7. Store proof
        const entry: ProofEntry = {
            bundle,
            verificationResult: {
                isValid: true,
                status,
                verifiedAt: Date.now()
            },
            quorumVotes: [],
            rewardPaid: false
        };
        this.proofs.set(bundle.id, entry);

        // Index by task and prover
        this.indexProof(bundle);

        // 8. If no quorum needed, finalize immediately
        if (!needsQuorum) {
            await this.finalizeProof(bundle.id);
        }

        return entry.verificationResult!;
    }

    /**
     * Submit a quorum vote for a pending proof
     */
    async submitQuorumVote(
        proofId: string,
        voterId: string,
        supportsAssessment: boolean
    ): Promise<{ accepted: boolean; currentSupport: number }> {
        const entry = this.proofs.get(proofId);
        if (!entry) {
            throw new Error('Proof not found');
        }

        if (entry.bundle.status !== ProofStatus.PENDING) {
            throw new Error('Proof is not pending quorum review');
        }

        const agent = this.agents.get(voterId);
        if (!agent) {
            throw new Error('Voter not registered');
        }

        // Check if already voted
        if (entry.quorumVotes.some(v => v.voterId === voterId)) {
            throw new Error('Already voted');
        }

        // Add vote
        entry.quorumVotes.push({
            voterId,
            voterStake: agent.stakedAmount,
            supportsAssessment,
            votedAt: Date.now()
        });

        // Calculate current support
        const { support, totalStake } = this.calculateQuorumSupport(entry);

        // Check if quorum reached
        if (support >= this.config.quorumThreshold) {
            await this.finalizeProof(proofId);
        }

        return { accepted: true, currentSupport: support };
    }

    /**
     * Get proof by ID
     */
    getProof(proofId: string): ProofBundle | undefined {
        return this.proofs.get(proofId)?.bundle;
    }

    /**
     * Get all proofs for a task
     */
    getProofsByTask(taskId: string): ProofBundle[] {
        const ids = this.proofsByTask.get(taskId) || [];
        return ids.map(id => this.proofs.get(id)?.bundle).filter(Boolean) as ProofBundle[];
    }

    /**
     * Get all proofs by a prover
     */
    getProofsByProver(proverId: string): ProofBundle[] {
        const ids = this.proofsByProver.get(proverId) || [];
        return ids.map(id => this.proofs.get(id)?.bundle).filter(Boolean) as ProofBundle[];
    }

    /**
     * Get registry statistics
     */
    getStats(): {
        totalProofs: number;
        pendingProofs: number;
        verifiedProofs: number;
        rejectedProofs: number;
        registeredAgents: number;
    } {
        let pending = 0, verified = 0, rejected = 0;
        for (const entry of this.proofs.values()) {
            switch (entry.bundle.status) {
                case ProofStatus.PENDING: pending++; break;
                case ProofStatus.VERIFIED:
                case ProofStatus.FINALIZED: verified++; break;
                case ProofStatus.REJECTED: rejected++; break;
            }
        }
        return {
            totalProofs: this.proofs.size,
            pendingProofs: pending,
            verifiedProofs: verified,
            rejectedProofs: rejected,
            registeredAgents: this.agents.size
        };
    }

    // --- Private Methods ---

    private verifySignature(bundle: ProofBundle): boolean {
        // Simplified signature verification
        // In production, would use Ed25519 or similar
        return bundle.signature.length > 0;
    }

    private async verifyZkProof(bundle: ProofBundle): Promise<boolean> {
        // Simplified ZK verification
        // In production, would use actual Groth16 verifier
        return bundle.proof.proofA.length > 0 &&
            bundle.proof.proofB.length > 0 &&
            bundle.proof.proofC.length > 0;
    }

    private indexProof(bundle: ProofBundle): void {
        // Index by task
        const taskProofs = this.proofsByTask.get(bundle.taskId) || [];
        taskProofs.push(bundle.id);
        this.proofsByTask.set(bundle.taskId, taskProofs);

        // Index by prover
        const proverProofs = this.proofsByProver.get(bundle.proverId) || [];
        proverProofs.push(bundle.id);
        this.proofsByProver.set(bundle.proverId, proverProofs);
    }

    private calculateQuorumSupport(entry: ProofEntry): { support: number; totalStake: bigint } {
        let supportingStake = BigInt(0);
        let totalStake = BigInt(0);

        for (const vote of entry.quorumVotes) {
            totalStake += vote.voterStake;
            if (vote.supportsAssessment) {
                supportingStake += vote.voterStake;
            }
        }

        const support = totalStake > 0
            ? Number(supportingStake * BigInt(100) / totalStake) / 100
            : 0;

        return { support, totalStake };
    }

    private async finalizeProof(proofId: string): Promise<void> {
        const entry = this.proofs.get(proofId);
        if (!entry) return;

        entry.bundle.updateStatus(ProofStatus.FINALIZED);
        entry.finalizedAt = Date.now();

        // Update agent reputation (positive)
        const agent = this.agents.get(entry.bundle.proverId);
        if (agent) {
            agent.reputationScore += 10; // Base reputation gain
            agent.lastActiveAt = Date.now();
        }

        console.log(`[ProofRegistry] Proof ${proofId} finalized`);
    }
}
