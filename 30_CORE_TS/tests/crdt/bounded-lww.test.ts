// using jest globals
import { HLC, HLCTimestamp } from '../../src/core/types';
import {
    createBoundedLWW,
    mergeBoundedLWW,
    setBoundedLWW,
    createPositionRegister
} from '../../src/crdt/bounded-lww-register';

describe('Bounded-LWW-Register', () => {
    const hlc = new HLC('node-test');

    describe('Bounds Checking', () => {
        it('should accept values within bounds', () => {
            const ts = hlc.now();
            const register = createBoundedLWW(50, ts, {
                mode: 'reject',
                numericBounds: { min: 0, max: 100 }
            });

            const updateTs = hlc.now();
            const result = setBoundedLWW(register, 75, updateTs);

            expect(result.ok).toBe(true);
            if (result.ok) {
                expect(result.value.value).toBe(75);
            }
        });

        it('should reject values outside bounds', () => {
            const ts = hlc.now();
            const register = createBoundedLWW(50, ts, {
                mode: 'reject',
                numericBounds: { min: 0, max: 100 }
            });

            const updateTs = hlc.now();
            const result = setBoundedLWW(register, 150, updateTs);

            expect(result.ok).toBe(false);
            if (!result.ok) {
                expect(result.error).toBeDefined();
            }
        });

        it('should clamp values in clamp mode', () => {
            const ts = hlc.now();
            const register = createBoundedLWW(50, ts, {
                mode: 'clamp',
                numericBounds: { min: 0, max: 100 }
            });

            const updateTs = hlc.now();
            const result = setBoundedLWW(register, 150, updateTs);

            expect(result.ok).toBe(true);
            if (result.ok) {
                expect(result.value.value).toBe(100); // Clamped to max
            }
        });
    });

    describe('Rate Limiting (Physical Plausibility)', () => {
        it('should reject impossible velocity updates', () => {
            // Create position register with max 10 m/s velocity
            const t0 = { physicalTime: 1000, logicalCounter: 0, nodeId: 'node-1' };
            const startPos = { x: 0, y: 0, z: 0 };
            const register = createPositionRegister(startPos, t0, 10.0);

            // Attempt moving 100m in 1 second (100 m/s > 10 m/s limit)
            const t1 = { physicalTime: 2000, logicalCounter: 0, nodeId: 'node-2' };
            const impossiblePos = { x: 100, y: 0, z: 0 };
            const remote = createPositionRegister(impossiblePos, t1, 10.0);

            const merged = mergeBoundedLWW(register, remote);

            // Should be rejected (keep original value)
            expect(merged.value).toEqual(startPos);
            expect(merged.rejectedUpdateCount).toBe(1);
        });

        it('should accept plausible velocity updates', () => {
            const t0 = { physicalTime: 1000, logicalCounter: 0, nodeId: 'node-1' };
            const startPos = { x: 0, y: 0, z: 0 };
            const register = createPositionRegister(startPos, t0, 10.0);

            // Attempt moving 5m in 1 second (5 m/s < 10 m/s limit)
            const t1 = { physicalTime: 2000, logicalCounter: 0, nodeId: 'node-2' };
            const plausiblePos = { x: 5, y: 0, z: 0 };
            const remote = createPositionRegister(plausiblePos, t1, 10.0);

            const merged = mergeBoundedLWW(register, remote);

            expect(merged.value).toEqual(plausiblePos);
        });
    });
});
