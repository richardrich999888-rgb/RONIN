// using jest globals
import { HLC } from '../../src/core/types';
import {
    createKVCacheState,
    createKVCacheEntry,
    addCacheEntry,
    findPrefixMatches,
    mergeKVCacheEntry
} from '../../src/crdt/kv-cache-entry';

describe('KV-Cache-Entry CRDT', () => {
    const hlc = new HLC('node-test');

    describe('Prefix-Aware Operations', () => {
        it('should find longest prefix match', () => {
            let state = createKVCacheState('llama-70b');
            const ts = hlc.now();

            // Add existing cache entry: "The quick brown fox"
            const tokens1 = [1, 2, 3, 4, 5];
            const entry1 = createKVCacheEntry(tokens1, 'k', 'v', 100, 'm1', 'n1', ts);
            state = addCacheEntry(state, entry1);

            // Search for: "The quick brown fox jumps"
            const searchTokens = [1, 2, 3, 4, 5, 6, 7];
            const matches = findPrefixMatches(state, searchTokens);

            expect(matches.length).toBeGreaterThan(0);
            expect(matches[0].prefixLength).toBe(5); // Should match full length of entry1
            expect(matches[0].entry.tokenSequence).toEqual(tokens1);
        });

        it('should handle partial prefix matches correctly', () => {
            let state = createKVCacheState('llama-70b');
            const ts = hlc.now();

            // Entry: [1, 2, 3]
            const entry = createKVCacheEntry([1, 2, 3], 'k', 'v', 100, 'm1', 'n1', ts);
            state = addCacheEntry(state, entry);

            // Search: [1, 2, 99]
            const matches = findPrefixMatches(state, [1, 2, 99]);

            // Should match [1, 2] (length 2)
            // Note: Implementation might return full entry match with calculated prefix length
            // Verify behavior based on implementation details:
            // findPrefixMatches returns all entries that share a prefix > min length
            expect(matches[0].prefixLength).toBe(2);
        });
    });

    describe('Merge Logic', () => {
        it('should merge access statistics for same entry', () => {
            const tokens = [1, 2, 3];
            const ts1 = hlc.now();
            const ts2 = hlc.now(); // Later

            const local = createKVCacheEntry(tokens, 'k1', 'v1', 100, 'm1', 'node-1', ts1);
            const remote = createKVCacheEntry(tokens, 'k1', 'v1', 100, 'm1', 'node-2', ts2);

            const merged = mergeKVCacheEntry(local, remote);

            // Should sum access counts / union nodes
            // Assuming initial access count is 1 per creation
            expect(merged.accessMetadata.accessCount).toBe(2);
            expect(merged.accessMetadata.accessingNodes.has('node-1')).toBe(true);
            expect(merged.accessMetadata.accessingNodes.has('node-2')).toBe(true);
            expect(merged.accessMetadata.lastAccessedAt).toEqual(ts2); // Max timestamp
        });
    });
});
