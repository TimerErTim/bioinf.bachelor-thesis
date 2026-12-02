//! Core kernel invariants: core planetary mass conservation across diffusion
//! and wind advection, parallel vs sequential bit-exact determinism, and
//! extensible gas/trait registries.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use pbma_core::grid::coords::Topology;
use pbma_core::model::{
    CoreTrait, CustomGasId, CustomTraitId, EnvState, GasDef, GasKey, GasRegistry, PlanetParams,
    PositiveF64, Species, SpeciesId, SurfaceCover, TerrainProfile, TraitDef, TraitKey, TraitVector,
    UnevennessHistogram, compute_ambient_pressure, radiative_equilibrium_temperature,
};
use pbma_core::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, Flux, MigrationPolicy, Recorder,
    SpeciesInteraction, SpeciesInteractionEffect,
};
use pbma_core::{
    CardinalDirection, EvolutionConfig, PlanetPhysicsConfig, TickDriver, World, WorldBuilder,
};

struct SimpleEnvInteraction;

impl EnvironmentInteraction for SimpleEnvInteraction {
    fn evaluate_fitness(
        &self,
        _species: SpeciesId,
        traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        let diff = (cell.env.temperature_k - traits.core.optimal_temperature_k)
            / traits.core.temperature_tolerance_k.max(1.0);
        let temp_fit = (-0.5 * diff * diff).exp();
        let rate = 0.12 * cell.env.light * temp_fit * (1.0 - population_amount / 200.0);
        out.net_per_capita_growth = rate;
    }
}

struct NoSpeciesInteraction;

impl SpeciesInteraction for NoSpeciesInteraction {
    fn interact(&self, cell: &CellContext<'_>, out_effects: &mut Vec<SpeciesInteractionEffect>) {
        out_effects.clear();
        out_effects.resize(cell.populations.len(), SpeciesInteractionEffect::default());
    }
}

struct CardinalMigration;

impl MigrationPolicy for CardinalMigration {
    fn fluxes(&self, cell: &CellContext<'_>, out: &mut Vec<Flux>) {
        for (id, pop) in cell.populations {
            let Ok(def) = cell.registry.get(*id) else {
                continue;
            };
            let thresh = def.traits.core.crowding_threshold;
            if pop.amount.value() > thresh {
                let excess = (pop.amount.value() - thresh) * 0.25;
                for cdir in CardinalDirection::ALL {
                    out.push(Flux {
                        from_x: cell.x,
                        from_y: cell.y,
                        direction: cdir.as_direction(),
                        species: *id,
                        amount: excess,
                    });
                }
            }
        }
    }
}

struct HashRecorder {
    hasher: Rc<RefCell<std::collections::hash_map::DefaultHasher>>,
}

impl Recorder for HashRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        let mut h = self.hasher.borrow_mut();
        tick.hash(&mut *h);
        for (x, y, cell) in world.grid().iter_row_major() {
            x.hash(&mut *h);
            y.hash(&mut *h);
            cell.env.temperature_k.to_bits().hash(&mut *h);
            cell.env.light.to_bits().hash(&mut *h);
            cell.env.uv.surface_uv_wm2.to_bits().hash(&mut *h);
            cell.env.pressure.total_pa.to_bits().hash(&mut *h);
            cell.env.wind.east_ms.to_bits().hash(&mut *h);
            cell.env.wind.north_ms.to_bits().hash(&mut *h);
            cell.env.organic_matter.value().to_bits().hash(&mut *h);
            for (_, amt) in cell.env.atmosphere.iter() {
                amt.value().to_bits().hash(&mut *h);
            }
            for (sid, pop) in &cell.populations {
                sid.raw.hash(&mut *h);
                pop.amount.value().to_bits().hash(&mut *h);
                for t in CoreTrait::ALL {
                    pop.trait_mean_offset.core.get(t).to_bits().hash(&mut *h);
                    pop.trait_variance.core.get(t).to_bits().hash(&mut *h);
                }
            }
        }
    }
}

