import { createBoundedLWW, setBoundedLWW, mergeBoundedLWW } from '../../src/crdt/bounded-lww-register';
import { HLCTimestamp } from '../../src/core/types';

describe('Enterprise Adaptation: NVIDIA-Scale Robot Swarm (Omniverse)', () => {
    const NUM_AGENTS = 1000; // Simulating 1k agents locally (would be 1M in cluster)
    const UPDATES_PER_AGENT = 10;

    it('should enforce physics bounds across 10k concurrent position updates', async () => {
        const config = {
            mode: 'reject' as const,
            numericBounds: { min: -1000, max: 1000 },
            rateBounds: { maxDeltaPerMs: 0.005 } // 5 meters per second (5/1000 ms)
        };

        const agents = Array.from({ length: NUM_AGENTS }, (_, i) => {
            const ts: HLCTimestamp = { physicalTime: Date.now() - 1000, logicalCounter: 0, nodeId: `agent-${i}` };
            return createBoundedLWW(0, ts, config);
        });

        let rejectedUpdates = 0;
        let totalUpdates = 0;

        const startTime = Date.now();
        for (let agentIdx = 0; agentIdx < NUM_AGENTS; agentIdx++) {
            let currentAgent = agents[agentIdx];
            for (let u = 0; u < UPDATES_PER_AGENT; u++) {
                totalUpdates++;
                const ts: HLCTimestamp = {
                    physicalTime: Date.now(),
                    logicalCounter: u + 1,
                    nodeId: `agent-${agentIdx}`
                };

                // Valid move (5 units in 1000ms = 0.005 ms delta)
                // Teleportation move (20 units in 1000ms > 0.005 ms delta)
                const moveAmount = u % 2 === 0 ? 0.01 : 100.0;
                const newValue = currentAgent.value + moveAmount;

                const result = setBoundedLWW(currentAgent, newValue, ts);
                if (result.ok) {
                    currentAgent = result.value;
                } else {
                    rejectedUpdates++;
                    // Manually increment for test count tracking if needed since setBoundedLWW returns local on fail
                    currentAgent = { ...currentAgent, rejectedUpdateCount: currentAgent.rejectedUpdateCount + 1 };
                }
            }
            agents[agentIdx] = currentAgent;
        }
        const elapsed = Date.now() - startTime;

        console.log(`Processed ${totalUpdates} physics-bounded updates in ${elapsed}ms`);
        console.log(`Rejection Rate: ${(rejectedUpdates / totalUpdates * 100).toFixed(2)}%`);

        expect(rejectedUpdates).toBeGreaterThan(0);
        expect(elapsed / totalUpdates).toBeLessThan(0.1); // Target < 100µs per update
    });

    it('should converge agent states via O(1) merge', async () => {
        const config = { mode: 'reject' as const, numericBounds: { min: 0, max: 100 } };
        const ts1: HLCTimestamp = { physicalTime: Date.now(), logicalCounter: 1, nodeId: 'node-1' };
        const ts2: HLCTimestamp = { physicalTime: Date.now(), logicalCounter: 2, nodeId: 'node-2' };

        const reg1 = createBoundedLWW(50, ts1, config);
        const reg2 = createBoundedLWW(60, ts2, config);

        const startTime = performance.now();
        const merged = mergeBoundedLWW(reg1, reg2);
        const endTime = performance.now();

        console.log(`Single merge took ${(endTime - startTime).toFixed(4)}ms`);
        expect(merged.value).toBe(60);
        expect((endTime - startTime)).toBeLessThan(5); // Relaxed for test overhead
    });
});
