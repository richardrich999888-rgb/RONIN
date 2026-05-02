/**
 * KAIRON - Intelligence Graph SQLite Store
 * Persistent storage for IntelligenceGraph
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { IntelligenceGraphStore } from '../PersistenceAdapter';
import { SQLitePersistenceAdapter } from './SQLitePersistenceAdapter';

/**
 * SQLite implementation of IntelligenceGraphStore
 * 
 * Semantics:
 * - Exactly-once writes (use node ID as key)
 * - Idempotent operations (upsert by ID)
 * - Strong consistency (all nodes/edges visible immediately)
 */
export class IntelligenceGraphSQLiteStore implements IntelligenceGraphStore {
    private adapter: SQLitePersistenceAdapter;

    /**
     * IntelligenceGraphSQLiteStore requires SQLitePersistenceAdapter
     * 
     * Note: This is the persistence adapter itself, not a component that uses it.
     * The validation is for consistency and fail-fast behavior.
     */
    constructor(adapter: SQLitePersistenceAdapter) {
        if (!adapter) {
            throw new Error(
                'IntelligenceGraphSQLiteStore requires SQLitePersistenceAdapter. ' +
                'Adapter cannot be null or undefined.'
            );
        }
        this.adapter = adapter;
    }

    async init(): Promise<void> {
        await this.adapter.exec(`
            CREATE TABLE IF NOT EXISTS graph_nodes (
                id TEXT PRIMARY KEY,
                type TEXT NOT NULL,
                data TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            
            CREATE TABLE IF NOT EXISTS graph_edges (
                id TEXT PRIMARY KEY,
                source_id TEXT NOT NULL,
                target_id TEXT NOT NULL,
                type TEXT NOT NULL,
                weight REAL NOT NULL,
                data TEXT,
                updated_at INTEGER NOT NULL,
                FOREIGN KEY (source_id) REFERENCES graph_nodes(id) ON DELETE CASCADE,
                FOREIGN KEY (target_id) REFERENCES graph_nodes(id) ON DELETE CASCADE
            );
            
            CREATE INDEX IF NOT EXISTS idx_edges_source ON graph_edges(source_id);
            CREATE INDEX IF NOT EXISTS idx_edges_target ON graph_edges(target_id);
            CREATE INDEX IF NOT EXISTS idx_nodes_type ON graph_nodes(type);
        `);
    }

    async saveGraph(graphData: any): Promise<void> {
        // Save entire graph state (for backup/restore)
        await this.adapter.set('graph:state', graphData);
    }

    async loadGraph(): Promise<any | null> {
        return await this.adapter.get('graph:state');
    }

    async saveNode(nodeId: string, nodeData: any): Promise<void> {
        // Idempotent: Upsert by node ID
        const dataJson = JSON.stringify(nodeData);
        
        await this.adapter.run(`
            INSERT INTO graph_nodes (id, type, data, updated_at)
            VALUES (?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                type = excluded.type,
                data = excluded.data,
                updated_at = excluded.updated_at
        `, [nodeId, nodeData.type || 'unknown', dataJson, Date.now()]);
    }

    async loadNode(nodeId: string): Promise<any | null> {
        const row = await this.adapter.getRow('SELECT data FROM graph_nodes WHERE id = ?', [nodeId]) as any;
        
        if (!row) return null;
        return JSON.parse(row.data);
    }

    async deleteNode(nodeId: string): Promise<void> {
        // CASCADE will delete all edges connected to this node
        await this.adapter.run('DELETE FROM graph_nodes WHERE id = ?', [nodeId]);
    }

    /**
     * Save an edge
     */
    async saveEdge(edgeId: string, sourceId: string, targetId: string, type: string, weight: number, data?: any): Promise<void> {
        // Idempotent: Upsert by edge ID
        const dataJson = data ? JSON.stringify(data) : null;
        
        await this.adapter.run(`
            INSERT INTO graph_edges (id, source_id, target_id, type, weight, data, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                source_id = excluded.source_id,
                target_id = excluded.target_id,
                type = excluded.type,
                weight = excluded.weight,
                data = excluded.data,
                updated_at = excluded.updated_at
        `, [edgeId, sourceId, targetId, type, weight, dataJson, Date.now()]);
    }

    /**
     * Load an edge
     */
    async loadEdge(edgeId: string): Promise<any | null> {
        const row = await this.adapter.getRow('SELECT * FROM graph_edges WHERE id = ?', [edgeId]) as any;
        
        if (!row) return null;
        
        return {
            id: row.id,
            sourceId: row.source_id,
            targetId: row.target_id,
            type: row.type,
            weight: row.weight,
            data: row.data ? JSON.parse(row.data) : undefined
        };
    }

    /**
     * Delete an edge
     */
    async deleteEdge(edgeId: string): Promise<void> {
        await this.adapter.run('DELETE FROM graph_edges WHERE id = ?', [edgeId]);
    }

    /**
     * Get all nodes
     */
    async getAllNodes(): Promise<any[]> {
        const rows = await this.adapter.getAll('SELECT id, data FROM graph_nodes') as any[];
        return rows.map(row => ({ id: row.id, ...JSON.parse(row.data) }));
    }

    /**
     * Get all edges
     */
    async getAllEdges(): Promise<any[]> {
        const rows = await this.adapter.getAll('SELECT * FROM graph_edges') as any[];
        return rows.map(row => ({
            id: row.id,
            sourceId: row.source_id,
            targetId: row.target_id,
            type: row.type,
            weight: row.weight,
            data: row.data ? JSON.parse(row.data) : undefined
        }));
    }
}
