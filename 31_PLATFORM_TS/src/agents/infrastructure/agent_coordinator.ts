/**
 * KAIRON Platform - Agent Coordinator
 * Coordinates multiple agents for collaborative tasks
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { KaironPlatform } from '../../service/platform';
import { AgentState } from '../types';

export interface CoordinatorConfig {
    platform: KaironPlatform;
    enabled?: boolean;
}

export class AgentCoordinator {
    private platform: KaironPlatform;
    private enabled: boolean;
    private agentCapabilities: Map<string, Set<string>> = new Map();

    constructor(config: CoordinatorConfig) {
        this.platform = config.platform;
        this.enabled = config.enabled !== false;
    }

    /**
     * Register agent with coordinator
     */
    async registerAgent(agentId: string, agent: AgentState): Promise<void> {
        if (!this.enabled) return;

        const capabilities = new Set(agent.capabilities);
        this.agentCapabilities.set(agentId, capabilities);

        // Announce agent to room
        const room = await this.getRoom(agent.roomId);
        await room.set(`coordination.agents.${agentId}`, {
            capabilities: Array.from(capabilities),
            registeredAt: Date.now(),
        });
    }

    /**
     * Unregister agent
     */
    async unregisterAgent(agentId: string): Promise<void> {
        if (!this.enabled) return;

        this.agentCapabilities.delete(agentId);
    }

    /**
     * Coordinate agents for a task
     */
    async coordinate(roomId: string, task: string, context?: any): Promise<string[]> {
        if (!this.enabled) return [];

        const room = await this.getRoom(roomId);
        const state = await room.getState();
        const agents = Object.keys(state.coordination?.agents || {});

        // Simple coordination: return all agents in room
        // In production, this would use task analysis to select best agents
        return agents;
    }

    /**
     * Find agents with capability
     */
    findAgentsWithCapability(roomId: string, capability: string): string[] {
        const agents: string[] = [];

        for (const [agentId, capabilities] of this.agentCapabilities.entries()) {
            if (capabilities.has(capability)) {
                agents.push(agentId);
            }
        }

        return agents;
    }

    /**
     * Get room (helper)
     */
    private async getRoom(roomId: string): Promise<any> {
        // This would get the room from AgentManager
        // Simplified for now
        const { HLC } = await import('@kairon/core');
        
        return {
            set: async (key: string, value: any) => {
                const tenantManager = this.platform.getTenantManager();
                const namespace = `agent_room_${roomId}`;
                const nodeId = `coordinator_${Date.now()}`;
                const clock = new HLC(nodeId);
                
                const operation = {
                    id: `op_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
                    type: 'set' as const,
                    key,
                    payload: value,
                    clock: clock.now(),
                    identity: nodeId,
                    deps: [],
                };

                await this.platform.sync('default', namespace, [operation]);
            },
        };
    }
}

