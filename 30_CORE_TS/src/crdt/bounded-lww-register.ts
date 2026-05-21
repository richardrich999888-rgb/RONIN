/**
 * NOVEL COMPONENT #1: Bounded-LWW-Register CRDT
 */
import { HLC, HLCTimestamp, LWWRegister, Result, compareHLC } from '../core/types';

export interface NumericBounds {
    min?: number;
    max?: number;
}

export interface RateBounds {
    maxDeltaPerMs: number;
}

export interface BoundedLWWConfig<T> {
    mode: 'reject' | 'clamp';
    numericBounds?: NumericBounds;
    rateBounds?: RateBounds;
    customValidator?: (value: T) => boolean;
}

export interface BoundedLWWRegister<T> extends LWWRegister<T> {
    bounds: BoundedLWWConfig<T>;
    rejectedUpdateCount: number;
    merge(other: BoundedLWWRegister<T>): BoundedLWWRegister<T>;
}

export function createBoundedLWW<T>(
    value: T,
    timestamp: HLCTimestamp,
    config: BoundedLWWConfig<T>
): BoundedLWWRegister<T> {
    return {
        value,
        timestamp,
        bounds: config,
        rejectedUpdateCount: 0,
        merge(other: BoundedLWWRegister<T>): BoundedLWWRegister<T> {
            return mergeBoundedLWW(this, other);
        }
    };
}

export function mergeBoundedLWW<T>(
    local: BoundedLWWRegister<T>,
    remote: BoundedLWWRegister<T>
): BoundedLWWRegister<T> {
    // If remote is not strictly newer, keep local
    if (compareHLC(remote.timestamp, local.timestamp) <= 0) {
        return local;
    }

    // VALIDATION LOGIC
    // 1. Numeric Bounds
    if (typeof remote.value === 'number') {
        const val = remote.value as number;
        const { min, max } = local.bounds.numericBounds || {};

        if (min !== undefined && val < min) {
            if (local.bounds.mode === 'reject') return { ...local, rejectedUpdateCount: local.rejectedUpdateCount + 1 };
            // Clamp
            const clamped = min as unknown as T;
            return { ...remote, value: clamped };
        }
        if (max !== undefined && val > max) {
            if (local.bounds.mode === 'reject') return { ...local, rejectedUpdateCount: local.rejectedUpdateCount + 1 };
            // Clamp
            const clamped = max as unknown as T;
            return { ...remote, value: clamped };
        }
    }

    // 2. Rate Limits
    if (local.bounds.rateBounds && typeof remote.value === 'number' && typeof local.value === 'number') {
        const timeDelta = remote.timestamp.physicalTime - local.timestamp.physicalTime;
        if (timeDelta > 0) {
            const valueDelta = Math.abs((remote.value as number) - (local.value as number));
            const maxChange = timeDelta * local.bounds.rateBounds.maxDeltaPerMs;
            if (valueDelta > maxChange) {
                // Reject rate violation
                return { ...local, rejectedUpdateCount: local.rejectedUpdateCount + 1 };
            }
        }
    }

    // 3. Vector3 Rate Limits (Position)
    if (local.bounds.rateBounds && isVector3(remote.value) && isVector3(local.value)) {
        const timeDelta = remote.timestamp.physicalTime - local.timestamp.physicalTime;
        if (timeDelta > 0) {
            const dist = vectorDistance(local.value as any, remote.value as any);
            const maxChange = timeDelta * local.bounds.rateBounds.maxDeltaPerMs;
            if (dist > maxChange) {
                return { ...local, rejectedUpdateCount: local.rejectedUpdateCount + 1 };
            }
        }
    }

    // Accept update
    return remote;
}

export function setBoundedLWW<T>(
    register: BoundedLWWRegister<T>,
    newValue: T,
    timestamp: HLCTimestamp
): Result<BoundedLWWRegister<T>> {
    // Create temp remote to reuse validation logic in merge
    const potential = { ...register, value: newValue, timestamp };
    const merged = mergeBoundedLWW(register, potential);

    // If timestamp didn't update (and we passed a newer one), it was rejected
    if (merged.timestamp === register.timestamp && compareHLC(timestamp, register.timestamp) > 0) {
        return { ok: false, error: new Error('Update rejected: rate or bounds exceeded') };
    }
    return { ok: true, value: merged };
}

// Helpers
import { Vector3 } from '../core/types';

function isVector3(v: any): v is Vector3 {
    return typeof v === 'object' && v !== null && 'x' in v && 'y' in v && 'z' in v;
}

function vectorDistance(a: Vector3, b: Vector3): number {
    const dx = a.x - b.x;
    const dy = a.y - b.y;
    const dz = a.z - b.z;
    return Math.sqrt(dx * dx + dy * dy + dz * dz);
}

export function createPositionRegister(
    initial: Vector3,
    ts: HLCTimestamp,
    maxVelocityMps: number
) {
    // maxVelocityMps (meters per sec) -> meters per millisecond = Mps / 1000
    return createBoundedLWW(initial, ts, {
        mode: 'reject',
        rateBounds: { maxDeltaPerMs: maxVelocityMps / 1000 }
    });
}
