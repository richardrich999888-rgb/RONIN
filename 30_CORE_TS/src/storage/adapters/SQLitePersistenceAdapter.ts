/**
 * KAIRON - SQLite Persistence Adapter
 * Production-ready persistence using SQLite with WAL mode
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { PersistenceAdapter } from '../PersistenceAdapter';
import sqlite3 from 'sqlite3';
import { promisify } from 'util';

/**
 * SQLite persistence adapter implementation
 * 
 * Features:
 * - WAL mode for durability and performance
 * - Transactional writes (atomicity)
 * - Automatic crash recovery
 * - TTL support for expiring keys
 */
export class SQLitePersistenceAdapter implements PersistenceAdapter {
    private db: sqlite3.Database | null = null;
    private dbPath: string;
    private runAsync: (sql: string, params?: any[]) => Promise<sqlite3.RunResult>;
    private getAsync: (sql: string, params?: any[]) => Promise<any>;
    private allAsync: (sql: string, params?: any[]) => Promise<any[]>;
    private execAsync: (sql: string) => Promise<void>;

    constructor(dbPath: string = ':memory:') {
        this.dbPath = dbPath;
    }

    async init(): Promise<void> {
        return new Promise((resolve, reject) => {
            this.db = new sqlite3.Database(this.dbPath, (err) => {
                if (err) {
                    reject(err);
                    return;
                }

                // Enable WAL mode for durability and performance
                this.db!.run('PRAGMA journal_mode = WAL', (err) => {
                    if (err) {
                        reject(err);
                        return;
                    }

                    this.db!.run('PRAGMA synchronous = NORMAL', (err) => {
                        if (err) {
                            reject(err);
                            return;
                        }

                        this.db!.run('PRAGMA foreign_keys = ON', (err) => {
                            if (err) {
                                reject(err);
                                return;
                            }

                            // Create generic key-value table
                            this.db!.exec(`
                                CREATE TABLE IF NOT EXISTS kv_store (
                                    key TEXT PRIMARY KEY,
                                    value TEXT NOT NULL,
                                    ttl INTEGER,
                                    created_at INTEGER NOT NULL,
                                    updated_at INTEGER NOT NULL
                                );
                                
                                CREATE INDEX IF NOT EXISTS idx_kv_ttl ON kv_store(ttl) WHERE ttl IS NOT NULL;
                                CREATE INDEX IF NOT EXISTS idx_kv_prefix ON kv_store(key);
                            `, (err) => {
                                if (err) {
                                    reject(err);
                                    return;
                                }

                                // Create promisified methods
                                this.runAsync = promisify(this.db!.run.bind(this.db!)) as any;
                                this.getAsync = promisify(this.db!.get.bind(this.db!)) as any;
                                this.allAsync = promisify(this.db!.all.bind(this.db!)) as any;
                                this.execAsync = promisify(this.db!.exec.bind(this.db!)) as any;

                                resolve();
                            });
                        });
                    });
                });
            });
        });
    }

    async close(): Promise<void> {
        return new Promise((resolve, reject) => {
            if (this.db) {
                this.db.close((err) => {
                    if (err) {
                        reject(err);
                    } else {
                        this.db = null;
                        resolve();
                    }
                });
            } else {
                resolve();
            }
        });
    }

    async get<T>(key: string): Promise<T | null> {
        if (!this.db) throw new Error('Adapter not initialized');

        const row = await this.getAsync('SELECT value, ttl FROM kv_store WHERE key = ?', [key]) as any;
        
        if (!row) return null;

        // Check TTL
        if (row.ttl && row.ttl < Date.now()) {
            await this.delete(key);
            return null;
        }

        return JSON.parse(row.value) as T;
    }

    async set<T>(key: string, value: T, ttl?: number): Promise<void> {
        if (!this.db) throw new Error('Adapter not initialized');

        const now = Date.now();
        const ttlValue = ttl ? now + ttl : null;
        const valueJson = JSON.stringify(value);

        await this.runAsync(`
            INSERT INTO kv_store (key, value, ttl, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                ttl = excluded.ttl,
                updated_at = excluded.updated_at
        `, [key, valueJson, ttlValue, now, now]);
    }

    async delete(key: string): Promise<void> {
        if (!this.db) throw new Error('Adapter not initialized');
        await this.runAsync('DELETE FROM kv_store WHERE key = ?', [key]);
    }

    async has(key: string): Promise<boolean> {
        if (!this.db) throw new Error('Adapter not initialized');
        const row = await this.getAsync('SELECT 1 FROM kv_store WHERE key = ?', [key]);
        return row !== undefined;
    }

    async keys(prefix: string): Promise<string[]> {
        if (!this.db) throw new Error('Adapter not initialized');
        const rows = await this.allAsync('SELECT key FROM kv_store WHERE key LIKE ?', [`${prefix}%`]) as any[];
        return rows.map(r => r.key);
    }

    async clear(): Promise<void> {
        if (!this.db) throw new Error('Adapter not initialized');
        await this.runAsync('DELETE FROM kv_store');
    }

    /**
     * Get raw database instance (for advanced operations)
     */
    getDatabase(): sqlite3.Database {
        if (!this.db) throw new Error('Adapter not initialized');
        return this.db;
    }

    /**
     * Execute SQL (for schema operations)
     */
    async exec(sql: string): Promise<void> {
        if (!this.db) throw new Error('Adapter not initialized');
        await this.execAsync(sql);
    }

    /**
     * Run SQL with parameters (returns RunResult)
     */
    async run(sql: string, params?: any[]): Promise<sqlite3.RunResult> {
        if (!this.db) throw new Error('Adapter not initialized');
        return await this.runAsync(sql, params || []) as sqlite3.RunResult;
    }

    /**
     * Get single row
     */
    async getRow(sql: string, params?: any[]): Promise<any> {
        if (!this.db) throw new Error('Adapter not initialized');
        return await this.getAsync(sql, params || []);
    }

    /**
     * Get all rows
     */
    async getAll(sql: string, params?: any[]): Promise<any[]> {
        if (!this.db) throw new Error('Adapter not initialized');
        return await this.allAsync(sql, params || []) as any[];
    }

    /**
     * Clean up expired entries
     */
    async cleanupExpired(): Promise<number> {
        if (!this.db) throw new Error('Adapter not initialized');
        const result = await this.runAsync('DELETE FROM kv_store WHERE ttl IS NOT NULL AND ttl < ?', [Date.now()]) as sqlite3.RunResult;
        return result.changes || 0;
    }
}
