//! Headless PBMA runner: scenario/config -> tick loop -> CSV metrics + optional CBOR trace.

use std::io::{BufWriter, Write};
use std::path::PathBuf;

use pbma_core::{CborTraceRecorder, MultiRecorder, SharedRecorder, TickDriver};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalMetricsRecorder,
    EcologicalSpeciesInteraction, deep_time_biosphere_world, early_earth_goe_world,
    rugged_radiation_world,
};
use serde::Deserialize;

/// Built-in planetary scenario preset.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scenario {
    /// Anoxic Early Earth / Great Oxidation Event world.
    #[default]
    EarlyEarth,
    /// Oxygenated rugged highland world for exaptation & flight dispersal.
    RuggedRadiation,
    /// 5,000-tick deep-time evolutionary biosphere world.
    DeepTime,
}

/// Simulation configuration, loaded from a TOML file or built from CLI args.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Scenario preset (`early-earth`, `rugged-radiation`, or `deep-time`).
    pub scenario: Scenario,
    /// World width in cells.
    pub width: u32,
    /// World height in cells.
    pub height: u32,
    /// Number of ticks to simulate.
    pub ticks: u64,
    /// Seed for deterministic runs.
    pub seed: u64,
    /// Optional diffusion rate override.
    pub diffusion: Option<f64>,
    /// Optional CSV output path; stdout when absent.
    pub output: Option<PathBuf>,
    /// Optional CBOR trace output path for `pbma-gui` replay.
    pub cbor_output: Option<PathBuf>,
    /// Tick recording stride for CBOR v3 traces (`1` = every tick).
    pub cbor_stride: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scenario: Scenario::EarlyEarth,
            width: 64,
            height: 32,
            ticks: 100,
            seed: 42,
            diffusion: None,
            output: None,
            cbor_output: None,
            cbor_stride: 1,
        }
    }
}

fn main() {
    let mut config = Config::default();
    let mut cbor_override: Option<PathBuf> = None;
    let mut stride_override: Option<u64> = None;
    let mut scenario_override: Option<Scenario> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            let path = args.next().unwrap_or_else(|| die("--config needs a path"));
            let raw = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| die(&format!("read {path:?}: {e}")));
            config = toml::from_str(&raw).unwrap_or_else(|e| die(&format!("parse {path:?}: {e}")));
        } else if arg == "--cbor" {
            let path = args.next().unwrap_or_else(|| die("--cbor needs a path"));
            cbor_override = Some(PathBuf::from(path));
        } else if arg == "--stride" {
            let raw = args
                .next()
                .unwrap_or_else(|| die("--stride needs a number"));
            let val: u64 = raw
                .parse()
                .unwrap_or_else(|_| die(&format!("invalid --stride {raw:?}")));
            stride_override = Some(val.max(1));
        } else if arg == "--scenario" {
            let name = args
                .next()
                .unwrap_or_else(|| die("--scenario needs a name"));
            scenario_override = Some(match name.as_str() {
                "early-earth" => Scenario::EarlyEarth,
                "rugged-radiation" => Scenario::RuggedRadiation,
                "deep-time" => Scenario::DeepTime,
                _ => die(&format!(
                    "unknown scenario {name:?} (expected 'early-earth', 'rugged-radiation', or 'deep-time')"
                )),
            });
        } else if arg == "--help" || arg == "-h" {
            print_help();
            return;
        } else {
            die(&format!("unknown argument {arg:?} (try --help)"));
        }
    }
    if let Some(cbor) = cbor_override {
        config.cbor_output = Some(cbor);
    }
    if let Some(stride) = stride_override {
        config.cbor_stride = stride;
    }
    if let Some(sc) = scenario_override {
        config.scenario = sc;
    }

    run(config);
}

fn run(config: Config) {
    let (mut world, mut physics, evolution) = match config.scenario {
        Scenario::EarlyEarth => early_earth_goe_world(config.width, config.height, config.seed),
        Scenario::RuggedRadiation => {
            rugged_radiation_world(config.width, config.height, config.seed)
        }
        Scenario::DeepTime => deep_time_biosphere_world(config.width, config.height, config.seed),
    }
    .unwrap_or_else(|e| die(&format!("build world: {e}")));

    if let Some(diff) = config.diffusion {
        physics.diffusion_rate = diff;
    }

    let shared_metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let mut multi = MultiRecorder::new().with(shared_metrics.clone());
    let cbor_handle = config.cbor_output.as_ref().map(|path| {
        let file = std::fs::File::create(path)
            .unwrap_or_else(|e| die(&format!("create {}: {e}", path.display())));
        let rec = SharedRecorder::new(CborTraceRecorder::with_stride(
            BufWriter::new(file),
            config.cbor_stride.max(1),
        ));
        multi.push(rec.clone());
        rec
    });

    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(multi),
    )
    .with_physics_config(physics)
    .with_evolution_config(evolution);

    for tick in 0..config.ticks {
        driver.tick(&mut world, tick);
    }

    if let Some(cbor) = cbor_handle {
        let mut guard = cbor
            .lock()
            .unwrap_or_else(|e| die(&format!("cbor lock: {e}")));
        if let Some(err) = guard.last_error() {
            die(&format!("write cbor trace: {err}"));
        }
        guard
            .write_phylogeny_for(&world)
            .unwrap_or_else(|e| die(&format!("write cbor phylogeny: {e}")));
        guard
            .flush()
            .unwrap_or_else(|e| die(&format!("flush cbor trace: {e}")));
    }

    let csv = {
        let guard = shared_metrics
            .lock()
            .unwrap_or_else(|e| die(&format!("metrics lock: {e}")));
        guard.to_csv()
    };

    let mut out: Box<dyn Write> = match &config.output {
        Some(path) => Box::new(
            std::fs::File::create(path).unwrap_or_else(|e| die(&format!("create {path:?}: {e}"))),
        ),
        None => Box::new(std::io::stdout().lock()),
    };
    out.write_all(csv.as_bytes())
        .unwrap_or_else(|e| die(&format!("write csv: {e}")));
}

fn print_help() {
    println!(
        "pbma-cli [--config <config.toml>] [--scenario early-earth|rugged-radiation|deep-time] [--cbor <trace.cbor>] [--stride <N>]"
    );
    println!("Runs the evolutionary PBMA simulation and emits ecological CSV metrics.");
}

fn die(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2);
}
