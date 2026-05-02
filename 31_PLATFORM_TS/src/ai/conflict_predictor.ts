/**
 * KAIRON Platform - AI Conflict Predictor
 * ML-based conflict prediction and resolution
 */

import { Value, HLC } from '@kairon/core';

export interface ConflictPrediction {
    key: string;
    probability: number; // 0-1
    reason: string;
    suggestedStrategy: 'lww' | 'merge' | 'custom';
}

export interface Conflict {
    key: string;
    local: Value;
    remote: Value;
    localClock: HLC;
    remoteClock: HLC;
}

export interface Resolution {
    key: string;
    resolved: Value;
    strategy: string;
}

export class ConflictPredictor {
    private model: any; // In production, would be actual ML model
    private trainingData: Array<{ conflict: Conflict; resolution: Resolution }> = [];

    /**
     * Predict conflicts
     */
    async predictConflicts(operations: Array<{ key: string; value: Value; clock: HLC }>): Promise<ConflictPrediction[]> {
        const predictions: ConflictPrediction[] = [];

        // Simplified prediction - in production would use ML model
        for (const op of operations) {
            // Check for potential conflicts based on patterns
            const probability = this.calculateConflictProbability(op);
            
            if (probability > 0.3) {
                predictions.push({
                    key: op.key,
                    probability,
                    reason: this.getConflictReason(op),
                    suggestedStrategy: this.suggestStrategy(op),
                });
            }
        }

        return predictions.sort((a, b) => b.probability - a.probability);
    }

    /**
     * Suggest merge strategy
     */
    async suggestMergeStrategy(conflict: Conflict): Promise<string> {
        // Analyze conflict characteristics
        const localType = this.getValueType(conflict.local);
        const remoteType = this.getValueType(conflict.remote);

        // Use heuristics to suggest strategy
        if (localType === 'scalar' && remoteType === 'scalar') {
            // Compare clocks
            if (this.compareHLC(conflict.localClock, conflict.remoteClock) > 0) {
                return 'lww'; // Last write wins
            } else {
                return 'merge'; // Merge values
            }
        }

        if (localType === 'list' || remoteType === 'list') {
            return 'merge'; // Union for lists
        }

        if (localType === 'map' || remoteType === 'map') {
            return 'merge'; // Deep merge for maps
        }

        return 'lww'; // Default to last write wins
    }

    /**
     * Learn from resolution
     */
    async learnFromResolution(conflict: Conflict, resolution: Resolution): Promise<void> {
        // Store training data
        this.trainingData.push({ conflict, resolution });

        // In production, would retrain model periodically
        if (this.trainingData.length > 1000) {
            await this.retrainModel();
        }
    }

    /**
     * Get conflict history for key
     */
    getConflictHistory(key: string): Array<{ conflict: Conflict; resolution: Resolution }> {
        return this.trainingData.filter(
            item => item.conflict.key === key
        );
    }

    // Private methods

    private calculateConflictProbability(op: { key: string; value: Value; clock: HLC }): number {
        // Simplified probability calculation
        // In production, would use ML model
        
        // Check conflict history
        const history = this.getConflictHistory(op.key);
        if (history.length > 0) {
            return Math.min(0.8, history.length * 0.1);
        }

        // Check value type (complex types more likely to conflict)
        const type = this.getValueType(op.value);
        if (type === 'map' || type === 'list') {
            return 0.5;
        }

        return 0.1;
    }

    private getConflictReason(op: { key: string; value: Value; clock: HLC }): string {
        const type = this.getValueType(op.value);
        if (type === 'map' || type === 'list') {
            return 'Complex data type with nested structure';
        }
        return 'Potential concurrent modification';
    }

    private suggestStrategy(op: { key: string; value: Value; clock: HLC }): 'lww' | 'merge' | 'custom' {
        const type = this.getValueType(op.value);
        if (type === 'scalar') {
            return 'lww';
        }
        return 'merge';
    }

    private getValueType(value: Value): string {
        return value.type;
    }

    private compareHLC(a: HLC, b: HLC): number {
        if (a.wallTime !== b.wallTime) {
            return a.wallTime - b.wallTime;
        }
        if (a.logical !== b.logical) {
            return a.logical - b.logical;
        }
        return a.nodeId.localeCompare(b.nodeId);
    }

    private async retrainModel(): Promise<void> {
        // In production, would retrain ML model with training data
        console.log('Retraining conflict prediction model...');
        // Clear old training data
        this.trainingData = this.trainingData.slice(-500); // Keep last 500
    }
}





















