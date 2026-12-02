//! Preconfigured evolutionary scenarios built on `pbma-core` and `pbma-sim`.

use pbma_core::model::{
    CoreTrait, GasKey, PositiveF64, Species, SurfaceCover, TerrainProfile, TraitVector,
    UnevennessHistogram,
};
use pbma_core::{EvolutionConfig, PlanetPhysicsConfig, Result, Topology, World, WorldBuilder};

/// Constructs an anoxic Archean / Great Oxidation Event world with deep oceans,
/// hydrothermal shallow shelves (`H2`/`CO2` vents), and continental landmasses,
/// seeded with anaerobic methanogens and anoxygenic phototrophs.
///
/// # Errors
/// Returns [`pbma_core::Error`] if dimensions are zero or parameters fail validation.
pub fn early_earth_goe_world(
    width: u32,
    height: u32,
    seed: u64,
) -> Result<(World, PlanetPhysicsConfig, EvolutionConfig)> {
    let methanogen = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 295.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 14.0)
        .with(CoreTrait::MethanogenesisEffort.into(), 0.75)
        .with(CoreTrait::OxidativeDefense.into(), 0.05)
        .with(CoreTrait::UvShielding.into(), 0.15)
        .with(CoreTrait::BodyMass.into(), 0.25);

    let anoxy_photo = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 296.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 11.0)
        .with(CoreTrait::AnoxygenicPhototrophy.into(), 0.70)
        .with(CoreTrait::OxidativeDefense.into(), 0.20)
        .with(CoreTrait::UvShielding.into(), 0.35)
        .with(CoreTrait::BodyMass.into(), 0.20);

    let world = WorldBuilder::new(width, height)
        .topology(Topology::Planetary)
        .day_length(0)
        .latitudinal_temperature(302.0, 265.0)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::CO2, 12.0)
        .gas(GasKey::CH4, 2.0)
        .gas(GasKey::H2O, 2.5)
        .gas(GasKey::H2, 1.2)
        .gas(GasKey::O2, 0.0)
        .gas(GasKey::O3, 0.0)
        .organic_matter(5.0)
        .init_terrain(|x, y, w, h, terrain| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let fy = f64::from(y) / f64::from(h.max(1));
            let ridge = ((fx * std::f64::consts::TAU * 2.0).sin() * 0.5 + 0.5)
                * ((fy * std::f64::consts::PI).sin());
            if ridge > 0.65 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 0.1,
                        lowland: 0.6,
                        highland: 0.25,
                        alpine: 0.05,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.4,
                        rolling: 0.4,
                        rugged: 0.15,
                        steep: 0.05,
                    },
                    mean_elevation_m: 350.0 * ridge,
                    shelter_cover: 0.25,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.0,
                };
            } else if ridge > 0.30 {
                // Shallow coastal shelves with hydrothermal vents.
                let vent = ((x + y) % 5 == 0) as u8 as f64;
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::shallow_sea(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -40.0,
                    shelter_cover: 0.20,
                    hydrothermal_h2_flux: 0.12 * vent,
                    hydrothermal_co2_flux: 0.08 * vent,
                };
            } else {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::deep_ocean(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -2000.0,
                    shelter_cover: 0.10,
                    hydrothermal_h2_flux: 0.05,
                    hydrothermal_co2_flux: 0.03,
                };
            }
        })
        .seed_species(Species::new("methanogen", methanogen), |x, y, w, h| {
            if x < w && y > h / 4 && y < (3 * h) / 4 {
                25.0
            } else {
                5.0
            }
        })
        .seed_species(Species::new("anoxyphoto", anoxy_photo), |x, y, w, h| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let fy = f64::from(y) / f64::from(h.max(1));
            if (0.2..0.8).contains(&fx) && (0.25..0.75).contains(&fy) {
                18.0
            } else {
                0.0
            }
        })
        .build()?;

    let physics = PlanetPhysicsConfig::earth_like();
    let evolution = EvolutionConfig {
        seed,
        ..EvolutionConfig::standard()
    };
    Ok((world, physics, evolution))
}

/// Constructs an oxygenated rugged highland/archipelago world for studying
/// thermal insulation exaptation (`integument_area`), aerodynamic wind-coupled
/// dispersal, and allometric predator-prey coevolution.
///
/// # Errors
/// Returns [`pbma_core::Error`] if dimensions are zero or parameters fail validation.
pub fn rugged_radiation_world(
    width: u32,
    height: u32,
    seed: u64,
) -> Result<(World, PlanetPhysicsConfig, EvolutionConfig)> {
    let proto_glider = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 284.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 10.0)
        .with(CoreTrait::AerobicRespiration.into(), 0.70)
        .with(CoreTrait::OxidativeDefense.into(), 0.60)
        .with(CoreTrait::BodyMass.into(), 0.45)
        .with(CoreTrait::IntegumentArea.into(), 0.35)
        .with(CoreTrait::LocomotorPower.into(), 0.45);

    let armored_predator = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 290.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 12.0)
        .with(CoreTrait::AerobicRespiration.into(), 0.55)
        .with(CoreTrait::PredationEffort.into(), 0.70)
        .with(CoreTrait::OxidativeDefense.into(), 0.50)
        .with(CoreTrait::BodyMass.into(), 3.2)
        .with(CoreTrait::ArmorInvestment.into(), 0.45)
        .with(CoreTrait::LocomotorPower.into(), 0.40);

    let world = WorldBuilder::new(width, height)
        .topology(Topology::Planetary)
        .day_length(0)
        .latitudinal_temperature(298.0, 255.0)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::O2, 20.5)
        .gas(GasKey::CO2, 0.8)
        .gas(GasKey::H2O, 1.5)
        .gas(GasKey::O3, 0.45)
        .organic_matter(8.0)
        .init_terrain(|x, y, w, h, terrain| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let fy = f64::from(y) / f64::from(h.max(1));
            let elev = ((fx * std::f64::consts::TAU * 3.0).cos() * 0.5 + 0.5)
                * ((fy * std::f64::consts::TAU * 2.0).sin() * 0.5 + 0.5);
            if elev > 0.65 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 0.0,
                        lowland: 0.15,
                        highland: 0.55,
                        alpine: 0.30,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.1,
                        rolling: 0.25,
                        rugged: 0.40,
                        steep: 0.25,
                    },
                    mean_elevation_m: 1800.0 * elev,
                    shelter_cover: 0.45,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.0,
                };
            } else {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.10,
                        shallow_water: 0.20,
                        lowland: 0.55,
                        highland: 0.15,
                        alpine: 0.0,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.5,
                        rolling: 0.35,
                        rugged: 0.10,
                        steep: 0.05,
                    },
                    mean_elevation_m: 120.0 * elev,
                    shelter_cover: 0.20,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.0,
                };
            }
        })
        .init_env(|x, _, w, _, _, _, env| {
            // Seed gentle initial pressure variation to drive trade winds.
            let fx = f64::from(x) / f64::from(w.max(1));
            let extra = 2.0 * (fx * std::f64::consts::TAU).sin().max(0.0);
            env.set_gas(GasKey::N2, PositiveF64::new(78.0 + extra));
        })
        .seed_species_everywhere(Species::new("proto_glider", proto_glider), 24.0)
        .seed_species(
            Species::new("armored_predator", armored_predator),
            |x, y, _, _| if (x + y) % 3 == 0 { 8.0 } else { 0.0 },
        )
        .build()?;

    let physics = PlanetPhysicsConfig::earth_like();
    let evolution = EvolutionConfig {
        seed,
        ..EvolutionConfig::standard()
    };
    Ok((world, physics, evolution))
}
