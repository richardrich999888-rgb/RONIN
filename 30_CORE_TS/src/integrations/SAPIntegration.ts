/**
 * KAIRON - SAP S/4HANA Integration
 * Real integration with SAP ERP systems via OData APIs
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';
import { V, Value } from '../types';
import { IntegrationAdapter, IntegrationConfig, SyncResult } from '../platform/IntegrationAdapter';

// ═══════════════════════════════════════════════════════════════════════════════
// SAP CONFIGURATION TYPES
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * SAP System type
 */
export type SAPSystemType = 'S4HANA_CLOUD' | 'S4HANA_ONPREM' | 'ECC' | 'SANDBOX';

/**
 * SAP Authentication configuration
 */
export interface SAPAuthConfig {
    type: 'basic' | 'oauth' | 'apikey' | 'destination';
    username?: string;
    password?: string;
    clientId?: string;
    clientSecret?: string;
    tokenUrl?: string;
    apiKey?: string;
    destinationName?: string;
}

/**
 * SAP Entity types for sync
 */
export type SAPEntityType =
    | 'BusinessPartner'
    | 'Product'
    | 'SalesOrder'
    | 'SalesOrderItem'
    | 'PurchaseOrder'
    | 'PurchaseOrderItem'
    | 'MaterialDocument'
    | 'CostCenter'
    | 'GLAccount';

/**
 * SAP Integration configuration
 */
export interface SAPConfig extends IntegrationConfig {
    system: SAPSystemType;
    baseUrl: string;
    authentication: SAPAuthConfig;
    entities: SAPEntityType[];
    batchSize?: number;
    retryAttempts?: number;
    retryDelay?: number;
    odataVersion?: 'v2' | 'v4';
}

/**
 * SAP Entity metadata
 */
interface SAPEntityMetadata {
    entitySet: string;
    keyField: string;
    odataService: string;
    fields: string[];
}

// Entity metadata mapping
const SAP_ENTITY_METADATA: Record<SAPEntityType, SAPEntityMetadata> = {
    BusinessPartner: {
        entitySet: 'A_BusinessPartner',
        keyField: 'BusinessPartner',
        odataService: '/sap/opu/odata/sap/API_BUSINESS_PARTNER',
        fields: ['BusinessPartner', 'BusinessPartnerFullName', 'BusinessPartnerCategory', 'Industry', 'Country']
    },
    Product: {
        entitySet: 'A_Product',
        keyField: 'Product',
        odataService: '/sap/opu/odata/sap/API_PRODUCT_SRV',
        fields: ['Product', 'ProductType', 'BaseUnit', 'ProductGroup', 'Division']
    },
    SalesOrder: {
        entitySet: 'A_SalesOrder',
        keyField: 'SalesOrder',
        odataService: '/sap/opu/odata/sap/API_SALES_ORDER_SRV',
        fields: ['SalesOrder', 'SalesOrderType', 'SoldToParty', 'TotalNetAmount', 'TransactionCurrency']
    },
    SalesOrderItem: {
        entitySet: 'A_SalesOrderItem',
        keyField: 'SalesOrderItem',
        odataService: '/sap/opu/odata/sap/API_SALES_ORDER_SRV',
        fields: ['SalesOrder', 'SalesOrderItem', 'Material', 'RequestedQuantity', 'NetAmount']
    },
    PurchaseOrder: {
        entitySet: 'A_PurchaseOrder',
        keyField: 'PurchaseOrder',
        odataService: '/sap/opu/odata/sap/API_PURCHASEORDER_PROCESS_SRV',
        fields: ['PurchaseOrder', 'PurchaseOrderType', 'Supplier', 'PurchasingOrganization']
    },
    PurchaseOrderItem: {
        entitySet: 'A_PurchaseOrderItem',
        keyField: 'PurchaseOrderItem',
        odataService: '/sap/opu/odata/sap/API_PURCHASEORDER_PROCESS_SRV',
        fields: ['PurchaseOrder', 'PurchaseOrderItem', 'Material', 'OrderQuantity', 'NetPriceAmount']
    },
    MaterialDocument: {
        entitySet: 'A_MaterialDocumentHeader',
        keyField: 'MaterialDocument',
        odataService: '/sap/opu/odata/sap/API_MATERIAL_DOCUMENT_SRV',
        fields: ['MaterialDocument', 'MaterialDocumentYear', 'DocumentDate', 'PostingDate']
    },
    CostCenter: {
        entitySet: 'A_CostCenter',
        keyField: 'CostCenter',
        odataService: '/sap/opu/odata/sap/API_COSTCENTER_SRV',
        fields: ['CostCenter', 'CostCenterName', 'CompanyCode', 'ControllingArea']
    },
    GLAccount: {
        entitySet: 'A_GLAccountInChartOfAccounts',
        keyField: 'GLAccount',
        odataService: '/sap/opu/odata/sap/API_GLACCOUNTINCHARTOFACCOUNTS_SRV',
        fields: ['ChartOfAccounts', 'GLAccount', 'GLAccountName', 'GLAccountType']
    }
};

