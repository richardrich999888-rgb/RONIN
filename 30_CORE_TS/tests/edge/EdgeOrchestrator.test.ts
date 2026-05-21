/**
 * KAIRON - EdgeOrchestrator Tests
 * Comprehensive tests for edge computing orchestration
 */

import { EdgeOrchestrator, EdgeNodeCapabilities, EdgeWorkload } from '../../../core/src/edge/EdgeOrchestrator';
import { FailoverManager } from '../../../core/src/resilience/Failover';

describe('EdgeOrchestrator', () => {
    let orchestrator: EdgeOrchestrator;
    let failover: FailoverManager;

    beforeEach(() => {
        failover = new FailoverManager({});
        orchestrator = new EdgeOrchestrator(failover);
    });

    describe('registerNode', () => {
        it('should register edge node with capabilities', async () => {
            const node: EdgeNodeCapabilities = {
                nodeId: 'edge-1',
                computePower: 50,
                memoryGB: 16,
                storageGB: 256,
                hasGPU: true,
                gpuModel: 'NVIDIA Jetson',
                networkBandwidth: 1000,
                latencyToCloud: 50,
                location: { lat: 37.7749, lon: -122.4194, region: 'us-west' }
            };

            await orchestrator.registerNode(node);
            const stats = orchestrator.getStats();

            expect(stats.totalNodes).toBe(1);
            expect(stats.nodesByRegion['us-west']).toBe(1);
        });

        it('should register multiple nodes', async () => {
            await orchestrator.registerNode({
                nodeId: 'edge-1',
                computePower: 50,
                memoryGB: 16,
                storageGB: 256,
                hasGPU: true,
                networkBandwidth: 1000,
                latencyToCloud: 50,
                location: { lat: 37.7749, lon: -122.4194, region: 'us-west' }
            });

            await orchestrator.registerNode({
                nodeId: 'edge-2',
                computePower: 100,
                memoryGB: 32,
                storageGB: 512,
                hasGPU: true,
                networkBandwidth: 2000,
                latencyToCloud: 30,
                location: { lat: 51.5074, lon: -0.1278, region: 'eu-west' }
            });

            const stats = orchestrator.getStats();
            expect(stats.totalNodes).toBe(2);
        });
    });

    describe('scheduleWorkload', () => {
        beforeEach(async () => {
            await orchestrator.registerNode({
                nodeId: 'fast-node',
                computePower: 100,
                memoryGB: 32,
                storageGB: 512,
                hasGPU: true,
                networkBandwidth: 2000,
                latencyToCloud: 20,
                location: { lat: 37.7749, lon: -122.4194, region: 'us-west' }
            });

            await orchestrator.registerNode({
                nodeId: 'slow-node',
                computePower: 25,
                memoryGB: 8,
                storageGB: 128,
                hasGPU: false,
                networkBandwidth: 500,
                latencyToCloud: 100,
                location: { lat: 35.6762, lon: 139.6503, region: 'asia-northeast' }
            });
        });

        it('should schedule workload to suitable node', async () => {
            const workload: EdgeWorkload = {
                id: 'workload-1',
                type: 'inference',
                requirements: {
                    minComputePower: 50,
                    minMemory: 16,
                    minStorage: 100,
                    requiresGPU: true,
                    maxLatency: 50
                },
                priority: 80
            };

            const assignedNode = await orchestrator.scheduleWorkload(workload);
            expect(assignedNode).toBe('fast-node');
        });

        it('should throw if no suitable node available', async () => {
            const workload: EdgeWorkload = {
                id: 'workload-2',
                type: 'training',
                requirements: {
                    minComputePower: 500, // Very high requirement
                    minMemory: 128,
                    minStorage: 1000,
                    requiresGPU: true,
                    maxLatency: 10
                },
                priority: 100
            };

            await expect(orchestrator.scheduleWorkload(workload)).rejects.toThrow('No suitable edge nodes');
        });

        it('should respect GPU requirement', async () => {
            const workload: EdgeWorkload = {
                id: 'workload-3',
                type: 'inference',
                requirements: {
                    minComputePower: 10,
                    minMemory: 4,
                    minStorage: 50,
                    requiresGPU: true,
                    maxLatency: 200
                },
                priority: 50
            };

            const assignedNode = await orchestrator.scheduleWorkload(workload);
            expect(assignedNode).toBe('fast-node'); // Only fast-node has GPU
        });
    });

    describe('getNearestNode', () => {
        beforeEach(async () => {
            await orchestrator.registerNode({
                nodeId: 'sf-node',
                computePower: 50,
                memoryGB: 16,
                storageGB: 256,
                hasGPU: false,
                networkBandwidth: 1000,
                latencyToCloud: 50,
                location: { lat: 37.7749, lon: -122.4194, region: 'us-west' }
            });

            await orchestrator.registerNode({
                nodeId: 'london-node',
                computePower: 50,
                memoryGB: 16,
                storageGB: 256,
                hasGPU: false,
                networkBandwidth: 1000,
                latencyToCloud: 50,
                location: { lat: 51.5074, lon: -0.1278, region: 'eu-west' }
            });
        });

        it('should find nearest node by location', async () => {
            // Location near San Francisco
            const nearest = await orchestrator.getNearestNode(37.5, -122.0);
            expect(nearest?.nodeId).toBe('sf-node');
        });

        it('should find nearest for European location', async () => {
            // Location near London
            const nearest = await orchestrator.getNearestNode(51.0, -0.5);
            expect(nearest?.nodeId).toBe('london-node');
        });

        it('should return null if no nodes registered', async () => {
            const emptyOrchestrator = new EdgeOrchestrator(failover);
            const nearest = await emptyOrchestrator.getNearestNode(0, 0);
            expect(nearest).toBeNull();
        });
    });

    describe('rebalance', () => {
        it('should rebalance workloads when better node available', async () => {
            await orchestrator.registerNode({
                nodeId: 'slow-node',
                computePower: 25,
                memoryGB: 8,
                storageGB: 128,
                hasGPU: false,
                networkBandwidth: 500,
                latencyToCloud: 100,
                location: { lat: 0, lon: 0, region: 'default' }
            });

            // Schedule to slow node
            const workload: EdgeWorkload = {
                id: 'workload-1',
                type: 'sync',
                requirements: {
                    minComputePower: 10,
                    minMemory: 4,
                    minStorage: 50,
                    requiresGPU: false,
                    maxLatency: 200
                },
                priority: 50
            };

            await orchestrator.scheduleWorkload(workload);

            // Add better node
            await orchestrator.registerNode({
                nodeId: 'fast-node',
                computePower: 100,
                memoryGB: 32,
                storageGB: 512,
                hasGPU: true,
                networkBandwidth: 2000,
                latencyToCloud: 20,
                location: { lat: 0, lon: 0, region: 'default' }
            });

            const reassignments = await orchestrator.rebalance();
            expect(reassignments.size).toBeGreaterThan(0);
        });
    });

    describe('getStats', () => {
        it('should return accurate statistics', async () => {
            await orchestrator.registerNode({
                nodeId: 'node-1',
                computePower: 50,
                memoryGB: 16,
                storageGB: 256,
                hasGPU: false,
                networkBandwidth: 1000,
                latencyToCloud: 50,
                location: { lat: 0, lon: 0, region: 'us-west' }
            });

            await orchestrator.registerNode({
                nodeId: 'node-2',
                computePower: 50,
                memoryGB: 16,
                storageGB: 256,
                hasGPU: false,
                networkBandwidth: 1000,
                latencyToCloud: 100,
                location: { lat: 0, lon: 0, region: 'us-west' }
            });

            const stats = orchestrator.getStats();

            expect(stats.totalNodes).toBe(2);
            expect(stats.avgLatency).toBe(75); // (50 + 100) / 2
            expect(stats.nodesByRegion['us-west']).toBe(2);
        });
    });
});
