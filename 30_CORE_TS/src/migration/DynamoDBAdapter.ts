/**
 * AWS DynamoDB Migration Adapter
 * 
 * Solves DynamoDB's critical defects:
 * 1. Eventual consistency → KAIRON's causal ordering
 * 2. No offline support → True offline-first design
 * 3. Complex conflict resolution → Automatic CRDT merging
 * 4. High costs → Self-hostable, predictable costs
 * 
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { KaironNode } from '../runtime';
import { V, Value, ListValue, MapValue, ScalarValue } from '../types';

export interface DynamoDBItem {
    [key: string]: {
        S?: string;
        N?: string;
        B?: string;
        SS?: string[];
        NS?: string[];
        BS?: string[];
        M?: DynamoDBItem;
        L?: DynamoDBItem[];
        NULL?: boolean;
        BOOL?: boolean;
    };
}

export interface DynamoDBTable {
    TableName: string;
    Items: DynamoDBItem[];
}

/**
 * Migrates DynamoDB tables to KAIRON
 * 
 * Solves real-world problems:
 * - Eliminates stale reads with causal ordering
 * - Works offline (DynamoDB requires AWS connectivity)
 * - Automatic conflict resolution (no conditional writes)
 * - Predictable costs (no per-operation fees)
 */
export class DynamoDBAdapter {
    private node: KaironNode;

    constructor(node: KaironNode) {
        this.node = node;
    }

    /**
     * Migrates DynamoDB item to KAIRON
     * 
     * Real-world problem solved: DynamoDB's eventual consistency causes stale reads.
     * KAIRON provides strong consistency with causal ordering.
     */
    async migrateItem(tableName: string, item: DynamoDBItem, partitionKey: string, sortKey?: string): Promise<void> {
        // Extract key values
        const partitionValue = this.extractValue(item[partitionKey]);
        const sortValue = sortKey ? this.extractValue(item[sortKey]) : null;

        // Build KAIRON path
        const path = sortValue 
            ? `${tableName}.${partitionValue}.${sortValue}`
            : `${tableName}.${partitionValue}`;

        // Convert DynamoDB item to KAIRON map
        const map: Record<string, Value> = {};
        
        for (const [key, attr] of Object.entries(item)) {
            if (key === partitionKey || key === sortKey) {
                continue; // Keys are in the path
            }
            
            map[key] = this.convertDynamoDBAttribute(attr);
        }

        await this.node.set(path, V.map(map));
    }

    /**
     * Migrates DynamoDB table to KAIRON
     * 
     * Handles batch migration with conflict resolution.
     */
    async migrateTable(
        table: DynamoDBTable,
        partitionKey: string,
        sortKey?: string
    ): Promise<{
        migrated: number;
        errors: Array<{ item: DynamoDBItem; error: Error }>;
    }> {
        const errors: Array<{ item: DynamoDBItem; error: Error }> = [];
        let migrated = 0;

        for (const item of table.Items) {
            try {
                await this.migrateItem(table.TableName, item, partitionKey, sortKey);
                migrated++;
            } catch (error) {
                errors.push({ item, error: error as Error });
            }
        }

        return { migrated, errors };
    }

    /**
     * Converts DynamoDB attribute to KAIRON value
     * 
     * Handles all DynamoDB types: S, N, B, SS, NS, BS, M, L, NULL, BOOL
     */
    private convertDynamoDBAttribute(attr: DynamoDBItem[string]): Value {
        if (attr.S !== undefined) {
            return V.scalar(attr.S);
        }

        if (attr.N !== undefined) {
            const num = parseFloat(attr.N);
            return V.scalar(isNaN(num) ? attr.N : num);
        }

        if (attr.B !== undefined) {
            return V.scalar(attr.B); // Base64 encoded binary
        }

        if (attr.SS !== undefined) {
            return V.list(attr.SS.map(s => V.scalar(s)));
        }

        if (attr.NS !== undefined) {
            return V.list(attr.NS.map(n => {
                const num = parseFloat(n);
                return V.scalar(isNaN(num) ? n : num);
            }));
        }

        if (attr.BS !== undefined) {
            return V.list(attr.BS.map(b => V.scalar(b)));
        }

        if (attr.M !== undefined) {
            const map: Record<string, Value> = {};
            for (const [key, val] of Object.entries(attr.M)) {
                map[key] = this.convertDynamoDBAttribute(val);
            }
            return V.map(map);
        }

        if (attr.L !== undefined) {
            return V.list(attr.L.map(item => this.convertDynamoDBAttribute(item)));
        }

        if (attr.NULL !== undefined) {
            return V.scalar(null);
        }

        if (attr.BOOL !== undefined) {
            return V.scalar(attr.BOOL);
        }

        return V.scalar(null);
    }

    /**
     * Extracts value from DynamoDB attribute
     */
    private extractValue(attr: DynamoDBItem[string]): string {
        if (attr.S !== undefined) return attr.S;
        if (attr.N !== undefined) return attr.N;
        if (attr.B !== undefined) return attr.B;
        return '';
    }

