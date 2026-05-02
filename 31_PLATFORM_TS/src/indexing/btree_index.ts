/**
 * KAIRON Platform - B-Tree Index
 * Balanced tree index for range queries
 */

import { Value } from '@kairon/core';

interface BTreeNode {
    keys: string[];
    values: Map<string, any[]>;
    children: BTreeNode[];
    isLeaf: boolean;
}

export class BTreeIndex {
    private root: BTreeNode;
    private field: string;
    private order: number = 3; // Minimum degree

    constructor(id: string, field: string) {
        this.field = field;
        this.root = {
            keys: [],
            values: new Map(),
            children: [],
            isLeaf: true,
        };
    }

    /**
     * Insert key-value pair
     */
    async insert(key: string, value: Value): Promise<void> {
        const docId = this.extractDocId(key);
        const fieldValue = this.extractFieldValue(value);

        if (this.root.keys.length === 2 * this.order - 1) {
            // Root is full, split it
            const newRoot: BTreeNode = {
                keys: [],
                values: new Map(),
                children: [this.root],
                isLeaf: false,
            };
            this.splitChild(newRoot, 0);
            this.root = newRoot;
        }

        this.insertNonFull(this.root, fieldValue, docId);
    }

    /**
     * Delete key
     */
    async delete(key: string): Promise<void> {
        const fieldValue = this.extractFieldValueFromKey(key);
        this.deleteKey(this.root, fieldValue);
    }

    /**
     * Query index
     */
    async query(query: any): Promise<any[]> {
        const results: any[] = [];
        
        if (query.filter) {
            // Range query
            if (query.filter.range) {
                const { min, max } = query.filter.range;
                this.rangeQuery(this.root, min, max, results);
            } else if (query.filter.eq) {
                // Equality query
                const value = query.filter.eq;
                const docIds = this.search(this.root, value);
                results.push(...docIds);
            }
        } else {
            // Full scan
            this.scan(this.root, results);
        }

        // Apply limit and offset
        const offset = query.offset || 0;
        const limit = query.limit || 100;
        return results.slice(offset, offset + limit);
    }

    // Private methods

    private insertNonFull(node: BTreeNode, key: string, docId: string): void {
        let i = node.keys.length - 1;

        if (node.isLeaf) {
            // Insert into leaf
            while (i >= 0 && node.keys[i] > key) {
                i--;
            }
            node.keys.splice(i + 1, 0, key);
            if (!node.values.has(key)) {
                node.values.set(key, []);
            }
            node.values.get(key)!.push(docId);
        } else {
            // Find child to insert into
            while (i >= 0 && node.keys[i] > key) {
                i--;
            }
            i++;

            if (node.children[i].keys.length === 2 * this.order - 1) {
                this.splitChild(node, i);
                if (node.keys[i] < key) {
                    i++;
                }
            }

            this.insertNonFull(node.children[i], key, docId);
        }
    }

    private splitChild(parent: BTreeNode, index: number): void {
        const child = parent.children[index];
        const newChild: BTreeNode = {
            keys: [],
            values: new Map(),
            children: [],
            isLeaf: child.isLeaf,
        };

        // Move keys and values
        const mid = this.order - 1;
        newChild.keys = child.keys.splice(mid + 1);
        for (const key of newChild.keys) {
            if (child.values.has(key)) {
                newChild.values.set(key, child.values.get(key)!);
                child.values.delete(key);
            }
        }

        if (!child.isLeaf) {
            newChild.children = child.children.splice(mid + 1);
        }

        // Move middle key to parent
        const middleKey = child.keys[mid];
        parent.keys.splice(index, 0, middleKey);
        parent.children.splice(index + 1, 0, newChild);
    }

    private search(node: BTreeNode, key: string): string[] {
        let i = 0;
        while (i < node.keys.length && key > node.keys[i]) {
            i++;
        }

        if (i < node.keys.length && node.keys[i] === key) {
            return node.values.get(key) || [];
        }

        if (node.isLeaf) {
            return [];
        }

        return this.search(node.children[i], key);
    }

    private rangeQuery(node: BTreeNode, min: string, max: string, results: any[]): void {
        let i = 0;
        while (i < node.keys.length && node.keys[i] < min) {
            i++;
        }

        if (!node.isLeaf) {
            this.rangeQuery(node.children[i], min, max, results);
        }

        while (i < node.keys.length && node.keys[i] <= max) {
            const docIds = node.values.get(node.keys[i]) || [];
            results.push(...docIds);
            i++;
        }

        if (!node.isLeaf && i < node.children.length) {
            this.rangeQuery(node.children[i], min, max, results);
        }
    }

    private scan(node: BTreeNode, results: any[]): void {
        if (node.isLeaf) {
            for (const key of node.keys) {
                const docIds = node.values.get(key) || [];
                results.push(...docIds);
            }
        } else {
            for (let i = 0; i < node.children.length; i++) {
                this.scan(node.children[i], results);
                if (i < node.keys.length) {
                    const docIds = node.values.get(node.keys[i]) || [];
                    results.push(...docIds);
                }
            }
        }
    }

    private deleteKey(node: BTreeNode, key: string): void {
        // Simplified deletion - in production would handle all B-tree deletion cases
        if (node.isLeaf) {
            const index = node.keys.indexOf(key);
            if (index !== -1) {
                node.keys.splice(index, 1);
                node.values.delete(key);
            }
        } else {
            // Find child containing key
            let i = 0;
            while (i < node.keys.length && key > node.keys[i]) {
                i++;
            }
            this.deleteKey(node.children[i], key);
        }
    }

    private extractDocId(key: string): string {
        // Extract document ID from key (format: collection:docId:field)
        const parts = key.split(':');
        return parts[1] || key;
    }

    private extractFieldValue(value: Value): string {
        // Extract field value for indexing
        if (value.type === 'scalar') {
            return String(value.value);
        }
        return JSON.stringify(value);
    }

    private extractFieldValueFromKey(key: string): string {
        // Extract field value from key
        const parts = key.split(':');
        return parts[2] || key;
    }
}





















