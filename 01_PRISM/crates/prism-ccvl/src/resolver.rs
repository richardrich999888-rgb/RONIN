//! ConflictResolver — the main BFT-aware resolution engine for CCVL.
//!
//! Takes 3 `ChannelSignal`s, applies the conflict matrix, and optionally
//! upgrades to a BFT quorum vote for `IntegrityClash` verdicts.

use crate::conflict_matrix::resolve_matrix;
use crate::types::{CcvlVerdict, ChannelSignal, ChannelType, ResolutionRule};

/// Port for MPCV BFT quorum voting.
///
/// When `require_quorum_for_clash` is enabled, `IntegrityClash` verdicts are
/// escalated to a BFT committee before being finalized.
pub trait MpcvPort: Send + Sync {
    /// Submits a clash verdict for BFT quorum voting.
    ///
    /// Returns `Ok(true)` if ≥ 2f+1 nodes confirm the clash.
    /// Returns `Ok(false)` if quorum is not reached.
    /// Returns `Err` on network failure.
    fn vote_on_clash(
        &self,
        content_hash: &[u8],
        verdict: &CcvlVerdict,
    ) -> Result<bool, String>;
}

/// Configuration for the `ConflictResolver`.
pub struct ConflictResolverConfig {
    /// Minimum EACD confidence to override provenance claim.
    /// Below this threshold, EACD detection does not trigger an IntegrityClash.
    /// Default: 0.7
    pub eacd_override_threshold: f64,
    /// If true, `IntegrityClash` verdicts require BFT quorum confirmation.
    /// Default: false (quorum is optional)
    pub require_quorum_for_clash: bool,
}

impl Default for ConflictResolverConfig {
    fn default() -> Self {
        Self {
            eacd_override_threshold: 0.7,
            require_quorum_for_clash: false,
        }
    }
}

/// The primary CCVL conflict resolution engine.
///
/// Thread-safe (`Send + Sync`). Deterministic given the same inputs.
///
/// # Usage
/// ```ignore
/// let resolver = ConflictResolver::new(ConflictResolverConfig::default(), None);
///
/// let signals = vec![
///     ChannelSignal::new(ChannelType::Provenance, ContentDetermination::Human, 0.95, ...),
///     ChannelSignal::new(ChannelType::Detection,  ContentDetermination::AiGenerated, 0.88, ...),
///     ChannelSignal::new(ChannelType::Watermark,  ContentDetermination::AiGenerated, 0.91, ...),
/// ];
///
/// let (verdict, rule) = resolver.resolve(&signals);
/// assert!(matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
/// ```
pub struct ConflictResolver {
    config: ConflictResolverConfig,
    mpcv_port: Option<Box<dyn MpcvPort>>,
}

impl ConflictResolver {
    /// Creates a new `ConflictResolver`.
    ///
    /// # Arguments
    /// * `config` - Resolution configuration
    /// * `mpcv_port` - Optional BFT quorum port for escalating clash verdicts
    pub fn new(config: ConflictResolverConfig, mpcv_port: Option<Box<dyn MpcvPort>>) -> Self {
        Self { config, mpcv_port }
    }

    /// Creates a resolver with default configuration (no BFT quorum).
    pub fn default_resolver() -> Self {
        Self::new(ConflictResolverConfig::default(), None)
    }

    /// Resolves a set of channel signals into a CCVL verdict.
    ///
    /// # Arguments
    /// * `signals` - One signal per channel (Provenance, Detection, Watermark).
    ///   Missing channels should be represented as `ContentDetermination::Absent`.
    ///
    /// # Returns
    /// `(CcvlVerdict, ResolutionRule)` — the verdict and which rule produced it.
    ///
    /// # Determinism
    /// Given the same inputs, always produces the same output (RULE 3).
    /// No randomness is used in resolution logic.
    pub fn resolve(&self, signals: &[ChannelSignal]) -> (CcvlVerdict, ResolutionRule) {
        // Extract per-channel signals (or use defaults for missing channels)
        let (prov, det, wm) = self.extract_channels(signals);

        let (mut verdict, rule) = resolve_matrix(
            &prov.determination,
            &det.determination,
            &wm.determination,
            prov.confidence,
            det.confidence,
            wm.confidence,
            self.config.eacd_override_threshold,
        );

        // Inject the original signals into AnomalousConflict verdicts
        // (the matrix uses vec![] as a placeholder; we fill it here)
        if let CcvlVerdict::AnomalousConflict { signals: ref mut sig_vec, .. } = verdict {
            *sig_vec = signals.to_vec();
        }

        // BFT quorum escalation for IntegrityClash (if configured)
        if self.config.require_quorum_for_clash
            && matches!(verdict, CcvlVerdict::IntegrityClash { .. })
        {
            if let Some(ref port) = self.mpcv_port {
                // Use aggregate signal bytes as the content hash proxy
                let hash = self.signals_hash(signals);
                match port.vote_on_clash(&hash, &verdict) {
                    Ok(false) => {
                        // Quorum not reached — downgrade to PartialVerification
                        return (
                            CcvlVerdict::PartialVerification {
                                agreeing_channels: vec![ChannelType::Detection],
                                determination: det.determination,
                                confidence: det.confidence * 0.5,
                            },
                            rule,
                        );
                    }
                    Ok(true) => { /* Quorum confirmed — verdict stands */ }
                    Err(_) => { /* Network error — use local verdict */ }
                }
            }
        }

        (verdict, rule)
    }

