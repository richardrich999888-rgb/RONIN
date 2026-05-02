// using jest globals
import {
    CacheAwareRouter,
    NodeState,
    DEFAULT_ROUTING_CONFIG
} from '../../src/algorithms/cache-routing';
import { createKVCacheState } from '../../src/crdt/kv-cache-entry';

// Mock healthy node helper
function createMockNode(id: string, load: number): NodeState {
    return {
        nodeId: id,
        kvCacheState: createKVCacheState('llama-7b'),
        currentLoad: load,
        capacity: 10,
        avgLatencyMs: 50,
        p99LatencyMs: 100,
        memoryUsedBytes: 100,
        memoryTotalBytes: 1000,
        lastHeartbeat: Date.now(),
        isHealthy: true
    };
}

describe('Cache-Aware Routing Algorithm', () => {
    describe('Scoring & Selection', () => {
        it('should prefer nodes with lower load when cache is empty', () => {
            const router = new CacheAwareRouter();

            router.updateNodeState(createMockNode('node-heavy', 0.9));
            router.updateNodeState(createMockNode('node-light', 0.1));

            const decision = router.route({
                requestId: 'r1',
                inputTokens: [1, 2, 3],
                modelId: 'llama-7b',
                maxNewTokens: 10,
                priority: 1,
                deadline: 0
            });

            expect(decision.targetNode).toBe('node-light');
        });

        // Note: Testing cache affinity requires populating the cache states which is more complex
        // but implied by predictCacheHitRatio logic which has unit tests coverage potential here
    });

    describe('Adaptive Learning', () => {
        it('should update weights based on outcomes', () => {
            const config = { ...DEFAULT_ROUTING_CONFIG, enableAdaptiveLearning: true, learningRate: 0.1 };
            const router = new CacheAwareRouter(config);

            // Initial state
            const initialCacheWeight = router.getConfig().cacheWeight;

            // Report many "bad" outcomes (predicted hit high, actual hit low)
            for (let i = 0; i < 200; i++) {
                router.recordOutcome({
                    requestId: `r${i}`,
                    nodeId: 'n1',
                    predictedCacheHit: 0.9,
                    actualCacheHit: 0.1, // huge error
                    actualLatencyMs: 10,
                    success: true
                });
            }

            // weight should have decreased
            expect(router.getConfig().cacheWeight).toBeLessThan(initialCacheWeight);
        });
    });
});
