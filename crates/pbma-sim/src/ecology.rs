//! Pluggable `species <-> species` ecological interactions: niche-overlap
//! competition and allometric predation.
//!
//! Reads `&PhylogeneticTree` (via `CellContext`) and emits
//! `SpeciesInteractionEffect`s cleanly behind the `SpeciesInteraction` port,
//! leaving a clean integration boundary for future MARL controllers.

use pbma_core::model::{GasKey, TraitVector};
use pbma_core::ports::{CellContext, SpeciesInteraction, SpeciesInteractionEffect};

/// Hand-written ecological `SpeciesInteraction` adapter implementing
/// niche-overlap competition and allometric predation with detritus recycling.
#[derive(Debug, Clone, Copy)]
pub struct EcologicalSpeciesInteraction {
    /// Local community carrying capacity baseline.
    pub carrying_capacity: f64,
    /// Strength of competitive crowding across overlapping niches.
    pub competition_strength: f64,
    /// Baseline allometric predation encounter rate.
    pub predation_strength: f64,
    /// Predator biomass assimilation efficiency in `[0, 1]` (remainder -> detritus).
    pub assimilation_efficiency: f64,
}

impl EcologicalSpeciesInteraction {
    /// Default calibrated ecological interaction parameters.
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            carrying_capacity: 120.0,
            competition_strength: 0.08,
            predation_strength: 0.14,
            assimilation_efficiency: 0.35,
        }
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
        let cap = self.carrying_capacity.max(1.0);

        // Pairwise competition & predation in deterministic ascending SpeciesId order.
        for i in 0..n_pops {
            let (id_i, pop_i) = &cell.populations[i];
            let amt_i = pop_i.amount.value();
            if amt_i <= 0.0 {
                continue;
            }
            let Ok(def_i) = cell.registry.get(*id_i) else {
                continue;
            };
            let eff_i = def_i
                .traits
                .effective_core(&pop_i.trait_mean_offset, cell.trait_schema);

            // 1. Niche-overlap competition across co-occurring populations.
            let mut comp_pressure = 0.0;
            for j in 0..n_pops {
                let (id_j, pop_j) = &cell.populations[j];
                let amt_j = pop_j.amount.value();
                if amt_j <= 0.0 {
                    continue;
                }
                let Ok(def_j) = cell.registry.get(*id_j) else {
                    continue;
                };

                let overlap = if i == j {
                    1.0
                } else {
                    let dist = TraitVector::effective_weighted_distance(
                        &def_i.traits,
                        &pop_i.trait_mean_offset,
                        &def_j.traits,
                        &pop_j.trait_mean_offset,
                        cell.trait_schema,
                    );
                    (-0.5 * dist * dist).exp()
                };
                comp_pressure += overlap * amt_j;
            }
            let comp_loss = self.competition_strength * amt_i * (comp_pressure / cap).min(2.5);
            out_effects[i].population_delta -= comp_loss;
            out_effects[i].organic_matter_delta += comp_loss * 0.4;

            // 2. Allometric predation: i as predator against prey j != i.
            let pred_effort = eff_i.predation_effort.clamp(0.0, 1.0);
            if pred_effort <= 0.02 || n_pops < 2 {
                continue;
            }
            let pred_mass = eff_i.body_mass_kg();
            let pred_cap = 0.25 + 0.75 * eff_i.locomotor_power.clamp(0.0, 1.0) * o2_gate;
            let mut total_gain = 0.0;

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
                let eff_j = def_j
                    .traits
                    .effective_core(&pop_j.trait_mean_offset, cell.trait_schema);

                let prey_mass = eff_j.body_mass_kg();
                let ratio = pred_mass / prey_mass;
                if ratio < 1.1 {
                    continue;
                }
                // Optimal predator-prey mass ratio peaks near ~5x (ln(5) ~ 1.61).
                let mass_match = (-0.5 * ((ratio.ln() - 1.6) / 1.25).powi(2)).exp();
                let prey_defense = (1.0 - 0.65 * eff_j.defense_investment.clamp(0.0, 1.0))
                    * (1.0 - 0.45 * shelter)
                    * (1.0 - 0.35 * eff_j.locomotor_power.clamp(0.0, 1.0) * o2_gate);

                let raw_capture = self.predation_strength
                    * pred_effort
                    * pred_cap
                    * mass_match
                    * prey_defense.clamp(0.05, 1.0)
                    * amt_i
                    * (amt_j / (amt_j + 20.0));
                let capture = raw_capture.min(0.40 * amt_j);
                if capture > 0.0 {
                    let assim = capture * self.assimilation_efficiency.clamp(0.0, 1.0);
                    let detritus = capture - assim;
                    total_gain += assim;
                    out_effects[j].population_delta -= capture;
                    out_effects[j].organic_matter_delta += detritus;
                }
            }
            out_effects[i].population_delta += total_gain;
        }

        // Guard against any cell losing > 95% biomass from combined predation in one tick.
        for (idx, effect) in out_effects.iter_mut().enumerate() {
            let amt = cell.populations[idx].1.amount.value();
            if effect.population_delta < -0.90 * amt {
                effect.population_delta = -0.90 * amt;
            }
        }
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
    }
}
