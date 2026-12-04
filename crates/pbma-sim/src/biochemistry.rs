//! Mechanistic `env <-> species` biochemistry and physiological trade-offs.
//!
//! Enforces all five anti-"Darwinian Demon" constraints from
//! `docs/EVOLUTION_DESIGN.md`:
//! 1. Convex proteome maintenance cost ($\gamma = 1.75 > 1$).
//! 2. Area-conserving thermal efficiency curve (Huey-Slatkin / Levins) with
//!    `integument_area` insulation exaptation.
//! 3. Stoichiometric substrate caps and detritus return to `organic_matter`.
//! 4. Redox activation / intracellular ROS penalty on water-splitting phototrophy
//!    requiring `oxidative_defense`.
//! 5. Allometric body-mass scaling ($M^{-0.25}$), `O2`-gated locomotion, and
//!    armor mass burden.

use pbma_core::model::{GasKey, SpeciesId, TraitVector};
use pbma_core::ports::{CellContext, EnvironmentInteraction, FitnessEval};

/// Convex exponent $\gamma > 1$ penalizing multi-pathway generalists.
const PROTEOME_GAMMA: f64 = 1.75;

/// Reference thermal tolerance width (K) for Levins area-conserving efficiency.
const REFERENCE_TOLERANCE_K: f64 = 10.0;

/// Hand-written mechanistic biochemical and biomechanical `EnvironmentInteraction`
/// adapter.
#[derive(Debug, Clone, Copy)]
pub struct BiochemicalEnvInteraction {
    /// Baseline maintenance cost multiplier.
    pub maintenance_scale: f64,
    /// Intrinsic metabolic energy yield multiplier.
    pub energy_yield_scale: f64,
}

impl BiochemicalEnvInteraction {
    /// Standard calibrated biochemical interaction physics.
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            maintenance_scale: 1.0,
            energy_yield_scale: 1.0,
        }
    }
}

impl Default for BiochemicalEnvInteraction {
    fn default() -> Self {
        Self::standard()
    }
}

