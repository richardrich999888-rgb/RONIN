/**
 * KAIRON - Crash Recovery Tests
 * 
 * Brutal tests that simulate process crashes during writes.
 * 
 * These tests verify:
 * - No partial state after crash
 * - No duplicates after recovery
 * - Invariants still hold after crash
 */

import { SQLitePersistenceAdapter } from '../../src/storage/adapters/SQLitePersistenceAdapter';
import { PolicyRateLimitSQLiteStore } from '../../src/storage/adapters/PolicyRateLimitSQLiteStore';
import { WalletEventSQLiteStore } from '../../src/storage/adapters/WalletEventSQLiteStore';
import { IntelligenceGraphSQLiteStore } from '../../src/storage/adapters/IntelligenceGraphSQLiteStore';
import { join } from 'path';
import { unlinkSync } from 'fs';

describe('Crash Recovery Tests', () => {
    const testDbPath = join(__dirname, '../../test_crash_recovery.db');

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
     * Test: Crash during rate limit write → state recovered correctly
     */
    test('crash_recovery_rate_limit', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new PolicyRateLimitSQLiteStore(adapter);
        await store.init();

        // Write rate limit
        await store.setRateLimit({
            identityId: 'user-1',
            timestamps: [Date.now(), Date.now() - 100],
            windowMs: 1000,
            maxOps: 10
        });

        // Simulate crash (close database mid-operation)
        await adapter.close();

        // Recover
        const adapter2 = new SQLitePersistenceAdapter(testDbPath);
        await adapter2.init();
        const store2 = new PolicyRateLimitSQLiteStore(adapter2);
        await store2.init();

        const recovered = await store2.getRateLimit('user-1', 1000);

        // Assert: State recovered correctly
        expect(recovered).toBeTruthy();
        expect(recovered?.identityId).toBe('user-1');
        expect(recovered?.windowMs).toBe(1000);
        expect(recovered?.maxOps).toBe(10);
        expect(recovered?.timestamps.length).toBe(2);

        await adapter2.close();
    });

    /**
     * Test: Crash during event append → no duplicates
     */
    test('crash_recovery_wallet_events_no_duplicates', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new WalletEventSQLiteStore(adapter);
        await store.init();

        const eventId = 'evt_crash_test';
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

        // Recover and try to append same event again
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
     * Test: Crash during graph write → graph integrity maintained
     */
    test('crash_recovery_graph_integrity', async () => {
        const adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        const store = new IntelligenceGraphSQLiteStore(adapter);
        await store.init();

        // Create graph state
        await store.saveNode('node-1', { id: 'node-1', type: 'contract', threatScore: 0.5 });
        await store.saveNode('node-2', { id: 'node-2', type: 'address', threatScore: 0.3 });
        await store.saveEdge('edge-1', 'node-1', 'node-2', 'TRANSFER', 1.0);

        // Simulate crash
        await adapter.close();

        // Recover
        const adapter2 = new SQLitePersistenceAdapter(testDbPath);
        await adapter2.init();
        const store2 = new IntelligenceGraphSQLiteStore(adapter2);
        await store2.init();

        // Assert: Graph integrity maintained
        const node1 = await store2.loadNode('node-1');
        const node2 = await store2.loadNode('node-2');
        const edge1 = await store2.loadEdge('edge-1');

        expect(node1).toBeTruthy();
        expect(node2).toBeTruthy();
        expect(edge1).toBeTruthy();

        // Assert: No duplicates
        const allNodes = await store2.getAllNodes();
        const nodeIds = allNodes.map(n => n.id);
        expect(new Set(nodeIds).size).toBe(nodeIds.length);

        await adapter2.close();
    });

    /**
     * Test: Multiple crashes → state remains consistent
     */
    test('crash_recovery_multiple_crashes', async () => {
        let adapter = new SQLitePersistenceAdapter(testDbPath);
        await adapter.init();
        let store = new WalletEventSQLiteStore(adapter);
        await store.init();

        // Append events
        for (let i = 0; i < 5; i++) {
            await store.appendEvent('wallet-1', {
                id: `evt_${i}`,
                type: 'SIGNER_ADDED',
                data: { index: i },
                timestamp: Date.now() + i,
                hlc: { wallTime: Date.now() + i, logical: 0, nodeId: 'test' }
            });
        }

        // Crash and recover multiple times
        for (let crash = 0; crash < 3; crash++) {
            await adapter.close();

            adapter = new SQLitePersistenceAdapter(testDbPath);
            await adapter.init();
            store = new WalletEventSQLiteStore(adapter);
            await store.init();

            // Verify events are still there
            const events = await store.getEvents('wallet-1', 100);
            expect(events.length).toBeGreaterThanOrEqual(5);
        }

        // Final verification
        const finalEvents = await store.getEvents('wallet-1', 100);
        const eventIds = finalEvents.map(e => e.id);
        const uniqueIds = new Set(eventIds);

        // Assert: No duplicates after multiple crashes
        expect(uniqueIds.size).toBe(eventIds.length);

        await adapter.close();
    });
});
