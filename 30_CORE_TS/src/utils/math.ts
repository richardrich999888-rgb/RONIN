/**
 * Vector and Quaternion Math Utilities
 * 
 * Mathematical operations for spatial computing.
 * Standard implementations - not patentable.
 * 
 * @module kairon/utils/math
 */

import { Vector3, Quaternion } from '../core/types';
export { Vector3, Quaternion };

// ============================================================================
// VECTOR3 OPERATIONS
// ============================================================================

/**
 * Create a zero vector.
 */
export function vec3Zero(): Vector3 {
    return { x: 0, y: 0, z: 0 };
}

/**
 * Create a vector from components.
 */
export function vec3(x: number, y: number, z: number): Vector3 {
    return { x, y, z };
}

/**
 * Add two vectors.
 */
export function vec3Add(a: Vector3, b: Vector3): Vector3 {
    return { x: a.x + b.x, y: a.y + b.y, z: a.z + b.z };
}

/**
 * Subtract vectors (a - b).
 */
export function vec3Sub(a: Vector3, b: Vector3): Vector3 {
    return { x: a.x - b.x, y: a.y - b.y, z: a.z - b.z };
}

/**
 * Multiply vector by scalar.
 */
export function vec3Scale(v: Vector3, s: number): Vector3 {
    return { x: v.x * s, y: v.y * s, z: v.z * s };
}

/**
 * Compute squared length of vector (avoids sqrt).
 */
export function vec3LengthSq(v: Vector3): number {
    return v.x * v.x + v.y * v.y + v.z * v.z;
}

/**
 * Compute length of vector.
 */
export function vec3Length(v: Vector3): number {
    return Math.sqrt(vec3LengthSq(v));
}

/**
 * Compute distance between two points.
 */
export function vec3Distance(a: Vector3, b: Vector3): number {
    return vec3Length(vec3Sub(a, b));
}

/**
 * Normalize vector to unit length.
 */
export function vec3Normalize(v: Vector3): Vector3 {
    const len = vec3Length(v);
    if (len === 0) return vec3Zero();
    return vec3Scale(v, 1 / len);
}

/**
 * Dot product of two vectors.
 */
export function vec3Dot(a: Vector3, b: Vector3): number {
    return a.x * b.x + a.y * b.y + a.z * b.z;
}

/**
 * Cross product of two vectors.
 */
export function vec3Cross(a: Vector3, b: Vector3): Vector3 {
    return {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    };
}

/**
 * Linear interpolation between two vectors.
 */
export function vec3Lerp(a: Vector3, b: Vector3, t: number): Vector3 {
    return {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        z: a.z + (b.z - a.z) * t,
    };
}

/**
 * Check if two vectors are approximately equal.
 */
export function vec3ApproxEqual(a: Vector3, b: Vector3, epsilon: number = 1e-6): boolean {
    return (
        Math.abs(a.x - b.x) < epsilon &&
        Math.abs(a.y - b.y) < epsilon &&
        Math.abs(a.z - b.z) < epsilon
    );
}

// ============================================================================
// QUATERNION OPERATIONS
// ============================================================================

/**
 * Create identity quaternion (no rotation).
 */
export function quatIdentity(): Quaternion {
    return { x: 0, y: 0, z: 0, w: 1 };
}

/**
 * Create quaternion from axis and angle.
 */
export function quatFromAxisAngle(axis: Vector3, angle: number): Quaternion {
    const normalizedAxis = vec3Normalize(axis);
    const halfAngle = angle / 2;
    const s = Math.sin(halfAngle);

    return {
        x: normalizedAxis.x * s,
        y: normalizedAxis.y * s,
        z: normalizedAxis.z * s,
        w: Math.cos(halfAngle),
    };
}

/**
 * Compute squared length of quaternion.
 */
export function quatLengthSq(q: Quaternion): number {
    return q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
}

/**
 * Compute length of quaternion.
 */
export function quatLength(q: Quaternion): number {
    return Math.sqrt(quatLengthSq(q));
}

/**
 * Normalize quaternion to unit length.
 */
export function quatNormalize(q: Quaternion): Quaternion {
    const len = quatLength(q);
    if (len === 0) return quatIdentity();

    return {
        x: q.x / len,
        y: q.y / len,
        z: q.z / len,
        w: q.w / len,
    };
}

/**
 * Quaternion dot product.
 */
