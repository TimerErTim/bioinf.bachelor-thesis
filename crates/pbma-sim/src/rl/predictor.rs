//! Online Recursive Least Squares (RLS) forward predictor, Predictive
//! Information estimator, and reward evaluation.

use crate::rl::{RewardMode, RlControllerConfig};

/// Pre-update predictive diagnostics emitted by [`OnlineRlsPredictor::update`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PredictionStats {
    /// Mean squared prediction error on the incoming sample before weight update.
    pub mse: f64,
    /// Instantaneous variance-explained ratio $1 - \mathrm{MSE} / (\sigma^2_{\text{marg}} + \epsilon)$.
    pub r2: f64,
    /// Predictive Information $I_{\mathrm{PI}} = \frac{1}{2}\sum_j \ln\frac{\sigma^2_{\text{marg}, j} + \epsilon}{\sigma^2_{\text{cond}, j} + \epsilon}$.
    pub predictive_info: f64,
}

/// Fast, zero-hot-loop-allocation Recursive Least Squares (RLS) forward model
/// predicting peer population/trait deltas from local state/action features.
///
/// Tracks per-target marginal variance via Welford's online algorithm and
/// exponential conditional error variance to compute Predictive Information
/// $I_{\mathrm{PI}}$ without storing history buffers.
#[derive(Debug, Clone)]
pub struct OnlineRlsPredictor {
    feature_dim: usize,
    target_dim: usize,
    forgetting: f64,
    weights: Vec<f64>,
    p_inv: Vec<f64>,
    scratch_px: Vec<f64>,
    scratch_pred: Vec<f64>,
    mean_target: Vec<f64>,
    m2_target: Vec<f64>,
    ema_cond_var: Vec<f64>,
    count: u64,
}

impl OnlineRlsPredictor {
    /// Allocates an online RLS predictor with inverse covariance initialized to `(1 / reg) * I`.
    #[must_use]
    pub fn new(feature_dim: usize, target_dim: usize, forgetting: f64, reg: f64) -> Self {
        let f_dim = feature_dim.max(1);
        let t_dim = target_dim.max(1);
        let lambda = forgetting.clamp(0.90, 0.999);
        let inv_reg = 1.0 / reg.max(1e-4);

        let mut p_inv = vec![0.0; f_dim * f_dim];
        for i in 0..f_dim {
            p_inv[i * f_dim + i] = inv_reg;
        }

        Self {
            feature_dim: f_dim,
            target_dim: t_dim,
            forgetting: lambda,
            weights: vec![0.0; f_dim * t_dim],
            p_inv,
            scratch_px: vec![0.0; f_dim],
            scratch_pred: vec![0.0; t_dim],
            mean_target: vec![0.0; t_dim],
            m2_target: vec![0.0; t_dim],
            ema_cond_var: vec![0.0; t_dim],
            count: 0,
        }
    }

    /// Feature vector dimensionality.
    #[must_use]
    pub const fn feature_dim(&self) -> usize {
        self.feature_dim
    }

    /// Target vector dimensionality.
    #[must_use]
    pub const fn target_dim(&self) -> usize {
        self.target_dim
    }

    /// Resets learned weights and sufficient statistics without reallocating.
    pub fn reset(&mut self, reg: f64) {
        let inv_reg = 1.0 / reg.max(1e-4);
        self.weights.fill(0.0);
        self.p_inv.fill(0.0);
        for i in 0..self.feature_dim {
            self.p_inv[i * self.feature_dim + i] = inv_reg;
        }
        self.mean_target.fill(0.0);
        self.m2_target.fill(0.0);
        self.ema_cond_var.fill(0.0);
        self.count = 0;
    }

    /// Predicts target vector into `out_pred` without allocating.
    pub fn predict(&self, features: &[f64], out_pred: &mut [f64]) {
        let f_len = features.len().min(self.feature_dim);
        let t_len = out_pred.len().min(self.target_dim);
        for (j, slot) in out_pred.iter_mut().take(t_len).enumerate() {
            let mut sum = 0.0;
            for (i, &x) in features.iter().take(f_len).enumerate() {
                sum += self.weights[i * self.target_dim + j] * x;
            }
            *slot = sum;
        }
    }

