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
        .with(CoreTrait::ChemotrophyEffort.into(), 0.75)
        .with(CoreTrait::AerobicRedox.into(), 0.05)
        .with(CoreTrait::DefenseInvestment.into(), 0.15)
        .with(CoreTrait::LogBodyMass.into(), -12.0);

    let anoxy_photo = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 296.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 11.0)
        .with(CoreTrait::PhototrophyEffort.into(), 0.70)
        .with(CoreTrait::AerobicRedox.into(), 0.05)
        .with(CoreTrait::DefenseInvestment.into(), 0.30)
        .with(CoreTrait::LogBodyMass.into(), -12.0);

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

/// Pair of scenario bundles contrasting a spatially uniform hyperoptimal world
/// against a harsh, latitudinally and topographically heterogeneous world.
pub type BiodiversityContrastWorlds = (
    (World, PlanetPhysicsConfig, EvolutionConfig),
    (World, PlanetPhysicsConfig, EvolutionConfig),
);

/// Builds matched **hyperoptimal** and **harsh heterogeneous** worlds seeded
/// with identical founder lineages (`mesophile_photo`, `thermophile_photo`,
/// `cryophile_hetero`, `vent_methanogen`) to evaluate Hypotheses H1--H3.
///
/// # Errors
/// Returns [`pbma_core::Error`] if dimensions are zero or parameters fail validation.
pub fn hyperoptimal_vs_harsh_worlds(
    width: u32,
    height: u32,
    seed: u64,
) -> Result<BiodiversityContrastWorlds> {
    let lineages = [
        (
            "mesophile_photo",
            TraitVector::default()
                .with(CoreTrait::OptimalTemperatureK.into(), 292.0)
                .with(CoreTrait::TemperatureToleranceK.into(), 11.0)
                .with(CoreTrait::PhototrophyEffort.into(), 0.72)
                .with(CoreTrait::AerobicRedox.into(), 0.90)
                .with(CoreTrait::DefenseInvestment.into(), 0.55)
                .with(CoreTrait::LogBodyMass.into(), -12.0),
        ),
        (
            "thermophile_photo",
            TraitVector::default()
                .with(CoreTrait::OptimalTemperatureK.into(), 305.0)
                .with(CoreTrait::TemperatureToleranceK.into(), 8.0)
                .with(CoreTrait::PhototrophyEffort.into(), 0.65)
                .with(CoreTrait::AerobicRedox.into(), 0.05)
                .with(CoreTrait::DefenseInvestment.into(), 0.40)
                .with(CoreTrait::LogBodyMass.into(), -12.0),
        ),
        (
            "cryophile_hetero",
            TraitVector::default()
                .with(CoreTrait::OptimalTemperatureK.into(), 272.0)
                .with(CoreTrait::TemperatureToleranceK.into(), 9.0)
                .with(CoreTrait::HeterotrophyEffort.into(), 0.70)
                .with(CoreTrait::AerobicRedox.into(), 0.90)
                .with(CoreTrait::DefenseInvestment.into(), 0.55)
                .with(CoreTrait::SurfaceExchange.into(), 0.35)
                .with(CoreTrait::LogBodyMass.into(), -11.5),
        ),
        (
            "vent_methanogen",
            TraitVector::default()
                .with(CoreTrait::OptimalTemperatureK.into(), 296.0)
                .with(CoreTrait::TemperatureToleranceK.into(), 12.0)
                .with(CoreTrait::ChemotrophyEffort.into(), 0.75)
                .with(CoreTrait::AerobicRedox.into(), 0.05)
                .with(CoreTrait::DefenseInvestment.into(), 0.20)
                .with(CoreTrait::LogBodyMass.into(), -12.0),
        ),
    ];

    // 1. Hyperoptimal world: benign, spatially uniform lowland & climate.
    let mut hyper_builder = WorldBuilder::new(width, height)
        .topology(Topology::Toroidal)
        .day_length(0)
        .temperature_and_light(292.0, 0.85)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::O2, 18.0)
        .gas(GasKey::CO2, 16.0)
        .gas(GasKey::H2O, 8.0)
        .gas(GasKey::H2, 6.0)
        .gas(GasKey::O3, 0.8)
        .organic_matter(24.0)
        .init_terrain(|_, _, _, _, terrain| {
            *terrain = TerrainProfile {
                hydrothermal_h2_flux: 0.08,
                hydrothermal_co2_flux: 0.08,
                ..TerrainProfile::flat_lowland()
            };
        });
    for (name, traits) in &lineages {
        hyper_builder =
            hyper_builder.seed_species_everywhere(Species::new(*name, traits.clone()), 12.0);
    }
    let hyper_world = hyper_builder.build()?;
    let hyper_physics = PlanetPhysicsConfig {
        thermal_relaxation_rate: 0.0,
        thermal_diffusion_rate: 0.15,
        ..PlanetPhysicsConfig::earth_like()
    };
    let hyper_evo = EvolutionConfig {
        seed,
        trait_jump_probability: 0.001,
        max_live_species: 128,
        ..EvolutionConfig::standard()
    };

    // 2. Harsh heterogeneous world: steep equator-to-pole gradient, rugged alpine ridges & deep seas.
    let mut harsh_builder = WorldBuilder::new(width, height)
        .topology(Topology::Planetary)
        .day_length(0)
        .latitudinal_temperature(308.0, 250.0)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::O2, 14.0)
        .gas(GasKey::CO2, 10.0)
        .gas(GasKey::H2O, 4.0)
        .gas(GasKey::H2, 1.5)
        .gas(GasKey::O3, 0.35)
        .organic_matter(10.0)
        .init_terrain(|x, y, w, h, terrain| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let fy = f64::from(y) / f64::from(h.max(1));
            let crest = ((fx * std::f64::consts::TAU * 2.0).sin() * 0.5 + 0.5)
                * ((fy * std::f64::consts::TAU).cos() * 0.5 + 0.5);
            if crest > 0.62 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 0.0,
                        lowland: 0.15,
                        highland: 0.45,
                        alpine: 0.40,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.10,
                        rolling: 0.20,
                        rugged: 0.40,
                        steep: 0.30,
                    },
                    mean_elevation_m: 1900.0 * crest,
                    shelter_cover: 0.45,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.0,
                };
            } else if crest > 0.25 {
                *terrain = TerrainProfile::flat_lowland();
            } else {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::deep_ocean(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -2200.0,
                    shelter_cover: 0.10,
                    hydrothermal_h2_flux: 0.08,
                    hydrothermal_co2_flux: 0.04,
                };
            }
        });
    for (idx, (name, traits)) in lineages.iter().enumerate() {
        let quadrant = idx;
        harsh_builder =
            harsh_builder.seed_species(Species::new(*name, traits.clone()), move |x, y, w, h| {
                let right = x >= w / 2;
                let bottom = y >= h / 2;
                let cell_q = (usize::from(bottom) * 2) + usize::from(right);
                if cell_q == quadrant { 22.0 } else { 0.0 }
            });
    }
    let harsh_world = harsh_builder.build()?;
    let harsh_physics = PlanetPhysicsConfig::earth_like();
    let harsh_evo = EvolutionConfig {
        seed,
        max_live_species: 128,
        ..EvolutionConfig::standard()
    };

    Ok((
        (hyper_world, hyper_physics, hyper_evo),
        (harsh_world, harsh_physics, harsh_evo),
    ))
}

