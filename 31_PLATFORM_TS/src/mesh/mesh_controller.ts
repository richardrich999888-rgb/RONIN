/**
 * KAIRON Platform - State Mesh Controller
 * Orchestrates sidecars and manages mesh
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { KaironSidecar, SidecarConfig } from './sidecar';

export interface MeshConfig {
    apiUrl: string;
    defaultSyncInterval?: number;
    autoDiscovery?: boolean;
}

export interface MeshNode {
    id: string;
    tenantId: string;
    namespace: string;
    sidecar: KaironSidecar;
    status: 'active' | 'inactive';
    lastSync: number;
}

export class MeshController {
    private config: MeshConfig;
    private nodes: Map<string, MeshNode> = new Map();
    private healthCheckInterval?: NodeJS.Timeout;

    constructor(config: MeshConfig) {
        this.config = {
            defaultSyncInterval: 5000,
            autoDiscovery: true,
            ...config,
        };
    }

    /**
     * Register sidecar
     */
    async registerSidecar(config: SidecarConfig): Promise<string> {
        const nodeId = `node_${config.tenantId}_${config.namespace}_${Date.now()}`;

        const sidecar = new KaironSidecar({
            ...config,
            apiUrl: this.config.apiUrl,
            syncInterval: config.syncInterval || this.config.defaultSyncInterval,
        });

        await sidecar.start();

        const node: MeshNode = {
            id: nodeId,
            tenantId: config.tenantId,
            namespace: config.namespace,
            sidecar,
            status: 'active',
            lastSync: Date.now(),
        };

        this.nodes.set(nodeId, node);

        return nodeId;
    }

    /**
     * Unregister sidecar
     */
    async unregisterSidecar(nodeId: string): Promise<void> {
        const node = this.nodes.get(nodeId);
        if (!node) {
            throw new Error(`Node ${nodeId} not found`);
        }

        await node.sidecar.stop();
        this.nodes.delete(nodeId);
    }

    /**
     * Get mesh status
     */
    getMeshStatus(): {
        totalNodes: number;
        activeNodes: number;
        nodes: Array<{
            id: string;
            tenantId: string;
            namespace: string;
            status: string;
            lastSync: number;
        }>;
    } {
        const nodes = Array.from(this.nodes.values());

        return {
            totalNodes: nodes.length,
            activeNodes: nodes.filter(n => n.status === 'active').length,
            nodes: nodes.map(n => ({
                id: n.id,
                tenantId: n.tenantId,
                namespace: n.namespace,
                status: n.status,
                lastSync: n.lastSync,
            })),
        };
    }

    /**
     * Sync all nodes
     */
    async syncAll(): Promise<void> {
        const promises = Array.from(this.nodes.values())
            .filter(n => n.status === 'active')
            .map(n => {
                return n.sidecar.syncState()
                    .then(() => {
                        n.lastSync = Date.now();
                    })
                    .catch(error => {
                        console.error(`Sync failed for node ${n.id}:`, error);
                        n.status = 'inactive';
                    });
            });

        await Promise.all(promises);
    }

    /**
     * Start health checks
     */
    startHealthChecks(interval: number = 30000): void {
        this.healthCheckInterval = setInterval(() => {
            this.performHealthChecks();
        }, interval);
    }

    /**
     * Stop health checks
     */
    stopHealthChecks(): void {
        if (this.healthCheckInterval) {
            clearInterval(this.healthCheckInterval);
        }
    }

    /**
     * Get node by ID
     */
    getNode(nodeId: string): MeshNode | null {
        return this.nodes.get(nodeId) || null;
    }

    /**
     * List nodes for tenant
     */
    listNodesForTenant(tenantId: string): MeshNode[] {
        return Array.from(this.nodes.values())
            .filter(n => n.tenantId === tenantId);
    }

    // Private methods

    private async performHealthChecks(): Promise<void> {
        for (const node of this.nodes.values()) {
            try {
                await node.sidecar.reportMetrics();
                node.status = 'active';
            } catch (error) {
                console.error(`Health check failed for node ${node.id}:`, error);
                node.status = 'inactive';
            }
        }
    }
}





















