//! Reproducible evaluation suite for the refactored evolutionary `pbma`
//! framework (`crates/pbma-core` + `crates/pbma-sim`).
//!
//! Writes metrics, CBOR traces, phylogenetic trees, and `summary.json` into
//! `experiments/evolution_eval/`.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;
use std::time::Instant;

use pbma_core::model::{
    CoreTrait, GasKey, Species, SurfaceCover, TerrainProfile, TraitVector, UnevennessHistogram,
    UvShieldingLevel,
};
use pbma_core::phylogeny::{
    BranchLengthMode, DistanceMetric, build_neighbor_joining, cophenetic_correlation, faith_pd,
    robinson_foulds_distance,
};
use pbma_core::ports::Recorder;
use pbma_core::{
    CborTraceRecorder, EvolutionConfig, GradientEstimator, MultiRecorder, PlanetPhysicsConfig,
    SharedRecorder, TickDriver, Topology, World, WorldBuilder,
};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalMetricsRecorder,
    EcologicalSpeciesInteraction, FunctionalGuild, FunctionalGuildClassifier,
    deep_time_biosphere_world, early_earth_goe_world, hyperoptimal_vs_harsh_worlds,
    prehistoric_exaptation_world,
};
use serde::Serialize;

#[derive(Serialize)]
struct BiodiversityRow {
    tick: u64,
    total_pop: f64,
    alpha: f64,
    beta: f64,
    gamma: usize,
    shannon: f64,
    simpson: f64,
    lineages: usize,
    occupancy: f64,
}

#[derive(Serialize)]
struct GoeRow {
    tick: u64,
    total_pop: f64,
    gamma: usize,
    lineages: usize,
    shannon: f64,
    o2: f64,
    ch4: f64,
    co2: f64,
    o3: f64,
    h2: f64,
    mean_temp_k: f64,
    mean_uv: f64,
    shielded_cells: usize,
    mean_chm: f64,
    mean_aph: f64,
    mean_pht: f64,
    max_pht: f64,
    mean_def: f64,
    mean_oxr: f64,
    mean_uv_shield: f64,
    live_species_count: usize,
    metabolism_biomass: BTreeMap<String, f64>,
}

#[derive(Serialize)]
struct PhylogenyNodeSummary {
    id_raw: u64,
    name: String,
    parent_raw: Option<u64>,
    spawn_tick: u64,
    extinct_tick: Option<u64>,
    cause: String,
    dominant_metabolism: String,
    centroid_chm: f64,
    centroid_aph: f64,
    centroid_pht: f64,
    centroid_def: f64,
    centroid_oxr: f64,
}

#[derive(Serialize)]
struct AntiDemonRow {
    tick: u64,
    specialist_pop: f64,
    god_pop: f64,
    total_pop: f64,
    shannon: f64,
}

#[derive(Serialize)]
struct ExaptationRow {
    tick: u64,
    flora_pop: f64,
    hetero_pop: f64,
    gamma: usize,
    lineages: usize,
    mean_temp_k: f64,
    mean_wind_ms: f64,
    mean_srf: f64,
    max_srf: f64,
    mean_body_mass: f64,
    min_body_mass: f64,
    mean_def: f64,
    mean_locomotor: f64,
    mean_glide_factor: f64,
    max_glide_factor: f64,
    highland_hetero_share: f64,
}

#[derive(Serialize)]
struct BenchRow {
    label: String,
    width: u32,
    height: u32,
    cells: u32,
    ticks: u64,
    evolution_enabled: bool,
    seq_ms_per_tick: f64,
    par_ms_per_tick: f64,
    speedup: f64,
    bit_identical_cbor: bool,
}

#[derive(Serialize)]
struct MetricMeanSd {
    mean: f64,
    sd: f64,
    min: f64,
    max: f64,
}

#[derive(Serialize)]
struct MultiSeedSummary {
    seeds: Vec<u64>,
    hyperoptimal_alpha: MetricMeanSd,
    hyperoptimal_beta: MetricMeanSd,
    hyperoptimal_gamma: MetricMeanSd,
    hyperoptimal_shannon: MetricMeanSd,
    hyperoptimal_biomass: MetricMeanSd,
    harsh_alpha: MetricMeanSd,
    harsh_beta: MetricMeanSd,
    harsh_gamma: MetricMeanSd,
    harsh_shannon: MetricMeanSd,
    harsh_biomass: MetricMeanSd,
    goe_o2: MetricMeanSd,
    goe_o3: MetricMeanSd,
    goe_max_pht: MetricMeanSd,
    goe_lineages: MetricMeanSd,
    goe_emergence_rate: f64,
    exaptation_srf: MetricMeanSd,
    exaptation_max_glide: MetricMeanSd,
    exaptation_highland_share: MetricMeanSd,
    exaptation_lineages: MetricMeanSd,
    anti_demon_gamma175_specialist: MetricMeanSd,
    anti_demon_gamma175_demon: MetricMeanSd,
    anti_demon_gamma100_specialist: MetricMeanSd,
    anti_demon_gamma100_demon: MetricMeanSd,
}

#[derive(Serialize)]
struct SummaryReport {
    hyperoptimal: Vec<BiodiversityRow>,
    harsh: Vec<BiodiversityRow>,
    goe: Vec<GoeRow>,
    goe_phylogeny: Vec<PhylogenyNodeSummary>,
    goe_newick: String,
    anti_demon: Vec<AntiDemonRow>,
    exaptation: Vec<ExaptationRow>,
    exaptation_phylogeny_total: usize,
    exaptation_phylogeny_live: usize,
    benchmarks: Vec<BenchRow>,
    multiseed: MultiSeedSummary,
}

#[derive(Serialize)]
struct DeepTimeRow {
    tick: u64,
    total_pop: f64,
    gamma: usize,
    lineages: usize,
    o2: f64,
    co2: f64,
    ch4: f64,
    o3: f64,
    h2: f64,
    mean_temp_k: f64,
    mean_uv: f64,
    mean_log_mass: f64,
    mean_medium_affinity: f64,
    mean_endothermy: f64,
    guild_biomass: [f64; 7],
    guild_richness: [usize; 7],
    live_species_count: usize,
    open_loop_co2: f64,
    open_loop_temp_k: f64,
}

#[derive(Serialize)]
struct DeepTimeTraitPoint {
    species: String,
    guild: String,
    log_body_mass: f64,
    medium_affinity: f64,
    endothermy_effort: f64,
    aerobic_redox: f64,
    biomass: f64,
}

#[derive(Serialize)]
struct DeepTimeTraitSnapshot {
    tick: u64,
    points: Vec<DeepTimeTraitPoint>,
}

#[derive(Serialize)]
struct DeepTimeSummary {
    width: u32,
    height: u32,
    seed: u64,
    total_ticks: u64,
    elapsed_seconds: f64,
    cbor_v3_strided_bytes: u64,
    cbor_unstrided_200tick_bytes: u64,
    cbor_projected_5000_unstrided_bytes: u64,
    guild_names: Vec<String>,
    rows: Vec<DeepTimeRow>,
    trait_snapshots: Vec<DeepTimeTraitSnapshot>,
    total_lineages: usize,
    live_lineages: usize,
    true_chronogram_newick: String,
    true_phenotypic_newick: String,
    nj_hellinger_newick: String,
    nj_cophenetic: Option<f64>,
    nj_rf_norm: Option<f64>,
    faith_pd_ticks: f64,
    faith_pd_pheno: f64,
}