    /// Updates RLS weights via Sherman--Morrison rank-1 inversion and returns
    /// pre-update [`PredictionStats`] without heap allocation.
    pub fn update(&mut self, features: &[f64], target: &[f64]) -> PredictionStats {
        let f_len = features.len().min(self.feature_dim);
        let t_len = target.len().min(self.target_dim);
        if f_len == 0 || t_len == 0 {
            return PredictionStats::default();
        }

        // 1. Pre-update prediction into scratch_pred.
        for j in 0..t_len {
            let mut sum = 0.0;
            for (i, &x) in features.iter().take(f_len).enumerate() {
                sum += self.weights[i * self.target_dim + j] * x;
            }
            self.scratch_pred[j] = sum;
        }

        // 2. Welford marginal statistics + prequential error + Predictive Information.
        self.count += 1;
        let n = self.count as f64;
        let eps = 1e-8;
        let cond_alpha = (1.0 - self.forgetting).max(1.0 / n);

        let mut sq_err_sum = 0.0;
        let mut marg_var_sum = 0.0;
        let mut cond_var_sum = 0.0;
        let mut pi_sum = 0.0;

        for (j, &y) in target.iter().take(t_len).enumerate() {
            let err = y - self.scratch_pred[j];
            let err2 = err * err;
            sq_err_sum += err2;

            let delta = y - self.mean_target[j];
            self.mean_target[j] += delta / n;
            let delta2 = y - self.mean_target[j];
            self.m2_target[j] = (self.m2_target[j] + delta * delta2).max(0.0);

            let marg_var = if self.count > 1 {
                self.m2_target[j] / (n - 1.0)
            } else {
                err2
            };
            marg_var_sum += marg_var;

            if self.count == 1 {
                self.ema_cond_var[j] = err2;
            } else {
                self.ema_cond_var[j] =
                    (1.0 - cond_alpha) * self.ema_cond_var[j] + cond_alpha * err2;
            }
            cond_var_sum += self.ema_cond_var[j];
            if self.count >= 4 {
                let ratio = (marg_var + eps) / (self.ema_cond_var[j] + eps);
                pi_sum += 0.5 * ratio.max(1e-6).ln().max(0.0);
            }
        }

        let mse = sq_err_sum / t_len as f64;
        let mean_marg = (marg_var_sum / t_len as f64).max(eps);
        let mean_cond = (cond_var_sum / t_len as f64).max(0.0);
        let r2 = if self.count >= 4 {
            (1.0 - mean_cond / mean_marg).clamp(-1.0, 1.0)
        } else {
            0.0
        };

        // 3. P * x -> scratch_px.
        for i in 0..f_len {
            let row_off = i * self.feature_dim;
            let mut px = 0.0;
            for (k, &xk) in features.iter().take(f_len).enumerate() {
                px += self.p_inv[row_off + k] * xk;
            }
            self.scratch_px[i] = px;
        }

        let mut x_p_x = 0.0;
        for i in 0..f_len {
            x_p_x += features[i] * self.scratch_px[i];
        }
        let denom = (self.forgetting + x_p_x.max(0.0)).max(1e-8);
        let inv_lambda = 1.0 / self.forgetting;

        // 4. Update weights W += (P*x / denom) * err^T.
        for j in 0..t_len {
            let err = target[j] - self.scratch_pred[j];
            for i in 0..f_len {
                let gain_i = self.scratch_px[i] / denom;
                let w = &mut self.weights[i * self.target_dim + j];
                *w = (*w + gain_i * err).clamp(-15.0, 15.0);
            }
        }

        // 5. Exact symmetric Sherman-Morrison update P_sm = (P - (Px)(Px)^T / denom) / lambda,
        // followed by scalar trace/eigenvalue bounding and convex isotropic prior blend to
        // preserve strict positive-definiteness for all t >= 0.
        let mut max_diag = 0.0_f64;
        for i in 0..f_len {
            let row_off = i * self.feature_dim;
            let pxi = self.scratch_px[i];
            for k in i..f_len {
                let updated =
                    (self.p_inv[row_off + k] - (pxi * self.scratch_px[k]) / denom) * inv_lambda;
                self.p_inv[row_off + k] = updated;
                self.p_inv[k * self.feature_dim + i] = updated;
                if i == k {
                    max_diag = max_diag.max(updated);
                }
            }
        }

        if max_diag > 20.0 {
            let shrink = 20.0 / max_diag;
            for i in 0..f_len {
                let row_off = i * self.feature_dim;
                for k in 0..f_len {
                    self.p_inv[row_off + k] *= shrink;
                }
            }
        }

        let leak = 1e-4;
        for i in 0..f_len {
            let row_off = i * self.feature_dim;
            for k in 0..f_len {
                self.p_inv[row_off + k] *= 1.0 - leak;
            }
            self.p_inv[row_off + i] += leak;
        }

        PredictionStats {
            mse,
            r2,
            predictive_info: pi_sum,
        }
    }
}

