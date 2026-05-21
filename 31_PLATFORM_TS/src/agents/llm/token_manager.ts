/**
 * KAIRON Platform - Token Manager
 * Manages LLM token limits and usage
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface TokenManagerConfig {
    maxTokens: number;
    tokensPerMinute: number;
    tokensPerDay?: number;
}

export class TokenManager {
    private config: TokenManagerConfig;
    private reservedTokens: number = 0;
    private usedTokens: Map<number, number> = new Map(); // minute -> tokens
    private dailyUsage: Map<string, number> = new Map(); // date -> tokens

    constructor(config: TokenManagerConfig) {
        this.config = config;
    }

    /**
     * Estimate tokens in request
     */
    estimateTokens(request: { messages?: any[]; prompt?: string }): number {
        // Simple estimation: ~4 characters per token
        let text = '';
        
        if (request.messages) {
            text = request.messages.map(m => m.content || '').join(' ');
        } else if (request.prompt) {
            text = request.prompt;
        }

        return Math.ceil(text.length / 4);
    }

    /**
     * Reserve tokens for a request
     */
    async reserveTokens(tokens: number): Promise<void> {
        // Check daily limit
        const today = new Date().toISOString().split('T')[0];
        const dailyUsed = this.dailyUsage.get(today) || 0;
        const dailyLimit = this.config.tokensPerDay || Infinity;

        if (dailyUsed + tokens > dailyLimit) {
            throw new Error(`Daily token limit exceeded: ${dailyUsed + tokens} > ${dailyLimit}`);
        }

        // Check per-minute limit
        const now = Math.floor(Date.now() / 60000);
        const minuteUsed = this.usedTokens.get(now) || 0;

        if (minuteUsed + tokens > this.config.tokensPerMinute) {
            // Wait until next minute
            const waitMs = (60 - (Date.now() % 60000)) + 1000;
            await new Promise(resolve => setTimeout(resolve, waitMs));
            return this.reserveTokens(tokens);
        }

        // Check max tokens per request
        if (tokens > this.config.maxTokens) {
            throw new Error(`Request exceeds max tokens: ${tokens} > ${this.config.maxTokens}`);
        }

        this.reservedTokens += tokens;
    }

    /**
     * Record token usage
     */
    recordUsage(tokens: number): void {
        this.reservedTokens = Math.max(0, this.reservedTokens - tokens);

        const now = Math.floor(Date.now() / 60000);
        const current = this.usedTokens.get(now) || 0;
        this.usedTokens.set(now, current + tokens);

        const today = new Date().toISOString().split('T')[0];
        const daily = this.dailyUsage.get(today) || 0;
        this.dailyUsage.set(today, daily + tokens);

        // Cleanup old minute data (keep last 60 minutes)
        const cutoff = now - 60;
        for (const [minute] of this.usedTokens.entries()) {
            if (minute < cutoff) {
                this.usedTokens.delete(minute);
            }
        }
    }

    /**
     * Release reserved tokens (on error)
     */
    releaseTokens(tokens: number): void {
        this.reservedTokens = Math.max(0, this.reservedTokens - tokens);
    }

    /**
     * Get current usage
     */
    getUsage(): {
        reserved: number;
        usedThisMinute: number;
        usedToday: number;
        tokensPerMinute: number;
        tokensPerDay: number;
    } {
        const now = Math.floor(Date.now() / 60000);
        const today = new Date().toISOString().split('T')[0];

        return {
            reserved: this.reservedTokens,
            usedThisMinute: this.usedTokens.get(now) || 0,
            usedToday: this.dailyUsage.get(today) || 0,
            tokensPerMinute: this.config.tokensPerMinute,
            tokensPerDay: this.config.tokensPerDay || Infinity,
        };
    }
}




















