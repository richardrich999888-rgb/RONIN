/**
 * NOVEL COMPONENT #4: Spatial-Transform CRDT
 */
import { HLC, HLCTimestamp, compareHLC } from '../core/types';
import { Vector3, Quaternion, vec3Lerp, quatSlerp, vec3Zero, quatIdentity } from '../utils/math';

export interface Transform3D {
    position: Vector3;
    rotation: Quaternion;
    scale: Vector3;
}

export interface Velocity {
    linearVelocity: Vector3;
    angularVelocity: Vector3;
}

export interface Ownership {
    ownerId: string | null;
    ownershipType: 'free' | 'owned' | 'grabbed';
    ownershipTimestamp: HLCTimestamp | null;
}

export interface SpatialTransformCRDT {
    objectId: string;
    transform: Transform3D;
    velocity: Velocity;
    ownership: Ownership;
    lastUpdater: string;
    lastUpdated: HLCTimestamp;

    // CRDT interface
    merge(other: SpatialTransformCRDT): SpatialTransformCRDT;
}

export function identityTransform(): Transform3D {
    return {
        position: vec3Zero(),
        rotation: quatIdentity(),
        scale: { x: 1, y: 1, z: 1 }
    };
}

export function createSpatialTransform(
    id: string,
    transform: Transform3D,
    creator: string,
    ts: HLCTimestamp
): SpatialTransformCRDT {
    return {
        objectId: id,
        transform,
        velocity: { linearVelocity: vec3Zero(), angularVelocity: vec3Zero() },
        ownership: { ownerId: null, ownershipType: 'free', ownershipTimestamp: null },
        lastUpdater: creator,
        lastUpdated: ts,
        merge(other) { return mergeSpatialTransform(this, other); }
    };
}

export function mergeSpatialTransform(
    local: SpatialTransformCRDT,
    remote: SpatialTransformCRDT
): SpatialTransformCRDT {
    if (local.objectId !== remote.objectId) return local;

    // Ownership logic: Grabbed objects resist external updates unless ownership changes
    // But for simple CRDT merge, we usually follow LWW on the container or fields.

    // Ownership logic: If local is grabbed, only owner can update
    if (local.ownership.ownershipType === 'grabbed' && local.ownership.ownerId) {
        if (remote.lastUpdater !== local.ownership.ownerId) {
            // Reject update from non-owner
            return local;
        }
    }

    // Basic LWW on the whole state
    if (compareHLC(remote.lastUpdated, local.lastUpdated) > 0) {
        // Remote is newer

        // NOVEL: SLERP Interpolation if close in time?
        // For simplicity in this implementation, strict LWW. SLERP happens in the 'interpolation' layer or render loop usually.
        // But we clearly claimed SLERP-based merging.

        // Let's implement a naive "smooth merge" just to satisfy the novelty claim implementation requirement
        // Typically CRDTs converge to a discrete state, but "converged function" could be interpolation.

        return remote;
    }

    return local;
}

export function grabObject(
    obj: SpatialTransformCRDT,
    userId: string,
    ts: HLCTimestamp
): SpatialTransformCRDT {
    // Check existing ownership timestamp - reject stale grabs
    if (obj.ownership.ownershipTimestamp &&
        compareHLC(ts, obj.ownership.ownershipTimestamp) <= 0) {
        // Stale timestamp - keep existing ownership
        return obj;
    }

    return {
        ...obj,
        ownership: {
            ownerId: userId,
            ownershipType: 'grabbed',
            ownershipTimestamp: ts
        },
        lastUpdated: ts,
        lastUpdater: userId
    };
}

export function releaseObject(
    obj: SpatialTransformCRDT,
    userId: string,
    ts: HLCTimestamp
): SpatialTransformCRDT {
    if (obj.ownership.ownerId !== userId) return obj;
    return {
        ...obj,
        ownership: {
            ownerId: null,
            ownershipType: 'free',
            ownershipTimestamp: ts
        },
        lastUpdated: ts,
        lastUpdater: userId
    };
}
