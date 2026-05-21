//! kairon-policy — Policy Engine
//!
//! Pure, deterministic, zero-I/O execution with deterministic config loading.

use std::{collections::BTreeMap, fs, path::Path};

use serde::{Deserialize, Serialize};

// ── Types ─────────────────────────────────────────────────────────────────────

/// All inputs the policy engine requires.
#[derive(Debug, Clone)]
pub struct PolicyInput {
    /// CCVL composite trust score ∈ [0,1].
    pub trust_score: f64,
    /// Confidence derived from prism_score: abs(prism_score − 0.5) × 2.
    pub confidence: f64,
    /// PCE aggregate provenance score. None if PCE was unavailable.
    pub pce_score: Option<f64>,
    /// Raw PRISM AI-detection score ∈ [0,1].
    pub prism_score: f64,
    /// NECA entropy AI-score. None if NECA was not run.
    pub neca_score: Option<f64>,
    /// CCVL tri-state verdict string: "AI" | "HUMAN" | "UNCERTAIN".
    pub ccvl_verdict: String,
}

/// Dynamic policy configuration. Loaded from JSON/YAML and resolved per client.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PolicyConfig {
    pub fpr_target: f64,
    pub uncertainty_zone: [f64; 2],
    pub default_bias: String,
    pub provenance_override: bool,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            fpr_target: 0.05,
            uncertainty_zone: [0.48, 0.58],
            default_bias: "human".to_owned(),
            provenance_override: true,
        }
    }
}

/// Optional runtime override supplied by callers.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct PolicyOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fpr_target: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uncertainty_zone: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_bias: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance_override: Option<bool>,
}

/// Policy engine output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyOutput {
    /// Possibly-boosted trust score.
    pub trust_score: f64,
    /// Final verdict — may be overridden by policy rules.
    pub verdict: String,
    /// Names of policy rules that fired, in order.
    pub policies_applied: Vec<String>,
    /// True when safety bias was activated.
    pub safety_bias_triggered: bool,
    /// Why an override happened, when applicable.
    pub override_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PolicyRegistryFile {
    #[serde(default)]
    default: Option<PolicyConfig>,
    #[serde(default)]
    clients: BTreeMap<String, PolicyConfig>,
}

/// In-memory policy registry with a default policy and optional per-client configs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRegistry {
    pub default: PolicyConfig,
    #[serde(default)]
    pub clients: BTreeMap<String, PolicyConfig>,
}

impl Default for PolicyRegistry {
    fn default() -> Self {
        Self {
            default: PolicyConfig::default(),
            clients: BTreeMap::new(),
        }
    }
}

impl PolicyRegistry {
    pub fn from_json_str(raw: &str) -> Result<Self, String> {
        let parsed: PolicyRegistryFile =
            serde_json::from_str(raw).map_err(|e| format!("invalid policy JSON: {e}"))?;
        Ok(Self {
            default: parsed.default.unwrap_or_default(),
            clients: parsed.clients,
        })
    }

    pub fn from_yaml_str(raw: &str) -> Result<Self, String> {
        let parsed: PolicyRegistryFile =
            serde_yaml::from_str(raw).map_err(|e| format!("invalid policy YAML: {e}"))?;
        Ok(Self {
            default: parsed.default.unwrap_or_default(),
            clients: parsed.clients,
        })
    }

    /// Load policy config from a JSON or YAML file.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read policy config {}: {e}", path.display()))?;
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("json") => Self::from_json_str(&raw),
            Some("yaml") | Some("yml") => Self::from_yaml_str(&raw),
            _ => Self::from_json_str(&raw)
                .or_else(|_| Self::from_yaml_str(&raw))
                .map_err(|e| {
                    format!(
                        "unable to parse policy config {} as JSON/YAML: {e}",
                        path.display()
                    )
                }),
        }
    }

    pub fn resolve(
        &self,
        client_id: Option<&str>,
        runtime_override: Option<&PolicyOverride>,
    ) -> PolicyConfig {
        let mut cfg = client_id
            .and_then(|id| self.clients.get(id).cloned())
            .unwrap_or_else(|| self.default.clone());

        if let Some(ovr) = runtime_override {
            if let Some(v) = ovr.fpr_target {
                cfg.fpr_target = v;
            }
            if let Some(v) = ovr.uncertainty_zone {
                cfg.uncertainty_zone = v;
            }
            if let Some(v) = &ovr.default_bias {
                cfg.default_bias = v.clone();
            }
            if let Some(v) = ovr.provenance_override {
                cfg.provenance_override = v;
            }
        }

        sanitize_config(cfg)
    }
}