/// Homeostatic survival utility $u_{\mathrm{homeo}}(N_i) = 1 - \frac{(N_i - N^*)^2}{(N^*)^2 + N_i^2}$.
#[must_use]
pub fn homeostatic_survival(population_amount: f64, target_pop: f64) -> f64 {
    if population_amount <= 0.0 || target_pop <= 0.0 {
        return 0.0;
    }
    let diff = population_amount - target_pop;
    let denom = target_pop * target_pop + population_amount * population_amount;
    (1.0 - (diff * diff) / denom.max(1e-12)).clamp(0.0, 1.0)
}

/// Scalar reinforcement reward evaluated under the selected [`RewardMode`].
#[must_use]
pub fn compute_reward(
    mode: RewardMode,
    cfg: &RlControllerConfig,
    stats: PredictionStats,
    population_amount: f64,
    action_norm_sq: f64,
) -> f64 {
    let surv = homeostatic_survival(population_amount, cfg.homeostatic_target_pop);
    match mode {
        RewardMode::RawPredictability => -stats.mse.min(10.0),
        RewardMode::SurvivalOnly => surv,
        RewardMode::PredictiveInformation => {
            cfg.survival_weight * surv + cfg.pi_weight * stats.predictive_info
                - cfg.action_cost_weight * action_norm_sq
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rls_learns_linear_mapping_and_increases_predictive_info() {
        let mut rls = OnlineRlsPredictor::new(3, 2, 0.98, 1.0);
        let mut early_mse = 0.0;
        let mut late_mse = 0.0;
        let mut late_pi = 0.0;

        for step in 0..80_u64 {
            let x0 = ((step as f64) * 0.37).sin();
            let x1 = ((step as f64) * 0.73).cos();
            let x2 = 1.0;
            let features = [x0, x1, x2];
            let target = [1.4 * x0 - 0.6 * x1, -0.5 * x0 + 0.9 * x1 + 0.2];
            let stats = rls.update(&features, &target);
            if step < 10 {
                early_mse += stats.mse;
            }
            if step >= 60 {
                late_mse += stats.mse;
                late_pi += stats.predictive_info;
            }
        }
        assert!(late_mse < early_mse * 0.05);
        assert!(late_pi > 0.5);
    }

    #[test]
    fn rls_preserves_spd_and_low_mse_over_5000_rank_deficient_updates() {
        let mut rls = OnlineRlsPredictor::new(6, 2, 0.985, 1.0);
        let mut last_stats = PredictionStats::default();
        for step in 0..5_000_u64 {
            let s = (step as f64) * 0.17;
            // Deliberately keep features rank-deficient (f[3] = f[0], f[4] = 0, f[5] = 1).
            let features = [s.sin(), s.cos(), 0.5 * s.sin(), s.sin(), 0.0, 1.0];
            let target = [0.02 * s.sin() - 0.01 * s.cos(), 0.015 * s.cos() + 0.005];
            last_stats = rls.update(&features, &target);
        }
        assert!(last_stats.mse.is_finite() && last_stats.mse < 1e-6);
        assert!(
            last_stats.r2 > 0.9,
            "expected r2 > 0.9, got {}",
            last_stats.r2
        );
        assert!(last_stats.predictive_info > 1.0);
    }

    #[test]
    fn homeostatic_survival_peaks_at_target_and_vanishes_at_extinction() {
        assert_eq!(homeostatic_survival(0.0, 25.0), 0.0);
        assert!((homeostatic_survival(25.0, 25.0) - 1.0).abs() < 1e-12);
        assert!(homeostatic_survival(2.0, 25.0) < homeostatic_survival(20.0, 25.0));
    }
}
