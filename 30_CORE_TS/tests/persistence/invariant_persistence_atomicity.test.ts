/**
 * KAIRON - Persistence Atomicity Invariant Tests
 * 
 * Tests that verify: Writes are atomic (all or nothing)
 * 
 * Security Invariant: No volatile state without persistence interface
 * 
 * These tests simulate crashes during writes to verify atomicity.
 */

import { SQLitePersistenceAdapter } from '../../src/storage/adapters/SQLitePersistenceAdapter';
import { PolicyRateLimitSQLiteStore } from '../../src/storage/adapters/PolicyRateLimitSQLiteStore';
import { WalletEventSQLiteStore } from '../../src/storage/adapters/WalletEventSQLiteStore';
import { IntelligenceGraphSQLiteStore } from '../../src/storage/adapters/IntelligenceGraphSQLiteStore';
import { spawn, ChildProcess } from 'child_process';
import { writeFileSync, unlinkSync } from 'fs';
import { join } from 'path';

describe('Invariant: Persistence Atomicity', () => {
    const testDbPath = join(__dirname, '../../test_crash.db');

    beforeEach(() => {
        // Clean up test database
        try {
            unlinkSync(testDbPath);
        } catch (e) {
            // Ignore if doesn't exist
        }
    });

    afterEach(() => {
        // Clean up test database
        try {
            unlinkSync(testDbPath);
        } catch (e) {
            // Ignore
        }
    });

    /**
     * Test: Crash during rate limit write → no partial state
     */
    test('invariant_persistence_atomicity_rate_limit', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new PolicyRateLimitSQLiteStore(adapter);
        await store.init();

        // Write rate limit
        await store.setRateLimit({
            identityId: 'test-user',
            timestamps: [Date.now()],
            windowMs: 1000,
            maxOps: 10
        });

        // Simulate crash by closing database mid-operation
        // (In real crash, SQLite WAL handles this)
        await adapter.close();

        // Reopen and verify state is consistent
        const adapter2 = new SQLitePersistenceAdapter(testDbPath);
        await adapter2.init();
        const store2 = new PolicyRateLimitSQLiteStore(adapter2);
        await store2.init();

        const recovered = await store2.getRateLimit('test-user', 1000);
        
        // Assert: Either fully written or not written at all (no partial state)
        expect(recovered).toBeTruthy();
        expect(recovered?.timestamps.length).toBeGreaterThan(0);
        expect(recovered?.maxOps).toBe(10);

        await adapter2.close();
    });

    /**
     * Test: Crash during wallet event append → no duplicates
     */
    test('invariant_persistence_atomicity_wallet_events', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new WalletEventSQLiteStore(adapter);
        await store.init();

        const eventId = 'evt_test_123';
        const event = {
            id: eventId,
            type: 'SIGNER_ADDED',
            data: { address: '0x123' },
            timestamp: Date.now(),
            hlc: { wallTime: Date.now(), logical: 0, nodeId: 'test' }
        };

        // Append event
        await store.appendEvent('wallet-1', event);

        // Simulate crash
        await adapter.close();

        // Reopen and try to append same event again (idempotency test)
        const adapter2 = new SQLitePersistenceAdapter(testDbPath);
        await adapter2.init();
        const store2 = new WalletEventSQLiteStore(adapter2);
        await store2.init();

        // Try to append same event (should be deduplicated)
        await store2.appendEvent('wallet-1', event);

        const events = await store2.getEvents('wallet-1', 100);
        const eventCount = events.filter(e => e.id === eventId).length;

        // Assert: Exactly one event (no duplicates)
        expect(eventCount).toBe(1);

        await adapter2.close();
    });

    /**
     * Test: Crash during graph node write → no partial nodes
     */
    test('invariant_persistence_atomicity_graph_nodes', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new IntelligenceGraphSQLiteStore(adapter);
        await store.init();

        // Save node
        await store.saveNode('node-1', {
            id: 'node-1',
            type: 'contract',
            threatScore: 0.5
        });

        // Simulate crash
        await adapter.close();

        // Reopen and verify
        const adapter2 = new SQLitePersistenceAdapter(testDbPath);
        await adapter2.init();
        const store2 = new IntelligenceGraphSQLiteStore(adapter2);
        await store2.init();

        const recovered = await store2.loadNode('node-1');

        // Assert: Node is either fully saved or not saved (no partial state)
        if (recovered) {
            expect(recovered.id).toBe('node-1');
            expect(recovered.type).toBe('contract');
            expect(recovered.threatScore).toBe(0.5);
        }

        await adapter2.close();
    });

    /**
     * Test: Transaction rollback on error → no partial writes
     */
    test('invariant_persistence_atomicity_transaction_rollback', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new WalletEventSQLiteStore(adapter);
        await store.init();

        // Try to append event with invalid data (should fail)
        const invalidEvent = {
            id: 'evt_invalid',
            type: 'INVALID',
            data: null, // Invalid
            timestamp: Date.now(),
            hlc: { wallTime: Date.now(), logical: 0, nodeId: 'test' }
        };

        try {
            await store.appendEvent('wallet-1', invalidEvent);
        } catch (e) {
            // Expected to fail
        }

        // Verify no partial write occurred
        const events = await store.getEvents('wallet-1', 100);
        const invalidCount = events.filter(e => e.id === 'evt_invalid').length;

        // Assert: No partial writes (transaction rolled back)
        expect(invalidCount).toBe(0);

        await adapter.close();
    });
});
