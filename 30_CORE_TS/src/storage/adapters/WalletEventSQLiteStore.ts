/**
 * KAIRON - Wallet Event SQLite Store
 * Persistent storage for AgentWallet events
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { WalletEventStore } from '../PersistenceAdapter';
import { SQLitePersistenceAdapter } from './SQLitePersistenceAdapter';

/**
 * SQLite implementation of WalletEventStore
 * 
 * Semantics:
 * - Exactly-once writes (use event ID as key)
 * - Idempotent operations (append-only, deduplicate by ID)
 * - Strong consistency (all events visible immediately)
 * - Append-only (events are immutable)
 */
export class WalletEventSQLiteStore implements WalletEventStore {
    private adapter: SQLitePersistenceAdapter;

    constructor(adapter: SQLitePersistenceAdapter) {
        this.adapter = adapter;
    }

    async init(): Promise<void> {
        await this.adapter.exec(`
            CREATE TABLE IF NOT EXISTS wallet_events (
                id TEXT PRIMARY KEY,
                wallet_id TEXT NOT NULL,
                event_type TEXT NOT NULL,
                event_data TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                hlc_wall_time INTEGER NOT NULL,
                hlc_logical INTEGER NOT NULL,
                hlc_node_id TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            
            CREATE INDEX IF NOT EXISTS idx_events_wallet ON wallet_events(wallet_id, timestamp);
            CREATE INDEX IF NOT EXISTS idx_events_type ON wallet_events(event_type);
            CREATE INDEX IF NOT EXISTS idx_events_hlc ON wallet_events(hlc_wall_time, hlc_logical);
            
            -- Archive table for old events
            CREATE TABLE IF NOT EXISTS wallet_events_archive (
                id TEXT PRIMARY KEY,
                wallet_id TEXT NOT NULL,
                event_type TEXT NOT NULL,
                event_data TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                hlc_wall_time INTEGER NOT NULL,
                hlc_logical INTEGER NOT NULL,
                hlc_node_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                archived_at INTEGER NOT NULL
            );
            
            CREATE INDEX IF NOT EXISTS idx_archive_wallet ON wallet_events_archive(wallet_id, timestamp);
        `);
    }

    async appendEvent(walletId: string, event: any): Promise<void> {
        // Idempotent: Check if event already exists (deduplicate by ID)
        const existing = await this.adapter.getRow('SELECT 1 FROM wallet_events WHERE id = ?', [event.id]);
        if (existing) {
            return; // Already appended
        }
        
        // Atomic: Event appended or not (transactional)
        const eventDataJson = JSON.stringify(event.data || {});
        const hlc = event.hlc || { wallTime: Date.now(), logical: 0, nodeId: '' };
        
        await this.adapter.run(`
            INSERT INTO wallet_events (
                id, wallet_id, event_type, event_data, timestamp,
                hlc_wall_time, hlc_logical, hlc_node_id, created_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        `, [
            event.id,
            walletId,
            event.type,
            eventDataJson,
            event.timestamp || Date.now(),
            hlc.wallTime,
            hlc.logical,
            hlc.nodeId,
            Date.now()
        ]);
    }

    async getEvents(walletId: string, limit: number = 100): Promise<any[]> {
        const rows = await this.adapter.getAll(`
            SELECT * FROM wallet_events
            WHERE wallet_id = ?
            ORDER BY timestamp DESC, hlc_wall_time DESC, hlc_logical DESC
            LIMIT ?
        `, [walletId, limit]) as any[];

        return rows.map(row => ({
            id: row.id,
            type: row.event_type,
            walletAddress: walletId,
            initiator: JSON.parse(row.event_data).initiator || '',
            data: JSON.parse(row.event_data),
            timestamp: row.timestamp,
            hlc: {
                wallTime: row.hlc_wall_time,
                logical: row.hlc_logical,
                nodeId: row.hlc_node_id
            }
        }));
    }

    async getEventsSince(walletId: string, since: number): Promise<any[]> {
        const rows = await this.adapter.getAll(`
            SELECT * FROM wallet_events
            WHERE wallet_id = ? AND timestamp >= ?
            ORDER BY timestamp ASC, hlc_wall_time ASC, hlc_logical ASC
        `, [walletId, since]) as any[];

        return rows.map(row => ({
            id: row.id,
            type: row.event_type,
            walletAddress: walletId,
            initiator: JSON.parse(row.event_data).initiator || '',
            data: JSON.parse(row.event_data),
            timestamp: row.timestamp,
            hlc: {
                wallTime: row.hlc_wall_time,
                logical: row.hlc_logical,
                nodeId: row.hlc_node_id
            }
        }));
    }

    async clearOldEvents(walletId: string, olderThan: number): Promise<number> {
        const cutoff = Date.now() - olderThan;
        
        // Move old events to archive (append-only, never delete)
        await this.adapter.run(`
            INSERT INTO wallet_events_archive
            SELECT *, ? as archived_at
            FROM wallet_events
            WHERE wallet_id = ? AND timestamp < ?
        `, [Date.now(), walletId, cutoff]);
        
        // Delete from main table after archiving
        const deleteResult = await this.adapter.run(`
            DELETE FROM wallet_events
            WHERE wallet_id = ? AND timestamp < ?
        `, [walletId, cutoff]);
        
        return deleteResult.changes || 0;
    }
}
