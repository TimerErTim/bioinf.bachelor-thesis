//! Mechanistic `env <-> species` biochemistry and physiological trade-offs
//! derived from [`AllometricBaseParams`](pbma_core::model::AllometricBaseParams).
//!
//! Enforces five anti-"Darwinian Demon" trade-offs plus Tier 1 biophysical
//! threshold gating across the 13-axis universal trait manifold:
//! 1. Convex proteome maintenance cost ($\gamma = \text{allocation\_convexity\_gamma} > 1$).
//! 2. Area-conserving thermal efficiency (Huey--Slatkin) with `SurfaceExchange`
//!    insulation, `EndothermyEffort` cold buffering, and MTE thermal inertia.
//! 3. Stoichiometric substrate caps and strictly conservative mortality detritus
//!    return to `organic_matter` (no positive-growth detritus creation).
//! 4. Redox activation / intracellular ROS penalty on water-splitting phototrophy
//!    requiring `DefenseInvestment`.
//! 5. MTE Arrhenius--Boltzmann scaling (`mass_specific_rate`), `O2`-gated
//!    macroscopic body mass (`log_body_mass > -6.0`), and terrestrial UV/gravity costs.

use pbma_core::model::{GasKey, SpeciesId, TraitVector};
use pbma_core::ports::{CellContext, EnvironmentInteraction, FitnessEval};

/// Reference thermal tolerance width (K) for area-conserving thermal efficiency.
const REFERENCE_TOLERANCE_K: f64 = 10.0;

