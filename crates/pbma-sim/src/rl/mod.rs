//! Non-deep-learning Predictability-Reward RL controllers operating over
//! arbitrary unlabeled trait vectors.
//!
//! All controllers consume unlabeled normalized trait slices via
//! [`UnlabeledStateEncoder`] (never matching on semantic trait keys) and enforce
//! energy/mass safeguards via [`conservation::ThermodynamicFloor`].

pub mod bilinear;
pub mod conservation;
pub mod predictor;
pub mod rff_ac;
pub mod tile_q;

use std::sync::{Arc, RwLock};

use pbma_core::model::{
    CoreTrait, CustomTraitId, GasKey, SpeciesId, TraitKey, TraitSchema, TraitVector,
};
use pbma_core::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, SpeciesInteraction, SpeciesInteractionEffect,
};
use serde::{Deserialize, Serialize};

pub use bilinear::{
    BilinearNesAdapter, NesTrainingReport, eval_bilinear_rollout, train_episode_nes,
};
pub use conservation::ThermodynamicFloor;
pub use predictor::{OnlineRlsPredictor, PredictionStats, compute_reward, homeostatic_survival};
pub use rff_ac::RffActorCriticAdapter;
pub use tile_q::{EcologicalAction, TileCodedQAdapter};

/// Number of normalized abiotic features extracted from [`CellContext`].
pub const ENV_FEATURE_DIM: usize = 9;

/// Objective formulation driving RL policy updates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RewardMode {
    /// Minimize peer delta MSE only ($-\mathrm{MSE}$); included as a baseline to
    /// illustrate the Dark Room / extinction degeneracy.
    RawPredictability,
    /// Homeostatic survival $u_{\mathrm{homeo}}(N_i)$ without predictive coupling.
    SurvivalOnly,
    /// Combined homeostatic survival and Predictive Information minus action cost.
    #[default]
    PredictiveInformation,
}

/// Hyperparameters shared across non-DL predictability-reward RL controllers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RlControllerConfig {
    /// Reward formulation.
    pub reward_mode: RewardMode,
    /// RLS exponential forgetting factor $\lambda \in (0.90, 0.999)$.
    pub rls_forgetting: f64,
    /// RLS ridge regularization constant.
    pub rls_reg: f64,
    /// Homeostatic biomass target $N^*$ in `u_homeo`.
    pub homeostatic_target_pop: f64,
    /// Weight on homeostatic survival utility.
    pub survival_weight: f64,
    /// Weight on Predictive Information $I_{\mathrm{PI}}$.
    pub pi_weight: f64,
    /// L2 action effort penalty coefficient.
    pub action_cost_weight: f64,
    /// Policy/critic learning rate.
    pub learning_rate: f64,
    /// Deterministic exploration noise scale (RFF-AC std / Tile-Q epsilon).
    pub exploration_std: f64,
    /// Deterministic RNG seed.
    pub seed: u64,
    /// When `true`, encode only runtime-registered [`CustomTraitId`] dimensions
    /// and ignore built-in [`CoreTrait`] axes (for $D \in \{4, 8, 16\}$ unlabeled tests).
    pub custom_only: bool,
}

impl Default for RlControllerConfig {
    fn default() -> Self {
        Self {
            reward_mode: RewardMode::PredictiveInformation,
            rls_forgetting: 0.985,
            rls_reg: 1.0,
            homeostatic_target_pop: 25.0,
            survival_weight: 1.0,
            pi_weight: 0.35,
            action_cost_weight: 0.02,
            learning_rate: 0.025,
            exploration_std: 0.08,
            seed: 42,
            custom_only: false,
        }
    }
}

