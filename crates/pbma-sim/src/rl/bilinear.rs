//! Bilinear Symmetric + Skew-Antisymmetric interaction adapter trained via
//! antithetic Natural Evolution Strategies (NES).

use pbma_core::model::{SpeciesId, TraitSchema, TraitVector};
use pbma_core::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, Rng, SpeciesInteraction,
    SpeciesInteractionEffect,
};
use pbma_core::{EvolutionConfig, PlanetPhysicsConfig, TickDriver, World};

use crate::BiomechanicsMigration;
use crate::recorder::VecRecorder;
use crate::rl::predictor::{OnlineRlsPredictor, compute_reward, homeostatic_survival};
use crate::rl::{
    ENV_FEATURE_DIM, RlControllerConfig, RlMetrics, ThermodynamicFloor, UnlabeledStateEncoder,
};
use crate::rng::SplitMixRng;

const MAX_TRAIT_DIM: usize = 32;
const MAX_CELL_POPS: usize = 64;

/// Parameterized bilinear ecological controller operating on unlabeled
/// normalized trait vectors:
/// - `env <-> species`: $b_e + e^\top W_e z_i$ mapped through [`ThermodynamicFloor`],
/// - `species <-> species`: $z_i^\top W_{\mathrm{sym}} z_j + z_i^\top (A - A^\top) z_j$,
///   guaranteeing exact antisymmetry for trophic predation transfers.
#[derive(Debug, Clone)]
pub struct BilinearNesAdapter {
    trait_dim: usize,
    w_env: Vec<f64>,
    env_bias: f64,
    w_sym: Vec<f64>,
    a_skew: Vec<f64>,
    /// RL objective and encoder configuration.
    pub config: RlControllerConfig,
    /// Physical energy and mass conservation floor.
    pub floor: ThermodynamicFloor,
    encoder: UnlabeledStateEncoder,
}

impl BilinearNesAdapter {
    /// Creates a new bilinear adapter sized for `schema` and `config`.
    #[must_use]
    pub fn new(schema: &TraitSchema, config: RlControllerConfig) -> Self {
        let encoder = UnlabeledStateEncoder::new(config.custom_only);
        let trait_dim = encoder.trait_dim(schema).clamp(1, MAX_TRAIT_DIM);
        let mut rng = SplitMixRng::new(config.seed ^ 0xB111_0001);

        let w_env = (0..ENV_FEATURE_DIM * trait_dim)
            .map(|_| (rng.next_f64() - 0.5) * 0.25)
            .collect();
        let w_sym_raw: Vec<f64> = (0..trait_dim * trait_dim)
            .map(|_| (rng.next_f64() - 0.5) * 0.20)
            .collect();
        let a_skew = (0..trait_dim * trait_dim)
            .map(|_| (rng.next_f64() - 0.5) * 0.25)
            .collect();

        let mut adapter = Self {
            trait_dim,
            w_env,
            env_bias: 0.2,
            w_sym: w_sym_raw,
            a_skew,
            config,
            floor: ThermodynamicFloor::standard(),
            encoder,
        };
        adapter.symmetrize_in_place();
        adapter
    }

    /// Number of flat learnable parameters across `(w_env, env_bias, w_sym, a_skew)`.
    #[must_use]
    pub fn param_len(&self) -> usize {
        self.w_env.len() + 1 + self.w_sym.len() + self.a_skew.len()
    }

    /// Reads all learnable weights into a flat slice (must match [`Self::param_len`]).
    pub fn write_params_to(&self, out: &mut Vec<f64>) {
        out.clear();
        out.extend_from_slice(&self.w_env);
        out.push(self.env_bias);
        out.extend_from_slice(&self.w_sym);
        out.extend_from_slice(&self.a_skew);
    }

    /// Loads flat parameter vector and enforces $W_{\mathrm{sym}} = \frac{1}{2}(W + W^\top)$.
    pub fn load_params(&mut self, params: &[f64]) {
        let n_env = self.w_env.len();
        let n_sym = self.w_sym.len();
        let n_skew = self.a_skew.len();
        if params.len() < n_env + 1 + n_sym + n_skew {
            return;
        }
        self.w_env.copy_from_slice(&params[..n_env]);
        self.env_bias = params[n_env].clamp(-2.0, 2.0);
        let sym_start = n_env + 1;
        let skew_start = sym_start + n_sym;
        self.w_sym
            .copy_from_slice(&params[sym_start..sym_start + n_sym]);
        self.a_skew
            .copy_from_slice(&params[skew_start..skew_start + n_skew]);
        for v in &mut self.w_env {
            *v = v.clamp(-4.0, 4.0);
        }
        for v in &mut self.w_sym {
            *v = v.clamp(-4.0, 4.0);
        }
        for v in &mut self.a_skew {
            *v = v.clamp(-4.0, 4.0);
        }
        self.symmetrize_in_place();
    }

