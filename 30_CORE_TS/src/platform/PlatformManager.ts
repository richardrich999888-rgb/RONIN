/**
 * KAIRON - Platform Manager
 * Practical implementation that integrates all platform features
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode, HardenedNodeConfig } from '../runtime/HardenedKaironNode';
import { BillionDollarPlatform, PlatformMetrics } from './BillionDollarPlatform';
import { PlatformEcosystem } from './PlatformEcosystem';
import { NetworkEffectsEngine } from './NetworkEffects';
import { DataMoatPlatform } from './DataMoat';
import { EnterpriseLockInPlatform } from './EnterpriseLockIn';
import { V } from '../types';
import { AuditLogger } from '../security/AuditLogger';

export interface PlatformNodeConfig extends HardenedNodeConfig {
    enablePlatformFeatures?: boolean;
    enableNetworkEffects?: boolean;
    enableDataCollection?: boolean;
    enableIntegrations?: boolean;
}

export interface PlatformNode {
    nodeId: string;
    node: HardenedKaironNode;
    registeredAt: number;
    lastActivity: number;
    stats: {
        operations: number;
        connections: number;
        extensions: string[];
        integrations: string[];
    };
}

export class PlatformManager {
    private billionDollarPlatform: BillionDollarPlatform;
    private nodes: Map<string, PlatformNode>;
    private auditLogger: AuditLogger;
    private autoSyncInterval: NodeJS.Timeout | null = null;

    constructor(auditLogger?: AuditLogger) {
        this.billionDollarPlatform = new BillionDollarPlatform();
        this.nodes = new Map();
        this.auditLogger = auditLogger || new AuditLogger([], false);
    }

    /**
     * Create and register a new platform node
     */
    async createPlatformNode(
        nodeId: string,
        config: PlatformNodeConfig
    ): Promise<PlatformNode> {
        // Create hardened node
        const node = new HardenedKaironNode(config);

        // Register in billion-dollar platform
        this.billionDollarPlatform.registerNode(nodeId, node, config);

        // Create platform node wrapper
        const platformNode: PlatformNode = {
            nodeId,
            node,
            registeredAt: Date.now(),
            lastActivity: Date.now(),
            stats: {
                operations: 0,
                connections: 0,
                extensions: [],
                integrations: []
            }
        };

        this.nodes.set(nodeId, platformNode);

        // Collect initial data point
        if (config.enableDataCollection !== false) {
            const dataMoat = this.billionDollarPlatform.getDataMoat();
            dataMoat.collectDataPoint(nodeId, 'node_creation', {
                nodeId,
                timestamp: Date.now(),
                config: {
                    enableProofs: config.enableProofs,
                    enableSelfHealing: config.enableSelfHealing,
                    enableMDCR: config.enableMDCR
                }
            });
        }

        this.auditLogger.log(
            'OPERATION' as any,
            { event: 'node_registered', nodeId },
            nodeId
        );

        return platformNode;
    }

    /**
     * Connect two nodes (creates network effect)
     */
    async connectNodes(nodeId1: string, nodeId2: string): Promise<void> {
        const node1 = this.nodes.get(nodeId1);
        const node2 = this.nodes.get(nodeId2);

        if (!node1 || !node2) {
            throw new Error('One or both nodes not found');
        }

        // Connect in network effects engine
        this.billionDollarPlatform.connectNodes(nodeId1, nodeId2);

        // Update stats
        node1.stats.connections++;
        node2.stats.connections++;

        // Sync initial state (async, don't block)
        this.syncNodes(nodeId1, nodeId2).catch(error => {
            this.auditLogger.log(
                'SECURITY_EVENT' as any,
                { event: 'initial_sync_failed', nodeId1, nodeId2, error: String(error) },
                nodeId1
            );
        });

        // Collect data point
        const dataMoat = this.billionDollarPlatform.getDataMoat();
        dataMoat.collectDataPoint(nodeId1, 'connection', {
            connectedTo: nodeId2,
            timestamp: Date.now()
        });

        this.auditLogger.log(
            'OPERATION' as any,
            { event: 'nodes_connected', nodeId1, nodeId2 },
            nodeId1
        );
    }

    /**
     * Sync nodes (bidirectional)
     */
    async syncNodes(nodeId1: string, nodeId2: string): Promise<void> {
        const node1 = this.nodes.get(nodeId1);
        const node2 = this.nodes.get(nodeId2);

        if (!node1 || !node2) {
            throw new Error('One or both nodes not found');
        }

        // Get clocks
        const clock1 = node1.node.getBaseNode().getClock();
        const clock2 = node2.node.getBaseNode().getClock();

        // Get changes from node1 (since node2's clock)
        const changes1 = node1.node.getBaseNode().getChanges(clock2);

        // Get changes from node2 (since node1's clock)  
        const changes2 = node2.node.getBaseNode().getChanges(clock1);

        // Apply changes
        if (changes1.length > 0) {
            await node2.node.receiveOperations(changes1);
        }

        if (changes2.length > 0) {
            await node1.node.receiveOperations(changes2);
        }

        // Update activity
        node1.lastActivity = Date.now();
        node2.lastActivity = Date.now();
    }

    /**
     * Set value on a node (with platform tracking)
     */
    async setValue(
        nodeId: string,
        key: string,
        value: any
    ): Promise<void> {
        const platformNode = this.nodes.get(nodeId);
        if (!platformNode) {
            throw new Error('Node not found');
        }

        // Execute operation
        const result = await platformNode.node.set(key, V.scalar(value));

        // Update stats
        platformNode.stats.operations++;
        platformNode.lastActivity = Date.now();

        // Collect data point
        const dataMoat = this.billionDollarPlatform.getDataMoat();
        dataMoat.collectDataPoint(nodeId, 'operation', {
            type: 'set',
            key,
            valueSize: JSON.stringify(value).length,
            timestamp: Date.now()
        });

        // Auto-sync with connected nodes
        await this.autoSyncNode(nodeId);
    }

    /**
     * Get value from a node
     */
    getValue(nodeId: string, key: string): any {
        const platformNode = this.nodes.get(nodeId);
        if (!platformNode) {
            throw new Error('Node not found');
        }

        const value = platformNode.node.get(key);
        platformNode.lastActivity = Date.now();

        return value;
    }

    /**
     * Install extension on a node
     */
    async installExtension(
        nodeId: string,
        extensionId: string
    ): Promise<void> {
        const platformNode = this.nodes.get(nodeId);
        if (!platformNode) {
            throw new Error('Node not found');
        }

        const ecosystem = this.billionDollarPlatform.getPlatformEcosystem();
        await ecosystem.installExtension(nodeId, extensionId);

        platformNode.stats.extensions.push(extensionId);
        platformNode.lastActivity = Date.now();

        this.auditLogger.log(
            'OPERATION' as any,
            { event: 'extension_installed', nodeId, extensionId },
            nodeId
        );
    }

    /**
     * Create enterprise integration
     */
    async createIntegration(
        nodeId: string,
        type: 'erp' | 'crm' | 'database' | 'api',
        system: string,
        configuration: Record<string, any>
    ): Promise<string> {
        const platformNode = this.nodes.get(nodeId);
        if (!platformNode) {
            throw new Error('Node not found');
        }

        const lockIn = this.billionDollarPlatform.getEnterpriseLockIn();
        const integration = lockIn.createIntegration(
            type,
            system,
            configuration,
            'bidirectional'
        );

        platformNode.stats.integrations.push(integration.id);
        platformNode.lastActivity = Date.now();

        this.auditLogger.log(
            'OPERATION' as any,
            { event: 'integration_created', nodeId, integrationId: integration.id },
            nodeId
        );

        return integration.id;
    }

    /**
     * Sync integration data
     */
    async syncIntegration(
        nodeId: string,
        integrationId: string,
        recordCount: number
    ): Promise<void> {
        const platformNode = this.nodes.get(nodeId);
        if (!platformNode) {
            throw new Error('Node not found');
        }

        const lockIn = this.billionDollarPlatform.getEnterpriseLockIn();
        await lockIn.syncIntegration(integrationId, recordCount);

        // Collect data point
        const dataMoat = this.billionDollarPlatform.getDataMoat();
        dataMoat.collectDataPoint(nodeId, 'integration_sync', {
            integrationId,
            recordCount,
            timestamp: Date.now()
        });

        platformNode.lastActivity = Date.now();
    }

    /**
     * Auto-sync node with all connected nodes
     */
    private async autoSyncNode(nodeId: string): Promise<void> {
        const networkEffects = this.billionDollarPlatform.getNetworkEffects();
        const networkMetrics = networkEffects.getMetrics();

        // Get all nodes this node is connected to
        const platformNode = this.nodes.get(nodeId);
        if (!platformNode) {
            return;
        }

        // In a real implementation, would track connections
        // For now, sync with all other nodes
        for (const [otherNodeId, otherNode] of this.nodes.entries()) {
            if (otherNodeId !== nodeId) {
                try {
                    await this.syncNodes(nodeId, otherNodeId);
                } catch (error) {
                    // Log but don't fail
                    this.auditLogger.log(
                        'SECURITY_EVENT' as any,
                        { event: 'sync_failed', nodeId, otherNodeId, error: String(error) },
                        nodeId
                    );
                }
            }
        }
    }

    /**
     * Start auto-sync (periodic synchronization)
     */
    startAutoSync(intervalMs: number = 30000): void {
        if (this.autoSyncInterval) {
            clearInterval(this.autoSyncInterval);
        }

        this.autoSyncInterval = setInterval(() => {
            this.performAutoSync();
        }, intervalMs);
    }

    /**
     * Stop auto-sync
     */
    stopAutoSync(): void {
        if (this.autoSyncInterval) {
            clearInterval(this.autoSyncInterval);
            this.autoSyncInterval = null;
        }
    }

    /**
     * Perform auto-sync for all nodes
     */
    private async performAutoSync(): Promise<void> {
        const nodeIds = Array.from(this.nodes.keys());
        
        for (let i = 0; i < nodeIds.length; i++) {
            for (let j = i + 1; j < nodeIds.length; j++) {
                try {
                    await this.syncNodes(nodeIds[i], nodeIds[j]);
                } catch (error) {
                    // Continue on error
                }
            }
        }
    }

    /**
     * Get platform metrics
     */
    getMetrics(): PlatformMetrics {
        return this.billionDollarPlatform.getPlatformMetrics();
    }

    /**
     * Get node
     */
    getNode(nodeId: string): PlatformNode | undefined {
        return this.nodes.get(nodeId);
    }

    /**
     * Get all nodes
     */
    getAllNodes(): PlatformNode[] {
        return Array.from(this.nodes.values());
    }

    /**
     * Get billion-dollar platform instance
     */
    getBillionDollarPlatform(): BillionDollarPlatform {
        return this.billionDollarPlatform;
    }

    /**
     * Cleanup and destroy
     */
    destroy(): void {
        this.stopAutoSync();
        
        for (const node of this.nodes.values()) {
            node.node.destroy();
        }
        
        this.nodes.clear();
    }
}

