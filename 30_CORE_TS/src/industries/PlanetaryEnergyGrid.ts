/**
 * KAIRON - Planetary Energy Grid Orchestrator
 * Causal balancing for global energy swarms and microgrids
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value, HLC } from '../types';

export interface EnergyNode {
    nodeId: string;
    type: 'GENERATOR' | 'STORAGE' | 'CONSUMER';
    capacity: number; // Watts
    currentLoad: number; // Watts
    priority: number; // 0-10
}

export interface GridPulse {
    timestamp: number;
    totalGeneration: number;
    totalDemand: number;
    imbalance: number;
    actions: string[]; // e.g., "DISCHARGE_STORAGE_A", "SHED_LOAD_B"
}

/**
 * PlanetaryEnergyGridOrchestrator
 * Autonomous nervous system for planetary power.
 * Ensures that energy distribution follows causal rules: 
 * Supply must meet Demand in real-time, or storage must buffer the delta.
 */
export class PlanetaryEnergyGridOrchestrator {
    private nodes: Map<string, EnergyNode> = new Map();
    private history: GridPulse[] = [];

    /**
     * Register an energy node (Microgrid, Solar Farm, Data Center)
     */
    registerNode(node: EnergyNode): void {
        this.nodes.set(node.nodeId, node);
        console.log(`[ENERGY] Node ${node.nodeId} (${node.type}) integrated into planetary mesh.`);
    }

    /**
     * Perform a causal balancing pulse. 
     * This ensures that the grid remains stable even under extreme volatility.
     */
    async balance(): Promise<GridPulse> {
        let totalGen = 0;
        let totalDemand = 0;
        const storageNodes: EnergyNode[] = [];
        const shedableNodes: EnergyNode[] = [];

        for (const node of this.nodes.values()) {
            if (node.type === 'GENERATOR') totalGen += node.currentLoad;
            else if (node.type === 'CONSUMER') totalDemand += node.currentLoad;
            else if (node.type === 'STORAGE') storageNodes.push(node);

            if (node.priority < 3) shedableNodes.push(node);
        }

        const imbalance = totalGen - totalDemand;
        const actions: string[] = [];

        if (imbalance < 0) {
            // Deficit: Discharge storage or shed low-priority load
            let deficit = Math.abs(imbalance);
            for (const store of storageNodes) {
                if (deficit <= 0) break;
                const release = Math.min(store.capacity, deficit);
                actions.push(`DISCHARGE_${store.nodeId}_${release}W`);
                deficit -= release;
            }
            if (deficit > 0) {
                for (const node of shedableNodes) {
                    if (deficit <= 0) break;
                    actions.push(`SHED_LOAD_${node.nodeId}`);
                    deficit -= node.currentLoad;
                }
            }
        } else if (imbalance > 0) {
            // Surplus: Charge storage
            let surplus = imbalance;
            for (const store of storageNodes) {
                if (surplus <= 0) break;
                const charge = Math.min(store.capacity - store.currentLoad, surplus);
                actions.push(`CHARGE_${store.nodeId}_${charge}W`);
                surplus -= charge;
            }
        }

        const pulse: GridPulse = {
            timestamp: Date.now(),
            totalGeneration: totalGen,
            totalDemand,
            imbalance,
            actions
        };

        this.history.push(pulse);
        if (actions.length > 0) {
            console.log(`[ENERGY] Grid Imbalance: ${imbalance}W. Actions: ${actions.join(', ')}`);
        }

        return pulse;
    }

    getGridStability(): number {
        if (this.history.length === 0) return 100;
        const avgImbalance = this.history.reduce((a, b) => a + Math.abs(b.imbalance), 0) / this.history.size;
        return Math.max(0, 100 - (avgImbalance / 1000000)); // Normalized stability
    }
}