#[derive(Serialize)]
struct TerrainCellSummary {
    mean_elevation_m: f32,
    water_fraction: f32,
    highland_fraction: f32,
    unevenness_index: f32,
    shelter_cover: f32,
    hydrothermal_h2_flux: f32,
}

#[derive(Serialize)]
struct GoeCellState {
    o2: f32,
    ch4: f32,
    o3: f32,
    co2: f32,
    temperature_k: f32,
    surface_uv: f32,
    pressure_pa: f32,
    wind_east_ms: f32,
    wind_north_ms: f32,
    total_pop: f32,
    local_richness: u16,
    dominant_species: String,
    dominant_metabolism: String,
    mean_chm: f32,
    mean_pht: f32,
    mean_oxr: f32,
}

#[derive(Serialize)]
struct GoeGridTick {
    tick: u64,
    cells: Vec<GoeCellState>,
}

#[derive(Serialize)]
struct GoePassSnapshot {
    width: u32,
    height: u32,
    terrain: Vec<TerrainCellSummary>,
    ticks: Vec<GoeGridTick>,
}

#[derive(Serialize)]
struct ExaptationCellState {
    pressure_pa: f32,
    wind_east_ms: f32,
    wind_north_ms: f32,
    temperature_k: f32,
    flora_pop: f32,
    hetero_pop: f32,
    local_richness: u16,
    mean_srf: f32,
    mean_body_mass: f32,
    mean_glide_factor: f32,
    dominant_hetero: String,
}

#[derive(Serialize)]
struct ExaptationGridTick {
    tick: u64,
    cells: Vec<ExaptationCellState>,
}

#[derive(Serialize)]
struct ExaptationPassSnapshot {
    width: u32,
    height: u32,
    terrain: Vec<TerrainCellSummary>,
    ticks: Vec<ExaptationGridTick>,
    phylogeny: Vec<PhylogenyNodeSummary>,
}

#[derive(Serialize)]
struct SinglePassSnapshots {
    goe_pass: GoePassSnapshot,
    exaptation_pass: ExaptationPassSnapshot,
}

fn capture_terrain(world: &World) -> Vec<TerrainCellSummary> {
    world
        .grid()
        .iter_row_major()
        .map(|(_, _, c)| {
            let t = &c.env.terrain;
            TerrainCellSummary {
                mean_elevation_m: t.mean_elevation_m as f32,
                water_fraction: t.surface_cover.water_fraction() as f32,
                highland_fraction: (t.surface_cover.highland + t.surface_cover.alpine) as f32,
                unevenness_index: t.unevenness_index() as f32,
                shelter_cover: t.shelter_cover as f32,
                hydrothermal_h2_flux: t.hydrothermal_h2_flux as f32,
            }
        })
        .collect()
}

fn capture_goe_grid_tick(world: &World, tick: u64) -> GoeGridTick {
    let cells = world
        .grid()
        .iter_row_major()
        .map(|(_, _, cell)| {
            let mut total_pop = 0.0;
            let mut richness = 0u16;
            let mut sum_mth = 0.0;
            let mut sum_oph = 0.0;
            let mut sum_aer = 0.0;
            let mut dom_amt = -1.0_f64;
            let mut dom_name = String::from("None");
            let mut dom_met = String::from("None");

            for (sid, pop) in &cell.populations {
                let amt = pop.amount.value();
                if amt <= 0.0 {
                    continue;
                }
                if let Ok(sp) = world.registry().get(*sid) {
                    let eff = sp
                        .traits
                        .effective_core(&pop.trait_mean_offset, world.trait_schema());
                    richness = richness.saturating_add(1);
                    total_pop += amt;
                    let oxr = eff.aerobic_redox.clamp(0.0, 1.0);
                    sum_mth += amt * eff.chemotrophy_effort.clamp(0.0, 1.0) * (1.0 - oxr);
                    sum_oph += amt * eff.phototrophy_effort.clamp(0.0, 1.0) * oxr;
                    sum_aer += amt * eff.heterotrophy_effort.clamp(0.0, 1.0) * oxr;
                    if amt > dom_amt {
                        dom_amt = amt;
                        dom_name = sp.name.clone();
                        let eff_tv = TraitVector {
                            core: eff,
                            ..Default::default()
                        };
                        dom_met = dominant_metabolism_label(&eff_tv);
                    }
                }
            }
            let norm = total_pop.max(1e-9);
            GoeCellState {
                o2: cell.env.gas(GasKey::O2).value() as f32,
                ch4: cell.env.gas(GasKey::CH4).value() as f32,
                o3: cell.env.gas(GasKey::O3).value() as f32,
                co2: cell.env.gas(GasKey::CO2).value() as f32,
                temperature_k: cell.env.temperature_k as f32,
                surface_uv: cell.env.uv.surface_uv_wm2 as f32,
                pressure_pa: cell.env.pressure.total_pa as f32,
                wind_east_ms: cell.env.wind.east_ms as f32,
                wind_north_ms: cell.env.wind.north_ms as f32,
                total_pop: total_pop as f32,
                local_richness: richness,
                dominant_species: dom_name,
                dominant_metabolism: dom_met,
                mean_chm: (sum_mth / norm) as f32,
                mean_pht: (sum_oph / norm) as f32,
                mean_oxr: (sum_aer / norm) as f32,
            }
        })
        .collect();
    GoeGridTick { tick, cells }
}

fn capture_exaptation_grid_tick(world: &World, tick: u64) -> ExaptationGridTick {
    let gravity = world.params().gravity();
    let cells = world
        .grid()
        .iter_row_major()
        .map(|(_, _, cell)| {
            let air_density = cell.env.pressure.air_density_kg_m3;
            let mut flora_pop = 0.0;
            let mut hetero_pop = 0.0;
            let mut richness = 0u16;
            let mut sum_integ = 0.0;
            let mut sum_mass = 0.0;
            let mut sum_glide = 0.0;
            let mut dom_het_amt = -1.0_f64;
            let mut dom_het = String::from("None");

            for (sid, pop) in &cell.populations {
                let amt = pop.amount.value();
                if amt <= 0.0 {
                    continue;
                }
                if let Ok(sp) = world.registry().get(*sid) {
                    let eff = sp
                        .traits
                        .effective_core(&pop.trait_mean_offset, world.trait_schema());
                    richness = richness.saturating_add(1);
                    let pht = eff.phototrophy_effort.clamp(0.0, 1.0);
                    let het = eff.heterotrophy_effort.clamp(0.0, 1.0);
                    let oxr = eff.aerobic_redox.clamp(0.0, 1.0);
                    if pht * oxr > het * oxr {
                        flora_pop += amt;
                    } else {
                        hetero_pop += amt;
                        sum_integ += amt * eff.surface_exchange;
                        sum_mass += amt * eff.body_mass_kg();
                        sum_glide += amt * eff.glide_factor(air_density, gravity);
                        if amt > dom_het_amt {
                            dom_het_amt = amt;
                            dom_het = sp.name.clone();
                        }
                    }
                }
            }
            let norm = hetero_pop.max(1e-9);
            ExaptationCellState {
                pressure_pa: cell.env.pressure.total_pa as f32,
                wind_east_ms: cell.env.wind.east_ms as f32,
                wind_north_ms: cell.env.wind.north_ms as f32,
                temperature_k: cell.env.temperature_k as f32,
                flora_pop: flora_pop as f32,
                hetero_pop: hetero_pop as f32,
                local_richness: richness,
                mean_srf: (sum_integ / norm) as f32,
                mean_body_mass: if hetero_pop > 0.0 {
                    (sum_mass / norm) as f32
                } else {
                    0.0
                },
                mean_glide_factor: (sum_glide / norm) as f32,
                dominant_hetero: dom_het,
            }
        })
        .collect();
    ExaptationGridTick { tick, cells }
}

