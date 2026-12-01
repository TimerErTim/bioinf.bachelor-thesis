//! Canonical ecological feature extraction, typed Laya question schema,
//! and rate-to-score encoding/decoding shared across Laya inference, RLCD
//! fine-tuning, and Random Forest distillation.

use laya::{QType, Question};
use pbma_core::model::{GasId, SpeciesId};
use pbma_core::ports::CellContext;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Discrete anchor net per-capita growth rates for the 5 ordinal `QType::Score` levels.
pub const SCORE_RATE_ANCHORS: [f64; 5] = [-0.08, -0.02, 0.00, 0.08, 0.20];

/// Ordinal level descriptions passed to Laya for `QType::Score`.
pub const SCORE_CRITERIA: [&str; 5] = [
    "strong decline (-0.08): severe temperature mismatch, darkness, or extreme overcrowding",
    "mild decline (-0.02): suboptimal temperature or high crowding pressure",
    "equilibrium (0.00): births balance deaths near carrying capacity",
    "moderate growth (+0.08): favorable temperature, adequate light, moderate density",
    "strong growth (+0.20): optimal temperature, high light, low crowding",
];

/// Question instructions posed to Laya for per-species cell population dynamics.
pub const GROWTH_INSTRUCTIONS: &str = "Given the local cell environment and species traits, what is the net per-capita population growth level this tick?";

/// Flat numerical representation of one `(cell, species)` decision input.
///
/// Used uniformly to construct Laya JSON state prompts, generate RLCD training
/// records, train the distilled Random Forest, and compute reference ecological
/// targets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EcoStateFeatures {
    /// Ambient cell temperature in kelvin.
    pub temp_k: f64,
    /// Species optimal temperature in kelvin.
    pub opt_temp_k: f64,
    /// Signed temperature offset (`temp_k - opt_temp_k`).
    pub temp_diff_k: f64,
    /// Normalized absolute thermal distance `|temp_k - opt_temp_k| / tolerance_k`.
    pub temp_z: f64,
    /// Species thermal tolerance width in kelvin.
    pub tolerance_k: f64,
    /// Normalized local light intensity in `[0, 1]`.
    pub light: f64,
    /// Ambient O2 concentration.
    pub o2: f64,
    /// Ambient CO2 concentration.
    pub co2: f64,
    /// Focal species population in the cell.
    pub population: f64,
    /// Total population across all species in the cell.
    pub total_cell_pop: f64,
    /// Species crowding threshold.
    pub crowding_thresh: f64,
    /// Normalized density `population / crowding_thresh`.
    pub crowding_ratio: f64,
    /// Species intrinsic base growth rate.
    pub growth_rate: f64,
}

impl EcoStateFeatures {
    /// Extracts features for `species` in `cell`, returning `None` if the
    /// species is absent or stale in `cell.registry`.
    #[must_use]
    pub fn from_cell(species: SpeciesId, cell: &CellContext<'_>) -> Option<Self> {
        let (_, pop) = cell
            .populations
            .iter()
            .find(|(id, _)| id.raw == species.raw)?;
        let def = cell.registry.get(species).ok()?;
        let traits = &def.traits;

        let temp_k = cell.env.temperature;
        let opt_temp_k = traits.optimal_temperature();
        let tolerance_k = traits.temperature_tolerance().max(1e-6);
        let temp_diff_k = temp_k - opt_temp_k;
        let temp_z = temp_diff_k.abs() / tolerance_k;
        let crowding_thresh = traits.crowding_threshold().max(1e-6);
        let population = pop.amount.value();
        let total_cell_pop: f64 = cell.populations.iter().map(|(_, p)| p.amount.value()).sum();

        Some(Self {
            temp_k,
            opt_temp_k,
            temp_diff_k,
            temp_z,
            tolerance_k,
            light: cell.env.light.clamp(0.0, 1.0),
            o2: cell.env.gas(GasId::O2).value(),
            co2: cell.env.gas(GasId::CO2).value(),
            population,
            total_cell_pop,
            crowding_thresh,
            crowding_ratio: population / crowding_thresh,
            growth_rate: traits.growth_rate(),
        })
    }

    /// Converts features into the dense `Vec<f64>` predictor vector used by
    /// classical ML models (Random Forest).
    #[must_use]
    pub fn to_vec(&self) -> Vec<f64> {
        vec![
            self.temp_k,
            self.opt_temp_k,
            self.temp_diff_k,
            self.temp_z,
            self.tolerance_k,
            self.light,
            self.o2,
            self.co2,
            self.population,
            self.total_cell_pop,
            self.crowding_thresh,
            self.crowding_ratio,
            self.growth_rate,
        ]
    }

