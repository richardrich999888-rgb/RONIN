/**
 * KAIRON Core - ProposalEngine
 * Manages proposal lifecycle in AgentDAO governance
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    Proposal,
    ProposalStatus,
    ProposalType,
    Vote,
    VoteChoice,
    GovernanceConfig,
    DEFAULT_GOVERNANCE_CONFIG
} from './types';
import { VotingPowerCalculator } from './VotingPower';

/**
 * ProposalEngine - Handles proposal creation, voting, and execution
 */
export class ProposalEngine {
    private proposals: Map<string, Proposal> = new Map();
    private votes: Map<string, Vote[]> = new Map(); // proposalId -> votes
    private voterToProposals: Map<string, string[]> = new Map();
    private votingPower: VotingPowerCalculator;
    private config: GovernanceConfig;
    private proposalCounter: number = 0;

    constructor(votingPower: VotingPowerCalculator, config: Partial<GovernanceConfig> = {}) {
        this.votingPower = votingPower;
        this.config = { ...DEFAULT_GOVERNANCE_CONFIG, ...config };
    }

    /**
     * Create a new proposal
     */
    createProposal(
        proposerId: string,
        title: string,
        description: string,
        proposalType: ProposalType,
        payload: any
    ): Proposal {
        // Check if proposer can create proposals
        const check = this.votingPower.canPropose(proposerId);
        if (!check.canPropose) {
            throw new Error(`Cannot create proposal: ${check.reason}`);
        }

        this.proposalCounter++;
        const now = Date.now();

        const proposal: Proposal = {
            id: `proposal_${this.proposalCounter}_${now}`,
            title,
            description,
            proposalType,
            proposerId,
            status: ProposalStatus.ACTIVE,
            payload,
            createdAt: now,
            votingStartsAt: now,
            votingEndsAt: now + this.config.votingPeriodMs,
            forVotes: BigInt(0),
            againstVotes: BigInt(0),
            abstainVotes: BigInt(0),
            quorumRequired: this.votingPower.getQuorumRequirement(),
            executionDelayMs: this.config.executionDelayMs
        };

        this.proposals.set(proposal.id, proposal);
        this.votes.set(proposal.id, []);

        console.log(`[ProposalEngine] Created proposal ${proposal.id}: ${title}`);
        return proposal;
    }

    /**
     * Cast a vote on a proposal
     */
    vote(proposalId: string, voterId: string, choice: VoteChoice, reason?: string): Vote {
        const proposal = this.proposals.get(proposalId);
        if (!proposal) {
            throw new Error('Proposal not found');
        }

        if (proposal.status !== ProposalStatus.ACTIVE) {
            throw new Error('Proposal is not active');
        }

        const now = Date.now();
        if (now < proposal.votingStartsAt || now > proposal.votingEndsAt) {
            throw new Error('Voting period is not active');
        }

        // Check if voter can vote
        const check = this.votingPower.canVote(voterId);
        if (!check.canVote) {
            throw new Error(`Cannot vote: ${check.reason}`);
        }

        // Check if already voted
        const proposalVotes = this.votes.get(proposalId) || [];
        if (proposalVotes.some(v => v.voterId === voterId)) {
            throw new Error('Already voted on this proposal');
        }

        // Get voting power
        const power = this.votingPower.calculateVotingPower(voterId);

        // Create vote
        const vote: Vote = {
            proposalId,
            voterId,
            choice,
            votingPower: power.totalVotingPower,
            timestamp: now,
            reason
        };

        // Update vote tallies
        switch (choice) {
            case VoteChoice.FOR:
                proposal.forVotes += power.totalVotingPower;
                break;
            case VoteChoice.AGAINST:
                proposal.againstVotes += power.totalVotingPower;
                break;
            case VoteChoice.ABSTAIN:
                proposal.abstainVotes += power.totalVotingPower;
                break;
        }

        // Store vote
        proposalVotes.push(vote);
        this.votes.set(proposalId, proposalVotes);
        this.proposals.set(proposalId, proposal);

        // Track voter's proposals
        const voterProposals = this.voterToProposals.get(voterId) || [];
        voterProposals.push(proposalId);
        this.voterToProposals.set(voterId, voterProposals);

        console.log(`[ProposalEngine] ${voterId} voted ${choice} on ${proposalId} with power ${power.totalVotingPower}`);
        return vote;
    }

