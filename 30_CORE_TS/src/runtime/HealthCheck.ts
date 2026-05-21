/**
 * KAIRON - Health Check System
 * Production-ready health monitoring and diagnostics
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from './HardenedKaironNode';

export interface HealthStatus {
    status: 'healthy' | 'degraded' | 'unhealthy';
    timestamp: number;
    version: string;
    checks: HealthCheck[];
    metrics: HealthMetrics;
}

export interface HealthCheck {
    name: string;
    status: 'pass' | 'fail' | 'warn';
    message?: string;
    duration?: number;
}

export interface HealthMetrics {
    operationCount: number;
    operationsPerMinute: number;
    peerCount: number;
    pendingOperations: number;
    memoryUsage?: {
        heapUsed: number;
        heapTotal: number;
        external: number;
    };
    uptime: number;
}

export class HealthChecker {
    private node: HardenedKaironNode;
    private startTime: number;
    private version: string;

    constructor(node: HardenedKaironNode, version: string = '1.0.0') {
        this.node = node;
        this.startTime = Date.now();
        this.version = version;
    }

    /**
     * Perform comprehensive health check
     */
    async checkHealth(): Promise<HealthStatus> {
        const checks: HealthCheck[] = [];
        const startTime = Date.now();

        // Check node availability
        checks.push(await this.checkNodeAvailability());

        // Check resource limits
        checks.push(await this.checkResourceLimits());

        // Check peer connections
        checks.push(await this.checkPeerConnections());

        // Check operation log
        checks.push(await this.checkOperationLog());

        // Check memory usage
        checks.push(await this.checkMemoryUsage());

        // Determine overall status
        const failedChecks = checks.filter(c => c.status === 'fail').length;
        const warnChecks = checks.filter(c => c.status === 'warn').length;

        let status: 'healthy' | 'degraded' | 'unhealthy';
        if (failedChecks > 0) {
            status = 'unhealthy';
        } else if (warnChecks > 0) {
            status = 'degraded';
        } else {
            status = 'healthy';
        }

        // Get metrics
        const stats = this.node.getStats();
        const metrics: HealthMetrics = {
            operationCount: stats.operationCount,
            operationsPerMinute: stats.operationsPerMinute,
            peerCount: stats.peerCount,
            pendingOperations: stats.pendingOperations,
            uptime: Date.now() - this.startTime
        };

        // Add memory metrics if available
        if (typeof process !== 'undefined' && process.memoryUsage) {
            const memUsage = process.memoryUsage();
            metrics.memoryUsage = {
                heapUsed: memUsage.heapUsed,
                heapTotal: memUsage.heapTotal,
                external: memUsage.external
            };
        }

        return {
            status,
            timestamp: Date.now(),
            version: this.version,
            checks,
            metrics
        };
    }

    /**
     * Quick health check (liveness probe)
     */
    async quickCheck(): Promise<boolean> {
        try {
            const check = await this.checkNodeAvailability();
            return check.status === 'pass';
        } catch {
            return false;
        }
    }

    /**
     * Detailed health check (readiness probe)
     */
    async detailedCheck(): Promise<HealthStatus> {
        return this.checkHealth();
    }

    // Private check methods

    private async checkNodeAvailability(): Promise<HealthCheck> {
        const start = Date.now();
        try {
            const nodeId = this.node.getNodeId();
            if (!nodeId) {
                return {
                    name: 'node-availability',
                    status: 'fail',
                    message: 'Node ID not available',
                    duration: Date.now() - start
                };
            }

            return {
                name: 'node-availability',
                status: 'pass',
                message: `Node ${nodeId} is available`,
                duration: Date.now() - start
            };
        } catch (error) {
            return {
                name: 'node-availability',
                status: 'fail',
                message: `Node unavailable: ${error instanceof Error ? error.message : String(error)}`,
                duration: Date.now() - start
            };
        }
    }

    private async checkResourceLimits(): Promise<HealthCheck> {
        const start = Date.now();
        try {
            const stats = this.node.getStats();
            const operationCount = stats.operationCount;

            // Warn if approaching limits (80% threshold)
            if (operationCount > 80000) {
                return {
                    name: 'resource-limits',
                    status: 'warn',
                    message: `High operation count: ${operationCount}`,
                    duration: Date.now() - start
                };
            }

            return {
                name: 'resource-limits',
                status: 'pass',
                message: `Resource usage normal (${operationCount} operations)`,
                duration: Date.now() - start
            };
        } catch (error) {
            return {
                name: 'resource-limits',
                status: 'fail',
                message: `Failed to check resources: ${error instanceof Error ? error.message : String(error)}`,
                duration: Date.now() - start
            };
        }
    }

    private async checkPeerConnections(): Promise<HealthCheck> {
        const start = Date.now();
        try {
            const stats = this.node.getStats();
            const peerCount = stats.peerCount;

            if (peerCount === 0) {
                return {
                    name: 'peer-connections',
                    status: 'warn',
                    message: 'No peer connections',
                    duration: Date.now() - start
                };
            }

            return {
                name: 'peer-connections',
                status: 'pass',
                message: `${peerCount} peer(s) connected`,
                duration: Date.now() - start
            };
        } catch (error) {
            return {
                name: 'peer-connections',
                status: 'fail',
                message: `Failed to check peers: ${error instanceof Error ? error.message : String(error)}`,
                duration: Date.now() - start
            };
        }
    }

    private async checkOperationLog(): Promise<HealthCheck> {
        const start = Date.now();
        try {
            const stats = this.node.getStats();
            const pendingOps = stats.pendingOperations;

            if (pendingOps > 1000) {
                return {
                    name: 'operation-log',
                    status: 'warn',
                    message: `High pending operations: ${pendingOps}`,
                    duration: Date.now() - start
                };
            }

            return {
                name: 'operation-log',
                status: 'pass',
                message: `Operation log healthy (${pendingOps} pending)`,
                duration: Date.now() - start
            };
        } catch (error) {
            return {
                name: 'operation-log',
                status: 'fail',
                message: `Failed to check operation log: ${error instanceof Error ? error.message : String(error)}`,
                duration: Date.now() - start
            };
        }
    }

    private async checkMemoryUsage(): Promise<HealthCheck> {
        const start = Date.now();
        try {
            if (typeof process === 'undefined' || !process.memoryUsage) {
                return {
                    name: 'memory-usage',
                    status: 'warn',
                    message: 'Memory usage not available in this environment',
                    duration: Date.now() - start
                };
            }

            const memUsage = process.memoryUsage();
            const heapUsedMB = memUsage.heapUsed / 1024 / 1024;
            const heapTotalMB = memUsage.heapTotal / 1024 / 1024;
            const usagePercent = (memUsage.heapUsed / memUsage.heapTotal) * 100;

            if (usagePercent > 90) {
                return {
                    name: 'memory-usage',
                    status: 'fail',
                    message: `High memory usage: ${usagePercent.toFixed(1)}% (${heapUsedMB.toFixed(1)}MB / ${heapTotalMB.toFixed(1)}MB)`,
                    duration: Date.now() - start
                };
            }

            if (usagePercent > 80) {
                return {
                    name: 'memory-usage',
                    status: 'warn',
                    message: `Elevated memory usage: ${usagePercent.toFixed(1)}%`,
                    duration: Date.now() - start
                };
            }

            return {
                name: 'memory-usage',
                status: 'pass',
                message: `Memory usage normal: ${usagePercent.toFixed(1)}%`,
                duration: Date.now() - start
            };
        } catch (error) {
            return {
                name: 'memory-usage',
                status: 'warn',
                message: `Failed to check memory: ${error instanceof Error ? error.message : String(error)}`,
                duration: Date.now() - start
            };
        }
    }
}




