/// Hand-written mechanistic MTE biochemical and biomechanical
/// `EnvironmentInteraction` adapter.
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

        let allom = &cell.params.allometry;
        let o2 = cell.env.gas(GasKey::O2).value();
        let co2 = cell.env.gas(GasKey::CO2).value();
        let h2 = cell.env.gas(GasKey::H2).value();
        let h2o = cell.env.gas(GasKey::H2O).value();
        let om = cell.env.organic_matter.value();
        let light = cell.env.light.clamp(0.0, 1.0);
        let light_sat = light / (light + 0.14);

        let log_mass = traits.core.log_body_mass.clamp(-15.0, 5.0);
        let endothermy = traits.core.endothermy_effort.clamp(0.0, 1.0);
        let oxr = traits.core.aerobic_redox.clamp(0.0, 1.0);
        let defense = traits.core.defense_investment.clamp(0.0, 1.0);
        let srf = traits.core.surface_exchange.clamp(0.0, 1.0);
        let loco = traits.core.locomotor_power.clamp(0.0, 1.0);
        let med = traits.core.medium_affinity.clamp(-1.0, 1.0);

        // Tier 1 macrofauna & oxygen transport gating (`log_body_mass > -6.0`).
        let macro_gate = 1.0 / (1.0 + (-(log_mass + 6.0) / 0.8).exp());
        let o2_avail = 1.0 / (1.0 + (-(o2 - 0.05) / 0.02).exp());
        let redox_suff = (oxr / 0.55).clamp(0.0, 1.0);
        let hypoxia_penalty = 0.28 * macro_gate * (1.0 - o2_avail * redox_suff);

        // 1. Area-conserving thermal efficiency, thermal inertia & endothermy cold buffering.
        let tol = traits.core.temperature_tolerance_k.max(1.5);
        let insul = srf * 2.5;
        let inertia_boost = 1.0 + 0.06 * allom.thermal_inertia_factor(log_mass).ln().max(0.0);
        let endo_active = endothermy * macro_gate * o2_avail;
        let effective_tol = tol * (1.0 + 0.25 * insul + 0.65 * endo_active) * inertia_boost;
        let peak_efficiency = (REFERENCE_TOLERANCE_K / tol).powf(0.55).min(1.55);

        let raw_delta_t = cell.env.temperature_k - traits.core.optimal_temperature_k;
        let effective_delta_t = if raw_delta_t < 0.0 {
            raw_delta_t * (1.0 - 0.85 * endo_active)
        } else {
            raw_delta_t
        };
        let thermal_fit =
            peak_efficiency * (-0.5 * (effective_delta_t / effective_tol).powi(2)).exp();
        let chill_stress = if effective_delta_t < -tol {
            0.015 * ((-effective_delta_t - tol) / tol) / (1.0 + 0.85 * insul + 2.5 * endo_active)
        } else {
            0.0
        };

        // Endothermy warms internal body kinetics in cold environments at metabolic cost.
        let endo_cold_gap = ((-raw_delta_t).max(0.0) / 25.0).clamp(0.0, 1.5);
        let endothermy_cost = 0.014 * endothermy * (0.35 + 0.65 * endo_cold_gap);
        let t_body = cell.env.temperature_k
            + endo_active * (traits.core.optimal_temperature_k - cell.env.temperature_k).max(0.0);
        let gen_rate = allom.mass_specific_rate(log_mass, t_body);

        // 2. Convex proteome cost + structural burdens & terrestrial gravitational cost.
        let proteome_cost = traits.proteome_cost(allom.allocation_convexity_gamma);
        let armor = if log_mass > -4.0 { defense } else { 0.0 };
        let giant_burden = 0.008 * (log_mass - 2.0).max(0.0);

        let terr_aff = med.clamp(0.0, 1.0);
        let aquatic_aff = (-med).clamp(0.0, 1.0);
        let water_cover = (cell.env.terrain.surface_cover.deep_water
            + cell.env.terrain.surface_cover.shallow_water)
            .clamp(0.0, 1.0);
        let grav_support = (0.35 * loco + 0.65 * loco * redox_suff).clamp(0.0, 1.0);
        let gravity_cost =
            0.036 * terr_aff * (0.20 + 0.80 * macro_gate) * (1.0 - 0.70 * grav_support);
        let habitat_mismatch = 0.075
            * macro_gate
            * (aquatic_aff * (1.0 - water_cover).powf(1.2) + terr_aff * water_cover.powf(1.2));

        let maintenance = self.maintenance_scale
            * (0.012
                + 0.095 * proteome_cost
                + 0.018 * armor.powf(1.5)
                + 0.024 * loco.powf(1.5)
                + endothermy_cost
                + giant_burden
                + gravity_cost);

        // 3. Stoichiometric metabolic pathways with smooth redox bridging.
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
            let o2_inh = 1.0 / (1.0 + (o2 / (0.15 + 0.8 * defense)).powi(2));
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
            let o2_inh = 1.0 / (1.0 + (o2 / (0.25 + 0.5 * defense)).powi(2));
            let demand = 0.050 * frm * ribosome_dilution * thermal_fit * o2_inh * eff_pop;
            let uptake = demand.min(0.40 * om);
            gross_energy += 2.5 * (uptake / eff_pop);
            if pop > 0.0 && uptake > 0.0 {
                out.metabolic_flux.organic_matter_delta -= uptake;
                out.metabolic_flux.co2_delta += 0.75 * uptake;
                out.metabolic_flux.ch4_delta += 0.25 * uptake;
            }
        }

        // 3e. Aerobic respiration: OM + O2 -> CO2 + H2O (high yield + O2-gated locomotion & endothermy bonus).
        if aer > 0.0 {
            let o2_mm = o2 / (o2 + 0.5);
            let o2_forage_bonus = 1.0 + 0.25 * loco * o2_mm + 0.15 * endo_active;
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

        // 4. Redox activation / intracellular ROS penalty + UV stress (terrestrial loses water shelter).
        let uv_norm = (cell.env.uv.surface_uv_wm2 / 100.0).clamp(0.0, 2.5);
        let water_attenuation = (1.0
            - 0.75 * cell.env.terrain.surface_cover.deep_water
            - 0.35 * cell.env.terrain.surface_cover.shallow_water)
            .clamp(0.15, 1.0);
        let uv_exposure = water_attenuation + terr_aff * (1.0 - water_attenuation);
        let internal_ros = 0.28 * oph * oph * (0.4 + 0.6 * light_sat);
        let ambient_ros = 0.045 * o2 / (0.25 + o2) + 0.025 * uv_norm * uv_exposure;
        let ros_penalty = (internal_ros + ambient_ros) * (1.0 - 0.88 * defense);

        let uv_damage = 0.055 * uv_norm * uv_exposure * (1.0 - 0.88 * defense);

        // 5. Local crowding relative to MTE carrying capacity energy baseline (K-selection reserve buffering).
        let k_cap = (allom.carrying_capacity_energy * (80.0 / 120.0)).max(1.0);
        let size_reserve_buffer = 1.0 / (1.0 + 0.05 * (log_mass + 12.0).max(0.0));
        let crowd_stress = 0.045 * (pop / k_cap) * size_reserve_buffer;

        let net_rate = gen_rate
            * (gross_energy
                - maintenance
                - chill_stress
                - ros_penalty
                - uv_damage
                - hypoxia_penalty
                - habitat_mismatch
                - crowd_stress);
        out.net_per_capita_growth = net_rate;

        // Strictly conservative detritus return: only actual mortality returns biomass to OM.
        if pop > 0.0 && net_rate < 0.0 {
            let net_death = (-net_rate).min(2.0) * pop * 0.35;
            out.metabolic_flux.organic_matter_delta += net_death;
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

    #[test]
    fn macroscopic_body_mass_requires_o2_and_strict_detritus_conserves_mass() {
        let mut env_anoxic = EnvState::new(288.0, 0.8);
        env_anoxic.set_gas(GasKey::O2, PositiveF64::new(0.0));
        env_anoxic.organic_matter = PositiveF64::new(20.0);

        let mut env_oxic = env_anoxic.clone();
        env_oxic.set_gas(GasKey::O2, PositiveF64::new(15.0));

        let params = GlobalParams::earth_like();
        let gases = GasRegistry::with_defaults();
        let schema = TraitSchema::with_defaults();
        let mut reg = SpeciesRegistry::new();
        let phylo = PhylogeneticTree::new();

        let macro_sp = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -1.0)
            .with(CoreTrait::HeterotrophyEffort.into(), 0.75)
            .with(CoreTrait::AerobicRedox.into(), 1.0)
            .with(CoreTrait::DefenseInvestment.into(), 0.4)
            .with(CoreTrait::MediumAffinity.into(), -0.8);
        let id = reg.insert(Species::new("macro", macro_sp.clone())).unwrap();
        let bio = BiochemicalEnvInteraction::standard();

        let ctx_anox = make_ctx(&env_anoxic, &params, &gases, &schema, &reg, &phylo);
        let ctx_ox = make_ctx(&env_oxic, &params, &gases, &schema, &reg, &phylo);
        let mut eval_anox = FitnessEval::default();
        let mut eval_ox = FitnessEval::default();
        bio.evaluate_fitness(id, &macro_sp, 10.0, &ctx_anox, &mut eval_anox);
        bio.evaluate_fitness(id, &macro_sp, 10.0, &ctx_ox, &mut eval_ox);

        assert!(eval_anox.net_per_capita_growth < 0.0);
        assert!(eval_ox.net_per_capita_growth > eval_anox.net_per_capita_growth);
        // Mortality returns OM when r < 0; positive-growth heterotrophs do not create free OM.
        assert!(eval_anox.metabolic_flux.organic_matter_delta > 0.0);
        assert!(eval_ox.metabolic_flux.organic_matter_delta <= 0.0);
    }

    #[test]
    fn endothermy_buffers_cold_stress_while_incurring_basal_cost() {
        let mut env_cold = EnvState::new(264.0, 0.7);
        env_cold.set_gas(GasKey::O2, PositiveF64::new(20.0));
        env_cold.organic_matter = PositiveF64::new(20.0);
        let env_warm = {
            let mut e = env_cold.clone();
            e.temperature_k = 285.0;
            e
        };

        let params = GlobalParams::earth_like();
        let gases = GasRegistry::with_defaults();
        let schema = TraitSchema::with_defaults();
        let mut reg = SpeciesRegistry::new();
        let phylo = PhylogeneticTree::new();

        let ecto = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -0.5)
            .with(CoreTrait::OptimalTemperatureK.into(), 285.0)
            .with(CoreTrait::TemperatureToleranceK.into(), 7.5)
            .with(CoreTrait::HeterotrophyEffort.into(), 0.75)
            .with(CoreTrait::AerobicRedox.into(), 0.90)
            .with(CoreTrait::DefenseInvestment.into(), 0.50)
            .with(CoreTrait::LocomotorPower.into(), 0.50)
            .with(CoreTrait::EndothermyEffort.into(), 0.0)
            .with(CoreTrait::MediumAffinity.into(), 0.6);
        let endo = ecto.clone().with(CoreTrait::EndothermyEffort.into(), 0.45);

        let id_ec = reg.insert(Species::new("ecto", ecto.clone())).unwrap();
        let id_en = reg.insert(Species::new("endo", endo.clone())).unwrap();
        let bio = BiochemicalEnvInteraction::standard();

        let ctx_cold = make_ctx(&env_cold, &params, &gases, &schema, &reg, &phylo);
        let ctx_warm = make_ctx(&env_warm, &params, &gases, &schema, &reg, &phylo);
        let mut e_ec_cold = FitnessEval::default();
        let mut e_en_cold = FitnessEval::default();
        let mut e_ec_warm = FitnessEval::default();
        let mut e_en_warm = FitnessEval::default();

        bio.evaluate_fitness(id_ec, &ecto, 10.0, &ctx_cold, &mut e_ec_cold);
        bio.evaluate_fitness(id_en, &endo, 10.0, &ctx_cold, &mut e_en_cold);
        bio.evaluate_fitness(id_ec, &ecto, 10.0, &ctx_warm, &mut e_ec_warm);
        bio.evaluate_fitness(id_en, &endo, 10.0, &ctx_warm, &mut e_en_warm);

        assert!(e_en_cold.net_per_capita_growth > e_ec_cold.net_per_capita_growth);
        assert!(e_ec_warm.net_per_capita_growth > e_en_warm.net_per_capita_growth);
    }
}