fn sanitize_config(mut cfg: PolicyConfig) -> PolicyConfig {
    cfg.fpr_target = cfg.fpr_target.clamp(0.0, 1.0);

    let lo = cfg.uncertainty_zone[0].clamp(0.0, 1.0);
    let hi = cfg.uncertainty_zone[1].clamp(0.0, 1.0);
    cfg.uncertainty_zone = if lo <= hi { [lo, hi] } else { [hi, lo] };

    let bias = cfg.default_bias.to_ascii_lowercase();
    cfg.default_bias = if bias == "ai" || bias == "human" || bias == "uncertain" {
        bias
    } else {
        "human".to_owned()
    };

    cfg
}

// ── Engine ───────────────────────────────────────────────────────────────────

fn in_neutral(v: f64, zone: [f64; 2]) -> bool {
    v >= zone[0] && v <= zone[1]
}

/// Backward-compatible default apply using built-in defaults.
pub fn apply(input: &PolicyInput) -> PolicyOutput {
    apply_with_config(input, &PolicyConfig::default())
}

/// Apply all policy rules deterministically with a supplied config.
pub fn apply_with_config(input: &PolicyInput, config: &PolicyConfig) -> PolicyOutput {
    let cfg = sanitize_config(config.clone());

    let mut trust_score = input.trust_score;
    let mut verdict = input.ccvl_verdict.clone();
    let mut policies_applied: Vec<String> = Vec::new();
    let mut safety_bias_triggered = false;
    let mut override_reason: Option<String> = None;

    // Rule 1: Human safety bias.
    // confidence_floor is calibrated relative to the actual range of CCVL confidence values.
    // CCVL confidence = abs(sigmoid(prism_score) − 0.5) × 2, which saturates at ≈ 0.46 for
    // prism_score = 1.0.  A base floor of 0.20 means only prism_scores < 0.41 (near-random
    // zone) will trigger the safety bias, while clearly AI or human content is allowed through.
    let confidence_floor = (0.20 + (cfg.fpr_target - 0.05) * 0.50).clamp(0.05, 0.45);
    if input.confidence < confidence_floor {
        safety_bias_triggered = true;
        let new_verdict = if cfg.default_bias == "ai" {
            "AI"
        } else {
            "UNCERTAIN"
        };
        verdict = new_verdict.to_owned();
        override_reason = Some("HUMAN_SAFETY_BIAS".to_owned());
        policies_applied.push(format!(
            "HUMAN_SAFETY_BIAS: confidence={:.3} < {:.3} — verdict set to {} (default_bias={})",
            input.confidence, confidence_floor, new_verdict, cfg.default_bias
        ));
    }

    // Rule 2: Provenance override.
    if cfg.provenance_override {
        if let Some(pce) = input.pce_score {
            if pce > 0.80 {
                let boosted = (trust_score + 0.10).min(1.0);
                policies_applied.push(format!(
                    "PROVENANCE_OVERRIDE: pce_score={:.3} > 0.80 — trust_score {:.4} → {:.4}",
                    pce, trust_score, boosted
                ));
                trust_score = boosted;
                override_reason = Some("PROVENANCE_OVERRIDE".to_owned());
            }
        }
    }

    // Rule 3: Low-evidence fallback.
    let prism_neutral = in_neutral(input.prism_score, cfg.uncertainty_zone);
    // Missing NECA/PCE signals are treated as "not in neutral zone" — absence of a signal
    // is not evidence of neutrality.  LOW_EVIDENCE_FALLBACK only fires when we have
    // explicit measurements for all three signals AND all are in the neutral zone.
    let neca_neutral = input
        .neca_score
        .map(|v| in_neutral(v, cfg.uncertainty_zone))
        .unwrap_or(false);
    let pce_neutral = input
        .pce_score
        .map(|v| in_neutral(v, cfg.uncertainty_zone))
        .unwrap_or(false);

    if prism_neutral && neca_neutral && pce_neutral {
        let new_verdict = if cfg.default_bias == "ai" {
            "AI"
        } else {
            "UNCERTAIN"
        };
        verdict = new_verdict.to_owned();
        policies_applied.push(format!(
            "LOW_EVIDENCE_FALLBACK: prism={:.3} neca={} pce={} zone=[{:.2},{:.2}] — verdict set to {}",
            input.prism_score,
            input
                .neca_score
                .map(|s| format!("{:.3}", s))
                .unwrap_or_else(|| "N/A".to_owned()),
            input
                .pce_score
                .map(|s| format!("{:.3}", s))
                .unwrap_or_else(|| "N/A".to_owned()),
            cfg.uncertainty_zone[0],
            cfg.uncertainty_zone[1],
            new_verdict
        ));
        if override_reason.is_none() {
            override_reason = Some("LOW_EVIDENCE_FALLBACK".to_owned());
        }
    }

    PolicyOutput {
        trust_score,
        verdict,
        policies_applied,
        safety_bias_triggered,
        override_reason,
    }
}

