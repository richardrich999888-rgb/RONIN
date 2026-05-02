/**
 * KAIRON Platform - Agent Room
 * Shared state room for multiple agents
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { KaironPlatform } from '../../service/platform';
import { State } from '../../types';

export interface AgentRoomConfig {
    id: string;
    platform: KaironPlatform;
    maxAgents?: number;
    namespace?: string;
}

export class AgentRoom {
    private id: string;
    private platform: KaironPlatform;
    private namespace: string;
    private agentIds: Set<string> = new Set();
    private maxAgents: number;
    private tenantId: string = 'default';

    constructor(config: AgentRoomConfig) {
        this.id = config.id;
        this.platform = config.platform;
        this.namespace = config.namespace || `agent_room_${config.id}`;
        this.maxAgents = config.maxAgents || 100;
    }

    /**
     * Add agent to room
     */
    async addAgent(agentId: string): Promise<void> {
        if (this.agentIds.size >= this.maxAgents) {
            throw new Error(`Room ${this.id} is full (max ${this.maxAgents} agents)`);
        }

        this.agentIds.add(agentId);

        // Initialize agent state in shared state
        await this.setAgentState(agentId, {
            joinedAt: Date.now(),
            status: 'active',
        });
    }

    /**
     * Remove agent from room
     */
    async removeAgent(agentId: string): Promise<void> {
        this.agentIds.delete(agentId);
        await this.deleteAgentState(agentId);
    }

    /**
     * Get shared state for room
     */
    async getState(): Promise<State> {
        const tenantManager = this.platform.getTenantManager();
        const nodeId = `room_${this.id}`;
        const store = tenantManager.getStateStore(this.tenantId, this.namespace, nodeId);
        return store.getState();
    }

    /**
     * Set value in shared state
     */
    async set(key: string, value: any): Promise<void> {
        const tenantManager = this.platform.getTenantManager();
        const nodeId = `room_${this.id}`;
        const { HLC } = await import('@kairon/core');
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

        await this.platform.sync(this.tenantId, this.namespace, [operation]);
    }

    /**
     * Get value from shared state
     */
    async get(key: string): Promise<any> {
        const state = await this.getState();
        return state[key];
    }

    /**
     * Set agent-specific state
     */
    private async setAgentState(agentId: string, state: any): Promise<void> {
        await this.set(`agents.${agentId}`, state);
    }

    /**
     * Delete agent-specific state
     */
    private async deleteAgentState(agentId: string): Promise<void> {
        const tenantManager = this.platform.getTenantManager();
        const nodeId = `room_${this.id}`;
        const { HLC } = await import('@kairon/core');
        const clock = new HLC(nodeId);
        
        const operation = {
            id: `op_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            type: 'delete' as const,
            key: `agents.${agentId}`,
            payload: null,
            clock: clock.now(),
            identity: nodeId,
            deps: [],
        };

        await this.platform.sync(this.tenantId, this.namespace, [operation]);
    }

    /**
     * Get all agents in room
     */
    getAgents(): string[] {
        return Array.from(this.agentIds);
    }

    /**
     * Get room ID
     */
    getId(): string {
        return this.id;
    }

    /**
     * Get namespace
     */
    getNamespace(): string {
        return this.namespace;
    }
}

