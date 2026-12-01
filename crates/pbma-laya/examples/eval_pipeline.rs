//! End-to-end `laya-rs` feasibility, fine-tuning, and Random Forest distillation
//! evaluation pipeline on a very small PBMA world (`4x3`, 12 ticks).
//!
//! Stages:
//! 1. Baseline `laya-typed-decisions` evaluation (held-out dataset + small world).
//! 2. RLCD fine-tuning via `laya::Trainer` on ecological domain records.
//! 3. Post-finetuning `laya-rs` re-evaluation (held-out dataset + small world).
//! 4. Classical ML distillation into `smartcore::RandomForestRegressor`.
//! 5. Distilled Random Forest & analytic `FormulaBehavior` evaluations.
//!
//! Every world run uses `pbma_core::MultiRecorder` to drive `CborTraceRecorder`
//! (for `pbma-gui` replay) and `EcologicalMetricsRecorder` (for thesis metrics)
//! in parallel via `rayon`.

use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;

use laya::RlcdConfig;
use pbma_core::grid::coords::Topology;
use pbma_core::model::{GasId, Species, SpeciesTraits};
use pbma_core::ports::PopulationBehavior;
use pbma_core::{
    CborTraceRecorder, MultiRecorder, SharedRecorder, TickDriver, World, WorldBuilder,
};
use pbma_laya::{
    EcoStateFeatures, FinetuneReport, ForestTelemetrySummary, LayaBehavior, LayaTelemetrySummary,
    RandomForestBehavior, finetune_laya_checkpoint, generate_ecological_samples,
    reference_per_capita_rate,
};
use pbma_sim::{
    DiffusionStep, EcologicalMetricsRecorder, EcologicalTickMetrics, FormulaBehavior,
    OvercrowdingMigration,
};
use serde::Serialize;

const GRID_W: u32 = 4;
const GRID_H: u32 = 3;
const TICKS: u64 = 12;

#[derive(Serialize)]
struct WorldRunSummary {
    label: String,
    wall_ms: f64,
    final_tick: u64,
    final_total_pop: f64,
    final_gamma: usize,
    final_alpha: f64,
    final_beta: f64,
    final_shannon: f64,
    final_species: Vec<(String, f64)>,
    cbor_bytes: usize,
}

#[derive(Serialize)]
struct FullPipelineReport {
    grid_width: u32,
    grid_height: u32,
    ticks: u64,
    heldout_samples: usize,
    baseline_dataset: LayaTelemetrySummary,
    finetune: FinetuneReport,
    finetuned_dataset: LayaTelemetrySummary,
    distilled_rf_dataset: ForestTelemetrySummary,
    oracle_rf_dataset: ForestTelemetrySummary,
    world_baseline: WorldRunSummary,
    world_finetuned: WorldRunSummary,
    world_distilled_rf: WorldRunSummary,
    world_reference_formula: WorldRunSummary,
    baseline_sim_telemetry: LayaTelemetrySummary,
    finetuned_sim_telemetry: LayaTelemetrySummary,
    rf_sim_telemetry: ForestTelemetrySummary,
}

fn build_small_world() -> World {
    WorldBuilder::new(GRID_W, GRID_H)
        .topology(Topology::Planetary)
        .diffusion(0.10)
        .day_length(0)
        .latitudinal_temperature(305.0, 270.0)
        .temperature_and_light(288.0, 0.85)
        .init_env(|_x, y, _w, h, _, _, env| {
            // Re-apply latitudinal temperature after base temperature_and_light,
            // keeping light uniform at 0.85 so thermal niche drives dynamics.
            let lat = ((h as f64 - 1.0) * 0.5 - y as f64) / (h as f64 * 0.5)
                * std::f64::consts::FRAC_PI_2;
            let cos_lat = lat.cos();
            env.temperature = 270.0 + (305.0 - 270.0) * cos_lat * cos_lat;
            env.light = 0.85;
        })
        .gas(GasId::N2, 78.0)
        .gas(GasId::O2, 21.0)
        .gas(GasId::CO2, 1.0)
        .seed_species_everywhere(
            Species::new("cryophile", SpeciesTraits::new(280.0, 8.0, 0.30, 45.0)),
            12.0,
        )
        .seed_species_everywhere(
            Species::new("thermophile", SpeciesTraits::new(303.0, 8.0, 0.30, 45.0)),
            12.0,
        )
        .build()
        .expect("valid small world")
}

