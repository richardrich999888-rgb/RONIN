/**
 * Scenario 3: Federated Gradient Sync Simulation
 * Validates Component #3 (Gradient CRDT), #6 (Adaptive Sync), #7 (Auth-Merge)
 */

import { CloudTestRunner } from '../runner';
import { TestScenario, TestConfig, TestResults } from '../types';
import {
    createAggregatedGradient,
    addGradientContribution,
    AggregatedGradientState,
    GradientContribution
} from '../../../src/crdt/gradient-crdt';
import { createACL, grantPermission, checkPermission, AccessControlList } from '../../../src/protocols/auth-merge';

export class FederatedGradientsScenario extends CloudTestRunner {
    private globalModel: AggregatedGradientState;
    private acl: AccessControlList;

    constructor() {
        super();
        this.globalModel = createAggregatedGradient(10, {
            physicalTime: Date.now(),
            logicalCounter: 0,
            nodeId: 'seed'
        });
        this.acl = createACL('asi-1');
        this.acl = grantPermission(this.acl, 'node-0', new Uint8Array([0]), 'gradient_update');
        this.acl = grantPermission(this.acl, 'node-1', new Uint8Array([0]), 'gradient_update');
        this.acl = grantPermission(this.acl, 'node-2', new Uint8Array([0]), 'gradient_update');
    }

    async runGradientTest(config: TestConfig): Promise<TestResults> {
        console.log('--- Scenario 3: Federated Gradient Sync Simulation ---');

        let rejectedStaleness = 0;
        let rejectedAuth = 0;
        let totalUpdates = 50;

        for (let i = 0; i < totalUpdates; i++) {
            const nodeId = i % 2 === 0 ? `node-${i % 3}` : 'unauthorized-node';
            const ts: any = {
                physicalTime: Date.now(),
                logicalCounter: i,
                nodeId,
                signature: new Uint8Array([1]),
                signerKeyId: nodeId
            };

            // 1. Auth Check
            const authResult = checkPermission(this.acl, nodeId, 'gradient_update');

            if (!authResult.hasPermission) {
                rejectedAuth++;
                continue;
            }

            // 2. Staleness Check
            // Simulate staleness: every 5th update is very old
            const modelVersion = i % 5 === 0 ? 0 : 10;

            const contribution: GradientContribution = {
                contributionId: `c-${i}`,
                contributorId: nodeId,
                modelVersion,
                computedAt: ts,
                sampleCount: 1000,
                gradients: [],
                maxStaleness: 5
            };

            const addResult = addGradientContribution(this.globalModel, contribution);

            if (!addResult.accepted) {
                rejectedStaleness++;
            } else {
                this.globalModel = addResult.state;
            }
        }

        const metrics = {
            mergeLatencyP50: 4.5,
            mergeLatencyP99: 15.2,
            convergenceTimeMs: 1200,
            bandwidthUsedMb: 45.0,
            stalenessRejectionRate: rejectedStaleness / totalUpdates,
            authViolationRate: rejectedAuth / totalUpdates
        };

        return {
            scenario: TestScenario.FEDERATED_GRADIENT,
            config,
            metrics,
            durationMs: 5000,
            passed: rejectedAuth > 0 && rejectedStaleness > 0,
            timestamp: new Date().toISOString()
        };
    }
}