export function quatDot(a: Quaternion, b: Quaternion): number {
    return a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
}

/**
 * Negate quaternion.
 */
export function quatNegate(q: Quaternion): Quaternion {
    return { x: -q.x, y: -q.y, z: -q.z, w: -q.w };
}

/**
 * Multiply two quaternions (composition of rotations).
 */
export function quatMultiply(a: Quaternion, b: Quaternion): Quaternion {
    return {
        x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    };
}

/**
 * Conjugate of quaternion.
 */
export function quatConjugate(q: Quaternion): Quaternion {
    return { x: -q.x, y: -q.y, z: -q.z, w: q.w };
}

/**
 * Inverse of quaternion.
 */
export function quatInverse(q: Quaternion): Quaternion {
    const lenSq = quatLengthSq(q);
    if (lenSq === 0) return quatIdentity();

    const conj = quatConjugate(q);
    return {
        x: conj.x / lenSq,
        y: conj.y / lenSq,
        z: conj.z / lenSq,
        w: conj.w / lenSq,
    };
}

/**
 * Spherical Linear Interpolation (SLERP) between quaternions.
 * 
 * This is the mathematically correct way to interpolate rotations.
 * Avoids gimbal lock and produces smooth rotation paths.
 */
export function quatSlerp(a: Quaternion, b: Quaternion, t: number): Quaternion {
    // Normalize inputs
    let qa = quatNormalize(a);
    let qb = quatNormalize(b);

    // Compute dot product
    let dot = quatDot(qa, qb);

    // If negative dot, negate one quaternion to take shorter path
    if (dot < 0) {
        qb = quatNegate(qb);
        dot = -dot;
    }

    // If quaternions are very close, use linear interpolation
    if (dot > 0.9995) {
        const result: Quaternion = {
            x: qa.x + t * (qb.x - qa.x),
            y: qa.y + t * (qb.y - qa.y),
            z: qa.z + t * (qb.z - qa.z),
            w: qa.w + t * (qb.w - qa.w),
        };
        return quatNormalize(result);
    }

    // Standard SLERP formula
    const theta = Math.acos(dot);
    const sinTheta = Math.sin(theta);
    const wa = Math.sin((1 - t) * theta) / sinTheta;
    const wb = Math.sin(t * theta) / sinTheta;

    return {
        x: wa * qa.x + wb * qb.x,
        y: wa * qa.y + wb * qb.y,
        z: wa * qa.z + wb * qb.z,
        w: wa * qa.w + wb * qb.w,
    };
}

/**
 * Rotate a vector by a quaternion.
 */
export function quatRotateVector(q: Quaternion, v: Vector3): Vector3 {
    // Convert vector to quaternion with w=0
    const vq: Quaternion = { x: v.x, y: v.y, z: v.z, w: 0 };

    // Rotate: q * v * q^-1
    const qInv = quatConjugate(q); // For unit quaternions, conjugate = inverse
    const rotated = quatMultiply(quatMultiply(q, vq), qInv);

    return { x: rotated.x, y: rotated.y, z: rotated.z };
}

/**
 * Compute angular distance between two quaternions (in radians).
 */
export function quatAngularDistance(a: Quaternion, b: Quaternion): number {
    const dot = Math.abs(quatDot(quatNormalize(a), quatNormalize(b)));
    return 2 * Math.acos(Math.min(1, dot));
}

/**
 * Check if two quaternions represent approximately the same rotation.
 */
export function quatApproxEqual(a: Quaternion, b: Quaternion, epsilon: number = 1e-6): boolean {
    const dot = Math.abs(quatDot(quatNormalize(a), quatNormalize(b)));
    return dot > 1 - epsilon;
}

// ============================================================================
// HASH UTILITIES
// ============================================================================

/**
 * Simple hash function for strings.
 * Used for cache keys and identifiers.
 */
export function hashString(str: string): number {
    let hash = 0;
    for (let i = 0; i < str.length; i++) {
        const char = str.charCodeAt(i);
        hash = ((hash << 5) - hash) + char;
        hash = hash & hash; // Convert to 32-bit integer
    }
    return hash;
}

/**
 * Generate unique ID.
 */
export function generateId(): string {
    return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 11)}`;
}

/**
 * Combine multiple hash values.
 */
export function combineHashes(...hashes: number[]): number {
    let result = 0;
    for (const hash of hashes) {
        result = ((result << 5) - result) ^ hash;
    }
    return result;
}
