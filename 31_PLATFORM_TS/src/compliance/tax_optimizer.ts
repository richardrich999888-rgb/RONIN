/**
 * KAIRON Platform - Tax & Compliance Optimizer
 * Data residency, tax optimization, and regulatory compliance
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * Optimizes for tax efficiency and regulatory compliance
 */

import { Tenant, TenantSettings } from '../types';

export interface TaxConfig {
    dataResidencyRules?: Map<string, string[]>; // country -> allowed regions
    taxOptimizationEnabled?: boolean;
    gdprCompliant?: boolean;
    hipaaCompliant?: boolean;
    soxCompliant?: boolean;
    autoRegionSelection?: boolean;
}

export interface ComplianceRule {
    type: 'gdpr' | 'hipaa' | 'sox' | 'ccpa' | 'custom';
    region: string;
    requirements: string[];
}

/**
 * Tax & Compliance Optimizer
 * Optimizes data placement for tax efficiency and compliance
 */
export class TaxOptimizer {
    private config: TaxConfig;
    private complianceRules: Map<string, ComplianceRule[]> = new Map();

    constructor(config: TaxConfig = {}) {
        this.config = {
            dataResidencyRules: config.dataResidencyRules || new Map(),
            taxOptimizationEnabled: config.taxOptimizationEnabled !== false,
            gdprCompliant: config.gdprCompliant !== false,
            hipaaCompliant: config.hipaaCompliant || false,
            soxCompliant: config.soxCompliant || false,
            autoRegionSelection: config.autoRegionSelection !== false,
            ...config,
        };

        this.initializeComplianceRules();
    }

    /**
     * Select optimal region for tenant based on tax and compliance
     */
    async selectOptimalRegion(tenant: Tenant, dataType: string): Promise<string> {
        if (!this.config.autoRegionSelection) {
            return tenant.settings.region || 'us-east-1';
        }

        // Tax-optimized region selection
        const optimalRegion = await this.calculateOptimalRegion(tenant, dataType);

        return optimalRegion;
    }

    /**
     * Calculate optimal region based on tax and compliance
     */
    private async calculateOptimalRegion(tenant: Tenant, dataType: string): Promise<string> {
        // Tax-optimized regions (lower tax jurisdictions)
        const taxOptimizedRegions = [
            'us-east-1',      // Delaware (low corporate tax)
            'eu-west-1',      // Ireland (low corporate tax)
            'ap-southeast-1', // Singapore (low tax)
            'us-west-2',      // Oregon (no sales tax)
        ];

        // Compliance-required regions
        const complianceRegions = this.getComplianceRegions(tenant, dataType);

        // Intersect tax-optimized with compliance-allowed
        const allowedRegions = complianceRegions.length > 0
            ? taxOptimizedRegions.filter(r => complianceRegions.includes(r))
            : taxOptimizedRegions;

        // Select region with lowest tax burden
        return allowedRegions[0] || 'us-east-1';
    }

    /**
     * Get compliance-required regions
     */
    private getComplianceRegions(tenant: Tenant, dataType: string): string[] {
        const regions: string[] = [];

        // GDPR requires EU region for EU data
        if (this.config.gdprCompliant && this.isEUData(tenant)) {
            regions.push('eu-west-1', 'eu-central-1', 'eu-north-1');
        }

        // HIPAA may require US region
        if (this.config.hipaaCompliant && this.isHealthData(dataType)) {
            regions.push('us-east-1', 'us-west-2');
        }

        // Data residency rules
        const residencyRules = this.config.dataResidencyRules!.get(tenant.settings.dataResidency || '');
        if (residencyRules) {
            regions.push(...residencyRules);
        }

        return regions;
    }

    /**
     * Optimize data placement for tax efficiency
     */
    async optimizeDataPlacement(tenantId: string, dataSize: number): Promise<{
        region: string;
        estimatedTaxSavings: number;
        complianceScore: number;
    }> {
        const tenant = { id: tenantId } as Tenant; // Would fetch from DB
        const optimalRegion = await this.selectOptimalRegion(tenant, 'general');

        // Calculate tax savings
        const taxSavings = this.calculateTaxSavings(optimalRegion, dataSize);

        // Calculate compliance score
        const complianceScore = this.calculateComplianceScore(tenant, optimalRegion);

        return {
            region: optimalRegion,
            estimatedTaxSavings: taxSavings,
            complianceScore,
        };
    }

    /**
     * Calculate tax savings from region selection
     */
    private calculateTaxSavings(region: string, dataSize: number): number {
        // Tax rates by region (example)
        const taxRates: Record<string, number> = {
            'us-east-1': 0.08,      // Delaware: 8% corporate tax
            'eu-west-1': 0.125,     // Ireland: 12.5% corporate tax
            'ap-southeast-1': 0.17, // Singapore: 17% corporate tax
            'us-west-2': 0.08,      // Oregon: 8% corporate tax
        };

        const baseRate = 0.21; // US federal rate
        const regionRate = taxRates[region] || baseRate;
        const savings = (baseRate - regionRate) * dataSize * 0.01; // 1% of data value

        return savings;
    }

    /**
     * Calculate compliance score
     */
    private calculateComplianceScore(tenant: Tenant, region: string): number {
        let score = 100;

        // GDPR compliance
        if (this.config.gdprCompliant && this.isEUData(tenant)) {
            if (!region.startsWith('eu-')) {
                score -= 50;
            }
        }

        // HIPAA compliance
        if (this.config.hipaaCompliant) {
            if (!region.startsWith('us-')) {
                score -= 30;
            }
        }

        // Data residency
        if (tenant.settings.dataResidency) {
            const allowed = this.config.dataResidencyRules!.get(tenant.settings.dataResidency);
            if (allowed && !allowed.includes(region)) {
                score -= 40;
            }
        }

        return Math.max(0, score);
    }

    /**
     * Check if tenant data is EU data
     */
    private isEUData(tenant: Tenant): boolean {
        // Would check tenant location or data origin
        return tenant.settings.dataResidency?.startsWith('eu') || false;
    }

    /**
     * Check if data type is health data
     */
    private isHealthData(dataType: string): boolean {
        return dataType.toLowerCase().includes('health') ||
               dataType.toLowerCase().includes('medical') ||
               dataType.toLowerCase().includes('phi');
    }

    /**
     * Initialize compliance rules
     */
    private initializeComplianceRules(): void {
        // GDPR rules
        if (this.config.gdprCompliant) {
            this.complianceRules.set('gdpr', [{
                type: 'gdpr',
                region: 'eu',
                requirements: ['data_residency', 'right_to_deletion', 'data_portability'],
            }]);
        }

        // HIPAA rules
        if (this.config.hipaaCompliant) {
            this.complianceRules.set('hipaa', [{
                type: 'hipaa',
                region: 'us',
                requirements: ['encryption_at_rest', 'access_controls', 'audit_logging'],
            }]);
        }

        // SOX rules
        if (this.config.soxCompliant) {
            this.complianceRules.set('sox', [{
                type: 'sox',
                region: 'us',
                requirements: ['audit_trail', 'data_retention', 'access_controls'],
            }]);
        }
    }

    /**
     * Get compliance status
     */
    getComplianceStatus(tenant: Tenant): {
        gdpr: boolean;
        hipaa: boolean;
        sox: boolean;
        overall: boolean;
    } {
        return {
            gdpr: this.config.gdprCompliant!,
            hipaa: this.config.hipaaCompliant!,
            sox: this.config.soxCompliant!,
            overall: true, // Would check actual compliance
        };
    }
}




















