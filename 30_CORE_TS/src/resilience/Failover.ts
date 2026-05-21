/**
 * KAIRON - Advanced Failover and Disaster Recovery
 * High availability, automatic failover, and disaster recovery
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CircuitBreaker, CircuitBreakerManager } from '../security/CircuitBreaker';

export interface FailoverConfig {
    enableAutoFailover: boolean;
    healthCheckInterval: number; // milliseconds
    failoverTimeout: number; // milliseconds
    maxRetries: number;
    retryBackoff: 'exponential' | 'linear' | 'fixed';
    enableReplication: boolean;
    replicationFactor: number;
    enableBackup: boolean;
    backupInterval: number; // milliseconds
}

export interface NodeHealth {
    nodeId: string;
    status: 'healthy' | 'degraded' | 'unhealthy' | 'down';
    lastHealthCheck: number;
    responseTime: number;
    errorRate: number;
    uptime: number;
}

export interface Replica {
    nodeId: string;
    priority: number;
    health: NodeHealth;
    lastSync: number;
}

export class FailoverManager {
    private config: Required<FailoverConfig>;
    private circuitBreakers: CircuitBreakerManager;
    private primaryNode: string = '';
    private replicas: Map<string, Replica> = new Map();
    private healthChecks: Map<string, NodeHealth> = new Map();
    private healthCheckInterval: NodeJS.Timeout | null = null;
    private backups: Map<string, any> = new Map();

    constructor(config: Partial<FailoverConfig>) {
        this.config = {
            enableAutoFailover: config.enableAutoFailover !== false,
            healthCheckInterval: config.healthCheckInterval || 5000, // 5 seconds
            failoverTimeout: config.failoverTimeout || 30000, // 30 seconds
            maxRetries: config.maxRetries || 3,
            retryBackoff: config.retryBackoff || 'exponential',
            enableReplication: config.enableReplication !== false,
            replicationFactor: config.replicationFactor || 3,
            enableBackup: config.enableBackup !== false,
            backupInterval: config.backupInterval || 3600000, // 1 hour
            ...config
        };
        this.circuitBreakers = new CircuitBreakerManager();
    }

    /**
     * Initialize failover system
     */
    async initialize(primaryNode: string, replicaNodes: string[]): Promise<void> {
        this.primaryNode = primaryNode;
        
        // Initialize replicas
        for (let i = 0; i < replicaNodes.length; i++) {
            this.replicas.set(replicaNodes[i], {
                nodeId: replicaNodes[i],
                priority: i + 1,
                health: {
                    nodeId: replicaNodes[i],
                    status: 'healthy',
                    lastHealthCheck: Date.now(),
                    responseTime: 0,
                    errorRate: 0,
                    uptime: 0
                },
                lastSync: Date.now()
            });
        }

        // Start health checks
        if (this.config.enableAutoFailover) {
            this.startHealthChecks();
        }

        // Start backups
        if (this.config.enableBackup) {
            this.startBackups();
        }
    }

    /**
     * Execute operation with automatic failover
     */
    async executeWithFailover<T>(
        operation: (nodeId: string) => Promise<T>
    ): Promise<T> {
        const nodes = this.getNodePriorityList();
        let lastError: Error | null = null;

        for (const nodeId of nodes) {
            const breaker = this.circuitBreakers.getBreaker(nodeId);
            
            try {
                return await breaker.execute(() => operation(nodeId));
            } catch (error) {
                lastError = error as Error;
                this.recordFailure(nodeId);
                
                // Try next node
                continue;
            }
        }

        throw new FailoverError('All nodes failed', lastError ?? undefined);
    }

    /**
     * Get current primary node
     */
    getPrimaryNode(): string {
        // Check if primary is healthy
        const health = this.healthChecks.get(this.primaryNode);
        if (health && health.status === 'healthy') {
            return this.primaryNode;
        }

        // Find healthy replica
        const healthyReplica = this.findHealthyReplica();
        if (healthyReplica) {
            return healthyReplica.nodeId;
        }

        return this.primaryNode; // Fallback to primary even if unhealthy
    }

    /**
     * Perform failover to replica
     */
    async performFailover(): Promise<string> {
        const healthyReplica = this.findHealthyReplica();
        if (!healthyReplica) {
            throw new FailoverError('No healthy replicas available');
        }

        // Promote replica to primary
        const oldPrimary = this.primaryNode;
        this.primaryNode = healthyReplica.nodeId;

        // Update replica priority
        healthyReplica.priority = 0;

        return this.primaryNode;
    }

    /**
     * Start health checks
     */
    private startHealthChecks(): void {
        this.healthCheckInterval = setInterval(() => {
            this.checkAllNodes();
        }, this.config.healthCheckInterval);
    }

    /**
     * Check health of all nodes
     */
    private async checkAllNodes(): Promise<void> {
        // Check primary
        await this.checkNodeHealth(this.primaryNode);

        // Check replicas
        for (const replica of this.replicas.values()) {
            await this.checkNodeHealth(replica.nodeId);
        }

        // Perform failover if needed
        if (this.config.enableAutoFailover) {
            const primaryHealth = this.healthChecks.get(this.primaryNode);
            if (primaryHealth && primaryHealth.status !== 'healthy') {
                await this.performFailover();
            }
        }
    }

    /**
     * Check health of a node
     */
    private async checkNodeHealth(nodeId: string): Promise<void> {
        const startTime = Date.now();
        
        try {
            // Perform health check (would be actual health check in production)
            const responseTime = Date.now() - startTime;
            
            const health: NodeHealth = {
                nodeId,
                status: responseTime < 100 ? 'healthy' : 
                       responseTime < 500 ? 'degraded' : 'unhealthy',
                lastHealthCheck: Date.now(),
                responseTime,
                errorRate: 0, // Would track actual error rate
                uptime: Date.now() // Would track actual uptime
            };

            this.healthChecks.set(nodeId, health);

            // Update replica health
            const replica = this.replicas.get(nodeId);
            if (replica) {
                replica.health = health;
            }
        } catch (error) {
            const health: NodeHealth = {
                nodeId,
                status: 'down',
                lastHealthCheck: Date.now(),
                responseTime: Date.now() - startTime,
                errorRate: 1,
                uptime: 0
            };

            this.healthChecks.set(nodeId, health);
        }
    }

    /**
     * Find healthy replica
     */
    private findHealthyReplica(): Replica | null {
        const replicas = Array.from(this.replicas.values())
            .filter(r => r.health.status === 'healthy')
            .sort((a, b) => a.priority - b.priority);

        return replicas.length > 0 ? replicas[0] : null;
    }

    /**
     * Get node priority list (primary first, then replicas by priority)
     */
    private getNodePriorityList(): string[] {
        const nodes: string[] = [this.primaryNode];
        
        const replicas = Array.from(this.replicas.values())
            .sort((a, b) => a.priority - b.priority)
            .map(r => r.nodeId);

        nodes.push(...replicas);
        return nodes;
    }

    /**
     * Record failure for a node
     */
    private recordFailure(nodeId: string): void {
        const health = this.healthChecks.get(nodeId);
        if (health) {
            health.errorRate = Math.min(1, health.errorRate + 0.1);
            if (health.errorRate > 0.5) {
                health.status = 'unhealthy';
            }
        }
    }

    /**
     * Start backup process
     */
    private startBackups(): void {
        setInterval(() => {
            this.createBackup();
        }, this.config.backupInterval);
    }

    /**
     * Create backup
     */
    private async createBackup(): Promise<void> {
        const backupId = `backup_${Date.now()}`;
        // Would create actual backup in production
        this.backups.set(backupId, {
            timestamp: Date.now(),
            nodeId: this.primaryNode
        });
    }

    /**
     * Restore from backup
     */
    async restoreFromBackup(backupId: string): Promise<void> {
        const backup = this.backups.get(backupId);
        if (!backup) {
            throw new Error(`Backup not found: ${backupId}`);
        }

        // Would restore actual data in production
    }

    /**
     * Get failover statistics
     */
    getStats(): {
        primaryNode: string;
        healthyReplicas: number;
        totalReplicas: number;
        nodeHealth: Record<string, NodeHealth>;
        backups: number;
    } {
        const healthyReplicas = Array.from(this.replicas.values())
            .filter(r => r.health.status === 'healthy').length;

        return {
            primaryNode: this.primaryNode,
            healthyReplicas,
            totalReplicas: this.replicas.size,
            nodeHealth: Object.fromEntries(this.healthChecks),
            backups: this.backups.size
        };
    }

    /**
     * Destroy failover manager
     */
    destroy(): void {
        if (this.healthCheckInterval) {
            clearInterval(this.healthCheckInterval);
            this.healthCheckInterval = null;
        }
    }
}

export class FailoverError extends Error {
    public readonly originalError?: Error;

    constructor(message: string, originalError?: Error) {
        super(message);
        this.name = 'FailoverError';
        this.originalError = originalError;
    }
}




















