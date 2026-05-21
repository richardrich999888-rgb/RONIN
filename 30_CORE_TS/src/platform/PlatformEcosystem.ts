/**
 * KAIRON - Platform Ecosystem
 * Creates network effects and platform lock-in for billion-dollar valuation
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';

export interface Extension {
    id: string;
    name: string;
    version: string;
    author: string;
    description: string;
    category: ExtensionCategory;
    price: number; // 0 for free
    downloads: number;
    rating: number;
    reviews: Review[];
    code: string; // Extension code/plugin
    dependencies: string[];
    compatibleVersions: string[];
    createdAt: number;
    updatedAt: number;
}

export type ExtensionCategory = 
    | 'storage' 
    | 'network' 
    | 'security' 
    | 'analytics' 
    | 'integration' 
    | 'ai-ml' 
    | 'visualization'
    | 'workflow';

export interface Review {
    userId: string;
    rating: number; // 1-5
    comment: string;
    timestamp: number;
}

export interface Marketplace {
    extensions: Map<string, Extension>;
    categories: Map<ExtensionCategory, string[]>;
    trending: string[];
    featured: string[];
    totalDownloads: number;
    totalRevenue: number;
}

export interface DeveloperAccount {
    id: string;
    name: string;
    email: string;
    extensions: string[];
    revenue: number;
    rating: number;
    verified: boolean;
    createdAt: number;
}

export interface PlatformMetrics {
    totalUsers: number;
    totalExtensions: number;
    totalDownloads: number;
    totalRevenue: number;
    activeDevelopers: number;
    networkEffectScore: number; // 0-100
    platformHealth: 'healthy' | 'growing' | 'dominant';
}

export class PlatformEcosystem {
    private marketplace: Marketplace;
    private developers: Map<string, DeveloperAccount>;
    private nodes: Map<string, HardenedKaironNode>;
    private metrics: PlatformMetrics;

    constructor() {
        this.marketplace = {
            extensions: new Map(),
            categories: new Map(),
            trending: [],
            featured: [],
            totalDownloads: 0,
            totalRevenue: 0
        };
        this.developers = new Map();
        this.nodes = new Map();
        this.metrics = {
            totalUsers: 0,
            totalExtensions: 0,
            totalDownloads: 0,
            totalRevenue: 0,
            activeDevelopers: 0,
            networkEffectScore: 0,
            platformHealth: 'healthy'
        };
    }

    /**
     * Register a developer account
     */
    registerDeveloper(account: Omit<DeveloperAccount, 'id' | 'extensions' | 'revenue' | 'rating' | 'createdAt'>): DeveloperAccount {
        const developer: DeveloperAccount = {
            ...account,
            id: `dev_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            extensions: [],
            revenue: 0,
            rating: 0,
            createdAt: Date.now()
        };
        
        this.developers.set(developer.id, developer);
        this.updateMetrics();
        
        return developer;
    }

    /**
     * Publish an extension to marketplace
     */
    publishExtension(developerId: string, extension: Omit<Extension, 'id' | 'downloads' | 'rating' | 'reviews' | 'createdAt' | 'updatedAt'>): Extension {
        const developer = this.developers.get(developerId);
        if (!developer) {
            throw new Error('Developer not found');
        }

        const fullExtension: Extension = {
            ...extension,
            id: `ext_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            downloads: 0,
            rating: 0,
            reviews: [],
            createdAt: Date.now(),
            updatedAt: Date.now()
        };

        this.marketplace.extensions.set(fullExtension.id, fullExtension);
        developer.extensions.push(fullExtension.id);
        
        // Update categories
        if (!this.marketplace.categories.has(fullExtension.category)) {
            this.marketplace.categories.set(fullExtension.category, []);
        }
        this.marketplace.categories.get(fullExtension.category)!.push(fullExtension.id);

        this.updateMetrics();
        this.updateTrending();
        
        return fullExtension;
    }

    /**
     * Install extension on a node
     */
    async installExtension(nodeId: string, extensionId: string): Promise<void> {
        const extension = this.marketplace.extensions.get(extensionId);
        if (!extension) {
            throw new Error('Extension not found');
        }

        const node = this.nodes.get(nodeId);
        if (!node) {
            throw new Error('Node not found');
        }

        // Check compatibility
        // In production, would validate version compatibility
        
        // Install extension (would execute extension code)
        extension.downloads++;
        this.marketplace.totalDownloads++;
        
        // Update developer revenue if paid extension
        if (extension.price > 0) {
            const developer = Array.from(this.developers.values())
                .find(d => d.extensions.includes(extensionId));
            if (developer) {
                developer.revenue += extension.price;
                this.marketplace.totalRevenue += extension.price;
            }
        }

        this.updateMetrics();
        this.updateTrending();
    }

    /**
     * Review an extension
     */
    addReview(extensionId: string, review: Review): void {
        const extension = this.marketplace.extensions.get(extensionId);
        if (!extension) {
            throw new Error('Extension not found');
        }

        extension.reviews.push(review);
        
        // Update rating
        const totalRating = extension.reviews.reduce((sum, r) => sum + r.rating, 0);
        extension.rating = totalRating / extension.reviews.length;

        this.updateMetrics();
    }

    /**
     * Search extensions
     */
    searchExtensions(query: string, category?: ExtensionCategory): Extension[] {
        const results: Extension[] = [];
        
        for (const extension of this.marketplace.extensions.values()) {
            if (category && extension.category !== category) {
                continue;
            }
            
            const matches = 
                extension.name.toLowerCase().includes(query.toLowerCase()) ||
                extension.description.toLowerCase().includes(query.toLowerCase()) ||
                extension.author.toLowerCase().includes(query.toLowerCase());
            
            if (matches) {
                results.push(extension);
            }
        }

        // Sort by rating and downloads
        return results.sort((a, b) => {
            const scoreA = a.rating * 1000 + a.downloads;
            const scoreB = b.rating * 1000 + b.downloads;
            return scoreB - scoreA;
        });
    }

    /**
     * Get trending extensions
     */
    getTrendingExtensions(limit: number = 10): Extension[] {
        return this.marketplace.trending
            .slice(0, limit)
            .map(id => this.marketplace.extensions.get(id)!)
            .filter(Boolean);
    }

    /**
     * Register a node (creates network effect)
     */
    registerNode(nodeId: string, node: HardenedKaironNode): void {
        this.nodes.set(nodeId, node);
        this.metrics.totalUsers++;
        this.updateMetrics();
    }

    /**
     * Calculate network effect score
     */
    private calculateNetworkEffectScore(): number {
        const userCount = this.metrics.totalUsers;
        const extensionCount = this.metrics.totalExtensions;
        const downloadCount = this.metrics.totalDownloads;
        const developerCount = this.metrics.activeDevelopers;

        // Network effect formula: (users * extensions * downloads) / (developers * 1000)
        // Higher score = stronger network effects
        const score = Math.min(100, (userCount * extensionCount * downloadCount) / (Math.max(developerCount, 1) * 1000));
        
        return Math.round(score);
    }

    /**
     * Update trending extensions
     */
    private updateTrending(): void {
        const extensions = Array.from(this.marketplace.extensions.values());
        
        // Sort by recent downloads and rating
        const trending = extensions
            .sort((a, b) => {
                const scoreA = a.downloads * 0.7 + a.rating * 100 * 0.3;
                const scoreB = b.downloads * 0.7 + b.rating * 100 * 0.3;
                return scoreB - scoreA;
            })
            .slice(0, 20)
            .map(e => e.id);

        this.marketplace.trending = trending;
    }

    /**
     * Update platform metrics
     */
    private updateMetrics(): void {
        this.metrics.totalExtensions = this.marketplace.extensions.size;
        this.metrics.totalDownloads = this.marketplace.totalDownloads;
        this.metrics.totalRevenue = this.marketplace.totalRevenue;
        this.metrics.activeDevelopers = Array.from(this.developers.values())
            .filter(d => d.extensions.length > 0).length;
        
        this.metrics.networkEffectScore = this.calculateNetworkEffectScore();
        
        // Determine platform health
        if (this.metrics.networkEffectScore >= 80) {
            this.metrics.platformHealth = 'dominant';
        } else if (this.metrics.networkEffectScore >= 50) {
            this.metrics.platformHealth = 'growing';
        } else {
            this.metrics.platformHealth = 'healthy';
        }
    }

    /**
     * Get platform metrics
     */
    getMetrics(): PlatformMetrics {
        return { ...this.metrics };
    }

    /**
     * Get marketplace statistics
     */
    getMarketplaceStats(): {
        totalExtensions: number;
        totalDownloads: number;
        totalRevenue: number;
        categories: number;
        topCategory: ExtensionCategory | null;
        averageRating: number;
    } {
        const extensions = Array.from(this.marketplace.extensions.values());
        const totalRating = extensions.reduce((sum, e) => sum + e.rating, 0);
        const avgRating = extensions.length > 0 ? totalRating / extensions.length : 0;

        // Find top category
        let topCategory: ExtensionCategory | null = null;
        let maxCount = 0;
        for (const [category, ids] of this.marketplace.categories.entries()) {
            if (ids.length > maxCount) {
                maxCount = ids.length;
                topCategory = category;
            }
        }

        return {
            totalExtensions: extensions.length,
            totalDownloads: this.marketplace.totalDownloads,
            totalRevenue: this.marketplace.totalRevenue,
            categories: this.marketplace.categories.size,
            topCategory,
            averageRating: avgRating
        };
    }
}




















