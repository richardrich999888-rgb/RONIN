/**
 * KAIRON - Integration Adapter
 * Practical integration with external systems
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';
import { V, Value } from '../types';

export interface IntegrationConfig {
    type: 'erp' | 'crm' | 'database' | 'api' | 'webhook' | 'sap';
    endpoint?: string;
    apiKey?: string;
    credentials?: Record<string, string>;
    syncInterval?: number; // milliseconds
    syncDirection: 'bidirectional' | 'inbound' | 'outbound';
    mappings?: Record<string, string>; // Field mappings
}

export interface SyncResult {
    success: boolean;
    recordsSynced: number;
    errors: number;
    duration: number;
    lastSync: number;
}

export abstract class IntegrationAdapter {
    protected config: IntegrationConfig;
    protected node: HardenedKaironNode;
    protected nodeId: string;
    protected lastSync: number = 0;
    protected syncInterval: NodeJS.Timeout | null = null;

    constructor(
        nodeId: string,
        node: HardenedKaironNode,
        config: IntegrationConfig
    ) {
        this.nodeId = nodeId;
        this.node = node;
        this.config = config;
    }

    /**
     * Start periodic synchronization
     */
    startSync(): void {
        if (this.config.syncInterval && this.config.syncInterval > 0) {
            this.syncInterval = setInterval(() => {
                this.sync().catch(error => {
                    console.error(`Sync error for ${this.nodeId}:`, error);
                });
            }, this.config.syncInterval);
        }
    }

    /**
     * Stop periodic synchronization
     */
    stopSync(): void {
        if (this.syncInterval) {
            clearInterval(this.syncInterval);
            this.syncInterval = null;
        }
    }

    /**
     * Perform synchronization
     */
    abstract sync(): Promise<SyncResult>;

    /**
     * Map external data to KAIRON format
     */
    protected mapToKairon(externalData: Record<string, any>): Record<string, Value> {
        const mapped: Record<string, Value> = {};

        if (this.config.mappings) {
            for (const [externalKey, kaironKey] of Object.entries(this.config.mappings)) {
                if (externalData[externalKey] !== undefined) {
                    mapped[kaironKey] = this.convertValue(externalData[externalKey]);
                }
            }
        } else {
            // Default mapping: direct copy
            for (const [key, value] of Object.entries(externalData)) {
                mapped[key] = this.convertValue(value);
            }
        }

        return mapped;
    }

    /**
     * Map KAIRON data to external format
     */
    protected mapFromKairon(kaironData: Map<string, Value>): Record<string, any> {
        const mapped: Record<string, any> = {};

        if (this.config.mappings) {
            const reverseMappings: Record<string, string> = {};
            for (const [externalKey, kaironKey] of Object.entries(this.config.mappings)) {
                reverseMappings[kaironKey] = externalKey;
            }

            for (const [kaironKey, value] of kaironData.entries()) {
                const externalKey = reverseMappings[kaironKey] || kaironKey;
                mapped[externalKey] = this.convertFromValue(value);
            }
        } else {
            // Default mapping: direct copy
            for (const [key, value] of kaironData.entries()) {
                mapped[key] = this.convertFromValue(value);
            }
        }

        return mapped;
    }

    /**
     * Convert external value to KAIRON Value
     */
    protected convertValue(value: any): Value {
        if (value === null || value === undefined) {
            return V.null();
        }
        if (typeof value === 'string') {
            return V.scalar(value);
        }
        if (typeof value === 'number') {
            return V.scalar(value);
        }
        if (typeof value === 'boolean') {
            return V.scalar(value);
        }
        if (Array.isArray(value)) {
            return V.list(value.map(v => this.convertValue(v)));
        }
        if (typeof value === 'object') {
            // V.map() expects Record<string, Value>, not Map
            const record: Record<string, Value> = {};
            for (const [key, val] of Object.entries(value)) {
                record[key] = this.convertValue(val);
            }
            return V.map(record);
        }
        return V.scalar(String(value));
    }

    /**
     * Convert KAIRON Value to external format
     */
    protected convertFromValue(value: Value): any {
        switch (value.type) {
            case 'scalar':
                return value.value;
            case 'list':
                return value.elements.map(v => this.convertFromValue(v));
            case 'map':
                const obj: Record<string, any> = {};
                for (const [key, val] of value.entries) {
                    obj[key] = this.convertFromValue(val);
                }
                return obj;
            case 'null':
                return null;
            default:
                return null;
        }
    }

    /**
     * Get last sync timestamp
     */
    getLastSync(): number {
        return this.lastSync;
    }
}

/**
 * ERP Integration Adapter (SAP, Oracle, etc.)
 */