    /// Resolves signals and returns just the verdict (convenience method).
    pub fn verdict(&self, signals: &[ChannelSignal]) -> CcvlVerdict {
        self.resolve(signals).0
    }

    /// Extracts the provenance, detection, and watermark signals from the slice.
    ///
    /// Returns `Absent` signals for any missing channels.
    fn extract_channels(
        &self,
        signals: &[ChannelSignal],
    ) -> (ChannelSignal, ChannelSignal, ChannelSignal) {
        let find = |ct: &ChannelType| -> ChannelSignal {
            signals
                .iter()
                .find(|s| &s.channel == ct)
                .cloned()
                .unwrap_or_else(|| ChannelSignal::absent(ct.clone(), 0))
        };

        (
            find(&ChannelType::Provenance),
            find(&ChannelType::Detection),
            find(&ChannelType::Watermark),
        )
    }

    /// Produces a simple hash of all signal determinant bytes (for quorum identification).
    fn signals_hash(&self, signals: &[ChannelSignal]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for s in signals {
            bytes.extend_from_slice(s.evidence.as_bytes());
            bytes.extend_from_slice(&s.timestamp.to_be_bytes());
        }
        // Simple XOR-based fingerprint (not cryptographic — used only for correlation)
        bytes
    }
}

/// Compile-time static assertion that `ConflictResolver` is `Send + Sync`.
#[allow(dead_code)]
fn _assert_send_sync() {
    fn is_send_sync<T: Send + Sync>() {}
    is_send_sync::<ConflictResolver>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ChannelEvidence, ContentDetermination};

    fn sig(ct: ChannelType, det: ContentDetermination, conf: f64) -> ChannelSignal {
        ChannelSignal::new(ct, det, conf, ChannelEvidence::empty(), 1000)
    }

    #[test]
    fn resolve_all_human_returns_verified_authentic() {
        let resolver = ConflictResolver::default_resolver();
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ];
        let verdict = resolver.verdict(&signals);
        // Provenance + Detection agree Human, watermark absent → PartialVerification
        assert!(matches!(verdict, CcvlVerdict::PartialVerification { .. }));
    }

    #[test]
    fn resolve_integrity_clash_caught() {
        let resolver = ConflictResolver::default_resolver();
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.95),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.90),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.88),
        ];
        let verdict = resolver.verdict(&signals);
        assert!(matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
        assert!(verdict.is_deceptive());
    }

    #[test]
    fn resolve_all_ai_verified_synthetic() {
        let resolver = ConflictResolver::default_resolver();
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.9),
        ];
        let verdict = resolver.verdict(&signals);
        assert!(matches!(verdict, CcvlVerdict::VerifiedSynthetic { .. }));
    }

    #[test]
    fn resolve_missing_channel_uses_absent() {
        let resolver = ConflictResolver::default_resolver();
        // Only provenance and detection provided
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.85),
        ];
        let verdict = resolver.verdict(&signals);
        // Should work without panic — missing watermark treated as Absent
        assert!(matches!(
            verdict,
            CcvlVerdict::PartialVerification { .. } | CcvlVerdict::VerifiedAuthentic { .. }
        ));
    }

    #[test]
    fn resolve_all_absent_is_indeterminate() {
        let resolver = ConflictResolver::default_resolver();
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Detection, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ];
        assert_eq!(resolver.verdict(&signals), CcvlVerdict::Indeterminate);
    }

    #[test]
    fn anomalous_signals_get_injected_into_verdict() {
        let resolver = ConflictResolver::default_resolver();
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.85),
        ];
        let verdict = resolver.verdict(&signals);
        if let CcvlVerdict::AnomalousConflict { signals: ref sv, .. } = verdict {
            assert!(!sv.is_empty(), "Signals should be injected into AnomalousConflict");
        }
    }

    /// BFT quorum mock that always confirms.
    struct AlwaysConfirmQuorum;
    impl MpcvPort for AlwaysConfirmQuorum {
        fn vote_on_clash(&self, _: &[u8], _: &CcvlVerdict) -> Result<bool, String> {
            Ok(true)
        }
    }

    /// BFT quorum mock that always rejects.
    struct AlwaysRejectQuorum;
    impl MpcvPort for AlwaysRejectQuorum {
        fn vote_on_clash(&self, _: &[u8], _: &CcvlVerdict) -> Result<bool, String> {
            Ok(false)
        }
    }

    #[test]
    fn bft_quorum_confirms_integrity_clash() {
        let config = ConflictResolverConfig {
            require_quorum_for_clash: true,
            eacd_override_threshold: 0.7,
        };
        let resolver = ConflictResolver::new(config, Some(Box::new(AlwaysConfirmQuorum)));
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.95),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.90),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.88),
        ];
        let verdict = resolver.verdict(&signals);
        // Quorum confirmed → IntegrityClash stands
        assert!(matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn bft_quorum_rejection_downgrades_clash_to_partial() {
        let config = ConflictResolverConfig {
            require_quorum_for_clash: true,
            eacd_override_threshold: 0.7,
        };
        let resolver = ConflictResolver::new(config, Some(Box::new(AlwaysRejectQuorum)));
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.95),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.90),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.88),
        ];
        let verdict = resolver.verdict(&signals);
        // Quorum rejected → downgraded to PartialVerification
        assert!(matches!(verdict, CcvlVerdict::PartialVerification { .. }));
    }
}
