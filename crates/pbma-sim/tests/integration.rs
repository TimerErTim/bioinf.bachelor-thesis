//! Integration tests for `pbma-sim`: golden-trace determinism, parallel vs
//! sequential identity, planetary scenario dynamics, and migration bookkeeping.

use std::hash::{Hash, Hasher};

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use pbma_core::model::{
    CoreTrait, GasKey, Species, SurfaceCover, TerrainProfile, TraitVector, UnevennessHistogram,
    UvShieldingLevel,
};
use pbma_core::ports::Recorder;
use pbma_core::{
    CborTraceRecorder, EvolutionConfig, MultiRecorder, PlanetPhysicsConfig, SharedRecorder,
    TickDriver, Topology, WorldBuilder, read_trace_cbor,
};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalMetricsRecorder,
    EcologicalSpeciesInteraction, VecRecorder, early_earth_goe_world, rugged_radiation_world,
};

fn run_early_earth(ticks: u64, seed: u64, parallel: bool) -> (u64, f64, f64) {
    let (mut world, physics, evolution) = early_earth_goe_world(12, 8, seed).unwrap();
    let recorder = SharedRecorder::new(VecRecorder::default());
    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(recorder.clone()),
    )
    .with_physics_config(physics)
    .with_evolution_config(evolution)
    .with_parallel(parallel);

    for t in 0..ticks {
        driver.tick(&mut world, t);
    }

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let guard = recorder.lock().unwrap();
    for row in guard.snapshot() {
        row.0.hash(&mut hasher);
        row.1.hash(&mut hasher);
        row.2.to_bits().hash(&mut hasher);
    }
    let total_gas: f64 = world.cells().iter().map(|c| c.env.total_gas_mass()).sum();
    let total_pop: f64 = world
        .cells()
        .iter()
        .flat_map(|c| c.populations.iter())
        .map(|(_, p)| p.amount.value())
        .sum();
    (hasher.finish(), total_gas, total_pop)
}

#[test]
fn golden_trace_is_deterministic_across_seeds_and_threads() {
    let (hash_a, gas_a, pop_a) = run_early_earth(15, 42, true);
    let (hash_b, gas_b, pop_b) = run_early_earth(15, 42, false);
    assert_eq!(hash_a, hash_b, "parallel and sequential runs must match");
    assert_eq!(gas_a, gas_b);
    assert_eq!(pop_a, pop_b);

    let (hash_other_seed, _, _) = run_early_earth(15, 99, true);
    assert_ne!(hash_a, hash_other_seed, "different seed must diverge");
}

#[test]
fn rugged_radiation_world_evolves_and_records_ecological_metrics() {
    let (mut world, physics, evolution) = rugged_radiation_world(10, 8, 7).unwrap();
    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(metrics.clone()),
    )
    .with_physics_config(physics)
    .with_evolution_config(evolution);

    for t in 0..20 {
        driver.tick(&mut world, t);
    }

    let guard = metrics.lock().unwrap();
    assert_eq!(guard.rows().len(), 20);
    let last = guard.rows().last().unwrap();
    assert!(last.total_population > 0.0);
    assert!(last.mean_pressure_pa > 50_000.0);
    assert!(last.mean_wind_speed_ms >= 0.0);
    assert!(last.total_lineages >= 2);
}

#[derive(Clone, Default)]
struct SharedBufferWriter(Arc<Mutex<Vec<u8>>>);

