/**
 * KAIRON - Global Infrastructure Platform
 * Multi-region deployment for billion-dollar valuation
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';
import { V } from '../types';

export interface Region {
    id: string;
    name: string;
    location: {
        country: string;
        city: string;
        coordinates: { lat: number; lon: number };
    };
    status: 'active' | 'maintenance' | 'degraded';
    nodes: string[];
    latency: Map<string, number>; // latency to other regions (ms)
    capacity: {
        maxNodes: number;
        currentNodes: number;
        maxStorage: number;
        currentStorage: number;
    };
    dataResidency: string[]; // countries that can use this region
}

export interface EdgeNode {
    id: string;
    regionId: string;
    node: HardenedKaironNode;
    status: 'active' | 'inactive' | 'syncing' | 'degraded';
    lastSync: number;
    cache: Map<string, { value: any; timestamp: number; ttl: number }>;
    metrics: {
        requests: number;
        cacheHits: number;
        cacheMisses: number;
        syncs: number;
        latency: number; // average latency (ms)
    };
}

export interface GlobalNetworkMetrics {
    totalRegions: number;
    totalEdgeNodes: number;
    totalConnections: number;
    averageLatency: number;
    globalCoverage: number; // percentage of world population covered
    dataResidencyCompliance: string[]; // GDPR, etc.
    networkHealth: 'excellent' | 'good' | 'degraded' | 'critical';
}

/**
 * Global Infrastructure Platform
 * 
 * Creates network effects and enables global enterprise customers:
 * - Multi-region deployment
 * - Edge computing
 * - Geo-replication
 * - Data residency compliance
 * - Low latency globally
 */
export class GlobalNetwork {
    private regions: Map<string, Region>;
    private edgeNodes: Map<string, EdgeNode>;
    private baseNode: HardenedKaironNode;
    private replicationGraph: Map<string, Set<string>>; // region -> connected regions

    constructor(baseNode: HardenedKaironNode) {
        this.regions = new Map();
        this.edgeNodes = new Map();
        this.baseNode = baseNode;
        this.replicationGraph = new Map();
    }

    /**
     * Add region
     */
    addRegion(region: Omit<Region, 'nodes' | 'latency' | 'capacity'>): Region {
        const fullRegion: Region = {
            ...region,
            nodes: [],
            latency: new Map(),
            capacity: {
                maxNodes: 10000,
                currentNodes: 0,
                maxStorage: 100 * 1024 * 1024 * 1024 * 1024, // 100TB
                currentStorage: 0
            }
        };

        this.regions.set(region.id, fullRegion);
        this.replicationGraph.set(region.id, new Set());

        return fullRegion;
    }

    /**
     * Deploy edge node in region
     */
    async deployEdgeNode(regionId: string, nodeId: string): Promise<EdgeNode> {
        const region = this.regions.get(regionId);
        if (!region) {
            throw new Error(`Region ${regionId} not found`);
        }

        if (region.capacity.currentNodes >= region.capacity.maxNodes) {
            throw new Error(`Region ${regionId} at capacity`);
        }

        // Create edge node
        const edgeNode: EdgeNode = {
            id: nodeId,
            regionId,
            node: new HardenedKaironNode({
                nodeId: `edge-${regionId}-${nodeId}`,
                identity: {
                    id: `edge-${regionId}-${nodeId}-identity`,
                    publicKey: `pk-edge-${regionId}-${nodeId}`,
                    name: `Edge Node ${nodeId}`,
                    claims: new Map([['regionId', regionId], ['type', 'edge']])
                },
                enableProofs: true,
                enableSelfHealing: true,
                enableMDCR: true,
                enableML: true,
                enableSigning: false,
                enableRateLimiting: true
            }),
            status: 'active',
            lastSync: Date.now(),
            cache: new Map(),
            metrics: {
                requests: 0,
                cacheHits: 0,
                cacheMisses: 0,
                syncs: 0,
                latency: 0
            }
        };

        this.edgeNodes.set(nodeId, edgeNode);
        region.nodes.push(nodeId);
        region.capacity.currentNodes++;

        // Connect to base node for sync
        await this.syncEdgeNode(nodeId);

        return edgeNode;
    }