fn collect_phylogeny_nodes(world: &World) -> Vec<PhylogenyNodeSummary> {
    world
        .phylogeny()
        .nodes()
        .iter()
        .map(|n| PhylogenyNodeSummary {
            id_raw: n.id.raw,
            name: n.name.clone(),
            parent_raw: n.parent.map(|p| p.raw),
            spawn_tick: n.spawn_tick,
            extinct_tick: n.extinct_tick,
            cause: format!("{:?}", n.cause),
            dominant_metabolism: dominant_metabolism_label(&n.centroid_traits),
            centroid_chm: n.centroid_traits.core.chemotrophy_effort
                * (1.0 - n.centroid_traits.core.aerobic_redox),
            centroid_aph: n.centroid_traits.core.phototrophy_effort
                * (1.0 - n.centroid_traits.core.aerobic_redox),
            centroid_pht: n.centroid_traits.core.phototrophy_effort
                * n.centroid_traits.core.aerobic_redox,
            centroid_def: n.centroid_traits.core.defense_investment,
            centroid_oxr: n.centroid_traits.core.heterotrophy_effort
                * n.centroid_traits.core.aerobic_redox,
        })
        .collect()
}

fn gas_total(gas_totals: &[(String, f64)], sym: &str) -> f64 {
    gas_totals
        .iter()
        .find(|(s, _)| s == sym)
        .map_or(0.0, |(_, v)| *v)
}

fn dominant_metabolism_label(traits: &TraitVector) -> String {
    let oxr = traits.core.aerobic_redox.clamp(0.0, 1.0);
    let candidates = [
        ("Oxygenic", traits.core.phototrophy_effort * oxr),
        ("Anoxygenic", traits.core.phototrophy_effort * (1.0 - oxr)),
        ("Methanogen", traits.core.chemotrophy_effort * (1.0 - oxr)),
        ("Aerobic", traits.core.heterotrophy_effort * oxr),
        ("Fermenter", traits.core.heterotrophy_effort * (1.0 - oxr)),
        ("Predator", traits.core.predation_effort),
    ];
    candidates
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or_else(|| "Basal".into(), |(name, _)| name.to_owned())
}

fn run_biodiversity_contrast(out_dir: &Path) -> (Vec<BiodiversityRow>, Vec<BiodiversityRow>) {
    let ((mut hyper_w, hyper_p, hyper_e), (mut harsh_w, harsh_p, harsh_e)) =
        hyperoptimal_vs_harsh_worlds(16, 10, 42).expect("valid contrast worlds");

    let run_one = |world: &mut World,
                   physics: PlanetPhysicsConfig,
                   mut evolution: EvolutionConfig,
                   csv_name: &str|
     -> Vec<BiodiversityRow> {
        // Raise niche-packing ceiling so Hypothesis H3 is not artificially clipped.
        evolution.max_live_species = 128;
        let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
        let mut driver = TickDriver::new(
            Box::new(BiochemicalEnvInteraction::standard()),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(metrics.clone()),
        )
        .with_physics_config(physics)
        .with_evolution_config(evolution);

        for t in 0..150 {
            driver.tick(world, t);
        }

        let guard = metrics.lock().expect("lock metrics");
        fs::write(out_dir.join(csv_name), guard.to_csv()).expect("write contrast csv");
        guard
            .rows()
            .iter()
            .map(|r| BiodiversityRow {
                tick: r.tick,
                total_pop: r.total_population,
                alpha: r.alpha_diversity_occupied,
                beta: r.beta_diversity,
                gamma: r.gamma_diversity,
                shannon: r.shannon_diversity,
                simpson: r.simpson_diversity,
                lineages: r.total_lineages,
                occupancy: r.occupancy_fraction,
            })
            .collect()
    };

    let hyper_rows = run_one(&mut hyper_w, hyper_p, hyper_e, "hyperoptimal_metrics.csv");
    let harsh_rows = run_one(&mut harsh_w, harsh_p, harsh_e, "harsh_metrics.csv");
    (hyper_rows, harsh_rows)
}

