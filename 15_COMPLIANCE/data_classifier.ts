/**
 * KAIRON - Data Classifier
 * Data classification for compliance
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export type DataClassification = 'public' | 'internal' | 'confidential' | 'restricted';

export interface ClassifiedData {
    key: string;
    classification: DataClassification;
    reason: string;
    classifiedAt: number;
}

// ═══════════════════════════════════════════════════════════════════════════════
// DATA CLASSIFIER
// ═══════════════════════════════════════════════════════════════════════════════

export class DataClassifier {
    private classifications: Map<string, ClassifiedData> = new Map();
    private patterns: Map<DataClassification, RegExp[]> = new Map();

    constructor() {
        // Default patterns
        this.addPattern('restricted', [
            /ssn/i,
            /password/i,
            /secret/i,
            /credit[-_]?card/i
        ]);
        this.addPattern('confidential', [
            /email/i,
            /phone/i,
            /address/i,
            /personal/i
        ]);
    }

    /**
     * Classify data
     */
    classify(key: string, value: any): ClassifiedData {
        // Check if already classified
        const existing = this.classifications.get(key);
        if (existing) {
            return existing;
        }

        // Auto-classify based on patterns
        const classification = this.autoClassify(key, value);

        const classified: ClassifiedData = {
            key,
            classification,
            reason: `Auto-classified based on key/value patterns`,
            classifiedAt: Date.now()
        };

        this.classifications.set(key, classified);
        return classified;
    }

    /**
     * Auto-classify based on patterns
     */
    private autoClassify(key: string, value: any): DataClassification {
        // Check restricted patterns first
        const restricted = this.patterns.get('restricted') || [];
        for (const pattern of restricted) {
            if (pattern.test(key) || (typeof value === 'string' && pattern.test(value))) {
                return 'restricted';
            }
        }

        // Check confidential patterns
        const confidential = this.patterns.get('confidential') || [];
        for (const pattern of confidential) {
            if (pattern.test(key) || (typeof value === 'string' && pattern.test(value))) {
                return 'confidential';
            }
        }

        // Default to internal
        return 'internal';
    }

    /**
     * Add classification pattern
     */
    addPattern(classification: DataClassification, patterns: RegExp[]): void {
        const existing = this.patterns.get(classification) || [];
        this.patterns.set(classification, [...existing, ...patterns]);
    }

    /**
     * Get classification
     */
    getClassification(key: string): ClassifiedData | undefined {
        return this.classifications.get(key);
    }

    /**
     * Override classification
     */
    setClassification(classified: ClassifiedData): void {
        this.classifications.set(classified.key, classified);
    }

    /**
     * Check if access allowed for classification level
     */
    isAccessAllowed(dataClassification: DataClassification, userClearance: DataClassification): boolean {
        const levels: DataClassification[] = ['public', 'internal', 'confidential', 'restricted'];
        const dataLevel = levels.indexOf(dataClassification);
        const clearanceLevel = levels.indexOf(userClearance);

        return clearanceLevel >= dataLevel;
    }
}