impl Write for SharedBufferWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn cbor_and_metrics_are_bit_identical_between_parallel_and_sequential_full_sim() {
    let run = |parallel: bool| -> (Vec<u8>, String, usize) {
        let (mut world, physics, mut evolution) = rugged_radiation_world(66, 65, 13).unwrap();
        // Ensure speciation triggers cleanly during the short 4-tick multi-chunk run.
        evolution.speciation_threshold = 0.25;
        let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
        let cbor_buf = SharedBufferWriter::default();
        let cbor = SharedRecorder::new(CborTraceRecorder::new(cbor_buf.clone()));
        let multi = MultiRecorder::new()
            .with(metrics.clone())
            .with(cbor.clone());

        let mut driver = TickDriver::new(
            Box::new(BiochemicalEnvInteraction::standard()),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(multi),
        )
        .with_physics_config(physics)
        .with_evolution_config(evolution)
        .with_parallel(parallel);

        for t in 0..4 {
            driver.tick(&mut world, t);
        }
        {
            let mut guard = cbor.lock().unwrap();
            guard.write_phylogeny().unwrap();
            guard.flush().unwrap();
        }

        let bytes = cbor_buf.0.lock().unwrap().clone();
        let json = metrics.lock().unwrap().to_json_pretty().unwrap();
        let lineages = world.phylogeny().len();
        (bytes, json, lineages)
    };

    let (cbor_seq, json_seq, lineages_seq) = run(false);
    let (cbor_par, json_par, lineages_par) = run(true);

    assert_eq!(cbor_seq, cbor_par, "CBOR trace bytes must be bit-identical");
    assert_eq!(json_seq, json_par, "JSON metrics must be identical");
    assert_eq!(lineages_seq, lineages_par);

    let trace = read_trace_cbor(cbor_seq.as_slice()).unwrap();
    assert_eq!(trace.ticks.len(), 4);
    assert!(lineages_seq >= 2);
}

#[test]
fn anti_god_species_lean_specialist_outcompetes_bloated_darwinian_demon() {
    let lean_specialist = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 292.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 10.0)
        .with(CoreTrait::PhototrophyEffort.into(), 0.85)
        .with(CoreTrait::AerobicRedox.into(), 0.90)
        .with(CoreTrait::DefenseInvestment.into(), 0.65)
        .with(CoreTrait::LogBodyMass.into(), -12.0);

    let god_species = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 292.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 45.0)
        .with(CoreTrait::ChemotrophyEffort.into(), 0.85)
        .with(CoreTrait::PhototrophyEffort.into(), 0.85)
        .with(CoreTrait::HeterotrophyEffort.into(), 0.85)
        .with(CoreTrait::EndothermyEffort.into(), 0.85)
        .with(CoreTrait::PredationEffort.into(), 0.50)
        .with(CoreTrait::AerobicRedox.into(), 0.90)
        .with(CoreTrait::DefenseInvestment.into(), 0.90)
        .with(CoreTrait::SurfaceExchange.into(), 0.80)
        .with(CoreTrait::LocomotorPower.into(), 0.80)
        .with(CoreTrait::LogBodyMass.into(), -11.2);

    let mut world = WorldBuilder::new(4, 4)
        .topology(Topology::Toroidal)
        .day_length(0)
        .temperature_and_light(292.0, 0.9)
        .gas(GasKey::N2, 75.0)
        .gas(GasKey::CO2, 200.0)
        .gas(GasKey::H2O, 200.0)
        .gas(GasKey::H2, 200.0)
        .gas(GasKey::O2, 10.0)
        .organic_matter(200.0)
        .seed_species_everywhere(Species::new("lean_specialist", lean_specialist), 20.0)
        .seed_species_everywhere(Species::new("god_species", god_species), 20.0)
        .build()
        .unwrap();

    // Keep abiotic physics stable so light stays high while testing metabolic trade-offs.
    let physics = PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    };

    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(metrics.clone()),
    )
    .with_physics_config(physics)
    .with_evolution_config(EvolutionConfig::disabled());

    for t in 0..45 {
        driver.tick(&mut world, t);
    }

    let guard = metrics.lock().unwrap();
    let last = guard.rows().last().unwrap();
    let spec_pop = last
        .species_populations
        .iter()
        .find(|(n, _)| n == "lean_specialist")
        .map_or(0.0, |(_, v)| *v);
    let god_pop = last
        .species_populations
        .iter()
        .find(|(n, _)| n == "god_species")
        .map_or(0.0, |(_, v)| *v);

    assert!(
        spec_pop > 50.0 && spec_pop > god_pop * 10.0,
        "lean specialist ({spec_pop}) must dominate overloaded god species ({god_pop})"
    );
}

