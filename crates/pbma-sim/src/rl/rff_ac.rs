//! Random Fourier Features (RFF) Linear-Gaussian Actor-Critic controller over
//! unlabeled trait vectors and local abiotic observations.

use std::collections::BTreeMap;

use pbma_core::World;
use pbma_core::model::{SpeciesId, TraitSchema, TraitVector};
use pbma_core::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, Rng, SpeciesInteraction,
    SpeciesInteractionEffect,
};

use crate::rl::predictor::{OnlineRlsPredictor, compute_reward, homeostatic_survival};
use crate::rl::{
    ENV_FEATURE_DIM, RlControllerConfig, RlMetrics, ThermodynamicFloor, UnlabeledStateEncoder,
    deterministic_normal,
};
use crate::rng::SplitMixRng;

/// Fixed Random Fourier Feature basis width (`M = 64`).
pub const NUM_RFF: usize = 64;
const MAX_TRAIT_DIM: usize = 32;
const MAX_CELL_POPS: usize = 64;

#[derive(Debug, Clone, Copy)]
struct PrevCellObs {
    log_pop: f64,
    value_est: f64,
    rff_env: [f64; NUM_RFF],
    env_action: f64,
    pair_action: f64,
}

#[derive(Debug, Clone, Copy)]
struct PrevPairObs {
    phi_sym: [f64; NUM_RFF],
    phi_anti: [f64; NUM_RFF],
    sym_action: f64,
    pred_action: f64,
}

/// Pure safe-Rust Random Fourier Features Actor-Critic adapter implementing both
/// `EnvironmentInteraction` and `SpeciesInteraction` over arbitrary unlabeled
/// trait dimensions.
#[derive(Debug, Clone)]
pub struct RffActorCriticAdapter {
    trait_dim: usize,
    env_input_dim: usize,
    pair_input_dim: usize,
    omega_env: Vec<f64>,
    bias_env: [f64; NUM_RFF],
    theta_env: [f64; NUM_RFF],
    critic_env: [f64; NUM_RFF],
    omega_pair: Vec<f64>,
    bias_pair: [f64; NUM_RFF],
    theta_pair_sym: [f64; NUM_RFF],
    theta_pair_pred: [f64; NUM_RFF],
    rls: OnlineRlsPredictor,
    prev_obs: BTreeMap<(u32, u32, SpeciesId), PrevCellObs>,
    prev_pair_obs: BTreeMap<(u32, u32, SpeciesId, SpeciesId), PrevPairObs>,
    prev_cell_peer_log: BTreeMap<(u32, u32), f64>,
    /// Controller hyperparameters.
    pub config: RlControllerConfig,
    /// Thermodynamic energy/mass conservation floor.
    pub floor: ThermodynamicFloor,
    encoder: UnlabeledStateEncoder,
}

impl RffActorCriticAdapter {
    /// Initializes seeded RFF bases $\Omega, b$, actor/critic weights, and an
    /// online RLS predictor sized for `schema`.
    #[must_use]
    pub fn new(schema: &TraitSchema, config: RlControllerConfig) -> Self {
        let encoder = UnlabeledStateEncoder::new(config.custom_only);
        let trait_dim = encoder.trait_dim(schema).clamp(1, MAX_TRAIT_DIM);
        let env_input_dim = trait_dim + ENV_FEATURE_DIM;
        let pair_input_dim = 2 * trait_dim + ENV_FEATURE_DIM;

        let mut rng = SplitMixRng::new(config.seed ^ 0xA4F0_5555);
        let omega_env = (0..NUM_RFF * env_input_dim)
            .map(|_| (rng.next_f64() + rng.next_f64() - 1.0) * std::f64::consts::SQRT_2 * 0.85)
            .collect();
        let omega_pair = (0..NUM_RFF * pair_input_dim)
            .map(|_| (rng.next_f64() + rng.next_f64() - 1.0) * std::f64::consts::SQRT_2 * 0.75)
            .collect();

        let mut bias_env = [0.0; NUM_RFF];
        let mut bias_pair = [0.0; NUM_RFF];
        for slot in &mut bias_env {
            *slot = rng.next_f64() * std::f64::consts::TAU;
        }
        for slot in &mut bias_pair {
            *slot = rng.next_f64() * std::f64::consts::TAU;
        }

        let mut theta_env = [0.0; NUM_RFF];
        let mut theta_pair_sym = [0.0; NUM_RFF];
        let mut theta_pair_pred = [0.0; NUM_RFF];
        for i in 0..NUM_RFF {
            theta_env[i] = (rng.next_f64() - 0.5) * 0.08;
            theta_pair_sym[i] = (rng.next_f64() - 0.5) * 0.08;
            theta_pair_pred[i] = (rng.next_f64() - 0.5) * 0.08;
        }

        Self {
            trait_dim,
            env_input_dim,
            pair_input_dim,
            omega_env,
            bias_env,
            theta_env,
            critic_env: [0.0; NUM_RFF],
            omega_pair,
            bias_pair,
            theta_pair_sym,
            theta_pair_pred,
            rls: OnlineRlsPredictor::new(
                env_input_dim + 3,
                2,
                config.rls_forgetting,
                config.rls_reg,
            ),
            prev_obs: BTreeMap::new(),
            prev_pair_obs: BTreeMap::new(),
            prev_cell_peer_log: BTreeMap::new(),
            config,
            floor: ThermodynamicFloor::standard(),
            encoder,
        }
    }

