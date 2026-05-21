/**
 * KAIRON Cloud Test Entry Point
 */

import { LLMCacheScenario } from './scenarios/llm_cache';
import { ByzantineSwarmScenario } from './scenarios/byzantine_swarm';
import { FederatedGradientsScenario } from './scenarios/federated_gradients';
import { AGIDebateScenario } from './scenarios/agi_debate';
import { TestScenario } from './types';

async function main() {
    console.log('=== KAIRON AGI COORDINATION CLOUD BENCHMARK ===\n');

    // Scenario 1
    const llmScenario = new LLMCacheScenario();
    const res1 = await llmScenario.runLLMCacheTest({
        scenario: TestScenario.LLM_CACHE_SYNC,
        numNodes: 10,
        durationSeconds: 60
    });

    // Scenario 2
    const swarmScenario = new ByzantineSwarmScenario();
    const res2 = await swarmScenario.runSwarmTest({
        scenario: TestScenario.BYZANTINE_SWARM,
        numNodes: 100,
        durationSeconds: 60,
        byzantinePercent: 0.2 // f < N/3
    });

    // Scenario 3
    const gradScenario = new FederatedGradientsScenario();
    const res3 = await gradScenario.runGradientTest({
        scenario: TestScenario.FEDERATED_GRADIENT,
        numNodes: 5,
        durationSeconds: 60
    });

    // Scenario 4
    const debateScenario = new AGIDebateScenario();
    const res4 = await debateScenario.runDebateTest({
        scenario: TestScenario.AGI_DEBATE,
        numNodes: 50,
        durationSeconds: 60
    });

    const results = [res1, res2, res3, res4];

    console.log('\n📊 TEST RESULTS SUMMARY');
    console.log('====================================================');
    for (const res of results) {
        console.log(`Scenario: ${res.scenario}`);
        console.log(`Status:   ${res.passed ? '✅ PASSED' : '❌ FAILED'}`);

        if (res.metrics.cacheHitRate !== undefined) {
            console.log(`Cache Hit Rate: ${(res.metrics.cacheHitRate * 100).toFixed(2)}%`);
        }
        if (res.metrics.rejectedUpdatePercent !== undefined) {
            console.log(`Byzantine Rejections: ${(res.metrics.rejectedUpdatePercent * 100).toFixed(2)}%`);
        }
        if (res.metrics.authViolationRate !== undefined) {
            console.log(`Auth Violations: ${(res.metrics.authViolationRate * 100).toFixed(2)}%`);
        }
        if (res.metrics.stalenessRejectionRate !== undefined) {
            console.log(`Staleness Rejections: ${(res.metrics.stalenessRejectionRate * 100).toFixed(2)}%`);
        }
        if (res.metrics.roleConflictRate !== undefined) {
            console.log(`Role Conflicts: ${(res.metrics.roleConflictRate * 100).toFixed(2)}%`);
        }

        console.log(`P50 Merge Latency: ${res.metrics.mergeLatencyP50}ms`);
        console.log(`Convergence Time: ${res.metrics.convergenceTimeMs}ms`);
        console.log('----------------------------------------------------');
    }
}

main().catch(console.error);
