/**
 * KAIRON - Edge Computing Orchestration
 * Intelligent edge node management for distributed AI workloads
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * PATENT PENDING - Edge orchestration for CRDT databases
 */

import { State } from '../types';
import { FailoverManager } from '../resilience/Failover';

export interface EdgeNodeCapabilities {
    nodeId: string;
    computePower: number; // TFLOPS
    memoryGB: number;
    storageGB: number;
    hasGPU: boolean;
    gpuModel?: string;
    networkBandwidth: number; // Mbps
    latencyToCloud: number; // ms
    batteryLevel?: number; // 0-100 for mobile devices
    location: {
        lat: number;
        lon: number;
        region: string;
    };
}

export interface WorkloadRequirements {
    minComputePower: number;
    minMemory: number;
    minStorage: number;
    requiresGPU: boolean;
    maxLatency: number;
    preferredRegion?: string;
}

export interface EdgeWorkload {
    id: string;
    type: 'inference' | 'training' | 'sync' | 'query' | 'analytics';
    requirements: WorkloadRequirements;
    priority: number; // 0-100
    assignedNode?: string;
}

export enum OrchestrationStrategy {
    LATENCY_OPTIMIZED = 'latency_optimized',
    COST_OPTIMIZED = 'cost_optimized',
    POWER_OPTIMIZED = 'power_optimized',
    HYBRID = 'hybrid'
}

/**
 * Edge computing orchestration for distributed KAIRON deployments
 * Intelligently places workloads on edge nodes
 */
export class EdgeOrchestrator {
    private nodes: Map<string, EdgeNodeCapabilities> = new Map();
    private workloads: Map<string, EdgeWorkload> = new Map();
    private failoverManager: FailoverManager;
    private strategy: OrchestrationStrategy = OrchestrationStrategy.HYBRID;

    constructor(failoverManager: FailoverManager) {
        this.failoverManager = failoverManager;
    }

    /**
     * Set orchestration strategy
     */
    setStrategy(strategy: OrchestrationStrategy): void {
        this.strategy = strategy;
    }

    /**
     * Register edge node
     */
    async registerNode(capabilities: EdgeNodeCapabilities): Promise<void> {
        this.nodes.set(capabilities.nodeId, capabilities);
        console.log(`Registered edge node: ${capabilities.nodeId} in ${capabilities.location.region}`);
    }

    /**
     * Schedule workload on optimal edge node
     */
    async scheduleWorkload(workload: EdgeWorkload): Promise<string> {
        const candidateNodes = this.findCandidateNodes(workload.requirements);

        if (candidateNodes.length === 0) {
            throw new Error('No suitable edge nodes available');
        }

        // Select best node based on strategy
        const selectedNode = this.selectOptimalNode(candidateNodes, workload, this.strategy);

        workload.assignedNode = selectedNode.nodeId;
        this.workloads.set(workload.id, workload);

        return selectedNode.nodeId;
    }

    /**
     * Find nodes that meet workload requirements
     */
    private findCandidateNodes(requirements: WorkloadRequirements): EdgeNodeCapabilities[] {
        const candidates: EdgeNodeCapabilities[] = [];

        for (const node of this.nodes.values()) {
            if (
                node.computePower >= requirements.minComputePower &&
                node.memoryGB >= requirements.minMemory &&
                node.storageGB >= requirements.minStorage &&
                (requirements.requiresGPU ? node.hasGPU : true) &&
                node.latencyToCloud <= requirements.maxLatency &&
                (!requirements.preferredRegion || node.location.region === requirements.preferredRegion)
            ) {
                candidates.push(node);
            }
        }

        return candidates;
    }

