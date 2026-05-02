/**
 * KAIRON - Deterministic Binary Codec
 * Canonical byte-level encoding for cryptographic determinism
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { createHash } from 'crypto';
import { Value, HLC, CausalOperation } from '../types';

/**
 * Type Tags for binary encoding
 */
const enum TypeTag {
    NULL = 0x00,
    BOOL_FALSE = 0x01,
    BOOL_TRUE = 0x02,
    INT32 = 0x10,
    INT64 = 0x11,
    FLOAT64 = 0x12,
    STRING = 0x20,
    BYTES = 0x21,
    LIST = 0x30,
    MAP = 0x31,
    HLC = 0x40,
    OPERATION = 0x50
}

/**
 * Binary Codec
 * 
 * Provides:
 * - Canonical byte-level encoding (no JSON ambiguity)
 * - Deterministic serialization order
 * - Efficient varint encoding for integers
 * - Direct binary hashing
 */
export class BinaryCodec {
    /**
     * Encode a Value to canonical binary form
     */
    encodeValue(value: Value): Uint8Array {
        const chunks: Uint8Array[] = [];
        this.encodeValueInto(value, chunks);
        return this.concat(chunks);
    }

    /**
     * Encode an HLC to binary
     */
    encodeHLC(hlc: HLC): Uint8Array {
        const chunks: Uint8Array[] = [];
        chunks.push(new Uint8Array([TypeTag.HLC]));
        chunks.push(this.encodeInt64(hlc.wallTime));
        chunks.push(this.encodeVarint(hlc.logical));
        chunks.push(this.encodeString(hlc.nodeId));
        return this.concat(chunks);
    }

    /**
     * Encode a CausalOperation to binary
     */
    encodeOperation(op: CausalOperation): Uint8Array {
        const chunks: Uint8Array[] = [];
        chunks.push(new Uint8Array([TypeTag.OPERATION]));

        // Fixed order for determinism
        chunks.push(this.encodeString(op.id));
        chunks.push(this.encodeString(op.type));
        chunks.push(this.encodeString(op.key));
        chunks.push(this.encodeValue(op.payload));
        chunks.push(this.encodeHLC(op.clock));
        chunks.push(this.encodeString(op.identity));

        // Sorted deps for determinism
        const sortedDeps = [...op.deps].sort();
        chunks.push(this.encodeVarint(sortedDeps.length));
        for (const dep of sortedDeps) {
            chunks.push(this.encodeString(dep));
        }

        chunks.push(this.encodeString(op.hash));

        return this.concat(chunks);
    }

    /**
     * Compute deterministic hash from binary encoding
     */
    hashValue(value: Value): string {
        const binary = this.encodeValue(value);
        return createHash('sha256').update(binary).digest('hex');
    }

    /**
     * Compute deterministic hash from operation binary
     */
    hashOperation(op: CausalOperation): string {
        const binary = this.encodeOperation(op);
        return createHash('sha256').update(binary).digest('hex');
    }

    // Private encoding methods

    private encodeValueInto(value: Value, chunks: Uint8Array[]): void {
        switch (value.type) {
            case 'null':
                chunks.push(new Uint8Array([TypeTag.NULL]));
                break;
            case 'scalar':
                this.encodeScalar(value.value, chunks);
                break;
            case 'list':
                chunks.push(new Uint8Array([TypeTag.LIST]));
                chunks.push(this.encodeVarint(value.elements.length));
                for (const elem of value.elements) {
                    this.encodeValueInto(elem, chunks);
                }
                break;
            case 'map':
                chunks.push(new Uint8Array([TypeTag.MAP]));
                // Sort keys for determinism
                const sortedKeys = [...value.entries.keys()].sort();
                chunks.push(this.encodeVarint(sortedKeys.length));
                for (const key of sortedKeys) {
                    chunks.push(this.encodeString(key));
                    this.encodeValueInto(value.entries.get(key)!, chunks);
                }
                break;
            case 'tensor':
                // Encode as bytes with shape prefix
                chunks.push(new Uint8Array([TypeTag.BYTES]));
                const shapeBytes = this.encodeVarint(value.shape.length);
                chunks.push(shapeBytes);
                for (const dim of value.shape) {
                    chunks.push(this.encodeVarint(dim));
                }
                const dataBytes = new Uint8Array(new Float64Array(value.data).buffer);
                chunks.push(this.encodeVarint(dataBytes.length));
                chunks.push(dataBytes);
                break;
            default:
                // Function, Capability, etc. - encode as tagged null for now
                chunks.push(new Uint8Array([TypeTag.NULL]));
        }
    }

    private encodeScalar(value: number | string | boolean | null, chunks: Uint8Array[]): void {
        if (value === null) {
            chunks.push(new Uint8Array([TypeTag.NULL]));
        } else if (typeof value === 'boolean') {
            chunks.push(new Uint8Array([value ? TypeTag.BOOL_TRUE : TypeTag.BOOL_FALSE]));
        } else if (typeof value === 'number') {
            if (Number.isInteger(value) && value >= -2147483648 && value <= 2147483647) {
                chunks.push(new Uint8Array([TypeTag.INT32]));
                chunks.push(this.encodeInt32(value));
            } else {
                chunks.push(new Uint8Array([TypeTag.FLOAT64]));
                chunks.push(this.encodeFloat64(value));
            }
        } else if (typeof value === 'string') {
            chunks.push(new Uint8Array([TypeTag.STRING]));
            chunks.push(this.encodeString(value));
        }
    }

    private encodeString(str: string): Uint8Array {
        const bytes = new TextEncoder().encode(str);
        return this.concat([this.encodeVarint(bytes.length), bytes]);
    }

    private encodeVarint(value: number): Uint8Array {
        const bytes: number[] = [];
        let v = value >>> 0; // Ensure unsigned
        while (v >= 0x80) {
            bytes.push((v & 0x7f) | 0x80);
            v >>>= 7;
        }
        bytes.push(v);
        return new Uint8Array(bytes);
    }

    private encodeInt32(value: number): Uint8Array {
        const buffer = new ArrayBuffer(4);
        new DataView(buffer).setInt32(0, value, false); // Big-endian
        return new Uint8Array(buffer);
    }

    private encodeInt64(value: number): Uint8Array {
        const buffer = new ArrayBuffer(8);
        new DataView(buffer).setBigInt64(0, BigInt(value), false); // Big-endian
        return new Uint8Array(buffer);
    }

    private encodeFloat64(value: number): Uint8Array {
        const buffer = new ArrayBuffer(8);
        new DataView(buffer).setFloat64(0, value, false); // Big-endian
        return new Uint8Array(buffer);
    }

    private concat(chunks: Uint8Array[]): Uint8Array {
        const totalLength = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
        const result = new Uint8Array(totalLength);
        let offset = 0;
        for (const chunk of chunks) {
            result.set(chunk, offset);
            offset += chunk.length;
        }
        return result;
    }
}
