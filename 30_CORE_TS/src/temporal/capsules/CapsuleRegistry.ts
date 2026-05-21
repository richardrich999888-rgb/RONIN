/**
 * ChronoLattice - CapsuleRegistry
 * Intercepts nondeterministic sources and substitues values on replay.
 */

import { Capsule } from '../Types';

export class CapsuleRegistry {
    private captures: Map<string, Capsule> = new Map();
    private isReplaying: boolean = false;

    /**
     * Intercept a call and record the result in a capsule
     */
    capture<T>(type: Capsule['type'], id: string, producer: () => T): T {
        if (this.isReplaying) {
            const capsule = this.captures.get(id);
            if (capsule) {
                console.log(`[CapsuleRegistry] Replaying captured ${type} value for ${id}`);
                return capsule.value as T;
            }
        }

        const value = producer();
        const capsule: Capsule = {
            type,
            id,
            value,
            observedAt: Date.now()
        };

        this.captures.set(id, capsule);
        return value;
    }

    setReplayMode(mode: boolean) {
        this.isReplaying = mode;
    }

    /**
     * Intercept global Date.now()
     */
    getTime(id: string): number {
        return this.capture('time', id, () => Date.now());
    }

    /**
     * Intercept global Math.random()
     */
    getRandom(id: string): number {
        return this.capture('random', id, () => Math.random());
    }
}