    fn symmetrize_in_place(&mut self) {
        let d = self.trait_dim;
        for i in 0..d {
            for j in (i + 1)..d {
                let avg = 0.5 * (self.w_sym[i * d + j] + self.w_sym[j * d + i]);
                self.w_sym[i * d + j] = avg;
                self.w_sym[j * d + i] = avg;
            }
        }
    }

    #[inline]
    fn bilinear_pair(&self, zi: &[f64], zj: &[f64]) -> (f64, f64) {
        let d = self.trait_dim.min(zi.len()).min(zj.len());
        let mut sym = 0.0;
        let mut skew = 0.0;
        for i in 0..d {
            let row = i * self.trait_dim;
            let zi_v = zi[i];
            let mut s_dot = 0.0;
            let mut a_dot = 0.0;
            for j in 0..d {
                s_dot += self.w_sym[row + j] * zj[j];
                let anti = self.a_skew[row + j] - self.a_skew[j * self.trait_dim + i];
                a_dot += anti * zj[j];
            }
            sym += zi_v * s_dot;
            skew += zi_v * a_dot;
        }
        let inv_d = 1.0 / (d.max(1) as f64);
        (sym * inv_d, skew * inv_d)
    }

    #[inline]
    fn pair_net_delta(&self, zi: &[f64], zj: &[f64], amt_i: f64, amt_j: f64) -> f64 {
        let mut net_delta = 0.0;
        let (sym, skew) = self.bilinear_pair(zi, zj);
        let sym_rate = 0.045 * sym.tanh();
        let factor = (amt_i * amt_j) / (amt_i + amt_j + 20.0);
        if sym_rate < 0.0 {
            net_delta -= (-sym_rate) * factor;
        } else {
            net_delta += (sym_rate * 0.4 * factor).min(0.05 * amt_i);
        }

        if skew > 0.01 {
            let raw_cap = 0.08 * skew.tanh() * amt_i * (amt_j / (amt_j + 15.0));
            let (gain, _, _) = self.floor.cap_trophic_transfer(amt_i, amt_j, raw_cap);
            net_delta += gain;
        } else if skew < -0.01 {
            let raw_cap = 0.08 * (-skew).tanh() * amt_j * (amt_i / (amt_i + 15.0));
            let (_, loss, _) = self.floor.cap_trophic_transfer(amt_j, amt_i, raw_cap);
            net_delta -= loss;
        }
        net_delta
    }

    /// Sets the baseline environmental growth bias `env_bias`.
    pub fn set_env_bias(&mut self, bias: f64) {
        self.env_bias = bias;
    }

    /// Fits `w_sym` and `a_skew` by finite-difference gradient descent on target
    /// pairwise coupling residuals `(focal, peer, amt_i, amt_j, target_rate)`.
    pub fn fit_pairwise_coupling(
        &mut self,
        targets: &[(&TraitVector, &TraitVector, f64, f64, f64)],
        schema: &TraitSchema,
        steps: usize,
        lr: f64,
    ) {
        let eps = 1e-4;
        let eval_loss = |adapter: &Self| -> f64 {
            targets
                .iter()
                .map(|&(fi, pj, ai, aj, target)| {
                    let diff = adapter.probe_pairwise_coupling(fi, pj, schema, ai, aj) - target;
                    diff * diff
                })
                .sum()
        };
        for _ in 0..steps {
            for idx in 0..self.w_sym.len() {
                let orig = self.w_sym[idx];
                self.w_sym[idx] = orig + eps;
                let lp = eval_loss(self);
                self.w_sym[idx] = orig - eps;
                let lm = eval_loss(self);
                let grad = (lp - lm) / (2.0 * eps);
                self.w_sym[idx] = (orig - lr * grad).clamp(-3.0, 3.0);
            }
            for idx in 0..self.a_skew.len() {
                let orig = self.a_skew[idx];
                self.a_skew[idx] = orig + eps;
                let lp = eval_loss(self);
                self.a_skew[idx] = orig - eps;
                let lm = eval_loss(self);
                let grad = (lp - lm) / (2.0 * eps);
                self.a_skew[idx] = (orig - lr * grad).clamp(-3.0, 3.0);
            }
        }
        self.symmetrize_in_place();
    }

