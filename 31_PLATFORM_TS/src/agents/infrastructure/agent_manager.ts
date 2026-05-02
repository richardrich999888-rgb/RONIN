/**
 * KAIRON Platform - AI Agent Infrastructure
 * Agent lifecycle management and coordination
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { KaironPlatform } from '../../service/platform';
import { AgentState, AgentConfig, AgentCapability } from '../types';
import { AgentRoom } from './agent_room';
import { AgentCoordinator } from './agent_coordinator';
import { LLMAdapter } from '../llm/llm_adapter';

export interface AgentManagerConfig {
    platform: KaironPlatform;
    maxAgentsPerRoom?: number;
    agentTimeout?: number;
    enableCoordination?: boolean;
}

export class AgentManager {
    private platform: KaironPlatform;
    private agents: Map<string, AgentState> = new Map();
    private rooms: Map<string, AgentRoom> = new Map();
    private coordinator: AgentCoordinator;
    private config: AgentManagerConfig;

    constructor(config: AgentManagerConfig) {
        this.config = config;
        this.platform = config.platform;
        this.coordinator = new AgentCoordinator({
            platform: this.platform,
            enabled: config.enableCoordination !== false,
        });
    }

    /**
     * Register a new agent
     */
    async registerAgent(config: AgentConfig): Promise<AgentState> {
        const agentId = `agent_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
        
        const agent: AgentState = {
            id: agentId,
            name: config.name,
            roomId: config.roomId || 'default',
            capabilities: config.capabilities || [],
            status: 'active',
            createdAt: Date.now(),
            lastActivity: Date.now(),
            metadata: config.metadata || {},
        };

        this.agents.set(agentId, agent);

        // Get or create room
        const room = this.getOrCreateRoom(agent.roomId);
        await room.addAgent(agentId);

        // Register with coordinator
        await this.coordinator.registerAgent(agentId, agent);

        return agent;
    }

    /**
     * Get agent state
     */
    getAgent(agentId: string): AgentState | null {
        return this.agents.get(agentId) || null;
    }

    /**
     * Update agent activity
     */
    updateActivity(agentId: string): void {
        const agent = this.agents.get(agentId);
        if (agent) {
            agent.lastActivity = Date.now();
        }
    }

    /**
     * Get or create agent room
     */
    getOrCreateRoom(roomId: string): AgentRoom {
        if (!this.rooms.has(roomId)) {
            this.rooms.set(roomId, new AgentRoom({
                id: roomId,
                platform: this.platform,
                maxAgents: this.config.maxAgentsPerRoom || 100,
            }));
        }
        return this.rooms.get(roomId)!;
    }

    /**
     * Get agents in a room
     */
    getRoomAgents(roomId: string): AgentState[] {
        const room = this.rooms.get(roomId);
        if (!room) return [];
        
        return Array.from(this.agents.values())
            .filter(agent => agent.roomId === roomId);
    }

    /**
     * Coordinate agents for a task
     */
    async coordinateAgents(roomId: string, task: string, context?: any): Promise<string[]> {
        return this.coordinator.coordinate(roomId, task, context);
    }

    /**
     * Remove agent
     */
    async removeAgent(agentId: string): Promise<void> {
        const agent = this.agents.get(agentId);
        if (agent) {
            const room = this.rooms.get(agent.roomId);
            if (room) {
                await room.removeAgent(agentId);
            }
            await this.coordinator.unregisterAgent(agentId);
            this.agents.delete(agentId);
        }
    }

    /**
     * List all agents
     */
    listAgents(): AgentState[] {
        return Array.from(this.agents.values());
    }

    /**
     * Cleanup inactive agents
     */
    cleanupInactiveAgents(timeout: number = 3600000): void {
        const now = Date.now();
        const inactive: string[] = [];

        for (const [agentId, agent] of this.agents.entries()) {
            if (now - agent.lastActivity > timeout) {
                inactive.push(agentId);
            }
        }

        for (const agentId of inactive) {
            this.removeAgent(agentId);
        }
    }
}




















