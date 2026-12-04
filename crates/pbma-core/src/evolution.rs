//! Kernel-owned microevolution (Lande/Fisher selection, genetic & neutral drift,
//! standing variance dynamics, rare structural jumps) and macroevolution
//! (allopatric/disruptive speciation, microbial HGT, live lineage distribution
//! updates, centroid recentering, and extinct lineage pruning).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::World;
use crate::model::{
    CoreTrait, CustomTraitId, NeutralDrift, Population, PositiveF64, Species, SpeciesId, TraitKey,
    TraitVector,
};
use crate::phylogeny::{CompatibilityRegime, SpeciationCause};
use crate::ports::{CellContext, EnvironmentInteraction, FitnessEval, SpeciesInteraction};

/// Method used to estimate local trait fitness gradients during microevolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GradientEstimator {
    /// Deterministic axis-aligned central finite differences (`2 * D` evaluations).
    #[default]
    CentralFiniteDiff,
    /// Simultaneous Perturbation Stochastic Approximation (Spall 1992; 2 antithetic
    /// Rademacher evaluations independent of trait dimension `D`).
    SpsaPerturbation,
}

/// Configuration controlling kernel-owned microevolution and macroevolution.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EvolutionConfig {
    /// Master toggle for microevolution and macroevolution (`true` by default).
    pub enabled: bool,
    /// Master seed for deterministic per-cell RNG streams.
    pub seed: u64,
    /// Ecological population integration timescale $\Delta t_{\mathrm{eco}}$.
    pub dt_eco: f64,
    /// Evolutionary selection and drift timescale $\Delta t_{\mathrm{evo}}$.
    pub dt_evo: f64,
    /// Run microevolution every `microevolution_stride` ticks (`1` = every tick).
    pub microevolution_stride: u64,
    /// Local biomass threshold below which demes are pruned to zero.
    pub extinction_floor: f64,
    /// Whether `SpeciesInteraction::evaluate_focal_rate` is included in selection gradients.
    pub include_species_interaction_gradient: bool,
    /// Rate at which each live species' global centroid recenters toward its global mean.
    pub centroid_recenter_rate: f64,
    /// Fitness gradient estimator (`CentralFiniteDiff` or `SpsaPerturbation`).
    pub gradient_estimator: GradientEstimator,
    /// Lande/Fisher selection response multiplier.
    pub selection_rate: f64,
    /// Per-tick mutational replenishment of standing variance (relative to `scale^2`).
    pub mutation_variance_rate: f64,
    /// Stabilizing selection erosion rate on standing variance.
    pub variance_erosion_rate: f64,
    /// Strength of random genetic drift ($\propto 1 / \sqrt{N}$).
    pub drift_strength: f64,
    /// Per-tick drift step on the four neutral loci.
    pub neutral_mutation_rate: f64,
    /// Probability per cell-species-tick of a rare structural pathway jump.
    pub trait_jump_probability: f64,
    /// Relative magnitude (`fraction of trait scale`) of a structural jump.
    pub trait_jump_magnitude: f64,
    /// Normalized trait + neutral divergence threshold triggering allopatric speciation.
    pub speciation_threshold: f64,
    /// Normalized standing variance threshold triggering disruptive speciation.
    pub disruptive_variance_threshold: f64,
    /// Minimum local deme biomass required to bud a daughter species.
    pub min_speciation_biomass: f64,
    /// Fraction of local deme biomass transferred to the daughter species on split.
    pub speciation_split_fraction: f64,
    /// Probability of microbial horizontal gene transfer between co-occurring compatible lineages.
    pub hgt_probability: f64,
    /// Fraction of donor trait offset transferred during an HGT event.
    pub hgt_transfer_fraction: f64,
    /// Maximum divergence distance for [`CompatibilityRegime::Hybridizable`].
    pub hybridization_threshold: f64,
    /// Maximum divergence distance for [`CompatibilityRegime::HorizontalGeneTransfer`].
    pub hgt_threshold: f64,
    /// Maximum number of simultaneously living species (ecological niche-packing cap).
    pub max_live_species: usize,
}

impl EvolutionConfig {
    /// Balanced default configuration enabling microevolution, speciation, and HGT.
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            enabled: true,
            seed: 42,
            dt_eco: 1.0,
            dt_evo: 1.0,
            microevolution_stride: 1,
            extinction_floor: 1e-4,
            include_species_interaction_gradient: true,
            centroid_recenter_rate: 0.05,
            gradient_estimator: GradientEstimator::CentralFiniteDiff,
            selection_rate: 0.30,
            mutation_variance_rate: 0.0025,
            variance_erosion_rate: 0.025,
            drift_strength: 0.015,
            neutral_mutation_rate: 0.006,
            trait_jump_probability: 0.0025,
            trait_jump_magnitude: 0.18,
            speciation_threshold: 0.85,
            disruptive_variance_threshold: 0.35,
            min_speciation_biomass: 2.0,
            speciation_split_fraction: 0.35,
            hgt_probability: 0.012,
            hgt_transfer_fraction: 0.12,
            hybridization_threshold: 0.50,
            hgt_threshold: 1.35,
            max_live_species: 48,
        }
    }

    /// Configuration with evolution disabled (useful for pure ecological/physics baselines).
    #[must_use]
    pub const fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::standard()
        }
    }
}

impl Default for EvolutionConfig {
    fn default() -> Self {
        Self::standard()
    }
}

/// Deterministic stack-allocated SplitMix64 generator keyed by cell & species.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CellRng {
    state: u64,
}

impl CellRng {
    #[inline]
    pub(crate) fn seeded(seed: u64, tick: u64, x: u32, y: u32, species_raw: u64) -> Self {
        let mut s = seed ^ tick.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        s ^= (u64::from(x) << 32 | u64::from(y)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        s ^= species_raw.wrapping_mul(0x94D0_49BB_1331_11EB);
        let mut rng = Self { state: s };
        let _ = rng.next_u64();
        rng
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub(crate) fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / (1u64 << 53) as f64)
    }

