/**
 * KAIRON Platform - State Mesh Sidecar
 * Automatic state synchronization sidecar
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value } from '@kairon/core';

export interface SidecarConfig {
    tenantId: string;
    namespace: string;
    apiUrl: string;
    syncInterval?: number;
    autoSync?: boolean;
}

export class KaironSidecar {
    private config: SidecarConfig;
    private state: Map<string, Value> = new Map();
    private syncInterval?: NodeJS.Timeout;
    private isConnected: boolean = false;

    constructor(config: SidecarConfig) {
        this.config = {
            syncInterval: 5000, // 5 seconds
            autoSync: true,
            ...config,
        };
    }

    /**
     * Start sidecar
     */
    async start(): Promise<void> {
        console.log(`Starting Kairon Sidecar for ${this.config.tenantId}/${this.config.namespace}`);

        // Connect to platform
        await this.connect();

        // Start auto-sync if enabled
        if (this.config.autoSync) {
            this.startAutoSync();
        }
    }

    /**
     * Stop sidecar
     */
    async stop(): Promise<void> {
        console.log('Stopping Kairon Sidecar');

        if (this.syncInterval) {
            clearInterval(this.syncInterval);
        }

        await this.disconnect();
    }

    /**
     * Intercept request (for service mesh integration)
     */
    async interceptRequest(req: any): Promise<any> {
        // In production, would intercept HTTP requests
        // and automatically sync state
        return req;
    }

    /**
     * Sync state
     */
    async syncState(): Promise<void> {
        if (!this.isConnected) {
            await this.connect();
        }

        try {
            // Fetch latest state from platform
            const response = await fetch(
                `${this.config.apiUrl}/api/sync/state?tenant=${this.config.tenantId}&namespace=${this.config.namespace}`
            );

            if (response.ok) {
                const data = await response.json();
                this.mergeState(data.state);
            }
        } catch (error) {
            console.error('Sync failed:', error);
        }
    }

    /**
     * Get state value
     */
    get(key: string): Value | undefined {
        return this.state.get(key);
    }

    /**
     * Set state value
     */
    async set(key: string, value: Value): Promise<void> {
        this.state.set(key, value);

        // Auto-sync to platform
        if (this.config.autoSync) {
            await this.pushState(key, value);
        }
    }

    /**
     * Report metrics
     */
    async reportMetrics(): Promise<void> {
        const metrics = {
            stateSize: this.state.size,
            isConnected: this.isConnected,
            lastSync: Date.now(),
        };

        // In production, would send to metrics endpoint
        console.log('Metrics:', metrics);
    }

    // Private methods

    private async connect(): Promise<void> {
        // In production, would establish WebSocket connection
        this.isConnected = true;
        console.log('Connected to KAIRON Platform');
    }

    private async disconnect(): Promise<void> {
        this.isConnected = false;
        console.log('Disconnected from KAIRON Platform');
    }

    private startAutoSync(): void {
        this.syncInterval = setInterval(() => {
            this.syncState().catch(console.error);
        }, this.config.syncInterval);
    }

    private mergeState(newState: Record<string, Value>): void {
        for (const [key, value] of Object.entries(newState)) {
            this.state.set(key, value);
        }
    }

    private async pushState(key: string, value: Value): Promise<void> {
        try {
            await fetch(`${this.config.apiUrl}/api/sync/push`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                    tenantId: this.config.tenantId,
                    namespace: this.config.namespace,
                    key,
                    value,
                }),
            });
        } catch (error) {
            console.error('Push failed:', error);
        }
    }
}





















