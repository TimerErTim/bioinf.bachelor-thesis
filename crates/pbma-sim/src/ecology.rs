//! Pluggable `species <-> species` ecological interactions: niche-overlap
//! competition and MTE allometric predation.
//!
//! Pre-caches per-cell effective [`CoreTraits`] in a stack buffer, exploits
//! distance symmetry (`d(i, j) == d(j, i)`), and implements
//! [`SpeciesInteraction::evaluate_focal_rate`] so Lande/Fisher selection
//! receives direct predation, defense, and niche-partitioning gradients.

use pbma_core::model::{CoreTrait, CoreTraits, GasKey, TraitSchema, TraitVector};
use pbma_core::ports::{CellContext, SpeciesInteraction, SpeciesInteractionEffect};

/// Stack capacity for zero-allocation per-cell trait caching.
const CACHE_CAP: usize = 64;

#[derive(Clone, Copy)]
struct CachedPop {
    core: CoreTraits,
    amount: f64,
    valid: bool,
}

impl Default for CachedPop {
    fn default() -> Self {
        Self {
            core: CoreTraits::ZERO,
            amount: 0.0,
            valid: false,
        }
    }
}

/// Hand-written ecological `SpeciesInteraction` adapter implementing
/// symmetric niche-overlap competition and MTE allometric predation with
/// detritus recycling.
#[derive(Debug, Clone, Copy)]
pub struct EcologicalSpeciesInteraction {
    /// Optional multiplier over `cell.params.allometry.carrying_capacity_energy` (`1.0` = use MTE baseline directly).
    pub carrying_capacity_scale: f64,
    /// Strength of competitive crowding across overlapping niches.
    pub competition_strength: f64,
    /// Baseline allometric predation encounter rate.
    pub predation_strength: f64,
}

impl EcologicalSpeciesInteraction {
    /// Default calibrated ecological interaction parameters.
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            carrying_capacity_scale: 1.0,
            competition_strength: 0.08,
            predation_strength: 0.14,
        }
    }

    #[inline]
    fn core_weighted_distance(a: &CoreTraits, b: &CoreTraits, schema: &TraitSchema) -> f64 {
        let mut sq_sum = 0.0;
        let count = CoreTrait::ALL.len();
        for t in CoreTrait::ALL {
            let scale = schema.get_core(t).distance_scale.max(1e-6);
            let d = (a.get(t) - b.get(t)) / scale;
            sq_sum += d * d;
        }
        (sq_sum / count as f64).sqrt() * (count as f64).sqrt() * 0.5
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn predation_capture(
        &self,
        pred: &CoreTraits,
        pred_amt: f64,
        prey: &CoreTraits,
        prey_amt: f64,
        cell: &CellContext<'_>,
        o2_gate: f64,
        shelter: f64,
    ) -> f64 {
        let pred_effort = pred.predation_effort.clamp(0.0, 1.0);
        if pred_effort <= 0.02 || pred_amt <= 0.0 || prey_amt <= 0.0 {
            return 0.0;
        }
        let log_gap = pred.log_body_mass - prey.log_body_mass;
        if log_gap < 0.04 {
            return 0.0;
        }
        let opt_prey_log = cell
            .params
            .allometry
            .optimal_prey_log_mass(pred.log_body_mass);
        let mass_diff = prey.log_body_mass - opt_prey_log;
        let mass_match = (-0.5 * (mass_diff / 0.85).powi(2)).exp();

        let med_diff = pred.medium_affinity - prey.medium_affinity;
        let medium_overlap = (-0.5 * (med_diff / 0.85).powi(2)).exp();

        let pred_cap = 0.25 + 0.75 * pred.locomotor_power.clamp(0.0, 1.0) * o2_gate;
        let prey_defense = (1.0 - 0.65 * prey.defense_investment.clamp(0.0, 1.0))
            * (1.0 - 0.45 * shelter)
            * (1.0 - 0.35 * prey.locomotor_power.clamp(0.0, 1.0) * o2_gate);

        let raw_capture = self.predation_strength
            * pred_effort
            * pred_cap
            * mass_match
            * medium_overlap
            * prey_defense.clamp(0.05, 1.0)
            * pred_amt
            * (prey_amt / (prey_amt + 20.0));
        raw_capture.min(0.40 * prey_amt)
    }

    fn pair_overlap(
        i: usize,
        j: usize,
        core_i: &CoreTraits,
        core_j: &CoreTraits,
        cell: &CellContext<'_>,
    ) -> f64 {
        if i == j {
            return 1.0;
        }
        let dist = if cell.trait_schema.custom_len() == 0 {
            Self::core_weighted_distance(core_i, core_j, cell.trait_schema)
        } else {
            let (id_i, pop_i) = &cell.populations[i];
            let (id_j, pop_j) = &cell.populations[j];
            match (cell.registry.get(*id_i), cell.registry.get(*id_j)) {
                (Ok(def_i), Ok(def_j)) => TraitVector::effective_weighted_distance(
                    &def_i.traits,
                    &pop_i.trait_mean_offset,
                    &def_j.traits,
                    &pop_j.trait_mean_offset,
                    cell.trait_schema,
                ),
                _ => return 0.0,
            }
        };
        (-0.5 * dist * dist).exp()
    }
}

