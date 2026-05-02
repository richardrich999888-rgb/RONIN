/**
 * KAIRON - Production Configuration
 * Production-ready configuration management
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedNodeConfig } from '../runtime/HardenedKaironNode';

export interface ProductionConfig extends HardenedNodeConfig {
    // Environment
    environment: 'development' | 'staging' | 'production';
    
    // Logging
    logLevel: 'debug' | 'info' | 'warn' | 'error';
    logFormat: 'json' | 'text';
    logDestination?: string; // File path or URL
    
    // Monitoring
    enableMetrics: boolean;
    metricsPort?: number;
    metricsPath?: string;
    
    // Performance
    enableCompression: boolean;
    compressionLevel: number;
    enableCaching: boolean;
    cacheSize: number;
    
    // Security
    enableTLS: boolean;
    tlsCertPath?: string;
    tlsKeyPath?: string;
    enableCORS: boolean;
    corsOrigins?: string[];
    
    // Resilience
    enableCircuitBreaker: boolean;
    circuitBreakerThreshold: number;
    enableRetry: boolean;
    maxRetries: number;
    retryBackoff: 'exponential' | 'linear' | 'fixed';
    
    // Scaling
    enableAutoScaling: boolean;
    minInstances: number;
    maxInstances: number;
    targetCPUUtilization: number;
}

export class ProductionConfigManager {
    private config: ProductionConfig;

    constructor(environment: 'development' | 'staging' | 'production' = 'production') {
        this.config = this.loadConfig(environment);
    }

    /**
     * Load configuration for environment
     */
    private loadConfig(environment: string): ProductionConfig {
        const baseConfig: Partial<ProductionConfig> = {
            environment: environment as any,
            enableProofs: true,
            enableSelfHealing: true,
            enableMDCR: true,
            enableML: true,
            enableSigning: true,
            enableRateLimiting: true,
            maxOperationsPerSecond: 1000,
            maxOperationsPerMinute: 10000,
            maxKeyLength: 1000,
            maxValueSize: 10 * 1024 * 1024,
            maxOperations: 100000,
            maxPeers: 100,
            maxPendingOperations: 10000
        };

        switch (environment) {
            case 'development':
                return {
                    ...baseConfig,
                    logLevel: 'debug',
                    logFormat: 'text',
                    enableMetrics: false,
                    enableCompression: false,
                    enableCaching: false,
                    enableTLS: false,
                    enableCORS: true,
                    corsOrigins: ['*'],
                    enableCircuitBreaker: false,
                    enableRetry: false,
                    enableAutoScaling: false,
                    signingSecret: process.env.SIGNING_SECRET || 'dev-secret-key',
                } as ProductionConfig;

            case 'staging':
                return {
                    ...baseConfig,
                    logLevel: 'info',
                    logFormat: 'json',
                    enableMetrics: true,
                    metricsPort: 9090,
                    metricsPath: '/metrics',
                    enableCompression: true,
                    compressionLevel: 6,
                    enableCaching: true,
                    cacheSize: 1000,
                    enableTLS: true,
                    enableCORS: true,
                    corsOrigins: process.env.CORS_ORIGINS?.split(',') || [],
                    enableCircuitBreaker: true,
                    circuitBreakerThreshold: 5,
                    enableRetry: true,
                    maxRetries: 3,
                    retryBackoff: 'exponential',
                    enableAutoScaling: false,
                    signingSecret: process.env.SIGNING_SECRET || '',
                } as ProductionConfig;

            case 'production':
            default:
                return {
                    ...baseConfig,
                    logLevel: 'warn',
                    logFormat: 'json',
                    enableMetrics: true,
                    metricsPort: 9090,
                    metricsPath: '/metrics',
                    enableCompression: true,
                    compressionLevel: 9,
                    enableCaching: true,
                    cacheSize: 10000,
                    enableTLS: true,
                    tlsCertPath: process.env.TLS_CERT_PATH,
                    tlsKeyPath: process.env.TLS_KEY_PATH,
                    enableCORS: true,
                    corsOrigins: process.env.CORS_ORIGINS?.split(',') || [],
                    enableCircuitBreaker: true,
                    circuitBreakerThreshold: 10,
                    enableRetry: true,
                    maxRetries: 5,
                    retryBackoff: 'exponential',
                    enableAutoScaling: true,
                    minInstances: 2,
                    maxInstances: 10,
                    targetCPUUtilization: 70,
                    signingSecret: process.env.SIGNING_SECRET || '',
                } as ProductionConfig;
        }
    }

    /**
     * Get configuration
     */
    getConfig(): ProductionConfig {
        return { ...this.config };
    }

    /**
     * Update configuration
     */
    updateConfig(updates: Partial<ProductionConfig>): void {
        this.config = { ...this.config, ...updates };
    }

    /**
     * Validate configuration
     */
    validateConfig(): { valid: boolean; errors: string[] } {
        const errors: string[] = [];

        if (this.config.environment === 'production') {
            if (!this.config.signingSecret || this.config.signingSecret === 'dev-secret-key') {
                errors.push('Production requires a secure signing secret');
            }

            if (this.config.enableTLS && (!this.config.tlsCertPath || !this.config.tlsKeyPath)) {
                errors.push('TLS enabled but certificate paths not configured');
            }

            if (this.config.logLevel === 'debug') {
                errors.push('Debug logging should not be enabled in production');
            }
        }

        if ((this.config.maxOperationsPerSecond ?? 0) < 1) {
            errors.push('maxOperationsPerSecond must be at least 1');
        }

        if ((this.config.maxKeyLength ?? 0) < 1) {
            errors.push('maxKeyLength must be at least 1');
        }

        if ((this.config.maxValueSize ?? 0) < 1) {
            errors.push('maxValueSize must be at least 1');
        }

        return {
            valid: errors.length === 0,
            errors
        };
    }

    /**
     * Load from environment variables
     */
    static fromEnvironment(): ProductionConfigManager {
        const env = (process.env.NODE_ENV || 'production') as 'development' | 'staging' | 'production';
        return new ProductionConfigManager(env);
    }
}




