fn run_world_with_behavior(
    label: &str,
    behavior: Box<dyn PopulationBehavior>,
    out_dir: &Path,
) -> (WorldRunSummary, Vec<EcologicalTickMetrics>) {
    let mut world = build_small_world();
    let cbor_path = out_dir.join(format!("{label}.cbor"));
    let csv_path = out_dir.join(format!("{label}_metrics.csv"));
    let json_path = out_dir.join(format!("{label}_metrics.json"));

    let cbor_file = fs::File::create(&cbor_path).expect("create cbor trace");
    let mut cbor_rec = CborTraceRecorder::new(BufWriter::new(cbor_file));
    cbor_rec.write_header(&world).expect("write cbor header");
    let shared_cbor = SharedRecorder::new(cbor_rec);

    let mut eco_rec = EcologicalMetricsRecorder::new();
    // Record tick 0 initial state before stepping.
    pbma_core::ports::Recorder::record(&mut eco_rec, 0, &world);
    {
        let mut g = shared_cbor.lock().expect("lock cbor");
        pbma_core::ports::Recorder::record(&mut *g, 0, &world);
    }

    let shared_eco = SharedRecorder::new(eco_rec);
    let multi = MultiRecorder::new()
        .with(shared_cbor.clone())
        .with(shared_eco.clone());

    let mut driver = TickDriver::new(
        Box::new(DiffusionStep::new(0.10)),
        behavior,
        Box::new(OvercrowdingMigration),
        Box::new(multi),
    );
    // Single-threaded cell loop keeps CPU candle tensor ops uncontended.
    driver.set_parallel(false);

    let t0 = Instant::now();
    for tick in 1..=TICKS {
        driver.tick(&mut world, tick);
    }
    let wall_ms = t0.elapsed().as_secs_f64() * 1_000.0;

    {
        let mut g = shared_cbor.lock().expect("lock cbor");
        g.flush().expect("flush cbor");
    }
    let cbor_bytes = fs::metadata(&cbor_path)
        .map(|m| m.len() as usize)
        .unwrap_or(0);

    let eco_rows = shared_eco.lock().expect("lock eco").rows().to_vec();
    {
        let g = shared_eco.lock().expect("lock eco");
        fs::write(&csv_path, g.to_csv()).expect("write csv");
        fs::write(&json_path, g.to_json_pretty().expect("json")).expect("write json");
    }

    let last = eco_rows.last().expect("at least one tick recorded");
    let summary = WorldRunSummary {
        label: label.to_string(),
        wall_ms,
        final_tick: last.tick,
        final_total_pop: last.total_population,
        final_gamma: last.gamma_diversity,
        final_alpha: last.alpha_diversity_occupied,
        final_beta: last.beta_diversity,
        final_shannon: last.shannon_diversity,
        final_species: last.species_populations.clone(),
        cbor_bytes,
    };
    (summary, eco_rows)
}

