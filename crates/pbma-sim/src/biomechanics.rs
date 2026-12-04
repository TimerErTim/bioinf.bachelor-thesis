//! Biomechanical and aerodynamic dispersal adapter implementing [`MigrationPolicy`].
//!
//! Combines overcrowding emigration pressure (scaled by `AllometricBaseParams`),
//! `O2`-gated active locomotion, `MediumAffinity` habitat matching (`water_cover`
//! vs. terrestrial terrain), `TerrainProfile::traversability()`, and neighbor
//! crowding avoidance (`CellContext::neighbor_biomass`), smoothly unlocked into
//! terrain-bypassing, `WindVector`-coupled dispersal as
//! `CoreTraits::glide_factor(air_density, gravity)` rises.

use pbma_core::Direction;
use pbma_core::model::GasKey;
use pbma_core::ports::{CellContext, Flux, MigrationPolicy};

/// Biomechanical and wind-coupled dispersal policy.
#[derive(Debug, Clone, Copy)]
pub struct BiomechanicsMigration {
    /// Base emigration fraction of excess crowded biomass.
    pub overcrowding_rate: f64,
    /// Active dispersal rate scaled by `O2`-gated `locomotor_power` and MTE speed scaling.
    pub active_dispersal_rate: f64,
}

impl BiomechanicsMigration {
    /// Default calibrated biomechanical migration policy.
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            overcrowding_rate: 0.35,
            active_dispersal_rate: 0.06,
        }
    }
}

impl Default for BiomechanicsMigration {
    fn default() -> Self {
        Self::standard()
    }
}