    /// Probes the net per-capita pairwise coupling rate exerted by `peer_traits`
    /// on `focal_traits`, excluding diagonal self-limitation.
    #[must_use]
    pub fn probe_pairwise_coupling(
        &self,
        focal_traits: &TraitVector,
        peer_traits: &TraitVector,
        schema: &TraitSchema,
        amt_i: f64,
        amt_j: f64,
    ) -> f64 {
        if amt_i <= 0.0 || amt_j <= 0.0 {
            return 0.0;
        }
        let dim = self.trait_dim;
        let mut zi = [0.0_f64; MAX_TRAIT_DIM];
        let mut zj = [0.0_f64; MAX_TRAIT_DIM];
        self.encoder
            .encode_effective_traits(focal_traits, schema, &mut zi[..dim]);
        self.encoder
            .encode_effective_traits(peer_traits, schema, &mut zj[..dim]);
        let net_delta = self.pair_net_delta(&zi[..dim], &zj[..dim], amt_i, amt_j);
        (net_delta / amt_i).clamp(-0.90, 2.0)
    }

    #[inline]
    fn env_score(&self, z: &[f64], e: &[f64; ENV_FEATURE_DIM]) -> f64 {
        let d = self.trait_dim.min(z.len());
        let mut sum = self.env_bias;
        for (r, &ev) in e.iter().enumerate() {
            let row = r * self.trait_dim;
            let mut dot = 0.0;
            for c in 0..d {
                dot += self.w_env[row + c] * z[c];
            }
            sum += ev * dot / (d.max(1) as f64);
        }
        sum
    }
}

impl EnvironmentInteraction for BilinearNesAdapter {
    fn evaluate_fitness(
        &self,
        _species: SpeciesId,
        traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        out.clear();
        let mut z = [0.0_f64; MAX_TRAIT_DIM];
        let mut e = [0.0_f64; ENV_FEATURE_DIM];
        let dim = self.encoder.encode_effective_traits(
            traits,
            cell.trait_schema,
            &mut z[..self.trait_dim],
        );
        UnlabeledStateEncoder::encode_env(cell, &mut e);

        let raw_score = self.env_score(&z[..dim], &e);
        let raw_uptake = 0.14 + 0.14 * raw_score.tanh();
        let avail_energy = cell.env.organic_matter.value() + cell.env.light * 12.0 + 1.0;
        let (net_rate, om_delta) =
            self.floor
                .cap_env_growth(raw_uptake, population_amount, avail_energy);
        out.net_per_capita_growth = net_rate;
        out.metabolic_flux.organic_matter_delta = om_delta;
    }
}