    /**
     * Sync edge node with base
     */
    async syncEdgeNode(edgeNodeId: string): Promise<void> {
        const edgeNode = this.edgeNodes.get(edgeNodeId);
        if (!edgeNode) {
            throw new Error('Edge node not found');
        }

        edgeNode.status = 'syncing';

        try {
            // Get changes from base node
            const baseClock = this.baseNode.getBaseNode().getClock();
            const edgeClock = edgeNode.node.getBaseNode().getClock();
            
            const baseChanges = this.baseNode.getBaseNode().getChanges(edgeClock);
            const edgeChanges = edgeNode.node.getBaseNode().getChanges(baseClock);

            // Apply changes
            if (baseChanges.length > 0) {
                await edgeNode.node.receiveOperations(baseChanges);
            }

            if (edgeChanges.length > 0) {
                await this.baseNode.receiveOperations(edgeChanges);
            }

            edgeNode.lastSync = Date.now();
            edgeNode.status = 'active';
            edgeNode.metrics.syncs++;
        } catch (error) {
            edgeNode.status = 'degraded';
            throw error;
        }
    }

    /**
     * Get value from nearest edge node
     */
    async getFromNearestEdge(key: string, userLocation?: { lat: number; lon: number }): Promise<any> {
        // Find nearest edge node
        const nearestEdge = this.findNearestEdgeNode(userLocation);
        if (!nearestEdge) {
            // Fallback to base node
            return this.baseNode.get(key);
        }

        const startTime = Date.now();
        nearestEdge.metrics.requests++;

        // Check cache
        const cached = nearestEdge.cache.get(key);
        if (cached && Date.now() < cached.timestamp + cached.ttl) {
            nearestEdge.metrics.cacheHits++;
            const latency = Date.now() - startTime;
            nearestEdge.metrics.latency = (nearestEdge.metrics.latency + latency) / 2;
            return cached.value;
        }

        // Cache miss - get from node
        nearestEdge.metrics.cacheMisses++;
        const value = nearestEdge.node.get(key);

        // Update cache
        if (value) {
            nearestEdge.cache.set(key, {
                value,
                timestamp: Date.now(),
                ttl: 60000 // 1 minute TTL
            });
        }

        const latency = Date.now() - startTime;
        nearestEdge.metrics.latency = (nearestEdge.metrics.latency + latency) / 2;

        return value;
    }

    /**
     * Find nearest edge node
     */
    private findNearestEdgeNode(userLocation?: { lat: number; lon: number }): EdgeNode | undefined {
        if (!userLocation) {
            // Return first active edge node
            return Array.from(this.edgeNodes.values()).find(e => e.status === 'active');
        }

        // Find region with minimum distance
        let nearestRegion: Region | undefined;
        let minDistance = Infinity;

        for (const region of this.regions.values()) {
            if (region.status !== 'active') continue;

            const distance = this.calculateDistance(
                userLocation,
                region.location.coordinates
            );

            if (distance < minDistance) {
                minDistance = distance;
                nearestRegion = region;
            }
        }

        if (!nearestRegion) {
            return undefined;
        }

        // Find active edge node in nearest region
        return Array.from(this.edgeNodes.values())
            .find(e => e.regionId === nearestRegion!.id && e.status === 'active');
    }

    /**
     * Calculate distance between two coordinates (Haversine formula)
     */
    private calculateDistance(
        point1: { lat: number; lon: number },
        point2: { lat: number; lon: number }
    ): number {
        const R = 6371; // Earth's radius in km
        const dLat = this.toRad(point2.lat - point1.lat);
        const dLon = this.toRad(point2.lon - point1.lon);
        const a =
            Math.sin(dLat / 2) * Math.sin(dLat / 2) +
            Math.cos(this.toRad(point1.lat)) * Math.cos(this.toRad(point2.lat)) *
            Math.sin(dLon / 2) * Math.sin(dLon / 2);
        const c = 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
        return R * c;
    }