impl EnvironmentInteraction for BiochemicalEnvInteraction {
    fn evaluate_fitness(
        &self,
        _species: SpeciesId,
        traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        out.clear();
        let pop = population_amount.max(0.0);
        let eff_pop = pop.max(1e-6);

        let o2 = cell.env.gas(GasKey::O2).value();
        let co2 = cell.env.gas(GasKey::CO2).value();
        let h2 = cell.env.gas(GasKey::H2).value();
        let h2o = cell.env.gas(GasKey::H2O).value();
        let om = cell.env.organic_matter.value();
        let light = cell.env.light.clamp(0.0, 1.0);
        // Saturating Michaelis-Menten light response (handles diurnal-mean light ~0.32).
        let light_sat = light / (light + 0.14);

        // 1. Area-conserving thermal efficiency + surface insulation exaptation.
        let tol = traits.core.temperature_tolerance_k.max(1.5);
        let insul = traits.core.surface_exchange.clamp(0.0, 1.0) * 2.5;
        let effective_tol = tol * (1.0 + 0.25 * insul);
        let peak_efficiency = (REFERENCE_TOLERANCE_K / tol).powf(0.55).min(1.55);
        let delta_t = cell.env.temperature_k - traits.core.optimal_temperature_k;
        let thermal_fit = peak_efficiency * (-0.5 * (delta_t / effective_tol).powi(2)).exp();
        let chill_stress = if delta_t < -tol {
            0.015 * ((-delta_t - tol) / tol) / (1.0 + 0.85 * insul)
        } else {
            0.0
        };

        // 2. Convex proteome cost + structural burdens (macro-armor, O2-gated locomotion, mass).
        let proteome_cost = traits.proteome_cost(PROTEOME_GAMMA);
        let defense = traits.core.defense_investment.clamp(0.0, 1.0);
        let armor = if traits.core.log_body_mass > -4.0 {
            defense
        } else {
            0.0
        };
        let loco = traits.core.locomotor_power.clamp(0.0, 1.0);
        let mass_burden = 0.004 * (traits.core.log_body_mass - (-12.0)).max(0.0);
        let maintenance = self.maintenance_scale
            * (0.012
                + 0.095 * proteome_cost
                + 0.018 * armor.powf(1.5)
                + 0.024 * loco.powf(1.5)
                + mass_burden);

        // 3. Stoichiometric metabolic pathways capped by local substrates & ribosome dilution.
        let oxd = defense;
        let oxr = traits.core.aerobic_redox.clamp(0.0, 1.0);
        let chm = traits.core.chemotrophy_effort.clamp(0.0, 1.0);
        let pht = traits.core.phototrophy_effort.clamp(0.0, 1.0);
        let het = traits.core.heterotrophy_effort.clamp(0.0, 1.0);
        let prd = traits.core.predation_effort.clamp(0.0, 1.0);
        let mth = chm * (1.0 - ((oxr - 0.25).max(0.0) / 0.75));
        let aph = pht * (1.0 - oxr);
        let oph = pht * oxr.powf(0.20);
        let frm = het * (1.0 - oxr);
        let aer = het * oxr;
        let ribosome_dilution = 1.0 / (1.0 + 0.35 * (chm + pht + het + prd - 1.0).max(0.0));
        let mut gross_energy = 0.0;

        // 3a. Methanogenesis: CO2 + 4 H2 -> CH4 + 2 H2O (O2-inhibited).
        if mth > 0.0 {
            let o2_inh = 1.0 / (1.0 + (o2 / (0.15 + 0.8 * oxd)).powi(2));
            let cap = co2.min(0.25 * h2);
            let demand = 0.045 * mth * ribosome_dilution * thermal_fit * o2_inh * eff_pop;
            let uptake = demand.min(0.45 * cap);
            gross_energy += 2.6 * (uptake / eff_pop);
            if pop > 0.0 && uptake > 0.0 {
                out.metabolic_flux.co2_delta -= uptake;
                out.metabolic_flux.h2_delta -= 4.0 * uptake;
                out.metabolic_flux.ch4_delta += uptake;
                out.metabolic_flux.h2o_delta += 2.0 * uptake;
            }
        }

        // 3b. Anoxygenic phototrophy: CO2 + 2 H2 + light -> biomass + H2O.
        if aph > 0.0 {
            let cap = co2.min(0.5 * h2);
            let demand = 0.075 * aph * ribosome_dilution * light_sat * thermal_fit * eff_pop;
            let uptake = demand.min(0.45 * cap);
            gross_energy += 3.0 * (uptake / eff_pop);
            if pop > 0.0 && uptake > 0.0 {
                out.metabolic_flux.co2_delta -= uptake;
                out.metabolic_flux.h2_delta -= 2.0 * uptake;
                out.metabolic_flux.h2o_delta += uptake;
            }
        }

        // 3c. Oxygenic phototrophy: CO2 + H2O + light -> biomass + O2.
        if oph > 0.0 {
            let cap = co2.min(h2o);
            let demand = 0.120 * oph * ribosome_dilution * light_sat * thermal_fit * eff_pop;
            let uptake = demand.min(0.45 * cap);
            gross_energy += 3.8 * (uptake / eff_pop);
            if pop > 0.0 && uptake > 0.0 {
                out.metabolic_flux.co2_delta -= uptake;
                out.metabolic_flux.h2o_delta -= uptake;
                out.metabolic_flux.o2_delta += uptake;
            }
        }

        // 3d. Anaerobic fermentation: OM -> CO2 + CH4 (suppressed by ambient O2).
        if frm > 0.0 {
            let o2_inh = 1.0 / (1.0 + (o2 / (0.25 + 0.5 * oxd)).powi(2));
            let demand = 0.050 * frm * ribosome_dilution * thermal_fit * o2_inh * eff_pop;
            let uptake = demand.min(0.40 * om);
            gross_energy += 2.5 * (uptake / eff_pop);
            if pop > 0.0 && uptake > 0.0 {
                out.metabolic_flux.organic_matter_delta -= uptake;
                out.metabolic_flux.co2_delta += 0.75 * uptake;
                out.metabolic_flux.ch4_delta += 0.25 * uptake;
            }
        }

        // 3e. Aerobic respiration: OM + O2 -> CO2 + H2O (high yield + O2-gated locomotion bonus).
        if aer > 0.0 {
            let o2_mm = o2 / (o2 + 0.5);
            let o2_forage_bonus = 1.0 + 0.25 * loco * o2_mm;
            let cap = om.min(o2);
            let demand =
                0.105 * aer * ribosome_dilution * o2_mm * o2_forage_bonus * thermal_fit * eff_pop;
            let uptake = demand.min(0.45 * cap);
            gross_energy += 4.2 * (uptake / eff_pop);
            if pop > 0.0 && uptake > 0.0 {
                out.metabolic_flux.organic_matter_delta -= uptake;
                out.metabolic_flux.o2_delta -= uptake;
                out.metabolic_flux.co2_delta += uptake;
                out.metabolic_flux.h2o_delta += uptake;
            }
        }

        gross_energy *= self.energy_yield_scale;

        // 4. Redox activation / intracellular ROS penalty + UV photolytic oxidative stress.
        let uv_norm = (cell.env.uv.surface_uv_wm2 / 100.0).clamp(0.0, 2.5);
        let water_attenuation = (1.0
            - 0.75 * cell.env.terrain.surface_cover.deep_water
            - 0.35 * cell.env.terrain.surface_cover.shallow_water)
            .clamp(0.15, 1.0);
        let internal_ros = 0.28 * oph * oph * (0.4 + 0.6 * light_sat);
        let ambient_ros = 0.045 * o2 / (0.25 + o2) + 0.025 * uv_norm * water_attenuation;
        let ros_penalty = (internal_ros + ambient_ros) * (1.0 - 0.88 * oxd);

        let uv_damage = 0.055 * uv_norm * water_attenuation * (1.0 - 0.88 * defense);

        // 5. Allometric body-mass scaling & local crowding stress.
        let gen_rate = traits.allometric_generation_rate();
        let crowd_stress = 0.045 * (pop / 80.0);

        let net_rate = gen_rate
            * (gross_energy - maintenance - chill_stress - ros_penalty - uv_damage - crowd_stress);
        out.net_per_capita_growth = net_rate;

        // Return steady-state turnover and mortality biomass to organic_matter.
        if pop > 0.0 {
            let turnover =
                (maintenance + chill_stress + ros_penalty + uv_damage) * gen_rate * pop * 0.03;
            let net_death = (-net_rate).max(0.0) * pop * 0.45;
            out.metabolic_flux.organic_matter_delta += turnover + net_death;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbma_core::grid::MooreNeighbors;
    use pbma_core::model::{
        CoreTrait, EnvState, GasRegistry, GlobalParams, Insolation, PositiveF64, TraitSchema,
    };
    use pbma_core::{PhylogeneticTree, Species, SpeciesRegistry};

    fn make_ctx<'a>(
        env: &'a EnvState,
        params: &'a GlobalParams,
        gases: &'a GasRegistry,
        schema: &'a TraitSchema,
        registry: &'a SpeciesRegistry,
        phylogeny: &'a PhylogeneticTree,
    ) -> CellContext<'a> {
        CellContext {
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
                normalized_light: env.light,
                toa_uv_wm2: 80.0,
            },
            env,
            neighbors: MooreNeighbors::uniform(env),
            neighbor_biomass: MooreNeighbors::uniform(&0.0),
            populations: &[],
            params,
            gases,
            trait_schema: schema,
            registry,
            phylogeny,
        }
    }

    #[test]
    fn specialist_outcompetes_overloaded_generalist_via_convex_proteome_cost() {
        let mut env = EnvState::new(288.0, 0.9);
        env.set_gas(GasKey::CO2, PositiveF64::new(10.0));
        env.set_gas(GasKey::H2O, PositiveF64::new(10.0));
        env.set_gas(GasKey::H2, PositiveF64::new(10.0));
        env.set_gas(GasKey::O2, PositiveF64::new(5.0));
        env.organic_matter = PositiveF64::new(10.0);

        let params = GlobalParams::earth_like();
        let gases = GasRegistry::with_defaults();
        let schema = TraitSchema::with_defaults();
        let mut reg = SpeciesRegistry::new();
        let phylo = PhylogeneticTree::new();

        let spec = TraitVector::default()
            .with(CoreTrait::PhototrophyEffort.into(), 0.85)
            .with(CoreTrait::AerobicRedox.into(), 0.90)
            .with(CoreTrait::DefenseInvestment.into(), 0.70);
        let demon = spec
            .clone()
            .with(CoreTrait::ChemotrophyEffort.into(), 0.8)
            .with(CoreTrait::HeterotrophyEffort.into(), 0.8)
            .with(CoreTrait::EndothermyEffort.into(), 0.8)
            .with(CoreTrait::PredationEffort.into(), 0.8);

        let id_s = reg.insert(Species::new("spec", spec.clone())).unwrap();
        let id_d = reg.insert(Species::new("demon", demon.clone())).unwrap();
        let ctx = make_ctx(&env, &params, &gases, &schema, &reg, &phylo);

        let bio = BiochemicalEnvInteraction::standard();
        let mut eval_s = FitnessEval::default();
        let mut eval_d = FitnessEval::default();
        bio.evaluate_fitness(id_s, &spec, 10.0, &ctx, &mut eval_s);
        bio.evaluate_fitness(id_d, &demon, 10.0, &ctx, &mut eval_d);

        assert!(
            eval_s.net_per_capita_growth > eval_d.net_per_capita_growth,
            "specialist {} must beat overloaded generalist {}",
            eval_s.net_per_capita_growth,
            eval_d.net_per_capita_growth
        );
    }

    #[test]
    fn oxygenic_phototrophy_has_ros_valley_without_oxidative_defense() {
        let mut env = EnvState::new(288.0, 0.9);
        env.set_gas(GasKey::CO2, PositiveF64::new(10.0));
        env.set_gas(GasKey::H2O, PositiveF64::new(10.0));

        let params = GlobalParams::earth_like();
        let gases = GasRegistry::with_defaults();
        let schema = TraitSchema::with_defaults();
        let mut reg = SpeciesRegistry::new();
        let phylo = PhylogeneticTree::new();

        let undefended = TraitVector::default()
            .with(CoreTrait::PhototrophyEffort.into(), 0.8)
            .with(CoreTrait::AerobicRedox.into(), 0.95)
            .with(CoreTrait::DefenseInvestment.into(), 0.0);
        let defended = undefended
            .clone()
            .with(CoreTrait::DefenseInvestment.into(), 0.8);

        let id_u = reg
            .insert(Species::new("undef", undefended.clone()))
            .unwrap();
        let id_d = reg.insert(Species::new("def", defended.clone())).unwrap();
        let ctx = make_ctx(&env, &params, &gases, &schema, &reg, &phylo);

        let bio = BiochemicalEnvInteraction::standard();
        let mut eval_u = FitnessEval::default();
        let mut eval_d = FitnessEval::default();
        bio.evaluate_fitness(id_u, &undefended, 10.0, &ctx, &mut eval_u);
        bio.evaluate_fitness(id_d, &defended, 10.0, &ctx, &mut eval_d);

        assert!(eval_d.net_per_capita_growth > eval_u.net_per_capita_growth + 0.04);
    }
}