impl SpeciesInteraction for BilinearNesAdapter {
    fn interact(&self, cell: &CellContext<'_>, out_effects: &mut Vec<SpeciesInteractionEffect>) {
        out_effects.clear();
        let n_pops = cell.populations.len();
        if n_pops == 0 {
            return;
        }
        out_effects.resize(n_pops, SpeciesInteractionEffect::default());

        let dim = self.trait_dim;
        if n_pops <= MAX_CELL_POPS {
            let mut cached_z = [[0.0_f64; MAX_TRAIT_DIM]; MAX_CELL_POPS];
            let mut cached_amt = [0.0_f64; MAX_CELL_POPS];
            let mut valid = [false; MAX_CELL_POPS];

            for i in 0..n_pops {
                let (sid, pop) = &cell.populations[i];
                let amt = pop.amount.value();
                if amt > 0.0
                    && let Ok(def) = cell.registry.get(*sid)
                {
                    self.encoder.encode_traits(
                        &def.traits,
                        &pop.trait_mean_offset,
                        cell.trait_schema,
                        &mut cached_z[i][..dim],
                    );
                    cached_amt[i] = amt;
                    valid[i] = true;
                }
            }

            for i in 0..n_pops {
                if !valid[i] {
                    continue;
                }
                let amt_i = cached_amt[i];
                // Self-limitation prevents unbounded single-species explosion.
                out_effects[i].population_delta -= 0.03 * amt_i * (amt_i / 100.0).min(2.0);

                for j in (i + 1)..n_pops {
                    if !valid[j] {
                        continue;
                    }
                    let amt_j = cached_amt[j];
                    let (sym, skew) = self.bilinear_pair(&cached_z[i][..dim], &cached_z[j][..dim]);

                    // Symmetric interaction (competition or bounded mutualism).
                    let sym_rate = 0.045 * sym.tanh();
                    let factor = (amt_i * amt_j) / (amt_i + amt_j + 20.0);
                    if sym_rate < 0.0 {
                        let loss = (-sym_rate) * factor;
                        out_effects[i].population_delta -= loss;
                        out_effects[j].population_delta -= loss;
                        out_effects[i].organic_matter_delta += 0.4 * loss;
                        out_effects[j].organic_matter_delta += 0.4 * loss;
                    } else {
                        let bonus = sym_rate * 0.4 * factor;
                        out_effects[i].population_delta += bonus.min(0.05 * amt_i);
                        out_effects[j].population_delta += bonus.min(0.05 * amt_j);
                    }

                    // Antisymmetric trophic transfer (`skew > 0` => i eats j; `skew < 0` => j eats i).
                    if skew > 0.01 {
                        let raw_cap = 0.08 * skew.tanh() * amt_i * (amt_j / (amt_j + 15.0));
                        let (gain, loss, det) =
                            self.floor.cap_trophic_transfer(amt_i, amt_j, raw_cap);
                        out_effects[i].population_delta += gain;
                        out_effects[j].population_delta -= loss;
                        out_effects[j].organic_matter_delta += det;
                    } else if skew < -0.01 {
                        let raw_cap = 0.08 * (-skew).tanh() * amt_j * (amt_i / (amt_i + 15.0));
                        let (gain, loss, det) =
                            self.floor.cap_trophic_transfer(amt_j, amt_i, raw_cap);
                        out_effects[j].population_delta += gain;
                        out_effects[i].population_delta -= loss;
                        out_effects[i].organic_matter_delta += det;
                    }
                }
            }
        }

        for (idx, effect) in out_effects.iter_mut().enumerate() {
            let amt = cell.populations[idx].1.amount.value();
            if effect.population_delta < -0.90 * amt {
                effect.population_delta = -0.90 * amt;
            }
        }
    }

    fn evaluate_focal_rate(
        &self,
        focal_idx: usize,
        focal_traits: &TraitVector,
        cell: &CellContext<'_>,
    ) -> f64 {
        let Some((_, focal_pop)) = cell.populations.get(focal_idx) else {
            return 0.0;
        };
        let amt_i = focal_pop.amount.value();
        if amt_i <= 0.0 {
            return 0.0;
        }
        let dim = self.trait_dim;
        let mut zi = [0.0_f64; MAX_TRAIT_DIM];
        let mut zj = [0.0_f64; MAX_TRAIT_DIM];
        self.encoder
            .encode_effective_traits(focal_traits, cell.trait_schema, &mut zi[..dim]);

        let mut net_delta = -0.03 * amt_i * (amt_i / 100.0).min(2.0);
        for (j, (id_j, pop_j)) in cell.populations.iter().enumerate() {
            if j == focal_idx {
                continue;
            }
            let amt_j = pop_j.amount.value();
            if amt_j <= 0.0 {
                continue;
            }
            let Ok(def_j) = cell.registry.get(*id_j) else {
                continue;
            };
            self.encoder.encode_traits(
                &def_j.traits,
                &pop_j.trait_mean_offset,
                cell.trait_schema,
                &mut zj[..dim],
            );

            net_delta += self.pair_net_delta(&zi[..dim], &zj[..dim], amt_i, amt_j);
        }
        (net_delta / amt_i).clamp(-0.90, 2.0)
    }
}

/// Summary returned by [`train_episode_nes`].
#[derive(Debug, Clone, PartialEq)]
pub struct NesTrainingReport {
    /// Mean objective reward before NES training.
    pub initial_reward: f64,
    /// Mean objective reward after NES training.
    pub final_reward: f64,
    /// Per-generation mean objective history.
    pub reward_history: Vec<f64>,
    /// Final rollout diagnostics.
    pub final_metrics: RlMetrics,
}