#[test]
fn core_diffusion_and_wind_advection_conserve_gas_mass_across_all_topologies() {
    for topology in [Topology::Clamped, Topology::Planetary, Topology::Toroidal] {
        let mut world = WorldBuilder::new(17, 13)
            .topology(topology)
            .latitudinal_temperature(310.0, 255.0)
            .init_env(|x, y, _, _, _, _, env| {
                env.set_gas(GasKey::N2, PositiveF64::new(60.0 + f64::from(x * 3 + y)));
                env.set_gas(GasKey::CO2, PositiveF64::new(2.0 + f64::from(y)));
                env.pressure.total_pa = (62.0 + f64::from(x * 3 + y * 2)) * 1_000.0;
                env.wind.east_ms = 4.5;
                env.wind.north_ms = -2.0;
            })
            .build()
            .unwrap();

        let initial_mass: f64 = world.cells().iter().map(|c| c.env.total_gas_mass()).sum();
        let hasher = Rc::new(RefCell::new(
            std::collections::hash_map::DefaultHasher::new(),
        ));

        // Enable diffusion + wind advection while isolating abiotic chemical reactions.
        let physics = PlanetPhysicsConfig {
            ozone_rate_scale: 0.0,
            methane_oxidation_rate: 0.0,
            mineralization_rate: 0.0,
            hydrothermal_flux_enabled: false,
            ..PlanetPhysicsConfig::earth_like()
        };

        let mut driver = TickDriver::new(
            Box::new(SimpleEnvInteraction),
            Box::new(NoSpeciesInteraction),
            Box::new(CardinalMigration),
            Box::new(HashRecorder { hasher }),
        )
        .with_physics_config(physics)
        .with_evolution_config(EvolutionConfig::disabled());

        for t in 0..25 {
            driver.tick(&mut world, t);
        }

        let final_mass: f64 = world.cells().iter().map(|c| c.env.total_gas_mass()).sum();
        assert!(
            (initial_mass - final_mass).abs() < 1e-8,
            "gas mass drift on {topology:?}: {initial_mass} vs {final_mass}"
        );
    }
}

#[test]
fn parallel_and_sequential_execution_produce_bit_identical_traces() {
    let build_world = || {
        // Multi-chunk grid (>64x64) exercising parallel chunk splitting + evolution + gene flow.
        WorldBuilder::new(70, 68)
            .topology(Topology::Planetary)
            .latitudinal_temperature(305.0, 260.0)
            .init_env(|x, y, _, _, _, _, env| {
                env.set_gas(GasKey::N2, PositiveF64::new(75.0));
                env.set_gas(GasKey::O2, PositiveF64::new(15.0 + f64::from(x % 7)));
                env.set_gas(GasKey::O3, PositiveF64::new(0.05 * f64::from(y % 5)));
                env.set_gas(GasKey::CH4, PositiveF64::new(1.5));
                env.organic_matter = PositiveF64::new(5.0);
            })
            .seed_species(
                Species::new(
                    "alpha",
                    TraitVector::default()
                        .with(CoreTrait::OptimalTemperatureK.into(), 295.0)
                        .with(CoreTrait::CrowdingThreshold.into(), 60.0),
                ),
                |x, y, _, _| if (x + y) % 5 == 0 { 80.0 } else { 15.0 },
            )
            .build()
            .unwrap()
    };

    let run = |parallel: bool| -> u64 {
        let mut world = build_world();
        let hasher = Rc::new(RefCell::new(
            std::collections::hash_map::DefaultHasher::new(),
        ));
        let mut driver = TickDriver::new(
            Box::new(SimpleEnvInteraction),
            Box::new(NoSpeciesInteraction),
            Box::new(CardinalMigration),
            Box::new(HashRecorder {
                hasher: Rc::clone(&hasher),
            }),
        )
        .with_parallel(parallel);

        for t in 0..8 {
            driver.tick(&mut world, t);
        }
        hasher.borrow().finish()
    };

    assert_eq!(run(false), run(true));
}

