/**
 * KAIRON Platform - Region Manager
 * Multi-region support and edge network
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface Region {
    id: string;
    name: string;
    code: string; // e.g., 'us-east-1', 'eu-west-1'
    endpoint: string;
    latency: number; // ms
    status: 'active' | 'maintenance' | 'degraded';
}

export interface RegionConfig {
    name: string;
    code: string;
    endpoint: string;
}

export interface LatencyMap {
    [regionCode: string]: number;
}

export class RegionManager {
    private regions: Map<string, Region> = new Map();
    private tenantRegions: Map<string, string> = new Map(); // tenantId -> regionCode
    private edgeNodes: Map<string, string[]> = new Map(); // regionCode -> nodeIds

    /**
     * Create region
     */
    async createRegion(config: RegionConfig): Promise<Region> {
        const region: Region = {
            id: `region_${config.code}_${Date.now()}`,
            name: config.name,
            code: config.code,
            endpoint: config.endpoint,
            latency: 0,
            status: 'active',
        };

        this.regions.set(region.code, region);
        this.edgeNodes.set(region.code, []);

        return region;
    }

    /**
     * Set data residency for tenant
     */
    async setDataResidency(tenantId: string, regionCode: string): Promise<void> {
        const region = this.regions.get(regionCode);
        if (!region) {
            throw new Error(`Region ${regionCode} not found`);
        }

        this.tenantRegions.set(tenantId, regionCode);
    }

    /**
     * Get region for tenant
     */
    getTenantRegion(tenantId: string): Region | null {
        const regionCode = this.tenantRegions.get(tenantId);
        if (!regionCode) return null;
        return this.regions.get(regionCode) || null;
    }

    /**
     * Sync cross-region
     */
    async syncCrossRegion(sourceRegion: string, targetRegion: string): Promise<void> {
        const source = this.regions.get(sourceRegion);
        const target = this.regions.get(targetRegion);

        if (!source || !target) {
            throw new Error('Source or target region not found');
        }

        // In production, would sync data between regions
        // This is a simplified version
        console.log(`Syncing from ${sourceRegion} to ${targetRegion}`);
    }

    /**
     * Get region latency
     */
    async getRegionLatency(): Promise<LatencyMap> {
        const latencies: LatencyMap = {};

        for (const [code, region] of this.regions.entries()) {
            // In production, would measure actual latency
            latencies[code] = region.latency || Math.random() * 100;
        }

        return latencies;
    }

    /**
     * Get nearest region
     */
    getNearestRegion(userLocation?: { lat: number; lon: number }): Region | null {
        // Simplified - in production would use geolocation
        const regions = Array.from(this.regions.values())
            .filter(r => r.status === 'active')
            .sort((a, b) => a.latency - b.latency);

        return regions[0] || null;
    }

    /**
     * Add edge node to region
     */
    addEdgeNode(regionCode: string, nodeId: string): void {
        if (!this.edgeNodes.has(regionCode)) {
            this.edgeNodes.set(regionCode, []);
        }
        this.edgeNodes.get(regionCode)!.push(nodeId);
    }

    /**
     * Get edge nodes for region
     */
    getEdgeNodes(regionCode: string): string[] {
        return this.edgeNodes.get(regionCode) || [];
    }

    /**
     * List all regions
     */
    listRegions(): Region[] {
        return Array.from(this.regions.values());
    }

    /**
     * Get region by code
     */
    getRegion(regionCode: string): Region | null {
        return this.regions.get(regionCode) || null;
    }
}





















