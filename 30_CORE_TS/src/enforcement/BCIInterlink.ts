/**
 * KAIRON - BCI Interlink
 * Capability-based telemetry for direct neural integration (Simulated)
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Capability, Identity } from '../types';

export interface NeuralPattern {
    patternId: string;
    thoughtSignature: string; // Hash of simulated neural data
    intent: 'SET' | 'DELETE' | 'MERGE' | 'SHUTDOWN';
    confidence: number;
}

/**
 * BCIInterlink
 * Bridging KAIRON with direct-to-neural interfaces.
 * This registry verifies that a specific thought pattern matches a user's 
 * registered capability before executing a swarm-wide command.
 */
export class BCIInterlink {
    private registeredPatterns: Map<string, NeuralPattern> = new Map();

    /**
     * Register a validated thought pattern as a command capability
     */
    registerPattern(identity: Identity, pattern: NeuralPattern): void {
        const patternKey = `${identity.id}:${pattern.patternId}`;
        this.registeredPatterns.set(patternKey, pattern);
        console.log(`[BCI] Neural pattern ${pattern.patternId} registered for ${identity.id}`);
    }

    /**
     * Verify an incoming neural spike against the registry
     */
    verifyNeuralCommand(identity: Identity, spike: Partial<NeuralPattern>): boolean {
        const patternKey = `${identity.id}:${spike.patternId}`;
        const registered = this.registeredPatterns.get(patternKey);

        if (!registered) return false;

        // Causal Verification: Ensure the neural spike matches the registered intent and confidence threshold
        if (spike.intent === registered.intent && (spike.confidence || 0) >= 0.95) {
            console.log(`[BCI] Neural command VERIFIED for ${identity.id}: ${spike.intent}`);
            return true;
        }

        return false;
    }

    /**
     * Clear registry (Refractory reset)
     */
    reset(): void {
        this.registeredPatterns.clear();
    }
}
