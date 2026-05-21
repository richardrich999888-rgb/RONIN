/**
 * KAIRON Core - AVEG Arena Tests
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { AVEGArena } from '../../src/aveg/aveg_arena';

describe('AVEGArena', () => {
    let arena: AVEGArena;

    test('should reject invalid config (sizeBytes 0)', () => {
        expect(() => new AVEGArena({ sizeBytes: 0 })).toThrow('must be positive');
    });

    test('should reject invalid config (slabSizeBytes not power of 2)', () => {
        expect(() => new AVEGArena({ sizeBytes: 1024, slabSizeBytes: 300 })).toThrow(
            'power of 2'
        );
    });

    test('should reject config sizeBytes > 1GB', () => {
        expect(() => new AVEGArena({ sizeBytes: 1024 * 1024 * 1024 + 1 })).toThrow(
            'must not exceed'
        );
    });

    test('should reject slabSizeBytes > sizeBytes', () => {
        expect(() => new AVEGArena({ sizeBytes: 1024, slabSizeBytes: 2048 })).toThrow(
            'must not exceed sizeBytes'
        );
    });

    test('should accept slabSizeBytes equal to sizeBytes (single slab)', () => {
        const a = new AVEGArena({ sizeBytes: 4096, slabSizeBytes: 4096 });
        expect(a).toBeDefined();
    });

    beforeEach(async () => {
        arena = new AVEGArena({
            sizeBytes: 1024 * 1024, // 1MB for testing
            slabSizeBytes: 1024,   // 1KB slabs
        });
        await arena.initialize();
    });

    test('should allocate memory correctly', () => {
        const size = 100;
        const view = arena.allocate(size);
        expect(view.length).toBe(size);
        expect(arena.getUsedBytes()).toBe(size);
    });

    test('should allocate multiple chunks in the same slab', () => {
        const view1 = arena.allocate(100);
        const view2 = arena.allocate(200);
        expect(view1.buffer).toBe(view2.buffer); // Same underlying ArrayBuffer
        expect(arena.getUsedBytes()).toBe(300);
    });

    test('should roll over to next slab when full', () => {
        arena.allocate(1000); // Almost fills 1KB slab
        const view2 = arena.allocate(100); // Should go to next slab
        expect(arena.getUsedBytes()).toBe(1100);

        const stats = arena.getStats();
        expect(stats.currentSlab).toBe(1);
    });

    test('should allocate and copy data', () => {
        const data = new Uint8Array([1, 2, 3, 4, 5]);
        const view = arena.allocateAndCopy(data);
        expect(view).toEqual(data);
        expect(view.buffer).not.toBe(data.buffer); // Copy, not reference
    });

    test('should throw error when out of memory', () => {
        // Each slab is 1KB. Total 1024 slabs = 1MB.
        // We can't allocate more than 1KB in a single call in this implementation.
        expect(() => arena.allocate(2048)).toThrow('Arena out of memory');
    });

    test('should reset correctly', () => {
        arena.allocate(500);
        arena.reset();
        expect(arena.getUsedBytes()).toBe(0);
        const stats = arena.getStats();
        expect(stats.currentSlab).toBe(0);
    });

    test('should allow allocate(0) and return zero-length view', () => {
        const view = arena.allocate(0);
        expect(view.length).toBe(0);
        expect(arena.getUsedBytes()).toBe(0);
    });

    test('should allocate exactly slab size then next slab', () => {
        const v1 = arena.allocate(1024); // full slab
        expect(arena.getUsedBytes()).toBe(1024);
        const v2 = arena.allocate(1);
        expect(arena.getUsedBytes()).toBe(1025);
        expect(v1.buffer).toBe(v2.buffer);
        const stats = arena.getStats();
        expect(stats.currentSlab).toBe(1);
    });

    test('should allocateAndCopy empty buffer', async () => {
        const empty = new Uint8Array(0);
        const view = arena.allocateAndCopy(empty);
        expect(view.length).toBe(0);
    });

    test('double initialize does not throw', async () => {
        await arena.initialize();
        arena.allocate(100);
        await expect(arena.initialize()).resolves.not.toThrow();
    });

    test('getStats matches getUsedBytes and getFreeBytes', () => {
        arena.allocate(300);
        const stats = arena.getStats();
        expect(stats.usedBytes).toBe(arena.getUsedBytes());
        expect(stats.freeBytes).toBe(arena.getFreeBytes());
        expect(stats.totalBytes).toBe(stats.usedBytes + stats.freeBytes);
    });

    test('allocate after reset reuses slabs', () => {
        arena.allocate(500);
        arena.reset();
        const view = arena.allocate(200);
        expect(view.length).toBe(200);
        expect(arena.getUsedBytes()).toBe(200);
        expect(arena.getStats().currentSlab).toBe(0);
    });
});
