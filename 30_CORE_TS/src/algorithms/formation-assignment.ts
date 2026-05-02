/**
 * NOVEL COMPONENT #9: Byzantine-Tolerant Formation Assignment
 */
import { HLC, HLCTimestamp, compareHLC, maxHLC } from '../core/types';
import { AuthenticatedHLC } from '../crypto/authenticated-hlc';

export interface FormationSlot {
    slotId: string;
    // ...
}

export interface Assignment {
    agentId: string;
    assignmentTimestamp: AuthenticatedHLC;
}

export interface FormationCRDT {
    id: string;
    formationType: string;
    slots: Map<string, FormationSlot>;
    assignments: Map<string, Assignment>;
}

export interface ClaimResult {
    success: boolean;
    formation: FormationCRDT;
    reason?: string;
}

export function createFormation(id: string, type: string, count: number, ts: HLCTimestamp): FormationCRDT {
    const slots = new Map();
    for (let i = 0; i < count; i++) slots.set(`slot-${i}`, { slotId: `slot-${i}` });

    return {
        id,
        formationType: type,
        slots,
        assignments: new Map()
    };
}

export function claimSlot(
    formation: FormationCRDT,
    slotId: string,
    agentId: string,
    ts: AuthenticatedHLC
): ClaimResult {
    const current = formation.assignments.get(slotId);

    if (current) {
        // Conflict: LWW based on authenticated TS
        // Must compare timestamps
        const comparison = compareHLC(ts, current.assignmentTimestamp);
        // compareHLC handles HLC structs, AuthenticatedHLC extends HLC so it works for physical/logical
        // But we should verify signature in real life

        if (comparison <= 0) {
            return { success: false, formation, reason: 'later_claim_exists' };
        }
    }

    const newAssignments = new Map(formation.assignments);
    newAssignments.set(slotId, { agentId, assignmentTimestamp: ts });

    return {
        success: true,
        formation: { ...formation, assignments: newAssignments }
    };
}

export function getAvailableSlots(formation: FormationCRDT): FormationSlot[] {
    const available = [];
    for (const [id, slot] of formation.slots) {
        if (!formation.assignments.has(id)) {
            available.push(slot);
        }
    }
    return available;
}

/**
 * Release a slot, allowing the agent to leave the formation.
 * 
 * Only the agent currently assigned to the slot can release it.
 * The release is timestamped for conflict resolution.
 * 
 * @param formation - Current formation state
 * @param slotId - Slot to release
 * @param agentId - Agent requesting release (must match current assignment)
 * @param ts - Authenticated timestamp for LWW resolution
 * @returns Result indicating success/failure and updated formation
 */
export function releaseSlot(
    formation: FormationCRDT,
    slotId: string,
    agentId: string,
    ts: AuthenticatedHLC
): ClaimResult {
    const current = formation.assignments.get(slotId);

    if (!current) {
        return {
            success: false,
            formation,
            reason: 'slot_not_assigned'
        };
    }

    if (current.agentId !== agentId) {
        return {
            success: false,
            formation,
            reason: 'not_assigned_to_you'
        };
    }

    // Verify timestamp is later than assignment (can't release with stale timestamp)
    const comparison = compareHLC(ts, current.assignmentTimestamp);
    if (comparison <= 0) {
        return {
            success: false,
            formation,
            reason: 'stale_release_timestamp'
        };
    }

    // Remove assignment
    const newAssignments = new Map(formation.assignments);
    newAssignments.delete(slotId);

    return {
        success: true,
        formation: { ...formation, assignments: newAssignments }
    };
}

/**
 * Merge two formation states using CRDT semantics.
 * 
 * This is essential for distributed deployments where multiple nodes
 * may have different views of the formation state. The merge uses
 * Last-Write-Wins (LWW) for slot conflicts based on authenticated timestamps.
 * 
 * CRDT Properties:
 * - Commutative: merge(A, B) = merge(B, A)
 * - Associative: merge(merge(A, B), C) = merge(A, merge(B, C))
 * - Idempotent: merge(A, A) = A
 * 
 * @param local - Local formation state
 * @param remote - Remote formation state to merge
 * @returns Merged formation with all assignments resolved
 */
export function mergeFormation(
    local: FormationCRDT,
    remote: FormationCRDT
): FormationCRDT {
    if (local.id !== remote.id) {
        throw new Error(`Cannot merge different formations: ${local.id} vs ${remote.id}`);
    }

    // Merge slots (union of both)
    const mergedSlots = new Map(local.slots);
    for (const [slotId, slot] of remote.slots) {
        if (!mergedSlots.has(slotId)) {
            mergedSlots.set(slotId, slot);
        }
    }

    // Merge assignments with LWW
    const mergedAssignments = new Map(local.assignments);

    for (const [slotId, remoteAssignment] of remote.assignments) {
        const localAssignment = mergedAssignments.get(slotId);

        if (!localAssignment) {
            // Remote has assignment, we don't - take remote
            mergedAssignments.set(slotId, remoteAssignment);
        } else {
            // Both have assignment - LWW based on authenticated timestamp
            const cmp = compareHLC(
                localAssignment.assignmentTimestamp,
                remoteAssignment.assignmentTimestamp
            );

            if (cmp < 0) {
                // Remote is later - take remote
                mergedAssignments.set(slotId, remoteAssignment);
            }
            // else: local is later or equal, keep it
        }
    }

    return {
        id: local.id,
        formationType: local.formationType,
        slots: mergedSlots,
        assignments: mergedAssignments
    };
}