fn run_goe_emergence(
    out_dir: &Path,
) -> (
    Vec<GoeRow>,
    Vec<PhylogenyNodeSummary>,
    String,
    GoePassSnapshot,
) {
    // Seed ONLY anaerobic methanogens (`oxygenic_phototrophy = 0.0`) on an anoxic world.
    let methanogen = TraitVector::default()
        .with(CoreTrait::OptimalTemperatureK.into(), 295.0)
        .with(CoreTrait::TemperatureToleranceK.into(), 12.0)
        .with(CoreTrait::ChemotrophyEffort.into(), 0.75)
        .with(CoreTrait::PhototrophyEffort.into(), 0.0)
        .with(CoreTrait::AerobicRedox.into(), 0.05)
        .with(CoreTrait::DefenseInvestment.into(), 0.15)
        .with(CoreTrait::LogBodyMass.into(), -12.0);

    let mut world = WorldBuilder::new(16, 10)
        .topology(Topology::Planetary)
        .day_length(0)
        .latitudinal_temperature(301.0, 268.0)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::CO2, 12.0)
        .gas(GasKey::CH4, 3.0)
        .gas(GasKey::H2O, 4.0)
        .gas(GasKey::H2, 1.0)
        .gas(GasKey::O2, 0.0)
        .gas(GasKey::O3, 0.0)
        .organic_matter(3.0)
        .init_terrain(|x, y, w, h, terrain| {
            let fx = f64::from(x) / f64::from(w.max(1));
            let fy = f64::from(y) / f64::from(h.max(1));
            let shelf = ((fx * std::f64::consts::TAU).sin() * 0.5 + 0.5)
                * (fy * std::f64::consts::PI).sin();
            let vent = if (x + y).is_multiple_of(4) { 0.08 } else { 0.0 };
            if shelf > 0.35 {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::shallow_sea(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -35.0,
                    shelter_cover: 0.20,
                    hydrothermal_h2_flux: vent,
                    hydrothermal_co2_flux: vent * 0.5,
                };
            } else {
                *terrain = TerrainProfile {
                    surface_cover: SurfaceCover::deep_ocean(),
                    unevenness: UnevennessHistogram::uniformly_flat(),
                    mean_elevation_m: -1800.0,
                    shelter_cover: 0.10,
                    hydrothermal_h2_flux: 0.04 + vent * 0.5,
                    hydrothermal_co2_flux: 0.03,
                };
            }
        })
        .seed_species_everywhere(Species::new("methanogen", methanogen), 20.0)
        .build()
        .expect("valid GOE world");

    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let cbor_file = File::create(out_dir.join("early_earth_goe.cbor")).expect("create goe cbor");
    let cbor = SharedRecorder::new(CborTraceRecorder::new(BufWriter::new(cbor_file)));
    let multi = MultiRecorder::new()
        .with(metrics.clone())
        .with(cbor.clone());

    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(multi),
    )
    .with_physics_config(PlanetPhysicsConfig::earth_like())
    .with_evolution_config(EvolutionConfig {
        seed: 42,
        ..EvolutionConfig::standard()
    });

    let mut goe_rows = Vec::with_capacity(200);
    let terrain_snap = capture_terrain(&world);
    let mut grid_ticks = Vec::new();
    for t in 0..200 {
        driver.tick(&mut world, t);
        if matches!(t, 0 | 80 | 199) {
            grid_ticks.push(capture_goe_grid_tick(&world, t));
        }

        let guard = metrics.lock().expect("lock metrics");
        let last = guard.rows().last().expect("recorded tick");

        let mut total_w = 0.0;
        let mut sum_mth = 0.0;
        let mut sum_aph = 0.0;
        let mut sum_oph = 0.0;
        let mut max_oph = 0.0_f64;
        let mut sum_oxd = 0.0;
        let mut sum_aer = 0.0;
        let mut sum_uvs = 0.0;
        let mut metabolism_biomass: BTreeMap<String, f64> = BTreeMap::new();

        for cell in world.cells() {
            for (sid, pop) in &cell.populations {
                let w = pop.amount.value();
                if w <= 0.0 {
                    continue;
                }
                if let Ok(sp) = world.registry().get(*sid) {
                    let eff = sp
                        .traits
                        .effective_core(&pop.trait_mean_offset, world.trait_schema());
                    let eff_vec = TraitVector {
                        core: eff,
                        custom: Vec::new(),
                    };
                    let met_label = dominant_metabolism_label(&eff_vec);
                    *metabolism_biomass.entry(met_label).or_insert(0.0) += w;
                    let oxr = eff.aerobic_redox.clamp(0.0, 1.0);
                    total_w += w;
                    sum_mth += w * eff.chemotrophy_effort.clamp(0.0, 1.0) * (1.0 - oxr);
                    sum_aph += w * eff.phototrophy_effort.clamp(0.0, 1.0) * (1.0 - oxr);
                    let oph = eff.phototrophy_effort.clamp(0.0, 1.0) * oxr;
                    sum_oph += w * oph;
                    max_oph = max_oph.max(oph);
                    sum_oxd += w * eff.defense_investment.clamp(0.0, 1.0);
                    sum_aer += w * eff.heterotrophy_effort.clamp(0.0, 1.0) * oxr;
                    sum_uvs += w * eff.defense_investment.clamp(0.0, 1.0);
                }
            }
        }
        let norm = total_w.max(1e-9);
        let shielded = world
            .cells()
            .iter()
            .filter(|c| c.env.uv.shielding_level > UvShieldingLevel::Exposed)
            .count();

        goe_rows.push(GoeRow {
            tick: t,
            total_pop: last.total_population,
            gamma: last.gamma_diversity,
            lineages: last.total_lineages,
            shannon: last.shannon_diversity,
            o2: gas_total(&last.gas_totals, "O2"),
            ch4: gas_total(&last.gas_totals, "CH4"),
            co2: gas_total(&last.gas_totals, "CO2"),
            o3: gas_total(&last.gas_totals, "O3"),
            h2: gas_total(&last.gas_totals, "H2"),
            mean_temp_k: last.mean_temperature_k,
            mean_uv: last.mean_uv,
            shielded_cells: shielded,
            mean_chm: sum_mth / norm,
            mean_aph: sum_aph / norm,
            mean_pht: sum_oph / norm,
            max_pht: max_oph,
            mean_def: sum_oxd / norm,
            mean_oxr: sum_aer / norm,
            mean_uv_shield: sum_uvs / norm,
            live_species_count: world.registry().len(),
            metabolism_biomass,
        });
    }

    {
        let mut cbor_guard = cbor.lock().expect("lock cbor");
        cbor_guard.write_phylogeny().expect("write goe phylogeny");
        cbor_guard.flush().expect("flush cbor");
    }
    fs::write(
        out_dir.join("goe_metrics.csv"),
        metrics.lock().expect("lock metrics").to_csv(),
    )
    .expect("write goe csv");

    let phylo_nodes = collect_phylogeny_nodes(&world);
    let newick = world
        .phylogeny()
        .to_newick(199, BranchLengthMode::ChronogramTicks);
    let pass_snap = GoePassSnapshot {
        width: world.width(),
        height: world.height(),
        terrain: terrain_snap,
        ticks: grid_ticks,
    };
    (goe_rows, phylo_nodes, newick, pass_snap)
}

fn run_anti_demon(out_dir: &Path) -> Vec<AntiDemonRow> {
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

    let mut world = WorldBuilder::new(8, 6)
        .topology(Topology::Toroidal)
        .day_length(0)
        .temperature_and_light(292.0, 0.9)
        .gas(GasKey::N2, 75.0)
        .gas(GasKey::CO2, 2000.0)
        .gas(GasKey::H2O, 2000.0)
        .gas(GasKey::H2, 200.0)
        .gas(GasKey::O2, 10.0)
        .organic_matter(200.0)
        .seed_species_everywhere(Species::new("lean_specialist", lean_specialist), 20.0)
        .seed_species_everywhere(Species::new("god_species", god_species), 20.0)
        .build()
        .expect("valid anti-demon world");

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

    for t in 0..80 {
        driver.tick(&mut world, t);
    }

    let guard = metrics.lock().expect("lock metrics");
    fs::write(out_dir.join("anti_demon_metrics.csv"), guard.to_csv())
        .expect("write anti demon csv");
    guard
        .rows()
        .iter()
        .map(|r| {
            let spec = r
                .species_populations
                .iter()
                .find(|(n, _)| n == "lean_specialist")
                .map_or(0.0, |(_, v)| *v);
            let god = r
                .species_populations
                .iter()
                .find(|(n, _)| n == "god_species")
                .map_or(0.0, |(_, v)| *v);
            AntiDemonRow {
                tick: r.tick,
                specialist_pop: spec,
                god_pop: god,
                total_pop: r.total_population,
                shannon: r.shannon_diversity,
            }
        })
        .collect()
}

