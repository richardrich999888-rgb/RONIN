/**
 * KAIRON Platform - LLM Adapter with Bottleneck Solutions
 * Handles LLM API calls with rate limiting, caching, and token management
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { LLMRequest, LLMResponse, LLMConfig } from '../types';
import { RateLimiter } from '../../gateway/rate_limiter';
import { TokenManager } from './token_manager';
import { LLMCache } from './llm_cache';

export interface LLMAdapterConfig {
    provider: 'openai' | 'anthropic' | 'google' | 'custom';
    apiKey: string;
    baseURL?: string;
    model?: string;
    maxTokens?: number;
    rateLimit?: {
        requestsPerMinute?: number;
        tokensPerMinute?: number;
    };
    cacheEnabled?: boolean;
    cacheTTL?: number;
}

export class LLMAdapter {
    private config: LLMAdapterConfig;
    private rateLimiter: RateLimiter;
    private tokenManager: TokenManager;
    private cache: LLMCache | null = null;

    constructor(config: LLMAdapterConfig) {
        this.config = config;
        
        // Initialize rate limiter
        this.rateLimiter = new RateLimiter({
            requestsPerMinute: config.rateLimit?.requestsPerMinute || 60,
            requestsPerHour: config.rateLimit?.requestsPerMinute ? config.rateLimit.requestsPerMinute * 60 : 3600,
            requestsPerDay: 100000,
        });

        // Initialize token manager
        this.tokenManager = new TokenManager({
            maxTokens: config.maxTokens || 4096,
            tokensPerMinute: config.rateLimit?.tokensPerMinute || 100000,
        });

        // Initialize cache if enabled
        if (config.cacheEnabled !== false) {
            this.cache = new LLMCache({
                ttl: config.cacheTTL || 3600,
            });
        }
    }

    /**
     * Make LLM request with bottleneck handling
     */
    async request(request: LLMRequest): Promise<LLMResponse> {
        // Check cache first
        if (this.cache) {
            const cached = await this.cache.get(request);
            if (cached) {
                return cached;
            }
        }

        // Check rate limits
        await this.rateLimiter.checkLimit('llm', '/api/llm');

        // Check token limits
        const tokens = this.tokenManager.estimateTokens(request);
        await this.tokenManager.reserveTokens(tokens);

        try {
            // Make actual LLM request
            const response = await this.makeLLMRequest(request);

            // Cache response
            if (this.cache) {
                await this.cache.set(request, response);
            }

            // Update token usage
            this.tokenManager.recordUsage(response.usage?.totalTokens || tokens);

            return response;
        } catch (error: any) {
            // Release reserved tokens on error
            this.tokenManager.releaseTokens(tokens);
            throw error;
        }
    }

    /**
     * Make actual LLM API request
     */
    private async makeLLMRequest(request: LLMRequest): Promise<LLMResponse> {
        const url = this.config.baseURL || this.getDefaultURL();
        const headers = {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${this.config.apiKey}`,
        };

        const body = {
            model: request.model || this.config.model || 'gpt-4',
            messages: request.messages,
            max_tokens: request.maxTokens || this.config.maxTokens || 4096,
            temperature: request.temperature || 0.7,
            ...request.options,
        };

        const response = await fetch(url, {
            method: 'POST',
            headers,
            body: JSON.stringify(body),
        });

        if (!response.ok) {
            throw new Error(`LLM API error: ${response.status} ${response.statusText}`);
        }

        const data = await response.json();

        return {
            content: data.choices[0]?.message?.content || '',
            usage: {
                promptTokens: data.usage?.prompt_tokens || 0,
                completionTokens: data.usage?.completion_tokens || 0,
                totalTokens: data.usage?.total_tokens || 0,
            },
            model: data.model || body.model,
            finishReason: data.choices[0]?.finish_reason || 'stop',
        };
    }

    /**
     * Get default URL for provider
     */
    private getDefaultURL(): string {
        switch (this.config.provider) {
            case 'openai':
                return 'https://api.openai.com/v1/chat/completions';
            case 'anthropic':
                return 'https://api.anthropic.com/v1/messages';
            case 'google':
                return 'https://generativelanguage.googleapis.com/v1/models';
            default:
                throw new Error(`Unknown provider: ${this.config.provider}`);
        }
    }

    /**
     * Stream LLM response (for long responses)
     */
    async *stream(request: LLMRequest): AsyncGenerator<string, void, unknown> {
        // Similar to request but with streaming
        // Implementation would use SSE or similar
        yield '';
    }
}




