#[test]
fn planetary_migration_wraps_east_west() {
    let mut world = WorldBuilder::new(6, 3)
        .topology(Topology::Planetary)
        .seed_species_at(
            Species::new(
                "migrant",
                TraitVector::default().with(CoreTrait::CrowdingThreshold.into(), 50.0),
            ),
            0,
            1,
            250.0,
        )
        .build()
        .unwrap();

    let hasher = Rc::new(RefCell::new(
        std::collections::hash_map::DefaultHasher::new(),
    ));
    let mut driver = TickDriver::new(
        Box::new(SimpleEnvInteraction),
        Box::new(NoSpeciesInteraction),
        Box::new(CardinalMigration),
        Box::new(HashRecorder { hasher }),
    )
    .with_physics_config(PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    })
    .with_evolution_config(EvolutionConfig::disabled());
    driver.tick(&mut world, 0);

    // Westward flux from x=0 must wrap to x=5 at y=1.
    let wrapped = world.cell(5, 1).unwrap().populations[0].1.amount.value();
    assert!(
        (wrapped - 50.0).abs() < 1e-9,
        "expected 50.0 wrapped, got {wrapped}"
    );
}

#[test]
fn extensible_gases_and_traits_work_end_to_end() {
    let mut neon = GasKey::Custom(CustomGasId(0));
    let mut salinity_tol = TraitKey::Custom(CustomTraitId(0));

    let mut world = WorldBuilder::new(4, 4)
        .register_gas(
            GasDef {
                symbol: "Ne".into(),
                name: "Neon".into(),
                molar_mass_kg: 0.020_179,
                greenhouse_factor: 0.0,
                uv_absorption: 0.0,
                relative_diffusivity: 1.3,
            },
            Some(&mut neon),
        )
        .register_trait(
            TraitDef {
                key: "sal".into(),
                description: "Salinity tolerance".into(),
                default_value: 0.5,
                min_value: 0.0,
                max_value: 1.0,
                distance_scale: 1.0,
            },
            Some(&mut salinity_tol),
        )
        .init_env(move |x, _, _, _, _, _, env| {
            if x == 0 {
                env.set_gas(neon, PositiveF64::new(16.0));
            }
        })
        .seed_species_everywhere(
            Species::new("halophile", TraitVector::default().with(salinity_tol, 0.95)),
            10.0,
        )
        .build()
        .unwrap();

    let mut driver = TickDriver::new(
        Box::new(SimpleEnvInteraction),
        Box::new(NoSpeciesInteraction),
        Box::new(CardinalMigration),
        Box::new(HashRecorder {
            hasher: Rc::new(RefCell::new(
                std::collections::hash_map::DefaultHasher::new(),
            )),
        }),
    );

    driver.tick(&mut world, 0);

    // Neon must have diffused into (1, 0) while preserving total Neon mass.
    assert!(world.cell(1, 0).unwrap().env.gas(neon).value() > 0.0);
    let total_ne: f64 = world.cells().iter().map(|c| c.env.gas(neon).value()).sum();
    assert!((total_ne - 64.0).abs() < 1e-9);

    let species_def = world.registry().iter().next().unwrap().1;
    assert!(
        species_def
            .traits
            .taxon(world.trait_schema())
            .contains("sal:0.95")
    );
}

