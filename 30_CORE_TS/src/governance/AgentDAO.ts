/**
 * KAIRON Core - AgentDAO
 * Unified governance interface for the PoEMC protocol
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    Proposal,
    ProposalType,
    Vote,
    VoteChoice,
    CommitteeMember,
    GovernanceConfig,
    DEFAULT_GOVERNANCE_CONFIG
} from './types';
import { ProposalEngine } from './ProposalEngine';
import { VotingPowerCalculator } from './VotingPower';
import { StakingManager } from '../economics/StakingManager';
import { ReputationTracker } from '../economics/ReputationTracker';

/**
 * AgentDAO - Decentralized governance for AI agents
 * 
 * Enables agents to propose and vote on protocol changes,
 * with voting power weighted by stake, reputation, and verified executions.
 */
export class AgentDAO {
    private proposalEngine: ProposalEngine;
    private votingPower: VotingPowerCalculator;
    private stakingManager: StakingManager;
    private reputationTracker: ReputationTracker;
    private committee: Map<string, CommitteeMember> = new Map();
    private config: GovernanceConfig;

    constructor(
        stakingManager: StakingManager,
        reputationTracker: ReputationTracker,
        config: Partial<GovernanceConfig> = {}
    ) {
        this.config = { ...DEFAULT_GOVERNANCE_CONFIG, ...config };
        this.stakingManager = stakingManager;
        this.reputationTracker = reputationTracker;
        this.votingPower = new VotingPowerCalculator(stakingManager, reputationTracker, config);
        this.proposalEngine = new ProposalEngine(this.votingPower, config);
    }

    // --- Proposal Management ---

    /**
     * Create a new governance proposal
     */
    createProposal(
        proposerId: string,
        title: string,
        description: string,
        proposalType: ProposalType,
        payload: any
    ): Proposal {
        return this.proposalEngine.createProposal(
            proposerId, title, description, proposalType, payload
        );
    }

    /**
     * Cast a vote on a proposal
     */
    vote(proposalId: string, voterId: string, choice: VoteChoice, reason?: string): Vote {
        return this.proposalEngine.vote(proposalId, voterId, choice, reason);
    }

    /**
     * Finalize a proposal after voting period
     */
    finalizeProposal(proposalId: string): string {
        return this.proposalEngine.finalize(proposalId);
    }

    /**
     * Execute a passed proposal
     */
    async executeProposal(proposalId: string): Promise<{ success: boolean; result?: any }> {
        this.proposalEngine.queue(proposalId);
        return await this.proposalEngine.execute(proposalId);
    }

    // --- Committee Management ---

    /**
     * Elect validator committee members
     * Top N agents by voting power become committee members
     */
    electCommittee(): CommitteeMember[] {
        const now = Date.now();
        const leaderboard = this.votingPower.getLeaderboard(this.config.committeeSize);

        this.committee.clear();
        const members: CommitteeMember[] = [];

        for (const entry of leaderboard) {
            const member: CommitteeMember = {
                agentId: entry.agentId,
                joinedAt: now,
                termEndsAt: now + this.config.committeeTermMs,
                votingPower: entry.power.totalVotingPower,
                proposalsVotedOn: 0,
                attendanceRate: 1.0
            };
            this.committee.set(entry.agentId, member);
            members.push(member);
        }

        console.log(`[AgentDAO] Elected ${members.length} committee members`);
        return members;
    }

    /**
     * Check if an agent is a committee member
     */
    isCommitteeMember(agentId: string): boolean {
        const member = this.committee.get(agentId);
        if (!member) return false;
        return Date.now() < member.termEndsAt;
    }

    /**
     * Get current committee
     */
    getCommittee(): CommitteeMember[] {
        const now = Date.now();
        return Array.from(this.committee.values())
            .filter(m => now < m.termEndsAt);
    }

    // --- Execution Recording (for voting power) ---

    /**
     * Record a verified proof execution
     * This increases the agent's voting power
     */
    recordExecution(agentId: string, proofComplexity: number, quality: number): void {
        this.votingPower.recordExecution(agentId, proofComplexity, quality);
    }

    // --- Query Methods ---

    /**
     * Get voting power for an agent
     */
    getVotingPower(agentId: string) {
        return this.votingPower.calculateVotingPower(agentId);
    }

    /**
     * Check if agent can vote
     */
    canVote(agentId: string) {
        return this.votingPower.canVote(agentId);
    }

    /**
     * Check if agent can create proposals
     */
    canPropose(agentId: string) {
        return this.votingPower.canPropose(agentId);
    }

    /**
     * Get a proposal by ID
     */
    getProposal(proposalId: string) {
        return this.proposalEngine.getProposal(proposalId);
    }

    /**
     * Get all active proposals
     */
    getActiveProposals() {
        return this.proposalEngine.getActiveProposals();
    }

    /**
     * Get votes for a proposal
     */
    getVotes(proposalId: string) {
        return this.proposalEngine.getVotes(proposalId);
    }

    /**
     * Get governance statistics
     */
    getStats(): {
        totalVotingPower: bigint;
        activeProposals: number;
        committeeSize: number;
        quorumRequired: bigint;
    } {
        return {
            totalVotingPower: this.votingPower.getTotalVotingPower(),
            activeProposals: this.proposalEngine.getActiveProposals().length,
            committeeSize: this.committee.size,
            quorumRequired: this.votingPower.getQuorumRequirement()
        };
    }
}
