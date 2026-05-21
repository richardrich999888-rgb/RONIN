/**
 * KAIRON Platform - Edge Node
 * Edge network node for low-latency global distribution
 */

import { Value } from '@kairon/core';

export interface EdgeNodeConfig {
    region: string;
    nodeId: string;
    apiUrl: string;
    cacheSize?: number;
    ttl?: number;
}

export class EdgeNode {
    private config: EdgeNodeConfig;
    private cache: Map<string, { value: Value; timestamp: number }> = new Map();
    private originConnections: Map<string, WebSocket> = new Map();

    constructor(config: EdgeNodeConfig) {
        this.config = {
            cacheSize: 10000,
            ttl: 300000, // 5 minutes
            ...config,
        };
    }

    /**
     * Handle request
     */
    async handleRequest(req: {
        method: string;
        path: string;
        tenantId: string;
        namespace: string;
        key?: string;
    }): Promise<{ status: number; body: any }> {
        // Check cache first
        if (req.method === 'GET' && req.key) {
            const cached = this.getFromCache(req.tenantId, req.namespace, req.key);
            if (cached) {
                return {
                    status: 200,
                    body: cached,
                };
            }
        }

        // Forward to origin
        const response = await this.forwardToOrigin(req);

        // Cache response
        if (req.method === 'GET' && response.status === 200) {
            this.cacheState(req.tenantId, req.namespace, req.key!, response.body);
        }

        return response;
    }

    /**
     * Cache state
     */
    async cacheState(tenantId: string, namespace: string, key: string, state: Value): Promise<void> {
        const cacheKey = `${tenantId}:${namespace}:${key}`;
        
        this.cache.set(cacheKey, {
            value: state,
            timestamp: Date.now(),
        });

        // Evict old entries if cache is full
        if (this.cache.size > this.config.cacheSize!) {
            this.evictOldEntries();
        }
    }

    /**
     * Sync with origin
     */
    async syncWithOrigin(): Promise<void> {
        // In production, would sync state from origin
        console.log(`Syncing edge node ${this.config.nodeId} with origin`);
    }

    /**
     * Get latency to origin
     */
    async getLatency(): Promise<number> {
        const start = Date.now();
        
        try {
            await fetch(`${this.config.apiUrl}/health`, {
                method: 'GET',
                signal: AbortSignal.timeout(5000),
            });
            
            return Date.now() - start;
        } catch {
            return Infinity;
        }
    }

    /**
     * Get cache statistics
     */
    getCacheStats(): {
        size: number;
        hitRate: number;
        evictions: number;
    } {
        return {
            size: this.cache.size,
            hitRate: 0.85, // Would track in production
            evictions: 0, // Would track in production
        };
    }

    // Private methods

    private getFromCache(tenantId: string, namespace: string, key: string): Value | null {
        const cacheKey = `${tenantId}:${namespace}:${key}`;
        const cached = this.cache.get(cacheKey);

        if (!cached) {
            return null;
        }

        // Check TTL
        if (Date.now() - cached.timestamp > this.config.ttl!) {
            this.cache.delete(cacheKey);
            return null;
        }

        return cached.value;
    }

    private async forwardToOrigin(req: any): Promise<{ status: number; body: any }> {
        // In production, would forward to origin server
        const response = await fetch(`${this.config.apiUrl}${req.path}`, {
            method: req.method,
            headers: {
                'Content-Type': 'application/json',
                'X-Tenant-Id': req.tenantId,
            },
            body: req.method !== 'GET' ? JSON.stringify(req.body) : undefined,
        });

        return {
            status: response.status,
            body: await response.json(),
        };
    }

    private evictOldEntries(): void {
        // Evict oldest entries
        const entries = Array.from(this.cache.entries())
            .sort((a, b) => a[1].timestamp - b[1].timestamp);

        const toEvict = Math.floor(this.cache.size * 0.1); // Evict 10%
        for (let i = 0; i < toEvict; i++) {
            this.cache.delete(entries[i][0]);
        }
    }
}





