#[test]
fn pressure_and_air_density_scale_monotonically_with_gas_column_and_gravity() {
    let gases = GasRegistry::with_defaults();
    let mut env_low = EnvState::new(288.0, 1.0);
    env_low.set_gas(GasKey::N2, PositiveF64::new(39.0));
    env_low.set_gas(GasKey::O2, PositiveF64::new(11.0));

    let mut env_mid = EnvState::new(288.0, 1.0);
    env_mid.set_gas(GasKey::N2, PositiveF64::new(78.0));
    env_mid.set_gas(GasKey::O2, PositiveF64::new(22.0));

    let mut env_high = EnvState::new(288.0, 1.0);
    env_high.set_gas(GasKey::N2, PositiveF64::new(156.0));
    env_high.set_gas(GasKey::O2, PositiveF64::new(44.0));

    let g_earth = PlanetParams::earth_like().surface_gravity();
    let p_low = compute_ambient_pressure(&env_low, &gases, g_earth, 1_000.0);
    let p_mid = compute_ambient_pressure(&env_mid, &gases, g_earth, 1_000.0);
    let p_high = compute_ambient_pressure(&env_high, &gases, g_earth, 1_000.0);

    assert!(p_low.total_pa < p_mid.total_pa && p_mid.total_pa < p_high.total_pa);
    assert!(
        p_low.air_density_kg_m3 < p_mid.air_density_kg_m3
            && p_mid.air_density_kg_m3 < p_high.air_density_kg_m3
    );

    // Varying planetary gravity at fixed gas column mass must scale pressure and air density monotonically.
    let p_half_g = compute_ambient_pressure(&env_mid, &gases, 0.5 * g_earth, 1_000.0);
    let p_one_g = compute_ambient_pressure(&env_mid, &gases, g_earth, 1_000.0);
    let p_two_g = compute_ambient_pressure(&env_mid, &gases, 2.0 * g_earth, 1_000.0);

    assert!(
        p_half_g.scale_height_m > p_one_g.scale_height_m
            && p_one_g.scale_height_m > p_two_g.scale_height_m
    );
    assert!(
        p_half_g.total_pa < p_one_g.total_pa && p_one_g.total_pa < p_two_g.total_pa,
        "surface pressure must increase monotonically with planetary gravity: half_g={}, one_g={}, two_g={}",
        p_half_g.total_pa,
        p_one_g.total_pa,
        p_two_g.total_pa
    );
    assert!(
        p_half_g.air_density_kg_m3 < p_one_g.air_density_kg_m3
            && p_one_g.air_density_kg_m3 < p_two_g.air_density_kg_m3,
        "air density must increase monotonically with planetary gravity: half_g={}, one_g={}, two_g={}",
        p_half_g.air_density_kg_m3,
        p_one_g.air_density_kg_m3,
        p_two_g.air_density_kg_m3
    );
}

#[test]
fn pressure_gradient_generates_wind_toward_low_pressure_neighbors() {
    let mut world = WorldBuilder::new(5, 5)
        .topology(Topology::Toroidal)
        .init_env(|x, y, _, _, _, _, env| {
            let n2 = if x == 2 && y == 2 { 150.0 } else { 60.0 };
            env.set_gas(GasKey::N2, PositiveF64::new(n2));
            env.pressure.total_pa = n2 * 1_000.0;
        })
        .build()
        .unwrap();

    let physics = PlanetPhysicsConfig {
        coriolis_strength: 0.0,
        ozone_rate_scale: 0.0,
        methane_oxidation_rate: 0.0,
        mineralization_rate: 0.0,
        hydrothermal_flux_enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    };

    let mut driver = TickDriver::new(
        Box::new(SimpleEnvInteraction),
        Box::new(NoSpeciesInteraction),
        Box::new(CardinalMigration),
        Box::new(HashRecorder {
            hasher: Rc::new(RefCell::new(
                std::collections::hash_map::DefaultHasher::new(),
            )),
        }),
    )
    .with_physics_config(physics)
    .with_evolution_config(EvolutionConfig::disabled());

    driver.tick(&mut world, 0);

    // Neighbors of high-pressure center (2, 2) must receive outward wind away from center.
    let east = world.cell(3, 2).unwrap().env.wind;
    let west = world.cell(1, 2).unwrap().env.wind;
    let north = world.cell(2, 1).unwrap().env.wind;
    let south = world.cell(2, 3).unwrap().env.wind;

    assert!(east.east_ms > 0.0, "east neighbor wind: {east:?}");
    assert!(west.east_ms < 0.0, "west neighbor wind: {west:?}");
    assert!(north.north_ms > 0.0, "north neighbor wind: {north:?}");
    assert!(south.north_ms < 0.0, "south neighbor wind: {south:?}");
}

