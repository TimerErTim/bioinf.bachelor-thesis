//! Reproducible evaluation suite for the refactored evolutionary `pbma`
//! framework (`crates/pbma-core` + `crates/pbma-sim`).
//!
//! Writes metrics, CBOR traces, phylogenetic trees, and `summary.json` into
//! `experiments/evolution_eval/`.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;
use std::time::Instant;

use pbma_core::model::{
    CoreTrait, GasKey, Species, SurfaceCover, TerrainProfile, TraitVector, UnevennessHistogram,
    UvShieldingLevel,
};
use pbma_core::ports::Recorder;
use pbma_core::{
    BranchLengthMode, CborTraceRecorder, EvolutionConfig, MultiRecorder, PlanetPhysicsConfig,
    SharedRecorder, TickDriver, Topology, World, WorldBuilder,
};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalMetricsRecorder,
    EcologicalSpeciesInteraction, early_earth_goe_world, hyperoptimal_vs_harsh_worlds,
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
    mean_mth: f64,
    mean_aph: f64,
    mean_oph: f64,
    max_oph: f64,
    mean_oxd: f64,
    mean_aer: f64,
    mean_uv_shield: f64,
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
    centroid_mth: f64,
    centroid_aph: f64,
    centroid_oph: f64,
    centroid_oxd: f64,
    centroid_aer: f64,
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
    mean_integument: f64,
    max_integument: f64,
    mean_body_mass: f64,
    min_body_mass: f64,
    mean_armor: f64,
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
    mean_mth: f32,
    mean_oph: f32,
    mean_aer: f32,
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
    mean_integument: f32,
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
                mean_mth: (sum_mth / norm) as f32,
                mean_oph: (sum_oph / norm) as f32,
                mean_aer: (sum_aer / norm) as f32,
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
                mean_integument: (sum_integ / norm) as f32,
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
            centroid_mth: n.centroid_traits.core.chemotrophy_effort
                * (1.0 - n.centroid_traits.core.aerobic_redox),
            centroid_aph: n.centroid_traits.core.phototrophy_effort
                * (1.0 - n.centroid_traits.core.aerobic_redox),
            centroid_oph: n.centroid_traits.core.phototrophy_effort
                * n.centroid_traits.core.aerobic_redox,
            centroid_oxd: n.centroid_traits.core.defense_investment,
            centroid_aer: n.centroid_traits.core.heterotrophy_effort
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
        // Raise niche-packing ceiling above 24 so Hypothesis H3 is not artificially clipped.
        evolution.max_live_species = 40;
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
            mean_mth: sum_mth / norm,
            mean_aph: sum_aph / norm,
            mean_oph: sum_oph / norm,
            max_oph,
            mean_oxd: sum_oxd / norm,
            mean_aer: sum_aer / norm,
            mean_uv_shield: sum_uvs / norm,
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
        .with(CoreTrait::LogBodyMass.into(), 0.3);

    let mut world = WorldBuilder::new(8, 6)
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
        .expect("valid anti-demon world");

    // Keep temperature benign while enabling detritus mineralization so CO2 recycles realistically.
    let physics = PlanetPhysicsConfig {
        diffusion_rate: 0.08,
        advection_strength: 0.0,
        pressure_wind_coupling: 0.0,
        ozone_rate_scale: 0.0,
        methane_oxidation_rate: 0.0,
        thermal_relaxation_rate: 0.0,
        thermal_diffusion_rate: 0.0,
        mineralization_rate: 0.08,
        hydrothermal_flux_enabled: false,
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
            mean_integument: sum_integ / norm,
            max_integument: max_integ,
            mean_body_mass: sum_mass / norm,
            min_body_mass: if min_mass.is_finite() { min_mass } else { 0.0 },
            mean_armor: sum_armor / norm,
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
) -> BenchRow {
    let run_mode = |parallel: bool| -> (f64, Vec<u8>) {
        let (mut world, physics, mut evo) =
            early_earth_goe_world(width, height, 42).expect("valid bench world");
        if !evolution_enabled {
            evo = EvolutionConfig::disabled();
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

    println!("Running Exp 5: Sequential vs rayon scaling & bit-identical check...");
    let benchmarks = vec![
        bench_grid("64x32 full evolution", 64, 32, 8, true),
        bench_grid("256x128 abiotic + ecology", 256, 128, 4, false),
    ];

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
        "GOE t=0->199: O2 {:.2}->{:.2}, O3 {:.3}->{:.3}, CH4 {:.2}->{:.2}, UV {:.2}->{:.2}, max_oph={:.3}, mean_oph={:.3}, lineages={}",
        g_first.o2,
        g_last.o2,
        g_first.o3,
        g_last.o3,
        g_first.ch4,
        g_last.ch4,
        g_first.mean_uv,
        g_last.mean_uv,
        g_last.max_oph,
        g_last.mean_oph,
        g_last.lineages
    );
    println!(
        "Anti-Demon t={}: specialist={:.2}, god={:.2}",
        d_last.tick, d_last.specialist_pop, d_last.god_pop
    );
    println!(
        "Exaptation t=0->199: hetero {:.1}->{:.1}, flora {:.1}->{:.1}, integ mean {:.3}->{:.3} (max {:.3}), mass mean {:.3}->{:.3} (min {:.3}), armor {:.3}->{:.3}, glide mean {:.3}->{:.3} (max {:.3}), highland_share {:.3}->{:.3}, lineages={}",
        e_first.hetero_pop,
        e_last.hetero_pop,
        e_first.flora_pop,
        e_last.flora_pop,
        e_first.mean_integument,
        e_last.mean_integument,
        e_last.max_integument,
        e_first.mean_body_mass,
        e_last.mean_body_mass,
        e_last.min_body_mass,
        e_first.mean_armor,
        e_last.mean_armor,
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
