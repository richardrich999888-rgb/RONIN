/**
 * KAIRON Platform - Vector Index
 * Vector similarity search for AI/ML use cases
 */

import { Value } from '@kairon/core';

interface VectorEntry {
    id: string;
    vector: number[];
}

export class VectorIndex {
    private vectors: Map<string, VectorEntry> = new Map();
    private field: string;
    private dimension: number = 1536; // Default for OpenAI embeddings

    constructor(id: string, field: string, dimension: number = 1536) {
        this.field = field;
        this.dimension = dimension;
    }

    /**
     * Insert vector
     */
    async insert(key: string, value: Value): Promise<void> {
        const docId = this.extractDocId(key);
        const vector = this.extractVector(value);

        if (vector.length !== this.dimension) {
            throw new Error(`Vector dimension mismatch: expected ${this.dimension}, got ${vector.length}`);
        }

        this.vectors.set(docId, {
            id: docId,
            vector,
        });
    }

    /**
     * Delete vector
     */
    async delete(key: string): Promise<void> {
        const docId = this.extractDocId(key);
        this.vectors.delete(docId);
    }

    /**
     * Similarity search
     */
    async query(query: any): Promise<any[]> {
        if (!query.filter?.vector) {
            return [];
        }

        const queryVector = query.filter.vector;
        const topK = query.limit || 10;
        const threshold = query.filter.threshold || 0.0;

        // Calculate cosine similarity for all vectors
        const similarities: Array<{ id: string; score: number }> = [];

        for (const [docId, entry] of this.vectors.entries()) {
            const similarity = this.cosineSimilarity(queryVector, entry.vector);
            if (similarity >= threshold) {
                similarities.push({ id: docId, score: similarity });
            }
        }

        // Sort by similarity (descending)
        similarities.sort((a, b) => b.score - a.score);

        return similarities.slice(0, topK).map(item => item.id);
    }

    // Private methods

    private cosineSimilarity(a: number[], b: number[]): number {
        if (a.length !== b.length) {
            throw new Error('Vector dimensions must match');
        }

        let dotProduct = 0;
        let normA = 0;
        let normB = 0;

        for (let i = 0; i < a.length; i++) {
            dotProduct += a[i] * b[i];
            normA += a[i] * a[i];
            normB += b[i] * b[i];
        }

        const denominator = Math.sqrt(normA) * Math.sqrt(normB);
        return denominator === 0 ? 0 : dotProduct / denominator;
    }

    private extractVector(value: Value): number[] {
        if (value.type === 'tensor') {
            return Array.isArray(value.data) ? value.data : Array.from(value.data);
        }
        if (value.type === 'list') {
            return value.elements
                .filter(e => e.type === 'scalar' && typeof e.value === 'number')
                .map(e => (e as any).value);
        }
        throw new Error('Value is not a vector');
    }

    private extractDocId(key: string): string {
        const parts = key.split(':');
        return parts[1] || key;
    }
}





