export class ERPIntegrationAdapter extends IntegrationAdapter {
    async sync(): Promise<SyncResult> {
        const startTime = Date.now();
        let recordsSynced = 0;
        let errors = 0;

        try {
            // In production, would connect to actual ERP system
            // For now, simulate sync

            if (this.config.syncDirection === 'inbound' || this.config.syncDirection === 'bidirectional') {
                // Fetch data from ERP
                const erpData = await this.fetchERPData();

                // Map and sync to KAIRON
                for (const record of erpData) {
                    try {
                        const mapped = this.mapToKairon(record);
                        for (const [key, value] of Object.entries(mapped)) {
                            await this.node.set(`erp:${key}`, value);
                        }
                        recordsSynced++;
                    } catch (error) {
                        errors++;
                    }
                }
            }

            if (this.config.syncDirection === 'outbound' || this.config.syncDirection === 'bidirectional') {
                // Fetch data from KAIRON
                const kaironData = this.node.getBaseNode().query('erp:');

                // Map and sync to ERP
                const mapped = this.mapFromKairon(kaironData);
                await this.pushToERP(mapped);
                recordsSynced += kaironData.size;
            }

            this.lastSync = Date.now();

            return {
                success: errors === 0,
                recordsSynced,
                errors,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        } catch (error) {
            return {
                success: false,
                recordsSynced,
                errors: errors + 1,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        }
    }

    private async fetchERPData(): Promise<Record<string, any>[]> {
        // In production, would fetch from actual ERP API
        // Simulated for demo
        return [
            { id: '1', name: 'Product 1', price: 100 },
            { id: '2', name: 'Product 2', price: 200 }
        ];
    }

    private async pushToERP(data: Record<string, any>): Promise<void> {
        // In production, would push to actual ERP API
        // Simulated for demo
    }
}

/**
 * CRM Integration Adapter (Salesforce, HubSpot, etc.)
 */
export class CRMIntegrationAdapter extends IntegrationAdapter {
    async sync(): Promise<SyncResult> {
        const startTime = Date.now();
        let recordsSynced = 0;
        let errors = 0;

        try {
            // Similar to ERP adapter but for CRM systems
            if (this.config.syncDirection === 'inbound' || this.config.syncDirection === 'bidirectional') {
                const crmData = await this.fetchCRMData();

                for (const record of crmData) {
                    try {
                        const mapped = this.mapToKairon(record);
                        for (const [key, value] of Object.entries(mapped)) {
                            await this.node.set(`crm:${key}`, value);
                        }
                        recordsSynced++;
                    } catch (error) {
                        errors++;
                    }
                }
            }

            this.lastSync = Date.now();

            return {
                success: errors === 0,
                recordsSynced,
                errors,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        } catch (error) {
            return {
                success: false,
                recordsSynced,
                errors: errors + 1,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        }
    }

    private async fetchCRMData(): Promise<Record<string, any>[]> {
        // Simulated CRM data
        return [
            { id: '1', name: 'Customer 1', email: 'customer1@example.com' },
            { id: '2', name: 'Customer 2', email: 'customer2@example.com' }
        ];
    }
}

/**
 * Database Integration Adapter
 */
export class DatabaseIntegrationAdapter extends IntegrationAdapter {
    async sync(): Promise<SyncResult> {
        const startTime = Date.now();
        let recordsSynced = 0;
        let errors = 0;

        try {
            // Database sync implementation
            // Would connect to actual database in production

            this.lastSync = Date.now();

            return {
                success: errors === 0,
                recordsSynced,
                errors,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        } catch (error) {
            return {
                success: false,
                recordsSynced,
                errors: errors + 1,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        }
    }
}

/**
 * API Integration Adapter (REST APIs)
 */
export class APIIntegrationAdapter extends IntegrationAdapter {
    async sync(): Promise<SyncResult> {
        const startTime = Date.now();
        let recordsSynced = 0;
        let errors = 0;

        try {
            if (!this.config.endpoint) {
                throw new Error('API endpoint not configured');
            }

            // In production, would make actual API calls
            // Simulated for demo
            const response = await this.fetchAPI(this.config.endpoint);
            const data = await response.json();

            if (Array.isArray(data)) {
                for (const record of data) {
                    try {
                        const mapped = this.mapToKairon(record);
                        for (const [key, value] of Object.entries(mapped)) {
                            await this.node.set(`api:${key}`, value);
                        }
                        recordsSynced++;
                    } catch (error) {
                        errors++;
                    }
                }
            }

            this.lastSync = Date.now();

            return {
                success: errors === 0,
                recordsSynced,
                errors,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        } catch (error) {
            return {
                success: false,
                recordsSynced,
                errors: errors + 1,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        }
    }

    private async fetchAPI(endpoint: string): Promise<Response> {
        // In production, would use fetch or axios
        // Simulated for demo
        return {
            json: async () => ([])
        } as any;
    }
}

/**
 * Create integration adapter based on type
 */
export function createIntegrationAdapter(
    type: IntegrationConfig['type'],
    nodeId: string,
    node: HardenedKaironNode,
    config: IntegrationConfig
): IntegrationAdapter {
    switch (type) {
        case 'erp':
            return new ERPIntegrationAdapter(nodeId, node, config);
        case 'crm':
            return new CRMIntegrationAdapter(nodeId, node, config);
        case 'database':
            return new DatabaseIntegrationAdapter(nodeId, node, config);
        case 'api':
            return new APIIntegrationAdapter(nodeId, node, config);
        default:
            throw new Error(`Unsupported integration type: ${type}`);
    }
}