impl MigrationPolicy for BiomechanicsMigration {
    fn fluxes(&self, cell: &CellContext<'_>, out: &mut Vec<Flux>) {
        if cell.populations.is_empty() {
            return;
        }
        let allom = &cell.params.allometry;
        let o2 = cell.env.gas(GasKey::O2).value();
        let o2_gate = o2 / (o2 + 0.4);
        let air_density = cell.env.pressure.air_density_kg_m3;
        let gravity = cell.params.gravity();
        let src_trav = cell.env.terrain.traversability();
        let cap = allom.carrying_capacity_energy.max(1.0);
        let crowd_thresh = 0.42 * cap;

        for (species, pop) in cell.populations {
            let amount = pop.amount.value();
            if amount <= 0.0 {
                continue;
            }
            let Ok(def) = cell.registry.get(*species) else {
                continue;
            };
            let eff_core = def
                .traits
                .effective_core(&pop.trait_mean_offset, cell.trait_schema);

            let crowd_frac = if amount > crowd_thresh {
                self.overcrowding_rate * ((amount - crowd_thresh) / amount)
            } else {
                0.0
            };

            let speed_raw = allom.dispersal_speed_factor(eff_core.log_body_mass);
            let speed_scale = (0.8 + 0.14 * speed_raw.ln().max(0.0)).clamp(0.5, 2.5);
            let active_frac = self.active_dispersal_rate
                * speed_scale
                * eff_core.locomotor_power.clamp(0.0, 1.0)
                * (0.25 + 0.75 * o2_gate);

            let glide = eff_core.glide_factor(air_density, gravity);
            let total_departing = (amount * (crowd_frac + active_frac).clamp(0.0, 0.75))
                * (0.35 + 0.65 * (src_trav + glide * (1.0 - src_trav)));

            if total_departing <= 1e-12 {
                continue;
            }

            let terr_aff = eff_core.medium_affinity.clamp(-1.0, 1.0);
            let aquatic_pref = (-terr_aff).clamp(0.0, 1.0);
            let land_pref = terr_aff.clamp(0.0, 1.0);
            let macro_gate = 1.0 / (1.0 + (-(eff_core.log_body_mass + 6.0) / 0.8).exp());

            let mut weights = [0.0_f64; 8];
            let mut weight_sum = 0.0_f64;
            for (idx, (dir, base_w, neighbor)) in cell.neighbors.iter_weighted().enumerate() {
                let dst_trav = neighbor.terrain.traversability();
                let ground_trav = (src_trav * dst_trav).sqrt();
                let eff_trav = ground_trav + glide * (1.0 - ground_trav);

                let dst_water = (neighbor.terrain.surface_cover.deep_water
                    + neighbor.terrain.surface_cover.shallow_water)
                    .clamp(0.0, 1.0);
                let dst_land = 1.0 - dst_water;
                let habitat_match =
                    1.0 - 0.65 * macro_gate * (aquatic_pref * dst_land + land_pref * dst_water);

                let nb_mass = cell.neighbor_biomass.get(dir).max(0.0);
                let crowd_avoid = 1.0 / (1.0 + 0.5 * (nb_mass / cap));

                let wind_align = cell.env.wind.projection_along(dir) / 8.0;
                let wind_bias = (1.0 + 2.5 * glide * wind_align).max(0.05);

                let w = base_w * eff_trav * habitat_match.max(0.1) * crowd_avoid * wind_bias;
                weights[idx] = w;
                weight_sum += w;
            }

            if weight_sum <= 1e-12 {
                continue;
            }

            for (idx, dir) in Direction::ALL.into_iter().enumerate() {
                let flux_amt = total_departing * (weights[idx] / weight_sum);
                if flux_amt > 1e-12 {
                    out.push(Flux {
                        from_x: cell.x,
                        from_y: cell.y,
                        direction: dir,
                        species: *species,
                        amount: flux_amt,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbma_core::grid::MooreNeighbors;
    use pbma_core::model::{
        AmbientPressure, CoreTrait, EnvState, GasRegistry, GlobalParams, Insolation, Population,
        PositiveF64, Species, TerrainProfile, TraitSchema, TraitVector, UnevennessHistogram,
        WindVector,
    };
    use pbma_core::{PhylogeneticTree, SpeciesRegistry};

    #[test]
    fn high_glide_factor_bypasses_rugged_terrain_and_couples_to_wind() {
        let mut env = EnvState::new(288.0, 0.8);
        env.set_gas(GasKey::O2, PositiveF64::new(21.0));
        env.pressure = AmbientPressure::EARTH_SEA_LEVEL;
        env.wind = WindVector {
            east_ms: 15.0,
            north_ms: 0.0,
        };
        env.terrain = TerrainProfile {
            unevenness: UnevennessHistogram {
                flat: 0.0,
                rolling: 0.0,
                rugged: 0.2,
                steep: 0.8,
            },
            ..TerrainProfile::flat_lowland()
        };

        let params = GlobalParams::earth_like();
        let gases = GasRegistry::with_defaults();
        let schema = TraitSchema::with_defaults();
        let mut reg = SpeciesRegistry::new();
        let phylo = PhylogeneticTree::new();

        let walker = reg
            .insert(Species::new(
                "walker",
                TraitVector::default()
                    .with(CoreTrait::LogBodyMass.into(), 0.7) // 5 kg
                    .with(CoreTrait::SurfaceExchange.into(), 0.0)
                    .with(CoreTrait::LocomotorPower.into(), 0.7)
                    .with(CoreTrait::MediumAffinity.into(), 0.8),
            ))
            .unwrap();
        let flyer = reg
            .insert(Species::new(
                "flyer",
                TraitVector::default()
                    .with(CoreTrait::LogBodyMass.into(), -1.1) // 0.08 kg
                    .with(CoreTrait::SurfaceExchange.into(), 0.9)
                    .with(CoreTrait::LocomotorPower.into(), 0.9)
                    .with(CoreTrait::MediumAffinity.into(), 0.9),
            ))
            .unwrap();

        let mut pops = vec![
            (walker, Population::new(PositiveF64::new(150.0), 0)),
            (flyer, Population::new(PositiveF64::new(150.0), 0)),
        ];
        pops.sort_by_key(|(id, _)| id.raw);

        let ctx = CellContext {
            x: 1,
            y: 1,
            width: 3,
            height: 3,
            tick: 0,
            latitude_rad: 0.0,
            longitude_rad: 0.0,
            insolation: Insolation {
                cos_zenith: 1.0,
                toa_flux_wm2: 1000.0,
                normalized_light: 0.8,
                toa_uv_wm2: 50.0,
            },
            env: &env,
            neighbors: MooreNeighbors::uniform(&env),
            neighbor_biomass: MooreNeighbors::uniform(&0.0),
            populations: &pops,
            params: &params,
            gases: &gases,
            trait_schema: &schema,
            registry: &reg,
            phylogeny: &phylo,
        };

        let mut fluxes = Vec::new();
        BiomechanicsMigration::standard().fluxes(&ctx, &mut fluxes);

        let walker_total: f64 = fluxes
            .iter()
            .filter(|f| f.species == walker)
            .map(|f| f.amount)
            .sum();
        let flyer_east: f64 = fluxes
            .iter()
            .filter(|f| f.species == flyer && f.direction == Direction::East)
            .map(|f| f.amount)
            .sum();
        let flyer_west: f64 = fluxes
            .iter()
            .filter(|f| f.species == flyer && f.direction == Direction::West)
            .map(|f| f.amount)
            .sum();
        let flyer_total: f64 = fluxes
            .iter()
            .filter(|f| f.species == flyer)
            .map(|f| f.amount)
            .sum();

        assert!(flyer_total > walker_total * 1.5);
        assert!(flyer_east > flyer_west * 3.0);
    }
}
