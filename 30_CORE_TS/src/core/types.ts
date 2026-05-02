/**
 * KAIRON Core Types
 * 
 * Foundation types used across all KAIRON components.
 * These are NOT patentable (prior art exists).
 * The NOVEL components build on these primitives.
 * 
 * @module kairon/core/types
 */

// ============================================================================
// VECTOR & MATH TYPES
// ============================================================================

/**
 * 3D Vector for spatial computations.
 */
export interface Vector3 {
    readonly x: number;
    readonly y: number;
    readonly z: number;
}

/**
 * Quaternion for rotation representation.
 * Avoids gimbal lock issues with Euler angles.
 */
export interface Quaternion {
    readonly x: number;
    readonly y: number;
    readonly z: number;
    readonly w: number;
}

// ============================================================================
// HYBRID LOGICAL CLOCK (Prior Art: Kulkarni 2014)
// ============================================================================

/**
 * Hybrid Logical Clock value.
 * Combines physical time with logical counter for causal ordering.
 * 
 * PRIOR ART: This structure is from Kulkarni et al. 2014.
 * We DO NOT claim the HLC itself as novel.
 */
export interface HLCTimestamp {
    /** Physical wall-clock time in milliseconds since epoch */
    readonly physicalTime: number;

    /** Logical counter for ordering events at same physical time */
    readonly logicalCounter: number;

    /** Unique identifier of the node that generated this timestamp */
    readonly nodeId: string;
}

/**
 * Compare two HLC timestamps.
 * Returns -1 if a < b, 0 if equal, 1 if a > b.
 */
export function compareHLC(a: HLCTimestamp, b: HLCTimestamp): number {
    if (a.physicalTime !== b.physicalTime) {
        return a.physicalTime < b.physicalTime ? -1 : 1;
    }
    if (a.logicalCounter !== b.logicalCounter) {
        return a.logicalCounter < b.logicalCounter ? -1 : 1;
    }
    return a.nodeId.localeCompare(b.nodeId);
}

/**
 * Return the maximum of two HLC timestamps.
 */
export function maxHLC(a: HLCTimestamp, b: HLCTimestamp): HLCTimestamp {
    return compareHLC(a, b) >= 0 ? a : b;
}

/**
 * Hybrid Logical Clock implementation.
 * 
 * PRIOR ART: Algorithm from Kulkarni et al. 2014.
 */
export class HLC {
    private physicalTime: number = 0;
    private logicalCounter: number = 0;

    constructor(private readonly nodeId: string) { }

    /**
     * Generate a new timestamp for a local event.
     */
    now(): HLCTimestamp {
        const wallTime = Date.now();

        if (wallTime > this.physicalTime) {
            this.physicalTime = wallTime;
            this.logicalCounter = 0;
        } else {
            this.logicalCounter++;
        }

        return {
            physicalTime: this.physicalTime,
            logicalCounter: this.logicalCounter,
            nodeId: this.nodeId,
        };
    }

    /**
     * Update clock based on received timestamp.
     */
    receive(remote: HLCTimestamp): HLCTimestamp {
        const wallTime = Date.now();
        const maxPhysical = Math.max(wallTime, this.physicalTime, remote.physicalTime);

        if (maxPhysical === this.physicalTime && maxPhysical === remote.physicalTime) {
            this.logicalCounter = Math.max(this.logicalCounter, remote.logicalCounter) + 1;
        } else if (maxPhysical === this.physicalTime) {
            this.logicalCounter++;
        } else if (maxPhysical === remote.physicalTime) {
            this.logicalCounter = remote.logicalCounter + 1;
        } else {
            this.logicalCounter = 0;
        }

        this.physicalTime = maxPhysical;

        return {
            physicalTime: this.physicalTime,
            logicalCounter: this.logicalCounter,
            nodeId: this.nodeId,
        };
    }

    /**
     * Get current node ID.
     */
    getNodeId(): string {
        return this.nodeId;
    }
}

// ============================================================================
// CRDT BASE TYPES (Prior Art: Shapiro 2011)
// ============================================================================

/**
 * Base interface for all CRDT types.
 * Provides merge operation that must be:
 * - Commutative: merge(a, b) = merge(b, a)
 * - Associative: merge(merge(a, b), c) = merge(a, merge(b, c))
 * - Idempotent: merge(a, a) = a
 */
