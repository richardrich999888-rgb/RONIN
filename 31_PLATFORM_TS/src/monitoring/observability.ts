/**
 * KAIRON Platform - Observability Setup
 * Centralized observability configuration
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { MetricsCollector } from './metrics';
import { Logger } from './logging';
import { HealthChecker } from './health';
import { TracingService, initializeTracing } from './tracing';
import { StorageService } from '../storage/storage_service';
import { TenantManager } from '../runtime/tenant';

export interface ObservabilityConfig {
    metrics?: {
        enabled?: boolean;
        port?: number;
    };
    logging?: {
        level?: string;
        format?: 'json' | 'text';
    };
    tracing?: {
        enabled?: boolean;
        serviceName?: string;
        serviceVersion?: string;
        otlpEndpoint?: string;
    };
    health?: {
        enabled?: boolean;
        endpoint?: string;
    };
}

export class ObservabilityManager {
    private metrics: MetricsCollector;
    private logger: Logger;
    private healthChecker: HealthChecker;
    private tracing: TracingService | null = null;
    private config: ObservabilityConfig;

    constructor(
        config: ObservabilityConfig,
        storageService?: StorageService,
        tenantManager?: TenantManager
    ) {
        this.config = config;

        // Initialize metrics
        this.metrics = new MetricsCollector();

        // Initialize logging
        this.logger = new Logger(config.logging?.level || 'info');

        // Initialize health checker
        this.healthChecker = new HealthChecker({
            storageService,
            tenantManager,
        });

        // Initialize tracing if enabled
        if (config.tracing?.enabled !== false) {
            this.tracing = initializeTracing({
                serviceName: config.tracing?.serviceName || 'kairon-platform',
                serviceVersion: config.tracing?.serviceVersion || '1.0.0',
                otlpEndpoint: config.tracing?.otlpEndpoint,
                enabled: true,
            });
        }
    }

    /**
     * Get metrics collector
     */
    getMetrics(): MetricsCollector {
        return this.metrics;
    }

    /**
     * Get logger
     */
    getLogger(): Logger {
        return this.logger;
    }

    /**
     * Get health checker
     */
    getHealthChecker(): HealthChecker {
        return this.healthChecker;
    }

    /**
     * Get tracing service
     */
    getTracing(): TracingService | null {
        return this.tracing;
    }

    /**
     * Record operation metric
     */
    recordOperation(operation: string, duration: number, success: boolean): void {
        this.metrics.incrementCounter('operations_total', { operation });
        this.metrics.recordHistogram('operation_duration', duration, { operation });
        
        if (!success) {
            this.metrics.incrementCounter('errors_total', { type: operation });
        }
    }

    /**
     * Record request metric
     */
    recordRequest(method: string, path: string, status: number, duration: number): void {
        this.metrics.incrementCounter('request_total', { method, path, status: status.toString() });
        this.metrics.recordHistogram('request_duration', duration, { method, path });
        
        if (status >= 400) {
            this.metrics.incrementCounter('request_errors', { method, path, status: status.toString() });
        }
    }

    /**
     * Shutdown observability
     */
    async shutdown(): Promise<void> {
        if (this.tracing) {
            await this.tracing.shutdown();
        }
        this.logger.info('Observability shutdown complete');
    }
}




















