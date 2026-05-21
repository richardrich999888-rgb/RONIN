/**
 * KAIRON Core - AVEG Transport Tests
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { AVEGTransport } from '../../src/aveg/aveg_transport';

describe('AVEGTransport', () => {
    let transport: AVEGTransport;

    beforeEach(async () => {
        transport = new AVEGTransport({
            batchSize: 2,
            queueDepth: 10
        });
        await transport.initialize();
    });

    test('should send data asynchronously', async () => {
        const data = new Uint8Array([1, 2, 3]);
        const promise = transport.send('node2', data);

        // Should not resolve immediately because batchSize is 2
        let resolved = false;
        promise.then(() => { resolved = true; });

        await new Promise(r => setImmediate(r));
        expect(resolved).toBe(true); // Should be resolved by setImmediate flush
    });

    test('should flush batch when full', async () => {
        const data = new Uint8Array([1]);
        const p1 = transport.send('node2', data);
        const p2 = transport.send('node2', data);

        await Promise.all([p1, p2]);
        const stats = transport.getStats();
        expect(stats.pendingOps).toBe(0);
    });

    test('should track latency and stats', async () => {
        await transport.send('node2', new Uint8Array([1]));

        expect(transport.getLatencyNs()).toBeGreaterThan(BigInt(0));
        const connStats = transport.getConnectionStats('node2');
        expect(connStats?.latencyNs).toBe(transport.getLatencyNs());
    });

    test('should handle shutdown correctly', async () => {
        transport.send('node2', new Uint8Array([1]));
        await transport.shutdown();

        const stats = transport.getStats();
        expect(stats.pendingOps).toBe(0);
    });

    test('should reject empty target', async () => {
        await expect(transport.send('', new Uint8Array(1))).rejects.toThrow('invalid target');
    });

    test('should reject payload exceeding maxPayloadBytes', async () => {
        const big = new Uint8Array(65 * 1024); // default max is 64KB
        await expect(transport.send('node2', big)).rejects.toThrow('exceeds maxPayloadBytes');
    });

    test('receive() before init throws', async () => {
        const t = new AVEGTransport();
        await expect(t.receive(100)).rejects.toThrow('Transport not initialized');
    });

    test('send after shutdown throws', async () => {
        await transport.shutdown();
        await expect(transport.send('node2', new Uint8Array(1))).rejects.toThrow(
            'Transport not initialized'
        );
    });

    test('should reject target longer than 256 chars', async () => {
        const longTarget = 'n'.repeat(257);
        await expect(transport.send(longTarget, new Uint8Array(1))).rejects.toThrow(
            'invalid target'
        );
    });

    test('custom maxPayloadBytes is enforced', async () => {
        const t = new AVEGTransport({ maxPayloadBytes: 100 });
        await t.initialize();
        await expect(t.send('node2', new Uint8Array(101))).rejects.toThrow('exceeds maxPayloadBytes');
        await t.send('node2', new Uint8Array(100));
        await t.shutdown();
    });

    test('getStats reflects multiple targets', async () => {
        await transport.send('node-a', new Uint8Array([1]));
        await transport.send('node-b', new Uint8Array([2]));
        const stats = transport.getStats();
        expect(stats.activeConnections).toBe(2);
        expect(transport.getConnectionStats('node-a')).toBeDefined();
        expect(transport.getConnectionStats('node-b')).toBeDefined();
    });

    test('receive() returns null when no message (simulated)', async () => {
        const result = await transport.receive(10);
        expect(result).toBeNull();
    });

    test('daemonEndpoint in config does not crash', async () => {
        const t = new AVEGTransport({
            daemonEndpoint: { host: '127.0.0.1', port: 9740 },
        });
        await t.initialize();
        await t.send('node2', new Uint8Array([1]));
        await t.shutdown();
    });
});
