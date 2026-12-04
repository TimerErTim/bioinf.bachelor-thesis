//! Full-tick benchmark at ~1M cells (1000x1000 world).

use std::hint::black_box;

use pbma_core::grid::coords::Topology;
use pbma_core::model::{CoreTrait, GasKey, Species, TraitVector};
use pbma_core::{SharedRecorder, TickDriver, World, WorldBuilder};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalSpeciesInteraction, VecRecorder,
};

/// Builds a 1000x1000 world with one seeded species.
fn world_1m() -> World {
    WorldBuilder::new(1000, 1000)
        .topology(Topology::Planetary)
        .diffusion(0.14)
        .temperature_and_light(300.0, 0.5)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::O2, 21.0)
        .gas(GasKey::CO2, 0.5)
        .gas(GasKey::H2O, 1.0)
        .organic_matter(5.0)
        .seed_species_everywhere(
            Species::new(
                "bench",
                TraitVector::default()
                    .with(CoreTrait::OptimalTemperatureK.into(), 300.0)
                    .with(CoreTrait::PhototrophyEffort.into(), 0.7)
                    .with(CoreTrait::AerobicRedox.into(), 0.9)
                    .with(CoreTrait::DefenseInvestment.into(), 0.6),
            ),
            10.0,
        )
        .build()
        .expect("valid benchmark world")
}

fn main() {
    let mut world = black_box(world_1m());
    let recorder = SharedRecorder::new(VecRecorder::default());
    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(recorder),
    );

    // warmup
    driver.tick(&mut world, 0);

    let start = std::time::Instant::now();
    let ticks = 10u32;
    for t in 1..=ticks {
        driver.tick(&mut world, u64::from(t));
    }
    let per_tick = start.elapsed() / ticks;
    println!("per-tick time over 1M cells: {per_tick:?}");
}