fn run_prehistoric_exaptation(
    out_dir: &Path,
) -> (Vec<ExaptationRow>, usize, usize, ExaptationPassSnapshot) {
    let (mut world, physics, evolution) =
        prehistoric_exaptation_world(16, 10, 42).expect("valid prehistoric world");

    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let cbor_file =
        File::create(out_dir.join("prehistoric_exaptation.cbor")).expect("create exaptation cbor");
    let cbor = SharedRecorder::new(CborTraceRecorder::new(BufWriter::new(cbor_file)));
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
    .with_evolution_config(evolution);

    let mut rows = Vec::with_capacity(200);
    let terrain_snap = capture_terrain(&world);
    let mut grid_ticks = Vec::new();
    for t in 0..200 {
        driver.tick(&mut world, t);
        if matches!(t, 0 | 199) {
            grid_ticks.push(capture_exaptation_grid_tick(&world, t));
        }
        let guard = metrics.lock().expect("lock metrics");
        let last = guard.rows().last().expect("recorded tick");

        let mut flora_pop = 0.0;
        let mut hetero_pop = 0.0;
        let mut highland_hetero = 0.0;
        let mut sum_integ = 0.0;
        let mut max_integ = 0.0_f64;
        let mut sum_mass = 0.0;
        let mut min_mass = f64::INFINITY;
        let mut sum_armor = 0.0;
        let mut sum_loco = 0.0;
        let mut sum_glide = 0.0;
        let mut max_glide = 0.0_f64;

        let gravity = world.params().gravity();
        for cell in world.cells() {
            let air_density = cell.env.pressure.air_density_kg_m3;
            let is_highland = cell.env.terrain.surface_cover.highland
                + cell.env.terrain.surface_cover.alpine
                > 0.3;
            for (sid, pop) in &cell.populations {
                let w = pop.amount.value();
                if w <= 0.0 {
                    continue;
                }
                if let Ok(sp) = world.registry().get(*sid) {
                    let eff = sp
                        .traits
                        .effective_core(&pop.trait_mean_offset, world.trait_schema());
                    let pht = eff.phototrophy_effort.clamp(0.0, 1.0);
                    let het = eff.heterotrophy_effort.clamp(0.0, 1.0);
                    let oxr = eff.aerobic_redox.clamp(0.0, 1.0);
                    if pht * oxr > het * oxr {
                        flora_pop += w;
                    } else {
                        hetero_pop += w;
                        if is_highland {
                            highland_hetero += w;
                        }
                        let mass_kg = eff.body_mass_kg();
                        sum_integ += w * eff.surface_exchange;
                        max_integ = max_integ.max(eff.surface_exchange);
                        sum_mass += w * mass_kg;
                        min_mass = min_mass.min(mass_kg);
                        sum_armor += w * eff.defense_investment;
                        sum_loco += w * eff.locomotor_power;
                        let glide = eff.glide_factor(air_density, gravity);
                        sum_glide += w * glide;
                        max_glide = max_glide.max(glide);
                    }
                }
            }
        }
        let norm = hetero_pop.max(1e-9);
        rows.push(ExaptationRow {
            tick: t,
            flora_pop,
            hetero_pop,
            gamma: last.gamma_diversity,
            lineages: last.total_lineages,
            mean_temp_k: last.mean_temperature_k,
            mean_wind_ms: last.mean_wind_speed_ms,
            mean_srf: sum_integ / norm,
            max_srf: max_integ,
            mean_body_mass: sum_mass / norm,
            min_body_mass: if min_mass.is_finite() { min_mass } else { 0.0 },
            mean_def: sum_armor / norm,
            mean_locomotor: sum_loco / norm,
            mean_glide_factor: sum_glide / norm,
            max_glide_factor: max_glide,
            highland_hetero_share: highland_hetero / norm,
        });
    }

    {
        let mut cbor_guard = cbor.lock().expect("lock cbor");
        cbor_guard
            .write_phylogeny()
            .expect("write exaptation phylogeny");
        cbor_guard.flush().expect("flush cbor");
    }
    fs::write(
        out_dir.join("prehistoric_exaptation_metrics.csv"),
        metrics.lock().expect("lock metrics").to_csv(),
    )
    .expect("write exaptation csv");

    let phylogeny = collect_phylogeny_nodes(&world);
    let pass_snap = ExaptationPassSnapshot {
        width: world.width(),
        height: world.height(),
        terrain: terrain_snap,
        ticks: grid_ticks,
        phylogeny,
    };

    (
        rows,
        world.phylogeny().len(),
        world.phylogeny().live_nodes().count(),
        pass_snap,
    )
}

fn bench_grid(
    label: &str,
    width: u32,
    height: u32,
    ticks: u64,
    evolution_enabled: bool,
    estimator: GradientEstimator,
) -> BenchRow {
    let run_mode = |parallel: bool| -> (f64, Vec<u8>) {
        let (mut world, physics, mut evo) =
            early_earth_goe_world(width, height, 42).expect("valid bench world");
        if !evolution_enabled {
            evo = EvolutionConfig::disabled();
        } else {
            evo.gradient_estimator = estimator;
        }
        let mut cbor_buf = Vec::new();
        {
            let mut driver = TickDriver::new(
                Box::new(BiochemicalEnvInteraction::standard()),
                Box::new(EcologicalSpeciesInteraction::standard()),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(DummySink),
            )
            .with_physics_config(physics)
            .with_evolution_config(evo)
            .with_parallel(parallel);

            // Warmup 1 tick to stabilize pools/scratch.
            driver.tick(&mut world, 0);
            let start = Instant::now();
            for t in 1..=ticks {
                driver.tick(&mut world, t);
            }
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            let mut rec = CborTraceRecorder::new(&mut cbor_buf);
            rec.record(ticks, &world);
            rec.finish().expect("flush bench cbor");
            (elapsed_ms / ticks as f64, cbor_buf)
        }
    };

    let (seq_ms, seq_bytes) = run_mode(false);
    let (par_ms, par_bytes) = run_mode(true);
    BenchRow {
        label: label.to_owned(),
        width,
        height,
        cells: width * height,
        ticks,
        evolution_enabled,
        seq_ms_per_tick: seq_ms,
        par_ms_per_tick: par_ms,
        speedup: if par_ms > 0.0 { seq_ms / par_ms } else { 1.0 },
        bit_identical_cbor: seq_bytes == par_bytes,
    }
}

struct DummySink;
impl Recorder for DummySink {
    fn record(&mut self, _tick: u64, _world: &World) {}
}

fn summarize_vec(vals: &[f64]) -> MetricMeanSd {
    let n = vals.len().max(1) as f64;
    let mean = vals.iter().sum::<f64>() / n;
    let var = if vals.len() > 1 {
        vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (vals.len() - 1) as f64
    } else {
        0.0
    };
    let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
    let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    MetricMeanSd {
        mean,
        sd: var.sqrt(),
        min,
        max,
    }
}

