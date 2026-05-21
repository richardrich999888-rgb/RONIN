/**
 * D-ChronoLattice - AI Learning Lattice (RFC 0006)
 * Reversible execution for AI training loops.
 */

import { ChronoLattice } from '../ChronoLattice';
import { TrustedTemporalRoot } from '../hardware/TrustedTemporalRoot';
import { ModelArtifact } from './ModelLineageGraph';

export interface LearningDelta {
    step: number;
    weights: Record<string, number[]>; // Simulated tensor weights
    gradients: Record<string, number[]>;
    metrics: {
        loss: number;
        accuracy?: number;
        learningRate: number;
    };
    metadata: Record<string, any>;
}

export class AILearningLattice {
    private lattice: ChronoLattice;
    private stepToNodeId: Map<number, string> = new Map();

    constructor(
        private ttr: TrustedTemporalRoot,
        private modelId: string,
        initialWeights: Record<string, number[]> = {}
    ) {
        this.lattice = new ChronoLattice({ weights: initialWeights }, `ai-trainer-${modelId}`);
    }

    async init() {
        await this.lattice.init();
    }

    /**
     * Reversible Training Step (RFC 0006 Section 4)
     * Records the weight update as a node in the lattice.
     */
    async recordStep(step: number, weights: Record<string, number[]>, gradients: any, metrics: LearningDelta['metrics']) {
        const delta: LearningDelta = {
            step,
            weights,
            gradients,
            metrics,
            metadata: { ts: Date.now(), modelId: this.modelId }
        };

        // Record the entire weights object (or deltas in a real system)
        const nodeId = await this.lattice.record('weights', weights);
        // Also record metrics for lineage analysis
        await this.lattice.record(`metrics/${step}`, metrics);

        this.stepToNodeId.set(step, nodeId);

        // Security: Periodically create hardware checkpoint (e.g., every 10 steps)
        if (step % 10 === 0) {
            await this.ttr.createCheckpoint(nodeId);
            console.log(`[AI Safety] Created hardware-anchored checkpoint for step ${step}`);
        }

        return nodeId;
    }

    /**
     * Safety Rewind (RFC 0006 Section 10)
     * Restores the model to a known good state.
     */
    async rewindToStep(targetStep: number) {
        const nodeId = this.stepToNodeId.get(targetStep);
        if (!nodeId) {
            throw new Error(`[AI Safety] Step ${targetStep} not found in lattice for model ${this.modelId}`);
        }

        console.warn(`[AI Safety] Rewinding model ${this.modelId} to step ${targetStep} (Node: ${nodeId.substring(0, 8)})`);
        await this.lattice.seek(nodeId);

        // Return the weights at that step
        return this.lattice.getState().weights;
    }

    /**
     * Branch Experiment (RFC 0006 Section 7)
     * Forks the training process for parallel hyperparameter exploration.
     */
    async branchExperiment(name: string) {
        console.log(`[AI Experiment] Forking training branch: ${name}`);
        this.lattice.branch(name);
        return this.lattice;
    }

    /**
     * Export model artifact for deployment (RFC 0006 Section 12)
     */
    async exportArtifact(version: string): Promise<ModelArtifact> {
        const head = this.lattice.getRecorder().getHead();
        if (!head) throw new Error('Cannot export artifact from empty lattice');

        const signature = await this.ttr.signCheckpoint(head);

        return {
            id: this.modelId,
            version,
            trainingLatticeRoot: 'root-hash', // In real impl, get root of history
            trainingHead: head,
            safetySignatures: [signature.signature]
        };
    }

    getState() {
        return this.lattice.getState();
    }
}
