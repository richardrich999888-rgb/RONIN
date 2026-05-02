//! SrVE — Source Verification Engine.
//!
//! Verifies the credibility and existence of the content's source domain.
//!
//! Phase 14 implementation:
//!   1. Domain reputation: hardcoded trusted / high-risk lists as a baseline.
//!      Full WHOIS integration is Phase 15.
//!   2. TLS check: HEAD request to the domain with 3s timeout.
//!      Confirms the domain exists and has valid HTTPS.
//!
//! Note: source_trust is a Bayesian prior, not a verdict.
//! A high-trust source can publish AI-generated content.
//! A low-trust source can publish genuine content.
//! SrVE gives CCVL a prior; PRISM + NECA provide the evidence.
//!
//! If no source_url is provided, returns trust=None (neutral).

use reqwest::Client;

use super::SrveResult;
use crate::models::PceRequest;

// ── Known domain trust lists ──────────────────────────────────────────────────

/// Government and major media domains with established credibility.
const HIGH_TRUST_DOMAINS: &[&str] = &[
    "pib.gov.in",
    "nic.in",
    "mha.gov.in",
    "mib.gov.in",
    "bbc.com",
    "bbc.co.uk",
    "reuters.com",
    "apnews.com",
    "afp.com",
    "thehindu.com",
    "indianexpress.com",
    "hindustantimes.com",
    "pti.in",
    "ptinews.com",
    "ani.in",
    "ians.in",
    "ndtv.com",
    "theprint.in",
    "thewire.in",
    "gov.in",
    "gov.uk",
    "gov.us",
    "europa.eu",
];

/// TLDs with low barriers to registration, historically associated with spam.
const HIGH_RISK_TLDS: &[&str] = &[
    ".xyz",
    ".click",
    ".tk",
    ".ml",
    ".cf",
    ".ga",
    ".gq",
    ".pw",
    ".top",
    ".stream",
    ".download",
    ".loan",
];

pub async fn verify(req: &PceRequest, http: &Client) -> SrveResult {
    let source_url = match &req.metadata.source_url {
        Some(u) => u,
        None => {
            return SrveResult {
                trust: None,
                verified: None,
                tier: None,
                error: Some("no_source_url".into()),
            }
        }
    };

    // Extract domain from URL
    let domain = extract_domain(source_url);

    // ── Domain reputation ─────────────────────────────────────────────────────
    let (trust, tier) = compute_trust(&domain);

    // ── TLS check (HEAD request, network_timeout from HTTP client) ────────────
    // Use HTTPS scheme to verify TLS validity
    let https_url = if source_url.starts_with("http://") {
        source_url.replacen("http://", "https://", 1)
    } else {
        source_url.clone()
    };

    let verified = match http.head(&https_url).send().await {
        Ok(resp) => Some(resp.status().is_success() || resp.status().as_u16() < 500),
        Err(_) => Some(false), // Connection refused or TLS error
    };

    SrveResult {
        trust: Some(trust),
        verified,
        tier: Some(tier.into()),
        error: None,
    }
}

/// Extract the registrable domain from a URL.
fn extract_domain(url: &str) -> String {
    let without_scheme = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");

    let domain = without_scheme.split('/').next().unwrap_or(without_scheme);

    // Remove port if present
    let domain = domain.split(':').next().unwrap_or(domain);

    domain.to_lowercase()
}

/// Compute a trust score and tier for the domain.
///
/// Returns:
///   (0.90, "high")    — known high-trust domain
///   (0.15, "low")     — high-risk TLD
///   (0.45, "unknown") — unknown domain (neutral baseline)
fn compute_trust(domain: &str) -> (f64, &'static str) {
    // Check known high-trust list (exact match or suffix match for subdomains)
    for &trusted in HIGH_TRUST_DOMAINS {
        if domain == trusted || domain.ends_with(&format!(".{trusted}")) {
            return (0.90, "high");
        }
    }

    // Check high-risk TLDs
    for &tld in HIGH_RISK_TLDS {
        if domain.ends_with(tld) {
            return (0.15, "low");
        }
    }

    // Unknown domain: neutral baseline
    (0.45, "unknown")
}
