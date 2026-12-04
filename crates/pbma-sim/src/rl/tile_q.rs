//! CMAC Tile-Coded Q-Learning controller over unlabeled pairwise trait-geometry
//! invariants choosing discrete ecological interaction modes.

use std::collections::BTreeMap;

use pbma_core::World;
use pbma_core::model::{SpeciesId, TraitSchema, TraitVector};
use pbma_core::ports::{CellContext, SpeciesInteraction, SpeciesInteractionEffect};
use serde::{Deserialize, Serialize};

use crate::rl::predictor::{OnlineRlsPredictor, compute_reward, homeostatic_survival};
use crate::rl::{
    ENV_FEATURE_DIM, RlControllerConfig, RlMetrics, ThermodynamicFloor, UnlabeledStateEncoder,
    deterministic_uniform,
};

const NUM_TILINGS: usize = 8;
const BINS_PER_AXIS: usize = 6;
const TABLE_SIZE: usize = 2048;
const MAX_TRAIT_DIM: usize = 32;
const MAX_CELL_POPS: usize = 64;

/// Discrete ecological pairwise action selected by [`TileCodedQAdapter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EcologicalAction {
    /// Bounded mutualistic coexistence boost.
    Mutualism = 0,
    /// Asymmetric mass-conserving predation (`i` feeds on `j`).
    Predate = 1,
    /// Mutual niche competition.
    Compete = 2,
    /// Low-contact avoidance / minimal interaction.
    Avoid = 3,
    /// Zero direct interaction.
    Neutral = 4,
}

impl EcologicalAction {
    /// All five ecological actions in canonical index order.
    pub const ALL: [Self; 5] = [
        Self::Mutualism,
        Self::Predate,
        Self::Compete,
        Self::Avoid,
        Self::Neutral,
    ];
}

#[derive(Debug, Clone, Copy)]
struct PrevPairQObs {
    tiles: [usize; NUM_TILINGS],
    action: usize,
}

/// CMAC overlapping tile-coded Q-learning [`SpeciesInteraction`] adapter operating
/// over unlabeled pairwise geometric invariants:
/// 1. normalized trait distance $\|z_i - z_j\| / \sqrt{D}$,
/// 2. signed dot alignment $(z_i \cdot z_j) / D$,
/// 3. log biomass ratio $\ln((N_i + 1) / (N_j + 1)) / 4$,
/// 4. local normalized crowding $\tanh(\sum N_k / 120)$.
#[derive(Debug, Clone)]
pub struct TileCodedQAdapter {
    trait_dim: usize,
    q_table: Vec<[f64; 5]>,
    rls: OnlineRlsPredictor,
    prev_obs: BTreeMap<(u32, u32, SpeciesId), f64>,
    prev_pair_obs: BTreeMap<(u32, u32, SpeciesId, SpeciesId), PrevPairQObs>,
    prev_cell_peer_log: BTreeMap<(u32, u32), f64>,
    /// RL objective configuration.
    pub config: RlControllerConfig,
    /// Physical energy/mass conservation floor.
    pub floor: ThermodynamicFloor,
    encoder: UnlabeledStateEncoder,
}

