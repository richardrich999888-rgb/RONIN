/**
 * KAIRON Platform - Edge Network Tests
 * Comprehensive tests for edge network
 */

import { EdgeNode } from '../src/edge/edge_node';
import { EdgeNetwork } from '../src/edge/edge_network';
import { RegionManager } from '../src/regions/region_manager';

describe('EdgeNode', () => {
    let edgeNode: EdgeNode;

    beforeEach(() => {
        edgeNode = new EdgeNode({
            region: 'us-east-1',
            nodeId: 'edge1',
            apiUrl: 'https://api.kairon.io',
        });
    });

    describe('cacheState', () => {
        it('should cache state', async () => {
            await edgeNode.cacheState('tenant1', 'namespace1', 'key1', {
                type: 'scalar',
                value: 'test',
            } as any);

            const stats = edgeNode.getCacheStats();
            expect(stats.size).toBe(1);
        });

        it('should evict old entries when cache is full', async () => {
            // Fill cache beyond limit
            for (let i = 0; i < 11000; i++) {
                await edgeNode.cacheState('tenant1', 'namespace1', `key${i}`, {
                    type: 'scalar',
                    value: `value${i}`,
                } as any);
            }

            const stats = edgeNode.getCacheStats();
            expect(stats.size).toBeLessThanOrEqual(10000);
        });
    });

    describe('handleRequest', () => {
        it('should handle GET request', async () => {
            // Cache first
            await edgeNode.cacheState('tenant1', 'namespace1', 'key1', {
                type: 'scalar',
                value: 'cached',
            } as any);

            const response = await edgeNode.handleRequest({
                method: 'GET',
                path: '/api/state',
                tenantId: 'tenant1',
                namespace: 'namespace1',
                key: 'key1',
            });

            expect(response.status).toBe(200);
        });
    });
});

describe('EdgeNetwork', () => {
    let regionManager: RegionManager;
    let edgeNetwork: EdgeNetwork;

    beforeEach(async () => {
        regionManager = new RegionManager();
        await regionManager.createRegion({
            name: 'US East',
            code: 'us-east-1',
            endpoint: 'https://us-east-1.kairon.io',
        });

        edgeNetwork = new EdgeNetwork(regionManager, {
            regions: ['us-east-1'],
        });
    });

    describe('deployEdgeNode', () => {
        it('should deploy edge node', async () => {
            const node = await edgeNetwork.deployEdgeNode('us-east-1', {
                nodeId: 'edge1',
                apiUrl: 'https://us-east-1.kairon.io',
            });

            expect(node).toBeDefined();
        });
    });

    describe('getNetworkStats', () => {
        it('should return network statistics', async () => {
            await edgeNetwork.deployEdgeNode('us-east-1', {
                nodeId: 'edge1',
                apiUrl: 'https://us-east-1.kairon.io',
            });

            const stats = edgeNetwork.getNetworkStats();
            expect(stats.totalNodes).toBe(1);
            expect(stats.nodesByRegion['us-east-1']).toBe(1);
        });
    });
});





















