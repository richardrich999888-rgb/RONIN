/**
 * KAIRON - Enforcement Layer
 * Comprehensive operation enforcement with guards and execution gate
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

// Guards
export { OperationGuard, OperationGuardConfig, OperationGuardResult } from './operation_guard';
export { IdentityGuard, IdentityGuardConfig, IdentityRole, IdentityPermission } from './identity_guard';
export { CapabilityGuard, CapabilityGuardConfig } from './capability_guard';
export { RateLimitGuard, RateLimitGuardConfig, RateLimitGuardResult } from './rate_limit_guard';
export { ResourceGuard, ResourceLimits, ResourceGuardResult } from './resource_guard';

// Execution Gate
export {
    ExecutionGate,
    EnforcementPolicy,
    EnforcementResult,
    EnforcementContext
} from './execution_gate';
