/**
 * KAIRON Platform - LLM Cache
 * Caches LLM responses to reduce API calls and costs
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { LLMRequest, LLMResponse } from '../types';

export interface LLMCacheConfig {
    ttl?: number; // Time to live in seconds
    maxSize?: number; // Maximum cache entries
}

export class LLMCache {
    private cache: Map<string, { response: LLMResponse; expiresAt: number }> = new Map();
    private config: LLMCacheConfig;

    constructor(config: LLMCacheConfig = {}) {
        this.config = {
            ttl: config.ttl || 3600, // 1 hour default
            maxSize: config.maxSize || 1000,
        };
    }

    /**
     * Generate cache key from request
     */
    private getCacheKey(request: LLMRequest): string {
        // Create deterministic key from request
        const key = {
            model: request.model,
            messages: request.messages,
            temperature: request.temperature,
            maxTokens: request.maxTokens,
        };
        return JSON.stringify(key);
    }

    /**
     * Get cached response
     */
    async get(request: LLMRequest): Promise<LLMResponse | null> {
        const key = this.getCacheKey(request);
        const cached = this.cache.get(key);

        if (!cached) {
            return null;
        }

        // Check expiration
        if (Date.now() > cached.expiresAt) {
            this.cache.delete(key);
            return null;
        }

        return cached.response;
    }

    /**
     * Set cached response
     */
    async set(request: LLMRequest, response: LLMResponse): Promise<void> {
        const key = this.getCacheKey(request);
        const expiresAt = Date.now() + (this.config.ttl! * 1000);

        // Evict if cache is full
        if (this.cache.size >= this.config.maxSize!) {
            this.evictOldest();
        }

        this.cache.set(key, { response, expiresAt });
    }

    /**
     * Evict oldest entry
     */
    private evictOldest(): void {
        let oldestKey: string | null = null;
        let oldestExpires = Infinity;

        for (const [key, value] of this.cache.entries()) {
            if (value.expiresAt < oldestExpires) {
                oldestExpires = value.expiresAt;
                oldestKey = key;
            }
        }

        if (oldestKey) {
            this.cache.delete(oldestKey);
        }
    }

    /**
     * Clear expired entries
     */
    cleanup(): void {
        const now = Date.now();
        for (const [key, value] of this.cache.entries()) {
            if (now > value.expiresAt) {
                this.cache.delete(key);
            }
        }
    }

    /**
     * Clear all cache
     */
    clear(): void {
        this.cache.clear();
    }

    /**
     * Get cache stats
     */
    getStats(): {
        size: number;
        maxSize: number;
        hitRate: number;
    } {
        return {
            size: this.cache.size,
            maxSize: this.config.maxSize!,
            hitRate: 0, // Would need to track hits/misses
        };
    }
}




















