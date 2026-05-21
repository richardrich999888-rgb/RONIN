//! CHA — Content Hash Anchoring.
//!
//! Queries the Chrono audit service to check whether this content_hash has
//! been evaluated before.  If found, returns the previous evaluation record.
//!
//! This is the simplest submodule but enables powerful downstream reasoning:
//!   - A previously evaluated hash with a known verdict creates a history.
//!   - That history is cryptographically provable via Chrono's audit chain.
//!
//! Requires Chrono to expose GET /v1/hash/lookup/{hash}.
//! If Chrono is unreachable, returns a SubmoduleError — the submodule
//! contributes null to provenance scoring but does not block the pipeline.

use reqwest::Client;

use super::ChaResult;
use crate::models::{PceRequest, PreviousEval};

/// Response from Chrono GET /v1/hash/lookup/{hash}
#[derive(serde::Deserialize)]
struct ChronoHashResponse {
    found: bool,
    evaluated_at: Option<String>,
    verdict: Option<String>,
    proof_hash: Option<String>,
}

pub async fn anchor(
    req: &PceRequest,
    http: &Client,
    chrono_url: &str,
) -> Result<ChaResult, String> {
    let url = format!("{chrono_url}/v1/hash/lookup/{}", req.content_hash);

    let resp = http
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("connection error: {e}"))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(ChaResult {
            seen_before: false,
            previous: None,
        });
    }

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        return Err(format!("HTTP {status}"));
    }

    let body: ChronoHashResponse = resp
        .json()
        .await
        .map_err(|e| format!("response parse error: {e}"))?;

    if !body.found {
        return Ok(ChaResult {
            seen_before: false,
            previous: None,
        });
    }

    // Map Chrono's proof_hash → content_classification_hash per PCE spec.
    // When found=true, all three fields MUST be present — a partial response
    // indicates a Chrono data integrity issue and must not be silently scored.
    let previous = match (body.evaluated_at, body.verdict, body.proof_hash) {
        (Some(at), Some(verdict), Some(proof)) => Some(PreviousEval {
            evaluated_at: at,
            verdict,
            content_classification_hash: proof,
        }),
        (at, verdict, proof) => {
            return Err(format!(
                "Chrono returned found=true but missing required fields: \
                 evaluated_at={} verdict={} proof_hash={}",
                at.is_some(),
                verdict.is_some(),
                proof.is_some(),
            ));
        }
    };

    Ok(ChaResult {
        seen_before: true,
        previous,
    })
}
