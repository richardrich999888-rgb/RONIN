/**
 * @aeon/security
 *
 * Shared security primitives and trust-boundary types only.
 * No business logic. Used by Verification, Policy Engine, Ledger, SDK.
 *
 * RFC-AEON-0009: Security Architecture & Resilience.
 */

/** Trust boundary labels for layer enforcement. */
export type TrustBoundary =
  | "SIGNAL_EDGE"
  | "VERIFICATION"
  | "KERNEL_CORE"
  | "VM_SANDBOX"
  | "EXTERNAL";

/** Placeholder for payload hash type (implementation in verification/ledger). */
export type PayloadHash = string;

/** Placeholder for DID type (implementation in verification/identity). */
export type PrincipalId = string;