    /// Serializes features into a compact JSON object for Laya's `state` input.
    ///
    /// Values are rounded to 2-3 decimals to keep token sequences short and
    /// deterministic.
    #[must_use]
    pub fn to_laya_state(&self, species_name: &str) -> Value {
        json!({
            "species": species_name,
            "temp_k": round2(self.temp_k),
            "opt_temp_k": round2(self.opt_temp_k),
            "temp_diff_k": round2(self.temp_diff_k),
            "temp_z": round2(self.temp_z),
            "light": round2(self.light),
            "pop": round2(self.population),
            "total_pop": round2(self.total_cell_pop),
            "crowd_ratio": round2(self.crowding_ratio),
            "growth_trait": round3(self.growth_rate),
        })
    }
}

/// Builds the canonical 5-level `QType::Score` question for Laya inference.
#[must_use]
pub fn growth_score_question() -> Question {
    Question {
        qtype: QType::Score,
        instructions: GROWTH_INSTRUCTIONS.to_string(),
        choice_criteria: Vec::new(),
        score_criteria: SCORE_CRITERIA.iter().map(|s| (*s).to_string()).collect(),
        noul_true: None,
        noul_false: None,
    }
}

/// Converts Laya's 5-level `QType::Score` probability distribution into a
/// continuous net per-capita growth rate using [`SCORE_RATE_ANCHORS`].
#[must_use]
pub fn score_probs_to_rate(probs: &[f32]) -> f64 {
    let sum: f64 = probs.iter().map(|&p| f64::from(p.max(0.0))).sum();
    if sum <= 0.0 {
        return 0.0;
    }
    probs
        .iter()
        .zip(SCORE_RATE_ANCHORS.iter())
        .map(|(&p, &anchor)| (f64::from(p.max(0.0)) / sum) * anchor)
        .sum()
}

/// Evaluates the ecological reference net per-capita growth rate for `f`.
///
/// Mirrors `pbma_sim::FormulaBehavior` (Gaussian thermal fitness, saturating
/// light response, quadratic crowding penalty, and baseline mortality) so the
/// baseline Laya model, fine-tuned Laya model, and distilled Random Forest can
/// be benchmarked against a well-defined ecological reference policy.
#[must_use]
pub fn reference_per_capita_rate(f: &EcoStateFeatures) -> f64 {
    let f_light = 1.0 - (-2.0 * f.light.max(0.0)).exp();
    let f_temp = (-0.5 * f.temp_z * f.temp_z).exp();
    let f_crowd = 1.0 / (1.0 + f.crowding_ratio * f.crowding_ratio);
    let alpha = f.growth_rate * f_temp * f_light * f_crowd;
    alpha - 0.02
}

/// Maps a continuous per-capita growth rate to a soft 5-level ordinal target
/// distribution and hard argmax class label `[0..=4]` for RLCD training.
#[must_use]
pub fn rate_to_soft_score_target(rate: f64) -> ([f32; 5], usize) {
    let clamped = rate.clamp(SCORE_RATE_ANCHORS[0], SCORE_RATE_ANCHORS[4]);
    let sigma = 0.035_f64;
    let mut weights = [0.0_f64; 5];
    let mut sum = 0.0;
    let mut best_idx = 0usize;
    let mut best_w = f64::NEG_INFINITY;

    for (i, &anchor) in SCORE_RATE_ANCHORS.iter().enumerate() {
        let d = (clamped - anchor) / sigma;
        let w = (-0.5 * d * d).exp();
        weights[i] = w;
        sum += w;
        if w > best_w {
            best_w = w;
            best_idx = i;
        }
    }
    let mut soft = [0.0_f32; 5];
    for (i, &w) in weights.iter().enumerate() {
        soft[i] = (w / sum) as f32;
    }
    (soft, best_idx)
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_probs_roundtrip_expected_anchors() {
        let probs = [0.0_f32, 0.0, 0.0, 0.0, 1.0];
        assert!((score_probs_to_rate(&probs) - 0.20).abs() < 1e-6);

        let balanced = [0.0_f32, 0.0, 1.0, 0.0, 0.0];
        assert!((score_probs_to_rate(&balanced) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn reference_rate_distinguishes_optimal_from_mismatched_thermal_niche() {
        let optimal = EcoStateFeatures {
            temp_k: 300.0,
            opt_temp_k: 300.0,
            temp_diff_k: 0.0,
            temp_z: 0.0,
            tolerance_k: 8.0,
            light: 0.85,
            o2: 21.0,
            co2: 1.0,
            population: 10.0,
            total_cell_pop: 20.0,
            crowding_thresh: 45.0,
            crowding_ratio: 10.0 / 45.0,
            growth_rate: 0.30,
        };
        let mismatched = EcoStateFeatures {
            temp_k: 275.0,
            temp_diff_k: -25.0,
            temp_z: 25.0 / 8.0,
            ..optimal
        };
        assert!(reference_per_capita_rate(&optimal) > 0.15);
        assert!(reference_per_capita_rate(&mismatched) < 0.0);
    }
}