/// Evaluates a [`BilinearNesAdapter`] on a single rollout and returns
/// `(mean_reward, RlMetrics)` computed from that rollout.
pub fn eval_bilinear_rollout(
    adapter: &BilinearNesAdapter,
    build_world: &mut dyn FnMut(u64) -> (World, PlanetPhysicsConfig, EvolutionConfig),
    rollout_seed: u64,
    ticks: u64,
) -> (f64, RlMetrics) {
    let (mut world, physics, evolution) = build_world(rollout_seed);
    let mut driver = TickDriver::new(
        Box::new(adapter.clone()),
        Box::new(adapter.clone()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(VecRecorder::default()),
    )
    .with_physics_config(physics)
    .with_evolution_config(evolution)
    .with_parallel(false);

    let dim = adapter.trait_dim;
    let rls_feat_dim = dim + ENV_FEATURE_DIM + 3;
    let mut rls = OnlineRlsPredictor::new(
        rls_feat_dim,
        2,
        adapter.config.rls_forgetting,
        adapter.config.rls_reg,
    );
    let mut prev_log_pops: Vec<f64> = vec![0.0; world.cells().len() * 8];
    let mut prev_valid: Vec<bool> = vec![false; world.cells().len() * 8];
    let mut prev_mean_peer_log: Vec<f64> = vec![0.0; world.cells().len()];
    let mut prev_cell_valid: Vec<bool> = vec![false; world.cells().len()];

    let mut reward_sum = 0.0;
    let mut mse_sum = 0.0;
    let mut r2_sum = 0.0;
    let mut pi_sum = 0.0;
    let mut surv_sum = 0.0;
    let mut obs_count = 0usize;

    let mut feat = vec![0.0_f64; rls_feat_dim];
    let mut env_feat = [0.0_f64; ENV_FEATURE_DIM];

    for tick in 0..ticks {
        driver.tick(&mut world, tick);

        let n_cells = world.cells().len();
        for ci in 0..n_cells {
            let cell = &world.cells()[ci];
            let mut mean_peer_log = 0.0;
            let mut peer_count = 0usize;
            for (_, pop) in &cell.populations {
                if pop.amount.value() > 0.0 {
                    mean_peer_log += (pop.amount.value() + 1.0).ln();
                    peer_count += 1;
                }
            }
            if peer_count > 0 {
                mean_peer_log /= peer_count as f64;
            }

            let e = &cell.env;
            let water_cover = (e.terrain.surface_cover.deep_water
                + e.terrain.surface_cover.shallow_water)
                .clamp(0.0, 1.0);
            env_feat[0] = ((e.temperature_k - 288.0) / 50.0).clamp(-1.0, 1.0);
            env_feat[1] = (2.0 * e.light.clamp(0.0, 1.0) - 1.0).clamp(-1.0, 1.0);
            env_feat[2] = (e.gas(pbma_core::model::GasKey::O2).value() / 30.0).tanh();
            env_feat[3] = (e.gas(pbma_core::model::GasKey::CO2).value() / 30.0).tanh();
            env_feat[4] = (e.gas(pbma_core::model::GasKey::CH4).value() / 15.0).tanh();
            env_feat[5] = (e.gas(pbma_core::model::GasKey::H2).value() / 15.0).tanh();
            env_feat[6] = (e.organic_matter.value() / 30.0).tanh();
            env_feat[7] = ((e.pressure.total_pa / 101_325.0) - 1.0).clamp(-1.0, 1.0);
            env_feat[8] = 2.0 * water_cover - 1.0;

            for (slot, (sid, pop)) in cell.populations.iter().take(8).enumerate() {
                let idx = ci * 8 + slot;
                let amt = pop.amount.value();
                let cur_log = (amt + 1.0).ln();
                if prev_valid[idx]
                    && prev_cell_valid[ci]
                    && let Ok(sp) = world.registry().get(*sid)
                {
                    adapter.encoder.encode_traits(
                        &sp.traits,
                        &pop.trait_mean_offset,
                        world.trait_schema(),
                        &mut feat[..dim],
                    );
                    feat[dim..dim + ENV_FEATURE_DIM].copy_from_slice(&env_feat);
                    feat[dim + ENV_FEATURE_DIM] = prev_log_pops[idx] / 5.0;
                    feat[dim + ENV_FEATURE_DIM + 1] = prev_mean_peer_log[ci] / 5.0;
                    feat[dim + ENV_FEATURE_DIM + 2] = 1.0;

                    let delta_self = cur_log - prev_log_pops[idx];
                    let delta_peer = mean_peer_log - prev_mean_peer_log[ci];
                    let target = [delta_peer, delta_self];
                    let stats = rls.update(&feat, &target);
                    let rew = compute_reward(
                        adapter.config.reward_mode,
                        &adapter.config,
                        stats,
                        amt,
                        0.05,
                    );
                    reward_sum += rew;
                    mse_sum += stats.mse;
                    r2_sum += stats.r2;
                    pi_sum += stats.predictive_info;
                    surv_sum += homeostatic_survival(amt, adapter.config.homeostatic_target_pop);
                    obs_count += 1;
                }
                prev_log_pops[idx] = cur_log;
                prev_valid[idx] = amt > 0.0;
            }
            prev_mean_peer_log[ci] = mean_peer_log;
            prev_cell_valid[ci] = peer_count > 0;
        }
    }

    let total_biomass: f64 = world
        .cells()
        .iter()
        .flat_map(|c| c.populations.iter())
        .map(|(_, p)| p.amount.value())
        .sum();
    let live_species = world.registry().len();

    if obs_count == 0 {
        return (
            -1.0,
            RlMetrics {
                tick: ticks,
                total_biomass,
                live_species,
                ..RlMetrics::default()
            },
        );
    }

    let denom = obs_count as f64;
    let metrics = RlMetrics {
        tick: ticks,
        mean_reward: reward_sum / denom,
        mean_mse: mse_sum / denom,
        mean_r2: r2_sum / denom,
        mean_predictive_info: pi_sum / denom,
        mean_homeostatic_survival: surv_sum / denom,
        total_biomass,
        live_species,
    };
    (metrics.mean_reward, metrics)
}

/// Trains a [`BilinearNesAdapter`] using antithetic Natural Evolution Strategies (NES)
/// over deterministic rollouts.
pub fn train_episode_nes(
    adapter: &mut BilinearNesAdapter,
    build_world: &mut dyn FnMut(u64) -> (World, PlanetPhysicsConfig, EvolutionConfig),
    ticks_per_episode: u64,
    generations: usize,
    antithetic_pairs: usize,
    sigma: f64,
    step_size: f64,
) -> NesTrainingReport {
    let mut base_params = Vec::with_capacity(adapter.param_len());
    adapter.write_params_to(&mut base_params);
    let n_params = base_params.len();

    let (initial_reward, mut final_metrics) =
        eval_bilinear_rollout(adapter, build_world, adapter.config.seed, ticks_per_episode);

    let mut reward_history = Vec::with_capacity(generations);
    let mut rng = SplitMixRng::new(adapter.config.seed ^ 0xAE50_1337);
    let mut candidate = adapter.clone();
    let mut eps = vec![0.0_f64; n_params];
    let mut grad = vec![0.0_f64; n_params];
    let mut trial_params = vec![0.0_f64; n_params];

    let pairs = antithetic_pairs.max(1);
    let sig = sigma.max(1e-3);

    for epoch in 0..generations {
        grad.fill(0.0);
        let gen_seed = adapter.config.seed.wrapping_add((epoch as u64 + 1) * 97);

        for _ in 0..pairs {
            for e in &mut eps {
                *e = (rng.next_f64() + rng.next_f64() - 1.0) * std::f64::consts::SQRT_2;
            }

            for i in 0..n_params {
                trial_params[i] = base_params[i] + sig * eps[i];
            }
            candidate.load_params(&trial_params);
            let (r_plus, _) =
                eval_bilinear_rollout(&candidate, build_world, gen_seed, ticks_per_episode);

            for i in 0..n_params {
                trial_params[i] = base_params[i] - sig * eps[i];
            }
            candidate.load_params(&trial_params);
            let (r_minus, _) =
                eval_bilinear_rollout(&candidate, build_world, gen_seed, ticks_per_episode);

            let diff = r_plus - r_minus;
            for i in 0..n_params {
                grad[i] += diff * eps[i];
            }
        }

        let scale = step_size / (2.0 * (pairs as f64) * sig);
        for i in 0..n_params {
            base_params[i] = (base_params[i] + scale * grad[i]).clamp(-4.0, 4.0);
        }
        adapter.load_params(&base_params);
        adapter.write_params_to(&mut base_params);

        let (gen_rew, metrics) =
            eval_bilinear_rollout(adapter, build_world, gen_seed, ticks_per_episode);
        reward_history.push(gen_rew);
        final_metrics = metrics;
    }

    let final_reward = reward_history.last().copied().unwrap_or(initial_reward);
    NesTrainingReport {
        initial_reward,
        final_reward,
        reward_history,
        final_metrics,
    }
}