    /// Approximate zero-mean unit-variance perturbation in `[-sqrt(2), +sqrt(2)]`.
    #[inline]
    pub(crate) fn next_centered(&mut self) -> f64 {
        let u1 = self.next_f64();
        let u2 = self.next_f64();
        (u1 + u2 - 1.0) * std::f64::consts::SQRT_2
    }
}

/// Scratch buffers reused per chunk so microevolution makes zero heap allocations.
pub(crate) struct MicroEvolutionScratch {
    pub(crate) perturbed: TraitVector,
    pub(crate) perturbed_minus: TraitVector,
    pub(crate) eval_plus: FitnessEval,
    pub(crate) eval_minus: FitnessEval,
    pub(crate) spsa_core_plus: [f64; 13],
    pub(crate) spsa_core_minus: [f64; 13],
    pub(crate) spsa_custom_plus: Vec<f64>,
    pub(crate) spsa_custom_minus: Vec<f64>,
}

impl MicroEvolutionScratch {
    pub(crate) fn new() -> Self {
        Self {
            perturbed: TraitVector::default(),
            perturbed_minus: TraitVector::default(),
            eval_plus: FitnessEval::default(),
            eval_minus: FitnessEval::default(),
            spsa_core_plus: [0.0; 13],
            spsa_core_minus: [0.0; 13],
            spsa_custom_plus: Vec::new(),
            spsa_custom_minus: Vec::new(),
        }
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn eval_total_fitness(
    species: SpeciesId,
    focal_idx: usize,
    traits: &TraitVector,
    n: f64,
    cell: &CellContext<'_>,
    env_interaction: &dyn EnvironmentInteraction,
    species_interaction: &dyn SpeciesInteraction,
    include_species_grad: bool,
    eval_out: &mut FitnessEval,
) -> f64 {
    eval_out.clear();
    env_interaction.evaluate_fitness(species, traits, n, cell, eval_out);
    let sp_rate = if include_species_grad {
        species_interaction.evaluate_focal_rate(focal_idx, traits, cell)
    } else {
        0.0
    };
    eval_out.net_per_capita_growth + sp_rate
}

#[inline]
fn update_trait_variance(
    var: f64,
    curv: f64,
    scale: f64,
    dt_evo: f64,
    gen_rate: f64,
    config: &EvolutionConfig,
) -> f64 {
    // Fitness curvature `curv = d2r / dz_k2` already incorporates `M^-1/4` from
    // `net_per_capita_growth`, so selection-driven variance change scales with `dt_evo`
    // while per-generation mutational replenishment scales with `gen_rate = nu_gen(M) * dt_evo`
    // to preserve mass-invariant mutation-selection balance.
    let curv_scaled = (curv * scale * scale).clamp(-2.0, 2.0);
    let var_change = if curv_scaled > 0.0 {
        var * (0.04 * curv_scaled * dt_evo)
    } else {
        -var * (config.variance_erosion_rate * (-curv_scaled).min(1.0) * dt_evo)
    };
    let mut_input = config.mutation_variance_rate * scale * scale * gen_rate;
    let min_var = 1e-6 * scale * scale;
    let max_var = 0.55 * scale * scale;
    (var + var_change + mut_input).clamp(min_var, max_var)
}

/// Evaluates one cell-species deme's Lande/Fisher selection gradient, genetic &
/// neutral drift, standing variance dynamics, and rare structural jumps.
///
/// Reads only `front` state via `cell` and mutates only `out_pop` (back buffer).
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_cell_microevolution(
    species: SpeciesId,
    focal_idx: usize,
    centroid: &TraitVector,
    front_pop: &Population,
    effective_traits: &TraitVector,
    baseline_fitness: f64,
    cell: &CellContext<'_>,
    env_interaction: &dyn EnvironmentInteraction,
    species_interaction: &dyn SpeciesInteraction,
    config: &EvolutionConfig,
    scratch: &mut MicroEvolutionScratch,
    out_pop: &mut Population,
) {
    let n = front_pop.amount.value();
    if n <= 0.0 || !config.enabled {
        return;
    }

    // Net growth rate `r` already incorporates MTE mass-specific scaling (`M^-1/4`),
    // so directional selection and curvature scale by `dt_evo` directly (avoiding `M^-1/2`),
    // whereas per-generation mutation, genetic drift, and structural jump rates scale by
    // `allometric_generation_rate()`.
    let dt_evo = config.dt_evo.max(0.0);
    let gen_mult = effective_traits.allometric_generation_rate();
    let gen_rate = gen_mult * dt_evo;
    let drift_inv_sqrt_n = config.drift_strength * gen_mult.sqrt() / n.max(1.0).sqrt();
    let mut rng = CellRng::seeded(config.seed, cell.tick, cell.x, cell.y, species.raw);
    let custom_len = cell.trait_schema.custom_len();

    scratch.perturbed.copy_from(effective_traits);

    match config.gradient_estimator {
        GradientEstimator::CentralFiniteDiff => {
            // 1a. Core traits via exact central finite differences.
            for t in CoreTrait::ALL {
                let def = cell.trait_schema.get_core(t);
                let scale = def.distance_scale.max(1e-6);
                let var = front_pop.trait_variance.core.get(t).max(0.0);
                let base_val = effective_traits.core.get(t);
                let eps = 0.01 * scale;

                let (grad, curv) = if var > 1e-12 {
                    let plus_val = (base_val + eps).clamp(def.min_value, def.max_value);
                    let minus_val = (base_val - eps).clamp(def.min_value, def.max_value);
                    let span = plus_val - minus_val;
                    if span > 1e-12 {
                        scratch.perturbed.core.set(t, plus_val);
                        let w_p = eval_total_fitness(
                            species,
                            focal_idx,
                            &scratch.perturbed,
                            n,
                            cell,
                            env_interaction,
                            species_interaction,
                            config.include_species_interaction_gradient,
                            &mut scratch.eval_plus,
                        );

                        scratch.perturbed.core.set(t, minus_val);
                        let w_m = eval_total_fitness(
                            species,
                            focal_idx,
                            &scratch.perturbed,
                            n,
                            cell,
                            env_interaction,
                            species_interaction,
                            config.include_species_interaction_gradient,
                            &mut scratch.eval_minus,
                        );

                        scratch.perturbed.core.set(t, base_val);

                        let g = (w_p - w_m) / span;
                        let symmetric =
                            ((plus_val - base_val) - (base_val - minus_val)).abs() <= 1e-12;
                        let c = if symmetric {
                            let half_eps = 0.5 * span;
                            (w_p + w_m - 2.0 * baseline_fitness) / (half_eps * half_eps)
                        } else {
                            0.0
                        };
                        (g, c)
                    } else {
                        (0.0, 0.0)
                    }
                } else {
                    (0.0, 0.0)
                };

                let delta_sel = (config.selection_rate * var * grad * dt_evo)
                    .clamp(-0.25 * scale, 0.25 * scale);
                let delta_drift = drift_inv_sqrt_n * var.sqrt() * rng.next_centered();

                let next_eff =
                    (base_val + delta_sel + delta_drift).clamp(def.min_value, def.max_value);
                out_pop
                    .trait_mean_offset
                    .core
                    .set(t, next_eff - centroid.core.get(t));

                out_pop.trait_variance.core.set(
                    t,
                    update_trait_variance(var, curv, scale, dt_evo, gen_rate, config),
                );
            }

            // 1b. Custom traits via exact central finite differences (zero alloc).
            if custom_len > 0 {
                out_pop.trait_mean_offset.custom.resize(custom_len, 0.0);
                out_pop.trait_variance.custom.resize(custom_len, 0.0);
                for i in 0..custom_len {
                    let key = TraitKey::Custom(CustomTraitId(i as u16));
                    let Ok(def) = cell.trait_schema.get(key) else {
                        continue;
                    };
                    let scale = def.distance_scale.max(1e-6);
                    let var = front_pop
                        .trait_variance
                        .custom
                        .get(i)
                        .copied()
                        .unwrap_or(0.0)
                        .max(0.0);
                    let base_val = effective_traits
                        .custom
                        .get(i)
                        .copied()
                        .unwrap_or(def.default_value);
                    let eps = 0.01 * scale;

                    let (grad, curv) = if var > 1e-12 {
                        let plus_val = (base_val + eps).clamp(def.min_value, def.max_value);
                        let minus_val = (base_val - eps).clamp(def.min_value, def.max_value);
                        let span = plus_val - minus_val;
                        if span > 1e-12 {
                            scratch.perturbed.set(key, plus_val);
                            let w_p = eval_total_fitness(
                                species,
                                focal_idx,
                                &scratch.perturbed,
                                n,
                                cell,
                                env_interaction,
                                species_interaction,
                                config.include_species_interaction_gradient,
                                &mut scratch.eval_plus,
                            );
                            scratch.perturbed.set(key, minus_val);
                            let w_m = eval_total_fitness(
                                species,
                                focal_idx,
                                &scratch.perturbed,
                                n,
                                cell,
                                env_interaction,
                                species_interaction,
                                config.include_species_interaction_gradient,
                                &mut scratch.eval_minus,
                            );
                            scratch.perturbed.set(key, base_val);
                            let g = (w_p - w_m) / span;
                            let symmetric =
                                ((plus_val - base_val) - (base_val - minus_val)).abs() <= 1e-12;
                            let c = if symmetric {
                                let half_eps = 0.5 * span;
                                (w_p + w_m - 2.0 * baseline_fitness) / (half_eps * half_eps)
                            } else {
                                0.0
                            };
                            (g, c)
                        } else {
                            (0.0, 0.0)
                        }
                    } else {
                        (0.0, 0.0)
                    };

                    let delta_sel = (config.selection_rate * var * grad * dt_evo)
                        .clamp(-0.25 * scale, 0.25 * scale);
                    let delta_drift = drift_inv_sqrt_n * var.sqrt() * rng.next_centered();
                    let centroid_val = centroid.custom.get(i).copied().unwrap_or(def.default_value);
                    let next_eff =
                        (base_val + delta_sel + delta_drift).clamp(def.min_value, def.max_value);
                    out_pop.trait_mean_offset.custom[i] = next_eff - centroid_val;

                    out_pop.trait_variance.custom[i] =
                        update_trait_variance(var, curv, scale, dt_evo, gen_rate, config);
                }
            }
        }
        GradientEstimator::SpsaPerturbation => {
            // 1. Sample deterministic Rademacher (+/-1) perturbation vector across all active traits.
            scratch.perturbed_minus.copy_from(effective_traits);
            scratch.spsa_custom_plus.resize(custom_len, 0.0);
            scratch.spsa_custom_minus.resize(custom_len, 0.0);

            let mut active_dims = 0usize;
            for (idx, t) in CoreTrait::ALL.into_iter().enumerate() {
                let def = cell.trait_schema.get_core(t);
                let scale = def.distance_scale.max(1e-6);
                let var = front_pop.trait_variance.core.get(t).max(0.0);
                let base_val = effective_traits.core.get(t);
                if var > 1e-12 {
                    let sign = if rng.next_f64() < 0.5 { -1.0 } else { 1.0 };
                    let eps = 0.01 * scale * sign;
                    let p_val = (base_val + eps).clamp(def.min_value, def.max_value);
                    let m_val = (base_val - eps).clamp(def.min_value, def.max_value);
                    scratch.spsa_core_plus[idx] = p_val;
                    scratch.spsa_core_minus[idx] = m_val;
                    scratch.perturbed.core.set(t, p_val);
                    scratch.perturbed_minus.core.set(t, m_val);
                    if (p_val - m_val).abs() > 1e-12 {
                        active_dims += 1;
                    }
                } else {
                    scratch.spsa_core_plus[idx] = base_val;
                    scratch.spsa_core_minus[idx] = base_val;
                }
            }

            for i in 0..custom_len {
                let key = TraitKey::Custom(CustomTraitId(i as u16));
                let Ok(def) = cell.trait_schema.get(key) else {
                    continue;
                };
                let scale = def.distance_scale.max(1e-6);
                let var = front_pop
                    .trait_variance
                    .custom
                    .get(i)
                    .copied()
                    .unwrap_or(0.0)
                    .max(0.0);
                let base_val = effective_traits
                    .custom
                    .get(i)
                    .copied()
                    .unwrap_or(def.default_value);
                if var > 1e-12 {
                    let sign = if rng.next_f64() < 0.5 { -1.0 } else { 1.0 };
                    let eps = 0.01 * scale * sign;
                    let p_val = (base_val + eps).clamp(def.min_value, def.max_value);
                    let m_val = (base_val - eps).clamp(def.min_value, def.max_value);
                    scratch.spsa_custom_plus[i] = p_val;
                    scratch.spsa_custom_minus[i] = m_val;
                    scratch.perturbed.set(key, p_val);
                    scratch.perturbed_minus.set(key, m_val);
                    if (p_val - m_val).abs() > 1e-12 {
                        active_dims += 1;
                    }
                } else {
                    scratch.spsa_custom_plus[i] = base_val;
                    scratch.spsa_custom_minus[i] = base_val;
                }
            }

            // 2. Evaluate exactly 2 perturbed points (+delta, -delta) and combine with baseline.
            let (w_p, w_m) = if active_dims > 0 {
                let wp = eval_total_fitness(
                    species,
                    focal_idx,
                    &scratch.perturbed,
                    n,
                    cell,
                    env_interaction,
                    species_interaction,
                    config.include_species_interaction_gradient,
                    &mut scratch.eval_plus,
                );
                let wm = eval_total_fitness(
                    species,
                    focal_idx,
                    &scratch.perturbed_minus,
                    n,
                    cell,
                    env_interaction,
                    species_interaction,
                    config.include_species_interaction_gradient,
                    &mut scratch.eval_minus,
                );
                (wp, wm)
            } else {
                (baseline_fitness, baseline_fitness)
            };

            let dw = w_p - w_m;
            let curv_num = w_p + w_m - 2.0 * baseline_fitness;
            let dim_denom = active_dims.max(1) as f64;

            // Note: 2-point SPSA yields a single scalar second-difference `curv_num` across
            // all `active_dims`, estimating the scale-normalized mean curvature (Tr(H)/D)
            // rather than per-axis diagonal Hessian entries. Use `CentralFiniteDiff` when
            // exact per-axis disruptive curvature is required.
            for (idx, t) in CoreTrait::ALL.into_iter().enumerate() {
                let def = cell.trait_schema.get_core(t);
                let scale = def.distance_scale.max(1e-6);
                let var = front_pop.trait_variance.core.get(t).max(0.0);
                let base_val = effective_traits.core.get(t);
                let span = scratch.spsa_core_plus[idx] - scratch.spsa_core_minus[idx];
                let (grad, curv) = if var > 1e-12 && span.abs() > 1e-12 {
                    let eps_mag = 0.01 * scale;
                    (dw / span, curv_num / (eps_mag * eps_mag * dim_denom))
                } else {
                    (0.0, 0.0)
                };

                let delta_sel = (config.selection_rate * var * grad * dt_evo)
                    .clamp(-0.25 * scale, 0.25 * scale);
                let delta_drift = drift_inv_sqrt_n * var.sqrt() * rng.next_centered();
                let next_eff =
                    (base_val + delta_sel + delta_drift).clamp(def.min_value, def.max_value);
                out_pop
                    .trait_mean_offset
                    .core
                    .set(t, next_eff - centroid.core.get(t));

                out_pop.trait_variance.core.set(
                    t,
                    update_trait_variance(var, curv, scale, dt_evo, gen_rate, config),
                );
            }

            if custom_len > 0 {
                out_pop.trait_mean_offset.custom.resize(custom_len, 0.0);
                out_pop.trait_variance.custom.resize(custom_len, 0.0);
                for i in 0..custom_len {
                    let key = TraitKey::Custom(CustomTraitId(i as u16));
                    let Ok(def) = cell.trait_schema.get(key) else {
                        continue;
                    };
                    let scale = def.distance_scale.max(1e-6);
                    let var = front_pop
                        .trait_variance
                        .custom
                        .get(i)
                        .copied()
                        .unwrap_or(0.0)
                        .max(0.0);
                    let base_val = effective_traits
                        .custom
                        .get(i)
                        .copied()
                        .unwrap_or(def.default_value);
                    let span = scratch.spsa_custom_plus[i] - scratch.spsa_custom_minus[i];
                    let (grad, curv) = if var > 1e-12 && span.abs() > 1e-12 {
                        let eps_mag = 0.01 * scale;
                        (dw / span, curv_num / (eps_mag * eps_mag * dim_denom))
                    } else {
                        (0.0, 0.0)
                    };
                    let delta_sel = (config.selection_rate * var * grad * dt_evo)
                        .clamp(-0.25 * scale, 0.25 * scale);
                    let delta_drift = drift_inv_sqrt_n * var.sqrt() * rng.next_centered();
                    let centroid_val = centroid.custom.get(i).copied().unwrap_or(def.default_value);
                    let next_eff =
                        (base_val + delta_sel + delta_drift).clamp(def.min_value, def.max_value);
                    out_pop.trait_mean_offset.custom[i] = next_eff - centroid_val;

                    out_pop.trait_variance.custom[i] =
                        update_trait_variance(var, curv, scale, dt_evo, gen_rate, config);
                }
            }
        }
    }

    // 3. Neutral genetic drift across the 4 neutral loci (per-generation scaling).
    let neutral_step = (config.neutral_mutation_rate + drift_inv_sqrt_n) * gen_rate;
    out_pop.neutral_drift = NeutralDrift {
        locus_a: front_pop.neutral_drift.locus_a + neutral_step * rng.next_centered(),
        locus_b: front_pop.neutral_drift.locus_b + neutral_step * rng.next_centered(),
        locus_c: front_pop.neutral_drift.locus_c + neutral_step * rng.next_centered(),
        locus_d: front_pop.neutral_drift.locus_d + neutral_step * rng.next_centered(),
    };

    // 4. Rare structural innovation jump mutation using CoreTrait::is_structural_pathway.
    if config.trait_jump_probability > 0.0
        && rng.next_f64() < (config.trait_jump_probability * gen_rate).clamp(0.0, 0.5)
    {
        let jumpable_count = CoreTrait::ALL
            .iter()
            .filter(|t| t.is_structural_pathway())
            .count();
        if jumpable_count > 0 {
            let target_idx = ((rng.next_f64() * jumpable_count as f64) as usize) % jumpable_count;
            if let Some(pick) = CoreTrait::ALL
                .into_iter()
                .filter(|t| t.is_structural_pathway())
                .nth(target_idx)
            {
                let def = cell.trait_schema.get_core(pick);
                let scale = def.distance_scale.max(1e-6);
                let sign = if rng.next_f64() < 0.5 { -1.0 } else { 1.0 };
                let cur_eff = centroid.core.get(pick) + out_pop.trait_mean_offset.core.get(pick);
                let jumped = (cur_eff + sign * config.trait_jump_magnitude * scale)
                    .clamp(def.min_value, def.max_value);
                out_pop
                    .trait_mean_offset
                    .core
                    .set(pick, jumped - centroid.core.get(pick));
                let cur_var = out_pop.trait_variance.core.get(pick);
                out_pop.trait_variance.core.set(
                    pick,
                    (cur_var + 0.02 * scale * scale).min(0.55 * scale * scale),
                );
            }
        }
    }
}

struct LiveSpeciesAccumulator {
    id: SpeciesId,
    total_biomass: f64,
    weighted_mean: TraitVector,
    weighted_var_within: TraitVector,
    weighted_neutral: NeutralDrift,
    total_variance: TraitVector,
}

impl LiveSpeciesAccumulator {
    fn new(id: SpeciesId, custom_len: usize) -> Self {
        Self {
            id,
            total_biomass: 0.0,
            weighted_mean: TraitVector::zeroed(custom_len),
            weighted_var_within: TraitVector::zeroed(custom_len),
            weighted_neutral: NeutralDrift::ZERO,
            total_variance: TraitVector::zeroed(custom_len),
        }
    }
}

/// Runs post-swap macroevolution in canonical `(y, x, species_id)` order:
/// 1. Allopatric / disruptive speciation splits into `SpeciesRegistry` & `PhylogeneticTree`.
/// 2. Microbial horizontal gene transfer (HGT) between compatible co-occurring demes.
/// 3. Extinction pruning updating `PhylogeneticTree::mark_extinct` and `SpeciesRegistry`.
/// 4. Global biomass-weighted trait mean/variance updates on `PhylogeneticTree` and
///    gentle `centroid_recenter_rate` recentering on live `Species`.
pub(crate) fn step_macroevolution(tick: u64, world: &mut World, config: &EvolutionConfig) {
    if !config.enabled {
        return;
    }

    let width = world.width() as usize;
    let height = world.height() as usize;

    // Ensure any manually-inserted species exist in the phylogenetic tree.
    let missing_roots: Vec<(SpeciesId, String, TraitVector, u64)> = world
        .registry
        .iter()
        .filter(|(id, _)| !world.phylogeny.contains(*id))
        .map(|(id, sp)| (id, sp.name.clone(), sp.traits.clone(), sp.spawn_tick))
        .collect();
    for (id, name, traits, spawn_tick) in missing_roots {
        let _ = world
            .phylogeny
            .register_root(id, name, spawn_tick, traits, NeutralDrift::ZERO);
    }

    // 1. Speciation scan in canonical row-major (y, x) and ascending SpeciesId order.
    let split_frac = config.speciation_split_fraction.clamp(0.05, 0.85);
    let custom_len = world.trait_schema.custom_len();
    let mut candidate_ids = Vec::new();
    let mut spawned_this_tick: Vec<(SpeciesId, SpeciesId, TraitVector, NeutralDrift)> = Vec::new();
    let mut effective_scratch = TraitVector::zeroed(custom_len);

    for y in 0..height {
        for x in 0..width {
            candidate_ids.clear();
            if let Some(cell) = world.grid().get(x, y) {
                for (id, _) in &cell.populations {
                    candidate_ids.push(*id);
                }
            }
            for &parent_id in &candidate_ids {
                let trigger = {
                    let Some(pop_ref) = world
                        .grid()
                        .get(x, y)
                        .and_then(|c| c.populations.iter().find(|(id, _)| *id == parent_id))
                        .map(|(_, p)| p)
                    else {
                        continue;
                    };
                    if pop_ref.amount.value() < config.min_speciation_biomass {
                        continue;
                    }
                    let Ok(parent_def) = world.registry.get(parent_id) else {
                        continue;
                    };
                    parent_def.traits.add_offset_into(
                        &pop_ref.trait_mean_offset,
                        &world.trait_schema,
                        &mut effective_scratch,
                    );
                    let parent_neutral = world
                        .phylogeny
                        .get(parent_id)
                        .map_or(NeutralDrift::ZERO, |n| n.centroid_neutral);

                    let pheno_dist = effective_scratch
                        .weighted_distance(&parent_def.traits, &world.trait_schema);
                    let neutral_dist = pop_ref.neutral_drift.distance(&parent_neutral);
                    let total_dist = pheno_dist + 0.5 * neutral_dist;

                    let mut max_var_ratio = 0.0_f64;
                    let mut disruptive_trait = TraitKey::Core(CoreTrait::OptimalTemperatureK);
                    for t in CoreTrait::ALL {
                        let s = world.trait_schema.get_core(t).distance_scale.max(1e-6);
                        let ratio = pop_ref.trait_variance.core.get(t) / (s * s);
                        if ratio > max_var_ratio {
                            max_var_ratio = ratio;
                            disruptive_trait = TraitKey::Core(t);
                        }
                    }
                    for i in 0..custom_len {
                        let key = TraitKey::Custom(CustomTraitId(i as u16));
                        if let Ok(def) = world.trait_schema.get(key) {
                            let s = def.distance_scale.max(1e-6);
                            let v = pop_ref.trait_variance.custom.get(i).copied().unwrap_or(0.0);
                            let ratio = v / (s * s);
                            if ratio > max_var_ratio {
                                max_var_ratio = ratio;
                                disruptive_trait = key;
                            }
                        }
                    }

                    let cause = if total_dist >= config.speciation_threshold {
                        Some(SpeciationCause::AllopatricDrift)
                    } else if max_var_ratio >= config.disruptive_variance_threshold {
                        Some(SpeciationCause::DisruptiveSelection)
                    } else {
                        None
                    };

                    cause.map(|c| (c, disruptive_trait, pop_ref.clone()))
                };

                let Some((cause, disruptive_trait, pop_snapshot)) = trigger else {
                    continue;
                };
                let Ok(parent_def) = world.registry.get(parent_id) else {
                    continue;
                };

                // Build daughter centroid and split variance symmetrically on disruptive split.
                let mut daughter_centroid = effective_scratch.clone();
                let mut daughter_var = pop_snapshot.trait_variance.clone();
                let disj_scale = world
                    .trait_schema
                    .get(disruptive_trait)
                    .map_or(1.0, |d| d.distance_scale.max(1e-6));
                let max_post_split_var =
                    0.5 * config.disruptive_variance_threshold * disj_scale * disj_scale;
                if cause == SpeciationCause::DisruptiveSelection
                    && let Ok(def) = world.trait_schema.get(disruptive_trait)
                {
                    let cur_var = pop_snapshot.trait_variance.get(disruptive_trait).max(0.0);
                    let sd = cur_var.sqrt();
                    let shifted = (daughter_centroid.get(disruptive_trait) + 0.65 * sd)
                        .clamp(def.min_value, def.max_value);
                    daughter_centroid.set(disruptive_trait, shifted);
                    let reduced = (cur_var * 0.45)
                        .min(max_post_split_var)
                        .max(1e-6 * disj_scale * disj_scale);
                    daughter_var.set(disruptive_trait, reduced);
                }

                // Deduplicate parallel sibling speciation across cells in the same tick.
                let existing_sibling =
                    spawned_this_tick
                        .iter()
                        .find(|(p, _, c_traits, c_neutral)| {
                            *p == parent_id
                                && daughter_centroid
                                    .weighted_distance(c_traits, &world.trait_schema)
                                    + 0.5 * pop_snapshot.neutral_drift.distance(c_neutral)
                                    < 0.45 * config.speciation_threshold
                        });

                let (child_id, child_offset) =
                    if let Some((_, sib_id, sib_centroid, _)) = existing_sibling {
                        let mut off = TraitVector::zeroed(custom_len);
                        for t in CoreTrait::ALL {
                            off.core
                                .set(t, effective_scratch.core.get(t) - sib_centroid.core.get(t));
                        }
                        for (i, slot) in off.custom.iter_mut().enumerate() {
                            let ev = effective_scratch.custom.get(i).copied().unwrap_or(0.0);
                            let sv = sib_centroid.custom.get(i).copied().unwrap_or(0.0);
                            *slot = ev - sv;
                        }
                        (*sib_id, off)
                    } else {
                        if world.registry.len() >= config.max_live_species {
                            continue;
                        }
                        let seq = world.phylogeny.next_sequence_id();
                        let parent_prefix = parent_def
                            .name
                            .split('_')
                            .next()
                            .unwrap_or(&parent_def.name);
                        let child_name = format!("{parent_prefix}_s{seq}");
                        let split_div = world.phylogeny.get(parent_id).map_or_else(
                            || {
                                parent_def
                                    .traits
                                    .weighted_distance(&daughter_centroid, &world.trait_schema)
                            },
                            |pnode| {
                                pnode
                                    .current_traits
                                    .weighted_distance(&daughter_centroid, &world.trait_schema)
                            },
                        );
                        let child_species = Species::variant(
                            child_name.clone(),
                            daughter_centroid.clone(),
                            parent_id,
                            tick,
                        );
                        let Ok(new_id) = world.registry.insert(child_species) else {
                            continue;
                        };
                        if world
                            .phylogeny
                            .register_branch(
                                new_id,
                                child_name,
                                parent_id,
                                tick,
                                cause,
                                daughter_centroid.clone(),
                                pop_snapshot.neutral_drift,
                            )
                            .is_err()
                        {
                            world.registry.remove(new_id);
                            continue;
                        }
                        world.phylogeny.set_split_divergence(new_id, split_div);
                        spawned_this_tick.push((
                            parent_id,
                            new_id,
                            daughter_centroid,
                            pop_snapshot.neutral_drift,
                        ));
                        (new_id, TraitVector::zeroed(custom_len))
                    };

                let total_amt = pop_snapshot.amount.value();

                if let Some(cell) = world.grid_mut().get_mut(x, y) {
                    let child_amt = match cause {
                        SpeciationCause::AllopatricDrift | SpeciationCause::TraitJump => {
                            cell.populations.retain(|(id, _)| *id != parent_id);
                            PositiveF64::new(total_amt)
                        }
                        SpeciationCause::DisruptiveSelection
                        | SpeciationCause::RootSeed
                        | SpeciationCause::HorizontalGeneTransfer => {
                            let split_amt = PositiveF64::new(total_amt * split_frac);
                            let parent_rem = PositiveF64::new(total_amt - split_amt.value());
                            if let Some((_, parent_pop)) =
                                cell.populations.iter_mut().find(|(id, _)| *id == parent_id)
                            {
                                parent_pop.amount = parent_rem;
                                let cur_var =
                                    parent_pop.trait_variance.get(disruptive_trait).max(0.0);
                                let sd = cur_var.sqrt();
                                let shifted_off =
                                    parent_pop.trait_mean_offset.get(disruptive_trait) - 0.35 * sd;
                                parent_pop
                                    .trait_mean_offset
                                    .set(disruptive_trait, shifted_off);
                                let reduced = (cur_var * 0.45)
                                    .min(max_post_split_var)
                                    .max(1e-6 * disj_scale * disj_scale);
                                parent_pop.trait_variance.set(disruptive_trait, reduced);
                            }
                            split_amt
                        }
                    };
                    if let Some((_, existing_child)) =
                        cell.populations.iter_mut().find(|(id, _)| *id == child_id)
                    {
                        existing_child.merge_gene_flow(
                            child_amt,
                            &child_offset,
                            &daughter_var,
                            &pop_snapshot.neutral_drift,
                        );
                    } else {
                        let mut child_pop = Population::new(child_amt, custom_len);
                        child_pop.trait_mean_offset = child_offset;
                        child_pop.trait_variance = daughter_var;
                        child_pop.neutral_drift = pop_snapshot.neutral_drift;
                        cell.populations.push((child_id, child_pop));
                        cell.populations.sort_by_key(|(id, _)| id.raw);
                    }
                }
            }
        }
    }

    // 2. Microbial Horizontal Gene Transfer (HGT) across compatible co-occurring demes.
    if config.hgt_probability > 0.0 && config.hgt_transfer_fraction > 0.0 {
        const HGT_TRAITS: [CoreTrait; 6] = [
            CoreTrait::DefenseInvestment,
            CoreTrait::ChemotrophyEffort,
            CoreTrait::PhototrophyEffort,
            CoreTrait::HeterotrophyEffort,
            CoreTrait::AerobicRedox,
            CoreTrait::SurfaceExchange,
        ];
        let mut eff_b = TraitVector::zeroed(custom_len);
        for y in 0..height {
            for x in 0..width {
                let pop_count = world.grid().get(x, y).map_or(0, |c| c.populations.len());
                if pop_count < 2 {
                    continue;
                }
                let mut rng = CellRng::seeded(
                    config.seed ^ 0xA5A5_5A5A,
                    tick,
                    x as u32,
                    y as u32,
                    pop_count as u64,
                );
                if rng.next_f64() >= config.hgt_probability {
                    continue;
                }
                let idx_a = (rng.next_f64() * pop_count as f64) as usize % pop_count;
                let idx_b =
                    (idx_a + 1 + ((rng.next_f64() * (pop_count - 1) as f64) as usize)) % pop_count;

                let Some(recip_id) = ({
                    let Some(cell) = world.grid().get(x, y) else {
                        continue;
                    };
                    let (id_a, pop_a) = &cell.populations[idx_a];
                    let (id_b, pop_b) = &cell.populations[idx_b];
                    let (Ok(def_a), Ok(def_b)) =
                        (world.registry.get(*id_a), world.registry.get(*id_b))
                    else {
                        continue;
                    };
                    def_a.traits.add_offset_into(
                        &pop_a.trait_mean_offset,
                        &world.trait_schema,
                        &mut effective_scratch,
                    );
                    def_b.traits.add_offset_into(
                        &pop_b.trait_mean_offset,
                        &world.trait_schema,
                        &mut eff_b,
                    );
                    if effective_scratch.core.log_body_mass > -4.0
                        || eff_b.core.log_body_mass > -4.0
                    {
                        continue;
                    }
                    let regime = world.phylogeny.compatibility(
                        *id_a,
                        *id_b,
                        tick,
                        &world.trait_schema,
                        config.hybridization_threshold,
                        config.hgt_threshold,
                    );
                    if !matches!(
                        regime,
                        CompatibilityRegime::Hybridizable
                            | CompatibilityRegime::HorizontalGeneTransfer
                    ) {
                        continue;
                    }
                    Some(*id_b)
                }) else {
                    continue;
                };

                let trait_pick = HGT_TRAITS
                    [((rng.next_f64() * HGT_TRAITS.len() as f64) as usize) % HGT_TRAITS.len()];
                let Ok(recip_def) = world.registry.get(recip_id) else {
                    continue;
                };
                let recip_centroid = recip_def.traits.core.get(trait_pick);
                let def = world.trait_schema.get_core(trait_pick);
                let (min_val, max_val) = (def.min_value, def.max_value);
                let donor_val = effective_scratch.core.get(trait_pick);
                if let Some(cell) = world.grid_mut().get_mut(x, y)
                    && let Some((_, recip_pop)) =
                        cell.populations.iter_mut().find(|(id, _)| *id == recip_id)
                {
                    let cur_eff = recip_centroid + recip_pop.trait_mean_offset.core.get(trait_pick);
                    let blended = (cur_eff
                        + config.hgt_transfer_fraction.clamp(0.0, 0.5) * (donor_val - cur_eff))
                        .clamp(min_val, max_val);
                    recip_pop
                        .trait_mean_offset
                        .core
                        .set(trait_pick, blended - recip_centroid);
                }
            }
        }
    }

    // 3. Extinction pruning: collect live species ids deterministically in BTreeSet.
    let mut alive = BTreeSet::new();
    for cell in world.cells() {
        for (sid, pop) in &cell.populations {
            if pop.amount.value() > 0.0 {
                alive.insert(sid.raw);
            }
        }
    }
    let extinct: Vec<SpeciesId> = world
        .registry
        .iter()
        .filter(|(id, _)| !alive.contains(&id.raw))
        .map(|(id, _)| id)
        .collect();
    for id in extinct {
        world.phylogeny.mark_extinct(id, tick);
        world.registry.remove(id);
    }

    // 4. Update live lineages' biomass-weighted mean/variance on PhylogeneticTree
    //    and gently recenter global species centroids without altering effective traits.
    let mut accumulators: BTreeMap<u64, LiveSpeciesAccumulator> = BTreeMap::new();
    for (id, _) in world.registry.iter() {
        accumulators.insert(id.raw, LiveSpeciesAccumulator::new(id, custom_len));
    }

    // Pass 1: accumulate biomass-weighted global trait mean, within-cell variance, and neutral drift.
    for cell in world.cells() {
        for (sid, pop) in &cell.populations {
            let amt = pop.amount.value();
            if amt <= 0.0 {
                continue;
            }
            let Ok(sp_def) = world.registry.get(*sid) else {
                continue;
            };
            let Some(acc) = accumulators.get_mut(&sid.raw) else {
                continue;
            };
            sp_def.traits.add_offset_into(
                &pop.trait_mean_offset,
                &world.trait_schema,
                &mut effective_scratch,
            );
            acc.total_biomass += amt;
            for t in CoreTrait::ALL {
                let m = effective_scratch.core.get(t);
                let v = pop.trait_variance.core.get(t).max(0.0);
                acc.weighted_mean
                    .core
                    .set(t, acc.weighted_mean.core.get(t) + amt * m);
                acc.weighted_var_within
                    .core
                    .set(t, acc.weighted_var_within.core.get(t) + amt * v);
            }
            for i in 0..custom_len {
                let m = effective_scratch.custom.get(i).copied().unwrap_or(0.0);
                let v = pop
                    .trait_variance
                    .custom
                    .get(i)
                    .copied()
                    .unwrap_or(0.0)
                    .max(0.0);
                acc.weighted_mean.custom[i] += amt * m;
                acc.weighted_var_within.custom[i] += amt * v;
            }
            acc.weighted_neutral.locus_a += amt * pop.neutral_drift.locus_a;
            acc.weighted_neutral.locus_b += amt * pop.neutral_drift.locus_b;
            acc.weighted_neutral.locus_c += amt * pop.neutral_drift.locus_c;
            acc.weighted_neutral.locus_d += amt * pop.neutral_drift.locus_d;
        }
    }

    for acc in accumulators.values_mut() {
        if acc.total_biomass > 0.0 {
            let inv = 1.0 / acc.total_biomass;
            for t in CoreTrait::ALL {
                acc.weighted_mean
                    .core
                    .set(t, acc.weighted_mean.core.get(t) * inv);
                acc.weighted_var_within
                    .core
                    .set(t, acc.weighted_var_within.core.get(t) * inv);
            }
            for i in 0..custom_len {
                acc.weighted_mean.custom[i] *= inv;
                acc.weighted_var_within.custom[i] *= inv;
            }
            acc.weighted_neutral.locus_a *= inv;
            acc.weighted_neutral.locus_b *= inv;
            acc.weighted_neutral.locus_c *= inv;
            acc.weighted_neutral.locus_d *= inv;
        }
    }

    // Pass 2: compute between-cell variance contribution (law of total variance).
    for cell in world.cells() {
        for (sid, pop) in &cell.populations {
            let amt = pop.amount.value();
            if amt <= 0.0 {
                continue;
            }
            let Ok(sp_def) = world.registry.get(*sid) else {
                continue;
            };
            let Some(acc) = accumulators.get_mut(&sid.raw) else {
                continue;
            };
            if acc.total_biomass <= 0.0 {
                continue;
            }
            sp_def.traits.add_offset_into(
                &pop.trait_mean_offset,
                &world.trait_schema,
                &mut effective_scratch,
            );
            let w = amt / acc.total_biomass;
            for t in CoreTrait::ALL {
                let d = effective_scratch.core.get(t) - acc.weighted_mean.core.get(t);
                acc.total_variance
                    .core
                    .set(t, acc.total_variance.core.get(t) + w * d * d);
            }
            for i in 0..custom_len {
                let d = effective_scratch.custom.get(i).copied().unwrap_or(0.0)
                    - acc.weighted_mean.custom[i];
                acc.total_variance.custom[i] += w * d * d;
            }
        }
    }

    for acc in accumulators.values_mut() {
        if acc.total_biomass > 0.0 {
            for t in CoreTrait::ALL {
                let tot =
                    (acc.weighted_var_within.core.get(t) + acc.total_variance.core.get(t)).max(0.0);
                acc.total_variance.core.set(t, tot);
            }
            for i in 0..custom_len {
                acc.total_variance.custom[i] =
                    (acc.weighted_var_within.custom[i] + acc.total_variance.custom[i]).max(0.0);
            }
            world.phylogeny.update_live_state(
                acc.id,
                &acc.weighted_mean,
                &acc.total_variance,
                acc.weighted_neutral,
                acc.total_biomass,
                &world.trait_schema,
            );
        }
    }

    // Gentle centroid recentering preserving effective traits (`centroid + offset`).
    let recenter = config.centroid_recenter_rate.clamp(0.0, 1.0);
    if recenter > 0.0 {
        let mut centroid_deltas: BTreeMap<u64, TraitVector> = BTreeMap::new();
        for acc in accumulators.values() {
            if acc.total_biomass <= 0.0 {
                continue;
            }
            if let Ok(sp) = world.registry.get_mut(acc.id) {
                let mut delta_vec = TraitVector::zeroed(custom_len);
                for t in CoreTrait::ALL {
                    let def = world.trait_schema.get_core(t);
                    let old_c = sp.traits.core.get(t);
                    let target = acc.weighted_mean.core.get(t);
                    let new_c =
                        (old_c + recenter * (target - old_c)).clamp(def.min_value, def.max_value);
                    sp.traits.core.set(t, new_c);
                    delta_vec.core.set(t, new_c - old_c);
                }
                if custom_len > 0 {
                    sp.traits.custom.resize(custom_len, 0.0);
                    for i in 0..custom_len {
                        let key = TraitKey::Custom(CustomTraitId(i as u16));
                        let old_c = sp.traits.custom[i];
                        let target = acc.weighted_mean.custom[i];
                        let new_c = match world.trait_schema.get(key) {
                            Ok(def) => (old_c + recenter * (target - old_c))
                                .clamp(def.min_value, def.max_value),
                            Err(_) => old_c + recenter * (target - old_c),
                        };
                        sp.traits.custom[i] = new_c;
                        delta_vec.custom[i] = new_c - old_c;
                    }
                }
                centroid_deltas.insert(acc.id.raw, delta_vec);
            }
        }

        for cell in world.cells_mut() {
            for (sid, pop) in &mut cell.populations {
                if let Some(delta_vec) = centroid_deltas.get(&sid.raw) {
                    for t in CoreTrait::ALL {
                        let cur = pop.trait_mean_offset.core.get(t);
                        pop.trait_mean_offset
                            .core
                            .set(t, cur - delta_vec.core.get(t));
                    }
                    for (i, d) in delta_vec.custom.iter().enumerate() {
                        if i < pop.trait_mean_offset.custom.len() {
                            pop.trait_mean_offset.custom[i] -= *d;
                        }
                    }
                }
            }
        }
    }
}
