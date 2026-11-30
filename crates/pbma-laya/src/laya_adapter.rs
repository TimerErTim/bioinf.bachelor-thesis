//! Laya-driven [`PopulationBehavior`] adapter and calibration/latency telemetry.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use laya::{Answer, RLAgent};
use pbma_core::model::SpeciesId;
use pbma_core::ports::{BehaviorDelta, CellContext, PopulationBehavior};
use serde::{Deserialize, Serialize};

use crate::features::{
    EcoStateFeatures, growth_score_question, rate_to_soft_score_target, reference_per_capita_rate,
    score_probs_to_rate,
};

/// Single recorded decision outcome from a Laya forward pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayaDecisionRecord {
    /// Simulation tick.
    pub tick: u64,
    /// Cell X coordinate.
    pub x: u32,
    /// Cell Y coordinate.
    pub y: u32,
    /// Focal species name.
    pub species: String,
    /// Whether this decision hit the exact-state cache.
    pub cache_hit: bool,
    /// Predicted per-capita net growth rate.
    pub predicted_rate: f64,
    /// Reference ecological per-capita net growth rate.
    pub reference_rate: f64,
    /// Expected score in `[0, 4]`.
    pub expected_score: f64,
    /// Model confidence reported by Laya.
    pub confidence: f64,
    /// Action probability reported by Laya.
    pub act_probability: f64,
    /// 5-bin probability distribution over `SCORE_CRITERIA`.
    pub probabilities: [f32; 5],
}

/// Summary telemetry across all decisions evaluated by [`LayaBehavior`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LayaTelemetrySummary {
    /// Total `PopulationBehavior::update` decisions processed.
    pub total_decisions: usize,
    /// Number of uncached neural forward passes executed.
    pub forward_passes: usize,
    /// Number of exact-state memoization hits.
    pub cache_hits: usize,
    /// Total wall-clock time spent in neural forward passes (milliseconds).
    pub forward_ms_total: f64,
    /// Mean wall-clock latency per uncached forward pass (milliseconds).
    pub forward_ms_mean: f64,
    /// Mean confidence across all decisions.
    pub mean_confidence: f64,
    /// Mean act probability across all decisions.
    pub mean_act_probability: f64,
    /// Mean absolute error of predicted per-capita rate vs reference rate.
    pub mae_vs_reference: f64,
    /// Root mean squared error of predicted per-capita rate vs reference rate.
    pub rmse_vs_reference: f64,
    /// Coefficient of determination $R^2$ vs reference rate.
    pub r2_vs_reference: f64,
    /// 5-class argmax accuracy vs reference ordinal bin.
    pub class_accuracy: f64,
    /// Expected Calibration Error (5-bin top-label confidence vs accuracy).
    pub ece: f64,
}

/// Output returned by a single [`LayaBehavior::query_features`] call.
#[derive(Debug, Clone, Copy)]
pub struct LayaQueryOutput {
    /// Expected net per-capita growth rate decoded from the score distribution.
    pub rate: f64,
    /// Expected ordinal score in `[0, 4]`.
    pub expected_score: f64,
    /// Confidence reported by Laya.
    pub confidence: f64,
    /// Action probability reported by Laya.
    pub act_probability: f64,
    /// 5-bin probability distribution over `SCORE_CRITERIA`.
    pub probabilities: [f32; 5],
    /// Forward-pass wall-clock duration in milliseconds (`0.0` on cache hit).
    pub latency_ms: f64,
    /// Whether the exact-state memoization cache satisfied this query.
    pub cache_hit: bool,
}

#[derive(Default)]
struct AdapterState {
    cache: HashMap<String, LayaQueryOutput>,
    records: Vec<LayaDecisionRecord>,
    forward_passes: usize,
    cache_hits: usize,
    forward_ms_total: f64,
}

/// [`PopulationBehavior`] adapter backed by a `laya-rs` [`RLAgent`].
///
/// Wraps `RLAgent` in a `Mutex` so it satisfies `Send + Sync` required by
/// `pbma-core::ports::PopulationBehavior` while keeping `candle` CPU tensor
/// allocations serialized cleanly. Supports optional exact-JSON-state
/// memoization so spatially identical cells do not trigger duplicate neural
/// forward passes while preserving bit-identical deterministic outputs.
pub struct LayaBehavior {
    agent: Mutex<RLAgent>,
    state: Mutex<AdapterState>,
    use_exact_cache: bool,
}

impl LayaBehavior {
    /// Loads a checkpoint directory (`rl_agent_config.json`, `tokenizer/`,
    /// `encoder/config.json`, `model.safetensors`).
    ///
    /// # Errors
    /// Returns an error if the checkpoint files cannot be read or loaded.
    pub fn load(model_dir: impl AsRef<Path>, use_exact_cache: bool) -> anyhow::Result<Self> {
        let agent = RLAgent::load(model_dir)?;
        Ok(Self::from_agent(agent, use_exact_cache))
    }