fn run_multiseed_suite() -> MultiSeedSummary {
    let seeds: Vec<u64> = (42..52).collect();
    let mut h_alpha = Vec::new();
    let mut h_beta = Vec::new();
    let mut h_gamma = Vec::new();
    let mut h_shannon = Vec::new();
    let mut h_pop = Vec::new();
    let mut r_alpha = Vec::new();
    let mut r_beta = Vec::new();
    let mut r_gamma = Vec::new();
    let mut r_shannon = Vec::new();
    let mut r_pop = Vec::new();

    let mut g_o2 = Vec::new();
    let mut g_o3 = Vec::new();
    let mut g_oph = Vec::new();
    let mut g_lin = Vec::new();
    let mut g_emerged = 0usize;

    let mut e_integ = Vec::new();
    let mut e_glide = Vec::new();
    let mut e_high = Vec::new();
    let mut e_lin = Vec::new();

    let mut ad175_spec = Vec::new();
    let mut ad175_demon = Vec::new();
    let mut ad100_spec = Vec::new();
    let mut ad100_demon = Vec::new();

    let outcomes: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                s.spawn(move || {
                    // 1. Hyperoptimal vs Harsh
                    let ((mut hw, hp, mut he), (mut rw, rp, mut re)) =
                        hyperoptimal_vs_harsh_worlds(12, 8, seed)
                            .expect("valid multiseed contrast");
                    he.max_live_species = 128;
                    re.max_live_species = 128;
                    let mut h_metrics = (0.0, 0.0, 0.0, 0.0, 0.0);
                    let mut r_metrics = (0.0, 0.0, 0.0, 0.0, 0.0);
                    for (w, p, e, dst) in [
                        (&mut hw, hp, he, &mut h_metrics),
                        (&mut rw, rp, re, &mut r_metrics),
                    ] {
                        let m = SharedRecorder::new(EcologicalMetricsRecorder::new());
                        let mut drv = TickDriver::new(
                            Box::new(BiochemicalEnvInteraction::standard()),
                            Box::new(EcologicalSpeciesInteraction::standard()),
                            Box::new(BiomechanicsMigration::standard()),
                            Box::new(m.clone()),
                        )
                        .with_physics_config(p)
                        .with_evolution_config(e)
                        .with_parallel(false);
                        for t in 0..150 {
                            drv.tick(w, t);
                        }
                        let guard = m.lock().expect("lock");
                        let last = guard.rows().last().expect("row");
                        *dst = (
                            last.alpha_diversity_occupied,
                            last.beta_diversity,
                            last.gamma_diversity as f64,
                            last.shannon_diversity,
                            last.total_population,
                        );
                    }

                    // 2. GOE (12x8, 220 ticks)
                    let (mut gw, gp, ge) = early_earth_goe_world(12, 8, seed).expect("valid goe");
                    let gm = SharedRecorder::new(EcologicalMetricsRecorder::new());
                    let mut gdrv = TickDriver::new(
                        Box::new(BiochemicalEnvInteraction::standard()),
                        Box::new(EcologicalSpeciesInteraction::standard()),
                        Box::new(BiomechanicsMigration::standard()),
                        Box::new(gm.clone()),
                    )
                    .with_physics_config(gp)
                    .with_evolution_config(ge)
                    .with_parallel(false);
                    for t in 0..220 {
                        gdrv.tick(&mut gw, t);
                    }
                    let g_guard = gm.lock().expect("lock");
                    let glast = g_guard.rows().last().expect("row");
                    let o2 = gas_total(&glast.gas_totals, "O2");
                    let o3 = gas_total(&glast.gas_totals, "O3");
                    let mut max_oph = 0.0_f64;
                    for cell in gw.cells() {
                        for (sid, pop) in &cell.populations {
                            if pop.amount.value() > 0.0
                                && let Ok(sp) = gw.registry().get(*sid)
                            {
                                let eff = sp
                                    .traits
                                    .effective_core(&pop.trait_mean_offset, gw.trait_schema());
                                max_oph = max_oph.max(
                                    eff.phototrophy_effort.clamp(0.0, 1.0)
                                        * eff.aerobic_redox.clamp(0.0, 1.0),
                                );
                            }
                        }
                    }

                    // 3. Exaptation (12x8, 200 ticks)
                    let (mut ew, ep, ee) =
                        prehistoric_exaptation_world(12, 8, seed).expect("valid exap");
                    let em = SharedRecorder::new(EcologicalMetricsRecorder::new());
                    let mut edrv = TickDriver::new(
                        Box::new(BiochemicalEnvInteraction::standard()),
                        Box::new(EcologicalSpeciesInteraction::standard()),
                        Box::new(BiomechanicsMigration::standard()),
                        Box::new(em.clone()),
                    )
                    .with_physics_config(ep)
                    .with_evolution_config(ee)
                    .with_parallel(false);
                    for t in 0..200 {
                        edrv.tick(&mut ew, t);
                    }
                    let grav = ew.params().gravity();
                    let mut het_w = 0.0;
                    let mut high_w = 0.0;
                    let mut s_int = 0.0;
                    let mut max_gl = 0.0_f64;
                    for cell in ew.cells() {
                        let rho = cell.env.pressure.air_density_kg_m3;
                        let is_high = cell.env.terrain.surface_cover.highland
                            + cell.env.terrain.surface_cover.alpine
                            > 0.3;
                        for (sid, pop) in &cell.populations {
                            let amt = pop.amount.value();
                            if amt > 0.0
                                && let Ok(sp) = ew.registry().get(*sid)
                            {
                                let eff = sp
                                    .traits
                                    .effective_core(&pop.trait_mean_offset, ew.trait_schema());
                                if eff.heterotrophy_effort * eff.aerobic_redox
                                    >= eff.phototrophy_effort * eff.aerobic_redox
                                {
                                    het_w += amt;
                                    if is_high {
                                        high_w += amt;
                                    }
                                    s_int += amt * eff.surface_exchange;
                                    max_gl = max_gl.max(eff.glide_factor(rho, grav));
                                }
                            }
                        }
                    }
                    let norm = het_w.max(1e-9);
                    (
                        h_metrics,
                        r_metrics,
                        (o2, o3, max_oph, glast.total_lineages as f64),
                        (
                            s_int / norm,
                            max_gl,
                            high_w / norm,
                            ew.phylogeny().len() as f64,
                        ),
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("seed thread panicked"))
            .collect()
    });

    for (h_m, r_m, (o2, o3, max_oph, g_l), (e_srf, max_gl, high_s, e_l)) in outcomes {
        h_alpha.push(h_m.0);
        h_beta.push(h_m.1);
        h_gamma.push(h_m.2);
        h_shannon.push(h_m.3);
        h_pop.push(h_m.4);
        r_alpha.push(r_m.0);
        r_beta.push(r_m.1);
        r_gamma.push(r_m.2);
        r_shannon.push(r_m.3);
        r_pop.push(r_m.4);
        g_o2.push(o2);
        g_o3.push(o3);
        g_oph.push(max_oph);
        g_lin.push(g_l);
        if o2 > 1.0 && max_oph > 0.1 {
            g_emerged += 1;
        }
        e_integ.push(e_srf);
        e_glide.push(max_gl);
        e_high.push(high_s);
        e_lin.push(e_l);
    }

    // 4. Deterministic anti-demon ablation (EvolutionConfig::disabled() -> single exact run).
    for (gamma, s_vec, d_vec) in [
        (1.75_f64, &mut ad175_spec, &mut ad175_demon),
        (1.00_f64, &mut ad100_spec, &mut ad100_demon),
    ] {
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
        let mut w = WorldBuilder::new(4, 4)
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
            .expect("valid ablation world");
        let phys = PlanetPhysicsConfig {
            enabled: false,
            ..PlanetPhysicsConfig::earth_like()
        };
        let m = SharedRecorder::new(EcologicalMetricsRecorder::new());
        let mut drv = TickDriver::new(
            Box::new(BiochemicalEnvInteraction::standard()),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(m.clone()),
        )
        .with_physics_config(phys)
        .with_evolution_config(EvolutionConfig::disabled());
        for t in 0..45 {
            drv.tick(&mut w, t);
        }
        let guard = m.lock().expect("lock");
        let last = guard.rows().last().expect("row");
        s_vec.push(
            last.species_populations
                .iter()
                .find(|(n, _)| n == "lean_specialist")
                .map_or(0.0, |(_, v)| *v),
        );
        d_vec.push(
            last.species_populations
                .iter()
                .find(|(n, _)| n == "multi_demon")
                .map_or(0.0, |(_, v)| *v),
        );
    }

    MultiSeedSummary {
        seeds: seeds.clone(),
        hyperoptimal_alpha: summarize_vec(&h_alpha),
        hyperoptimal_beta: summarize_vec(&h_beta),
        hyperoptimal_gamma: summarize_vec(&h_gamma),
        hyperoptimal_shannon: summarize_vec(&h_shannon),
        hyperoptimal_biomass: summarize_vec(&h_pop),
        harsh_alpha: summarize_vec(&r_alpha),
        harsh_beta: summarize_vec(&r_beta),
        harsh_gamma: summarize_vec(&r_gamma),
        harsh_shannon: summarize_vec(&r_shannon),
        harsh_biomass: summarize_vec(&r_pop),
        goe_o2: summarize_vec(&g_o2),
        goe_o3: summarize_vec(&g_o3),
        goe_max_pht: summarize_vec(&g_oph),
        goe_lineages: summarize_vec(&g_lin),
        goe_emergence_rate: g_emerged as f64 / seeds.len() as f64,
        exaptation_srf: summarize_vec(&e_integ),
        exaptation_max_glide: summarize_vec(&e_glide),
        exaptation_highland_share: summarize_vec(&e_high),
        exaptation_lineages: summarize_vec(&e_lin),
        anti_demon_gamma175_specialist: summarize_vec(&ad175_spec),
        anti_demon_gamma175_demon: summarize_vec(&ad175_demon),
        anti_demon_gamma100_specialist: summarize_vec(&ad100_spec),
        anti_demon_gamma100_demon: summarize_vec(&ad100_demon),
    }
}