#[test]
fn methane_oxidation_consumes_ch4_o2_produces_co2_h2o_and_cools_radiative_equilibrium() {
    let mut world = WorldBuilder::new(2, 2)
        .topology(Topology::Toroidal)
        .day_length(0)
        .temperature_and_light(295.0, 0.8)
        .gas(GasKey::N2, 76.0)
        .gas(GasKey::CH4, 8.0)
        .gas(GasKey::O2, 16.0)
        .gas(GasKey::CO2, 0.0)
        .gas(GasKey::H2O, 0.0)
        .build()
        .unwrap();

    let params = *world.params();
    let gases = world.gases().clone();
    let cell0 = &world.cell(0, 0).unwrap().env;
    let ch4_before = cell0.gas(GasKey::CH4).value();
    let o2_before = cell0.gas(GasKey::O2).value();
    let co2_before = cell0.gas(GasKey::CO2).value();
    let h2o_before = cell0.gas(GasKey::H2O).value();
    let t_eq_before = radiative_equilibrium_temperature(1361.0 * 0.3, cell0, &gases, &params);

    let physics = PlanetPhysicsConfig {
        diffusion_rate: 0.0,
        advection_strength: 0.0,
        ozone_rate_scale: 0.0,
        methane_oxidation_rate: 0.05,
        mineralization_rate: 0.0,
        hydrothermal_flux_enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    };

    let mut driver = TickDriver::new(
        Box::new(SimpleEnvInteraction),
        Box::new(NoSpeciesInteraction),
        Box::new(CardinalMigration),
        Box::new(HashRecorder {
            hasher: Rc::new(RefCell::new(
                std::collections::hash_map::DefaultHasher::new(),
            )),
        }),
    )
    .with_physics_config(physics)
    .with_evolution_config(EvolutionConfig::disabled());

    for t in 0..15 {
        driver.tick(&mut world, t);
    }

    let cell1 = &world.cell(0, 0).unwrap().env;
    let ch4_after = cell1.gas(GasKey::CH4).value();
    let o2_after = cell1.gas(GasKey::O2).value();
    let co2_after = cell1.gas(GasKey::CO2).value();
    let h2o_after = cell1.gas(GasKey::H2O).value();
    let t_eq_after = radiative_equilibrium_temperature(1361.0 * 0.3, cell1, &gases, &params);

    let d_ch4 = ch4_before - ch4_after;
    assert!(d_ch4 > 0.5, "CH4 should oxidize, delta={d_ch4}");
    assert!(((o2_before - o2_after) - 2.0 * d_ch4).abs() < 1e-9);
    assert!(((co2_after - co2_before) - d_ch4).abs() < 1e-9);
    assert!(((h2o_after - h2o_before) - 2.0 * d_ch4).abs() < 1e-9);
    assert!(
        t_eq_after < t_eq_before,
        "methane oxidation must cool radiative equilibrium temp when CH4 drops: before={t_eq_before}, after={t_eq_after}"
    );
}

#[test]
fn terrain_profile_histograms_normalize_and_order_traversability() {
    let world = WorldBuilder::new(2, 1)
        .init_terrain(|x, _, _, _, terrain| {
            if x == 0 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 2.0,
                        lowland: 6.0,
                        highland: 2.0,
                        alpine: 0.0,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 3.0,
                        rolling: 1.0,
                        rugged: 0.0,
                        steep: 0.0,
                    },
                    ..TerrainProfile::flat_lowland()
                };
            } else {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover {
                        deep_water: 0.0,
                        shallow_water: 0.0,
                        lowland: 0.0,
                        highland: 2.0,
                        alpine: 8.0,
                    },
                    unevenness: UnevennessHistogram {
                        flat: 0.0,
                        rolling: 0.0,
                        rugged: 2.0,
                        steep: 8.0,
                    },
                    ..TerrainProfile::flat_lowland()
                };
            }
        })
        .build()
        .unwrap();

    let gentle = world.cell(0, 0).unwrap().env.terrain;
    let harsh = world.cell(1, 0).unwrap().env.terrain;

    assert!((gentle.water_fraction() - 0.2).abs() < 1e-12);
    assert!((gentle.land_fraction() - 0.8).abs() < 1e-12);
    assert!((gentle.water_fraction() + gentle.land_fraction() - 1.0).abs() < 1e-12);

    assert!((harsh.water_fraction() - 0.0).abs() < 1e-12);
    assert!((harsh.land_fraction() - 1.0).abs() < 1e-12);
    assert!(gentle.unevenness_index() < harsh.unevenness_index());
    assert!(gentle.traversability() > harsh.traversability());
    assert!(harsh.traversability() >= 0.05 && gentle.traversability() <= 1.0);
}