    /// Wraps an already-loaded [`RLAgent`].
    #[must_use]
    pub fn from_agent(agent: RLAgent, use_exact_cache: bool) -> Self {
        Self {
            agent: Mutex::new(agent),
            state: Mutex::new(AdapterState::default()),
            use_exact_cache,
        }
    }

    /// Queries Laya directly for one `(EcoStateFeatures, species_name)` pair.
    ///
    /// # Errors
    /// Returns an error if `RLAgent::system_one` fails.
    pub fn query_features(
        &self,
        features: &EcoStateFeatures,
        species_name: &str,
    ) -> anyhow::Result<LayaQueryOutput> {
        let state_json = features.to_laya_state(species_name);
        let cache_key = serde_json::to_string(&state_json)?;

        if self.use_exact_cache {
            let guard = self
                .state
                .lock()
                .map_err(|e| anyhow::anyhow!("state lock poisoned: {e}"))?;
            if let Some(cached) = guard.cache.get(&cache_key) {
                return Ok(LayaQueryOutput {
                    latency_ms: 0.0,
                    cache_hit: true,
                    ..*cached
                });
            }
        }

        let question = growth_score_question();
        let t0 = Instant::now();
        let answers = {
            let agent = self
                .agent
                .lock()
                .map_err(|e| anyhow::anyhow!("agent lock poisoned: {e}"))?;
            agent.system_one(&state_json, &[("growth".to_string(), question)])?
        };
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1_000.0;

        let pred = match answers.into_iter().next().map(|(_, a)| a) {
            Some(Answer::Score {
                score,
                probabilities,
                confidence,
                act_probability,
                ..
            }) => {
                let mut probs = [0.0_f32; 5];
                for (i, &p) in probabilities.iter().take(5).enumerate() {
                    probs[i] = p;
                }
                LayaQueryOutput {
                    rate: score_probs_to_rate(&probs),
                    expected_score: f64::from(score),
                    confidence: f64::from(confidence),
                    act_probability: f64::from(act_probability),
                    probabilities: probs,
                    latency_ms: elapsed_ms,
                    cache_hit: false,
                }
            }
            _ => anyhow::bail!("unexpected answer variant from Laya QType::Score query"),
        };

        if self.use_exact_cache
            && let Ok(mut guard) = self.state.lock()
        {
            guard.cache.insert(cache_key, pred);
        }

        Ok(pred)
    }

    /// Evaluates Laya on an explicit list of `(EcoStateFeatures, species_name)`
    /// samples and computes a full [`LayaTelemetrySummary`].
    ///
    /// # Errors
    /// Returns an error if any forward pass fails.
    pub fn evaluate_dataset(
        &self,
        samples: &[(EcoStateFeatures, String)],
    ) -> anyhow::Result<(LayaTelemetrySummary, Vec<f64>)> {
        let mut records = Vec::with_capacity(samples.len());
        let mut preds = Vec::with_capacity(samples.len());
        let mut total_ms = 0.0_f64;
        let mut forward_passes = 0usize;
        let mut cache_hits = 0usize;

        for (idx, (feat, sp)) in samples.iter().enumerate() {
            let out = self.query_features(feat, sp)?;
            if out.cache_hit {
                cache_hits += 1;
            } else {
                forward_passes += 1;
                total_ms += out.latency_ms;
            }
            preds.push(out.rate);
            records.push(LayaDecisionRecord {
                tick: idx as u64,
                x: 0,
                y: 0,
                species: sp.clone(),
                cache_hit: out.cache_hit,
                predicted_rate: out.rate,
                reference_rate: reference_per_capita_rate(feat),
                expected_score: out.expected_score,
                confidence: out.confidence,
                act_probability: out.act_probability,
                probabilities: out.probabilities,
            });
        }

        let summary = summarize_records(&records, forward_passes, cache_hits, total_ms);
        Ok((summary, preds))
    }

    /// Computes a [`LayaTelemetrySummary`] from all simulation decisions recorded
    /// so far via [`PopulationBehavior::update`].
    #[must_use]
    pub fn summary(&self) -> LayaTelemetrySummary {
        let Ok(guard) = self.state.lock() else {
            return LayaTelemetrySummary::default();
        };
        summarize_records(
            &guard.records,
            guard.forward_passes,
            guard.cache_hits,
            guard.forward_ms_total,
        )
    }

    /// Returns a cloned snapshot of all recorded [`LayaDecisionRecord`] entries.
    #[must_use]
    pub fn records(&self) -> Vec<LayaDecisionRecord> {
        self.state
            .lock()
            .map(|g| g.records.clone())
            .unwrap_or_default()
    }