fn run_deep_time_study(out_dir: &Path) -> DeepTimeSummary {
    let start = Instant::now();
    let (mut world, physics, evolution) =
        deep_time_biosphere_world(12, 8, 42).expect("valid deep-time");

    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let cbor_path = out_dir.join("deep_time_5000.cbor");
    let cbor_file = File::create(&cbor_path).expect("create deep_time cbor");
    let cbor = SharedRecorder::new(CborTraceRecorder::with_stride(
        BufWriter::new(cbor_file),
        50,
    ));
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
    .with_parallel(false);

    let (cbor_unstrided_200tick_bytes, open_samples) = std::thread::scope(|s| {
        let h_unstrided = s.spawn(|| {
            let tmp_unstrided = out_dir.join("_tmp_unstrided_200.cbor");
            let (mut uw, up, ue) = deep_time_biosphere_world(12, 8, 42).expect("valid");
            let uf = File::create(&tmp_unstrided).expect("create tmp unstrided");
            let ucbor = SharedRecorder::new(CborTraceRecorder::new(BufWriter::new(uf)));
            let mut udrv = TickDriver::new(
                Box::new(BiochemicalEnvInteraction::standard()),
                Box::new(EcologicalSpeciesInteraction::standard()),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(ucbor.clone()),
            )
            .with_physics_config(up)
            .with_evolution_config(ue)
            .with_parallel(false);
            for t in 0..200 {
                udrv.tick(&mut uw, t);
            }
            {
                let mut ug = ucbor.lock().expect("lock");
                ug.write_phylogeny_for(&uw).expect("phylo");
                ug.flush().expect("flush");
            }
            let bytes = fs::metadata(&tmp_unstrided).map(|m| m.len()).unwrap_or(0);
            let _ = fs::remove_file(&tmp_unstrided);
            bytes
        });

        let h_open = s.spawn(|| {
            let (mut open_world, mut open_physics, open_evolution) =
                deep_time_biosphere_world(12, 8, 42).expect("valid open deep-time");
            open_physics.weathering_enabled = false;
            open_physics.h2_escape_rate = 0.0;
            let open_metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
            let mut open_driver = TickDriver::new(
                Box::new(BiochemicalEnvInteraction::standard()),
                Box::new(EcologicalSpeciesInteraction::standard()),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(open_metrics.clone()),
            )
            .with_physics_config(open_physics)
            .with_evolution_config(open_evolution)
            .with_parallel(false);

            let mut samples = Vec::with_capacity(102);
            for t in 0..5_000_u64 {
                open_driver.tick(&mut open_world, t);
                if t % 50 == 0 || t == 4_999 {
                    let o_guard = open_metrics.lock().expect("lock");
                    let o_last = o_guard.rows().last().expect("open row");
                    samples.push((
                        gas_total(&o_last.gas_totals, "CO2"),
                        o_last.mean_temperature_k,
                    ));
                }
            }
            samples
        });

        (
            h_unstrided.join().expect("unstrided thread"),
            h_open.join().expect("open-loop thread"),
        )
    });

    let mut rows = Vec::with_capacity(102);
    let mut trait_snapshots = Vec::new();
    let mut sample_idx = 0usize;

    for t in 0..5_000_u64 {
        driver.tick(&mut world, t);

        if t % 50 == 0 || t == 4_999 {
            let guard = metrics.lock().expect("lock");
            let last = guard.rows().last().expect("row");
            let (open_loop_co2, open_loop_temp_k) = open_samples[sample_idx];
            sample_idx += 1;

            let guild_sum = FunctionalGuildClassifier::summarize_world(&world);
            let mut sum_w = 0.0;
            let mut sum_lm = 0.0;
            let mut sum_med = 0.0;
            let mut sum_end = 0.0;
            for cell in world.cells() {
                for (sid, pop) in &cell.populations {
                    let w = pop.amount.value();
                    if w > 0.0
                        && let Ok(sp) = world.registry().get(*sid)
                    {
                        let eff = sp
                            .traits
                            .effective_core(&pop.trait_mean_offset, world.trait_schema());
                        sum_w += w;
                        sum_lm += w * eff.log_body_mass;
                        sum_med += w * eff.medium_affinity;
                        sum_end += w * eff.endothermy_effort;
                    }
                }
            }
            let norm = sum_w.max(1e-9);
            let mut guild_richness = [0usize; 7];
            for node in world.phylogeny().live_nodes() {
                let g = FunctionalGuildClassifier::classify(&node.current_traits);
                guild_richness[g as usize] += 1;
            }
            rows.push(DeepTimeRow {
                tick: t,
                total_pop: last.total_population,
                gamma: last.gamma_diversity,
                lineages: last.total_lineages,
                o2: gas_total(&last.gas_totals, "O2"),
                co2: gas_total(&last.gas_totals, "CO2"),
                ch4: gas_total(&last.gas_totals, "CH4"),
                o3: gas_total(&last.gas_totals, "O3"),
                h2: gas_total(&last.gas_totals, "H2"),
                mean_temp_k: last.mean_temperature_k,
                mean_uv: last.mean_uv,
                mean_log_mass: sum_lm / norm,
                mean_medium_affinity: sum_med / norm,
                mean_endothermy: sum_end / norm,
                guild_biomass: guild_sum.biomass,
                guild_richness,
                live_species_count: world.registry().len(),
                open_loop_co2,
                open_loop_temp_k,
            });
        }

        if matches!(t, 0 | 500 | 1500 | 3000 | 4999) {
            let mut points = Vec::new();
            for node in world.phylogeny().live_nodes() {
                let g = FunctionalGuildClassifier::classify(&node.current_traits);
                points.push(DeepTimeTraitPoint {
                    species: node.name.clone(),
                    guild: format!("{g:?}"),
                    log_body_mass: node.current_traits.core.log_body_mass,
                    medium_affinity: node.current_traits.core.medium_affinity,
                    endothermy_effort: node.current_traits.core.endothermy_effort,
                    aerobic_redox: node.current_traits.core.aerobic_redox,
                    biomass: node.current_biomass,
                });
            }
            trait_snapshots.push(DeepTimeTraitSnapshot { tick: t, points });
        }
    }

    {
        let mut cg = cbor.lock().expect("lock cbor");
        cg.write_phylogeny_for(&world).expect("write phylo");
        cg.flush().expect("flush");
    }
    let cbor_v3_strided_bytes = fs::metadata(&cbor_path).map(|m| m.len()).unwrap_or(0);

    let phylo = world.phylogeny();
    let dmat = phylo.distance_matrix(world.trait_schema(), DistanceMetric::Hellinger, true);
    let nj_tree = build_neighbor_joining(&dmat).ok();
    let true_cluster_ticks = phylo
        .to_cluster_tree(4_999, BranchLengthMode::ChronogramTicks, true)
        .ok();
    let true_cluster_pheno = phylo
        .to_cluster_tree(4_999, BranchLengthMode::PhenotypicPath, true)
        .ok();

    let nj_cophenetic = nj_tree
        .as_ref()
        .and_then(|t| cophenetic_correlation(&dmat, t));
    let nj_rf_norm = match (&nj_tree, &true_cluster_ticks) {
        (Some(a), Some(b)) => robinson_foulds_distance(a, b),
        _ => None,
    };

    DeepTimeSummary {
        width: world.width(),
        height: world.height(),
        seed: 42,
        total_ticks: 5_000,
        elapsed_seconds: start.elapsed().as_secs_f64(),
        cbor_v3_strided_bytes,
        cbor_unstrided_200tick_bytes,
        cbor_projected_5000_unstrided_bytes: cbor_unstrided_200tick_bytes * 25,
        guild_names: FunctionalGuild::ALL
            .iter()
            .map(|g| format!("{g:?}"))
            .collect(),
        rows,
        trait_snapshots,
        total_lineages: phylo.len(),
        live_lineages: phylo.live_nodes().count(),
        true_chronogram_newick: phylo.to_newick(4_999, BranchLengthMode::ChronogramTicks),
        true_phenotypic_newick: phylo.to_newick(4_999, BranchLengthMode::PhenotypicPath),
        nj_hellinger_newick: nj_tree.as_ref().map_or_else(String::new, |t| t.to_newick()),
        nj_cophenetic,
        nj_rf_norm,
        faith_pd_ticks: true_cluster_ticks.as_ref().map_or(0.0, |t| {
            let lbls: Vec<&str> = dmat.labels.iter().map(String::as_str).collect();
            faith_pd(t, &lbls)
        }),
        faith_pd_pheno: true_cluster_pheno.as_ref().map_or(0.0, |t| {
            let lbls: Vec<&str> = dmat.labels.iter().map(String::as_str).collect();
            faith_pd(t, &lbls)
        }),
    }
}

