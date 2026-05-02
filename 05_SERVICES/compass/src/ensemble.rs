use crate::cusum::CusumDetector;
use crate::page_hinkley::PageHinkleyDetector;
use crate::embedding::{cosine_distance, EmbeddingDriftDetector};
use crate::types::{AgentBehaviorState, DriftAlert, TrajectorySignal};

/// 2-of-3 drift ensemble combining CUSUM, Page-Hinkley, and embedding distance.
pub struct DriftEnsemble {
    pub cusum: CusumDetector,
    pub page_hinkley: PageHinkleyDetector,
    pub embedding: EmbeddingDriftDetector,
    pub min_agreement: usize,
}

impl DriftEnsemble {
    pub fn new(baseline_embedding: [f64; 128]) -> Self {
        let mut embedding = EmbeddingDriftDetector::new(0.2);
        embedding.set_baseline(baseline_embedding);
        Self {
            cusum: CusumDetector::new(0.0),
            page_hinkley: PageHinkleyDetector::new(),
            embedding,
            min_agreement: 2,
        }
    }

    /// Update all detectors with new behavioral state. Returns drift alert if 2+ agree.
    pub fn update(&mut self, state: &AgentBehaviorState) -> Option<DriftAlert> {
        let scalar = cosine_distance(&state.behavioral_embedding, &self.embedding.baseline[..]);
        let c = self.cusum.update(scalar);
        let p = self.page_hinkley.update(scalar);
        let (e, dist) = self.embedding.update(&state.behavioral_embedding);

        let votes = [c, p, e];
        let agreement = votes.iter().filter(|&&v| v).count();

        if agreement >= self.min_agreement {
            let trajectory = self.embedding.trajectory_direction();
            let severity = if agreement == 3 { "HIGH" } else { "MEDIUM" };
            let recommendation = match &trajectory {
                TrajectorySignal::Diverging { .. } => "Increase monitoring; consider policy tightening",
                TrajectorySignal::Converging { .. } => "Monitor; agent returning to baseline",
                TrajectorySignal::Stable => "Investigate stable off-baseline behavior",
            };
            Some(DriftAlert {
                agent_id: state.agent_id.clone(),
                distance: dist,
                trajectory,
                detector_votes: agreement as u8,
                severity: severity.to_owned(),
                recommendation: recommendation.to_owned(),
            })
        } else {
            None
        }
    }
}
