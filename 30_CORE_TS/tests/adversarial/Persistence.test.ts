/**
 * KAIRON - Persistence Robustness Suite
 * Adversarial tests designed to break storage and recovery.
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import * as fs from 'fs/promises';
import * as path from 'path';
import { createNode, StateStore } from '../../src/runtime';
import { DiskStore } from '../../src/storage/disk_store';
import { V, compareHLC } from '../../src/types';

describe('KAIRON Adversarial: Persistence Robustness', () => {
    const TEST_DIR = './test-persistence-data';

    beforeEach(async () => {
        await fs.rm(TEST_DIR, { recursive: true, force: true });
    });

    afterAll(async () => {
        await fs.rm(TEST_DIR, { recursive: true, force: true });
    });

    /**
     * TEST: Clock Persistence & Stability
     * Ensuring the HLC never backtracks after a restart.
     */
    test('Persistence: HLC should be stable across restarts', async () => {
        const diskStore1 = new DiskStore({ dataDir: TEST_DIR, writeBufferSize: 1 });
        const stateStore1 = new StateStore('node-1', diskStore1);
        const n1 = createNode('node-1', { store: stateStore1 });
        await n1.init();

        // 1. Set some data
        await n1.set('k1', V.scalar('v1'));
        const clockBefore = n1.getClock();
        await diskStore1.close(); // Ensure flushes

        // 2. "Crash" and restart
        const diskStore2 = new DiskStore({ dataDir: TEST_DIR, writeBufferSize: 1 });
        const stateStore2 = new StateStore('node-1', diskStore2);
        const n2 = createNode('node-1', { store: stateStore2 });
        await n2.init();

        // 3. Clock should be restored
        const clockAfter = n2.getClock();
        expect(compareHLC(clockAfter, clockBefore)).toBeGreaterThanOrEqual(0);

        // 4. New operation should be > old clock
        const op = await n2.set('k2', V.scalar('v2'));
        expect(compareHLC(op.clock, clockAfter)).toBeGreaterThan(0);
    });

    /**
     * TEST: Log Corruption Resilience
     * Simulating a partially written JSON line in the operations log.
     */
    test('Persistence: Should survive corrupted operation log entries', async () => {
        const diskStore = new DiskStore({ dataDir: TEST_DIR, writeBufferSize: 1 });
        await diskStore.init();

        // 1. Write some valid ops
        const op1 = { id: 'op1', type: 'set', key: 'k1', payload: V.scalar(1), clock: { wallTime: 100, logical: 0, nodeId: 'n' }, identity: 'i', deps: [], hash: 'h1' };
        await fs.appendFile(path.join(TEST_DIR, 'operations.jsonl'), JSON.stringify(op1) + '\n');

        // 2. Write CORRUPTION (broken JSON)
        await fs.appendFile(path.join(TEST_DIR, 'operations.jsonl'), '{"id": "op-corrupt", "incomplete": \n');

        // 3. Write another valid op
        const op2 = { id: 'op2', type: 'set', key: 'k2', payload: V.scalar(2), clock: { wallTime: 101, logical: 0, nodeId: 'n' }, identity: 'i', deps: [], hash: 'h2' };
        await fs.appendFile(path.join(TEST_DIR, 'operations.jsonl'), JSON.stringify(op2) + '\n');

        // 4. Initialize node with this store
        const stateStore = new StateStore('node-1', diskStore);
        const n = createNode('node-1', { store: stateStore });
        await n.init();

        // 5. Node should load k1 and k2, ignoring the corrupted line
        const v1 = n.get('k1');
        const v2 = n.get('k2');
        expect(v1).toBeDefined();
        expect(v2).toBeDefined();
        expect((v1 as any).value).toBe(1);
        expect((v2 as any).value).toBe(2);
    });

    /**
     * TEST: Atomic Snapshot Recovery
     * Ensuring that state corruption triggers a fallback to the operations log.
     */
    test('Persistence: Should recover state from logs if state file is corrupted', async () => {
        const diskStore1 = new DiskStore({ dataDir: TEST_DIR, writeBufferSize: 1 });
        const stateStore1 = new StateStore('node-1', diskStore1);
        const n1 = createNode('node-1', { store: stateStore1 });
        await n1.init();

        await n1.set('critical', V.scalar('safe'));
        await diskStore1.close();

        // Manually corrupt the state.json
        await fs.writeFile(path.join(TEST_DIR, 'state.json'), '{ "corrupt": invalid }');

        // Restart node
        const diskStore2 = new DiskStore({ dataDir: TEST_DIR, writeBufferSize: 1 });
        const stateStore2 = new StateStore('node-1', diskStore2);
        const n2 = createNode('node-1', { store: stateStore2 });
        await n2.init();

        // Should have replayed logs to find the state
        const val = n2.get('critical');
        expect(val).toBeDefined();
        expect((val as any).value).toBe('safe');
    });
});
