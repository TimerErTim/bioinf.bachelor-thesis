//! Classical ML distillation (`smartcore::RandomForestRegressor`) from a
//! teacher policy (fine-tuned Laya) into a fast, deterministic runtime
//! [`PopulationBehavior`] adapter.

use std::sync::Mutex;
use std::time::Instant;

use pbma_core::model::SpeciesId;
use pbma_core::ports::{BehaviorDelta, CellContext, PopulationBehavior};
use serde::{Deserialize, Serialize};
use smartcore::ensemble::random_forest_regressor::{
    RandomForestRegressor, RandomForestRegressorParameters,
};
use smartcore::linalg::basic::matrix::DenseMatrix;

use crate::features::{EcoStateFeatures, reference_per_capita_rate};

type ForestModel = RandomForestRegressor<f64, f64, DenseMatrix<f64>, Vec<f64>>;

/// Summary of Random Forest distillation accuracy and runtime latency.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForestTelemetrySummary {
    /// Total decisions evaluated.
    pub total_decisions: usize,
    /// Total wall-clock time spent in Random Forest predictions (milliseconds).
    pub predict_ms_total: f64,
    /// Mean prediction latency per decision (microseconds).
    pub predict_us_mean: f64,
    /// Mean absolute error vs ecological reference rate.
    pub mae_vs_reference: f64,
    /// Root mean squared error vs ecological reference rate.
    pub rmse_vs_reference: f64,
    /// Coefficient of determination $R^2$ vs reference rate.
    pub r2_vs_reference: f64,
    /// Mean absolute error vs the teacher's own predictions (distillation fidelity).
    pub mae_vs_teacher: Option<f64>,
}

/// Distilled classical ML [`PopulationBehavior`] backed by a `smartcore`
/// [`RandomForestRegressor`].
pub struct RandomForestBehavior {
    forest: ForestModel,
    telemetry: Mutex<ForestStats>,
}

#[derive(Default)]
struct ForestStats {
    decisions: usize,
    predict_ms_total: f64,
    abs_err_sum: f64,
    sq_err_sum: f64,
    refs: Vec<f64>,
}

impl RandomForestBehavior {
    /// Fits a Random Forest regressor on `(features, target_rate)` pairs
    /// (typically predicted by a fine-tuned Laya teacher).
    ///
    /// # Errors
    /// Returns an error if the dataset is empty or `smartcore` fails to fit.
    pub fn fit(
        features: &[EcoStateFeatures],
        targets: &[f64],
        n_trees: usize,
        max_depth: u16,
        seed: u64,
    ) -> anyhow::Result<Self> {
        if features.is_empty() || features.len() != targets.len() {
            anyhow::bail!("features and targets must be non-empty and equal length");
        }
        let rows: Vec<Vec<f64>> = features.iter().map(EcoStateFeatures::to_vec).collect();
        let row_refs: Vec<&[f64]> = rows.iter().map(Vec::as_slice).collect();
        let x = DenseMatrix::from_2d_array(&row_refs)
            .map_err(|e| anyhow::anyhow!("dense matrix construction failed: {e}"))?;
        let y = targets.to_vec();

        let params = RandomForestRegressorParameters::default()
            .with_n_trees(n_trees)
            .with_max_depth(max_depth)
            .with_min_samples_leaf(2)
            .with_seed(seed);

        let forest = RandomForestRegressor::fit(&x, &y, params)
            .map_err(|e| anyhow::anyhow!("random forest fit failed: {e}"))?;

        Ok(Self {
            forest,
            telemetry: Mutex::new(ForestStats::default()),
        })
    }

    /// Serializes the fitted Random Forest to JSON.
    ///
    /// # Errors
    /// Returns an error if serialization fails.
    pub fn to_json(&self) -> anyhow::Result<String> {
        Ok(serde_json::to_string(&self.forest)?)
    }

    /// Loads a previously serialized Random Forest from JSON.
    ///
    /// # Errors
    /// Returns an error if deserialization fails.
    pub fn from_json(raw: &str) -> anyhow::Result<Self> {
        let forest: ForestModel = serde_json::from_str(raw)?;
        Ok(Self {
            forest,
            telemetry: Mutex::new(ForestStats::default()),
        })
    }

    /// Predicts per-capita growth rate for one feature vector, returning
    /// `(predicted_rate, elapsed_ms)`.
    ///
    /// # Errors
    /// Returns an error if matrix construction or prediction fails.
    pub fn predict_rate(&self, feat: &EcoStateFeatures) -> anyhow::Result<(f64, f64)> {
        let row = feat.to_vec();
        let x = DenseMatrix::from_2d_array(&[row.as_slice()])
            .map_err(|e| anyhow::anyhow!("matrix build failed: {e}"))?;
        let t0 = Instant::now();
        let y = self
            .forest
            .predict(&x)
            .map_err(|e| anyhow::anyhow!("forest predict failed: {e}"))?;
        let ms = t0.elapsed().as_secs_f64() * 1_000.0;
        Ok((y[0], ms))
    }

