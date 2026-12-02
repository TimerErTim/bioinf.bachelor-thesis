//! Kernel-owned microevolution (Lande/Fisher selection, genetic & neutral drift,
//! standing variance dynamics, rare structural jumps) and macroevolution
//! (allopatric/disruptive speciation, microbial HGT, extinct lineage pruning).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::World;
use crate::model::{
    CoreTrait, CustomTraitId, NeutralDrift, Population, PositiveF64, Species, SpeciesId, TraitKey,
    TraitVector,
};
use crate::phylogeny::{CompatibilityRegime, SpeciationCause};
use crate::ports::{CellContext, EnvironmentInteraction, FitnessEval};

/// Configuration controlling kernel-owned microevolution and macroevolution.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EvolutionConfig {
    /// Master toggle for microevolution and macroevolution (`true` by default).
    pub enabled: bool,
    /// Master seed for deterministic per-cell RNG streams.
    pub seed: u64,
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
            max_live_species: 24,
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
    pub(crate) eval_plus: FitnessEval,
    pub(crate) eval_minus: FitnessEval,
}

impl MicroEvolutionScratch {
    pub(crate) fn new() -> Self {
        Self {
            perturbed: TraitVector::default(),
            eval_plus: FitnessEval::default(),
            eval_minus: FitnessEval::default(),
        }
    }
}

/// Evaluates one cell-species deme's Lande/Fisher selection gradient, genetic &
/// neutral drift, standing variance dynamics, and rare structural jumps.
///
/// Reads only `front` state via `cell` and mutates only `out_pop` (back buffer).
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_cell_microevolution(
    species: SpeciesId,
    centroid: &TraitVector,
    front_pop: &Population,
    effective_traits: &TraitVector,
    baseline_fitness: f64,
    cell: &CellContext<'_>,
    env_interaction: &dyn EnvironmentInteraction,
    config: &EvolutionConfig,
    scratch: &mut MicroEvolutionScratch,
    out_pop: &mut Population,
) {
    let n = front_pop.amount.value();
    if n <= 0.0 || !config.enabled {
        return;
    }

    let gen_rate = effective_traits.allometric_generation_rate();
    let drift_inv_sqrt_n = config.drift_strength / n.max(1.0).sqrt();
    let mut rng = CellRng::seeded(config.seed, cell.tick, cell.x, cell.y, species.raw);

    scratch.perturbed.copy_from(effective_traits);

    // 1. Lande/Fisher selection + drift + variance dynamics across core traits.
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
                scratch.eval_plus.clear();
                env_interaction.evaluate_fitness(
                    species,
                    &scratch.perturbed,
                    n,
                    cell,
                    &mut scratch.eval_plus,
                );

                scratch.perturbed.core.set(t, minus_val);
                scratch.eval_minus.clear();
                env_interaction.evaluate_fitness(
                    species,
                    &scratch.perturbed,
                    n,
                    cell,
                    &mut scratch.eval_minus,
                );

                scratch.perturbed.core.set(t, base_val);

                let w_p = scratch.eval_plus.net_per_capita_growth;
                let w_m = scratch.eval_minus.net_per_capita_growth;
                let g = (w_p - w_m) / span;
                let symmetric = ((plus_val - base_val) - (base_val - minus_val)).abs() <= 1e-12;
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

        let delta_sel =
            (config.selection_rate * var * grad * gen_rate).clamp(-0.25 * scale, 0.25 * scale);
        let delta_drift = drift_inv_sqrt_n * var.sqrt() * rng.next_centered();

        let next_eff = (base_val + delta_sel + delta_drift).clamp(def.min_value, def.max_value);
        out_pop
            .trait_mean_offset
            .core
            .set(t, next_eff - centroid.core.get(t));

        // Disruptive curvature expands variance; stabilizing curvature erodes it.
        let curv_scaled = (curv * scale * scale).clamp(-2.0, 2.0);
        let var_change = if curv_scaled > 0.0 {
            var * (0.04 * curv_scaled * gen_rate)
        } else {
            -var * (config.variance_erosion_rate * (-curv_scaled).min(1.0) * gen_rate)
        };
        let mut_input = config.mutation_variance_rate * scale * scale * gen_rate;
        let min_var = 1e-6 * scale * scale;
        let max_var = 0.55 * scale * scale;
        out_pop
            .trait_variance
            .core
            .set(t, (var + var_change + mut_input).clamp(min_var, max_var));
    }

    // 2. Same Lande/Fisher selection + variance dynamics for custom traits (zero alloc).
    let custom_len = cell.trait_schema.custom_len();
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

            let grad = if var > 1e-12 {
                let plus_val = (base_val + eps).clamp(def.min_value, def.max_value);
                let minus_val = (base_val - eps).clamp(def.min_value, def.max_value);
                let span = plus_val - minus_val;
                if span > 1e-12 {
                    scratch.perturbed.set(key, plus_val);
                    scratch.eval_plus.clear();
                    env_interaction.evaluate_fitness(
                        species,
                        &scratch.perturbed,
                        n,
                        cell,
                        &mut scratch.eval_plus,
                    );
                    scratch.perturbed.set(key, minus_val);
                    scratch.eval_minus.clear();
                    env_interaction.evaluate_fitness(
                        species,
                        &scratch.perturbed,
                        n,
                        cell,
                        &mut scratch.eval_minus,
                    );
                    scratch.perturbed.set(key, base_val);
                    (scratch.eval_plus.net_per_capita_growth
                        - scratch.eval_minus.net_per_capita_growth)
                        / span
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let delta_sel =
                (config.selection_rate * var * grad * gen_rate).clamp(-0.25 * scale, 0.25 * scale);
            let delta_drift = drift_inv_sqrt_n * var.sqrt() * rng.next_centered();
            let centroid_val = centroid.custom.get(i).copied().unwrap_or(def.default_value);
            let next_eff = (base_val + delta_sel + delta_drift).clamp(def.min_value, def.max_value);
            out_pop.trait_mean_offset.custom[i] = next_eff - centroid_val;

            let mut_input = config.mutation_variance_rate * scale * scale * gen_rate;
            let eroded = var * (1.0 - config.variance_erosion_rate * gen_rate);
            out_pop.trait_variance.custom[i] =
                (eroded + mut_input).clamp(1e-6 * scale * scale, 0.55 * scale * scale);
        }
    }

    // 3. Neutral genetic drift across the 4 neutral loci.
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

