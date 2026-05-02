//! `prism-c2pa` — PRISM ↔ C2PA Compatibility Layer
//!
//! Bridges PRISM (CAPE, EACD, MPCV, AMIS) with the C2PA v2.2 standard.
//! PRISM data is embedded as custom `prism.*` assertions into C2PA manifests,
//! enabling interoperability with industry-standard content provenance tools
//! without forking either system.
//!
//! # Why This Exists
//!
//! C2PA is the emerging global standard (EU AI Act, India DPDP Act, CA AB-3211).
//! PRISM adds three capabilities C2PA lacks:
//!
//! - **Active detection** (EACD detects AI content from raw bytes — C2PA only records what creators claim)
//! - **Distributed verification** (MPCV BFT quorum — C2PA relies on single-signer trust)
//! - **Post-quantum security** (Dilithium-3 — C2PA uses classical crypto vulnerable to quantum)
//!
//! # Quick Start
//!
//! ```no_run
//! use prism_c2pa::{PrismC2paReader, PrismC2paWriter, TrustLevel};
//! use prism_c2pa::signer_adapter::DilithiumC2paSigner;
//!
//! // WRITE: Build a PRISM-enhanced manifest
//! let signer = DilithiumC2paSigner::new_ephemeral();
//! let writer = PrismC2paWriter::new(&signer);
//! // writer.build_manifest(&cpc, Some(&eacd), None, None)?;
//!
//! // READ: Analyze a manifest
//! let reader = PrismC2paReader::new();
//! // let report = reader.analyze_manifest(Some(&manifest))?;
//! // match report.trust_level { ... }
//! ```
//!
//! # Module Overview
//!
//! | Module | Purpose |
//! |--------|---------|
//! | [`types`] | Error types, `TrustLevel`, assertion label constants |
//! | [`assertion_types`] | Serializable structs for all 6 `prism.*` assertions |
//! | [`assertion_bridge`] | Encode/decode PRISM domain types ↔ assertion structs |
//! | [`manifest_bridge`] | CPC ↔ C2PA `ManifestDefinition` conversion |
//! | [`signer_adapter`] | Dual-signing: Ed25519 (C2PA) + Dilithium-3 (PRISM PQC) |
//! | [`reader`] | Extract PRISM data from manifests, compute `TrustLevel` |
//! | [`writer`] | Assemble PRISM-enhanced manifests from domain types |
//! | [`validator`] | Validation matrix: C2PA × EACD × MPCV → `TrustLevel` |
//! | [`pqc_upgrade`] | Add Dilithium-3 signatures to existing C2PA manifests |

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod assertion_bridge;
pub mod assertion_types;
pub mod manifest_bridge;
pub mod pqc_upgrade;
pub mod reader;
pub mod signer_adapter;
pub mod types;
pub mod validator;
pub mod writer;

// ═══════════════════════════════════════════════════════════════════════════
// Re-exports for ergonomic top-level access
// ═══════════════════════════════════════════════════════════════════════════

/// The combined PRISM + C2PA analysis report.
pub use reader::{PrismC2paReader, PrismC2paReport};
/// The manifest writer that produces PRISM-enhanced C2PA manifests.
pub use writer::PrismC2paWriter;
/// The validation matrix result.
pub use validator::{PrismC2paValidator, ValidationReport};
/// Trust levels computed from C2PA + PRISM signals.
pub use types::TrustLevel;
/// The PRISM-C2PA error type.
pub use types::PrismC2paError;
/// Manifest bridge types.
pub use manifest_bridge::{ManifestDefinition, ManifestExtraction};
/// PQC upgrade functionality.
pub use pqc_upgrade::{upgrade_to_pqc, add_pqc_assertion};
