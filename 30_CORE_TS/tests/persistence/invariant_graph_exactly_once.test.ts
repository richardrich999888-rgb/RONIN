/**
 * KAIRON - Graph Exactly-Once Invariant Tests
 * 
 * Tests that verify: Graph operations are exactly-once (no duplicates)
 * 
 * Security Invariant: Intelligence graph uses exactly-once writes
 * 
 * These tests verify that nodes and edges cannot be duplicated.
 */

import { SQLitePersistenceAdapter } from '../../src/storage/adapters/SQLitePersistenceAdapter';
import { IntelligenceGraphSQLiteStore } from '../../src/storage/adapters/IntelligenceGraphSQLiteStore';
import { join } from 'path';
import { unlinkSync } from 'fs';

describe('Invariant: Graph Exactly-Once', () => {
    const testDbPath = join(__dirname, '../../test_graph.db');

    beforeEach(() => {
        try {
            unlinkSync(testDbPath);
        } catch (e) {
            // Ignore
        }
    });

    afterEach(() => {
        try {
            unlinkSync(testDbPath);
        } catch (e) {
            // Ignore
        }
    });

    /**
     * Test: Nodes are exactly-once (upsert by ID)
     */
    test('invariant_graph_exactly_once_nodes', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new IntelligenceGraphSQLiteStore(adapter);
        await store.init();

        const nodeId = 'node-exactly-once';
        const nodeData1 = {
            id: nodeId,
            type: 'contract',
            threatScore: 0.5
        };

        const nodeData2 = {
            id: nodeId,
            type: 'contract',
            threatScore: 0.8 // Different data
        };

        // Save node twice with different data
        await store.saveNode(nodeId, nodeData1);
        await store.saveNode(nodeId, nodeData2);

        const recovered = await store.loadNode(nodeId);

        // Assert: Only one node exists (upsert, not duplicate)
        expect(recovered).toBeTruthy();
        expect(recovered?.id).toBe(nodeId);
        expect(recovered?.threatScore).toBe(0.8); // Latest data

        // Verify no duplicates
        const allNodes = await store.getAllNodes();
        const nodeCount = allNodes.filter(n => n.id === nodeId).length;

        expect(nodeCount).toBe(1);

        await adapter.close();
    });

    /**
     * Test: Edges are exactly-once (upsert by ID)
     */
    test('invariant_graph_exactly_once_edges', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new IntelligenceGraphSQLiteStore(adapter);
        await store.init();

        // Create nodes first
        await store.saveNode('source', { id: 'source', type: 'contract' });
        await store.saveNode('target', { id: 'target', type: 'address' });

        const edgeId = 'source->target:TRANSFER';
        
        // Save edge twice with different weights
        await store.saveEdge(edgeId, 'source', 'target', 'TRANSFER', 1.0);
        await store.saveEdge(edgeId, 'source', 'target', 'TRANSFER', 2.0);

        const recovered = await store.loadEdge(edgeId);

        // Assert: Only one edge exists (upsert, not duplicate)
        expect(recovered).toBeTruthy();
        expect(recovered?.id).toBe(edgeId);
        expect(recovered?.weight).toBe(2.0); // Latest weight

        // Verify no duplicates
        const allEdges = await store.getAllEdges();
        const edgeCount = allEdges.filter(e => e.id === edgeId).length;

        expect(edgeCount).toBe(1);

        await adapter.close();
    });

    /**
     * Test: CASCADE delete removes edges when node deleted
     */
    test('invariant_graph_exactly_once_cascade_delete', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new IntelligenceGraphSQLiteStore(adapter);
        await store.init();

        // Create nodes and edges
        await store.saveNode('node-1', { id: 'node-1', type: 'contract' });
        await store.saveNode('node-2', { id: 'node-2', type: 'address' });
        await store.saveEdge('edge-1', 'node-1', 'node-2', 'TRANSFER', 1.0);

        // Delete node-1
        await store.deleteNode('node-1');

        // Assert: Edge is also deleted (CASCADE)
        const edge = await store.loadEdge('edge-1');
        expect(edge).toBeNull();

        // Assert: Node-2 still exists
        const node2 = await store.loadNode('node-2');
        expect(node2).toBeTruthy();

        await adapter.close();
    });

    /**
     * Test: Graph state is consistent after crash recovery
     */
    test('invariant_graph_exactly_once_crash_recovery', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new IntelligenceGraphSQLiteStore(adapter);
        await store.init();

        // Create graph state
        await store.saveNode('node-a', { id: 'node-a', type: 'contract', threatScore: 0.5 });
        await store.saveNode('node-b', { id: 'node-b', type: 'address', threatScore: 0.3 });
        await store.saveEdge('edge-ab', 'node-a', 'node-b', 'TRANSFER', 1.0);

        // Simulate crash
        await adapter.close();

        // Recover
        const adapter2 = new SQLitePersistenceAdapter(testDbPath);
        await adapter2.init();
        const store2 = new IntelligenceGraphSQLiteStore(adapter2);
        await store2.init();

        // Assert: All nodes and edges recovered (no duplicates)
        const allNodes = await store2.getAllNodes();
        const allEdges = await store2.getAllEdges();

        expect(allNodes.length).toBe(2);
        expect(allEdges.length).toBe(1);

        // Verify no duplicates
        const nodeIds = allNodes.map(n => n.id);
        expect(new Set(nodeIds).size).toBe(nodeIds.length); // No duplicates

        const edgeIds = allEdges.map(e => e.id);
        expect(new Set(edgeIds).size).toBe(edgeIds.length); // No duplicates

        await adapter2.close();
    });
});
