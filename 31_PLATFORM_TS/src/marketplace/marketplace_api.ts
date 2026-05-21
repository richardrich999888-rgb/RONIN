/**
 * KAIRON Platform - Marketplace API
 * Extension registry and marketplace
 */

export type ExtensionType = 'schema' | 'integration' | 'extension' | 'template' | 'tool';

export interface Extension {
    id: string;
    name: string;
    description: string;
    type: ExtensionType;
    author: string;
    version: string;
    category: string;
    tags: string[];
    downloads: number;
    rating: number;
    price: number; // 0 for free
    createdAt: number;
    updatedAt: number;
    status: 'published' | 'draft' | 'deprecated';
    metadata: {
        schema?: any;
        code?: string;
        dependencies?: string[];
        compatibility?: string;
    };
}

export interface ExtensionReview {
    id: string;
    extensionId: string;
    userId: string;
    rating: number;
    comment: string;
    createdAt: number;
}

export class MarketplaceAPI {
    private extensions: Map<string, Extension> = new Map();
    private reviews: Map<string, ExtensionReview[]> = new Map();

    /**
     * Publish extension
     */
    async publishExtension(extension: Omit<Extension, 'id' | 'createdAt' | 'updatedAt' | 'downloads' | 'rating' | 'status'>): Promise<Extension> {
        const id = `ext_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
        
        const fullExtension: Extension = {
            ...extension,
            id,
            downloads: 0,
            rating: 0,
            createdAt: Date.now(),
            updatedAt: Date.now(),
            status: 'published',
        };

        this.extensions.set(id, fullExtension);
        this.reviews.set(id, []);

        return fullExtension;
    }

    /**
     * Get extension by ID
     */
    getExtension(extensionId: string): Extension | null {
        return this.extensions.get(extensionId) || null;
    }

    /**
     * Search extensions
     */
    searchExtensions(query: {
        type?: ExtensionType;
        category?: string;
        tags?: string[];
        search?: string;
        minRating?: number;
        freeOnly?: boolean;
    }): Extension[] {
        let results = Array.from(this.extensions.values())
            .filter(ext => ext.status === 'published');

        if (query.type) {
            results = results.filter(ext => ext.type === query.type);
        }

        if (query.category) {
            results = results.filter(ext => ext.category === query.category);
        }

        if (query.tags && query.tags.length > 0) {
            results = results.filter(ext =>
                query.tags!.some(tag => ext.tags.includes(tag))
            );
        }

        if (query.search) {
            const searchLower = query.search.toLowerCase();
            results = results.filter(ext =>
                ext.name.toLowerCase().includes(searchLower) ||
                ext.description.toLowerCase().includes(searchLower)
            );
        }

        if (query.minRating) {
            results = results.filter(ext => ext.rating >= query.minRating!);
        }

        if (query.freeOnly) {
            results = results.filter(ext => ext.price === 0);
        }

        return results.sort((a, b) => b.downloads - a.downloads);
    }

    /**
     * Download extension
     */
    async downloadExtension(extensionId: string): Promise<Extension> {
        const extension = this.extensions.get(extensionId);
        if (!extension) {
            throw new Error(`Extension ${extensionId} not found`);
        }

        extension.downloads++;
        extension.updatedAt = Date.now();

        return extension;
    }

    /**
     * Add review
     */
    async addReview(extensionId: string, review: Omit<ExtensionReview, 'id' | 'extensionId' | 'createdAt'>): Promise<ExtensionReview> {
        const extension = this.extensions.get(extensionId);
        if (!extension) {
            throw new Error(`Extension ${extensionId} not found`);
        }

        const fullReview: ExtensionReview = {
            ...review,
            id: `review_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            extensionId,
            createdAt: Date.now(),
        };

        const reviews = this.reviews.get(extensionId) || [];
        reviews.push(fullReview);
        this.reviews.set(extensionId, reviews);

        // Update extension rating
        const avgRating = reviews.reduce((sum, r) => sum + r.rating, 0) / reviews.length;
        extension.rating = avgRating;
        extension.updatedAt = Date.now();

        return fullReview;
    }

    /**
     * Get reviews for extension
     */
    getReviews(extensionId: string): ExtensionReview[] {
        return this.reviews.get(extensionId) || [];
    }

    /**
     * List popular extensions
     */
    getPopularExtensions(limit: number = 10): Extension[] {
        return Array.from(this.extensions.values())
            .filter(ext => ext.status === 'published')
            .sort((a, b) => b.downloads - a.downloads)
            .slice(0, limit);
    }

    /**
     * List recent extensions
     */
    getRecentExtensions(limit: number = 10): Extension[] {
        return Array.from(this.extensions.values())
            .filter(ext => ext.status === 'published')
            .sort((a, b) => b.createdAt - a.createdAt)
            .slice(0, limit);
    }

    /**
     * Get extensions by author
     */
    getExtensionsByAuthor(author: string): Extension[] {
        return Array.from(this.extensions.values())
            .filter(ext => ext.author === author && ext.status === 'published');
    }
}

