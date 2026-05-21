/**
 * KAIRON Platform - Health Checks
 * System health monitoring
 */

import { HealthStatus, HealthCheck } from '../types';
import { StorageService } from '../storage/storage_service';
import { TenantManager } from '../runtime/tenant';

export interface HealthCheckConfig {
    storageService?: StorageService;
    tenantManager?: TenantManager;
}

export class HealthChecker {
    private config: HealthCheckConfig;

    constructor(config: HealthCheckConfig) {
        this.config = config;
    }

    /**
     * Perform health check
     */
    async checkHealth(): Promise<HealthStatus> {
        const checks: HealthCheck[] = [];
        let overallStatus: 'healthy' | 'degraded' | 'unhealthy' = 'healthy';

        // Platform health
        checks.push({
            name: 'platform',
            status: 'pass',
            message: 'Platform is running',
        });

        // Storage health
        if (this.config.storageService) {
            const storageCheck = await this.checkStorage();
            checks.push(storageCheck);
            if (storageCheck.status === 'fail') {
                overallStatus = 'unhealthy';
            } else if (storageCheck.status === 'warn') {
                overallStatus = overallStatus === 'healthy' ? 'degraded' : overallStatus;
            }
        }

        // Tenant manager health
        if (this.config.tenantManager) {
            const tenantCheck = await this.checkTenantManager();
            checks.push(tenantCheck);
            if (tenantCheck.status === 'fail') {
                overallStatus = 'unhealthy';
            } else if (tenantCheck.status === 'warn') {
                overallStatus = overallStatus === 'healthy' ? 'degraded' : overallStatus;
            }
        }

        // Memory health
        const memoryCheck = this.checkMemory();
        checks.push(memoryCheck);
        if (memoryCheck.status === 'fail') {
            overallStatus = 'unhealthy';
        } else if (memoryCheck.status === 'warn') {
            overallStatus = overallStatus === 'healthy' ? 'degraded' : overallStatus;
        }

        return {
            status: overallStatus,
            checks,
            timestamp: Date.now(),
        };
    }

    private async checkStorage(): Promise<HealthCheck> {
        const start = Date.now();
        try {
            // Try to retrieve a test key
            await this.config.storageService!.retrieve('health_check', 'test');
            return {
                name: 'storage',
                status: 'pass',
                message: 'Storage is accessible',
                latency: Date.now() - start,
            };
        } catch (error: any) {
            return {
                name: 'storage',
                status: 'fail',
                message: `Storage error: ${error.message}`,
                latency: Date.now() - start,
            };
        }
    }

    private async checkTenantManager(): Promise<HealthCheck> {
        try {
            const tenants = this.config.tenantManager!.listTenants();
            return {
                name: 'tenant_manager',
                status: 'pass',
                message: `Managing ${tenants.length} tenants`,
            };
        } catch (error: any) {
            return {
                name: 'tenant_manager',
                status: 'fail',
                message: `Tenant manager error: ${error.message}`,
            };
        }
    }

    private checkMemory(): HealthCheck {
        const usage = process.memoryUsage();
        const heapUsedMB = usage.heapUsed / 1024 / 1024;
        const heapTotalMB = usage.heapTotal / 1024 / 1024;
        const heapUsagePercent = (usage.heapUsed / usage.heapTotal) * 100;

        if (heapUsagePercent > 90) {
            return {
                name: 'memory',
                status: 'fail',
                message: `High memory usage: ${heapUsagePercent.toFixed(1)}% (${heapUsedMB.toFixed(1)}MB / ${heapTotalMB.toFixed(1)}MB)`,
            };
        } else if (heapUsagePercent > 75) {
            return {
                name: 'memory',
                status: 'warn',
                message: `Elevated memory usage: ${heapUsagePercent.toFixed(1)}% (${heapUsedMB.toFixed(1)}MB / ${heapTotalMB.toFixed(1)}MB)`,
            };
        } else {
            return {
                name: 'memory',
                status: 'pass',
                message: `Memory usage: ${heapUsagePercent.toFixed(1)}% (${heapUsedMB.toFixed(1)}MB / ${heapTotalMB.toFixed(1)}MB)`,
            };
        }
    }
}





