impl Default for EcologicalSpeciesInteraction {
    fn default() -> Self {
        Self::standard()
    }
}

impl SpeciesInteraction for EcologicalSpeciesInteraction {
    fn interact(&self, cell: &CellContext<'_>, out_effects: &mut Vec<SpeciesInteractionEffect>) {
        out_effects.clear();
        let n_pops = cell.populations.len();
        if n_pops == 0 {
            return;
        }
        out_effects.resize(n_pops, SpeciesInteractionEffect::default());

        let o2 = cell.env.gas(GasKey::O2).value();
        let o2_gate = o2 / (o2 + 0.4);
        let shelter = cell.env.terrain.shelter_cover.clamp(0.0, 1.0);
        let eta = cell
            .params
            .allometry
            .trophic_assimilation_eta
            .clamp(0.0, 1.0);
        let cap = (cell.params.allometry.carrying_capacity_energy * self.carrying_capacity_scale)
            .max(1.0);

        if n_pops <= CACHE_CAP {
            let mut cache = [CachedPop::default(); CACHE_CAP];
            let mut comp_pressure = [0.0_f64; CACHE_CAP];

            for i in 0..n_pops {
                let (id_i, pop_i) = &cell.populations[i];
                let amt_i = pop_i.amount.value();
                if amt_i > 0.0
                    && let Ok(def_i) = cell.registry.get(*id_i)
                {
                    cache[i] = CachedPop {
                        core: def_i
                            .traits
                            .effective_core(&pop_i.trait_mean_offset, cell.trait_schema),
                        amount: amt_i,
                        valid: true,
                    };
                    comp_pressure[i] = amt_i;
                }
            }

            for i in 0..n_pops {
                if !cache[i].valid {
                    continue;
                }
                let ci = &cache[i];
                for j in (i + 1)..n_pops {
                    if !cache[j].valid {
                        continue;
                    }
                    let cj = &cache[j];

                    // Symmetric niche-overlap competition.
                    let overlap = Self::pair_overlap(i, j, &ci.core, &cj.core, cell);
                    comp_pressure[i] += overlap * cj.amount;
                    comp_pressure[j] += overlap * ci.amount;

                    // Allometric predation in both directions (i -> j and j -> i).
                    let cap_ij = self.predation_capture(
                        &ci.core, ci.amount, &cj.core, cj.amount, cell, o2_gate, shelter,
                    );
                    if cap_ij > 0.0 {
                        let assim = cap_ij * eta;
                        out_effects[i].population_delta += assim;
                        out_effects[j].population_delta -= cap_ij;
                        out_effects[j].organic_matter_delta += cap_ij - assim;
                    }

                    let cap_ji = self.predation_capture(
                        &cj.core, cj.amount, &ci.core, ci.amount, cell, o2_gate, shelter,
                    );
                    if cap_ji > 0.0 {
                        let assim = cap_ji * eta;
                        out_effects[j].population_delta += assim;
                        out_effects[i].population_delta -= cap_ji;
                        out_effects[i].organic_matter_delta += cap_ji - assim;
                    }
                }
            }

            for i in 0..n_pops {
                if !cache[i].valid {
                    continue;
                }
                let amt_i = cache[i].amount;
                let comp_loss =
                    self.competition_strength * amt_i * (comp_pressure[i] / cap).min(2.5);
                out_effects[i].population_delta -= comp_loss;
                out_effects[i].organic_matter_delta += comp_loss * 0.12;
                if out_effects[i].population_delta < -0.90 * amt_i {
                    out_effects[i].population_delta = -0.90 * amt_i;
                }
            }
        } else {
            // Unbounded fallback when a cell hosts > 64 species (still deterministic).
            for i in 0..n_pops {
                let (id_i, pop_i) = &cell.populations[i];
                let amt_i = pop_i.amount.value();
                if amt_i <= 0.0 {
                    continue;
                }
                let Ok(def_i) = cell.registry.get(*id_i) else {
                    continue;
                };
                let core_i = def_i
                    .traits
                    .effective_core(&pop_i.trait_mean_offset, cell.trait_schema);

                let mut comp_pressure = amt_i;
                for j in 0..n_pops {
                    if i == j {
                        continue;
                    }
                    let (id_j, pop_j) = &cell.populations[j];
                    let amt_j = pop_j.amount.value();
                    if amt_j <= 0.0 {
                        continue;
                    }
                    let Ok(def_j) = cell.registry.get(*id_j) else {
                        continue;
                    };
                    let core_j = def_j
                        .traits
                        .effective_core(&pop_j.trait_mean_offset, cell.trait_schema);

                    let overlap = Self::pair_overlap(i, j, &core_i, &core_j, cell);
                    comp_pressure += overlap * amt_j;

                    let cap_ij = self
                        .predation_capture(&core_i, amt_i, &core_j, amt_j, cell, o2_gate, shelter);
                    if cap_ij > 0.0 {
                        let assim = cap_ij * eta;
                        out_effects[i].population_delta += assim;
                        out_effects[j].population_delta -= cap_ij;
                        out_effects[j].organic_matter_delta += cap_ij - assim;
                    }
                }
                let comp_loss = self.competition_strength * amt_i * (comp_pressure / cap).min(2.5);
                out_effects[i].population_delta -= comp_loss;
                out_effects[i].organic_matter_delta += comp_loss * 0.12;
            }
            for (idx, effect) in out_effects.iter_mut().enumerate() {
                let amt = cell.populations[idx].1.amount.value();
                if effect.population_delta < -0.90 * amt {
                    effect.population_delta = -0.90 * amt;
                }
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
        let amt_focal = focal_pop.amount.value();
        if amt_focal <= 0.0 {
            return 0.0;
        }

        let o2 = cell.env.gas(GasKey::O2).value();
        let o2_gate = o2 / (o2 + 0.4);
        let shelter = cell.env.terrain.shelter_cover.clamp(0.0, 1.0);
        let eta = cell
            .params
            .allometry
            .trophic_assimilation_eta
            .clamp(0.0, 1.0);
        let cap = (cell.params.allometry.carrying_capacity_energy * self.carrying_capacity_scale)
            .max(1.0);

        let focal_core = &focal_traits.core;
        let mut comp_pressure = amt_focal;
        let mut net_delta = 0.0_f64;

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
            let core_j = def_j
                .traits
                .effective_core(&pop_j.trait_mean_offset, cell.trait_schema);

            // Niche overlap competition against peer j.
            let dist = if cell.trait_schema.custom_len() == 0 {
                Self::core_weighted_distance(focal_core, &core_j, cell.trait_schema)
            } else {
                let mut sq_sum = 0.0;
                let mut count = CoreTrait::ALL.len();
                for t in CoreTrait::ALL {
                    let scale = cell.trait_schema.get_core(t).distance_scale.max(1e-6);
                    let d = (focal_core.get(t) - core_j.get(t)) / scale;
                    sq_sum += d * d;
                }
                for c in 0..cell.trait_schema.custom_len() {
                    let key = pbma_core::model::TraitKey::Custom(pbma_core::model::CustomTraitId(
                        c as u16,
                    ));
                    let va = focal_traits.get(key);
                    let vb = def_j.traits.effective_trait(
                        &pop_j.trait_mean_offset,
                        key,
                        cell.trait_schema,
                    );
                    let scale = cell
                        .trait_schema
                        .get(key)
                        .map_or(1.0, |d| d.distance_scale.max(1e-6));
                    let d = (va - vb) / scale;
                    sq_sum += d * d;
                    count += 1;
                }
                (sq_sum / count.max(1) as f64).sqrt() * (count as f64).sqrt() * 0.5
            };
            let overlap = (-0.5 * dist * dist).exp();
            comp_pressure += overlap * amt_j;

            // Focal as predator on j.
            let cap_fj = self.predation_capture(
                focal_core, amt_focal, &core_j, amt_j, cell, o2_gate, shelter,
            );
            net_delta += cap_fj * eta;

            // Peer j as predator on focal.
            let cap_jf = self.predation_capture(
                &core_j, amt_j, focal_core, amt_focal, cell, o2_gate, shelter,
            );
            net_delta -= cap_jf;
        }

        net_delta -= self.competition_strength * amt_focal * (comp_pressure / cap).min(2.5);
        (net_delta / amt_focal).clamp(-0.90, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbma_core::grid::MooreNeighbors;
    use pbma_core::model::{
        CoreTrait, EnvState, GasRegistry, GlobalParams, Insolation, Population, PositiveF64,
        Species, TraitSchema, TraitVector,
    };
    use pbma_core::{PhylogeneticTree, SpeciesRegistry};

    #[test]
    fn predator_gains_biomass_while_armor_and_shelter_protect_prey() {
        let mut env_open = EnvState::new(288.0, 0.8);
        env_open.set_gas(GasKey::O2, PositiveF64::new(18.0));
        env_open.terrain.shelter_cover = 0.0;

        let mut env_sheltered = env_open.clone();
        env_sheltered.terrain.shelter_cover = 0.9;

        let params = GlobalParams::earth_like();
        let gases = GasRegistry::with_defaults();
        let schema = TraitSchema::with_defaults();
        let mut reg = SpeciesRegistry::new();
        let phylo = PhylogeneticTree::new();

        let pred_id = reg
            .insert(Species::new(
                "pred",
                TraitVector::default()
                    .with(CoreTrait::LogBodyMass.into(), 0.7) // ~5 kg
                    .with(CoreTrait::PredationEffort.into(), 0.9)
                    .with(CoreTrait::LocomotorPower.into(), 0.8),
            ))
            .unwrap();
        let soft_prey = reg
            .insert(Species::new(
                "soft_prey",
                TraitVector::default()
                    .with(CoreTrait::LogBodyMass.into(), 0.0) // 1 kg
                    .with(CoreTrait::DefenseInvestment.into(), 0.0),
            ))
            .unwrap();
        let armored_prey = reg
            .insert(Species::new(
                "armored_prey",
                TraitVector::default()
                    .with(CoreTrait::LogBodyMass.into(), 0.0) // 1 kg
                    .with(CoreTrait::DefenseInvestment.into(), 0.9),
            ))
            .unwrap();

        let mut pops_soft = vec![
            (pred_id, Population::new(PositiveF64::new(10.0), 0)),
            (soft_prey, Population::new(PositiveF64::new(40.0), 0)),
        ];
        pops_soft.sort_by_key(|(id, _)| id.raw);
        let soft_idx = pops_soft
            .iter()
            .position(|(id, _)| *id == soft_prey)
            .unwrap();

        let mut pops_armored = vec![
            (pred_id, Population::new(PositiveF64::new(10.0), 0)),
            (armored_prey, Population::new(PositiveF64::new(40.0), 0)),
        ];
        pops_armored.sort_by_key(|(id, _)| id.raw);
        let arm_idx = pops_armored
            .iter()
            .position(|(id, _)| *id == armored_prey)
            .unwrap();

        let ctx_open = CellContext {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
            tick: 0,
            latitude_rad: 0.0,
            longitude_rad: 0.0,
            insolation: Insolation {
                cos_zenith: 1.0,
                toa_flux_wm2: 1000.0,
                normalized_light: 0.8,
                toa_uv_wm2: 50.0,
            },
            env: &env_open,
            neighbors: MooreNeighbors::uniform(&env_open),
            neighbor_biomass: MooreNeighbors::uniform(&0.0),
            populations: &pops_soft,
            params: &params,
            gases: &gases,
            trait_schema: &schema,
            registry: &reg,
            phylogeny: &phylo,
        };
        let ctx_armored = CellContext {
            env: &env_sheltered,
            neighbors: MooreNeighbors::uniform(&env_sheltered),
            populations: &pops_armored,
            ..ctx_open
        };

        let eco = EcologicalSpeciesInteraction::standard();
        let mut eff_open = Vec::new();
        let mut eff_arm = Vec::new();
        eco.interact(&ctx_open, &mut eff_open);
        eco.interact(&ctx_armored, &mut eff_arm);

        assert!(eff_open[soft_idx].population_delta < eff_arm[arm_idx].population_delta);
        assert!(eff_open[soft_idx].organic_matter_delta > 0.0);

        let soft_traits = reg.get(soft_prey).unwrap().traits.clone();
        let defended_traits = soft_traits
            .clone()
            .with(CoreTrait::DefenseInvestment.into(), 0.85);
        let rate_soft = eco.evaluate_focal_rate(soft_idx, &soft_traits, &ctx_open);
        let rate_def = eco.evaluate_focal_rate(soft_idx, &defended_traits, &ctx_open);
        assert!(
            rate_def > rate_soft,
            "evaluate_focal_rate must favor DefenseInvestment ({rate_def}) over undefended ({rate_soft}) under predation"
        );
    }
}
