/**
 * KAIRON - Security Manager
 * Authentication, authorization, and encryption
 * Includes Post-Quantum Cryptography (PQC) support
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import {
    PQCEncryptionService,
    PQCOperationSigning,
    PQCConfig,
    HybridEncryption,
    KyberKeyExchange,
    DilithiumSignature
} from './PQCCrypto';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface User {
    id: string;
    email?: string;
    roles?: string[];
    capabilities?: string[];
}

export interface AuthConfig {
    type: 'jwt' | 'api_key' | 'oauth2';
    secret?: string;
    issuer?: string;
    [key: string]: any;
}

export interface EncryptionConfig {
    algorithm: 'aes-256-gcm';
    key?: string;
    keyDerivation?: 'pbkdf2';
}

export interface SecurityConfig {
    auth: AuthConfig;
    encryption?: EncryptionConfig;
    pqc?: PQCConfig; // Post-Quantum Cryptography configuration
}

export interface Capability {
    action: string;
    resource: string;
}

// ═══════════════════════════════════════════════════════════════════════════════
// AUTH SERVICE
// ═══════════════════════════════════════════════════════════════════════════════

export class AuthService {
    private config: AuthConfig;
    private apiKeys: Map<string, User> = new Map();

    constructor(config: AuthConfig) {
        this.config = config;
    }

    /**
     * Verify JWT token
     */
    async verifyToken(token: string): Promise<User> {
        if (this.config.type === 'jwt') {
            // In production, use a JWT library like jose or jsonwebtoken
            // This is a simplified implementation
            try {
                const parts = token.split('.');
                if (parts.length !== 3) {
                    throw new Error('Invalid JWT format');
                }

                const payload = JSON.parse(atob(parts[1]));

                // Verify expiration
                if (payload.exp && payload.exp < Date.now() / 1000) {
                    throw new Error('Token expired');
                }

                return {
                    id: payload.sub || payload.id,
                    email: payload.email,
                    roles: payload.roles || [],
                    capabilities: payload.capabilities || []
                };
            } catch (error) {
                throw new Error(`Token verification failed: ${error}`);
            }
        } else if (this.config.type === 'api_key') {
            return this.verifyApiKey(token);
        } else {
            throw new Error(`Auth type ${this.config.type} not implemented`);
        }
    }

    /**
     * Verify API key
     */
    private verifyApiKey(key: string): User {
        const user = this.apiKeys.get(key);
        if (!user) {
            throw new Error('Invalid API key');
        }
        return user;
    }

    /**
     * Register API key
     */
    registerApiKey(key: string, user: User): void {
        this.apiKeys.set(key, user);
    }

    /**
     * Generate API key (simple implementation)
     */
    generateApiKey(): string {
        return `kairon_${Math.random().toString(36).substring(2, 15)}${Math.random().toString(36).substring(2, 15)}`;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// CAPABILITY SERVICE
// ═══════════════════════════════════════════════════════════════════════════════

export class CapabilityService {
    /**
     * Check if user has capability
     */
    hasCapability(user: User, action: string, resource: string): boolean {
        // Check explicit capabilities
        if (user.capabilities) {
            const capability = `${action}:${resource}`;
            if (user.capabilities.includes(capability) || user.capabilities.includes('*:*')) {
                return true;
            }
        }

        // Check role-based permissions (simplified)
        if (user.roles) {
            // Admin role has all permissions
            if (user.roles.includes('admin')) {
                return true;
            }

            // Role-based checks would go here
            // Example: 'editor' role can 'write' to 'document' resources
            if (user.roles.includes('editor') && action === 'write' && resource.startsWith('document:')) {
                return true;
            }

            if (user.roles.includes('viewer') && action === 'read') {
                return true;
            }
        }

        return false;
    }

    /**
     * Validate capability object
     */
    validateCapability(cap: Capability): boolean {
        return !!cap.action && !!cap.resource;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// ENCRYPTION SERVICE
// ═══════════════════════════════════════════════════════════════════════════════

export class EncryptionService {
    private config: EncryptionConfig;
    private key: CryptoKey | null = null;

    constructor(config: EncryptionConfig) {
        this.config = config;
    }

    /**
     * Initialize encryption (derive key if needed)
     */
    async init(password?: string): Promise<void> {
        if (this.config.key) {
            // Use provided key
            // In production, derive key properly
            this.key = await this.importKey(this.config.key);
        } else if (password) {
            // Derive key from password
            this.key = await this.deriveKey(password);
        } else {
            throw new Error('Encryption key or password required');
        }
    }

    /**
     * Import key from string
     */
    private async importKey(keyString: string): Promise<CryptoKey> {
        // Simplified - in production use proper key import
        const keyData = new TextEncoder().encode(keyString.slice(0, 32));
        return crypto.subtle.importKey(
            'raw',
            keyData,
            { name: 'AES-GCM' },
            false,
            ['encrypt', 'decrypt']
        );
    }

    /**
     * Derive key from password
     */
    private async deriveKey(password: string): Promise<CryptoKey> {
        const encoder = new TextEncoder();
        const passwordData = encoder.encode(password);
        const salt = encoder.encode('kairon-salt'); // In production, use random salt

        const keyMaterial = await crypto.subtle.importKey(
            'raw',
            passwordData,
            'PBKDF2',
            false,
            ['deriveKey']
        );

        return crypto.subtle.deriveKey(
            {
                name: 'PBKDF2',
                salt: salt,
                iterations: 100000,
                hash: 'SHA-256'
            },
            keyMaterial,
            { name: 'AES-GCM', length: 256 },
            false,
            ['encrypt', 'decrypt']
        );
    }

    /**
     * Encrypt operation
     */
    async encrypt(data: any): Promise<string> {
        if (!this.key) {
            throw new Error('Encryption not initialized');
        }

        const encoder = new TextEncoder();
        const dataBytes = encoder.encode(JSON.stringify(data));
        const iv = crypto.getRandomValues(new Uint8Array(12)); // 96-bit IV for GCM

        const encrypted = await crypto.subtle.encrypt(
            {
                name: 'AES-GCM',
                iv: iv
            },
            this.key,
            dataBytes
        );

        // Combine IV and encrypted data
        const combined = new Uint8Array(iv.length + encrypted.byteLength);
        combined.set(iv);
        combined.set(new Uint8Array(encrypted), iv.length);

        // Base64 encode
        return btoa(String.fromCharCode(...combined));
    }

    /**
     * Decrypt operation
     */
    async decrypt(encryptedData: string): Promise<any> {
        if (!this.key) {
            throw new Error('Encryption not initialized');
        }

        // Decode from base64
        const combined = Uint8Array.from(atob(encryptedData), c => c.charCodeAt(0));

        // Extract IV and encrypted data
        const iv = combined.slice(0, 12);
        const encrypted = combined.slice(12);

        const decrypted = await crypto.subtle.decrypt(
            {
                name: 'AES-GCM',
                iv: iv
            },
            this.key,
            encrypted
        );

        const decoder = new TextDecoder();
        return JSON.parse(decoder.decode(decrypted));
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// SECURITY MANAGER
// ═══════════════════════════════════════════════════════════════════════════════

export class SecurityManager {
    private authService: AuthService;
    private capabilityService: CapabilityService;
    private encryptionService: EncryptionService | null = null;
    private pqcService: PQCEncryptionService | null = null;
    private pqcSigning: PQCOperationSigning | null = null;

    constructor(config: SecurityConfig) {
        this.authService = new AuthService(config.auth);
        this.capabilityService = new CapabilityService();

        if (config.encryption) {
            this.encryptionService = new EncryptionService(config.encryption);
        }

        // Initialize Post-Quantum Cryptography if configured
        if (config.pqc) {
            this.pqcService = new PQCEncryptionService(config.pqc);
            this.pqcSigning = new PQCOperationSigning(this.pqcService);
        }
    }

    /**
     * Initialize security manager
     */
    async init(password?: string): Promise<void> {
        if (this.encryptionService) {
            await this.encryptionService.init(password);
        }

        // Initialize PQC service
        if (this.pqcService) {
            await this.pqcService.init();
        }
    }

    /**
     * Authenticate user
     */
    async authenticate(token: string): Promise<User> {
        return this.authService.verifyToken(token);
    }

    /**
     * Authorize user action
     */
    async authorize(user: User, action: string, resource: string): Promise<boolean> {
        return this.capabilityService.hasCapability(user, action, resource);
    }

    /**
     * Encrypt data
     */
    async encrypt(data: any): Promise<string> {
        if (!this.encryptionService) {
            throw new Error('Encryption not configured');
        }
        return this.encryptionService.encrypt(data);
    }

    /**
     * Decrypt data
     */
    async decrypt(encryptedData: string): Promise<any> {
        if (!this.encryptionService) {
            throw new Error('Encryption not configured');
        }
        return this.encryptionService.decrypt(encryptedData);
    }

    /**
     * Get auth service
     */
    getAuthService(): AuthService {
        return this.authService;
    }

    /**
     * Get capability service
     */
    getCapabilityService(): CapabilityService {
        return this.capabilityService;
    }

    /**
     * Get encryption service
     */
    getEncryptionService(): EncryptionService | null {
        return this.encryptionService;
    }

    /**
     * Get PQC encryption service
     */
    getPQCService(): PQCEncryptionService | null {
        return this.pqcService;
    }

    /**
     * Get PQC operation signing
     */
    getPQCSigning(): PQCOperationSigning | null {
        return this.pqcSigning;
    }

    /**
     * Encrypt with PQC (quantum-resistant)
     */
    async encryptWithPQC(data: any, recipientPublicKey?: Uint8Array): Promise<any> {
        if (!this.pqcService) {
            throw new Error('PQC service not configured');
        }
        return await this.pqcService.encryptOperation(data, recipientPublicKey);
    }

    /**
     * Decrypt with PQC
     */
    async decryptWithPQC(encrypted: any): Promise<any> {
        if (!this.pqcService) {
            throw new Error('PQC service not configured');
        }
        return await this.pqcService.decryptOperation(encrypted);
    }

    /**
     * Sign operation with PQC signature
     */
    async signOperationWithPQC(operation: any): Promise<any> {
        if (!this.pqcSigning) {
            throw new Error('PQC signing not configured');
        }
        return await this.pqcSigning.sign(operation);
    }

    /**
     * Verify PQC signature
     */
    async verifyPQCSignature(signedOperation: any): Promise<boolean> {
        if (!this.pqcSigning) {
            throw new Error('PQC signing not configured');
        }
        return await this.pqcSigning.verify(signedOperation);
    }
}

