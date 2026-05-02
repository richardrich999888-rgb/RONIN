/**
 * NOVEL COMPONENT #2: KV-Cache-Entry CRDT
 */
import { HLC, HLCTimestamp, maxHLC, compareHLC, LWWRegister } from '../core/types';

export interface AccessMetadata {
    accessCount: number;
    lastAccessedAt: HLCTimestamp;
    accessingNodes: Set<string>; // For fanout tracking
    lastAccessTime: HLCTimestamp; // Alias for lastAccessedAt
}

export interface KVCacheEntryCRDT {
    tokenSequence: number[];
    cacheKey: string; // Hash of tokens
    keyTensorRef: string;
    valueTensorRef: string;
    sizeBytes: number;
    modelId: string;
    creatingNode: string;
    createdAt: HLCTimestamp;

    // Mutable metadata
    accessMetadata: AccessMetadata;

    // Computed priority for sync
    syncPriority: number;
}

export interface KVCacheStateCRDT {
    modelId: string;
    entries: Map<string, KVCacheEntryCRDT>;
}

export function createKVCacheState(modelId: string): KVCacheStateCRDT {
    return {
        modelId,
        entries: new Map()
    };
}

export function createKVCacheEntry(
    tokens: number[],
    keyRef: string,
    valRef: string,
    size: number,
    model: string,
    node: string,
    ts: HLCTimestamp
): KVCacheEntryCRDT {
    return {
        tokenSequence: tokens,
        cacheKey: hashTokens(tokens),
        keyTensorRef: keyRef,
        valueTensorRef: valRef,
        sizeBytes: size,
        modelId: model,
        creatingNode: node,
        createdAt: ts,
        accessMetadata: {
            accessCount: 1,
            lastAccessedAt: ts,
            lastAccessTime: ts,
            accessingNodes: new Set([node])
        },
        syncPriority: 0
    };
}

export function addCacheEntry(state: KVCacheStateCRDT, entry: KVCacheEntryCRDT): KVCacheStateCRDT {
    const existing = state.entries.get(entry.cacheKey);
    const finalEntry = existing ? mergeKVCacheEntry(existing, entry) : entry;

    // Immutable map update
    const newEntries = new Map(state.entries);
    newEntries.set(finalEntry.cacheKey, finalEntry);
    return { ...state, entries: newEntries };
}

export function mergeKVCacheEntry(local: KVCacheEntryCRDT, remote: KVCacheEntryCRDT): KVCacheEntryCRDT {
    // 1. Merge metadata (CRDT G-Counter + LWW)
    const accessCount = local.accessMetadata.accessCount + remote.accessMetadata.accessCount; // Simplified G-Counter
    const lastAccess = maxHLC(local.accessMetadata.lastAccessedAt, remote.accessMetadata.lastAccessedAt);
    const nodes = new Set([...local.accessMetadata.accessingNodes, ...remote.accessMetadata.accessingNodes]);

    // 2. Prefix Optimization (Conceptual - if we had prefix tree structure)
    // For now, simple LWW on tensor refs if they differ (shouldn't for same hash)

    return {
        ...local,
        accessMetadata: {
            accessCount,
            lastAccessedAt: lastAccess,
            lastAccessTime: lastAccess,
            accessingNodes: nodes
        },
        syncPriority: computePriority(accessCount, lastAccess, nodes.size)
    };
}

export interface PrefixMatch {
    entry: KVCacheEntryCRDT;
    prefixLength: number;
}

export function findPrefixMatches(state: KVCacheStateCRDT, tokens: number[]): PrefixMatch[] {
    const matches: PrefixMatch[] = [];

    for (const entry of state.entries.values()) {
        const len = commonPrefixLength(entry.tokenSequence, tokens);
        if (len > 0) {
            matches.push({ entry, prefixLength: len });
        }
    }

    // Sort by length desc
    return matches.sort((a, b) => b.prefixLength - a.prefixLength);
}

// Helpers
function hashTokens(tokens: number[]): string {
    return tokens.join(','); // Simple hash for demo
}

function commonPrefixLength(a: number[], b: number[]): number {
    let i = 0;
    while (i < a.length && i < b.length && a[i] === b[i]) i++;
    return i;
}

function computePriority(count: number, lastAccess: HLCTimestamp, fanout: number): number {
    // Basic scoring
    const age = Date.now() - lastAccess.physicalTime;
    const recency = Math.max(0, 1 - age / 60000);
    return (count * 0.5) + (recency * 10) + fanout;
}

export function estimateCacheHitRatio(matches: PrefixMatch[], totalTokens: number): number {
    if (matches.length === 0) return 0;
    return matches[0].prefixLength / totalTokens;
}
