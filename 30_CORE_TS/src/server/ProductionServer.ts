/**
 * KAIRON - Production Server
 * Production-ready HTTP server with health checks and metrics
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode, HardenedNodeConfig } from '../runtime/HardenedKaironNode';
import { HealthChecker } from '../runtime/HealthCheck';
import { ProductionConfigManager } from '../config/ProductionConfig';
import { AuditLogger, createConsoleAuditHandler, createFileAuditHandler } from '../security/AuditLogger';
import { Identity, HLC } from '../types';
import { ScalableSyncServer, ScalableServerConfig } from '../scale/ScalableSyncServer';

export interface ServerConfig {
    port: number;
    host: string;
    nodeId: string;
    identity: Identity;
    enableHealthChecks: boolean;
    enableMetrics: boolean;
    metricsPath?: string;
    scaleConfig?: Partial<ScalableServerConfig>;
}

export class ProductionServer {
    private node: HardenedKaironNode;
    private syncServer: ScalableSyncServer;
    private healthChecker: HealthChecker;
    private config: ServerConfig;
    private server: any; // HTTP server instance

    constructor(config: ServerConfig) {
        this.config = config;

        // Load production configuration
        const prodConfig = ProductionConfigManager.fromEnvironment().getConfig();

        // Setup audit logging
        const auditHandlers = [];
        if (prodConfig.logFormat === 'text') {
            auditHandlers.push(createConsoleAuditHandler());
        }
        if (prodConfig.logDestination) {
            auditHandlers.push(createFileAuditHandler(prodConfig.logDestination));
        }
        const auditLogger = new AuditLogger(auditHandlers);

        // Create hardened node
        const nodeConfig: HardenedNodeConfig = {
            ...prodConfig,
            nodeId: config.nodeId,
            identity: config.identity,
            auditLogger
        };

        this.node = new HardenedKaironNode(nodeConfig);
        this.healthChecker = new HealthChecker(this.node, '2.0.0');

        // Initialize Scalable Sync Server for billion-user coordination
        this.syncServer = new ScalableSyncServer({
            ...config.scaleConfig,
            nodeId: config.nodeId,
            host: config.host,
            port: config.port
        });

        // BRIDGE: Pipe sharded operations into the hardened node for local verification/persistence
        this.syncServer.onOperationApplied = async (payload) => {
            const { key, value, type } = payload;
            if (type === 'set') await this.node.set(key, value);
            else if (type === 'merge') await this.node.merge(key, value);
            else if (type === 'delete') await this.node.delete(key);
        };
    }

    /**
     * Start the production server
     */
    async start(): Promise<void> {
        console.log(`🚀 KAIRON Production Server starting...`);
        console.log(`   Node ID: ${this.config.nodeId}`);

        // Start sharded sync coordination
        await this.syncServer.start();
        console.log(`   [SYNC] Scalable Sync Server active (Billion-User Scale ready)`);

        // Initialize HTTP Server (Express)
        const express = (await import('express')).default;
        const app = express();

        // Setup health check endpoint
        if (this.config.enableHealthChecks) {
            app.get('/health', async (req: any, res: any) => {
                const healthy = await this.healthChecker.quickCheck();
                res.status(healthy ? 200 : 503).json({ status: healthy ? 'ok' : 'unhealthy' });
            });
            console.log('   [HTTP] Health check active at /health');
        }

        // Setup metrics endpoint
        if (this.config.enableMetrics) {
            app.get(this.config.metricsPath || '/metrics', (req: any, res: any) => {
                const stats = this.node.getStats();
                res.set('Content-Type', 'text/plain');
                res.send(this.formatPrometheusMetrics(stats));
            });
            console.log(`   [HTTP] Metrics active at ${this.config.metricsPath || '/metrics'}`);
        }

        this.server = app.listen(this.config.port, this.config.host, () => {
            console.log(`✅ KAIRON Production Server ready at http://${this.config.host}:${this.config.port}`);
        });
    }

    /**
     * Stop the production server
     */
    async stop(): Promise<void> {
        console.log('🛑 Stopping KAIRON Production Server...');
        this.node.destroy();
        if (this.server) {
            this.server.close();
        }
        console.log('✅ KAIRON Production Server stopped');
    }

    /**
     * Get the hardened node instance
     */
    getNode(): HardenedKaironNode {
        return this.node;
    }

    /**
     * Get health checker instance
     */
    getHealthChecker(): HealthChecker {
        return this.healthChecker;
    }

    /**
     * Format metrics as Prometheus format
     */
    private formatPrometheusMetrics(stats: any): string {
        const lines: string[] = [];

        lines.push(`# HELP kairon_operations_total Total number of operations`);
        lines.push(`# TYPE kairon_operations_total counter`);
        lines.push(`kairon_operations_total ${stats.operationCount}`);

        lines.push(`# HELP kairon_operations_per_minute Operations per minute`);
        lines.push(`# TYPE kairon_operations_per_minute gauge`);
        lines.push(`kairon_operations_per_minute ${stats.operationsPerMinute}`);

        lines.push(`# HELP kairon_peers_total Total number of connected peers`);
        lines.push(`# TYPE kairon_peers_total gauge`);
        lines.push(`kairon_peers_total ${stats.peerCount}`);

        lines.push(`# HELP kairon_pending_operations Pending operations`);
        lines.push(`# TYPE kairon_pending_operations gauge`);
        lines.push(`kairon_pending_operations ${stats.pendingOperations}`);

        return lines.join('\n') + '\n';
    }
}

/**
 * Create and start a production server
 */
export async function createProductionServer(config: ServerConfig): Promise<ProductionServer> {
    const server = new ProductionServer(config);
    await server.start();
    return server;
}




















