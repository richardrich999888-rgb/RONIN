/**
 * KAIRON Platform - Main Platform Service
 * Orchestrates all platform components
 */

import { TenantManager } from '../runtime/tenant';
import { AuthService } from '../auth/auth_service';
import { StorageService } from '../storage/storage_service';
import { APIGateway } from '../gateway/gateway';
import { RateLimiter } from '../gateway/rate_limiter';
import { MetricsCollector } from '../monitoring/metrics';
import { Logger } from '../monitoring/logging';
import { HealthChecker } from '../monitoring/health';
import { APIRequest, APIResponse, SyncOperation, SyncResult } from '../types';
import { registerRestRoutes } from '../api/rest';
import { HardwareManager } from '@kairon/core';
import { TaxOptimizer } from '../compliance/tax_optimizer';

export interface PlatformConfig {
    jwtSecret: string;
    jwtExpiresIn?: string;
    storage?: {
        s3Bucket?: string;
        s3Region?: string;
        awsAccessKeyId?: string;
        awsSecretAccessKey?: string;
        localPath?: string;
    };
    rateLimit?: {
        requestsPerMinute?: number;
        requestsPerHour?: number;
        requestsPerDay?: number;
    };
    logLevel?: string;
}

export class KaironPlatform {
    private tenantManager: TenantManager;
    private authService: AuthService;
    private storageService: StorageService;
    private gateway: APIGateway;
    private metrics: MetricsCollector;
    private logger: Logger;
    private healthChecker: HealthChecker;
    private hardwareManager: HardwareManager;
    private taxOptimizer: TaxOptimizer;
    private initialized: boolean = false;

    constructor(config: PlatformConfig) {
        // Initialize services
        this.logger = new Logger(config.logLevel || 'info');
        this.metrics = new MetricsCollector();
        this.tenantManager = new TenantManager();
        this.authService = new AuthService({
            jwtSecret: config.jwtSecret,
            jwtExpiresIn: config.jwtExpiresIn || '24h',
        });
        this.storageService = new StorageService(config.storage || {});
        this.gateway = new APIGateway({
            authService: this.authService,
            rateLimiter: new RateLimiter({
                requestsPerMinute: config.rateLimit?.requestsPerMinute || 100,
                requestsPerHour: config.rateLimit?.requestsPerHour || 1000,
                requestsPerDay: config.rateLimit?.requestsPerDay || 10000,
            }),
            metrics: this.metrics,
            logger: this.logger,
        });
        this.healthChecker = new HealthChecker({
            storageService: this.storageService,
            tenantManager: this.tenantManager,
        });

        // Initialize hardware acceleration
        this.hardwareManager = new HardwareManager({
            gpu: {
                enabled: process.env.GPU_ENABLED !== 'false',
                useTensorRT: true,
                useRAPIDS: true,
            },
            cpu: {
                useSIMD: true,
                useWorkerThreads: true,
            },
            io: {
                compressionEnabled: true,
                asyncIO: true,
                useNVMe: true,
            },
        });

        // Initialize tax optimizer
        this.taxOptimizer = new TaxOptimizer({
            taxOptimizationEnabled: true,
            gdprCompliant: true,
            autoRegionSelection: true,
        });

        this.setupRoutes();
    }

    /**
     * Initialize platform
     */
    async initialize(): Promise<void> {
        if (this.initialized) return;

        this.logger.info('Initializing Kairon Platform');

        // Initialize metrics
        this.metrics.setGauge('platform_tenants', 0);

        // Initialize hardware acceleration
        await this.hardwareManager.initialize();

        this.initialized = true;
        this.logger.info('Kairon Platform initialized');
    }

    /**
     * Create tenant
     */
    async createTenant(config: { name: string; slug?: string }): Promise<any> {
        const tenant = await this.tenantManager.createTenant(config);
        this.metrics.incrementCounter('tenants_created');
        this.metrics.setGauge('platform_tenants', this.tenantManager.listTenants().length);
        this.logger.info('Tenant created', { tenantId: tenant.id, name: tenant.name });
        return tenant;
    }

    /**
     * Handle API request
     */
    async handleRequest(tenantId: string, request: APIRequest): Promise<APIResponse> {
        // Verify tenant exists
        const tenant = this.tenantManager.getTenant(tenantId);
        if (!tenant || tenant.status !== 'active') {
            return {
                status: 404,
                body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
            };
        }

        // Route request (simplified - in production would use Express)
        return this.routeRequest(tenantId, request);
    }

    /**
     * Sync operations
     */
    async sync(tenantId: string, namespace: string, operations: SyncOperation[]): Promise<SyncResult> {
        const nodeId = `platform_${Date.now()}`;
        const log = this.tenantManager.getOperationLog(tenantId, namespace, nodeId);
        const store = this.tenantManager.getStateStore(tenantId, namespace, nodeId);

        let applied = 0;
        for (const op of operations) {
            // Check quota
            if (!this.tenantManager.enforceQuota(tenantId, op as any)) {
                this.logger.warn('Quota exceeded', { tenantId, operation: op.id });
                continue;
            }

            // Apply operation
            await log.append(op);
            applied++;
        }

        // Merge and get latest clock
        const clock = log.getClock();

        // Update metrics
        if (tenantId) {
            this.metrics.incrementCounter('sync_operations_total', { tenantId });
            this.metrics.recordHistogram('sync_latency', 0, { tenantId });
        }

        return {
            applied,
            clock: clock as any, // Type cast for HLC compatibility
        };
    }

    /**
     * Get health status
     */
    async getHealth(): Promise<any> {
        return this.healthChecker.checkHealth();
    }

    /**
     * Get metrics
     */
    async getMetrics(): Promise<string> {
        return this.metrics.getMetrics();
    }

    /**
     * Shutdown platform
     */
    async shutdown(): Promise<void> {
        this.logger.info('Shutting down Kairon Platform');
        // Cleanup resources
        this.initialized = false;
    }

    /**
     * Get gateway (for Express integration)
     */
    getGateway(): APIGateway {
        return this.gateway;
    }

    /**
     * Get tenant manager
     */
    getTenantManager(): TenantManager {
        return this.tenantManager;
    }

    /**
     * Get auth service
     */
    getAuthService(): AuthService {
        return this.authService;
    }

    /**
     * Get hardware manager
     */
    getHardwareManager(): HardwareManager {
        return this.hardwareManager;
    }

    /**
     * Get tax optimizer
     */
    getTaxOptimizer(): TaxOptimizer {
        return this.taxOptimizer;
    }

    // Private helpers

    private setupRoutes(): void {
        // Health check
        this.gateway.addRoute('GET', '/health', async (req) => {
            const health = await this.getHealth();
            return {
                status: health.status === 'healthy' ? 200 : 503,
                body: health,
            };
        });

        // Metrics
        this.gateway.addRoute('GET', '/metrics', async (req) => {
            const metrics = await this.getMetrics();
            return {
                status: 200,
                headers: { 'Content-Type': 'text/plain' },
                body: metrics,
            };
        });

        // Register all REST API routes
        registerRestRoutes(this, this.gateway);
    }

    private async routeRequest(tenantId: string, request: APIRequest): Promise<APIResponse> {
        // Simplified routing - in production would use Express router
        if (request.path === '/health') {
            return {
                status: 200,
                body: await this.getHealth(),
            };
        }

        return {
            status: 404,
            body: { error: 'Not found', code: 'NOT_FOUND' },
        };
    }
}