#[test]
fn anti_demon_ablation_gamma_1_vs_1_75() {
    let run_gamma = |gamma: f64| -> (f64, f64) {
        let lean_specialist = TraitVector::default()
            .with(CoreTrait::OptimalTemperatureK.into(), 292.0)
            .with(CoreTrait::TemperatureToleranceK.into(), 10.0)
            .with(CoreTrait::PhototrophyEffort.into(), 0.70)
            .with(CoreTrait::AerobicRedox.into(), 0.90)
            .with(CoreTrait::DefenseInvestment.into(), 0.65)
            .with(CoreTrait::LogBodyMass.into(), -12.0);

        let multi_demon = TraitVector::default()
            .with(CoreTrait::OptimalTemperatureK.into(), 292.0)
            .with(CoreTrait::TemperatureToleranceK.into(), 10.0)
            .with(CoreTrait::ChemotrophyEffort.into(), 0.50)
            .with(CoreTrait::PhototrophyEffort.into(), 0.60)
            .with(CoreTrait::HeterotrophyEffort.into(), 0.50)
            .with(CoreTrait::AerobicRedox.into(), 0.85)
            .with(CoreTrait::DefenseInvestment.into(), 0.65)
            .with(CoreTrait::LogBodyMass.into(), -12.0);

        let mut allom = pbma_core::AllometricBaseParams::standard();
        allom.allocation_convexity_gamma = gamma;

        let mut world = WorldBuilder::new(4, 4)
            .topology(Topology::Toroidal)
            .day_length(0)
            .allometry(allom)
            .temperature_and_light(292.0, 0.9)
            .gas(GasKey::N2, 75.0)
            .gas(GasKey::CO2, 200.0)
            .gas(GasKey::H2O, 200.0)
            .gas(GasKey::H2, 200.0)
            .gas(GasKey::O2, 10.0)
            .organic_matter(200.0)
            .seed_species_everywhere(Species::new("lean_specialist", lean_specialist), 20.0)
            .seed_species_everywhere(Species::new("multi_demon", multi_demon), 20.0)
            .build()
            .unwrap();

        let physics = PlanetPhysicsConfig {
            enabled: false,
            ..PlanetPhysicsConfig::earth_like()
        };
        let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
        let mut driver = TickDriver::new(
            Box::new(BiochemicalEnvInteraction::standard()),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(metrics.clone()),
        )
        .with_physics_config(physics)
        .with_evolution_config(EvolutionConfig::disabled());

        for t in 0..45 {
            driver.tick(&mut world, t);
        }

        let guard = metrics.lock().unwrap();
        let last = guard.rows().last().unwrap();
        let spec_pop = last
            .species_populations
            .iter()
            .find(|(n, _)| n == "lean_specialist")
            .map_or(0.0, |(_, v)| *v);
        let demon_pop = last
            .species_populations
            .iter()
            .find(|(n, _)| n == "multi_demon")
            .map_or(0.0, |(_, v)| *v);
        (spec_pop, demon_pop)
    };

    let (spec_lin, demon_lin) = run_gamma(1.0);
    let (spec_conv, demon_conv) = run_gamma(1.75);

    assert!(
        demon_lin > demon_conv * 2.0 && demon_lin > 10.0,
        "at gamma=1.0 demon ({demon_lin}) must thrive compared to gamma=1.75 ({demon_conv})"
    );
    assert!(
        spec_conv > demon_conv * 5.0,
        "at gamma=1.75 lean specialist ({spec_conv}) must outcompete multi-pathway demon ({demon_conv}); gamma=1.0 had spec={spec_lin}, demon={demon_lin}"
    );
}