/// Per-tick telemetry returned by sequential between-tick RL updates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RlMetrics {
    /// Simulation tick index.
    pub tick: u64,
    /// Mean scalar reward across observed cell-species updates.
    pub mean_reward: f64,
    /// Mean pre-update forward MSE across peer predictions.
    pub mean_mse: f64,
    /// Mean instantaneous variance-explained $R^2$.
    pub mean_r2: f64,
    /// Mean Predictive Information $I_{\mathrm{PI}}$.
    pub mean_predictive_info: f64,
    /// Mean homeostatic survival utility.
    pub mean_homeostatic_survival: f64,
    /// Total living biomass observed in the world.
    pub total_biomass: f64,
    /// Number of distinct living species observed.
    pub live_species: usize,
}

/// Label-blind continuous state encoder normalizing any [`TraitVector`] and local
/// [`EnvState`](pbma_core::model::EnvState) into bounded `[-1, 1]` slices without
/// inspecting trait keys or names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnlabeledStateEncoder {
    /// When `true`, encode only custom trait slots (`custom_only`).
    pub custom_only: bool,
}

impl UnlabeledStateEncoder {
    /// Creates a new unlabeled state encoder.
    #[must_use]
    pub const fn new(custom_only: bool) -> Self {
        Self { custom_only }
    }

    /// Returns the number of encoded trait coordinates for `schema`.
    #[must_use]
    pub fn trait_dim(&self, schema: &TraitSchema) -> usize {
        if self.custom_only {
            schema.custom_len()
        } else {
            CoreTrait::ALL.len() + schema.custom_len()
        }
    }

    /// Encodes `(base + offset)` into `out` scaled to `[-1, 1]` using `schema`
    /// bounds only, without branching on any trait identity.
    pub fn encode_traits(
        &self,
        base: &TraitVector,
        offset: &TraitVector,
        schema: &TraitSchema,
        out: &mut [f64],
    ) -> usize {
        let mut cursor = 0;
        if !self.custom_only {
            for t in CoreTrait::ALL {
                if cursor >= out.len() {
                    return cursor;
                }
                let def = schema.get_core(t);
                let val =
                    (base.core.get(t) + offset.core.get(t)).clamp(def.min_value, def.max_value);
                out[cursor] = normalize_bound(val, def.min_value, def.max_value);
                cursor += 1;
            }
        }
        for i in 0..schema.custom_len() {
            if cursor >= out.len() {
                return cursor;
            }
            let key = TraitKey::Custom(CustomTraitId(i as u16));
            let val = base.effective_trait(offset, key, schema);
            if let Ok(def) = schema.get(key) {
                out[cursor] = normalize_bound(val, def.min_value, def.max_value);
            } else {
                out[cursor] = val.clamp(-1.0, 1.0);
            }
            cursor += 1;
        }
        cursor
    }

    /// Encodes an already-materialized `effective` [`TraitVector`] into `out`.
    pub fn encode_effective_traits(
        &self,
        effective: &TraitVector,
        schema: &TraitSchema,
        out: &mut [f64],
    ) -> usize {
        let mut cursor = 0;
        if !self.custom_only {
            for t in CoreTrait::ALL {
                if cursor >= out.len() {
                    return cursor;
                }
                let def = schema.get_core(t);
                let val = effective.core.get(t).clamp(def.min_value, def.max_value);
                out[cursor] = normalize_bound(val, def.min_value, def.max_value);
                cursor += 1;
            }
        }
        for i in 0..schema.custom_len() {
            if cursor >= out.len() {
                return cursor;
            }
            let key = TraitKey::Custom(CustomTraitId(i as u16));
            let val = effective.get(key);
            if let Ok(def) = schema.get(key) {
                out[cursor] = normalize_bound(val, def.min_value, def.max_value);
            } else {
                out[cursor] = val.clamp(-1.0, 1.0);
            }
            cursor += 1;
        }
        cursor
    }