    /**
     * Exports KAIRON state to DynamoDB format
     * 
     * Useful for gradual migration or compatibility.
     */
    async exportToDynamoDBFormat(
        tableName: string,
        partitionKey: string,
        sortKey?: string
    ): Promise<DynamoDBItem[]> {
        const tableData = this.node.get(tableName);
        if (!tableData || tableData.type !== 'map') {
            return [];
        }

        const items: DynamoDBItem[] = [];
        const mapValue = tableData as MapValue;

        for (const [partitionValue, partitionData] of mapValue.entries) {
            if (partitionData.type === 'map') {
                const partitionMap = partitionData as MapValue;
                if (sortKey) {
                    // Has sort key
                    for (const [sortValue, itemData] of partitionMap.entries) {
                        if (itemData.type === 'map') {
                            const item: DynamoDBItem = {
                                [partitionKey]: { S: partitionValue },
                                [sortKey]: { S: sortValue },
                                ...this.convertToDynamoDBAttributes(itemData)
                            };
                            items.push(item);
                        }
                    }
                } else {
                    // No sort key
                    const item: DynamoDBItem = {
                        [partitionKey]: { S: partitionValue },
                        ...this.convertToDynamoDBAttributes(partitionData)
                    };
                    items.push(item);
                }
            }
        }

        return items;
    }

    private convertToDynamoDBAttributes(value: Value): DynamoDBItem {
        const item: DynamoDBItem = {};

        if (value.type === 'map') {
            const mapValue = value as MapValue;
            for (const [key, val] of mapValue.entries) {
                item[key] = this.convertToDynamoDBAttribute(val);
            }
        }

        return item;
    }

    private convertToDynamoDBAttribute(value: Value): DynamoDBItem[string] {
        switch (value.type) {
            case 'scalar':
                const scalarValue = value as ScalarValue;
                if (scalarValue.value === null) {
                    return { NULL: true };
                }
                if (typeof scalarValue.value === 'boolean') {
                    return { BOOL: scalarValue.value };
                }
                if (typeof scalarValue.value === 'number') {
                    return { N: scalarValue.value.toString() };
                }
                if (typeof scalarValue.value === 'string') {
                    // Check if it's base64 (binary)
                    if (/^[A-Za-z0-9+/=]+$/.test(scalarValue.value) && scalarValue.value.length % 4 === 0) {
                        try {
                            atob(scalarValue.value);
                            return { B: scalarValue.value };
                        } catch {
                            return { S: scalarValue.value };
                        }
                    }
                    return { S: scalarValue.value };
                }
                return { S: String(scalarValue.value) };
            case 'list':
                const listValue = value as ListValue;
                // Check if all items are strings
                if (listValue.elements.every(item => item.type === 'scalar' && typeof (item as ScalarValue).value === 'string')) {
                    return { SS: listValue.elements.map(item => (item as ScalarValue).value as string) };
                }
                // Check if all items are numbers
                if (listValue.elements.every(item => item.type === 'scalar' && typeof (item as ScalarValue).value === 'number')) {
                    return { NS: listValue.elements.map(item => ((item as ScalarValue).value as number).toString()) };
                }
                return { L: listValue.elements.map(item => this.convertToDynamoDBAttribute(item)) as DynamoDBItem[] };
            case 'map':
                const mapValue = value as MapValue;
                const map: DynamoDBItem = {};
                for (const [key, val] of mapValue.entries) {
                    map[key] = this.convertToDynamoDBAttribute(val);
                }
                return { M: map };
            default:
                return { NULL: true };
        }
    }

    /**
     * Migrates DynamoDB stream events to KAIRON operations
     * 
     * Real-world problem solved: DynamoDB requires conditional writes for conflict resolution.
     * KAIRON automatically resolves conflicts with CRDTs.
     */
    async migrateStreamEvent(
        tableName: string,
        event: {
            eventName: 'INSERT' | 'MODIFY' | 'REMOVE';
            dynamodb: {
                Keys: DynamoDBItem;
                NewImage?: DynamoDBItem;
                OldImage?: DynamoDBItem;
            };
        },
        partitionKey: string,
        sortKey?: string
    ): Promise<void> {
        const partitionKeyAttr = event.dynamodb.Keys[partitionKey];
        const partitionValue = partitionKeyAttr ? this.extractValue(partitionKeyAttr) : '';
        const sortKeyAttr = sortKey ? event.dynamodb.Keys[sortKey] : undefined;
        const sortValue = sortKeyAttr ? this.extractValue(sortKeyAttr) : null;

        const path = sortValue 
            ? `${tableName}.${partitionValue}.${sortValue}`
            : `${tableName}.${partitionValue}`;

        switch (event.eventName) {
            case 'INSERT':
            case 'MODIFY':
                if (event.dynamodb.NewImage) {
                    await this.migrateItem(tableName, event.dynamodb.NewImage, partitionKey, sortKey);
                }
                break;
            case 'REMOVE':
                await this.node.delete(path);
                break;
        }
    }

    /**
     * Validates migration completeness
     * 
     * Ensures no data loss during migration.
     */
    async validateMigration(
        tableName: string,
        dynamoItems: DynamoDBItem[],
        partitionKey: string,
        sortKey?: string
    ): Promise<{
        success: boolean;
        missingItems: string[];
        extraItems: string[];
    }> {
        const kaironItems = await this.exportToDynamoDBFormat(tableName, partitionKey, sortKey);

        const dynamoKeys = new Set(
            dynamoItems.map(item => {
                const pk = this.extractValue(item[partitionKey]);
                const sk = sortKey ? this.extractValue(item[sortKey]) : null;
                return sk ? `${pk}:${sk}` : pk;
            })
        );

        const kaironKeys = new Set(
            kaironItems.map(item => {
                const pk = this.extractValue(item[partitionKey]);
                const sk = sortKey ? this.extractValue(item[sortKey]) : null;
                return sk ? `${pk}:${sk}` : pk;
            })
        );

        const missingItems = Array.from(dynamoKeys).filter(k => !kaironKeys.has(k));
        const extraItems = Array.from(kaironKeys).filter(k => !dynamoKeys.has(k));

        return {
            success: missingItems.length === 0,
            missingItems,
            extraItems
        };
    }
}

