/**
 * KAIRON Core - AVEG Bridge Integration Tests
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { AVEGBridge } from '../../src/aveg/aveg_bridge';

describe('AVEGBridge', () => {
    let bridge: AVEGBridge;

    beforeEach(() => {
        bridge = new AVEGBridge({
            arena: { sizeBytes: 1024 * 1024, slabSizeBytes: 4096 },
            transport: { batchSize: 2, queueDepth: 10, maxPayloadBytes: 1024 },
        });
    });

    test('should not be available before initialize', () => {
        expect(bridge.isAvailable()).toBe(false);
        expect(bridge.getMetrics().arenaUsedBytes).toBe(0);
        expect(bridge.getMetrics().transportLatencyNs).toBe(BigInt(0));
    });

    test('should throw on allocate before initialize', () => {
        expect(() => bridge.allocate(64)).toThrow('AVEG not initialized');
    });

    test('should throw on now/send/sign before initialize', async () => {
        expect(() => bridge.now('node1')).toThrow('AVEG not initialized');
        expect(() => bridge.sign(new Uint8Array(1))).toThrow('AVEG not initialized');
        await expect(bridge.send('node2', new Uint8Array(1))).rejects.toThrow('AVEG not initialized');
    });

    test('should initialize and expose subsystems', async () => {
        await bridge.initialize();
        expect(bridge.isAvailable()).toBe(true);
        expect(bridge.getArena()).toBeDefined();
        expect(bridge.getTransport()).toBeDefined();
        expect(bridge.getHLC()).toBeDefined();
        expect(bridge.getSecurity()).toBeDefined();
    });

    test('should allocate after initialize', async () => {
        await bridge.initialize();
        const buf = bridge.allocate(128);
        expect(buf.length).toBe(128);
        const m = bridge.getMetrics();
        expect(m.arenaUsedBytes).toBe(128);
        expect(m.arenaFreeBytes).toBe(1024 * 1024 - 128);
    });

    test('should now() and send() after initialize', async () => {
        await bridge.initialize();
        const ts = bridge.now('node1');
        expect(ts.nodeId).toBe('node1');
        expect(ts.wallTime).toBeGreaterThan(BigInt(0));
        await bridge.send('node2', new Uint8Array([1, 2, 3]));
        const m = bridge.getMetrics();
        expect(m.transportLatencyNs).toBeGreaterThanOrEqual(BigInt(0));
    });

    test('should sign after initialize', async () => {
        await bridge.initialize();
        const data = new Uint8Array([1, 2, 3]);
        const sig = bridge.sign(data);
        expect(sig.length).toBe(32); // HMAC-SHA256
    });

    test('shutdown should be idempotent', async () => {
        await bridge.initialize();
        await bridge.shutdown();
        expect(bridge.isAvailable()).toBe(false);
        await bridge.shutdown(); // no throw
        expect(bridge.isAvailable()).toBe(false);
    });

    test('shutdown should clear arena and transport', async () => {
        await bridge.initialize();
        bridge.allocate(256);
        await bridge.shutdown();
        const m = bridge.getMetrics();
        expect(m.arenaUsedBytes).toBe(0);
        expect(m.arenaFreeBytes).toBe(0);
    });

    test('enabled: false keeps isAvailable false after initialize', async () => {
        const disabled = new AVEGBridge({
            enabled: false,
            arena: { sizeBytes: 1024 * 1024 },
            transport: { maxPayloadBytes: 1024 },
        });
        await disabled.initialize();
        expect(disabled.isAvailable()).toBe(false);
    });

    test('getArena/getTransport/getHLC/getSecurity available before init', () => {
        expect(bridge.getArena()).toBeDefined();
        expect(bridge.getTransport()).toBeDefined();
        expect(bridge.getHLC()).toBeDefined();
        expect(bridge.getSecurity()).toBeDefined();
    });

    test('allocate(0) through bridge returns zero-length view', async () => {
        await bridge.initialize();
        const buf = bridge.allocate(0);
        expect(buf.length).toBe(0);
        expect(bridge.getMetrics().arenaUsedBytes).toBe(0);
    });

    test('metrics reflect arena and transport activity', async () => {
        await bridge.initialize();
        bridge.allocate(512);
        await bridge.send('node2', new Uint8Array(64));
        const m = bridge.getMetrics();
        expect(m.arenaUsedBytes).toBe(512);
        expect(m.arenaFreeBytes).toBe(1024 * 1024 - 512);
        expect(m.transportLatencyNs).toBeGreaterThanOrEqual(BigInt(0));
    });

    test('bridge send rejects payload over transport maxPayloadBytes', async () => {
        await bridge.initialize();
        const oversized = new Uint8Array(1025); // config maxPayloadBytes is 1024
        await expect(bridge.send('node2', oversized)).rejects.toThrow('exceeds maxPayloadBytes');
    });
});
