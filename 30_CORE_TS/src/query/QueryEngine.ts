/**
 * KAIRON - Query Engine
 * Advanced querying with indexing support
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value } from '../types';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface FilterExpression {
    key?: string;
    keys?: string[];
    prefix?: string;
    op?: 'eq' | 'ne' | 'gt' | 'gte' | 'lt' | 'lte' | 'contains' | 'regex';
    value?: any;
    and?: FilterExpression[];
    or?: FilterExpression[];
}

export interface SortExpression {
    key: string;
    order: 'asc' | 'desc';
}

export interface QueryOptions {
    sort?: SortExpression[];
    limit?: number;
    offset?: number;
}

export interface Index {
    name: string;
    keyPattern: string;
    type: 'btree' | 'hash' | 'fulltext' | 'vector';
    query(filter: FilterExpression, options?: QueryOptions): Promise<Value[]>;
}

// ═══════════════════════════════════════════════════════════════════════════════
// B-TREE INDEX
// ═══════════════════════════════════════════════════════════════════════════════

class BTreeIndex implements Index {
    name: string;
    keyPattern: string;
    type: 'btree' = 'btree';
    private data: Map<string, Value[]> = new Map();

    constructor(name: string, keyPattern: string) {
        this.name = name;
        this.keyPattern = keyPattern;
    }

    add(key: string, value: Value): void {
        if (!key.startsWith(this.keyPattern)) {
            return;
        }

        const existing = this.data.get(key) || [];
        existing.push(value);
        this.data.set(key, existing);
    }

    remove(key: string): void {
        this.data.delete(key);
    }

    async query(filter: FilterExpression, options?: QueryOptions): Promise<Value[]> {
        let results: Value[] = [];

        // Extract matching keys
        if (filter.prefix) {
            for (const [key, values] of this.data) {
                if (key.startsWith(filter.prefix)) {
                    results.push(...values);
                }
            }
        } else if (filter.key) {
            const values = this.data.get(filter.key);
            if (values) {
                results.push(...values);
            }
        } else if (filter.keys) {
            for (const key of filter.keys) {
                const values = this.data.get(key);
                if (values) {
                    results.push(...values);
                }
            }
        } else {
            // All values
            for (const values of this.data.values()) {
                results.push(...values);
            }
        }

        // Apply sorting
        if (options?.sort) {
            for (const sort of options.sort) {
                results.sort((a, b) => {
                    const aVal = this.extractValue(a, sort.key);
                    const bVal = this.extractValue(b, sort.key);
                    const cmp = this.compare(aVal, bVal);
                    return sort.order === 'asc' ? cmp : -cmp;
                });
            }
        }

        // Apply limit and offset
        if (options?.offset) {
            results = results.slice(options.offset);
        }
        if (options?.limit) {
            results = results.slice(0, options.limit);
        }

        return results;
    }

    private extractValue(value: Value, key: string): any {
        if (value.type === 'map' && value.entries) {
            const map = value.entries;
            const val = map.get(key);
            return val ? this.getValueValue(val) : null;
        }
        return null;
    }

    private getValueValue(value: Value): any {
        if (value.type === 'scalar') {
            return value.value;
        }
        return null;
    }

    private compare(a: any, b: any): number {
        if (a === b) return 0;
        if (a === null || a === undefined) return -1;
        if (b === null || b === undefined) return 1;
        if (typeof a === 'number' && typeof b === 'number') {
            return a - b;
        }
        return String(a).localeCompare(String(b));
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// HASH INDEX
// ═══════════════════════════════════════════════════════════════════════════════

class HashIndex implements Index {
    name: string;
    keyPattern: string;
    type: 'hash' = 'hash';
    private data: Map<string, Value> = new Map();

    constructor(name: string, keyPattern: string) {
        this.name = name;
        this.keyPattern = keyPattern;
    }

    add(key: string, value: Value): void {
        if (key.startsWith(this.keyPattern)) {
            this.data.set(key, value);
        }
    }

    remove(key: string): void {
        this.data.delete(key);
    }

    async query(filter: FilterExpression, options?: QueryOptions): Promise<Value[]> {
        const results: Value[] = [];

        if (filter.key) {
            const value = this.data.get(filter.key);
            if (value) {
                results.push(value);
            }
        } else if (filter.keys) {
            for (const key of filter.keys) {
                const value = this.data.get(key);
                if (value) {
                    results.push(value);
                }
            }
        }

        return results;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// QUERY ENGINE
// ═══════════════════════════════════════════════════════════════════════════════

export class QueryEngine {
    private indexes: Map<string, Index> = new Map();
    private dataSource: () => Promise<Map<string, Value>>;

    constructor(dataSource: () => Promise<Map<string, Value>>) {
        this.dataSource = dataSource;
    }

    /**
     * Create an index
     */
    createIndex(
        name: string,
        keyPattern: string,
        type: 'btree' | 'hash' | 'fulltext' | 'vector'
    ): void {
        let index: Index;

        switch (type) {
            case 'btree':
                index = new BTreeIndex(name, keyPattern);
                break;

            case 'hash':
                index = new HashIndex(name, keyPattern);
                break;

            case 'fulltext':
            case 'vector':
                throw new Error(`${type} index is not yet implemented`);

            default:
                throw new Error(`Unknown index type: ${type}`);
        }

        this.indexes.set(name, index);
    }

    /**
     * Update index with new data
     */
    updateIndex(key: string, value: Value): void {
        for (const index of this.indexes.values()) {
            if (key.startsWith(index.keyPattern)) {
                if (index.type === 'btree') {
                    (index as BTreeIndex).add(key, value);
                } else if (index.type === 'hash') {
                    (index as HashIndex).add(key, value);
                }
            }
        }
    }

    /**
     * Remove from index
     */
    removeFromIndex(key: string): void {
        for (const index of this.indexes.values()) {
            if (key.startsWith(index.keyPattern)) {
                if (index.type === 'btree') {
                    (index as BTreeIndex).remove(key);
                } else if (index.type === 'hash') {
                    (index as HashIndex).remove(key);
                }
            }
        }
    }

    /**
     * Select best index for query
     */
    private selectIndex(filter: FilterExpression): Index | null {
        // Simple heuristic: use first matching index
        if (filter.prefix) {
            for (const index of this.indexes.values()) {
                if (filter.prefix.startsWith(index.keyPattern)) {
                    return index;
                }
            }
        }

        if (filter.key) {
            for (const index of this.indexes.values()) {
                if (filter.key.startsWith(index.keyPattern)) {
                    return index;
                }
            }
        }

        return null;
    }

    /**
     * Execute query
     */
    async query(filter: FilterExpression, options?: QueryOptions): Promise<Value[]> {
        // Try to use index
        const index = this.selectIndex(filter);
        if (index) {
            return index.query(filter, options);
        }

        // Fallback to full scan
        return this.fullScan(filter, options);
    }

    /**
     * Full scan (fallback when no index)
     */
    private async fullScan(filter: FilterExpression, options?: QueryOptions): Promise<Value[]> {
        const data = await this.dataSource();
        const results: Value[] = [];

        for (const [key, value] of data) {
            if (this.matchesFilter(key, value, filter)) {
                results.push(value);
            }
        }

        // Apply sorting
        if (options?.sort) {
            for (const sort of options.sort) {
                results.sort((a, b) => {
                    const aVal = this.extractValue(a, sort.key);
                    const bVal = this.extractValue(b, sort.key);
                    const cmp = this.compare(aVal, bVal);
                    return sort.order === 'asc' ? cmp : -cmp;
                });
            }
        }

        // Apply limit and offset
        if (options?.offset) {
            results.splice(0, options.offset);
        }
        if (options?.limit) {
            results.splice(options.limit);
        }

        return results;
    }

    /**
     * Check if key/value matches filter
     */
    private matchesFilter(key: string, value: Value, filter: FilterExpression): boolean {
        // Prefix match
        if (filter.prefix && !key.startsWith(filter.prefix)) {
            return false;
        }

        // Key match
        if (filter.key && key !== filter.key) {
            return false;
        }

        // Complex filters would go here
        // For now, basic prefix/key matching

        return true;
    }

    /**
     * Extract value from Value object by key
     */
    private extractValue(value: Value, key: string): any {
        if (value.type === 'map' && value.entries) {
            const map = value.entries;
            const val = map.get(key);
            if (val && val.type === 'scalar') {
                return val.value;
            }
        }
        return null;
    }

    /**
     * Compare two values
     */
    private compare(a: any, b: any): number {
        if (a === b) return 0;
        if (a === null || a === undefined) return -1;
        if (b === null || b === undefined) return 1;
        if (typeof a === 'number' && typeof b === 'number') {
            return a - b;
        }
        return String(a).localeCompare(String(b));
    }

    /**
     * Aggregate values
     */
    async aggregate(
        keys: string[],
        operation: 'sum' | 'avg' | 'count' | 'max' | 'min'
    ): Promise<Value> {
        const data = await this.dataSource();
        const values: number[] = [];

        for (const key of keys) {
            const value = data.get(key);
            if (value && value.type === 'scalar') {
                const num = Number(value.value);
                if (!isNaN(num)) {
                    values.push(num);
                }
            }
        }

        let result: number;

        switch (operation) {
            case 'sum':
                result = values.reduce((a, b) => a + b, 0);
                break;

            case 'avg':
                result = values.length > 0
                    ? values.reduce((a, b) => a + b, 0) / values.length
                    : 0;
                break;

            case 'count':
                result = values.length;
                break;

            case 'max':
                result = values.length > 0 ? Math.max(...values) : 0;
                break;

            case 'min':
                result = values.length > 0 ? Math.min(...values) : 0;
                break;

            default:
                throw new Error(`Unknown aggregation operation: ${operation}`);
        }

        return {
            type: 'scalar',
            value: result
        };
    }
}




















