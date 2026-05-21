/**
 * KAIRON Platform - Indexing Tests
 * Comprehensive tests for indexing system
 */

import { IndexManager } from '../src/indexing/index_manager';
import { BTreeIndex } from '../src/indexing/btree_index';
import { FullTextIndex } from '../src/indexing/fulltext_index';
import { VectorIndex } from '../src/indexing/vector_index';
import { Value, HLC } from '@kairon/core';

describe('IndexManager', () => {
    let indexManager: IndexManager;

    beforeEach(() => {
        indexManager = new IndexManager();
    });

    describe('createIndex', () => {
        it('should create B-tree index', async () => {
            const index = await indexManager.createIndex('users', 'email', 'btree');

            expect(index).toBeDefined();
            expect(index.type).toBe('btree');
            expect(index.collection).toBe('users');
            expect(index.field).toBe('email');
        });

        it('should create full-text index', async () => {
            const index = await indexManager.createIndex('articles', 'content', 'fulltext');

            expect(index).toBeDefined();
            expect(index.type).toBe('fulltext');
        });

        it('should create vector index', async () => {
            const index = await indexManager.createIndex('embeddings', 'vector', 'vector');

            expect(index).toBeDefined();
            expect(index.type).toBe('vector');
        });
    });

    describe('queryIndex', () => {
        it('should query B-tree index', async () => {
            const index = await indexManager.createIndex('users', 'email', 'btree');

            // Insert test data
            await indexManager.updateIndex(index.id, [
                { type: 'set', key: 'users:1:email', value: { type: 'scalar', value: 'user1@test.com' } as Value },
                { type: 'set', key: 'users:2:email', value: { type: 'scalar', value: 'user2@test.com' } as Value },
            ]);

            const results = await indexManager.queryIndex(index.id, {
                collection: 'users',
                filter: { eq: 'user1@test.com' },
            });

            expect(results.length).toBeGreaterThan(0);
        });
    });
});

describe('BTreeIndex', () => {
    let index: BTreeIndex;

    beforeEach(() => {
        index = new BTreeIndex('test', 'email');
    });

    it('should insert and query values', async () => {
        await index.insert('users:1:email', { type: 'scalar', value: 'user1@test.com' } as Value);
        await index.insert('users:2:email', { type: 'scalar', value: 'user2@test.com' } as Value);

        const results = await index.query({
            filter: { eq: 'user1@test.com' },
        });

        expect(results.length).toBeGreaterThan(0);
    });

    it('should handle range queries', async () => {
        await index.insert('users:1:age', { type: 'scalar', value: '25' } as Value);
        await index.insert('users:2:age', { type: 'scalar', value: '30' } as Value);
        await index.insert('users:3:age', { type: 'scalar', value: '35' } as Value);

        const results = await index.query({
            filter: { range: { min: '25', max: '30' } },
        });

        expect(results.length).toBeGreaterThan(0);
    });
});

describe('FullTextIndex', () => {
    let index: FullTextIndex;

    beforeEach(() => {
        index = new FullTextIndex('test', 'content');
    });

    it('should index and search text', async () => {
        await index.insert('articles:1:content', {
            type: 'scalar',
            value: 'This is a test article about distributed systems',
        } as Value);

        const results = await index.query({
            filter: { search: 'distributed systems' },
        });

        expect(results.length).toBeGreaterThan(0);
    });

    it('should handle multiple documents', async () => {
        await index.insert('articles:1:content', {
            type: 'scalar',
            value: 'Article about machine learning',
        } as Value);
        await index.insert('articles:2:content', {
            type: 'scalar',
            value: 'Article about distributed systems',
        } as Value);

        const results = await index.query({
            filter: { search: 'machine learning' },
        });

        expect(results.length).toBe(1);
    });
});

describe('VectorIndex', () => {
    let index: VectorIndex;

    beforeEach(() => {
        index = new VectorIndex('test', 'vector', 3);
    });

    it('should insert and search vectors', async () => {
        await index.insert('embeddings:1:vector', {
            type: 'tensor',
            shape: [3],
            data: [1, 0, 0],
            dtype: 'f64',
        } as Value);

        const results = await index.query({
            filter: { vector: [1, 0, 0] },
            limit: 10,
        });

        expect(results.length).toBe(1);
    });

    it('should calculate cosine similarity', async () => {
        await index.insert('embeddings:1:vector', {
            type: 'tensor',
            shape: [3],
            data: [1, 0, 0],
            dtype: 'f64',
        } as Value);
        await index.insert('embeddings:2:vector', {
            type: 'tensor',
            shape: [3],
            data: [0, 1, 0],
            dtype: 'f64',
        } as Value);

        const results = await index.query({
            filter: { vector: [1, 0, 0], threshold: 0.5 },
            limit: 10,
        });

        expect(results.length).toBe(1); // Only first vector should match
    });
});