    /// Clears collected decision records and timing counters (retaining cache if enabled).
    pub fn reset_telemetry(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.records.clear();
            guard.forward_passes = 0;
            guard.cache_hits = 0;
            guard.forward_ms_total = 0.0;
        }
    }
}

impl PopulationBehavior for LayaBehavior {
    fn update(&self, species: SpeciesId, cell: &CellContext<'_>) -> BehaviorDelta {
        let Some(features) = EcoStateFeatures::from_cell(species, cell) else {
            return BehaviorDelta { delta: 0.0 };
        };
        let Ok(sp_def) = cell.registry.get(species) else {
            return BehaviorDelta { delta: 0.0 };
        };

        let ref_rate = reference_per_capita_rate(&features);
        let Ok(out) = self.query_features(&features, &sp_def.name) else {
            return BehaviorDelta { delta: 0.0 };
        };

        if let Ok(mut guard) = self.state.lock() {
            if out.cache_hit {
                guard.cache_hits += 1;
            } else {
                guard.forward_passes += 1;
                guard.forward_ms_total += out.latency_ms;
            }
            guard.records.push(LayaDecisionRecord {
                tick: cell.tick,
                x: cell.x,
                y: cell.y,
                species: sp_def.name.clone(),
                cache_hit: out.cache_hit,
                predicted_rate: out.rate,
                reference_rate: ref_rate,
                expected_score: out.expected_score,
                confidence: out.confidence,
                act_probability: out.act_probability,
                probabilities: out.probabilities,
            });
        }

        BehaviorDelta {
            delta: features.population * out.rate,
        }
    }
}

/// Computes accuracy, calibration (ECE), $R^2$, MAE, RMSE, and latency summary
/// across a slice of [`LayaDecisionRecord`]s.
#[must_use]
pub fn summarize_records(
    records: &[LayaDecisionRecord],
    forward_passes: usize,
    cache_hits: usize,
    forward_ms_total: f64,
) -> LayaTelemetrySummary {
    let n = records.len();
    if n == 0 {
        return LayaTelemetrySummary::default();
    }

    let mut abs_err_sum = 0.0_f64;
    let mut sq_err_sum = 0.0_f64;
    let mut ref_sum = 0.0_f64;
    let mut conf_sum = 0.0_f64;
    let mut act_sum = 0.0_f64;
    let mut correct = 0usize;

    // 5-bin Expected Calibration Error over top-class probability in [0, 1].
    const BINS: usize = 5;
    let mut bin_count = [0usize; BINS];
    let mut bin_conf = [0.0_f64; BINS];
    let mut bin_acc = [0.0_f64; BINS];

    for r in records {
        let err = r.predicted_rate - r.reference_rate;
        abs_err_sum += err.abs();
        sq_err_sum += err * err;
        ref_sum += r.reference_rate;
        conf_sum += r.confidence;
        act_sum += r.act_probability;

        let (_, target_idx) = rate_to_soft_score_target(r.reference_rate);
        let pred_idx = r
            .probabilities
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(i, _)| i);
        let is_correct = pred_idx == target_idx;
        if is_correct {
            correct += 1;
        }
        let top_p = f64::from(r.probabilities[pred_idx]).clamp(0.0, 1.0);
        let bi = ((top_p * BINS as f64).floor() as usize).min(BINS - 1);
        bin_count[bi] += 1;
        bin_conf[bi] += top_p;
        if is_correct {
            bin_acc[bi] += 1.0;
        }
    }

    let ref_mean = ref_sum / n as f64;
    let ss_tot: f64 = records
        .iter()
        .map(|r| {
            let d = r.reference_rate - ref_mean;
            d * d
        })
        .sum();
    let r2 = if ss_tot > 1e-12 {
        1.0 - sq_err_sum / ss_tot
    } else {
        0.0
    };

    let mut ece = 0.0_f64;
    for b in 0..BINS {
        if bin_count[b] > 0 {
            let c = bin_count[b] as f64;
            ece += (c / n as f64) * ((bin_acc[b] / c) - (bin_conf[b] / c)).abs();
        }
    }

    LayaTelemetrySummary {
        total_decisions: n,
        forward_passes,
        cache_hits,
        forward_ms_total,
        forward_ms_mean: if forward_passes > 0 {
            forward_ms_total / forward_passes as f64
        } else {
            0.0
        },
        mean_confidence: conf_sum / n as f64,
        mean_act_probability: act_sum / n as f64,
        mae_vs_reference: abs_err_sum / n as f64,
        rmse_vs_reference: (sq_err_sum / n as f64).sqrt(),
        r2_vs_reference: r2,
        class_accuracy: correct as f64 / n as f64,
        ece,
    }
}
