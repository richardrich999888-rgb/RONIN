/**
 * KAIRON Core - AVEG HLC Tests
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { AVEGHLC } from '../../src/aveg/aveg_hlc';

describe('AVEGHLC', () => {
    let hlc: AVEGHLC;

    beforeEach(async () => {
        hlc = new AVEGHLC({ useHRTime: true });
        await hlc.initialize();
    });

    test('should generate monotonic timestamps', () => {
        const ts1 = hlc.now('node1');
        const ts2 = hlc.now('node1');

        expect(hlc.compare(ts1, ts2)).toBeLessThan(0);
        expect(ts2.wallTime).toBeGreaterThanOrEqual(ts1.wallTime);
    });

    test('should increment logical clock on same physical time', () => {
        // Mock getPhysicalTimeNs to return same value
        (hlc as any).getPhysicalTimeNs = jest.fn(() => BigInt(1000000));

        const ts1 = hlc.now('node1');
        const ts2 = hlc.now('node1');

        expect(ts1.wallTime).toBe(ts2.wallTime);
        expect(ts2.logical).toBe(ts1.logical + 1);
    });

    test('should merge with remote timestamps correctly', () => {
        // Mock time to be stable
        const fixedTime = BigInt(1000000);
        (hlc as any).getPhysicalTimeNs = jest.fn(() => fixedTime);

        const local = hlc.now('node1');
        const remote = {
            wallTime: local.wallTime + BigInt(1000),
            logical: 5,
            nodeId: 'node2'
        };

        const merged = hlc.receive(remote, 'node1');
        expect(merged.wallTime).toBe(remote.wallTime);
        expect(merged.logical).toBe(remote.logical + 1);
    });

    test('should track drift correctly', () => {
        // Mock time to be stable
        const fixedTime = BigInt(1000000);
        (hlc as any).getPhysicalTimeNs = jest.fn(() => fixedTime);

        const remote = {
            wallTime: fixedTime + BigInt(5000),
            logical: 0,
            nodeId: 'node2'
        };

        hlc.receive(remote, 'node1');
        expect(hlc.getDriftNs()).toBe(BigInt(5000));
    });

    test('should compare timestamps correctly', () => {
        const ts1 = { wallTime: BigInt(1000), logical: 0, nodeId: 'a' };
        const ts2 = { wallTime: BigInt(1000), logical: 1, nodeId: 'a' };
        const ts3 = { wallTime: BigInt(1001), logical: 0, nodeId: 'a' };
        const ts4 = { wallTime: BigInt(1000), logical: 0, nodeId: 'b' };

        expect(hlc.compare(ts1, ts2)).toBe(-1);
        expect(hlc.compare(ts2, ts3)).toBe(-1);
        expect(hlc.compare(ts1, ts4)).toBe(-1); // 'a' < 'b'
    });

    test('compare(a, a) returns 0', () => {
        const ts = { wallTime: BigInt(1000), logical: 1, nodeId: 'n' };
        expect(hlc.compare(ts, ts)).toBe(0);
    });

    test('toString and fromString roundtrip', () => {
        const ts = hlc.now('node1');
        const s = hlc.toString(ts);
        expect(s).toContain(ts.wallTime.toString());
        expect(s).toContain(ts.logical.toString());
        expect(s).toContain(ts.nodeId);
        const parsed = hlc.fromString(s);
        expect(parsed.wallTime).toBe(ts.wallTime);
        expect(parsed.logical).toBe(ts.logical);
        expect(parsed.nodeId).toBe(ts.nodeId);
    });

    test('receive when remote is behind local advances logical', () => {
        const fixedTime = BigInt(2000000);
        (hlc as any).getPhysicalTimeNs = jest.fn(() => fixedTime);
        const local = hlc.now('node1');
        const remote = {
            wallTime: local.wallTime - BigInt(100),
            logical: 10,
            nodeId: 'node2',
        };
        const merged = hlc.receive(remote, 'node1');
        expect(merged.wallTime).toBe(local.wallTime);
        expect(merged.logical).toBe(local.logical + 1);
    });

    test('many now() in sequence are monotonic', () => {
        const timestamps: ReturnType<AVEGHLC['now']>[] = [];
        for (let i = 0; i < 50; i++) {
            timestamps.push(hlc.now('node1'));
        }
        for (let i = 1; i < timestamps.length; i++) {
            expect(hlc.compare(timestamps[i - 1], timestamps[i])).toBeLessThanOrEqual(0);
        }
    });
});