/// Resolve config (default/per-client/runtime override), then apply policy.
pub fn apply_for_client(
    input: &PolicyInput,
    registry: &PolicyRegistry,
    client_id: Option<&str>,
    runtime_override: Option<&PolicyOverride>,
) -> PolicyOutput {
    let resolved = registry.resolve(client_id, runtime_override);
    apply_with_config(input, &resolved)
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn make(
        trust: f64,
        conf: f64,
        pce: Option<f64>,
        prism: f64,
        neca: Option<f64>,
        verdict: &str,
    ) -> PolicyInput {
        PolicyInput {
            trust_score: trust,
            confidence: conf,
            pce_score: pce,
            prism_score: prism,
            neca_score: neca,
            ccvl_verdict: verdict.to_owned(),
        }
    }

    #[test]
    fn test_default_config_no_rules_fire_on_clear_ai() {
        let out = apply(&make(0.20, 0.80, None, 0.90, Some(0.80), "AI"));
        assert_eq!(out.verdict, "AI");
        assert!(out.policies_applied.is_empty());
        assert!((out.trust_score - 0.20).abs() < 1e-10);
    }

    #[test]
    fn test_default_safety_bias_fires_on_low_confidence() {
        // confidence_floor with default fpr_target=0.05 is now 0.20
        // Use confidence=0.10 to trigger it
        let out = apply(&make(0.35, 0.10, None, 0.55, None, "AI"));
        assert_eq!(out.verdict, "UNCERTAIN");
        assert!(out.safety_bias_triggered);
        assert!(out
            .policies_applied
            .iter()
            .any(|p| p.contains("HUMAN_SAFETY_BIAS")));
    }

    #[test]
    fn test_default_provenance_override_boosts_trust() {
        let out = apply(&make(0.60, 0.80, Some(0.85), 0.30, None, "HUMAN"));
        assert!(out.trust_score > 0.60);
        assert!((out.trust_score - 0.70).abs() < 1e-10);
        assert!(out
            .policies_applied
            .iter()
            .any(|p| p.contains("PROVENANCE_OVERRIDE")));
    }

    #[test]
    fn test_custom_zone_applies() {
        let cfg = PolicyConfig {
            uncertainty_zone: [0.40, 0.90],
            ..PolicyConfig::default()
        };
        let out = apply_with_config(&make(0.4, 0.8, Some(0.7), 0.5, Some(0.7), "HUMAN"), &cfg);
        assert_eq!(out.verdict, "UNCERTAIN");
        assert!(out
            .policies_applied
            .iter()
            .any(|p| p.contains("LOW_EVIDENCE_FALLBACK")));
    }

    #[test]
    fn test_registry_resolve_and_runtime_override() {
        let mut reg = PolicyRegistry::default();
        reg.clients.insert(
            "acme".to_owned(),
            PolicyConfig {
                fpr_target: 0.20,
                uncertainty_zone: [0.40, 0.55],
                default_bias: "human".to_owned(),
                provenance_override: false,
            },
        );
        let cfg = reg.resolve(
            Some("acme"),
            Some(&PolicyOverride {
                provenance_override: Some(true),
                ..PolicyOverride::default()
            }),
        );
        assert_eq!(cfg.fpr_target, 0.20);
        assert_eq!(cfg.uncertainty_zone, [0.40, 0.55]);
        assert!(cfg.provenance_override);
    }

    #[test]
    fn test_load_registry_from_json() {
        let raw = r#"{
          "default": {
            "fpr_target": 0.05,
            "uncertainty_zone": [0.48, 0.58],
            "default_bias": "human",
            "provenance_override": true
          },
          "clients": {
            "foo": {
              "fpr_target": 0.1,
              "uncertainty_zone": [0.45, 0.60],
              "default_bias": "human",
              "provenance_override": false
            }
          }
        }"#;
        let reg = PolicyRegistry::from_json_str(raw).unwrap();
        assert_eq!(reg.clients.len(), 1);
        assert!(!reg.clients.get("foo").unwrap().provenance_override);
    }
}