impl TileCodedQAdapter {
    /// Creates a tile-coded Q-learning adapter sized for `schema` and `config`.
    #[must_use]
    pub fn new(schema: &TraitSchema, config: RlControllerConfig) -> Self {
        let encoder = UnlabeledStateEncoder::new(config.custom_only);
        let trait_dim = encoder.trait_dim(schema).clamp(1, MAX_TRAIT_DIM);
        Self {
            trait_dim,
            q_table: vec![[0.0; 5]; TABLE_SIZE],
            rls: OnlineRlsPredictor::new(
                trait_dim + ENV_FEATURE_DIM + 3,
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
    fn compute_invariants(
        &self,
        zi: &[f64],
        zj: &[f64],
        amt_i: f64,
        amt_j: f64,
        total_crowd: f64,
    ) -> [f64; 4] {
        let d = self.trait_dim.min(zi.len()).min(zj.len()).max(1);
        let mut dist_sq = 0.0;
        let mut dot = 0.0;
        for k in 0..d {
            let diff = zi[k] - zj[k];
            dist_sq += diff * diff;
            dot += zi[k] * zj[k];
        }
        let norm_dist = ((dist_sq / d as f64).sqrt()).clamp(0.0, 2.0);
        let signed_dot = (dot / d as f64).clamp(-1.0, 1.0);
        let log_ratio = (((amt_i + 1.0) / (amt_j + 1.0)).ln() / 4.0).clamp(-1.0, 1.0);
        let crowd_norm = (total_crowd / 120.0).tanh().clamp(0.0, 1.0);
        [
            norm_dist * 0.5,          // [0, 1]
            0.5 * (signed_dot + 1.0), // [0, 1]
            0.5 * (log_ratio + 1.0),  // [0, 1]
            crowd_norm,               // [0, 1]
        ]
    }

    #[inline]
    fn tile_indices(features: &[f64; 4]) -> [usize; NUM_TILINGS] {
        let mut out = [0usize; NUM_TILINGS];
        for (tiling, slot) in out.iter_mut().enumerate() {
            let offset = (tiling as f64) / (NUM_TILINGS as f64 * BINS_PER_AXIS as f64);
            let mut h: u64 =
                0x9E37_79B9_7F4A_7C15 ^ (tiling as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            for (axis, &f) in features.iter().enumerate() {
                let bin = ((f.clamp(0.0, 1.0) + offset) * (BINS_PER_AXIS as f64)) as u64;
                h ^= bin
                    .wrapping_add((axis as u64) * 31)
                    .wrapping_mul(0x94D0_49BB_1331_11EB);
                h = h.rotate_left(13);
            }
            *slot = (h as usize) % TABLE_SIZE;
        }
        out
    }

    #[inline]
    fn q_values(&self, tiles: &[usize; NUM_TILINGS]) -> [f64; 5] {
        let mut q = [0.0_f64; 5];
        for &idx in tiles {
            let entry = &self.q_table[idx];
            for (a, val) in entry.iter().enumerate() {
                q[a] += *val;
            }
        }
        let inv = 1.0 / NUM_TILINGS as f64;
        for val in &mut q {
            *val *= inv;
        }
        q
    }

    #[inline]
    fn select_action(
        &self,
        tiles: &[usize; NUM_TILINGS],
        tick: u64,
        x: u32,
        y: u32,
        salt: u64,
    ) -> EcologicalAction {
        let eps = self.config.exploration_std.clamp(0.0, 0.5);
        let u = deterministic_uniform(self.config.seed, tick, x, y, salt);
        if u < eps {
            let u2 = deterministic_uniform(self.config.seed ^ 0x5555_AAAA, tick, x, y, salt);
            let idx = ((u2 * 5.0) as usize).min(4);
            return EcologicalAction::ALL[idx];
        }
        let q = self.q_values(tiles);
        let mut best_idx = 0usize;
        let mut best_val = q[0];
        for (idx, &val) in q.iter().enumerate().skip(1) {
            if val > best_val {
                best_val = val;
                best_idx = idx;
            }
        }
        EcologicalAction::ALL[best_idx]
    }

    /// Resets per-episode trajectory buffers and the online RLS predictor while
    /// preserving the learned Q-table across training episodes.
    pub fn reset_episode(&mut self) {
        self.prev_obs.clear();
        self.prev_pair_obs.clear();
        self.prev_cell_peer_log.clear();
        self.rls = OnlineRlsPredictor::new(
            self.trait_dim + ENV_FEATURE_DIM + 3,
            2,
            self.config.rls_forgetting,
            self.config.rls_reg,
        );
    }

    /// Runs sequential between-tick TD(0) Q-learning updates using [`OnlineRlsPredictor`]
    /// and the configured [`RewardMode`](crate::rl::RewardMode).
    pub fn update_from_world(&mut self, world: &World, tick: u64) -> RlMetrics {
        self.update_from_world_with_learning(world, tick, true)
    }

    /// Runs sequential between-tick diagnostics over `world`, updating Q-table
    /// weights only when `learn` is `true`.
    pub fn update_from_world_with_learning(
        &mut self,
        world: &World,
        tick: u64,
        learn: bool,
    ) -> RlMetrics {
        let dim = self.trait_dim;
        let width = world.width();
        let height = world.height();

        let mut env_x = [0.0_f64; MAX_TRAIT_DIM + ENV_FEATURE_DIM + 3];
        let mut zi = [0.0_f64; MAX_TRAIT_DIM];
        let mut zj = [0.0_f64; MAX_TRAIT_DIM];

        let mut reward_sum = 0.0;
        let mut mse_sum = 0.0;
        let mut r2_sum = 0.0;
        let mut pi_sum = 0.0;
        let mut surv_sum = 0.0;
        let mut total_biomass = 0.0;
        let mut count = 0usize;

        let alpha = self.config.learning_rate.clamp(1e-4, 0.25) / (NUM_TILINGS as f64);
        let gamma = 0.90;

        for y in 0..height {
            for x in 0..width {
                let Ok(cell) = world.cell(x, y) else {
                    continue;
                };
                let mut total_crowd = 0.0;
                let mut mean_peer_log = 0.0;
                let mut n_occ = 0usize;
                for (_, pop) in &cell.populations {
                    let amt = pop.amount.value();
                    if amt > 0.0 {
                        total_crowd += amt;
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

                for (i, (sid, pop)) in cell.populations.iter().enumerate() {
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
                        &mut zi[..dim],
                    );
                    env_x[..dim].copy_from_slice(&zi[..dim]);

                    let cur_log = (amt + 1.0).ln();

                    let mut act_cost_sum = 0.0;
                    let mut pair_count = 0usize;
                    for (j, (sid_j, pop_j)) in cell.populations.iter().enumerate() {
                        if j == i || pop_j.amount.value() <= 0.0 {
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
                        let inv = self.compute_invariants(
                            &zi[..dim],
                            &zj[..dim],
                            amt,
                            pop_j.amount.value(),
                            total_crowd,
                        );
                        let tiles = Self::tile_indices(&inv);
                        let pair_salt = sid.raw ^ sid_j.raw.rotate_left(17);
                        let act = self.select_action(&tiles, tick, x, y, pair_salt);
                        act_cost_sum += match act {
                            EcologicalAction::Neutral | EcologicalAction::Avoid => 0.0,
                            _ => 0.25,
                        };
                        pair_count += 1;
                    }
                    let mean_act_cost = if pair_count > 0 {
                        act_cost_sum / (pair_count as f64)
                    } else {
                        0.0
                    };

                    let rew_opt = if let (Some(&prev_log_pop), Some(&prev_peer_log)) = (
                        self.prev_obs.get(&(x, y, *sid)),
                        self.prev_cell_peer_log.get(&(x, y)),
                    ) {
                        env_x[dim + ENV_FEATURE_DIM] = prev_log_pop / 5.0;
                        env_x[dim + ENV_FEATURE_DIM + 1] = prev_peer_log / 5.0;
                        env_x[dim + ENV_FEATURE_DIM + 2] = 1.0;
                        let target = [mean_peer_log - prev_peer_log, cur_log - prev_log_pop];
                        let stats = self
                            .rls
                            .update(&env_x[..dim + ENV_FEATURE_DIM + 3], &target);
                        let rew = compute_reward(
                            self.config.reward_mode,
                            &self.config,
                            stats,
                            amt,
                            mean_act_cost,
                        );

                        reward_sum += rew;
                        mse_sum += stats.mse;
                        r2_sum += stats.r2;
                        pi_sum += stats.predictive_info;
                        surv_sum += homeostatic_survival(amt, self.config.homeostatic_target_pop);
                        count += 1;
                        Some(rew)
                    } else {
                        None
                    };

                    if learn {
                        for (j, (sid_j, pop_j)) in cell.populations.iter().enumerate() {
                            if j == i || pop_j.amount.value() <= 0.0 {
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
                            let inv = self.compute_invariants(
                                &zi[..dim],
                                &zj[..dim],
                                amt,
                                pop_j.amount.value(),
                                total_crowd,
                            );
                            let tiles = Self::tile_indices(&inv);
                            let pair_salt = sid.raw ^ sid_j.raw.rotate_left(17);
                            let act = self.select_action(&tiles, tick, x, y, pair_salt);

                            if let (Some(rew), Some(prev_pair)) = (
                                rew_opt,
                                self.prev_pair_obs.get(&(x, y, *sid, *sid_j)).copied(),
                            ) {
                                let q_next = self.q_values(&tiles);
                                let max_q_next =
                                    q_next.into_iter().fold(f64::NEG_INFINITY, f64::max);
                                let q_prev = self.q_values(&prev_pair.tiles)[prev_pair.action];
                                let td = (rew + gamma * max_q_next - q_prev).clamp(-2.5, 2.5);
                                for &t_idx in &prev_pair.tiles {
                                    self.q_table[t_idx][prev_pair.action] =
                                        (self.q_table[t_idx][prev_pair.action] + alpha * td)
                                            .clamp(-10.0, 10.0);
                                }
                            }

                            self.prev_pair_obs.insert(
                                (x, y, *sid, *sid_j),
                                PrevPairQObs {
                                    tiles,
                                    action: act as usize,
                                },
                            );
                        }
                    }

                    self.prev_obs.insert((x, y, *sid), cur_log);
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

impl SpeciesInteraction for TileCodedQAdapter {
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
            let mut total_crowd = 0.0;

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
                    total_crowd += amt;
                }
            }

            for i in 0..n_pops {
                if !valid[i] {
                    continue;
                }
                let amt_i = cached_amt[i];
                let id_i = cell.populations[i].0;
                out_effects[i].population_delta -= 0.03 * amt_i * (amt_i / 100.0).min(2.0);

                for j in 0..n_pops {
                    if i == j || !valid[j] {
                        continue;
                    }
                    let amt_j = cached_amt[j];
                    let id_j = cell.populations[j].0;
                    let inv = self.compute_invariants(
                        &cached_z[i][..dim],
                        &cached_z[j][..dim],
                        amt_i,
                        amt_j,
                        total_crowd,
                    );
                    let tiles = Self::tile_indices(&inv);
                    let act = self.select_action(
                        &tiles,
                        cell.tick,
                        cell.x,
                        cell.y,
                        id_i.raw ^ id_j.raw.rotate_left(17),
                    );
                    let pair_scale = (amt_i * amt_j) / (amt_i + amt_j + 20.0);

                    match act {
                        EcologicalAction::Mutualism => {
                            let bonus = (0.025 * pair_scale).min(0.04 * amt_i);
                            out_effects[i].population_delta += bonus;
                        }
                        EcologicalAction::Predate => {
                            let raw_cap = 0.06 * amt_i * (amt_j / (amt_j + 15.0));
                            let (gain, loss, det) =
                                self.floor.cap_trophic_transfer(amt_i, amt_j, raw_cap);
                            out_effects[i].population_delta += gain;
                            out_effects[j].population_delta -= loss;
                            out_effects[j].organic_matter_delta += det;
                        }
                        EcologicalAction::Compete => {
                            let loss = 0.035 * pair_scale;
                            out_effects[i].population_delta -= loss;
                            out_effects[i].organic_matter_delta += 0.4 * loss;
                        }
                        EcologicalAction::Avoid => {
                            out_effects[i].population_delta -= 0.004 * amt_i;
                        }
                        EcologicalAction::Neutral => {}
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
        let Some((id_i, focal_pop)) = cell.populations.get(focal_idx) else {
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

        let total_crowd: f64 = cell.populations.iter().map(|(_, p)| p.amount.value()).sum();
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

            let inv_ij = self.compute_invariants(&zi[..dim], &zj[..dim], amt_i, amt_j, total_crowd);
            let act_ij = self.select_action(
                &Self::tile_indices(&inv_ij),
                cell.tick,
                cell.x,
                cell.y,
                id_i.raw ^ id_j.raw.rotate_left(17),
            );
            let inv_ji = self.compute_invariants(&zj[..dim], &zi[..dim], amt_j, amt_i, total_crowd);
            let act_ji = self.select_action(
                &Self::tile_indices(&inv_ji),
                cell.tick,
                cell.x,
                cell.y,
                id_j.raw ^ id_i.raw.rotate_left(17),
            );

            let pair_scale = (amt_i * amt_j) / (amt_i + amt_j + 20.0);
            match act_ij {
                EcologicalAction::Mutualism => net_delta += (0.025 * pair_scale).min(0.04 * amt_i),
                EcologicalAction::Predate => {
                    let raw_cap = 0.06 * amt_i * (amt_j / (amt_j + 15.0));
                    let (gain, _, _) = self.floor.cap_trophic_transfer(amt_i, amt_j, raw_cap);
                    net_delta += gain;
                }
                EcologicalAction::Compete => net_delta -= 0.035 * pair_scale,
                EcologicalAction::Avoid => net_delta -= 0.004 * amt_i,
                EcologicalAction::Neutral => {}
            }
            if matches!(act_ji, EcologicalAction::Predate) {
                let raw_cap = 0.06 * amt_j * (amt_i / (amt_i + 15.0));
                let (_, loss, _) = self.floor.cap_trophic_transfer(amt_j, amt_i, raw_cap);
                net_delta -= loss;
            }
        }
        (net_delta / amt_i).clamp(-0.90, 2.0)
    }
}