/// Runs post-swap macroevolution in canonical `(y, x, species_id)` order:
/// 1. Allopatric / disruptive speciation splits into `SpeciesRegistry` & `PhylogeneticTree`.
/// 2. Microbial horizontal gene transfer (HGT) between compatible co-occurring demes.
/// 3. Extinction pruning updating `PhylogeneticTree::mark_extinct` and `SpeciesRegistry`.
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

    for y in 0..height {
        for x in 0..width {
            candidate_ids.clear();
            if let Some(cell) = world.grid().get(x, y) {
                for (id, _) in &cell.populations {
                    candidate_ids.push(*id);
                }
            }
            for &parent_id in &candidate_ids {
                let Some(pop_snapshot) = world
                    .grid()
                    .get(x, y)
                    .and_then(|c| c.populations.iter().find(|(id, _)| *id == parent_id))
                    .map(|(_, p)| p.clone())
                else {
                    continue;
                };
                if pop_snapshot.amount.value() < config.min_speciation_biomass {
                    continue;
                }
                let Ok(parent_def) = world.registry.get(parent_id) else {
                    continue;
                };
                let mut effective = parent_def.traits.clone();
                parent_def.traits.add_offset_into(
                    &pop_snapshot.trait_mean_offset,
                    &world.trait_schema,
                    &mut effective,
                );
                let parent_neutral = world
                    .phylogeny
                    .get(parent_id)
                    .map_or(NeutralDrift::ZERO, |n| n.centroid_neutral);

                let pheno_dist =
                    effective.weighted_distance(&parent_def.traits, &world.trait_schema);
                let neutral_dist = pop_snapshot.neutral_drift.distance(&parent_neutral);
                let total_dist = pheno_dist + 0.5 * neutral_dist;

                let mut max_var_ratio = 0.0_f64;
                let mut disruptive_trait = CoreTrait::OptimalTemperatureK;
                for t in CoreTrait::ALL {
                    let s = world.trait_schema.get_core(t).distance_scale.max(1e-6);
                    let ratio = pop_snapshot.trait_variance.core.get(t) / (s * s);
                    if ratio > max_var_ratio {
                        max_var_ratio = ratio;
                        disruptive_trait = t;
                    }
                }

                let cause = if total_dist >= config.speciation_threshold {
                    Some(SpeciationCause::AllopatricDrift)
                } else if max_var_ratio >= config.disruptive_variance_threshold {
                    Some(SpeciationCause::DisruptiveSelection)
                } else {
                    None
                };

                let Some(cause) = cause else {
                    continue;
                };

                // Build daughter centroid and split variance symmetrically on disruptive split.
                let mut daughter_centroid = effective.clone();
                let mut daughter_var = pop_snapshot.trait_variance.clone();
                let disj_scale = world.trait_schema.get_core(disruptive_trait).distance_scale;
                let max_post_split_var =
                    0.5 * config.disruptive_variance_threshold * disj_scale * disj_scale;
                if cause == SpeciationCause::DisruptiveSelection {
                    let def = world.trait_schema.get_core(disruptive_trait);
                    let sd = pop_snapshot
                        .trait_variance
                        .core
                        .get(disruptive_trait)
                        .sqrt();
                    let shifted = (daughter_centroid.core.get(disruptive_trait) + 0.65 * sd)
                        .clamp(def.min_value, def.max_value);
                    daughter_centroid.core.set(disruptive_trait, shifted);
                    let reduced = (pop_snapshot.trait_variance.core.get(disruptive_trait) * 0.45)
                        .min(max_post_split_var)
                        .max(1e-6 * disj_scale * disj_scale);
                    daughter_var.core.set(disruptive_trait, reduced);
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
                                .set(t, effective.core.get(t) - sib_centroid.core.get(t));
                        }
                        for (i, slot) in off.custom.iter_mut().enumerate() {
                            let ev = effective.custom.get(i).copied().unwrap_or(0.0);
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
                            // Transfer the entire diverged local deme to child_id and reset its offset.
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
                                let sd =
                                    parent_pop.trait_variance.core.get(disruptive_trait).sqrt();
                                let shifted_off =
                                    parent_pop.trait_mean_offset.core.get(disruptive_trait)
                                        - 0.35 * sd;
                                parent_pop
                                    .trait_mean_offset
                                    .core
                                    .set(disruptive_trait, shifted_off);
                                let reduced =
                                    (parent_pop.trait_variance.core.get(disruptive_trait) * 0.45)
                                        .min(max_post_split_var)
                                        .max(1e-6 * disj_scale * disj_scale);
                                parent_pop
                                    .trait_variance
                                    .core
                                    .set(disruptive_trait, reduced);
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
            CoreTrait::OxidativeDefense,
            CoreTrait::UvShielding,
            CoreTrait::AnoxygenicPhototrophy,
            CoreTrait::OxygenicPhototrophy,
            CoreTrait::MethanogenesisEffort,
            CoreTrait::AerobicRespiration,
        ];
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

                let (recip_id, donor_eff) = {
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
                    let mut eff_a = def_a.traits.clone();
                    def_a.traits.add_offset_into(
                        &pop_a.trait_mean_offset,
                        &world.trait_schema,
                        &mut eff_a,
                    );
                    let mut eff_b = def_b.traits.clone();
                    def_b.traits.add_offset_into(
                        &pop_b.trait_mean_offset,
                        &world.trait_schema,
                        &mut eff_b,
                    );
                    if eff_a.core.body_mass > 2.5 || eff_b.core.body_mass > 2.5 {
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
                    (*id_b, eff_a)
                };

                let trait_pick = HGT_TRAITS
                    [((rng.next_f64() * HGT_TRAITS.len() as f64) as usize) % HGT_TRAITS.len()];
                let Ok(recip_def) = world.registry.get(recip_id) else {
                    continue;
                };
                let recip_centroid = recip_def.traits.core.get(trait_pick);
                let def = world.trait_schema.get_core(trait_pick);
                let (min_val, max_val) = (def.min_value, def.max_value);
                let donor_val = donor_eff.core.get(trait_pick);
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
}