    private toRad(degrees: number): number {
        return degrees * (Math.PI / 180);
    }

    /**
     * Connect regions for replication
     */
    connectRegions(regionId1: string, regionId2: string): void {
        const conn1 = this.replicationGraph.get(regionId1);
        const conn2 = this.replicationGraph.get(regionId2);

        if (conn1 && conn2) {
            conn1.add(regionId2);
            conn2.add(regionId1);

            // Update latency
            const region1 = this.regions.get(regionId1);
            const region2 = this.regions.get(regionId2);

            if (region1 && region2) {
                const distance = this.calculateDistance(
                    region1.location.coordinates,
                    region2.location.coordinates
                );
                const latency = Math.round(distance * 0.1); // Rough estimate: 0.1ms per km
                region1.latency.set(regionId2, latency);
                region2.latency.set(regionId1, latency);
            }
        }
    }

    /**
     * Replicate data across regions
     */
    async replicateData(key: string, value: any, targetRegions: string[]): Promise<void> {
        for (const regionId of targetRegions) {
            const region = this.regions.get(regionId);
            if (!region || region.status !== 'active') {
                continue;
            }

            // Find edge node in region
            const edgeNode = Array.from(this.edgeNodes.values())
                .find(e => e.regionId === regionId && e.status === 'active');

            if (edgeNode) {
                await edgeNode.node.set(key, typeof value === 'object' ? V.map(value) : V.scalar(value));
            }
        }
    }

    /**
     * Get global network metrics
     */
    getGlobalMetrics(): GlobalNetworkMetrics {
        const totalRegions = this.regions.size;
        const totalEdgeNodes = this.edgeNodes.size;
        
        // Calculate total connections
        let totalConnections = 0;
        for (const connections of this.replicationGraph.values()) {
            totalConnections += connections.size;
        }

        // Calculate average latency
        let totalLatency = 0;
        let latencyCount = 0;
        for (const region of this.regions.values()) {
            for (const latency of region.latency.values()) {
                totalLatency += latency;
                latencyCount++;
            }
        }
        const averageLatency = latencyCount > 0 ? totalLatency / latencyCount : 0;

        // Calculate coverage (simplified - based on regions)
        const globalCoverage = Math.min(100, (totalRegions / 20) * 100); // Assume 20 regions = 100% coverage

        // Data residency compliance
        const dataResidencyCompliance: string[] = [];
        for (const region of this.regions.values()) {
            if (region.dataResidency.includes('EU')) {
                dataResidencyCompliance.push('GDPR');
            }
            if (region.dataResidency.includes('US')) {
                dataResidencyCompliance.push('CCPA');
            }
        }

        // Network health
        const activeRegions = Array.from(this.regions.values()).filter(r => r.status === 'active').length;
        const healthRatio = activeRegions / totalRegions;
        let networkHealth: GlobalNetworkMetrics['networkHealth'];
        if (healthRatio >= 0.95) {
            networkHealth = 'excellent';
        } else if (healthRatio >= 0.8) {
            networkHealth = 'good';
        } else if (healthRatio >= 0.5) {
            networkHealth = 'degraded';
        } else {
            networkHealth = 'critical';
        }

        return {
            totalRegions,
            totalEdgeNodes,
            totalConnections,
            averageLatency,
            globalCoverage,
            dataResidencyCompliance: Array.from(new Set(dataResidencyCompliance)),
            networkHealth
        };
    }

    /**
     * Get region
     */
    getRegion(regionId: string): Region | undefined {
        return this.regions.get(regionId);
    }

    /**
     * Get all regions
     */
    getAllRegions(): Region[] {
        return Array.from(this.regions.values());
    }

    /**
     * Get edge node
     */
    getEdgeNode(edgeNodeId: string): EdgeNode | undefined {
        return this.edgeNodes.get(edgeNodeId);
    }
}




















