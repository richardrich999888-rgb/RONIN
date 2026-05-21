/**
 * KAIRON Platform - Index Manager
 * Advanced indexing system for fast queries
 */

import { Value } from '@kairon/core';
import { BTreeIndex } from './btree_index';
import { LSMIndex } from './lsm_index';
import { FullTextIndex } from './fulltext_index';
import { VectorIndex } from './vector_index';

export type IndexType = 'btree' | 'hash' | 'lsm' | 'fulltext' | 'vector';

export interface Index {
    id: string;
    collection: string;
    field: string;
    type: IndexType;
    createdAt: number;
}

export interface Query {
    collection: string;
    filter?: any;
    sort?: { field: string; direction: 'asc' | 'desc' }[];
    limit?: number;
    offset?: number;
}

export class IndexManager {
    private indexes: Map<string, Index> = new Map();
    private indexInstances: Map<string, BTreeIndex | LSMIndex | FullTextIndex | VectorIndex> = new Map();

    /**
     * Create index
     */
    async createIndex(
        collection: string,
        field: string,
        type: IndexType = 'btree'
    ): Promise<Index> {
        const id = `idx_${collection}_${field}_${Date.now()}`;
        
        const index: Index = {
            id,
            collection,
            field,
            type,
            createdAt: Date.now(),
        };

        // Create index instance based on type
        let indexInstance: BTreeIndex | LSMIndex | FullTextIndex | VectorIndex;
        
        switch (type) {
            case 'btree':
                indexInstance = new BTreeIndex(id, field);
                break;
            case 'lsm':
                indexInstance = new LSMIndex(id, field);
                break;
            case 'fulltext':
                indexInstance = new FullTextIndex(id, field);
                break;
            case 'vector':
                indexInstance = new VectorIndex(id, field);
                break;
            default:
                throw new Error(`Unsupported index type: ${type}`);
        }

        this.indexes.set(id, index);
        this.indexInstances.set(id, indexInstance);

        return index;
    }

    /**
     * Drop index
     */
    async dropIndex(indexId: string): Promise<void> {
        const index = this.indexes.get(indexId);
        if (!index) {
            throw new Error(`Index ${indexId} not found`);
        }

        this.indexes.delete(indexId);
        this.indexInstances.delete(indexId);
    }

    /**
     * Query using index
     */
    async queryIndex(indexId: string, query: Query): Promise<any[]> {
        const indexInstance = this.indexInstances.get(indexId);
        if (!indexInstance) {
            throw new Error(`Index ${indexId} not found`);
        }

        return indexInstance.query(query);
    }

    /**
     * Update index with operations
     */
    async updateIndex(indexId: string, operations: Array<{ type: string; key: string; value?: Value }>): Promise<void> {
        const indexInstance = this.indexInstances.get(indexId);
        if (!indexInstance) {
            throw new Error(`Index ${indexId} not found`);
        }

        for (const op of operations) {
            if (op.type === 'set' || op.type === 'merge') {
                await indexInstance.insert(op.key, op.value!);
            } else if (op.type === 'delete') {
                await indexInstance.delete(op.key);
            }
        }
    }

    /**
     * Get index by ID
     */
    getIndex(indexId: string): Index | null {
        return this.indexes.get(indexId) || null;
    }

    /**
     * List indexes for collection
     */
    listIndexes(collection: string): Index[] {
        return Array.from(this.indexes.values())
            .filter(idx => idx.collection === collection);
    }

    /**
     * Get best index for query
     */
    getBestIndex(collection: string, field: string): Index | null {
        const indexes = this.listIndexes(collection);
        return indexes.find(idx => idx.field === field) || null;
    }
}





















