/**
 * KAIRON Platform - Agent Management Routes
 * REST API endpoints for AI agent operations
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { APIRequest, APIResponse } from '../../../types';
import { KaironPlatform } from '../../../service/platform';
import { AgentManager } from '../../../agents/infrastructure/agent_manager';
import { AgentConfig } from '../../../agents/types';

export function createAgentRoutes(platform: KaironPlatform) {
    const agentManager = new AgentManager({
        platform,
        enableCoordination: true,
    });

    return {
        /**
         * POST /api/agents - Register agent
         */
        async registerAgent(req: APIRequest): Promise<APIResponse> {
            try {
                const config = req.body as AgentConfig;
                
                if (!config.name || typeof config.name !== 'string') {
                    return {
                        status: 400,
                        body: { error: 'Invalid agent name', code: 'INVALID_NAME' },
                    };
                }

                const agent = await agentManager.registerAgent(config);
                
                return {
                    status: 201,
                    body: agent,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to register agent', code: 'REGISTER_AGENT_ERROR' },
                };
            }
        },

        /**
         * GET /api/agents/:id - Get agent
         */
        async getAgent(req: APIRequest): Promise<APIResponse> {
            try {
                const agentId = req.query?.id || req.path.split('/').pop() || '';
                const agent = agentManager.getAgent(agentId);

                if (!agent) {
                    return {
                        status: 404,
                        body: { error: 'Agent not found', code: 'AGENT_NOT_FOUND' },
                    };
                }

                return {
                    status: 200,
                    body: agent,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get agent', code: 'GET_AGENT_ERROR' },
                };
            }
        },

        /**
         * GET /api/agents - List agents
         */
        async listAgents(req: APIRequest): Promise<APIResponse> {
            try {
                const roomId = req.query?.roomId as string;
                const agents = roomId 
                    ? agentManager.getRoomAgents(roomId)
                    : agentManager.listAgents();
                
                return {
                    status: 200,
                    body: { agents, count: agents.length },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to list agents', code: 'LIST_AGENTS_ERROR' },
                };
            }
        },

        /**
         * DELETE /api/agents/:id - Remove agent
         */
        async removeAgent(req: APIRequest): Promise<APIResponse> {
            try {
                const agentId = req.query?.id || req.path.split('/').pop() || '';
                await agentManager.removeAgent(agentId);

                return {
                    status: 200,
                    body: { message: 'Agent removed', id: agentId },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to remove agent', code: 'REMOVE_AGENT_ERROR' },
                };
            }
        },

        /**
         * POST /api/agents/coordinate - Coordinate agents
         */
        async coordinateAgents(req: APIRequest): Promise<APIResponse> {
            try {
                const { roomId, task, context } = req.body as {
                    roomId: string;
                    task: string;
                    context?: any;
                };

                if (!roomId || !task) {
                    return {
                        status: 400,
                        body: { error: 'Missing roomId or task', code: 'INVALID_REQUEST' },
                    };
                }

                const agents = await agentManager.coordinateAgents(roomId, task, context);

                return {
                    status: 200,
                    body: { agents, count: agents.length },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to coordinate agents', code: 'COORDINATE_ERROR' },
                };
            }
        },
    };
}




