#[test]
fn methanogen_to_cyanobacteria_goe_emergence() {
    // Seed ONLY anaerobic methanogens on an anoxic planetary grid.
    let methanogen = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 295.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 12.0)
        .with(CoreTrait::ChemotrophyEffort.into(), 0.75)
        .with(CoreTrait::PhototrophyEffort.into(), 0.0)
        .with(CoreTrait::AerobicRedox.into(), 0.05)
        .with(CoreTrait::DefenseInvestment.into(), 0.15)
        .with(CoreTrait::LogBodyMass.into(), -12.6);

    let mut world = WorldBuilder::new(8, 6)
        .topology(Topology::Planetary)
        .day_length(0)
        .latitudinal_temperature(296.0, 268.0)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::CO2, 22.0)
        .gas(GasKey::CH4, 1.8)
        .gas(GasKey::H2O, 8.0)
        .gas(GasKey::H2, 0.5)
        .gas(GasKey::O2, 0.0)
        .gas(GasKey::O3, 0.0)
        .organic_matter(2.0)
        .init_terrain(|x, y, _, _, terrain| {
            let is_land = (x + y) % 3 == 0;
            if is_land {
                *terrain = TerrainProfile::flat_lowland();
            } else {
                let vent = if (x + y) % 4 == 0 { 0.03 } else { 0.0 };
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::shallow_sea(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -30.0,
                    shelter_cover: 0.2,
                    hydrothermal_h2_flux: vent,
                    hydrothermal_co2_flux: vent,
                };
            }
        })
        .seed_species_everywhere(Species::new("methanogen", methanogen), 20.0)
        .build()
        .unwrap();

    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(metrics.clone()),
    )
    .with_physics_config(PlanetPhysicsConfig::earth_like())
    .with_evolution_config(EvolutionConfig {
        seed: 42,
        microevolution_stride: 1,
        dt_evo: 5.0,
        selection_rate: 0.32,
        mutation_variance_rate: 0.020,
        trait_jump_probability: 0.035,
        max_live_species: 20,
        gradient_estimator: pbma_core::GradientEstimator::SpsaPerturbation,
        ..EvolutionConfig::standard()
    });

    for t in 0..1_100 {
        driver.tick(&mut world, t);
    }

    let guard = metrics.lock().unwrap();
    let first = guard.rows().first().unwrap();
    let last = guard.rows().last().unwrap();

    let gas_of = |row: &pbma_sim::EcologicalTickMetrics, sym: &str| -> f64 {
        row.gas_totals
            .iter()
            .find(|(s, _)| s == sym)
            .map_or(0.0, |(_, v)| *v)
    };

    let o2_end = gas_of(last, "O2");
    let o3_end = gas_of(last, "O3");
    let ch4_peak = guard
        .rows()
        .iter()
        .map(|row| gas_of(row, "CH4"))
        .fold(0.0_f64, f64::max);
    let ch4_end = gas_of(last, "CH4");

    let mut max_oph = 0.0_f64;
    for cell in world.cells() {
        for (sid, pop) in &cell.populations {
            if let Ok(sp) = world.registry().get(*sid) {
                let eff = sp
                    .traits
                    .effective_core(&pop.trait_mean_offset, world.trait_schema());
                let eff_oph = eff.phototrophy_effort * eff.aerobic_redox.clamp(0.0, 1.0).powf(0.20);
                max_oph = max_oph.max(eff_oph);
            }
        }
    }

    let strengthened_uv_cells = world
        .cells()
        .iter()
        .filter(|c| c.env.uv.shielding_level > UvShieldingLevel::Exposed)
        .count();

    assert!(
        max_oph > 0.05,
        "evolution must discover oxygenic_phototrophy from methanogens, max_oph={max_oph}"
    );
    assert!(
        world.phylogeny().len() >= 3,
        "PhylogeneticTree must record branching speciation nodes, len={}",
        world.phylogeny().len()
    );
    assert!(
        o2_end > 1.0 && o3_end > 0.05,
        "O2 and O3 must rise significantly: O2={o2_end}, O3={o3_end}"
    );
    assert!(
        last.mean_uv < first.mean_uv && strengthened_uv_cells > 0,
        "surface UV must drop and UvShieldingLevel strengthen: uv {} -> {}, shielded_cells={strengthened_uv_cells}",
        first.mean_uv,
        last.mean_uv
    );
    assert!(
        ch4_end < ch4_peak * 0.85,
        "CH4 should decrease from its Archean peak under O2 oxidation: peak={ch4_peak} -> end={ch4_end}"
    );
}

