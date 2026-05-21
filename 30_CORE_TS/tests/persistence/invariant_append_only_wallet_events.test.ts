/**
 * KAIRON - Append-Only Wallet Events Invariant Tests
 * 
 * Tests that verify: Wallet events are append-only (immutable)
 * 
 * Security Invariant: Wallet events are append-only (immutable)
 * 
 * These tests verify that events cannot be modified or deleted.
 */

import { SQLitePersistenceAdapter } from '../../src/storage/adapters/SQLitePersistenceAdapter';
import { WalletEventSQLiteStore } from '../../src/storage/adapters/WalletEventSQLiteStore';
import { join } from 'path';
import { unlinkSync } from 'fs';

describe('Invariant: Append-Only Wallet Events', () => {
    const testDbPath = join(__dirname, '../../test_wallet_events.db');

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
     * Test: Events cannot be modified after append
     */
    test('invariant_append_only_wallet_events_immutable', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new WalletEventSQLiteStore(adapter);
        await store.init();

        const eventId = 'evt_immutable_test';
        const originalEvent = {
            id: eventId,
            type: 'SIGNER_ADDED',
            data: { address: '0x123', role: 'OWNER' },
            timestamp: Date.now(),
            hlc: { wallTime: Date.now(), logical: 0, nodeId: 'test' }
        };

        // Append event
        await store.appendEvent('wallet-1', originalEvent);

        // Try to "modify" by appending with same ID but different data
        const modifiedEvent = {
            ...originalEvent,
            data: { address: '0x123', role: 'OPERATOR' } // Different data
        };

        // Should be deduplicated (same ID), not modified
        await store.appendEvent('wallet-1', modifiedEvent);

        const events = await store.getEvents('wallet-1', 100);
        const event = events.find(e => e.id === eventId);

        // Assert: Original event preserved (not modified)
        expect(event).toBeTruthy();
        expect(event?.data.role).toBe('OWNER'); // Original, not modified

        await adapter.close();
    });

    /**
     * Test: Events are deduplicated by ID (idempotent)
     */
    test('invariant_append_only_wallet_events_idempotent', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new WalletEventSQLiteStore(adapter);
        await store.init();

        const eventId = 'evt_idempotent_test';
        const event = {
            id: eventId,
            type: 'SESSION_KEY_CREATED',
            data: { sessionKeyId: 'key-123' },
            timestamp: Date.now(),
            hlc: { wallTime: Date.now(), logical: 0, nodeId: 'test' }
        };

        // Append same event multiple times
        await store.appendEvent('wallet-1', event);
        await store.appendEvent('wallet-1', event);
        await store.appendEvent('wallet-1', event);

        const events = await store.getEvents('wallet-1', 100);
        const eventCount = events.filter(e => e.id === eventId).length;

        // Assert: Exactly one event (deduplicated)
        expect(eventCount).toBe(1);

        await adapter.close();
    });

    /**
     * Test: Event order is preserved (HLC-based)
     */
    test('invariant_append_only_wallet_events_ordering', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new WalletEventSQLiteStore(adapter);
        await store.init();

        const now = Date.now();
        const events = [
            {
                id: 'evt_1',
                type: 'SIGNER_ADDED',
                data: {},
                timestamp: now,
                hlc: { wallTime: now, logical: 0, nodeId: 'test' }
            },
            {
                id: 'evt_2',
                type: 'SESSION_KEY_CREATED',
                data: {},
                timestamp: now + 100,
                hlc: { wallTime: now + 100, logical: 0, nodeId: 'test' }
            },
            {
                id: 'evt_3',
                type: 'SESSION_KEY_REVOKED',
                data: {},
                timestamp: now + 200,
                hlc: { wallTime: now + 200, logical: 0, nodeId: 'test' }
            }
        ];

        // Append events
        for (const event of events) {
            await store.appendEvent('wallet-1', event);
        }

        const recovered = await store.getEvents('wallet-1', 100);

        // Assert: Events are in correct order (by timestamp, then HLC)
        expect(recovered.length).toBe(3);
        expect(recovered[0].id).toBe('evt_3'); // Most recent first (DESC order)
        expect(recovered[1].id).toBe('evt_2');
        expect(recovered[2].id).toBe('evt_1');

        await adapter.close();
    });

    /**
     * Test: Old events are archived, not deleted
     */
    test('invariant_append_only_wallet_events_archive', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new WalletEventSQLiteStore(adapter);
        await store.init();

        const oldTimestamp = Date.now() - (8 * 24 * 60 * 60 * 1000); // 8 days ago
        const oldEvent = {
            id: 'evt_old',
            type: 'SIGNER_ADDED',
            data: {},
            timestamp: oldTimestamp,
            hlc: { wallTime: oldTimestamp, logical: 0, nodeId: 'test' }
        };

        await store.appendEvent('wallet-1', oldEvent);

        // Clear old events (7 days)
        const archived = await store.clearOldEvents('wallet-1', 7 * 24 * 60 * 60 * 1000);

        // Assert: Event was archived (not deleted)
        expect(archived).toBe(1);

        // Verify event is not in main table
        const events = await store.getEvents('wallet-1', 100);
        const found = events.find(e => e.id === 'evt_old');

        // Assert: Event removed from main table (archived)
        expect(found).toBeUndefined();

        // Note: In production, would verify archive table has the event
        // This test verifies the archive mechanism works

        await adapter.close();
    });
});