export interface CRDT<T> {
    /** Merge with another replica's state */
    merge(other: T): T;

    /** Clone the current state */
    clone(): T;
}

/**
 * LWW-Register: Last-Writer-Wins Register.
 * PRIOR ART: Shapiro et al. 2011.
 */
export interface LWWRegister<T> {
    value: T;
    timestamp: HLCTimestamp;
}

/**
 * Merge two LWW-Registers.
 */
export function mergeLWW<T>(local: LWWRegister<T>, remote: LWWRegister<T>): LWWRegister<T> {
    return compareHLC(remote.timestamp, local.timestamp) > 0 ? remote : local;
}

/**
 * G-Counter: Grow-only Counter.
 * PRIOR ART: Shapiro et al. 2011.
 */
export interface GCounter {
    counts: Map<string, number>;
}

/**
 * Merge two G-Counters.
 */
export function mergeGCounter(local: GCounter, remote: GCounter): GCounter {
    const merged = new Map<string, number>(local.counts);

    for (const [nodeId, count] of remote.counts) {
        merged.set(nodeId, Math.max(merged.get(nodeId) ?? 0, count));
    }

    return { counts: merged };
}

/**
 * Get total value of G-Counter.
 */
export function gCounterValue(counter: GCounter): number {
    let total = 0;
    for (const count of counter.counts.values()) {
        total += count;
    }
    return total;
}

/**
 * OR-Set element with unique tag.
 */
export interface ORSetElement<T> {
    value: T;
    addTag: string;  // Unique identifier for this add operation
    removed: boolean;
}

/**
 * OR-Set: Observed-Remove Set.
 * PRIOR ART: Shapiro et al. 2011.
 */
export interface ORSet<T> {
    elements: Map<string, ORSetElement<T>>;
}

/**
 * Create empty OR-Set.
 */
export function createORSet<T>(): ORSet<T> {
    return { elements: new Map() };
}

/**
 * Add element to OR-Set.
 */
export function orSetAdd<T>(
    set: ORSet<T>,
    value: T,
    nodeId: string
): ORSet<T> {
    const tag = `${nodeId}:${Date.now()}:${Math.random().toString(36).slice(2)}`;
    const newElements = new Map(set.elements);
    newElements.set(tag, { value, addTag: tag, removed: false });
    return { elements: newElements };
}

/**
 * Remove element from OR-Set by value.
 */
export function orSetRemove<T>(
    set: ORSet<T>,
    value: T,
    equals: (a: T, b: T) => boolean = (a, b) => a === b
): ORSet<T> {
    const newElements = new Map(set.elements);

    for (const [tag, element] of newElements) {
        if (equals(element.value, value) && !element.removed) {
            newElements.set(tag, { ...element, removed: true });
        }
    }

    return { elements: newElements };
}

/**
 * Merge two OR-Sets.
 */
export function mergeORSet<T>(local: ORSet<T>, remote: ORSet<T>): ORSet<T> {
    const merged = new Map(local.elements);

    for (const [tag, remoteElement] of remote.elements) {
        const localElement = merged.get(tag);

        if (!localElement) {
            merged.set(tag, remoteElement);
        } else {
            // If either side removed, it's removed
            merged.set(tag, {
                ...localElement,
                removed: localElement.removed || remoteElement.removed,
            });
        }
    }

    return { elements: merged };
}

/**
 * Get active (non-removed) elements from OR-Set.
 */
export function orSetValues<T>(set: ORSet<T>): T[] {
    const values: T[] = [];
    for (const element of set.elements.values()) {
        if (!element.removed) {
            values.push(element.value);
        }
    }
    return values;
}

// ============================================================================
// RESULT TYPES
// ============================================================================

/**
 * Result type for operations that can fail.
 */
export type Result<T, E = Error> =
    | { ok: true; value: T }
    | { ok: false; error: E };

/**
 * Create success result.
 */
export function ok<T>(value: T): Result<T, never> {
    return { ok: true, value };
}

/**
 * Create error result.
 */
export function err<E>(error: E): Result<never, E> {
    return { ok: false, error };
}