fn default_cache_base() -> PathBuf {
    let home = std::env::var_os("HOME").expect("HOME set");
    PathBuf::from(home).join(".cache/laya-rs/laya-typed-decisions")
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let probe_only = args.iter().any(|a| a == "--probe");

    let base_dir = default_cache_base();
    if !base_dir.join("model.safetensors").is_file() {
        anyhow::bail!(
            "base laya checkpoint not found at {}; run `laya ask` first to cache it",
            base_dir.display()
        );
    }

    let home = std::env::var_os("HOME").expect("HOME set");
    let finetuned_dir = PathBuf::from(home).join(".cache/laya-rs/pbma-eco-finetuned");
    let out_dir = PathBuf::from("experiments/laya_eval");
    fs::create_dir_all(&out_dir)?;

    let train_samples = generate_ecological_samples(32, 101);
    let eval_samples = generate_ecological_samples(24, 202);
    let distill_teacher_samples = generate_ecological_samples(48, 303);
    let distill_oracle_samples = generate_ecological_samples(240, 404);

    if probe_only {
        println!("=== PROBE MODE: timing 1 RLCD step + 1 forward ===");
        let rlcd = RlcdConfig {
            lr: 2e-5,
            group_size: 4,
            max_tokens: 1024,
            max_seqs: 4,
            ..Default::default()
        };
        let t0 = Instant::now();
        let report =
            finetune_laya_checkpoint(&base_dir, &finetuned_dir, &train_samples[..8], 1, &rlcd)?;
        println!(
            "Probe finetune (8 samples, 1 epoch) took {:.2}s ({} steps)",
            t0.elapsed().as_secs_f64(),
            report.optimizer_steps
        );
        return Ok(());
    }

    println!(
        "=== 1. Evaluating Baseline Laya on held-out ecological set ({} samples) ===",
        eval_samples.len()
    );
    let baseline_agent = std::sync::Arc::new(LayaBehavior::load(&base_dir, true)?);
    let (baseline_dataset, _) = baseline_agent.evaluate_dataset(&eval_samples)?;
    println!(
        "Baseline dataset: MAE={:.4} RMSE={:.4} R2={:.4} acc={:.3} ECE={:.4} mean_lat={:.1}ms",
        baseline_dataset.mae_vs_reference,
        baseline_dataset.rmse_vs_reference,
        baseline_dataset.r2_vs_reference,
        baseline_dataset.class_accuracy,
        baseline_dataset.ece,
        baseline_dataset.forward_ms_mean
    );

    println!("=== 1b. Running Baseline Laya in small 4x3 world ({TICKS} ticks) ===");
    struct ArcBehavior<T>(std::sync::Arc<T>);
    impl<T: PopulationBehavior + Send + Sync> PopulationBehavior for ArcBehavior<T> {
        fn update(
            &self,
            species: pbma_core::SpeciesId,
            cell: &pbma_core::ports::CellContext<'_>,
        ) -> pbma_core::ports::BehaviorDelta {
            self.0.update(species, cell)
        }
    }
    baseline_agent.reset_telemetry();
    let (world_baseline, _) = run_world_with_behavior(
        "baseline_laya",
        Box::new(ArcBehavior(baseline_agent.clone())),
        &out_dir,
    );
    let baseline_sim_telemetry = baseline_agent.summary();
    println!(
        "Baseline world: wall={:.1}ms pop={:.2} gamma={} alpha={:.2} beta={:.2} forwards={} cache_hits={}",
        world_baseline.wall_ms,
        world_baseline.final_total_pop,
        world_baseline.final_gamma,
        world_baseline.final_alpha,
        world_baseline.final_beta,
        baseline_sim_telemetry.forward_passes,
        baseline_sim_telemetry.cache_hits
    );
    drop(baseline_agent);

    println!(
        "=== 2. Fine-tuning Laya with RLCD ({} samples, 3 epochs) ===",
        train_samples.len()
    );
    let rlcd = RlcdConfig {
        lr: 3e-5,
        group_size: 4,
        noise_sigma: 0.5,
        act_loss_weight: 0.01,
        max_tokens: 1024,
        max_seqs: 8,
        seed: 42,
        ..Default::default()
    };
    let finetune = finetune_laya_checkpoint(&base_dir, &finetuned_dir, &train_samples, 3, &rlcd)?;
    println!(
        "Fine-tuned in {:.2}s ({} optimizer steps) -> {}",
        finetune.training_seconds, finetune.optimizer_steps, finetune.output_dir
    );

    println!("=== 3. Re-evaluating Fine-tuned Laya on held-out set ===");
    let finetuned_agent = std::sync::Arc::new(LayaBehavior::load(&finetuned_dir, true)?);
    let (finetuned_dataset, _) = finetuned_agent.evaluate_dataset(&eval_samples)?;
    println!(
        "Fine-tuned dataset: MAE={:.4} RMSE={:.4} R2={:.4} acc={:.3} ECE={:.4} mean_lat={:.1}ms",
        finetuned_dataset.mae_vs_reference,
        finetuned_dataset.rmse_vs_reference,
        finetuned_dataset.r2_vs_reference,
        finetuned_dataset.class_accuracy,
        finetuned_dataset.ece,
        finetuned_dataset.forward_ms_mean
    );

    println!("=== 3b. Running Fine-tuned Laya in small 4x3 world ({TICKS} ticks) ===");
    finetuned_agent.reset_telemetry();
    let (world_finetuned, _) = run_world_with_behavior(
        "finetuned_laya",
        Box::new(ArcBehavior(finetuned_agent.clone())),
        &out_dir,
    );
    let finetuned_sim_telemetry = finetuned_agent.summary();
    println!(
        "Fine-tuned world: wall={:.1}ms pop={:.2} gamma={} alpha={:.2} beta={:.2} forwards={} cache_hits={}",
        world_finetuned.wall_ms,
        world_finetuned.final_total_pop,
        world_finetuned.final_gamma,
        world_finetuned.final_alpha,
        world_finetuned.final_beta,
        finetuned_sim_telemetry.forward_passes,
        finetuned_sim_telemetry.cache_hits
    );

    println!(
        "=== 4. Distilling into Random Forest ({} teacher samples) ===",
        distill_teacher_samples.len()
    );
    // Query fine-tuned Laya teacher on distill_teacher_samples and evaluate
    // distillation fidelity against teacher on eval_samples.
    let (_, teacher_eval_preds) = finetuned_agent.evaluate_dataset(&eval_samples)?;
    let (_, teacher_train_preds) = finetuned_agent.evaluate_dataset(&distill_teacher_samples)?;
    drop(finetuned_agent);

    let rf_train_x: Vec<EcoStateFeatures> =
        distill_teacher_samples.iter().map(|(f, _)| *f).collect();
    let rf_eval_x: Vec<EcoStateFeatures> = eval_samples.iter().map(|(f, _)| *f).collect();

    let rf_from_teacher = RandomForestBehavior::fit(&rf_train_x, &teacher_train_preds, 64, 10, 42)?;
    let distilled_rf_dataset =
        rf_from_teacher.evaluate_dataset(&rf_eval_x, Some(&teacher_eval_preds))?;
    println!(
        "Distilled RF (from teacher): MAE_ref={:.4} MAE_teacher={:.4} R2_ref={:.4} mean_lat={:.2}us",
        distilled_rf_dataset.mae_vs_reference,
        distilled_rf_dataset.mae_vs_teacher.unwrap_or(0.0),
        distilled_rf_dataset.r2_vs_reference,
        distilled_rf_dataset.predict_us_mean
    );
    fs::write(
        out_dir.join("distilled_rf_model.json"),
        rf_from_teacher.to_json()?,
    )?;

    // Also train a reference-oracle RF on 240 samples to measure classical ML capacity ceiling.
    let rf_full_x: Vec<EcoStateFeatures> = distill_oracle_samples.iter().map(|(f, _)| *f).collect();
    let rf_full_y: Vec<f64> = rf_full_x.iter().map(reference_per_capita_rate).collect();
    let rf_oracle = RandomForestBehavior::fit(&rf_full_x, &rf_full_y, 64, 10, 42)?;
    let oracle_rf_dataset = rf_oracle.evaluate_dataset(&rf_eval_x, None)?;
    println!(
        "Oracle RF (240 eco samples): MAE_ref={:.4} R2_ref={:.4} mean_lat={:.2}us",
        oracle_rf_dataset.mae_vs_reference,
        oracle_rf_dataset.r2_vs_reference,
        oracle_rf_dataset.predict_us_mean
    );

    println!("=== 5. Running Distilled RF & Reference Formula in small 4x3 world ===");
    let rf_arc = std::sync::Arc::new(rf_from_teacher);
    rf_arc.reset_telemetry();
    let (world_distilled_rf, _) = run_world_with_behavior(
        "distilled_rf",
        Box::new(ArcBehavior(rf_arc.clone())),
        &out_dir,
    );
    let rf_sim_telemetry = rf_arc.summary();
    println!(
        "Distilled RF world: wall={:.2}ms pop={:.2} gamma={} alpha={:.2} beta={:.2} mean_lat={:.2}us",
        world_distilled_rf.wall_ms,
        world_distilled_rf.final_total_pop,
        world_distilled_rf.final_gamma,
        world_distilled_rf.final_alpha,
        world_distilled_rf.final_beta,
        rf_sim_telemetry.predict_us_mean
    );

    let (world_reference_formula, _) =
        run_world_with_behavior("reference_formula", Box::new(FormulaBehavior), &out_dir);
    println!(
        "Reference Formula world: wall={:.2}ms pop={:.2} gamma={} alpha={:.2} beta={:.2}",
        world_reference_formula.wall_ms,
        world_reference_formula.final_total_pop,
        world_reference_formula.final_gamma,
        world_reference_formula.final_alpha,
        world_reference_formula.final_beta
    );

    let report = FullPipelineReport {
        grid_width: GRID_W,
        grid_height: GRID_H,
        ticks: TICKS,
        heldout_samples: eval_samples.len(),
        baseline_dataset,
        finetune,
        finetuned_dataset,
        distilled_rf_dataset,
        oracle_rf_dataset,
        world_baseline,
        world_finetuned,
        world_distilled_rf,
        world_reference_formula,
        baseline_sim_telemetry,
        finetuned_sim_telemetry,
        rf_sim_telemetry,
    };

    fs::write(
        out_dir.join("summary_report.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    println!("\nWrote {}", out_dir.join("summary_report.json").display());
    Ok(())
}