/// Constructs an oxygenated prehistoric rugged highland/lowland archipelago world
/// with primary-producer `flora`, unfeathered terrestrial `proto_saurian`
/// browsers, and heavy `apex_saurian` predators to inspect insulation exaptation
/// (`integument_area`), mass reduction, and aerodynamic glide emergence.
///
/// # Errors
/// Returns [`pbma_core::Error`] if dimensions are zero or parameters fail validation.
pub fn prehistoric_exaptation_world(
    width: u32,
    height: u32,
    seed: u64,
) -> Result<(World, PlanetPhysicsConfig, EvolutionConfig)> {
    let flora = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 289.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 18.0)
        .with(CoreTrait::PhototrophyEffort.into(), 0.78)
        .with(CoreTrait::AerobicRedox.into(), 0.90)
        .with(CoreTrait::DefenseInvestment.into(), 0.62)
        .with(CoreTrait::LogBodyMass.into(), -11.5);

    // Unfeathered terrestrial ancestor (`surface_exchange = 0.05`).
    let proto_saurian = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 286.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 10.0)
        .with(CoreTrait::HeterotrophyEffort.into(), 0.78)
        .with(CoreTrait::AerobicRedox.into(), 0.90)
        .with(CoreTrait::DefenseInvestment.into(), 0.40)
        .with(CoreTrait::LogBodyMass.into(), 0.2)
        .with(CoreTrait::SurfaceExchange.into(), 0.05)
        .with(CoreTrait::LocomotorPower.into(), 0.30)
        .with(CoreTrait::MediumAffinity.into(), 0.8);

    let apex_saurian = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 292.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 12.0)
        .with(CoreTrait::HeterotrophyEffort.into(), 0.62)
        .with(CoreTrait::AerobicRedox.into(), 0.90)
        .with(CoreTrait::PredationEffort.into(), 0.72)
        .with(CoreTrait::DefenseInvestment.into(), 0.52)
        .with(CoreTrait::LogBodyMass.into(), 0.7)
        .with(CoreTrait::SurfaceExchange.into(), 0.05)
        .with(CoreTrait::LocomotorPower.into(), 0.35)
        .with(CoreTrait::MediumAffinity.into(), 0.8);

    let world = WorldBuilder::new(width, height)
        .topology(Topology::Planetary)
        .day_length(0)
        .latitudinal_temperature(296.0, 256.0)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::O2, 22.0)
        .gas(GasKey::CO2, 8.0)
        .gas(GasKey::H2O, 4.0)
        .gas(GasKey::O3, 0.75)
        .organic_matter(22.0)
        .init_terrain(|x, y, w, h, terrain| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let fy = f64::from(y) / f64::from(h.max(1));
            let mountain = ((fx * std::f64::consts::TAU * 2.0).sin() * 0.5 + 0.5)
                * ((fy * std::f64::consts::PI).sin());
            if mountain > 0.58 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 0.0,
                        lowland: 0.15,
                        highland: 0.55,
                        alpine: 0.30,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.08,
                        rolling: 0.22,
                        rugged: 0.42,
                        steep: 0.28,
                    },
                    mean_elevation_m: 1650.0 * mountain,
                    shelter_cover: 0.45,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.02,
                };
            } else if mountain > 0.22 {
                *terrain = TerrainProfile {
                    hydrothermal_co2_flux: 0.03,
                    ..TerrainProfile::flat_lowland()
                };
            } else {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::shallow_sea(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -45.0,
                    shelter_cover: 0.15,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.04,
                };
            }
        })
        .init_env(|x, _, w, _, _, _, env| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let grad = 3.0 * (fx * std::f64::consts::TAU).sin().max(0.0);
            env.set_gas(GasKey::N2, PositiveF64::new(78.0 + grad));
        })
        .seed_species_everywhere(Species::new("flora", flora), 45.0)
        .seed_species(
            Species::new("proto_saurian", proto_saurian),
            |x, _, w, _| {
                if x < (2 * w) / 3 { 24.0 } else { 4.0 }
            },
        )
        .seed_species(Species::new("apex_saurian", apex_saurian), |x, y, _, _| {
            if (x + y).is_multiple_of(3) { 8.0 } else { 0.0 }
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
/// thermal insulation exaptation (`surface_exchange`), aerodynamic wind-coupled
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
        .with(CoreTrait::HeterotrophyEffort.into(), 0.70)
        .with(CoreTrait::AerobicRedox.into(), 0.90)
        .with(CoreTrait::DefenseInvestment.into(), 0.55)
        .with(CoreTrait::LogBodyMass.into(), -0.35)
        .with(CoreTrait::SurfaceExchange.into(), 0.35)
        .with(CoreTrait::LocomotorPower.into(), 0.45)
        .with(CoreTrait::MediumAffinity.into(), 0.8);

    let armored_predator = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 290.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 12.0)
        .with(CoreTrait::HeterotrophyEffort.into(), 0.55)
        .with(CoreTrait::AerobicRedox.into(), 0.90)
        .with(CoreTrait::PredationEffort.into(), 0.70)
        .with(CoreTrait::DefenseInvestment.into(), 0.50)
        .with(CoreTrait::LogBodyMass.into(), 0.5)
        .with(CoreTrait::LocomotorPower.into(), 0.40)
        .with(CoreTrait::MediumAffinity.into(), 0.8);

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

/// Constructs a 5,000-tick deep-time evolutionary biosphere world starting with
/// anoxic Archean oceans, hydrothermal shelves, closed silicate weathering
/// (`weathering_enabled = true`), and continental/highland terrain with wind.
///
/// Seeded exclusively with primitive anaerobic microbes (`log_body_mass = -13.0`,
/// `medium_affinity = -0.95`), calibrated with `microevolution_stride = 4` so a
/// single continuous run spans GOE oxygenation, aquatic macrofauna expansion,
/// terrestrial colonization, and small endothermic gliders/fliers without
/// climate runaway.
///
/// # Errors
/// Returns [`pbma_core::Error`] if dimensions are zero or parameters fail validation.
pub fn deep_time_biosphere_world(
    width: u32,
    height: u32,
    seed: u64,
) -> Result<(World, PlanetPhysicsConfig, EvolutionConfig)> {
    let archean_microbe = TraitVector::default()
        .with(CoreTrait::LogBodyMass.into(), -13.0)
        .with(CoreTrait::OptimalTemperatureK.into(), 294.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 12.0)
        .with(CoreTrait::ChemotrophyEffort.into(), 0.72)
        .with(CoreTrait::PhototrophyEffort.into(), 0.0)
        .with(CoreTrait::HeterotrophyEffort.into(), 0.0)
        .with(CoreTrait::AerobicRedox.into(), 0.05)
        .with(CoreTrait::DefenseInvestment.into(), 0.15)
        .with(CoreTrait::MediumAffinity.into(), -0.95);

    let world = WorldBuilder::new(width, height)
        .topology(Topology::Planetary)
        .day_length(0)
        .latitudinal_temperature(302.0, 260.0)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::CO2, 22.0)
        .gas(GasKey::CH4, 3.5)
        .gas(GasKey::H2O, 6.0)
        .gas(GasKey::H2, 1.2)
        .gas(GasKey::O2, 0.0)
        .gas(GasKey::O3, 0.0)
        .organic_matter(10.0)
        .init_terrain(|x, y, w, h, terrain| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let fy = f64::from(y) / f64::from(h.max(1));
            let ridge = ((fx * std::f64::consts::TAU * 2.0).sin() * 0.5 + 0.5)
                * ((fy * std::f64::consts::PI).sin());
            if ridge > 0.72 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 0.0,
                        lowland: 0.25,
                        highland: 0.50,
                        alpine: 0.25,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.10,
                        rolling: 0.25,
                        rugged: 0.40,
                        steep: 0.25,
                    },
                    mean_elevation_m: 1650.0 * ridge,
                    shelter_cover: 0.42,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.08,
                };
            } else if ridge > 0.52 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 0.25,
                        lowland: 0.65,
                        highland: 0.10,
                        alpine: 0.0,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.55,
                        rolling: 0.30,
                        rugged: 0.10,
                        steep: 0.05,
                    },
                    mean_elevation_m: 180.0 * ridge,
                    shelter_cover: 0.28,
                    hydrothermal_h2_flux: 0.0,
                    hydrothermal_co2_flux: 0.08,
                };
            } else if ridge > 0.26 {
                let vent = if (x + y).is_multiple_of(4) {
                    0.10
                } else {
                    0.03
                };
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::shallow_sea(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -40.0,
                    shelter_cover: 0.20,
                    hydrothermal_h2_flux: vent,
                    hydrothermal_co2_flux: 0.14,
                };
            } else {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::deep_ocean(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -2200.0,
                    shelter_cover: 0.10,
                    hydrothermal_h2_flux: 0.05,
                    hydrothermal_co2_flux: 0.10,
                };
            }
        })
        .init_env(|x, _, w, _, _, _, env| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let grad = 2.0 * (fx * std::f64::consts::TAU).sin().max(0.0);
            env.set_gas(GasKey::N2, PositiveF64::new(78.0 + grad));
        })
        .seed_species(
            Species::new("archean_microbe", archean_microbe),
            |_, y, _, h| {
                let fy = f64::from(y) / f64::from(h.max(1));
                if (0.15..0.85).contains(&fy) {
                    22.0
                } else {
                    6.0
                }
            },
        )
        .build()?;

    let physics = PlanetPhysicsConfig {
        weathering_enabled: true,
        silicate_weathering_rate: 0.00145,
        ..PlanetPhysicsConfig::earth_like()
    };
    let evolution = EvolutionConfig {
        seed,
        dt_evo: 5.0,
        microevolution_stride: 4,
        trait_jump_probability: 0.035,
        mutation_variance_rate: 0.020,
        selection_rate: 0.32,
        speciation_threshold: 0.85,
        max_live_species: 128,
        gradient_estimator: pbma_core::GradientEstimator::SpsaPerturbation,
        ..EvolutionConfig::standard()
    };
    Ok((world, physics, evolution))
}