    /// Encodes abiotic cell features into a fixed 9-element array in `[-1, 1]`.
    pub fn encode_env(cell: &CellContext<'_>, out: &mut [f64; ENV_FEATURE_DIM]) {
        let e = cell.env;
        let water_cover = (e.terrain.surface_cover.deep_water
            + e.terrain.surface_cover.shallow_water)
            .clamp(0.0, 1.0);
        out[0] = ((e.temperature_k - 288.0) / 50.0).clamp(-1.0, 1.0);
        out[1] = (2.0 * e.light.clamp(0.0, 1.0) - 1.0).clamp(-1.0, 1.0);
        out[2] = (e.gas(GasKey::O2).value() / 30.0).tanh();
        out[3] = (e.gas(GasKey::CO2).value() / 30.0).tanh();
        out[4] = (e.gas(GasKey::CH4).value() / 15.0).tanh();
        out[5] = (e.gas(GasKey::H2).value() / 15.0).tanh();
        out[6] = (e.organic_matter.value() / 30.0).tanh();
        out[7] = ((e.pressure.total_pa / 101_325.0) - 1.0).clamp(-1.0, 1.0);
        out[8] = 2.0 * water_cover - 1.0;
    }
}

#[inline]
fn normalize_bound(val: f64, min: f64, max: f64) -> f64 {
    let half = 0.5 * (max - min);
    if half > 1e-9 {
        let mid = 0.5 * (min + max);
        ((val - mid) / half).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Deterministic uniform float in `[0, 1)` keyed by `(seed, tick, x, y, salt)`.
#[inline]
#[must_use]
pub fn deterministic_uniform(seed: u64, tick: u64, x: u32, y: u32, salt: u64) -> f64 {
    let mut s = seed ^ tick.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    s ^= (u64::from(x) << 32 | u64::from(y)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    s ^= salt.wrapping_mul(0x94D0_49BB_1331_11EB);
    s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = (s ^ (s >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    let u = z ^ (z >> 31);
    ((u >> 11) as f64) * (1.0 / (1u64 << 53) as f64)
}

/// Deterministic zero-mean, approximate unit-variance Box--Muller-free sample in
/// `[-sqrt(2), +sqrt(2)]`.
#[inline]
#[must_use]
pub fn deterministic_normal(seed: u64, tick: u64, x: u32, y: u32, salt: u64) -> f64 {
    let u1 = deterministic_uniform(seed, tick, x, y, salt);
    let u2 = deterministic_uniform(seed, tick, x, y, salt ^ 0xA076_1D64_78BD_642F);
    (u1 + u2 - 1.0) * std::f64::consts::SQRT_2
}

/// Thread-safe shared wrapper allowing one RL adapter instance to back both
/// `Box<dyn EnvironmentInteraction>` and `Box<dyn SpeciesInteraction>` in
/// [`TickDriver`](pbma_core::TickDriver) while updating sequentially between ticks.
#[derive(Debug, Clone)]
pub struct SharedRlAdapter<T>(pub Arc<RwLock<T>>);

impl<T> SharedRlAdapter<T> {
    /// Wraps `adapter` in `Arc<RwLock<T>>`.
    #[must_use]
    pub fn new(adapter: T) -> Self {
        Self(Arc::new(RwLock::new(adapter)))
    }
}

impl<T: EnvironmentInteraction + Send + Sync> EnvironmentInteraction for SharedRlAdapter<T> {
    fn evaluate_fitness(
        &self,
        species: SpeciesId,
        traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        if let Ok(guard) = self.0.read() {
            guard.evaluate_fitness(species, traits, population_amount, cell, out);
        }
    }
}

impl<T: SpeciesInteraction + Send + Sync> SpeciesInteraction for SharedRlAdapter<T> {
    fn interact(&self, cell: &CellContext<'_>, out_effects: &mut Vec<SpeciesInteractionEffect>) {
        if let Ok(guard) = self.0.read() {
            guard.interact(cell, out_effects);
        }
    }

    fn evaluate_focal_rate(
        &self,
        focal_idx: usize,
        focal_traits: &TraitVector,
        cell: &CellContext<'_>,
    ) -> f64 {
        self.0.read().map_or(0.0, |guard| {
            guard.evaluate_focal_rate(focal_idx, focal_traits, cell)
        })
    }
}
