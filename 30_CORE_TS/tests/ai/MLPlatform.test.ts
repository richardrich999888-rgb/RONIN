/**
 * KAIRON - ML Platform Tests
 */

import { MLPlatform } from '../../src/ai/MLPlatform';
import { MLEngine } from '../../src/ai/MLEngine';
import { HardenedKaironNode } from '../../src/runtime/HardenedKaironNode';
import { Identity, V } from '../../src/types';

describe('MLPlatform', () => {
    let platform: MLPlatform;
    let engine: MLEngine;
    let baseNode: HardenedKaironNode;

    beforeEach(async () => {
        const identity: Identity = {
            id: 'ml-admin',
            publicKey: 'ml-pk',
            name: 'ML Administrator',
            claims: new Map()
        };

        baseNode = new HardenedKaironNode({
            nodeId: 'ml-base-node',
            identity,
            enableProofs: false,
            enableSelfHealing: false,
            enableMDCR: false,
            enableML: true,
            enableRateLimiting: false,
            enableSigning: false
        });

        engine = new MLEngine();
        platform = new MLPlatform(baseNode, engine);
    });

    it('should register and deploy a model', async () => {
        const weights = new Uint8Array([0, 1, 2, 3]);
        const model = await platform.registerModel('FraudDetector', 'v1.0.0', 'classifier', weights);

        expect(model.id).toBeDefined();
        expect(model.deploymentStatus).toBe('staged');

        await platform.deployModel(model.id, {
            targetNodes: ['node-a', 'node-b'],
            resourceLimits: { maxMemory: 1024, maxCompute: 2 },
            autoScale: true
        });

        expect(model.deploymentStatus).toBe('deployed');
    });

    it('should perform inference via the platform', async () => {
        const weights = new Uint8Array([0]);
        const model = await platform.registerModel('EchoModel', 'v1', 'custom', weights);
        await platform.deployModel(model.id, { targetNodes: ['*'], resourceLimits: { maxMemory: 512, maxCompute: 1 }, autoScale: false });

        const input = { feature: 'test' };
        const result = await platform.runInference(model.id, input);

        expect(result.prediction).toEqual(input);
        expect(platform.getPlatformInsights().deployedModels).toBe(1);
    });

    it('should fail inference if model is not deployed', async () => {
        const weights = new Uint8Array([0]);
        const model = await platform.registerModel('StagedModel', 'v1', 'classifier', weights);

        await expect(platform.runInference(model.id, {})).rejects.toThrow('Model not ready for inference');
    });

    it('should setup auto-training triggers', async () => {
        const weights = new Uint8Array([0]);
        const model = await platform.registerModel('AdaptiveModel', 'v1', 'transformer', weights);

        await platform.setupAutoTraining('financial.transactions.*', model.id);
        const insights = platform.getPlatformInsights();
        expect(insights.totalModels).toBe(1);
    });
});
