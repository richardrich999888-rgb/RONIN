/**
 * KAIRON - Relativistic Causal Clock
 * Einsteinian time-dilation compensation for galactic sync
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { HLC } from '../types.js';

/**
 * RelativisticClock
 * "Time is not absolute." - First Principles applied to HLC.
 * Adjusts logical clocks based on velocity and gravitational potential.
 */
export class RelativisticClock {
    private c: number = 299792458; // Speed of light

    /**
     * Calculate the Lorentz Factor for a moving node
     * velocity: meters per second relative to Earth/Galactic-Head
     */
    calculateLorentz(velocity: number): number {
        if (velocity >= this.c) return Infinity;
        return 1 / Math.sqrt(1 - (Math.pow(velocity, 2) / Math.pow(this.c, 2)));
    }

    /**
     * Generate a Relativistic HLC
     * Compresses or dilates the wall-time based on the local reference frame.
     */
    generateRelativisticClock(baseHlc: HLC, velocity: number, gravityPotential: number = 1): HLC {
        const gamma = this.calculateLorentz(velocity);

        // Causal Dilation: Logical time must progress slower in high-velocity frames 
        // to maintain cross-frame causal ordering integrity.
        const dilatedWallTime = Math.floor(baseHlc.wallTime / (gamma * gravityPotential));

        return {
            ...baseHlc,
            wallTime: dilatedWallTime,
            logical: baseHlc.logical + 1
        };
    }

    /**
     * Inverse transform to reconcile a diluted clock at the Galactic Hub
     */
    standardize(dilatedHlc: HLC, velocity: number, gravityPotential: number = 1): HLC {
        const gamma = this.calculateLorentz(velocity);
        const standardWallTime = Math.floor(dilatedHlc.wallTime * (gamma * gravityPotential));

        return {
            ...dilatedHlc,
            wallTime: standardWallTime
        };
    }
}
