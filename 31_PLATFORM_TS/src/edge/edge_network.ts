/**
 * KAIRON Platform - Edge Network
 * Global edge network orchestration
 */

import { EdgeNode, EdgeNodeConfig } from './edge_node';
import { RegionManager } from '../regions/region_manager';

export interface EdgeNetworkConfig {
    regions: string[];
    defaultCacheSize?: number;
    defaultTTL?: number;
}

export class EdgeNetwork {
    private nodes: Map<string, EdgeNode> = new Map();
    private regionManager: RegionManager;
    private config: EdgeNetworkConfig;

    constructor(regionManager: RegionManager, config: EdgeNetworkConfig) {
        this.regionManager = regionManager;
        this.config = config;
    }

    /**
     * Deploy edge node
     */
    async deployEdgeNode(regionCode: string, config: Omit<EdgeNodeConfig, 'region'>): Promise<EdgeNode> {
        const region = this.regionManager.getRegion(regionCode);
        if (!region) {
            throw new Error(`Region ${regionCode} not found`);
        }

        const edgeConfig: EdgeNodeConfig = {
            ...config,
            region: regionCode,
            apiUrl: region.endpoint,
        };

        const node = new EdgeNode(edgeConfig);
        this.nodes.set(config.nodeId, node);

        // Register with region manager
        this.regionManager.addEdgeNode(regionCode, config.nodeId);

        return node;
    }

    /**
     * Get edge node for region
     */
    getEdgeNode(regionCode: string): EdgeNode | null {
        const nodeIds = this.regionManager.getEdgeNodes(regionCode);
        if (nodeIds.length === 0) {
            return null;
        }

        // Return first node (in production would use load balancing)
        return this.nodes.get(nodeIds[0]) || null;
    }

    /**
     * Route request to nearest edge node
     */
    async routeToNearestEdge(tenantId: string, request: any): Promise<any> {
        const region = this.regionManager.getTenantRegion(tenantId);
        if (!region) {
            // No region preference, use default
            const defaultRegion = this.config.regions[0];
            const node = this.getEdgeNode(defaultRegion);
            if (node) {
                return node.handleRequest(request);
            }
        } else {
            const node = this.getEdgeNode(region.code);
            if (node) {
                return node.handleRequest(request);
            }
        }

        // Fallback to origin
        throw new Error('No edge node available');
    }

    /**
     * Get network statistics
     */
    getNetworkStats(): {
        totalNodes: number;
        nodesByRegion: Record<string, number>;
        averageLatency: number;
        cacheHitRate: number;
    } {
        const nodesByRegion: Record<string, number> = {};
        let totalLatency = 0;
        let totalHitRate = 0;
        let nodeCount = 0;

        for (const [nodeId, node] of this.nodes.entries()) {
            const region = (node as any).config.region;
            nodesByRegion[region] = (nodesByRegion[region] || 0) + 1;

            const stats = node.getCacheStats();
            totalHitRate += stats.hitRate;
            nodeCount++;
        }

        return {
            totalNodes: this.nodes.size,
            nodesByRegion,
            averageLatency: totalLatency / nodeCount || 0,
            cacheHitRate: totalHitRate / nodeCount || 0,
        };
    }

    /**
     * Sync all edge nodes
     */
    async syncAllNodes(): Promise<void> {
        const promises = Array.from(this.nodes.values()).map(node =>
            node.syncWithOrigin().catch(console.error)
        );

        await Promise.all(promises);
    }
}





















