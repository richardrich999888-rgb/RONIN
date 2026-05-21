/**
 * KAIRON Platform - Full-Text Search Index
 * Inverted index for full-text search
 */

import { Value } from '@kairon/core';

interface InvertedIndex {
    [term: string]: Set<string>; // term -> set of document IDs
}

export class FullTextIndex {
    private index: InvertedIndex = {};
    private field: string;

    constructor(id: string, field: string) {
        this.field = field;
    }

    /**
     * Insert document
     */
    async insert(key: string, value: Value): Promise<void> {
        const docId = this.extractDocId(key);
        const text = this.extractText(value);
        const terms = this.tokenize(text);

        for (const term of terms) {
            if (!this.index[term]) {
                this.index[term] = new Set();
            }
            this.index[term].add(docId);
        }
    }

    /**
     * Delete document
     */
    async delete(key: string): Promise<void> {
        const docId = this.extractDocId(key);
        
        // Remove document from all terms
        for (const term in this.index) {
            this.index[term].delete(docId);
            if (this.index[term].size === 0) {
                delete this.index[term];
            }
        }
    }

    /**
     * Search index
     */
    async query(query: any): Promise<any[]> {
        if (!query.filter?.search) {
            return [];
        }

        const searchTerms = this.tokenize(query.filter.search);
        const results: Map<string, number> = new Map(); // docId -> score

        // Calculate TF-IDF scores
        for (const term of searchTerms) {
            const docIds = this.index[term.toLowerCase()];
            if (!docIds) continue;

            const idf = Math.log(this.getTotalDocs() / docIds.size);
            
            for (const docId of docIds) {
                const currentScore = results.get(docId) || 0;
                results.set(docId, currentScore + idf);
            }
        }

        // Sort by score
        const sorted = Array.from(results.entries())
            .sort((a, b) => b[1] - a[1])
            .map(([docId]) => docId);

        const offset = query.offset || 0;
        const limit = query.limit || 100;
        return sorted.slice(offset, offset + limit);
    }

    // Private methods

    private tokenize(text: string): string[] {
        // Simple tokenization - in production would use proper NLP
        return text
            .toLowerCase()
            .replace(/[^\w\s]/g, ' ')
            .split(/\s+/)
            .filter(term => term.length > 2); // Filter short words
    }

    private extractText(value: Value): string {
        if (value.type === 'scalar' && typeof value.value === 'string') {
            return value.value;
        }
        if (value.type === 'document') {
            // Extract text from document fields
            const fields: string[] = [];
            value.fields.forEach((v, k) => {
                if (v.type === 'scalar' && typeof v.value === 'string') {
                    fields.push(v.value);
                }
            });
            return fields.join(' ');
        }
        return JSON.stringify(value);
    }

    private extractDocId(key: string): string {
        const parts = key.split(':');
        return parts[1] || key;
    }

    private getTotalDocs(): number {
        const allDocs = new Set<string>();
        for (const term in this.index) {
            for (const docId of this.index[term]) {
                allDocs.add(docId);
            }
        }
        return allDocs.size || 1;
    }
}





