    #[inline]
    fn compute_rff(omega: &[f64], bias: &[f64; NUM_RFF], x: &[f64], out: &mut [f64; NUM_RFF]) {
        let scale = (2.0 / NUM_RFF as f64).sqrt();
        let dim = x.len();
        for (m, dst) in out.iter_mut().enumerate() {
            let row = m * dim;
            let mut dot = bias[m];
            for (k, &xk) in x.iter().enumerate() {
                dot += omega[row + k] * xk;
            }
            *dst = scale * dot.cos();
        }
    }

    #[inline]
    fn dot_rff(w: &[f64; NUM_RFF], phi: &[f64; NUM_RFF]) -> f64 {
        let mut s = 0.0;
        for i in 0..NUM_RFF {
            s += w[i] * phi[i];
        }
        s
    }

    /// Resets per-episode trajectory buffers and the online RLS predictor while
    /// preserving learned actor/critic weights across training episodes.
    pub fn reset_episode(&mut self) {
        self.prev_obs.clear();
        self.prev_pair_obs.clear();
        self.prev_cell_peer_log.clear();
        self.rls = OnlineRlsPredictor::new(
            self.env_input_dim + 3,
            2,
            self.config.rls_forgetting,
            self.config.rls_reg,
        );
    }

    /// Runs one sequential between-tick Actor-Critic update over the finalized
    /// [`World`] state, updating [`OnlineRlsPredictor`] and actor/critic weights.
    pub fn update_from_world(&mut self, world: &World, tick: u64) -> RlMetrics {
        self.update_from_world_with_learning(world, tick, true)
    }

