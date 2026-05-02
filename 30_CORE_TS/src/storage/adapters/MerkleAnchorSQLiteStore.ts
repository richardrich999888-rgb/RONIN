/**
 * KAIRON - Merkle Anchor SQLite Store
 * Persistent storage for MerkleAnchor
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { MerkleAnchorStore } from '../PersistenceAdapter';
import { SQLitePersistenceAdapter } from './SQLitePersistenceAdapter';

/**
 * SQLite implementation of MerkleAnchorStore
 * 
 * Semantics:
 * - Exactly-once writes (use anchor hash as key)
 * - Idempotent operations (upsert by hash)
 * - Strong consistency (all anchors visible immediately)
 */
export class MerkleAnchorSQLiteStore implements MerkleAnchorStore {
    private adapter: SQLitePersistenceAdapter;

    constructor(adapter: SQLitePersistenceAdapter) {
        this.adapter = adapter;
    }

    async init(): Promise<void> {
        await this.adapter.exec(`
            CREATE TABLE IF NOT EXISTS merkle_anchors (
                root_hash TEXT PRIMARY KEY,
                height INTEGER NOT NULL,
                timestamp INTEGER NOT NULL,
                operation_count INTEGER NOT NULL,
                previous_anchor TEXT,
                anchor_data TEXT,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (previous_anchor) REFERENCES merkle_anchors(root_hash)
            );
            
            CREATE INDEX IF NOT EXISTS idx_anchors_timestamp ON merkle_anchors(timestamp);
            CREATE INDEX IF NOT EXISTS idx_anchors_height ON merkle_anchors(height);
            CREATE INDEX IF NOT EXISTS idx_anchors_previous ON merkle_anchors(previous_anchor);
        `);
    }

    async saveAnchor(anchor: any): Promise<void> {
        // Idempotent: Upsert by anchor hash
        const anchorDataJson = JSON.stringify(anchor);
        
        await this.adapter.run(`
            INSERT INTO merkle_anchors (
                root_hash, height, timestamp, operation_count,
                previous_anchor, anchor_data, created_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(root_hash) DO UPDATE SET
                height = excluded.height,
                timestamp = excluded.timestamp,
                operation_count = excluded.operation_count,
                previous_anchor = excluded.previous_anchor,
                anchor_data = excluded.anchor_data
        `, [
            anchor.rootHash,
            anchor.height,
            anchor.timestamp,
            anchor.operationCount,
            anchor.previousAnchor || null,
            anchorDataJson,
            Date.now()
        ]);
    }

    async getLatestAnchor(): Promise<any | null> {
        const row = await this.adapter.getRow(`
            SELECT * FROM merkle_anchors
            ORDER BY height DESC, timestamp DESC
            LIMIT 1
        `) as any;

        if (!row) return null;

        return {
            rootHash: row.root_hash,
            height: row.height,
            timestamp: row.timestamp,
            operationCount: row.operation_count,
            previousAnchor: row.previous_anchor,
            ...JSON.parse(row.anchor_data)
        };
    }

    async getAnchorsSince(timestamp: number): Promise<any[]> {
        const rows = await this.adapter.getAll(`
            SELECT * FROM merkle_anchors
            WHERE timestamp >= ?
            ORDER BY timestamp ASC, height ASC
        `, [timestamp]) as any[];

        return rows.map(row => ({
            rootHash: row.root_hash,
            height: row.height,
            timestamp: row.timestamp,
            operationCount: row.operation_count,
            previousAnchor: row.previous_anchor,
            ...JSON.parse(row.anchor_data)
        }));
    }
}