#[test]
fn unscripted_biomechanical_dispersal_overcomes_steep_terrain_via_wind_and_lift() {
    let heavy_armored = TraitVector::default()
        .with(CoreTrait::LogBodyMass.into(), 0.9) // ~8 kg
        .with(CoreTrait::DefenseInvestment.into(), 0.85)
        .with(CoreTrait::SurfaceExchange.into(), 0.0)
        .with(CoreTrait::LocomotorPower.into(), 0.5)
        .with(CoreTrait::MediumAffinity.into(), 0.8);

    let light_glider = TraitVector::default()
        .with(CoreTrait::LogBodyMass.into(), -1.1) // ~0.08 kg
        .with(CoreTrait::DefenseInvestment.into(), 0.0)
        .with(CoreTrait::SurfaceExchange.into(), 0.9)
        .with(CoreTrait::LocomotorPower.into(), 0.9)
        .with(CoreTrait::MediumAffinity.into(), 0.9);

    let run_lineage = |name: &str, traits: TraitVector| -> f64 {
        let mut world = WorldBuilder::new(6, 3)
            .topology(Topology::Clamped)
            .gas(GasKey::N2, 78.0)
            .gas(GasKey::O2, 21.0)
            .init_terrain(|x, _, _, _, terrain| {
                if x == 1 || x == 2 {
                    *terrain = TerrainProfile {
                        surface_cover: SurfaceCover {
                            deep_water: 0.0,
                            shallow_water: 0.0,
                            lowland: 0.1,
                            highland: 0.3,
                            alpine: 0.6,
                        },
                        unevenness: UnevennessHistogram {
                            flat: 0.0,
                            rolling: 0.0,
                            rugged: 0.2,
                            steep: 0.8,
                        },
                        ..TerrainProfile::flat_lowland()
                    };
                }
            })
            .init_env(|_, _, _, _, _, _, env| {
                env.wind.east_ms = 18.0;
                env.wind.north_ms = 0.0;
            })
            .seed_species_at(Species::new(name, traits), 0, 1, 160.0)
            .build()
            .unwrap();

        struct FlatGrowth;
        impl pbma_core::ports::EnvironmentInteraction for FlatGrowth {
            fn evaluate_fitness(
                &self,
                _species: pbma_core::model::SpeciesId,
                _traits: &TraitVector,
                _population_amount: f64,
                _cell: &pbma_core::ports::CellContext<'_>,
                out: &mut pbma_core::ports::FitnessEval,
            ) {
                out.net_per_capita_growth = 0.0;
            }
        }
        struct NoEco;
        impl pbma_core::ports::SpeciesInteraction for NoEco {
            fn interact(
                &self,
                cell: &pbma_core::ports::CellContext<'_>,
                out_effects: &mut Vec<pbma_core::ports::SpeciesInteractionEffect>,
            ) {
                out_effects.clear();
                out_effects.resize(
                    cell.populations.len(),
                    pbma_core::ports::SpeciesInteractionEffect::default(),
                );
            }
        }
        struct NoRec;
        impl Recorder for NoRec {
            fn record(&mut self, _tick: u64, _world: &pbma_core::World) {}
        }

        // Keep wind and pressure active (disable only reactions that alter O2/N2).
        let physics = PlanetPhysicsConfig {
            diffusion_rate: 0.0,
            advection_strength: 0.0,
            wind_damping: 0.95,
            coriolis_strength: 0.0,
            pressure_wind_coupling: 0.0,
            ozone_rate_scale: 0.0,
            methane_oxidation_rate: 0.0,
            mineralization_rate: 0.0,
            hydrothermal_flux_enabled: false,
            ..PlanetPhysicsConfig::earth_like()
        };

        let mut driver = TickDriver::new(
            Box::new(FlatGrowth),
            Box::new(NoEco),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(NoRec),
        )
        .with_physics_config(physics)
        .with_evolution_config(EvolutionConfig::disabled());

        for t in 0..8 {
            driver.tick(&mut world, t);
        }

        // Total biomass that crossed the rugged steep barrier into x >= 2.
        let mut downwind_mass = 0.0;
        for y in 0..3 {
            for x in 2..6 {
                for (_, pop) in &world.cell(x, y).unwrap().populations {
                    downwind_mass += pop.amount.value();
                }
            }
        }
        downwind_mass
    };

    let heavy_crossed = run_lineage("heavy_armored", heavy_armored);
    let glider_crossed = run_lineage("light_glider", light_glider);
    assert!(
        glider_crossed > heavy_crossed * 2.5,
        "high-integument glider ({glider_crossed}) must cross steep rugged barrier faster under tailwind than armored walker ({heavy_crossed})"
    );
}

