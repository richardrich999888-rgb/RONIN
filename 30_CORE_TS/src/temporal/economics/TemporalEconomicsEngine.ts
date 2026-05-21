/**
 * D-ChronoLattice - Temporal Economics Engine (RFC 0007)
 * Handles Temporal Compute Unit (TCU) costing, budgeting, and incentives.
 */

export interface CostModel {
    rewindBaseCost: number;
    rewindDepthMultiplier: number;
    branchBaseCost: number;
    mergeBaseCost: number;
    irreversibleFactor: number;
}

export class TemporalEconomicsEngine {
    private budget: number;
    private costModel: CostModel;

    constructor(initialBudget: number = 1000) {
        this.budget = initialBudget;
        this.costModel = {
            rewindBaseCost: 1,
            rewindDepthMultiplier: 0.1,
            branchBaseCost: 50,
            mergeBaseCost: 20,
            irreversibleFactor: 10
        };
        console.log(`[Economics] TEIS Initialized. Budget: ${this.budget} TCUs`);
    }

    /**
     * Calculate and deduct cost for Rewind (RFC 0007 Section 5.1)
     */
    chargeRewind(depth: number, crossesIrreversible: boolean = false): boolean {
        let cost = this.costModel.rewindBaseCost + (depth * this.costModel.rewindDepthMultiplier);
        if (crossesIrreversible) cost *= this.costModel.irreversibleFactor;

        return this.deduct(cost, `Rewind (depth=${depth})`);
    }

    /**
     * Charge for Branching (RFC 0007 Section 5.2)
     */
    chargeBranch(name: string): boolean {
        return this.deduct(this.costModel.branchBaseCost, `Branch (${name})`);
    }

    /**
     * Charge for Merging (RFC 0007 Section 5.3)
     */
    chargeMerge(conflictCount: number): boolean {
        const cost = this.costModel.mergeBaseCost + (conflictCount * 5); // Penalty for conflicts
        return this.deduct(cost, `Merge (conflicts=${conflictCount})`);
    }

    private deduct(amount: number, reason: string): boolean {
        const finalCost = Math.ceil(amount);
        if (this.budget >= finalCost) {
            this.budget -= finalCost;
            console.log(`[Economics] CHARGE: -${finalCost} TCUs | ${reason} | Remaining: ${this.budget}`);
            return true;
        } else {
            console.warn(`[Economics] REJECTED: Insufficient Budget for ${reason} (Need ${finalCost}, Have ${this.budget})`);
            return false;
        }
    }

    getBudget() { return this.budget; }
}