    /// Evaluates the distilled Random Forest over `samples`, comparing against
    /// both `reference_per_capita_rate` and optional `teacher_preds`.
    ///
    /// # Errors
    /// Returns an error if prediction fails.
    pub fn evaluate_dataset(
        &self,
        samples: &[EcoStateFeatures],
        teacher_preds: Option<&[f64]>,
    ) -> anyhow::Result<ForestTelemetrySummary> {
        if samples.is_empty() {
            return Ok(ForestTelemetrySummary::default());
        }
        let rows: Vec<Vec<f64>> = samples.iter().map(EcoStateFeatures::to_vec).collect();
        let row_refs: Vec<&[f64]> = rows.iter().map(Vec::as_slice).collect();
        let x = DenseMatrix::from_2d_array(&row_refs)
            .map_err(|e| anyhow::anyhow!("dense matrix build failed: {e}"))?;

        let t0 = Instant::now();
        let preds = self
            .forest
            .predict(&x)
            .map_err(|e| anyhow::anyhow!("forest batch predict failed: {e}"))?;
        let ms_total = t0.elapsed().as_secs_f64() * 1_000.0;

        let n = samples.len();
        let mut abs_ref = 0.0_f64;
        let mut sq_ref = 0.0_f64;
        let mut ref_vals = Vec::with_capacity(n);
        let mut abs_teacher = 0.0_f64;

        for (i, (feat, &pred)) in samples.iter().zip(preds.iter()).enumerate() {
            let r = reference_per_capita_rate(feat);
            ref_vals.push(r);
            let err = pred - r;
            abs_ref += err.abs();
            sq_ref += err * err;
            if let Some(tp) = teacher_preds {
                abs_teacher += (pred - tp[i]).abs();
            }
        }

        let mean_ref = ref_vals.iter().sum::<f64>() / n as f64;
        let ss_tot: f64 = ref_vals.iter().map(|r| (r - mean_ref).powi(2)).sum();
        let r2 = if ss_tot > 1e-12 {
            1.0 - sq_ref / ss_tot
        } else {
            0.0
        };

        Ok(ForestTelemetrySummary {
            total_decisions: n,
            predict_ms_total: ms_total,
            predict_us_mean: (ms_total * 1_000.0) / n as f64,
            mae_vs_reference: abs_ref / n as f64,
            rmse_vs_reference: (sq_ref / n as f64).sqrt(),
            r2_vs_reference: r2,
            mae_vs_teacher: teacher_preds.map(|_| abs_teacher / n as f64),
        })
    }

    /// Returns telemetry accumulated across simulation `update` calls.
    #[must_use]
    pub fn summary(&self) -> ForestTelemetrySummary {
        let Ok(guard) = self.telemetry.lock() else {
            return ForestTelemetrySummary::default();
        };
        let n = guard.decisions;
        if n == 0 {
            return ForestTelemetrySummary::default();
        }
        let mean_ref = guard.refs.iter().sum::<f64>() / n as f64;
        let ss_tot: f64 = guard.refs.iter().map(|r| (r - mean_ref).powi(2)).sum();
        let r2 = if ss_tot > 1e-12 {
            1.0 - guard.sq_err_sum / ss_tot
        } else {
            0.0
        };
        ForestTelemetrySummary {
            total_decisions: n,
            predict_ms_total: guard.predict_ms_total,
            predict_us_mean: (guard.predict_ms_total * 1_000.0) / n as f64,
            mae_vs_reference: guard.abs_err_sum / n as f64,
            rmse_vs_reference: (guard.sq_err_sum / n as f64).sqrt(),
            r2_vs_reference: r2,
            mae_vs_teacher: None,
        }
    }

    /// Resets accumulated simulation telemetry.
    pub fn reset_telemetry(&self) {
        if let Ok(mut guard) = self.telemetry.lock() {
            *guard = ForestStats::default();
        }
    }
}

impl PopulationBehavior for RandomForestBehavior {
    fn update(&self, species: SpeciesId, cell: &CellContext<'_>) -> BehaviorDelta {
        let Some(feat) = EcoStateFeatures::from_cell(species, cell) else {
            return BehaviorDelta { delta: 0.0 };
        };
        let Ok((rate, ms)) = self.predict_rate(&feat) else {
            return BehaviorDelta { delta: 0.0 };
        };
        let ref_rate = reference_per_capita_rate(&feat);
        if let Ok(mut guard) = self.telemetry.lock() {
            let err = rate - ref_rate;
            guard.decisions += 1;
            guard.predict_ms_total += ms;
            guard.abs_err_sum += err.abs();
            guard.sq_err_sum += err * err;
            guard.refs.push(ref_rate);
        }
        BehaviorDelta {
            delta: feat.population * rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trainer::generate_ecological_samples;

    #[test]
    fn random_forest_distills_ecological_reference_with_high_r2() {
        let train = generate_ecological_samples(300, 7);
        let test = generate_ecological_samples(80, 99);

        let x_train: Vec<_> = train.iter().map(|(f, _)| *f).collect();
        let y_train: Vec<_> = x_train.iter().map(reference_per_capita_rate).collect();
        let x_test: Vec<_> = test.iter().map(|(f, _)| *f).collect();

        let rf = RandomForestBehavior::fit(&x_train, &y_train, 64, 10, 42).unwrap();
        let summary = rf.evaluate_dataset(&x_test, None).unwrap();
        assert!(
            summary.r2_vs_reference > 0.85,
            "expected R2 > 0.85, got {}",
            summary.r2_vs_reference
        );

        let serialized = rf.to_json().unwrap();
        let reloaded = RandomForestBehavior::from_json(&serialized).unwrap();
        let (p1, _) = rf.predict_rate(&x_test[0]).unwrap();
        let (p2, _) = reloaded.predict_rate(&x_test[0]).unwrap();
        assert!((p1 - p2).abs() < 1e-12);
    }
}
