/**
 * KAIRON Platform - LSM-Tree Index
 * Log-Structured Merge Tree for write-heavy workloads
 */

import { Value } from '@kairon/core';

interface LSMMemTable {
    data: Map<string, any[]>;
    size: number;
}

export class LSMIndex {
    private memTable: LSMMemTable;
    private sstables: Array<Map<string, any[]>> = [];
    private field: string;
    private maxMemTableSize: number = 1000;

    constructor(id: string, field: string) {
        this.field = field;
        this.memTable = {
            data: new Map(),
            size: 0,
        };
    }

    /**
     * Insert key-value pair
     */
    async insert(key: string, value: Value): Promise<void> {
        const docId = this.extractDocId(key);
        const fieldValue = this.extractFieldValue(value);

        // Add to memtable
        if (!this.memTable.data.has(fieldValue)) {
            this.memTable.data.set(fieldValue, []);
        }
        this.memTable.data.get(fieldValue)!.push(docId);
        this.memTable.size++;

        // Flush to SSTable if memtable is full
        if (this.memTable.size >= this.maxMemTableSize) {
            await this.flushMemTable();
        }
    }

    /**
     * Delete key
     */
    async delete(key: string): Promise<void> {
        const fieldValue = this.extractFieldValueFromKey(key);
        // Mark as deleted in memtable
        this.memTable.data.delete(fieldValue);
    }

    /**
     * Query index
     */
    async query(query: any): Promise<any[]> {
        const results: any[] = [];
        const seen = new Set<string>();

        // Search memtable first
        if (query.filter?.eq) {
            const value = query.filter.eq;
            const docIds = this.memTable.data.get(value) || [];
            docIds.forEach(id => {
                if (!seen.has(id)) {
                    results.push(id);
                    seen.add(id);
                }
            });
        }

        // Search SSTables
        for (const sstable of this.sstables) {
            if (query.filter?.eq) {
                const value = query.filter.eq;
                const docIds = sstable.get(value) || [];
                docIds.forEach(id => {
                    if (!seen.has(id)) {
                        results.push(id);
                        seen.add(id);
                    }
                });
            }
        }

        const offset = query.offset || 0;
        const limit = query.limit || 100;
        return results.slice(offset, offset + limit);
    }

    /**
     * Flush memtable to SSTable
     */
    private async flushMemTable(): Promise<void> {
        const sstable = new Map(this.memTable.data);
        this.sstables.push(sstable);
        this.memTable.data.clear();
        this.memTable.size = 0;

        // Compact SSTables if too many
        if (this.sstables.length > 10) {
            await this.compact();
        }
    }

    /**
     * Compact SSTables
     */
    private async compact(): Promise<void> {
        // Merge multiple SSTables into one
        const merged = new Map<string, any[]>();
        
        for (const sstable of this.sstables) {
            for (const [key, values] of sstable.entries()) {
                if (!merged.has(key)) {
                    merged.set(key, []);
                }
                merged.get(key)!.push(...values);
            }
        }

        this.sstables = [merged];
    }

    private extractDocId(key: string): string {
        const parts = key.split(':');
        return parts[1] || key;
    }

    private extractFieldValue(value: Value): string {
        if (value.type === 'scalar') {
            return String(value.value);
        }
        return JSON.stringify(value);
    }

    private extractFieldValueFromKey(key: string): string {
        const parts = key.split(':');
        return parts[2] || key;
    }
}





