// ═══════════════════════════════════════════════════════════════════════════════
// SAP HTTP CLIENT
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * SAP HTTP Client for OData operations
 */
export class SAPHttpClient {
    private config: SAPConfig;
    private accessToken: string | null = null;
    private tokenExpiry: number = 0;

    constructor(config: SAPConfig) {
        this.config = config;
    }

    /**
     * Get authentication headers
     */
    private async getAuthHeaders(): Promise<Record<string, string>> {
        const headers: Record<string, string> = {
            'Accept': 'application/json',
            'Content-Type': 'application/json'
        };

        switch (this.config.authentication.type) {
            case 'basic':
                const credentials = Buffer.from(
                    `${this.config.authentication.username}:${this.config.authentication.password}`
                ).toString('base64');
                headers['Authorization'] = `Basic ${credentials}`;
                break;

            case 'oauth':
                await this.ensureValidToken();
                headers['Authorization'] = `Bearer ${this.accessToken}`;
                break;

            case 'apikey':
                headers['APIKey'] = this.config.authentication.apiKey || '';
                break;

            case 'destination':
                // In SAP BTP, destination handling is automatic
                // For now, just proceed without auth header
                break;
        }

        return headers;
    }

    /**
     * Ensure we have a valid OAuth token
     */
    private async ensureValidToken(): Promise<void> {
        if (this.accessToken && Date.now() < this.tokenExpiry - 60000) {
            return; // Token still valid
        }

        if (!this.config.authentication.tokenUrl) {
            throw new Error('OAuth token URL not configured');
        }

        const response = await fetch(this.config.authentication.tokenUrl, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded'
            },
            body: new URLSearchParams({
                grant_type: 'client_credentials',
                client_id: this.config.authentication.clientId || '',
                client_secret: this.config.authentication.clientSecret || ''
            })
        });

        if (!response.ok) {
            throw new Error(`OAuth token request failed: ${response.status}`);
        }

        const tokenData = await response.json();
        this.accessToken = tokenData.access_token;
        this.tokenExpiry = Date.now() + (tokenData.expires_in * 1000);
    }

    /**
     * Execute OData GET request
     */
    async get<T>(entitySet: string, options?: {
        filter?: string;
        select?: string[];
        top?: number;
        skip?: number;
        orderBy?: string;
    }): Promise<T[]> {
        const headers = await this.getAuthHeaders();

        // Build URL with query params
        let url = `${this.config.baseUrl}${entitySet}`;
        const params = new URLSearchParams();

        if (options?.filter) {
            params.append('$filter', options.filter);
        }
        if (options?.select && options.select.length > 0) {
            params.append('$select', options.select.join(','));
        }
        if (options?.top) {
            params.append('$top', options.top.toString());
        }
        if (options?.skip) {
            params.append('$skip', options.skip.toString());
        }
        if (options?.orderBy) {
            params.append('$orderby', options.orderBy);
        }

        const queryString = params.toString();
        if (queryString) {
            url += `?${queryString}`;
        }

        const response = await this.executeWithRetry(async () => {
            const res = await fetch(url, {
                method: 'GET',
                headers
            });

            if (!res.ok) {
                throw new Error(`SAP API request failed: ${res.status} ${res.statusText}`);
            }

            return res;
        });

        const data = await response.json();

        // Handle OData v2 vs v4 response format
        if (data.d?.results) {
            return data.d.results; // OData v2
        } else if (data.value) {
            return data.value; // OData v4
        } else if (data.d) {
            return [data.d]; // Single entity
        }

        return [];
    }

    /**
     * Execute OData POST request (create)
     */
    async post<T>(entitySet: string, entity: Record<string, any>): Promise<T> {
        const headers = await this.getAuthHeaders();
        headers['Content-Type'] = 'application/json';

        const response = await this.executeWithRetry(async () => {
            const res = await fetch(`${this.config.baseUrl}${entitySet}`, {
                method: 'POST',
                headers,
                body: JSON.stringify(entity)
            });

            if (!res.ok) {
                throw new Error(`SAP API create failed: ${res.status} ${res.statusText}`);
            }

            return res;
        });

        const data = await response.json();
        return data.d || data;
    }

    /**
     * Execute OData PATCH request (update)
     */
    async patch(entitySet: string, key: string, updates: Record<string, any>): Promise<void> {
        const headers = await this.getAuthHeaders();
        headers['Content-Type'] = 'application/json';
        headers['If-Match'] = '*'; // Optimistic locking

        await this.executeWithRetry(async () => {
            const res = await fetch(`${this.config.baseUrl}${entitySet}('${key}')`, {
                method: 'PATCH',
                headers,
                body: JSON.stringify(updates)
            });

            if (!res.ok) {
                throw new Error(`SAP API update failed: ${res.status} ${res.statusText}`);
            }

            return res;
        });
    }

    /**
     * Execute request with retry logic
     */
    private async executeWithRetry<T>(fn: () => Promise<T>): Promise<T> {
        const maxAttempts = this.config.retryAttempts || 3;
        const retryDelay = this.config.retryDelay || 1000;

        let lastError: Error | null = null;

        for (let attempt = 1; attempt <= maxAttempts; attempt++) {
            try {
                return await fn();
            } catch (error) {
                lastError = error as Error;

                if (attempt < maxAttempts) {
                    // Exponential backoff
                    await new Promise(resolve =>
                        setTimeout(resolve, retryDelay * Math.pow(2, attempt - 1))
                    );
                }
            }
        }

        throw lastError;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// SAP INTEGRATION ADAPTER
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * SAP Integration Adapter
 * Connects KAIRON to SAP S/4HANA systems via OData APIs
 */
export class SAPIntegrationAdapter extends IntegrationAdapter {
    private sapConfig: SAPConfig;
    private httpClient: SAPHttpClient;
    private syncStats: Map<SAPEntityType, { synced: number; errors: number }>;

    constructor(
        nodeId: string,
        node: HardenedKaironNode,
        config: SAPConfig
    ) {
        super(nodeId, node, config);
        this.sapConfig = config;
        this.httpClient = new SAPHttpClient(config);
        this.syncStats = new Map();
    }

    /**
     * Perform full synchronization
     */
    async sync(): Promise<SyncResult> {
        const startTime = Date.now();
        let totalRecordsSynced = 0;
        let totalErrors = 0;

        // Reset sync stats
        this.syncStats.clear();

        try {
            // Sync each configured entity type
            for (const entityType of this.sapConfig.entities) {
                const result = await this.syncEntity(entityType);
                totalRecordsSynced += result.synced;
                totalErrors += result.errors;
                this.syncStats.set(entityType, result);
            }

            this.lastSync = Date.now();

            return {
                success: totalErrors === 0,
                recordsSynced: totalRecordsSynced,
                errors: totalErrors,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        } catch (error) {
            console.error(`SAP sync error for ${this.nodeId}:`, error);

            return {
                success: false,
                recordsSynced: totalRecordsSynced,
                errors: totalErrors + 1,
                duration: Date.now() - startTime,
                lastSync: this.lastSync
            };
        }
    }

    /**
     * Sync a specific entity type
     */
    private async syncEntity(entityType: SAPEntityType): Promise<{ synced: number; errors: number }> {
        const metadata = SAP_ENTITY_METADATA[entityType];
        let synced = 0;
        let errors = 0;

        try {
            if (this.config.syncDirection === 'inbound' || this.config.syncDirection === 'bidirectional') {
                // Fetch from SAP
                const sapData = await this.fetchFromSAP(entityType);

                // Store in KAIRON
                for (const record of sapData) {
                    try {
                        const key = record[metadata.keyField];
                        const kaironKey = `sap:${entityType.toLowerCase()}:${key}`;
                        const value = this.convertToKaironValue(record);

                        await this.node.set(kaironKey, value);
                        synced++;
                    } catch (err) {
                        console.error(`Error syncing ${entityType} record:`, err);
                        errors++;
                    }
                }
            }

            if (this.config.syncDirection === 'outbound' || this.config.syncDirection === 'bidirectional') {
                // Fetch KAIRON changes and push to SAP
                const kaironPrefix = `sap:${entityType.toLowerCase()}:`;
                const kaironData = this.node.getBaseNode().query(kaironPrefix);

                for (const [key, value] of kaironData.entries()) {
                    try {
                        const sapKey = key.replace(kaironPrefix, '');
                        const sapData = this.convertFromKaironValue(value);

                        // Update in SAP
                        await this.pushToSAP(entityType, sapKey, sapData);
                        synced++;
                    } catch (err) {
                        console.error(`Error pushing ${entityType} to SAP:`, err);
                        errors++;
                    }
                }
            }
        } catch (error) {
            console.error(`Failed to sync entity ${entityType}:`, error);
            errors++;
        }

        return { synced, errors };
    }

    /**
     * Fetch data from SAP
     */
    private async fetchFromSAP(entityType: SAPEntityType): Promise<Record<string, any>[]> {
        const metadata = SAP_ENTITY_METADATA[entityType];
        const batchSize = this.sapConfig.batchSize || 100;

        const entitySetPath = `${metadata.odataService}/${metadata.entitySet}`;

        return await this.httpClient.get(entitySetPath, {
            select: metadata.fields,
            top: batchSize
        });
    }

    /**
     * Push data to SAP
     */
    private async pushToSAP(
        entityType: SAPEntityType,
        key: string,
        data: Record<string, any>
    ): Promise<void> {
        const metadata = SAP_ENTITY_METADATA[entityType];
        const entitySetPath = `${metadata.odataService}/${metadata.entitySet}`;

        await this.httpClient.patch(entitySetPath, key, data);
    }

    /**
     * Convert SAP record to KAIRON Value
     */
    private convertToKaironValue(record: Record<string, any>): Value {
        const mapped: Record<string, Value> = {};

        for (const [key, value] of Object.entries(record)) {
            // Skip OData metadata fields
            if (key.startsWith('__') || key.startsWith('@')) {
                continue;
            }

            mapped[key] = this.convertValue(value);
        }

        return V.map(mapped);
    }

    /**
     * Convert KAIRON Value to SAP record format
     */
    private convertFromKaironValue(value: Value): Record<string, any> {
        if (value.type !== 'map') {
            throw new Error('Expected map value for SAP entity');
        }

        const result: Record<string, any> = {};

        for (const [key, val] of value.entries) {
            result[key] = this.convertFromValue(val);
        }

        return result;
    }

    /**
     * Get sync statistics
     */
    getSyncStats(): Map<SAPEntityType, { synced: number; errors: number }> {
        return new Map(this.syncStats);
    }

    /**
     * Test SAP connection
     */
    async testConnection(): Promise<{ success: boolean; message: string }> {
        try {
            // Try to fetch a single Business Partner as connection test
            const testPath = '/sap/opu/odata/sap/API_BUSINESS_PARTNER/A_BusinessPartner';
            const result = await this.httpClient.get(testPath, { top: 1 });

            return {
                success: true,
                message: `Connected successfully. Found ${result.length} test record(s).`
            };
        } catch (error) {
            return {
                success: false,
                message: `Connection failed: ${(error as Error).message}`
            };
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// SAP SANDBOX ADAPTER (for development/testing)
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * SAP API Business Hub Sandbox configuration
 * Uses free sandbox endpoints for development
 */
export function createSAPSandboxConfig(apiKey: string, entities: SAPEntityType[] = ['BusinessPartner']): SAPConfig {
    return {
        type: 'erp',
        syncDirection: 'inbound',
        system: 'SANDBOX',
        baseUrl: 'https://sandbox.api.sap.com',
        authentication: {
            type: 'apikey',
            apiKey
        },
        entities,
        batchSize: 50,
        retryAttempts: 3,
        retryDelay: 1000,
        odataVersion: 'v2'
    };
}

/**
 * SAP S/4HANA Cloud configuration
 */
export function createS4HANACloudConfig(
    baseUrl: string,
    clientId: string,
    clientSecret: string,
    tokenUrl: string,
    entities: SAPEntityType[]
): SAPConfig {
    return {
        type: 'erp',
        syncDirection: 'bidirectional',
        system: 'S4HANA_CLOUD',
        baseUrl,
        authentication: {
            type: 'oauth',
            clientId,
            clientSecret,
            tokenUrl
        },
        entities,
        batchSize: 100,
        retryAttempts: 3,
        retryDelay: 1000,
        odataVersion: 'v4'
    };
}

/**
 * SAP S/4HANA On-Premise configuration
 */
export function createS4HANAOnPremConfig(
    baseUrl: string,
    username: string,
    password: string,
    entities: SAPEntityType[]
): SAPConfig {
    return {
        type: 'erp',
        syncDirection: 'bidirectional',
        system: 'S4HANA_ONPREM',
        baseUrl,
        authentication: {
            type: 'basic',
            username,
            password
        },
        entities,
        batchSize: 100,
        retryAttempts: 3,
        retryDelay: 1000,
        odataVersion: 'v2'
    };
}