    /// Runs one sequential between-tick diagnostics pass over `world`, updating
    /// actor/critic weights only when `learn` is `true`.
    pub fn update_from_world_with_learning(
        &mut self,
        world: &World,
        tick: u64,
        learn: bool,
    ) -> RlMetrics {
        let dim = self.trait_dim;
        let width = world.width();
        let height = world.height();

        let mut env_x = [0.0_f64; MAX_TRAIT_DIM + ENV_FEATURE_DIM];
        let mut rls_x = [0.0_f64; MAX_TRAIT_DIM + ENV_FEATURE_DIM + 3];
        let mut phi = [0.0_f64; NUM_RFF];
        let mut pair_x_ij = [0.0_f64; 2 * MAX_TRAIT_DIM + ENV_FEATURE_DIM];
        let mut pair_x_ji = [0.0_f64; 2 * MAX_TRAIT_DIM + ENV_FEATURE_DIM];
        let mut phi_ij = [0.0_f64; NUM_RFF];
        let mut phi_ji = [0.0_f64; NUM_RFF];
        let mut zj = [0.0_f64; MAX_TRAIT_DIM];

        let mut reward_sum = 0.0;
        let mut mse_sum = 0.0;
        let mut r2_sum = 0.0;
        let mut pi_sum = 0.0;
        let mut surv_sum = 0.0;
        let mut total_biomass = 0.0;
        let mut count = 0usize;

        let gamma = 0.90;
        let lr_v = (self.config.learning_rate * 2.0).clamp(1e-4, 0.2);
        let lr_a = self.config.learning_rate.clamp(1e-4, 0.2);

        for y in 0..height {
            for x in 0..width {
                let Ok(cell) = world.cell(x, y) else {
                    continue;
                };
                let mut mean_peer_log = 0.0;
                let mut n_occ = 0usize;
                for (_, pop) in &cell.populations {
                    let amt = pop.amount.value();
                    if amt > 0.0 {
                        total_biomass += amt;
                        mean_peer_log += (amt + 1.0).ln();
                        n_occ += 1;
                    }
                }
                if n_occ > 0 {
                    mean_peer_log /= n_occ as f64;
                }

                let water_cover = (cell.env.terrain.surface_cover.deep_water
                    + cell.env.terrain.surface_cover.shallow_water)
                    .clamp(0.0, 1.0);
                env_x[dim] = ((cell.env.temperature_k - 288.0) / 50.0).clamp(-1.0, 1.0);
                env_x[dim + 1] = (2.0 * cell.env.light.clamp(0.0, 1.0) - 1.0).clamp(-1.0, 1.0);
                env_x[dim + 2] = (cell.env.gas(pbma_core::model::GasKey::O2).value() / 30.0).tanh();
                env_x[dim + 3] =
                    (cell.env.gas(pbma_core::model::GasKey::CO2).value() / 30.0).tanh();
                env_x[dim + 4] =
                    (cell.env.gas(pbma_core::model::GasKey::CH4).value() / 15.0).tanh();
                env_x[dim + 5] = (cell.env.gas(pbma_core::model::GasKey::H2).value() / 15.0).tanh();
                env_x[dim + 6] = (cell.env.organic_matter.value() / 30.0).tanh();
                env_x[dim + 7] = ((cell.env.pressure.total_pa / 101_325.0) - 1.0).clamp(-1.0, 1.0);
                env_x[dim + 8] = 2.0 * water_cover - 1.0;

                for (sid, pop) in &cell.populations {
                    let amt = pop.amount.value();
                    if amt <= 0.0 {
                        continue;
                    }
                    let Ok(sp) = world.registry().get(*sid) else {
                        continue;
                    };
                    self.encoder.encode_traits(
                        &sp.traits,
                        &pop.trait_mean_offset,
                        world.trait_schema(),
                        &mut env_x[..dim],
                    );
                    Self::compute_rff(
                        &self.omega_env,
                        &self.bias_env,
                        &env_x[..self.env_input_dim],
                        &mut phi,
                    );
                    let v_curr = Self::dot_rff(&self.critic_env, &phi);
                    let cur_log = (amt + 1.0).ln();
                    let mean_env = Self::dot_rff(&self.theta_env, &phi);
                    let noise = self.config.exploration_std
                        * deterministic_normal(self.config.seed, tick, x, y, sid.raw);
                    let env_action = (mean_env + noise).tanh();
                    let mut pair_action_sum = 0.0_f64;
                    let mut pair_action_n = 0usize;

                    let adv_opt = if let (Some(prev), Some(&prev_peer_log)) = (
                        self.prev_obs.get(&(x, y, *sid)).copied(),
                        self.prev_cell_peer_log.get(&(x, y)),
                    ) {
                        rls_x[..self.env_input_dim].copy_from_slice(&env_x[..self.env_input_dim]);
                        rls_x[self.env_input_dim] = prev.log_pop / 5.0;
                        rls_x[self.env_input_dim + 1] = prev_peer_log / 5.0;
                        rls_x[self.env_input_dim + 2] = 1.0;

                        let target = [mean_peer_log - prev_peer_log, cur_log - prev.log_pop];
                        let stats = self.rls.update(&rls_x[..self.env_input_dim + 3], &target);
                        let act_sq =
                            prev.env_action * prev.env_action + prev.pair_action * prev.pair_action;
                        let rew = compute_reward(
                            self.config.reward_mode,
                            &self.config,
                            stats,
                            amt,
                            act_sq,
                        );
                        let adv = (rew + gamma * v_curr - prev.value_est).clamp(-2.5, 2.5);

                        if learn {
                            let cur_mean_env = Self::dot_rff(&self.theta_env, &prev.rff_env);
                            let score_env = prev.env_action - cur_mean_env;
                            for m in 0..NUM_RFF {
                                let phi_m = prev.rff_env[m];
                                self.critic_env[m] =
                                    (self.critic_env[m] + lr_v * adv * phi_m).clamp(-5.0, 5.0);
                                self.theta_env[m] = (self.theta_env[m]
                                    + lr_a * adv * score_env * phi_m)
                                    .clamp(-4.0, 4.0);
                            }
                        }

                        reward_sum += rew;
                        mse_sum += stats.mse;
                        r2_sum += stats.r2;
                        pi_sum += stats.predictive_info;
                        surv_sum += homeostatic_survival(amt, self.config.homeostatic_target_pop);
                        count += 1;
                        Some(adv)
                    } else {
                        None
                    };

                    if learn {
                        for (sid_j, pop_j) in &cell.populations {
                            if sid_j == sid || pop_j.amount.value() <= 0.0 {
                                continue;
                            }
                            let Ok(sp_j) = world.registry().get(*sid_j) else {
                                continue;
                            };
                            self.encoder.encode_traits(
                                &sp_j.traits,
                                &pop_j.trait_mean_offset,
                                world.trait_schema(),
                                &mut zj[..dim],
                            );

                            pair_x_ij[..dim].copy_from_slice(&env_x[..dim]);
                            pair_x_ij[dim..2 * dim].copy_from_slice(&zj[..dim]);
                            pair_x_ij[2 * dim..2 * dim + ENV_FEATURE_DIM]
                                .copy_from_slice(&env_x[dim..dim + ENV_FEATURE_DIM]);

                            pair_x_ji[..dim].copy_from_slice(&zj[..dim]);
                            pair_x_ji[dim..2 * dim].copy_from_slice(&env_x[..dim]);
                            pair_x_ji[2 * dim..2 * dim + ENV_FEATURE_DIM]
                                .copy_from_slice(&env_x[dim..dim + ENV_FEATURE_DIM]);

                            Self::compute_rff(
                                &self.omega_pair,
                                &self.bias_pair,
                                &pair_x_ij[..self.pair_input_dim],
                                &mut phi_ij,
                            );
                            Self::compute_rff(
                                &self.omega_pair,
                                &self.bias_pair,
                                &pair_x_ji[..self.pair_input_dim],
                                &mut phi_ji,
                            );

                            let mut phi_sym = [0.0_f64; NUM_RFF];
                            let mut phi_anti = [0.0_f64; NUM_RFF];
                            for m in 0..NUM_RFF {
                                phi_sym[m] = 0.5 * (phi_ij[m] + phi_ji[m]);
                                phi_anti[m] = phi_ij[m] - phi_ji[m];
                            }

                            let mean_sym = Self::dot_rff(&self.theta_pair_sym, &phi_sym);
                            let mean_pred = Self::dot_rff(&self.theta_pair_pred, &phi_anti);
                            let pair_salt = sid.raw ^ sid_j.raw.rotate_left(16);
                            let sym_action = mean_sym
                                + self.config.exploration_std
                                    * deterministic_normal(
                                        self.config.seed ^ 0x51A7,
                                        tick,
                                        x,
                                        y,
                                        pair_salt,
                                    );
                            let pred_action = mean_pred
                                + self.config.exploration_std
                                    * deterministic_normal(
                                        self.config.seed ^ 0x9E37,
                                        tick,
                                        x,
                                        y,
                                        pair_salt,
                                    );
                            pair_action_sum += pred_action.tanh();
                            pair_action_n += 1;

                            if let Some(adv) = adv_opt
                                && let Some(prev_pair) =
                                    self.prev_pair_obs.get(&(x, y, *sid, *sid_j)).copied()
                            {
                                let cur_mean_sym =
                                    Self::dot_rff(&self.theta_pair_sym, &prev_pair.phi_sym);
                                let cur_mean_pred =
                                    Self::dot_rff(&self.theta_pair_pred, &prev_pair.phi_anti);
                                let score_sym = prev_pair.sym_action - cur_mean_sym;
                                let score_pred = prev_pair.pred_action - cur_mean_pred;
                                for m in 0..NUM_RFF {
                                    self.theta_pair_sym[m] = (self.theta_pair_sym[m]
                                        + 0.5 * lr_a * adv * score_sym * prev_pair.phi_sym[m])
                                        .clamp(-4.0, 4.0);
                                    self.theta_pair_pred[m] = (self.theta_pair_pred[m]
                                        + 0.5 * lr_a * adv * score_pred * prev_pair.phi_anti[m])
                                        .clamp(-4.0, 4.0);
                                }
                            }

                            self.prev_pair_obs.insert(
                                (x, y, *sid, *sid_j),
                                PrevPairObs {
                                    phi_sym,
                                    phi_anti,
                                    sym_action,
                                    pred_action,
                                },
                            );
                        }
                    }

                    let pair_action = if pair_action_n > 0 {
                        pair_action_sum / (pair_action_n as f64)
                    } else {
                        0.0
                    };
                    self.prev_obs.insert(
                        (x, y, *sid),
                        PrevCellObs {
                            log_pop: cur_log,
                            value_est: v_curr,
                            rff_env: phi,
                            env_action,
                            pair_action,
                        },
                    );
                }
                if n_occ > 0 {
                    self.prev_cell_peer_log.insert((x, y), mean_peer_log);
                }
            }
        }

        let live_species = world.registry().len();
        if count == 0 {
            return RlMetrics {
                tick,
                total_biomass,
                live_species,
                ..RlMetrics::default()
            };
        }
        let d = count as f64;
        RlMetrics {
            tick,
            mean_reward: reward_sum / d,
            mean_mse: mse_sum / d,
            mean_r2: r2_sum / d,
            mean_predictive_info: pi_sum / d,
            mean_homeostatic_survival: surv_sum / d,
            total_biomass,
            live_species,
        }
    }
}

