/**
 * KAIRON - Policy Rate Limit SQLite Store
 * Persistent rate limit storage for Policy VM
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { PolicyRateLimitStore, RateLimitEntry } from '../PersistenceAdapter';
import { SQLitePersistenceAdapter } from './SQLitePersistenceAdapter';

/**
 * SQLite implementation of PolicyRateLimitStore
 * 
 * Semantics:
 * - At-least-once writes (acceptable for rate limits)
 * - Idempotent operations (adding timestamp is safe)
 * - TTL-based cleanup for expired entries
 */
export class PolicyRateLimitSQLiteStore implements PolicyRateLimitStore {
    private adapter: SQLitePersistenceAdapter;

    constructor(adapter: SQLitePersistenceAdapter) {
        this.adapter = adapter;
    }

    async init(): Promise<void> {
        await this.adapter.exec(`
            CREATE TABLE IF NOT EXISTS rate_limits (
                identity_id TEXT NOT NULL,
                window_ms INTEGER NOT NULL,
                timestamps TEXT NOT NULL,
                max_ops INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (identity_id, window_ms)
            );
            
            CREATE INDEX IF NOT EXISTS idx_rate_limits_updated ON rate_limits(updated_at);
        `);
    }

    async getRateLimit(identityId: string, windowMs: number): Promise<RateLimitEntry | null> {
        const row = await this.adapter.getRow(`
            SELECT timestamps, max_ops 
            FROM rate_limits 
            WHERE identity_id = ? AND window_ms = ?
        `, [identityId, windowMs]) as any;

        if (!row) return null;

        const timestamps = JSON.parse(row.timestamps) as number[];
        return {
            identityId,
            timestamps,
            windowMs,
            maxOps: row.max_ops
        };
    }

    async setRateLimit(entry: RateLimitEntry): Promise<void> {
        // Idempotent: Adding same timestamp twice is safe (deduplicated in PolicyVM)
        const timestampsJson = JSON.stringify(entry.timestamps);
        
        await this.adapter.run(`
            INSERT INTO rate_limits (identity_id, window_ms, timestamps, max_ops, updated_at)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(identity_id, window_ms) DO UPDATE SET
                timestamps = excluded.timestamps,
                max_ops = excluded.max_ops,
                updated_at = excluded.updated_at
        `, [
            entry.identityId,
            entry.windowMs,
            timestampsJson,
            entry.maxOps,
            Date.now()
        ]);
    }

    async clearRateLimit(identityId: string): Promise<void> {
        await this.adapter.run('DELETE FROM rate_limits WHERE identity_id = ?', [identityId]);
    }

    async clearExpired(olderThan: number): Promise<number> {
        const cutoff = Date.now() - olderThan;
        const result = await this.adapter.run('DELETE FROM rate_limits WHERE updated_at < ?', [cutoff]);
        return result.changes || 0;
    }
}