    /**
     * Finalize a proposal after voting ends
     */
    finalize(proposalId: string): ProposalStatus {
        const proposal = this.proposals.get(proposalId);
        if (!proposal) {
            throw new Error('Proposal not found');
        }

        if (proposal.status !== ProposalStatus.ACTIVE) {
            return proposal.status;
        }

        const now = Date.now();
        if (now < proposal.votingEndsAt) {
            throw new Error('Voting period not ended');
        }

        // Check quorum
        const totalVotes = proposal.forVotes + proposal.againstVotes + proposal.abstainVotes;
        if (totalVotes < proposal.quorumRequired) {
            proposal.status = ProposalStatus.DEFEATED;
            this.proposals.set(proposalId, proposal);
            return proposal.status;
        }

        // Check if passed (>50% of for votes)
        if (proposal.forVotes > proposal.againstVotes) {
            proposal.status = ProposalStatus.SUCCEEDED;
        } else {
            proposal.status = ProposalStatus.DEFEATED;
        }

        this.proposals.set(proposalId, proposal);
        return proposal.status;
    }

    /**
     * Queue a successful proposal for execution
     */
    queue(proposalId: string): boolean {
        const proposal = this.proposals.get(proposalId);
        if (!proposal || proposal.status !== ProposalStatus.SUCCEEDED) {
            return false;
        }

        proposal.status = ProposalStatus.QUEUED;
        this.proposals.set(proposalId, proposal);
        return true;
    }

    /**
     * Execute a queued proposal
     */
    async execute(proposalId: string): Promise<{ success: boolean; result?: any }> {
        const proposal = this.proposals.get(proposalId);
        if (!proposal || proposal.status !== ProposalStatus.QUEUED) {
            return { success: false };
        }

        const now = Date.now();
        const earliestExecution = proposal.votingEndsAt + proposal.executionDelayMs;
        if (now < earliestExecution) {
            throw new Error(`Cannot execute until ${new Date(earliestExecution).toISOString()}`);
        }

        // Execute based on proposal type
        let result: any;
        try {
            switch (proposal.proposalType) {
                case ProposalType.PARAMETER_CHANGE:
                    result = await this.executeParameterChange(proposal.payload);
                    break;
                case ProposalType.TREASURY_WITHDRAWAL:
                    result = await this.executeTreasuryWithdrawal(proposal.payload);
                    break;
                default:
                    result = { message: 'Execution recorded', payload: proposal.payload };
            }

            proposal.status = ProposalStatus.EXECUTED;
            proposal.executedAt = now;
            this.proposals.set(proposalId, proposal);

            console.log(`[ProposalEngine] Executed proposal ${proposalId}`);
            return { success: true, result };
        } catch (error) {
            console.error(`[ProposalEngine] Execution failed:`, error);
            return { success: false };
        }
    }

    /**
     * Cancel a proposal (only by proposer before voting ends)
     */
    cancel(proposalId: string, requesterId: string): boolean {
        const proposal = this.proposals.get(proposalId);
        if (!proposal) return false;

        if (proposal.proposerId !== requesterId) {
            throw new Error('Only proposer can cancel');
        }

        if (proposal.status !== ProposalStatus.ACTIVE && proposal.status !== ProposalStatus.DRAFT) {
            throw new Error('Cannot cancel at this stage');
        }

        proposal.status = ProposalStatus.CANCELLED;
        this.proposals.set(proposalId, proposal);
        return true;
    }

    /**
     * Get a proposal by ID
     */
    getProposal(proposalId: string): Proposal | undefined {
        return this.proposals.get(proposalId);
    }

    /**
     * Get all active proposals
     */
    getActiveProposals(): Proposal[] {
        return Array.from(this.proposals.values())
            .filter(p => p.status === ProposalStatus.ACTIVE);
    }

    /**
     * Get votes for a proposal
     */
    getVotes(proposalId: string): Vote[] {
        return this.votes.get(proposalId) || [];
    }

    /**
     * Get proposals an agent has voted on
     */
    getVotedProposals(voterId: string): string[] {
        return this.voterToProposals.get(voterId) || [];
    }

    // --- Execution Handlers ---

    private async executeParameterChange(payload: any): Promise<any> {
        console.log('[ProposalEngine] Executing parameter change:', payload);
        // Would update protocol parameters here
        return { updated: true, parameters: payload };
    }

    private async executeTreasuryWithdrawal(payload: any): Promise<any> {
        console.log('[ProposalEngine] Executing treasury withdrawal:', payload);
        // Would process treasury withdrawal here
        return { withdrawn: true, amount: payload.amount, recipient: payload.recipient };
    }
}