fn main() {
    let out_dir = Path::new("experiments/evolution_eval");
    fs::create_dir_all(out_dir).expect("create experiments/evolution_eval");

    println!("Running Exp 1: Hyperoptimal vs Harsh heterogeneous worlds...");
    let (hyperoptimal, harsh) = run_biodiversity_contrast(out_dir);

    println!("Running Exp 2: Methanogen -> Cyanobacteria GOE emergence...");
    let (goe, goe_phylogeny, goe_newick, goe_pass) = run_goe_emergence(out_dir);

    println!("Running Exp 3: Anti-Darwinian-Demon specialist vs generalist...");
    let anti_demon = run_anti_demon(out_dir);

    println!("Running Exp 4: Prehistoric exaptation (Dinosaur -> Bird) test...");
    let (exaptation, exaptation_phylogeny_total, exaptation_phylogeny_live, exaptation_pass) =
        run_prehistoric_exaptation(out_dir);

    let snapshots = SinglePassSnapshots {
        goe_pass,
        exaptation_pass,
    };
    let snap_json = serde_json::to_string_pretty(&snapshots).expect("serialize snapshots");
    fs::write(out_dir.join("single_pass_snapshots.json"), snap_json)
        .expect("write single_pass_snapshots.json");

    println!(
        "Running Exp 5: Fair sequential vs rayon scaling (evo=true & evo=false, FD & SPSA)..."
    );
    let benchmarks = vec![
        bench_grid(
            "64x32 abiotic + ecology",
            64,
            32,
            6,
            false,
            GradientEstimator::CentralFiniteDiff,
        ),
        bench_grid(
            "64x32 full evolution (FD)",
            64,
            32,
            6,
            true,
            GradientEstimator::CentralFiniteDiff,
        ),
        bench_grid(
            "64x32 full evolution (SPSA)",
            64,
            32,
            6,
            true,
            GradientEstimator::SpsaPerturbation,
        ),
        bench_grid(
            "128x64 abiotic + ecology",
            128,
            64,
            4,
            false,
            GradientEstimator::CentralFiniteDiff,
        ),
        bench_grid(
            "128x64 full evolution (FD)",
            128,
            64,
            4,
            true,
            GradientEstimator::CentralFiniteDiff,
        ),
        bench_grid(
            "256x128 abiotic + ecology",
            256,
            128,
            4,
            false,
            GradientEstimator::CentralFiniteDiff,
        ),
        bench_grid(
            "256x128 full evolution (SPSA)",
            256,
            128,
            4,
            true,
            GradientEstimator::SpsaPerturbation,
        ),
    ];

    println!("Running Exp 6: 10-seed statistical replication & gamma=1.0 vs 1.75 ablation...");
    let multiseed = run_multiseed_suite();

    println!("Running Exp 7: 5,000-tick deep-time biosphere simulation (closed vs open loop)...");
    let deep_time = run_deep_time_study(out_dir);
    let deep_json = serde_json::to_string_pretty(&deep_time).expect("serialize deep_time");
    fs::write(out_dir.join("deep_time_summary.json"), deep_json)
        .expect("write deep_time_summary.json");

    let report = SummaryReport {
        hyperoptimal,
        harsh,
        goe,
        goe_phylogeny,
        goe_newick,
        anti_demon,
        exaptation,
        exaptation_phylogeny_total,
        exaptation_phylogeny_live,
        benchmarks,
        multiseed,
    };

    let json = serde_json::to_string_pretty(&report).expect("serialize summary");
    fs::write(out_dir.join("summary.json"), json).expect("write summary.json");

    // Print concise summary to stdout for immediate inspection.
    let h_last = report.hyperoptimal.last().unwrap();
    let r_last = report.harsh.last().unwrap();
    let g_first = report.goe.first().unwrap();
    let g_last = report.goe.last().unwrap();
    let d_last = report.anti_demon.last().unwrap();
    let e_first = report.exaptation.first().unwrap();
    let e_last = report.exaptation.last().unwrap();

    println!("\n=== SUMMARY ===");
    println!(
        "Hyperoptimal t={}: alpha={:.2}, beta={:.2}, gamma={}, H'={:.3}, lineages={}",
        h_last.tick, h_last.alpha, h_last.beta, h_last.gamma, h_last.shannon, h_last.lineages
    );
    println!(
        "Harsh        t={}: alpha={:.2}, beta={:.2}, gamma={}, H'={:.3}, lineages={}",
        r_last.tick, r_last.alpha, r_last.beta, r_last.gamma, r_last.shannon, r_last.lineages
    );
    println!(
        "GOE t=0->199: O2 {:.2}->{:.2}, O3 {:.3}->{:.3}, CH4 {:.2}->{:.2}, UV {:.2}->{:.2}, max_pht={:.3}, mean_pht={:.3}, lineages={}",
        g_first.o2,
        g_last.o2,
        g_first.o3,
        g_last.o3,
        g_first.ch4,
        g_last.ch4,
        g_first.mean_uv,
        g_last.mean_uv,
        g_last.max_pht,
        g_last.mean_pht,
        g_last.lineages
    );
    println!(
        "Anti-Demon t={}: specialist={:.2}, god={:.2}",
        d_last.tick, d_last.specialist_pop, d_last.god_pop
    );
    println!(
        "Exaptation t=0->199: hetero {:.1}->{:.1}, flora {:.1}->{:.1}, srf mean {:.3}->{:.3} (max {:.3}), mass mean {:.3}->{:.3} (min {:.3}), def {:.3}->{:.3}, glide mean {:.3}->{:.3} (max {:.3}), highland_share {:.3}->{:.3}, lineages={}",
        e_first.hetero_pop,
        e_last.hetero_pop,
        e_first.flora_pop,
        e_last.flora_pop,
        e_first.mean_srf,
        e_last.mean_srf,
        e_last.max_srf,
        e_first.mean_body_mass,
        e_last.mean_body_mass,
        e_last.min_body_mass,
        e_first.mean_def,
        e_last.mean_def,
        e_first.mean_glide_factor,
        e_last.mean_glide_factor,
        e_last.max_glide_factor,
        e_first.highland_hetero_share,
        e_last.highland_hetero_share,
        report.exaptation_phylogeny_total
    );
    for b in &report.benchmarks {
        println!(
            "Bench {}: seq={:.2}ms/tick, par={:.2}ms/tick, speedup={:.2}x, identical={}",
            b.label, b.seq_ms_per_tick, b.par_ms_per_tick, b.speedup, b.bit_identical_cbor
        );
    }
}