impl EnvironmentInteraction for RffActorCriticAdapter {
    fn evaluate_fitness(
        &self,
        species: SpeciesId,
        traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        out.clear();
        let dim = self.trait_dim;
        let mut env_x = [0.0_f64; MAX_TRAIT_DIM + ENV_FEATURE_DIM];
        let mut e = [0.0_f64; ENV_FEATURE_DIM];
        self.encoder
            .encode_effective_traits(traits, cell.trait_schema, &mut env_x[..dim]);
        UnlabeledStateEncoder::encode_env(cell, &mut e);
        env_x[dim..dim + ENV_FEATURE_DIM].copy_from_slice(&e);

        let mut phi = [0.0_f64; NUM_RFF];
        Self::compute_rff(
            &self.omega_env,
            &self.bias_env,
            &env_x[..self.env_input_dim],
            &mut phi,
        );

        let noise = self.config.exploration_std
            * deterministic_normal(self.config.seed, cell.tick, cell.x, cell.y, species.raw);
        let action = (Self::dot_rff(&self.theta_env, &phi) + noise).tanh();
        let raw_uptake = 0.14 + 0.14 * action;
        let avail_energy = cell.env.organic_matter.value() + cell.env.light * 12.0 + 1.0;
        let (net_rate, om_delta) =
            self.floor
                .cap_env_growth(raw_uptake, population_amount, avail_energy);
        out.net_per_capita_growth = net_rate;
        out.metabolic_flux.organic_matter_delta = om_delta;
    }
}

