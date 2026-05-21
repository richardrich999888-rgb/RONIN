/**
 * KAIRON Core - AVEG Extensive Tests
 * Stress, concurrency, integration, and edge-case coverage.
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { AVEGArena } from '../../src/aveg/aveg_arena';
import { AVEGTransport } from '../../src/aveg/aveg_transport';
import { AVEGHLC } from '../../src/aveg/aveg_hlc';
import { AVEGSecurity } from '../../src/aveg/aveg_security';
import { AVEGBridge } from '../../src/aveg/aveg_bridge';

describe('AVEG Extensive - Arena', () => {
    test('stress: many small allocations until full', async () => {
        const arena = new AVEGArena({ sizeBytes: 64 * 1024, slabSizeBytes: 4096 });
        await arena.initialize();
        const slabSize = 4096;
        let count = 0;
        try {
            while (true) {
                arena.allocate(64);
                count++;
            }
        } catch (e) {
            expect((e as Error).message).toBe('Arena out of memory');
        }
        expect(count).toBeGreaterThan(0);
        expect(arena.getUsedBytes()).toBe(count * 64);
    });

    test('stress: allocate exact slab-sized chunks', async () => {
        const arena = new AVEGArena({ sizeBytes: 4096 * 10, slabSizeBytes: 4096 });
        await arena.initialize();
        for (let i = 0; i < 10; i++) {
            const view = arena.allocate(4096);
            expect(view.length).toBe(4096);
        }
        expect(arena.getUsedBytes()).toBe(4096 * 10);
        expect(() => arena.allocate(1)).toThrow('Arena out of memory');
    });

    test('stress: repeated reset and allocate', async () => {
        const arena = new AVEGArena({ sizeBytes: 32 * 1024, slabSizeBytes: 1024 });
        await arena.initialize();
        for (let round = 0; round < 20; round++) {
            arena.reset();
            for (let i = 0; i < 10; i++) {
                arena.allocate(64);
            }
            expect(arena.getUsedBytes()).toBe(640);
        }
    });

    test('data integrity: written data survives in arena view', async () => {
        const arena = new AVEGArena({ sizeBytes: 1024 * 1024, slabSizeBytes: 4096 });
        await arena.initialize();
        const payload = new Uint8Array(256);
        for (let i = 0; i < 256; i++) payload[i] = i;
        const view = arena.allocateAndCopy(payload);
        for (let i = 0; i < 256; i++) {
            expect(view[i]).toBe(i);
        }
    });
});

describe('AVEG Extensive - Transport', () => {
    test('stress: many concurrent sends', async () => {
        const transport = new AVEGTransport({
            batchSize: 16,
            queueDepth: 1024,
            maxPayloadBytes: 1024,
        });
        await transport.initialize();
        const promises: Promise<void>[] = [];
        for (let i = 0; i < 200; i++) {
            promises.push(transport.send(`node-${i % 10}`, new Uint8Array([i & 0xff])));
        }
        await Promise.all(promises);
        const stats = transport.getStats();
        expect(stats.pendingOps).toBe(0);
        await transport.shutdown();
    });

    test('stress: send then receive in loop', async () => {
        const transport = new AVEGTransport({ batchSize: 1, maxPayloadBytes: 64 });
        await transport.initialize();
        for (let i = 0; i < 50; i++) {
            await transport.send('node', new Uint8Array([i]));
            const result = await transport.receive(1);
            expect(result).toBeNull(); // simulated
        }
        await transport.shutdown();
    });
});

describe('AVEG Extensive - HLC', () => {
    test('stress: rapid now() and compare ordering', async () => {
        const hlc = new AVEGHLC({ useHRTime: true });
        await hlc.initialize();
        const list: ReturnType<AVEGHLC['now']>[] = [];
        for (let i = 0; i < 500; i++) {
            list.push(hlc.now('n'));
        }
        for (let i = 1; i < list.length; i++) {
            expect(hlc.compare(list[i - 1], list[i])).toBeLessThanOrEqual(0);
        }
    });

    test('stress: many receive() merges', async () => {
        const hlc = new AVEGHLC({ useHRTime: true });
        await hlc.initialize();
        let last = hlc.now('local');
        for (let i = 0; i < 100; i++) {
            const remote = {
                wallTime: last.wallTime + BigInt(i),
                logical: i,
                nodeId: 'remote',
            };
            last = hlc.receive(remote, 'local');
        }
        expect(last.wallTime).toBeGreaterThan(BigInt(0));
    });

    test('fromString with invalid BigInt throws', () => {
        const hlc = new AVEGHLC();
        expect(() => hlc.fromString('x:0:n')).toThrow(); // invalid BigInt
    });
});

describe('AVEG Extensive - Security', () => {
    test('stress: many sign/verify cycles', async () => {
        const security = new AVEGSecurity();
        await security.initialize();
        for (let i = 0; i < 100; i++) {
            const data = new Uint8Array(64);
            data[0] = i;
            const sig = security.sign(data);
            expect(security.verify(data, sig)).toBe(true);
        }
    });

    test('signedTimestamp uniqueness over time', async () => {
        const security = new AVEGSecurity();
        await security.initialize();
        const ts1 = security.signedTimestamp();
        await new Promise((r) => setTimeout(r, 2));
        const ts2 = security.signedTimestamp();
        expect(ts1.timestamp).toBeLessThanOrEqual(ts2.timestamp);
        expect(ts1.signature).not.toEqual(ts2.signature);
    });
});

describe('AVEG Extensive - Bridge integration', () => {
    test('full lifecycle: init, allocate, send, sign, now, metrics, shutdown', async () => {
        const bridge = new AVEGBridge({
            arena: { sizeBytes: 256 * 1024, slabSizeBytes: 4096 },
            transport: { batchSize: 4, maxPayloadBytes: 512 },
        });
        expect(bridge.isAvailable()).toBe(false);
        await bridge.initialize();
        expect(bridge.isAvailable()).toBe(true);

        const buf = bridge.allocate(128);
        buf.set([1, 2, 3]);
        const ts = bridge.now('node1');
        await bridge.send('node2', buf.slice(0, 3));
        const sig = bridge.sign(buf);
        expect(sig.length).toBe(32);

        const m = bridge.getMetrics();
        expect(m.arenaUsedBytes).toBe(128);
        expect(m.arenaFreeBytes).toBe(256 * 1024 - 128);

        await bridge.shutdown();
        expect(bridge.isAvailable()).toBe(false);
        const m2 = bridge.getMetrics();
        expect(m2.arenaUsedBytes).toBe(0);
    });

    test('stress: parallel allocate and send', async () => {
        const bridge = new AVEGBridge({
            arena: { sizeBytes: 512 * 1024, slabSizeBytes: 4096 },
            transport: { batchSize: 8, maxPayloadBytes: 256 },
        });
        await bridge.initialize();
        const allocPromises: Promise<void>[] = [];
        const sendPromises: Promise<void>[] = [];
        for (let i = 0; i < 30; i++) {
            allocPromises.push(
                (async () => {
                    const b = bridge.allocate(64);
                    b[0] = i;
                })()
            );
            sendPromises.push(bridge.send('node', new Uint8Array([i])));
        }
        await Promise.all(allocPromises);
        await Promise.all(sendPromises);
        const m = bridge.getMetrics();
        expect(m.arenaUsedBytes).toBe(30 * 64);
        await bridge.shutdown();
    });

    test('shutdown while send pending completes gracefully', async () => {
        const bridge = new AVEGBridge({
            arena: { sizeBytes: 1024 * 1024 },
            transport: { batchSize: 10, queueDepth: 10 },
        });
        await bridge.initialize();
        const sendPromise = bridge.send('node', new Uint8Array(1));
        await bridge.shutdown();
        await expect(sendPromise).resolves.not.toThrow();
    });

    test('multiple bridges isolated', async () => {
        const b1 = new AVEGBridge({
            arena: { sizeBytes: 1024 * 1024 },
            transport: { maxPayloadBytes: 1024 },
        });
        const b2 = new AVEGBridge({
            arena: { sizeBytes: 512 * 1024 },
            transport: { maxPayloadBytes: 512 },
        });
        await b1.initialize();
        await b2.initialize();
        b1.allocate(100);
        b2.allocate(200);
        expect(b1.getMetrics().arenaUsedBytes).toBe(100);
        expect(b2.getMetrics().arenaUsedBytes).toBe(200);
        await b1.shutdown();
        expect(b2.getMetrics().arenaUsedBytes).toBe(200);
        await b2.shutdown();
    });
});
