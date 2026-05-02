/**
 * KAIRON Platform - AI Agent Types
 * Type definitions for AI agent infrastructure
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface AgentState {
    id: string;
    name: string;
    roomId: string;
    capabilities: AgentCapability[];
    status: 'active' | 'inactive' | 'error';
    createdAt: number;
    lastActivity: number;
    metadata: Record<string, any>;
}

export interface AgentConfig {
    name: string;
    roomId?: string;
    capabilities?: AgentCapability[];
    metadata?: Record<string, any>;
}

export type AgentCapability =
    | 'research'
    | 'analysis'
    | 'writing'
    | 'coding'
    | 'reasoning'
    | 'planning'
    | 'execution'
    | 'review';

export interface LLMRequest {
    messages?: Array<{ role: string; content: string }>;
    prompt?: string;
    model?: string;
    maxTokens?: number;
    temperature?: number;
    options?: Record<string, any>;
}

export interface LLMResponse {
    content: string;
    usage?: {
        promptTokens: number;
        completionTokens: number;
        totalTokens: number;
    };
    model: string;
    finishReason: string;
}

export interface LLMConfig {
    provider: 'openai' | 'anthropic' | 'google' | 'custom';
    apiKey: string;
    baseURL?: string;
    model?: string;
    maxTokens?: number;
}




