#[test]
fn biochemical_env_single_allometric_scaling_ratio() {
    let run_shift = |log_mass: f64| -> f64 {
        let traits = TraitVector::default()
            .with(CoreTrait::OptimalTemperatureK.into(), 282.0)
            .with(CoreTrait::TemperatureToleranceK.into(), 10.0)
            .with(CoreTrait::PhototrophyEffort.into(), 0.70)
            .with(CoreTrait::AerobicRedox.into(), 0.90)
            .with(CoreTrait::DefenseInvestment.into(), 0.55)
            .with(CoreTrait::LogBodyMass.into(), log_mass);

        let mut world = WorldBuilder::new(1, 1)
            .topology(Topology::Clamped)
            .day_length(0)
            .temperature_and_light(295.0, 0.9)
            .gas(GasKey::N2, 78.0)
            .gas(GasKey::CO2, 20.0)
            .gas(GasKey::H2O, 10.0)
            .gas(GasKey::O2, 10.0)
            .seed_species_at(Species::new("sp", traits), 0, 0, 15.0)
            .build()
            .unwrap();

        let physics = PlanetPhysicsConfig {
            enabled: false,
            ..PlanetPhysicsConfig::earth_like()
        };
        let evo = EvolutionConfig {
            selection_rate: 0.25,
            mutation_variance_rate: 0.0,
            variance_erosion_rate: 0.0,
            drift_strength: 0.0,
            neutral_mutation_rate: 0.0,
            trait_jump_probability: 0.0,
            centroid_recenter_rate: 0.0,
            speciation_threshold: 100.0,
            disruptive_variance_threshold: 100.0,
            include_species_interaction_gradient: false,
            gradient_estimator: pbma_core::GradientEstimator::CentralFiniteDiff,
            ..EvolutionConfig::standard()
        };

        let mut driver = TickDriver::new(
            Box::new(BiochemicalEnvInteraction::standard()),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(VecRecorder::default()),
        )
        .with_physics_config(physics)
        .with_evolution_config(evo);

        driver.tick(&mut world, 0);
        let (_, pop) = &world.cell(0, 0).unwrap().populations[0];
        pop.trait_mean_offset
            .core
            .get(CoreTrait::OptimalTemperatureK)
    };

    // Under single M^-1/4 scaling via `mass_specific_rate`, log_mass = -12 vs -8
    // gives ~10x shift ratio (vs ~100x under unintended double M^-1/4).
    let shift_micro = run_shift(-12.0);
    let shift_larger = run_shift(-8.0);
    let ratio = shift_micro / shift_larger;
    assert!(
        shift_micro > 0.0 && shift_larger > 0.0 && (7.0..=15.0).contains(&ratio),
        "BiochemicalEnvInteraction single M^-1/4 ratio expected ~10x, got {ratio} (micro={shift_micro}, larger={shift_larger})"
    );
}
