/**
 * KAIRON Core - GaslessSponsor
 * Gasless transaction sponsorship for agents
 * 
 * Enables meta-transactions where a sponsor pays gas fees
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { SponsorConfig, UserOperation } from './types';

/**
 * Sponsorship request
 */
export interface SponsorshipRequest {
    id: string;
    userOperation: Partial<UserOperation>;
    requestedAt: number;
    agentAddress: string;
    operationType: string;
    estimatedGas: bigint;
}

/**
 * Sponsorship result
 */
export interface SponsorshipResult {
    approved: boolean;
    reason?: string;
    sponsorSignature?: Uint8Array;
    paymasterData?: Uint8Array;
    gasLimit?: bigint;
}

/**
 * Daily usage tracking
 */
interface DailyUsage {
    date: string;
    gasUsed: bigint;
    operationCount: number;
}

/**
 * GaslessSponsor - Manages gasless transaction sponsorship
 * 
 * Sponsors can cover gas costs for approved operations,
 * enabling agents to operate without holding native tokens.
 */
export class GaslessSponsor {
    private config: SponsorConfig;
    private dailyUsage: Map<string, DailyUsage> = new Map(); // agentAddress -> usage
    private sponsoredOperations: Map<string, SponsorshipRequest> = new Map();
    private requestCounter: number = 0;

    constructor(config: SponsorConfig) {
        this.config = config;
    }

    /**
     * Request sponsorship for an operation
     */
    requestSponsorship(
        agentAddress: string,
        operationType: string,
        estimatedGas: bigint,
        userOp?: Partial<UserOperation>
    ): SponsorshipRequest {
        this.requestCounter++;

        const request: SponsorshipRequest = {
            id: `sponsor_${this.requestCounter}_${Date.now()}`,
            userOperation: userOp || {},
            requestedAt: Date.now(),
            agentAddress,
            operationType,
            estimatedGas
        };

        this.sponsoredOperations.set(request.id, request);
        return request;
    }

    /**
     * Evaluate and potentially approve a sponsorship request
     */
    evaluateSponsorship(requestId: string): SponsorshipResult {
        const request = this.sponsoredOperations.get(requestId);

        if (!request) {
            return { approved: false, reason: 'Request not found' };
        }

        // Check if operation type is allowed
        if (!this.config.allowedOperations.includes(request.operationType)) {
            return {
                approved: false,
                reason: `Operation type ${request.operationType} not sponsored`
            };
        }

        // Check gas limit
        if (request.estimatedGas > this.config.maxGasPerOp) {
            return {
                approved: false,
                reason: `Gas ${request.estimatedGas} exceeds max ${this.config.maxGasPerOp}`
            };
        }

        // Check daily budget
        const usage = this.getDailyUsage(request.agentAddress);
        if (usage.gasUsed + request.estimatedGas > this.config.dailyGasBudget) {
            return {
                approved: false,
                reason: 'Daily gas budget exceeded'
            };
        }

        // Approve and update usage
        this.recordUsage(request.agentAddress, request.estimatedGas);

        // Generate mock paymaster data (in production this would be real signature)
        const paymasterData = this.generatePaymasterData(request);

        return {
            approved: true,
            sponsorSignature: this.signSponsorship(request),
            paymasterData,
            gasLimit: this.config.maxGasPerOp
        };
    }

    /**
     * Get daily usage for an agent
     */
    getDailyUsage(agentAddress: string): DailyUsage {
        const today = new Date().toISOString().split('T')[0];
        const key = `${agentAddress}_${today}`;

        let usage = this.dailyUsage.get(key);
        if (!usage) {
            usage = { date: today, gasUsed: BigInt(0), operationCount: 0 };
            this.dailyUsage.set(key, usage);
        }

        return usage;
    }

    /**
     * Get remaining daily gas budget for an agent
     */
    getRemainingBudget(agentAddress: string): bigint {
        const usage = this.getDailyUsage(agentAddress);
        const remaining = this.config.dailyGasBudget - usage.gasUsed;
        return remaining > 0 ? remaining : BigInt(0);
    }

    /**
     * Get sponsor configuration
     */
    getConfig(): SponsorConfig {
        return { ...this.config };
    }

    /**
     * Update allowed operations
     */
    updateAllowedOperations(operations: string[]): void {
        this.config.allowedOperations = operations;
    }

    /**
     * Update gas budgets
     */
    updateBudgets(maxGasPerOp: bigint, dailyBudget: bigint): void {
        this.config.maxGasPerOp = maxGasPerOp;
        this.config.dailyGasBudget = dailyBudget;
    }

    /**
     * Get sponsorship statistics
     */
    getStats(): {
        totalSponsored: number;
        totalGasSponsored: bigint;
        uniqueAgents: number;
    } {
        let totalGas = BigInt(0);
        const agents = new Set<string>();

        for (const usage of this.dailyUsage.values()) {
            totalGas += usage.gasUsed;
        }

        for (const request of this.sponsoredOperations.values()) {
            agents.add(request.agentAddress);
        }

        return {
            totalSponsored: this.sponsoredOperations.size,
            totalGasSponsored: totalGas,
            uniqueAgents: agents.size
        };
    }

    /**
     * Clean up old daily usage records
     */
    cleanupOldRecords(olderThanDays: number = 7): number {
        const cutoffDate = new Date();
        cutoffDate.setDate(cutoffDate.getDate() - olderThanDays);
        const cutoff = cutoffDate.toISOString().split('T')[0];

        let cleaned = 0;
        for (const [key, usage] of this.dailyUsage) {
            if (usage.date < cutoff) {
                this.dailyUsage.delete(key);
                cleaned++;
            }
        }

        return cleaned;
    }

    // --- Private Methods ---

    private recordUsage(agentAddress: string, gasUsed: bigint): void {
        const today = new Date().toISOString().split('T')[0];
        const key = `${agentAddress}_${today}`;

        const usage = this.getDailyUsage(agentAddress);
        usage.gasUsed += gasUsed;
        usage.operationCount++;
        this.dailyUsage.set(key, usage);
    }

    private generatePaymasterData(request: SponsorshipRequest): Uint8Array {
        // In production, this would be actual paymaster signature data
        const data = JSON.stringify({
            sponsor: this.config.sponsorAddress,
            requestId: request.id,
            agentAddress: request.agentAddress,
            maxGas: this.config.maxGasPerOp.toString(),
            validUntil: Date.now() + 3600000 // 1 hour validity
        });

        return new TextEncoder().encode(data);
    }

    private signSponsorship(request: SponsorshipRequest): Uint8Array {
        // In production, this would use actual cryptographic signing
        const toSign = `${request.id}:${request.agentAddress}:${request.estimatedGas}`;
        const signature = new Uint8Array(64);
        for (let i = 0; i < 64; i++) {
            signature[i] = toSign.charCodeAt(i % toSign.length) ^ 0xAA;
        }
        return signature;
    }
}
