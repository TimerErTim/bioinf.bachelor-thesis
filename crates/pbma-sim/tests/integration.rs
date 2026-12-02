//! Integration tests for `pbma-sim`: golden-trace determinism, parallel vs
//! sequential identity, planetary scenario dynamics, and migration bookkeeping.

use std::hash::{Hash, Hasher};

use pbma_core::{SharedRecorder, TickDriver};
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
