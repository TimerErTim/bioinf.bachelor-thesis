//! Scenario evaluation runner generating `presentations/data/midterm_eval.json`
//! using the `pbma-core` + `pbma-sim` evolutionary framework.

use std::fs;
use std::path::Path;

use pbma_core::{SharedRecorder, TickDriver};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalMetricsRecorder,
    EcologicalSpeciesInteraction, early_earth_goe_world,
};

fn main() {
    let (mut world, physics, evolution) =
        early_earth_goe_world(32, 16, 42).expect("valid early earth world");
    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(metrics.clone()),
    )
    .with_physics_config(physics)
    .with_evolution_config(evolution);

    for t in 0..120 {
        driver.tick(&mut world, t);
    }

    let guard = metrics.lock().expect("lock metrics");
    println!("tick,total_pop,gamma,lineages,mean_temp_k,mean_uv,mean_wind_ms");
    for r in guard.rows().iter().filter(|r| r.tick % 10 == 0) {
        println!(
            "{},{:.2},{},{},{:.2},{:.3},{:.3}",
            r.tick,
            r.total_population,
            r.gamma_diversity,
            r.total_lineages,
            r.mean_temperature_k,
            r.mean_uv,
            r.mean_wind_speed_ms
        );
    }

    let json = guard.to_json_pretty().expect("serialize metrics");
    let out_path = Path::new("presentations/data/midterm_eval.json");
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).expect("create presentations/data");
    }
    fs::write(out_path, json).expect("write evaluation json");
    println!("Wrote {}", out_path.display());
}