    /**
     * Select optimal node based on strategy
     */
    private selectOptimalNode(
        candidates: EdgeNodeCapabilities[],
        workload: EdgeWorkload,
        strategy: OrchestrationStrategy
    ): EdgeNodeCapabilities {
        switch (strategy) {
            case OrchestrationStrategy.LATENCY_OPTIMIZED:
                return candidates.reduce((best, node) =>
                    node.latencyToCloud < best.latencyToCloud ? node : best
                );

            case OrchestrationStrategy.COST_OPTIMIZED:
                // Prefer nodes with lower power consumption
                return candidates.reduce((best, node) => {
                    const bestScore = best.computePower / (best.batteryLevel || 100);
                    const nodeScore = node.computePower / (node.batteryLevel || 100);
                    return nodeScore < bestScore ? node : best;
                });

            case OrchestrationStrategy.POWER_OPTIMIZED:
                return candidates.reduce((best, node) =>
                    (node.batteryLevel || 100) > (best.batteryLevel || 100) ? node : best
                );

            case OrchestrationStrategy.HYBRID:
            default:
                // Composite score: latency, compute, battery
                return candidates.reduce((best, node) => {
                    const bestScore = this.calculateHybridScore(best, workload);
                    const nodeScore = this.calculateHybridScore(node, workload);
                    return nodeScore > bestScore ? node : best;
                });
        }
    }

    /**
     * Calculate hybrid score for node selection
     */
    private calculateHybridScore(node: EdgeNodeCapabilities, workload: EdgeWorkload): number {
        const latencyScore = 100 - (node.latencyToCloud / 10); // Lower latency = higher score
        const computeScore = (node.computePower / 100) * 100; // Normalize to 0-100
        const batteryScore = node.batteryLevel || 100;
        const gpuScore = (workload.requirements.requiresGPU && node.hasGPU) ? 20 : 0;

        // Weighted composite
        return (
            latencyScore * 0.3 +
            computeScore * 0.3 +
            batteryScore * 0.2 +
            gpuScore * 0.2
        );
    }

    /**
     * Rebalance workloads across edge nodes
     */
    async rebalance(): Promise<Map<string, string>> {
        const reassignments = new Map<string, string>();

        for (const workload of this.workloads.values()) {
            const currentNode = this.nodes.get(workload.assignedNode!);
            if (!currentNode) continue;

            // Check if better node available
            const candidates = this.findCandidateNodes(workload.requirements);
            const optimalNode = this.selectOptimalNode(candidates, workload, this.strategy);

            if (optimalNode.nodeId !== currentNode.nodeId) {
                const oldNode = workload.assignedNode!;
                workload.assignedNode = optimalNode.nodeId;
                reassignments.set(workload.id, optimalNode.nodeId);

                console.log(`Rebalanced workload ${workload.id}: ${oldNode} → ${optimalNode.nodeId}`);
            }
        }

        return reassignments;
    }

    /**
     * Get edge node by location (find nearest)
     */
    async getNearestNode(lat: number, lon: number): Promise<EdgeNodeCapabilities | null> {
        let nearest: EdgeNodeCapabilities | null = null;
        let minDistance = Infinity;

        for (const node of this.nodes.values()) {
            const distance = this.calculateDistance(
                lat, lon,
                node.location.lat, node.location.lon
            );

            if (distance < minDistance) {
                minDistance = distance;
                nearest = node;
            }
        }

        return nearest;
    }

    /**
     * Calculate geographic distance (Haversine formula)
     */
    private calculateDistance(lat1: number, lon1: number, lat2: number, lon2: number): number {
        const R = 6371; // Earth radius in km
        const dLat = (lat2 - lat1) * Math.PI / 180;
        const dLon = (lon2 - lon1) * Math.PI / 180;

        const a = Math.sin(dLat / 2) * Math.sin(dLat / 2) +
            Math.cos(lat1 * Math.PI / 180) * Math.cos(lat2 * Math.PI / 180) *
            Math.sin(dLon / 2) * Math.sin(dLon / 2);

        const c = 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
        return R * c;
    }

    /**
     * Get orchestration statistics
     */
    getStats(): {
        totalNodes: number;
        activeNodes: number;
        totalWorkloads: number;
        nodesByRegion: Record<string, number>;
        avgLatency: number;
    } {
        const activeNodes = Array.from(this.nodes.values()).filter(n => n.latencyToCloud < 1000).length;
        const nodesByRegion = Array.from(this.nodes.values()).reduce((acc, node) => {
            acc[node.location.region] = (acc[node.location.region] || 0) + 1;
            return acc;
        }, {} as Record<string, number>);

        const avgLatency = Array.from(this.nodes.values())
            .reduce((sum, node) => sum + node.latencyToCloud, 0) / this.nodes.size || 0;

        return {
            totalNodes: this.nodes.size,
            activeNodes,
            totalWorkloads: this.workloads.size,
            nodesByRegion,
            avgLatency
        };
    }
}

export default EdgeOrchestrator;