impl SpeciesInteraction for RffActorCriticAdapter {
    fn interact(&self, cell: &CellContext<'_>, out_effects: &mut Vec<SpeciesInteractionEffect>) {
        out_effects.clear();
        let n_pops = cell.populations.len();
        if n_pops == 0 {
            return;
        }
        out_effects.resize(n_pops, SpeciesInteractionEffect::default());

        let dim = self.trait_dim;
        let mut e = [0.0_f64; ENV_FEATURE_DIM];
        UnlabeledStateEncoder::encode_env(cell, &mut e);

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

            let mut pair_x_ij = [0.0_f64; 2 * MAX_TRAIT_DIM + ENV_FEATURE_DIM];
            let mut pair_x_ji = [0.0_f64; 2 * MAX_TRAIT_DIM + ENV_FEATURE_DIM];
            let mut phi_ij = [0.0_f64; NUM_RFF];
            let mut phi_ji = [0.0_f64; NUM_RFF];

            for i in 0..n_pops {
                if !valid[i] {
                    continue;
                }
                let amt_i = cached_amt[i];
                out_effects[i].population_delta -= 0.03 * amt_i * (amt_i / 100.0).min(2.0);

                for j in (i + 1)..n_pops {
                    if !valid[j] {
                        continue;
                    }
                    let amt_j = cached_amt[j];

                    pair_x_ij[..dim].copy_from_slice(&cached_z[i][..dim]);
                    pair_x_ij[dim..2 * dim].copy_from_slice(&cached_z[j][..dim]);
                    pair_x_ij[2 * dim..2 * dim + ENV_FEATURE_DIM].copy_from_slice(&e);

                    pair_x_ji[..dim].copy_from_slice(&cached_z[j][..dim]);
                    pair_x_ji[dim..2 * dim].copy_from_slice(&cached_z[i][..dim]);
                    pair_x_ji[2 * dim..2 * dim + ENV_FEATURE_DIM].copy_from_slice(&e);

                    Self::compute_rff(
                        &self.omega_pair,
                        &self.bias_pair,
                        &pair_x_ij[..self.pair_input_dim],
                        &mut phi_ij,
                    );
                    Self::compute_rff(
                        &self.omega_pair,
                        &self.bias_pair,
                        &pair_x_ji[..self.pair_input_dim],
                        &mut phi_ji,
                    );

                    let sym = 0.5
                        * (Self::dot_rff(&self.theta_pair_sym, &phi_ij)
                            + Self::dot_rff(&self.theta_pair_sym, &phi_ji));
                    let pred_ij = Self::dot_rff(&self.theta_pair_pred, &phi_ij)
                        - Self::dot_rff(&self.theta_pair_pred, &phi_ji);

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

                    if pred_ij > 0.02 {
                        let raw_cap = 0.08 * pred_ij.tanh() * amt_i * (amt_j / (amt_j + 15.0));
                        let (gain, loss, det) =
                            self.floor.cap_trophic_transfer(amt_i, amt_j, raw_cap);
                        out_effects[i].population_delta += gain;
                        out_effects[j].population_delta -= loss;
                        out_effects[j].organic_matter_delta += det;
                    } else if pred_ij < -0.02 {
                        let raw_cap = 0.08 * (-pred_ij).tanh() * amt_j * (amt_i / (amt_i + 15.0));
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
        let mut e = [0.0_f64; ENV_FEATURE_DIM];
        self.encoder
            .encode_effective_traits(focal_traits, cell.trait_schema, &mut zi[..dim]);
        UnlabeledStateEncoder::encode_env(cell, &mut e);

        let mut pair_x_ij = [0.0_f64; 2 * MAX_TRAIT_DIM + ENV_FEATURE_DIM];
        let mut pair_x_ji = [0.0_f64; 2 * MAX_TRAIT_DIM + ENV_FEATURE_DIM];
        let mut phi_ij = [0.0_f64; NUM_RFF];
        let mut phi_ji = [0.0_f64; NUM_RFF];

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

            pair_x_ij[..dim].copy_from_slice(&zi[..dim]);
            pair_x_ij[dim..2 * dim].copy_from_slice(&zj[..dim]);
            pair_x_ij[2 * dim..2 * dim + ENV_FEATURE_DIM].copy_from_slice(&e);

            pair_x_ji[..dim].copy_from_slice(&zj[..dim]);
            pair_x_ji[dim..2 * dim].copy_from_slice(&zi[..dim]);
            pair_x_ji[2 * dim..2 * dim + ENV_FEATURE_DIM].copy_from_slice(&e);

            Self::compute_rff(
                &self.omega_pair,
                &self.bias_pair,
                &pair_x_ij[..self.pair_input_dim],
                &mut phi_ij,
            );
            Self::compute_rff(
                &self.omega_pair,
                &self.bias_pair,
                &pair_x_ji[..self.pair_input_dim],
                &mut phi_ji,
            );

            let sym = 0.5
                * (Self::dot_rff(&self.theta_pair_sym, &phi_ij)
                    + Self::dot_rff(&self.theta_pair_sym, &phi_ji));
            let pred_ij = Self::dot_rff(&self.theta_pair_pred, &phi_ij)
                - Self::dot_rff(&self.theta_pair_pred, &phi_ji);

            let sym_rate = 0.045 * sym.tanh();
            let factor = (amt_i * amt_j) / (amt_i + amt_j + 20.0);
            if sym_rate < 0.0 {
                net_delta -= (-sym_rate) * factor;
            } else {
                net_delta += (sym_rate * 0.4 * factor).min(0.05 * amt_i);
            }

            if pred_ij > 0.02 {
                let raw_cap = 0.08 * pred_ij.tanh() * amt_i * (amt_j / (amt_j + 15.0));
                let (gain, _, _) = self.floor.cap_trophic_transfer(amt_i, amt_j, raw_cap);
                net_delta += gain;
            } else if pred_ij < -0.02 {
                let raw_cap = 0.08 * (-pred_ij).tanh() * amt_j * (amt_i / (amt_i + 15.0));
                let (_, loss, _) = self.floor.cap_trophic_transfer(amt_j, amt_i, raw_cap);
                net_delta -= loss;
            }
        }
        (net_delta / amt_i).clamp(-0.90, 2.0)
    }
}
