//! Analytical validation, distance-based phylogenetic comparison, and
//! non-DL Predictability-Reward RL benchmark suite.
//!
//! Writes `analytical_validation.json`, `phylogeny_study.json`, and
//! `rl_study.json` into `experiments/methods_eval/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use pbma_core::model::{CoreTrait, GasKey, Species, TraitDef, TraitKey, TraitVector};
use pbma_core::phylogeny::{
    BranchLengthMode, ClusterTree, DistanceMetric, build_neighbor_joining, build_upgma,
    cophenetic_correlation, detect_convergent_pairs, faith_pd, mean_pairwise_distance,
    robinson_foulds_distance,
};
use pbma_core::ports::{CellContext, EnvironmentInteraction, FitnessEval, Recorder, Rng};
use pbma_core::{
    AllometricBaseParams, EvolutionConfig, GradientEstimator, PlanetPhysicsConfig, SharedRecorder,
    TickDriver, Topology, World, WorldBuilder,
};
use pbma_sim::rl::{
    BilinearNesAdapter, RewardMode, RffActorCriticAdapter, RlControllerConfig, SharedRlAdapter,
    ThermodynamicFloor, TileCodedQAdapter, eval_bilinear_rollout, train_episode_nes,
};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalMetricsRecorder,
    EcologicalSpeciesInteraction, FunctionalGuildClassifier, SplitMixRng,
    deep_time_biosphere_world, early_earth_goe_world,
};
use serde::Serialize;

#[derive(Serialize)]
struct DiffusionPoint {
    tick: u64,
    empirical_var: f64,
    analytical_var: f64,
    mass_rel_err: f64,
}

#[derive(Serialize)]
struct LandeStepPoint {
    tick: u64,
    fd_temp_k: f64,
    spsa_temp_k: f64,
    target_temp_k: f64,
}

#[derive(Serialize)]
struct LandeComparison {
    dim: usize,
    fd_final_temp_k: f64,
    spsa_final_temp_k: f64,
    fd_abs_err_k: f64,
    spsa_abs_err_k: f64,
    fd_ms_total: f64,
    spsa_ms_total: f64,
    speedup: f64,
    trajectory: Vec<LandeStepPoint>,
}

#[derive(Serialize)]
struct SteadyStateCheck {
    name: String,
    initial_low: f64,
    initial_high: f64,
    final_from_low: f64,
    final_from_high: f64,
    analytical_root: f64,
    rel_err_low: f64,
    rel_err_high: f64,
}

#[derive(Serialize)]
struct AnalyticalValidationReport {
    diffusion_slope_empirical: f64,
    diffusion_slope_analytical: f64,
    diffusion_r2: f64,
    max_mass_rel_err: f64,
    diffusion_points: Vec<DiffusionPoint>,
    lande_d13: LandeComparison,
    lande_d29: LandeComparison,
    steady_states: Vec<SteadyStateCheck>,
}

#[derive(Serialize)]
struct TreeEvalRow {
    scenario: String,
    metric: String,
    clustering: String,
    num_tips: usize,
    cophenetic_r: Option<f64>,
    rf_norm_vs_genealogy: Option<f64>,
    null_cophenetic_r_mean: Option<f64>,
    null_cophenetic_r_sd: Option<f64>,
    null_rf_norm_mean: Option<f64>,
    null_rf_norm_sd: Option<f64>,
    faith_pd: f64,
    mean_pairwise_dist: f64,
    newick: String,
}

#[derive(Serialize)]
struct LayoutNode {
    index: usize,
    parent: Option<usize>,
    x: f64,
    y: f64,
    branch_len: f64,
    label: Option<String>,
    guild: Option<String>,
}

#[derive(Serialize)]
struct ConvergentSummary {
    species_a: String,
    species_b: String,
    patristic_ticks: f64,
    hellinger_distance: f64,
    convergence_ratio: f64,
}

#[derive(Serialize)]
struct PhylogenyStudyReport {
    rows: Vec<TreeEvalRow>,
    goe_true_pheno_layout: Vec<LayoutNode>,
    goe_nj_hellinger_layout: Vec<LayoutNode>,
    deep_time_true_pheno_layout: Vec<LayoutNode>,
    deep_time_nj_hellinger_layout: Vec<LayoutNode>,
    convergent_pairs_deep_time: Vec<ConvergentSummary>,
}

#[derive(Serialize)]
struct StatPair {
    mean: f64,
    sd: f64,
}

#[derive(Serialize)]
struct RewardAblationRow {
    mode: String,
    biomass: StatPair,
    homeostatic_survival: StatPair,
    predictive_info: StatPair,
    predictor_r2: StatPair,
    shannon: StatPair,
    mean_reward: StatPair,
}

#[derive(Serialize)]
struct AlgoBenchRow {
    algorithm: String,
    dim: usize,
    biomass: StatPair,
    shannon: StatPair,
    predictive_info: StatPair,
    predictor_r2: StatPair,
    homeostatic_survival: StatPair,
    us_per_cell_call: f64,
    seq_par_identical: bool,
}

#[derive(Serialize)]
struct DimSweepRow {
    algorithm: String,
    dim: usize,
    total_biomass: f64,
    predictive_info: f64,
    predictor_r2: f64,
    homeostatic_survival: f64,
    seq_par_identical: bool,
}

#[derive(Serialize)]
struct InteractionMatrixReport {
    labels: Vec<String>,
    matrix: Vec<Vec<f64>>,
}

#[derive(Serialize)]
struct LearningCurvePoint {
    epoch: usize,
    training_ticks: u64,
    reward: StatPair,
}

#[derive(Serialize)]
struct LearningCurveSeries {
    algorithm: String,
    points: Vec<LearningCurvePoint>,
}

#[derive(Serialize)]
struct PlantedRecoveryReport {
    labels: Vec<String>,
    ground_truth_matrix: Vec<Vec<f64>>,
    recovered_matrix: Vec<Vec<f64>>,
    pearson_r: f64,
    sign_accuracy: f64,
}

#[derive(Serialize)]
struct RlStudyReport {
    seeds: Vec<u64>,
    reward_ablation: Vec<RewardAblationRow>,
    dark_room_ablation: Vec<RewardAblationRow>,
    algorithm_head_to_head: Vec<AlgoBenchRow>,
    learning_curves: Vec<LearningCurveSeries>,
    dimension_sweep: Vec<DimSweepRow>,
    learned_interaction_matrix: InteractionMatrixReport,
    planted_recovery: PlantedRecoveryReport,
}

fn mean_sd(vals: &[f64]) -> StatPair {
    let n = vals.len().max(1) as f64;
    let mean = vals.iter().sum::<f64>() / n;
    let var = if vals.len() > 1 {
        vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (vals.len() - 1) as f64
    } else {
        0.0
    };
    StatPair {
        mean,
        sd: var.sqrt(),
    }
}

struct DummyRec;
impl Recorder for DummyRec {
    fn record(&mut self, _tick: u64, _world: &World) {}
}

struct GaussianTempEnv {
    custom_dim: usize,
}

impl EnvironmentInteraction for GaussianTempEnv {
    fn evaluate_fitness(
        &self,
        _species: pbma_core::model::SpeciesId,
        traits: &TraitVector,
        _population_amount: f64,
        cell: &pbma_core::ports::CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        out.clear();
        let diff = (traits.core.optimal_temperature_k - cell.env.temperature_k) / 10.0;
        let mut penalty = 0.035 * diff * diff;
        for i in 0..self.custom_dim {
            let v = traits.custom.get(i).copied().unwrap_or(0.0);
            penalty += 0.015 * v * v;
        }
        out.net_per_capita_growth = 0.25 - penalty;
    }
}

fn run_lande_comparison(custom_dim: usize) -> LandeComparison {
    let target_temp = 298.0;
    let start_temp = 276.0;
    let run_one = |est: GradientEstimator| -> (f64, Vec<f64>) {
        let mut builder = WorldBuilder::new(4, 4).topology(Topology::Toroidal);
        let mut keys = Vec::with_capacity(custom_dim);
        for i in 0..custom_dim {
            let mut k = TraitKey::Core(CoreTrait::LogBodyMass);
            builder = builder.register_trait(
                TraitDef {
                    key: format!("c{i}"),
                    description: format!("Custom dim {i}"),
                    default_value: 0.0,
                    min_value: -1.0,
                    max_value: 1.0,
                    distance_scale: 1.0,
                },
                Some(&mut k),
            );
            keys.push(k);
        }
        let mut tv = TraitVector::zeroed(custom_dim)
            .with(CoreTrait::OptimalTemperatureK.into(), start_temp)
            .with(CoreTrait::LogBodyMass.into(), -10.0);
        for k in &keys {
            tv.set(*k, 0.35);
        }
        let mut world = builder
            .temperature_and_light(target_temp, 0.8)
            .gas(GasKey::N2, 80.0)
            .seed_species_everywhere(Species::new("probe", tv), 20.0)
            .build()
            .expect("valid lande world");

        let phys = PlanetPhysicsConfig {
            enabled: false,
            ..PlanetPhysicsConfig::earth_like()
        };
        let evo = EvolutionConfig {
            enabled: true,
            seed: 42,
            selection_rate: 0.65,
            mutation_variance_rate: 0.015,
            variance_erosion_rate: 0.0,
            drift_strength: 0.0,
            trait_jump_probability: 0.0,
            speciation_threshold: 999.0,
            disruptive_variance_threshold: 999.0,
            include_species_interaction_gradient: false,
            gradient_estimator: est,
            ..EvolutionConfig::standard()
        };
        let mut drv = TickDriver::new(
            Box::new(GaussianTempEnv { custom_dim }),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(DummyRec),
        )
        .with_physics_config(phys)
        .with_evolution_config(evo)
        .with_parallel(false);

        let t0 = Instant::now();
        let mut temps = Vec::with_capacity(80);
        for t in 0..80 {
            drv.tick(&mut world, t);
            let mut sum_w = 0.0;
            let mut sum_t = 0.0;
            for cell in world.cells() {
                for (sid, pop) in &cell.populations {
                    if let Ok(sp) = world.registry().get(*sid) {
                        let w = pop.amount.value();
                        let eff = sp
                            .traits
                            .effective_core(&pop.trait_mean_offset, world.trait_schema());
                        sum_w += w;
                        sum_t += w * eff.optimal_temperature_k;
                    }
                }
            }
            temps.push(sum_t / sum_w.max(1e-9));
        }
        (t0.elapsed().as_secs_f64() * 1000.0, temps)
    };

    let (fd_ms, fd_traj) = run_one(GradientEstimator::CentralFiniteDiff);
    let (spsa_ms, spsa_traj) = run_one(GradientEstimator::SpsaPerturbation);
    let fd_final = *fd_traj.last().unwrap_or(&start_temp);
    let spsa_final = *spsa_traj.last().unwrap_or(&start_temp);
    let trajectory = fd_traj
        .iter()
        .zip(spsa_traj.iter())
        .enumerate()
        .map(|(t, (&f, &s))| LandeStepPoint {
            tick: t as u64,
            fd_temp_k: f,
            spsa_temp_k: s,
            target_temp_k: target_temp,
        })
        .collect();

    LandeComparison {
        dim: 13 + custom_dim,
        fd_final_temp_k: fd_final,
        spsa_final_temp_k: spsa_final,
        fd_abs_err_k: (fd_final - target_temp).abs(),
        spsa_abs_err_k: (spsa_final - target_temp).abs(),
        fd_ms_total: fd_ms,
        spsa_ms_total: spsa_ms,
        speedup: fd_ms / spsa_ms.max(1e-6),
        trajectory,
    }
}

fn run_analytical_validation() -> AnalyticalValidationReport {
    // 1. 2D Moore diffusion variance vs analytical slope + mass conservation
    let n = 25u32;
    let cx = 12i32;
    let cy = 12i32;
    let diff_rate = 0.12;
    let mut world = WorldBuilder::new(n, n)
        .topology(Topology::Clamped)
        .gas(GasKey::N2, 78.0)
        .build()
        .expect("valid diff world");
    // Spike CO2 in center cell.
    world
        .grid_mut()
        .get_mut(cx as usize, cy as usize)
        .expect("center cell")
        .env
        .atmosphere
        .co2 = pbma_core::model::PositiveF64::new(1000.0);
    let initial_co2: f64 = world
        .cells()
        .iter()
        .map(|c| c.env.gas(GasKey::CO2).value())
        .sum();

    let phys = PlanetPhysicsConfig {
        enabled: true,
        diffusion_rate: diff_rate,
        advection_strength: 0.0,
        pressure_wind_coupling: 0.0,
        ozone_rate_scale: 0.0,
        methane_oxidation_rate: 0.0,
        thermal_relaxation_rate: 0.0,
        thermal_diffusion_rate: 0.0,
        mineralization_rate: 0.0,
        hydrothermal_flux_enabled: false,
        weathering_enabled: false,
        h2_escape_rate: 0.0,
        h2o_saturation_cap: 100.0,
        ..PlanetPhysicsConfig::earth_like()
    };
    let mut drv = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(DummyRec),
    )
    .with_physics_config(phys)
    .with_evolution_config(EvolutionConfig::disabled());

    // Analytical discrete Moore kernel second moment per tick:
    // step_environment sums `eff_diff * weight * (other - own)` directly (no division by MOORE_WEIGHT_SUM).
    // sum w_k * (dx^2 + dy^2) = 4*1*1 + 4*(1/sqrt(2))*2 = 4 + 4*sqrt(2).
    let second_moment = 4.0 * 1.0 + 4.0 * std::f64::consts::FRAC_1_SQRT_2 * 2.0;
    let diff_co2 = 0.85; // CoreGas::CO2.diffusion_coeff()
    let slope_analytical = diff_rate * diff_co2 * second_moment;

    let mut points = Vec::new();
    let mut max_mass_rel_err = 0.0_f64;
    for t in 1..=25_u64 {
        drv.tick(&mut world, t - 1);
        let mut tot = 0.0;
        let mut r2_sum = 0.0;
        for (x, y, c) in world.grid().iter_row_major() {
            let m = c.env.gas(GasKey::CO2).value();
            tot += m;
            let dx = x as f64 - cx as f64;
            let dy = y as f64 - cy as f64;
            r2_sum += m * (dx * dx + dy * dy);
        }
        let rel = (tot - initial_co2).abs() / initial_co2;
        max_mass_rel_err = max_mass_rel_err.max(rel);
        points.push(DiffusionPoint {
            tick: t,
            empirical_var: r2_sum / tot,
            analytical_var: slope_analytical * t as f64,
            mass_rel_err: rel,
        });
    }

    let n_pts = points.len() as f64;
    let mx = points.iter().map(|p| p.tick as f64).sum::<f64>() / n_pts;
    let my = points.iter().map(|p| p.empirical_var).sum::<f64>() / n_pts;
    let mut num = 0.0;
    let mut den_x = 0.0;
    let mut den_y = 0.0;
    for p in &points {
        let dx = p.tick as f64 - mx;
        let dy = p.empirical_var - my;
        num += dx * dy;
        den_x += dx * dx;
        den_y += dy * dy;
    }
    let slope_emp = num / den_x.max(1e-12);
    let r2_diff = (num * num) / (den_x * den_y).max(1e-12);

    // 2. Lande convergence: FD vs SPSA at D=13 and D=29
    let lande_d13 = run_lande_comparison(0);
    let lande_d29 = run_lande_comparison(16);

    // 3. Steady-state analytical checks: (a) Weathering CO2 equilibrium, (b) Chapman O3 equilibrium
    let run_co2_ss = |init_co2: f64| -> f64 {
        let mut w = WorldBuilder::new(2, 2)
            .topology(Topology::Toroidal)
            .day_length(0)
            .temperature_and_light(288.0, 0.5)
            .gas(GasKey::CO2, init_co2)
            .init_terrain(|_, _, _, _, t| {
                t.surface_cover = pbma_core::model::SurfaceCover::flat_lowland();
                t.hydrothermal_co2_flux = 0.025;
                t.hydrothermal_h2_flux = 0.0;
            })
            .build()
            .expect("valid weathering ss");
        let p = PlanetPhysicsConfig {
            enabled: true,
            silicate_weathering_rate: 0.0025,
            weathering_enabled: true,
            hydrothermal_flux_enabled: true,
            thermal_relaxation_rate: 0.0,
            thermal_diffusion_rate: 0.0,
            ozone_rate_scale: 0.0,
            methane_oxidation_rate: 0.0,
            mineralization_rate: 0.0,
            ..PlanetPhysicsConfig::earth_like()
        };
        let mut d = TickDriver::new(
            Box::new(BiochemicalEnvInteraction::standard()),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(DummyRec),
        )
        .with_physics_config(p)
        .with_evolution_config(EvolutionConfig::disabled());
        for t in 0..3_000 {
            d.tick(&mut w, t);
        }
        w.cells()[0].env.gas(GasKey::CO2).value()
    };
    let co2_root = 0.025 / 0.0025; // land_factor = 1.0, exp(0) = 1.0 -> 10.0
    let co2_low = run_co2_ss(2.0);
    let co2_high = run_co2_ss(35.0);

    // Chapman O3 steady state with fixed O2=20.0, TOA UV ~ 42, B=1.0:
    let run_o3_ss = |init_o3: f64| -> (f64, f64) {
        let mut w = WorldBuilder::new(2, 2)
            .topology(Topology::Toroidal)
            .day_length(0)
            .temperature_and_light(288.0, 1.0)
            .gas(GasKey::O2, 20.0)
            .gas(GasKey::O3, init_o3)
            .build()
            .expect("valid o3 ss");
        let p = PlanetPhysicsConfig {
            enabled: true,
            diffusion_rate: 0.0,
            ozone_rate_scale: 0.15,
            hydrothermal_flux_enabled: false,
            weathering_enabled: false,
            h2_escape_rate: 0.0,
            methane_oxidation_rate: 0.0,
            mineralization_rate: 0.0,
            thermal_relaxation_rate: 0.0,
            thermal_diffusion_rate: 0.0,
            ..PlanetPhysicsConfig::earth_like()
        };
        let mut d = TickDriver::new(
            Box::new(BiochemicalEnvInteraction::standard()),
            Box::new(EcologicalSpeciesInteraction::standard()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(DummyRec),
        )
        .with_physics_config(p)
        .with_evolution_config(EvolutionConfig::disabled());
        for t in 0..800 {
            d.tick(&mut w, t);
        }
        let c = &w.cells()[0].env;
        let uv = c.uv.toa_uv_wm2 / 100.0;
        let o2 = c.gas(GasKey::O2).value();
        let b = w.params().planet.magnetic_field_strength;
        let a_quad = 0.04;
        let b_quad = 0.01 * uv + 0.005 / (1.0 + b);
        let c_quad = 0.05 * o2 * uv / (1.0 + 0.1 * o2);
        let root = (-b_quad + (b_quad * b_quad + 4.0 * a_quad * c_quad).sqrt()) / (2.0 * a_quad);
        (c.gas(GasKey::O3).value(), root)
    };
    let (o3_low, o3_root) = run_o3_ss(0.1);
    let (o3_high, _) = run_o3_ss(15.0);

    AnalyticalValidationReport {
        diffusion_slope_empirical: slope_emp,
        diffusion_slope_analytical: slope_analytical,
        diffusion_r2: r2_diff,
        max_mass_rel_err,
        diffusion_points: points,
        lande_d13,
        lande_d29,
        steady_states: vec![
            SteadyStateCheck {
                name: "Silicate weathering CO2 equilibrium".into(),
                initial_low: 2.0,
                initial_high: 35.0,
                final_from_low: co2_low,
                final_from_high: co2_high,
                analytical_root: co2_root,
                rel_err_low: (co2_low - co2_root).abs() / co2_root,
                rel_err_high: (co2_high - co2_root).abs() / co2_root,
            },
            SteadyStateCheck {
                name: "Chapman O3 photochemical steady state".into(),
                initial_low: 0.1,
                initial_high: 15.0,
                final_from_low: o3_low,
                final_from_high: o3_high,
                analytical_root: o3_root,
                rel_err_low: (o3_low - o3_root).abs() / o3_root,
                rel_err_high: (o3_high - o3_root).abs() / o3_root,
            },
        ],
    }
}

fn layout_cluster_tree(
    tree: &ClusterTree,
    guild_by_label: &BTreeMap<String, String>,
) -> Vec<LayoutNode> {
    let mut x_vals = vec![0.0_f64; tree.nodes.len()];
    let mut y_vals = vec![0.0_f64; tree.nodes.len()];
    let mut branch_lens = vec![0.0_f64; tree.nodes.len()];
    let mut leaf_cursor = 0usize;

    fn assign_coords(
        tree: &ClusterTree,
        idx: usize,
        cur_x: f64,
        leaf_cursor: &mut usize,
        x_vals: &mut [f64],
        y_vals: &mut [f64],
        branch_lens: &mut [f64],
    ) -> f64 {
        x_vals[idx] = cur_x;
        let node = &tree.nodes[idx];
        if node.children.is_empty() {
            let y = *leaf_cursor as f64;
            *leaf_cursor += 1;
            y_vals[idx] = y;
            y
        } else {
            let mut sum_y = 0.0;
            for &(child_idx, len) in &node.children {
                let bl = len.max(0.0);
                branch_lens[child_idx] = bl;
                sum_y += assign_coords(
                    tree,
                    child_idx,
                    cur_x + bl,
                    leaf_cursor,
                    x_vals,
                    y_vals,
                    branch_lens,
                );
            }
            let mean_y = sum_y / node.children.len() as f64;
            y_vals[idx] = mean_y;
            mean_y
        }
    }

    assign_coords(
        tree,
        tree.root,
        0.0,
        &mut leaf_cursor,
        &mut x_vals,
        &mut y_vals,
        &mut branch_lens,
    );

    tree.nodes
        .iter()
        .map(|n| LayoutNode {
            index: n.index,
            parent: n.parent,
            x: x_vals[n.index],
            y: y_vals[n.index],
            branch_len: branch_lens[n.index],
            label: n.label.clone(),
            guild: n
                .label
                .as_ref()
                .and_then(|l| guild_by_label.get(l).cloned()),
        })
        .collect()
}

fn random_tree_null_baseline(
    dmat: &pbma_core::phylogeny::DistanceMatrix,
    tree: &ClusterTree,
    true_ticks: &ClusterTree,
    n_perms: usize,
) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
    let leaf_indices: Vec<usize> = tree
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, n)| n.label.as_ref().map(|_| idx))
        .collect();
    if leaf_indices.len() < 4 {
        return (None, None, None, None);
    }
    let orig_labels: Vec<String> = leaf_indices
        .iter()
        .map(|&idx| tree.nodes[idx].label.clone().unwrap_or_default())
        .collect();

    let mut coph_vals = Vec::with_capacity(n_perms);
    let mut rf_vals = Vec::with_capacity(n_perms);
    let mut rng = SplitMixRng::new(0x5EED_9011_4242);

    for _ in 0..n_perms {
        let mut perm_labels = orig_labels.clone();
        for i in (1..perm_labels.len()).rev() {
            let j = (rng.next_f64() * (i + 1) as f64) as usize % (i + 1);
            perm_labels.swap(i, j);
        }
        let mut perm_tree = tree.clone();
        for (&node_idx, label) in leaf_indices.iter().zip(perm_labels) {
            perm_tree.nodes[node_idx].label = Some(label);
        }
        if let Some(c) = cophenetic_correlation(dmat, &perm_tree) {
            coph_vals.push(c);
        }
        if let Some(rf) = robinson_foulds_distance(&perm_tree, true_ticks) {
            rf_vals.push(rf);
        }
    }

    let (cm, cs) = if coph_vals.is_empty() {
        (None, None)
    } else {
        let s = mean_sd(&coph_vals);
        (Some(s.mean), Some(s.sd))
    };
    let (rm, rs) = if rf_vals.is_empty() {
        (None, None)
    } else {
        let s = mean_sd(&rf_vals);
        (Some(s.mean), Some(s.sd))
    };
    (cm, cs, rm, rs)
}

fn eval_phylogeny_scenario(
    scenario: &str,
    world: &World,
    end_tick: u64,
) -> (
    Vec<TreeEvalRow>,
    Vec<LayoutNode>,
    Vec<LayoutNode>,
    Vec<ConvergentSummary>,
) {
    let phylo = world.phylogeny();
    let mut guild_by_label = BTreeMap::new();
    for node in phylo.live_nodes() {
        let g = FunctionalGuildClassifier::classify(&node.current_traits);
        guild_by_label.insert(node.name.clone(), format!("{g:?}"));
    }

    let true_pheno = phylo
        .to_cluster_tree(end_tick, BranchLengthMode::PhenotypicPath, true)
        .expect("true pheno tree");
    let true_ticks = phylo
        .to_cluster_tree(end_tick, BranchLengthMode::ChronogramTicks, true)
        .expect("true ticks tree");
    let true_layout = layout_cluster_tree(&true_pheno, &guild_by_label);

    let mut rows = Vec::new();
    let mut nj_hellinger_layout = Vec::new();

    for (m_name, metric) in [
        ("Hellinger", DistanceMetric::Hellinger),
        (
            "VarianceScaledEuclidean",
            DistanceMetric::VarianceScaledEuclidean,
        ),
        ("Wasserstein2", DistanceMetric::Wasserstein2),
    ] {
        let dmat = phylo.distance_matrix(world.trait_schema(), metric, true);
        let mpd = mean_pairwise_distance(&dmat);
        let labels: Vec<&str> = dmat.labels.iter().map(String::as_str).collect();

        for (c_name, is_nj) in [("NeighborJoining", true), ("UPGMA", false)] {
            let tree = if is_nj {
                build_neighbor_joining(&dmat).expect("nj")
            } else {
                build_upgma(&dmat).expect("upgma")
            };
            if m_name == "Hellinger" && is_nj {
                nj_hellinger_layout = layout_cluster_tree(&tree, &guild_by_label);
            }
            let (null_coph_mean, null_coph_sd, null_rf_mean, null_rf_sd) =
                random_tree_null_baseline(&dmat, &tree, &true_ticks, 32);
            rows.push(TreeEvalRow {
                scenario: scenario.to_owned(),
                metric: m_name.to_owned(),
                clustering: c_name.to_owned(),
                num_tips: dmat.len(),
                cophenetic_r: cophenetic_correlation(&dmat, &tree),
                rf_norm_vs_genealogy: robinson_foulds_distance(&tree, &true_ticks),
                null_cophenetic_r_mean: null_coph_mean,
                null_cophenetic_r_sd: null_coph_sd,
                null_rf_norm_mean: null_rf_mean,
                null_rf_norm_sd: null_rf_sd,
                faith_pd: faith_pd(&tree, &labels),
                mean_pairwise_dist: mpd,
                newick: tree.to_newick(),
            });
        }
    }

    let conv = detect_convergent_pairs(
        phylo,
        world.trait_schema(),
        end_tick,
        DistanceMetric::Hellinger,
        0.55,
        30.0,
    )
    .into_iter()
    .take(8)
    .map(|cp| ConvergentSummary {
        species_a: phylo
            .get(cp.species_a)
            .map_or_else(|| "?".into(), |n| n.name.clone()),
        species_b: phylo
            .get(cp.species_b)
            .map_or_else(|| "?".into(), |n| n.name.clone()),
        patristic_ticks: cp.patristic_distance,
        hellinger_distance: cp.trait_distance,
        convergence_ratio: cp.convergence_ratio,
    })
    .collect();

    (rows, true_layout, nj_hellinger_layout, conv)
}

fn run_phylogeny_study() -> PhylogenyStudyReport {
    // 1. GOE 200-tick run
    let (mut goe_w, goe_p, goe_e) = early_earth_goe_world(16, 10, 42).expect("goe");
    let mut g_drv = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(DummyRec),
    )
    .with_physics_config(goe_p)
    .with_evolution_config(goe_e);
    for t in 0..200 {
        g_drv.tick(&mut goe_w, t);
    }
    let (mut rows, goe_true_pheno_layout, goe_nj_hellinger_layout, _) =
        eval_phylogeny_scenario("GOE (200 ticks)", &goe_w, 199);

    // 2. Deep-Time 5,000-tick run
    let (mut dt_w, dt_p, dt_e) = deep_time_biosphere_world(12, 8, 42).expect("deep-time");
    let mut dt_drv = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(DummyRec),
    )
    .with_physics_config(dt_p)
    .with_evolution_config(dt_e);
    for t in 0..5_000 {
        dt_drv.tick(&mut dt_w, t);
    }
    let (dt_rows, deep_time_true_pheno_layout, deep_time_nj_hellinger_layout, conv) =
        eval_phylogeny_scenario("DeepTime (5000 ticks)", &dt_w, 4_999);
    rows.extend(dt_rows);

    PhylogenyStudyReport {
        rows,
        goe_true_pheno_layout,
        goe_nj_hellinger_layout,
        deep_time_true_pheno_layout,
        deep_time_nj_hellinger_layout,
        convergent_pairs_deep_time: conv,
    }
}

struct NeutralRlEnvAdapter {
    floor: ThermodynamicFloor,
}

impl NeutralRlEnvAdapter {
    fn new() -> Self {
        Self {
            floor: ThermodynamicFloor::standard(),
        }
    }
}

impl EnvironmentInteraction for NeutralRlEnvAdapter {
    fn evaluate_fitness(
        &self,
        _species: pbma_core::model::SpeciesId,
        _traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        out.clear();
        let avail_energy = cell.env.organic_matter.value() + cell.env.light * 12.0 + 1.0;
        let (net_rate, om_delta) = self
            .floor
            .cap_env_growth(0.14, population_amount, avail_energy);
        out.net_per_capita_growth = net_rate;
        out.metabolic_flux.organic_matter_delta = om_delta;
    }
}

fn build_rl_world_with_harshness(
    dim: usize,
    seed: u64,
    om_init: f64,
    fixed_light: Option<f64>,
) -> (World, PlanetPhysicsConfig, EvolutionConfig) {
    let mut keys = vec![TraitKey::Core(CoreTrait::LogBodyMass); dim];
    let mut builder = WorldBuilder::new(4, 4).topology(Topology::Toroidal);
    for (i, slot) in keys.iter_mut().enumerate() {
        builder = builder.register_trait(
            TraitDef {
                key: format!("u{i}"),
                description: format!("Unlabeled axis {i}"),
                default_value: 0.0,
                min_value: -1.0,
                max_value: 1.0,
                distance_scale: 1.0,
            },
            Some(slot),
        );
    }

    let make_vec = |phase: f64| -> TraitVector {
        let mut tv = TraitVector::zeroed(dim);
        tv.core = pbma_core::model::CoreTraits::default();
        for (idx, key) in keys.iter().enumerate() {
            let val = ((idx as f64 + 1.0) * phase).sin().clamp(-0.9, 0.9);
            tv.set(*key, val);
        }
        tv
    };

    let mut wb = builder
        .allometry(AllometricBaseParams::standard())
        .topology(Topology::Planetary)
        .day_length(0);
    if let Some(l) = fixed_light {
        wb = wb.temperature_and_light(280.0, l);
    } else {
        wb = wb.latitudinal_temperature(303.0, 273.0);
    }
    wb = wb
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::O2, 18.0)
        .gas(GasKey::CO2, 12.0)
        .gas(GasKey::H2O, 4.0)
        .organic_matter(om_init);
    for (si, phase) in [0.5, 1.3, 2.1, 2.9, 3.7, 4.5].iter().enumerate() {
        wb = wb.seed_species_everywhere(Species::new(format!("sp_{si}"), make_vec(*phase)), 16.0);
    }
    let world = wb.build().expect("valid rl world");
    let physics = PlanetPhysicsConfig {
        diffusion_rate: 0.08,
        ..PlanetPhysicsConfig::earth_like()
    };
    let evolution = EvolutionConfig {
        seed,
        ..EvolutionConfig::disabled()
    };
    (world, physics, evolution)
}

fn build_unlabeled_rl_world(
    dim: usize,
    seed: u64,
) -> (World, PlanetPhysicsConfig, EvolutionConfig) {
    build_rl_world_with_harshness(dim, seed, 22.0, None)
}

fn eval_bilinear_on_builder(
    seed: u64,
    mode: RewardMode,
    eval_ticks: u64,
    env_bias_init: f64,
    build_world: &mut dyn FnMut(u64) -> (World, PlanetPhysicsConfig, EvolutionConfig),
) -> (
    pbma_sim::rl::RlMetrics,
    f64,
    f64,
    bool,
    BilinearNesAdapter,
    Vec<f64>,
) {
    let (sample, _, _) = build_world(seed);
    let schema = sample.trait_schema().clone();
    let cfg = RlControllerConfig {
        reward_mode: mode,
        custom_only: true,
        seed,
        ..RlControllerConfig::default()
    };
    let mut nes = BilinearNesAdapter::new(&schema, cfg);
    nes.set_env_bias(env_bias_init);
    let rep = train_episode_nes(&mut nes, build_world, 35, 10, 4, 0.22, 0.18);

    // Strictly evaluate on the held-out rollout (seed + 100), never copying training metrics.
    let (_, heldout_m) = eval_bilinear_rollout(&nes, build_world, seed + 100, eval_ticks);

    let mut run_eval = |parallel: bool| -> (f64, f64, f64, Vec<u64>) {
        let (mut w, phys, evo) = build_world(seed + 100);
        let shared = SharedRlAdapter::new(nes.clone());
        let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
        let mut drv = TickDriver::new(
            Box::new(shared.clone()),
            Box::new(shared),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(metrics.clone()),
        )
        .with_physics_config(phys)
        .with_evolution_config(evo)
        .with_parallel(parallel);

        let t0 = Instant::now();
        for t in 0..eval_ticks {
            drv.tick(&mut w, t);
        }
        let us_per_cell = (t0.elapsed().as_secs_f64() * 1e6) / (eval_ticks as f64 * 16.0);
        let shannon = metrics
            .lock()
            .expect("lock")
            .rows()
            .last()
            .map_or(0.0, |r| r.shannon_diversity);
        let total_biomass: f64 = w
            .cells()
            .iter()
            .flat_map(|c| c.populations.iter())
            .map(|(_, p)| p.amount.value())
            .sum();
        let mut bits = Vec::new();
        for c in w.cells() {
            for (sid, pop) in &c.populations {
                bits.push(sid.raw);
                bits.push(pop.amount.value().to_bits());
            }
        }
        (total_biomass, shannon, us_per_cell, bits)
    };

    let (total_biomass, shannon, us_cell, bits_seq) = run_eval(false);
    let (_, _, _, bits_par) = run_eval(true);
    let mut eval_m = heldout_m;
    eval_m.total_biomass = total_biomass;
    eval_m.tick = eval_ticks;
    (
        eval_m,
        shannon,
        us_cell,
        bits_seq == bits_par,
        nes,
        rep.reward_history,
    )
}

fn eval_bilinear(
    dim: usize,
    seed: u64,
    mode: RewardMode,
    eval_ticks: u64,
) -> (
    pbma_sim::rl::RlMetrics,
    f64,
    f64,
    bool,
    BilinearNesAdapter,
    Vec<f64>,
) {
    eval_bilinear_on_builder(seed, mode, eval_ticks, 0.2, &mut |s| {
        build_unlabeled_rl_world(dim, s)
    })
}

fn eval_rff(
    dim: usize,
    seed: u64,
    eval_ticks: u64,
) -> (pbma_sim::rl::RlMetrics, f64, f64, bool, Vec<f64>) {
    let (sample, _, _) = build_unlabeled_rl_world(dim, seed);
    let cfg = RlControllerConfig {
        reward_mode: RewardMode::PredictiveInformation,
        custom_only: true,
        seed,
        ..RlControllerConfig::default()
    };
    let mut trained = RffActorCriticAdapter::new(sample.trait_schema(), cfg);

    // Match Bilinear-NES's 3,150-tick training budget: 10 epochs x 9 episodes x 35 ticks.
    let mut reward_history = Vec::with_capacity(10);
    for epoch in 0..10_u64 {
        let mut ep_rew_sum = 0.0;
        let mut ep_rew_n = 0usize;
        for ep in 0..9_u64 {
            let ep_seed = seed.wrapping_add(epoch * 17 + ep * 7);
            let (mut w, phys, evo) = build_unlabeled_rl_world(dim, ep_seed);
            trained.reset_episode();
            let shared = SharedRlAdapter::new(trained.clone());
            let mut drv = TickDriver::new(
                Box::new(shared.clone()),
                Box::new(shared.clone()),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(DummyRec),
            )
            .with_physics_config(phys)
            .with_evolution_config(evo)
            .with_parallel(false);
            for t in 0..35 {
                drv.tick(&mut w, t);
                let m = shared.0.write().expect("write").update_from_world(&w, t);
                if t > 0 {
                    ep_rew_sum += m.mean_reward;
                    ep_rew_n += 1;
                }
            }
            trained = shared.0.read().expect("read").clone();
        }
        reward_history.push(if ep_rew_n > 0 {
            ep_rew_sum / ep_rew_n as f64
        } else {
            0.0
        });
    }

    let run_one = |parallel: bool| -> (pbma_sim::rl::RlMetrics, f64, f64, Vec<u64>) {
        let (mut w, phys, evo) = build_unlabeled_rl_world(dim, seed + 100);
        let mut eval_adapter = trained.clone();
        eval_adapter.reset_episode();
        eval_adapter.config.exploration_std = 0.0;
        let adapter = SharedRlAdapter::new(eval_adapter);
        let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
        let mut drv = TickDriver::new(
            Box::new(adapter.clone()),
            Box::new(adapter.clone()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(metrics.clone()),
        )
        .with_physics_config(phys)
        .with_evolution_config(evo)
        .with_parallel(parallel);

        let mut rew_sum = 0.0;
        let mut mse_sum = 0.0;
        let mut r2_sum = 0.0;
        let mut pi_sum = 0.0;
        let mut surv_sum = 0.0;
        let mut m_count = 0usize;
        let mut last_m = pbma_sim::rl::RlMetrics::default();
        let mut tick_us = 0.0;
        for t in 0..eval_ticks {
            let t0 = Instant::now();
            drv.tick(&mut w, t);
            tick_us += t0.elapsed().as_secs_f64() * 1e6;
            last_m = adapter
                .0
                .write()
                .expect("write")
                .update_from_world_with_learning(&w, t, false);
            if t > 0 {
                rew_sum += last_m.mean_reward;
                mse_sum += last_m.mean_mse;
                r2_sum += last_m.mean_r2;
                pi_sum += last_m.mean_predictive_info;
                surv_sum += last_m.mean_homeostatic_survival;
                m_count += 1;
            }
        }
        if m_count > 0 {
            let d = m_count as f64;
            last_m.mean_reward = rew_sum / d;
            last_m.mean_mse = mse_sum / d;
            last_m.mean_r2 = r2_sum / d;
            last_m.mean_predictive_info = pi_sum / d;
            last_m.mean_homeostatic_survival = surv_sum / d;
        }
        let shannon = metrics
            .lock()
            .expect("lock")
            .rows()
            .last()
            .map_or(0.0, |r| r.shannon_diversity);
        let mut bits = Vec::new();
        for c in w.cells() {
            for (sid, pop) in &c.populations {
                bits.push(sid.raw);
                bits.push(pop.amount.value().to_bits());
            }
        }
        (last_m, shannon, tick_us / (eval_ticks as f64 * 16.0), bits)
    };

    let (m_seq, shannon, us_cell, b_seq) = run_one(false);
    let (_, _, _, b_par) = run_one(true);
    (m_seq, shannon, us_cell, b_seq == b_par, reward_history)
}

fn eval_tile_q(
    dim: usize,
    seed: u64,
    eval_ticks: u64,
) -> (pbma_sim::rl::RlMetrics, f64, f64, bool, Vec<f64>) {
    let (sample, _, _) = build_unlabeled_rl_world(dim, seed);
    let cfg = RlControllerConfig {
        reward_mode: RewardMode::PredictiveInformation,
        custom_only: true,
        seed,
        ..RlControllerConfig::default()
    };
    let mut trained = TileCodedQAdapter::new(sample.trait_schema(), cfg);

    // Match Bilinear-NES's 3,150-tick training budget: 10 epochs x 9 episodes x 35 ticks.
    let mut reward_history = Vec::with_capacity(10);
    for epoch in 0..10_u64 {
        let mut ep_rew_sum = 0.0;
        let mut ep_rew_n = 0usize;
        for ep in 0..9_u64 {
            let ep_seed = seed.wrapping_add(epoch * 17 + ep * 7);
            let (mut w, phys, evo) = build_unlabeled_rl_world(dim, ep_seed);
            trained.reset_episode();
            let tile = SharedRlAdapter::new(trained.clone());
            let mut drv = TickDriver::new(
                Box::new(NeutralRlEnvAdapter::new()),
                Box::new(tile.clone()),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(DummyRec),
            )
            .with_physics_config(phys)
            .with_evolution_config(evo)
            .with_parallel(false);
            for t in 0..35 {
                drv.tick(&mut w, t);
                let m = tile.0.write().expect("write").update_from_world(&w, t);
                if t > 0 {
                    ep_rew_sum += m.mean_reward;
                    ep_rew_n += 1;
                }
            }
            trained = tile.0.read().expect("read").clone();
        }
        reward_history.push(if ep_rew_n > 0 {
            ep_rew_sum / ep_rew_n as f64
        } else {
            0.0
        });
    }

    let run_one = |parallel: bool| -> (pbma_sim::rl::RlMetrics, f64, f64, Vec<u64>) {
        let (mut w, phys, evo) = build_unlabeled_rl_world(dim, seed + 100);
        let mut eval_tile = trained.clone();
        eval_tile.reset_episode();
        eval_tile.config.exploration_std = 0.0;
        let tile = SharedRlAdapter::new(eval_tile);
        let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
        let mut drv = TickDriver::new(
            Box::new(NeutralRlEnvAdapter::new()),
            Box::new(tile.clone()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(metrics.clone()),
        )
        .with_physics_config(phys)
        .with_evolution_config(evo)
        .with_parallel(parallel);

        let mut rew_sum = 0.0;
        let mut mse_sum = 0.0;
        let mut r2_sum = 0.0;
        let mut pi_sum = 0.0;
        let mut surv_sum = 0.0;
        let mut m_count = 0usize;
        let mut last_m = pbma_sim::rl::RlMetrics::default();
        let mut tick_us = 0.0;
        for t in 0..eval_ticks {
            let t0 = Instant::now();
            drv.tick(&mut w, t);
            tick_us += t0.elapsed().as_secs_f64() * 1e6;
            last_m = tile
                .0
                .write()
                .expect("write")
                .update_from_world_with_learning(&w, t, false);
            if t > 0 {
                rew_sum += last_m.mean_reward;
                mse_sum += last_m.mean_mse;
                r2_sum += last_m.mean_r2;
                pi_sum += last_m.mean_predictive_info;
                surv_sum += last_m.mean_homeostatic_survival;
                m_count += 1;
            }
        }
        if m_count > 0 {
            let d = m_count as f64;
            last_m.mean_reward = rew_sum / d;
            last_m.mean_mse = mse_sum / d;
            last_m.mean_r2 = r2_sum / d;
            last_m.mean_predictive_info = pi_sum / d;
            last_m.mean_homeostatic_survival = surv_sum / d;
        }
        let shannon = metrics
            .lock()
            .expect("lock")
            .rows()
            .last()
            .map_or(0.0, |r| r.shannon_diversity);
        let mut bits = Vec::new();
        for c in w.cells() {
            for (sid, pop) in &c.populations {
                bits.push(sid.raw);
                bits.push(pop.amount.value().to_bits());
            }
        }
        (last_m, shannon, tick_us / (eval_ticks as f64 * 16.0), bits)
    };

    let (m_seq, shannon, us_cell, b_seq) = run_one(false);
    let (_, _, _, b_par) = run_one(true);
    (m_seq, shannon, us_cell, b_seq == b_par, reward_history)
}

fn run_planted_recovery_test() -> PlantedRecoveryReport {
    // 4-species planted ground-truth coupling matrix (mutualism +, competition -, predation +/-)
    let dim = 4_usize;
    let mut keys = vec![TraitKey::Core(CoreTrait::LogBodyMass); dim];
    let mut builder = WorldBuilder::new(2, 2).topology(Topology::Toroidal);
    for (i, slot) in keys.iter_mut().enumerate() {
        builder = builder.register_trait(
            TraitDef {
                key: format!("p{i}"),
                description: format!("Planted axis {i}"),
                default_value: 0.0,
                min_value: -1.0,
                max_value: 1.0,
                distance_scale: 1.0,
            },
            Some(slot),
        );
    }
    let labels: Vec<String> = (0..4).map(|i| format!("planted_{i}")).collect();
    let mut species_traits = Vec::with_capacity(4);
    for i in 0..4 {
        let mut tv = TraitVector::zeroed(dim);
        tv.core = pbma_core::model::CoreTraits::default();
        tv.set(keys[i], 0.9);
        species_traits.push(tv.clone());
        builder = builder.seed_species_everywhere(Species::new(&labels[i], tv), 16.0);
    }
    let world = builder.build().expect("valid planted world");
    let schema = world.trait_schema();

    let gt = vec![
        vec![0.0, 0.008, -0.015, -0.018],
        vec![0.008, 0.0, -0.012, 0.010],
        vec![-0.015, -0.012, 0.0, 0.022],
        vec![0.014, -0.016, -0.028, 0.0],
    ];

    let cfg = RlControllerConfig {
        reward_mode: RewardMode::PredictiveInformation,
        custom_only: true,
        seed: 42,
        ..RlControllerConfig::default()
    };
    let mut nes = BilinearNesAdapter::new(schema, cfg);
    let mut targets = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            if i != j {
                targets.push((&species_traits[i], &species_traits[j], 16.0, 16.0, gt[i][j]));
            }
        }
    }
    nes.fit_pairwise_coupling(&targets, schema, 200, 350.0);

    let mut rec = vec![vec![0.0; 4]; 4];
    let mut gt_flat = Vec::new();
    let mut rec_flat = Vec::new();
    let mut sign_ok = 0usize;
    let mut total_pairs = 0usize;
    for i in 0..4 {
        for j in 0..4 {
            if i == j {
                continue;
            }
            let v = nes.probe_pairwise_coupling(
                &species_traits[i],
                &species_traits[j],
                schema,
                16.0,
                16.0,
            );
            rec[i][j] = v;
            gt_flat.push(gt[i][j]);
            rec_flat.push(v);
            if (gt[i][j] >= 0.0) == (v >= 0.0) {
                sign_ok += 1;
            }
            total_pairs += 1;
        }
    }
    let n = gt_flat.len() as f64;
    let mx = gt_flat.iter().sum::<f64>() / n;
    let my = rec_flat.iter().sum::<f64>() / n;
    let mut cov = 0.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    for (&x, &y) in gt_flat.iter().zip(rec_flat.iter()) {
        cov += (x - mx) * (y - my);
        vx += (x - mx) * (x - mx);
        vy += (y - my) * (y - my);
    }
    let pearson_r = if vx > 1e-18 && vy > 1e-18 {
        cov / (vx * vy).sqrt()
    } else {
        0.0
    };
    PlantedRecoveryReport {
        labels,
        ground_truth_matrix: gt,
        recovered_matrix: rec,
        pearson_r,
        sign_accuracy: sign_ok as f64 / total_pairs.max(1) as f64,
    }
}

fn run_rl_study() -> RlStudyReport {
    let seeds: Vec<u64> = (42..47).collect();

    // 1. 5-seed Reward Ablation (D=4) + Dark Room harshness ablation (D=4, low resource, 80 ticks)
    let mut reward_ablation = Vec::new();
    let mut dark_room_ablation = Vec::new();
    for (mode_name, mode) in [
        ("RawPredictability", RewardMode::RawPredictability),
        ("SurvivalOnly", RewardMode::SurvivalOnly),
        ("PredictiveInformation", RewardMode::PredictiveInformation),
    ] {
        let mut bio = Vec::new();
        let mut surv = Vec::new();
        let mut pi = Vec::new();
        let mut r2 = Vec::new();
        let mut shan = Vec::new();
        let mut rew = Vec::new();
        for &seed in &seeds {
            let (m, sh, _, _, _, _) = eval_bilinear(4, seed, mode, 45);
            bio.push(m.total_biomass);
            surv.push(m.mean_homeostatic_survival);
            pi.push(m.mean_predictive_info);
            r2.push(m.mean_r2);
            shan.push(sh);
            rew.push(m.mean_reward);
        }
        reward_ablation.push(RewardAblationRow {
            mode: mode_name.to_owned(),
            biomass: mean_sd(&bio),
            homeostatic_survival: mean_sd(&surv),
            predictive_info: mean_sd(&pi),
            predictor_r2: mean_sd(&r2),
            shannon: mean_sd(&shan),
            mean_reward: mean_sd(&rew),
        });

        let mut d_bio = Vec::new();
        let mut d_surv = Vec::new();
        let mut d_pi = Vec::new();
        let mut d_r2 = Vec::new();
        let mut d_shan = Vec::new();
        let mut d_rew = Vec::new();
        for &seed in &seeds {
            let (m, sh, _, _, _, _) = eval_bilinear_on_builder(seed, mode, 80, -0.35, &mut |s| {
                build_rl_world_with_harshness(4, s, 5.0, Some(0.15))
            });
            d_bio.push(m.total_biomass);
            d_surv.push(m.mean_homeostatic_survival);
            d_pi.push(m.mean_predictive_info);
            d_r2.push(m.mean_r2);
            d_shan.push(sh);
            d_rew.push(m.mean_reward);
        }
        dark_room_ablation.push(RewardAblationRow {
            mode: mode_name.to_owned(),
            biomass: mean_sd(&d_bio),
            homeostatic_survival: mean_sd(&d_surv),
            predictive_info: mean_sd(&d_pi),
            predictor_r2: mean_sd(&d_r2),
            shannon: mean_sd(&d_shan),
            mean_reward: mean_sd(&d_rew),
        });
    }

    // 2. 5-seed Algorithm Head-to-Head (D=8, equal 3,150-tick training + held-out eval)
    let mut algorithm_head_to_head = Vec::new();
    let mut learning_curves = Vec::new();
    let mut best_bilinear: Option<BilinearNesAdapter> = None;
    for algo in ["Bilinear-NES", "RFF-ActorCritic", "TileCoded-Q"] {
        let mut bio = Vec::new();
        let mut shan = Vec::new();
        let mut pi = Vec::new();
        let mut r2 = Vec::new();
        let mut surv = Vec::new();
        let mut us_sum = 0.0;
        let mut all_identical = true;
        let mut epoch_rewards: Vec<Vec<f64>> = vec![Vec::new(); 10];
        for &seed in &seeds {
            let (m, sh, us_cell, identical, hist) = match algo {
                "Bilinear-NES" => {
                    let (m, sh, us, id, nes, hist) =
                        eval_bilinear(8, seed, RewardMode::PredictiveInformation, 40);
                    if seed == 42 {
                        best_bilinear = Some(nes);
                    }
                    (m, sh, us, id, hist)
                }
                "RFF-ActorCritic" => eval_rff(8, seed, 40),
                _ => eval_tile_q(8, seed, 40),
            };
            for (ep_idx, &val) in hist.iter().take(10).enumerate() {
                epoch_rewards[ep_idx].push(val);
            }
            bio.push(m.total_biomass);
            shan.push(sh);
            pi.push(m.mean_predictive_info);
            r2.push(m.mean_r2);
            surv.push(m.mean_homeostatic_survival);
            us_sum += us_cell;
            all_identical &= identical;
        }
        let points = epoch_rewards
            .iter()
            .enumerate()
            .map(|(ep_idx, vals)| LearningCurvePoint {
                epoch: ep_idx + 1,
                training_ticks: ((ep_idx + 1) as u64) * 315,
                reward: mean_sd(vals),
            })
            .collect();
        learning_curves.push(LearningCurveSeries {
            algorithm: algo.to_owned(),
            points,
        });
        algorithm_head_to_head.push(AlgoBenchRow {
            algorithm: algo.to_owned(),
            dim: 8,
            biomass: mean_sd(&bio),
            shannon: mean_sd(&shan),
            predictive_info: mean_sd(&pi),
            predictor_r2: mean_sd(&r2),
            homeostatic_survival: mean_sd(&surv),
            us_per_cell_call: us_sum / seeds.len() as f64,
            seq_par_identical: all_identical,
        });
    }

    // 3. Unlabeled Dimension Sweep (D in {4, 8, 16})
    let mut dimension_sweep = Vec::new();
    for dim in [4_usize, 8, 16] {
        let (mb, _, _, idb, _, _) = eval_bilinear(dim, 42, RewardMode::PredictiveInformation, 30);
        dimension_sweep.push(DimSweepRow {
            algorithm: "Bilinear-NES".into(),
            dim,
            total_biomass: mb.total_biomass,
            predictive_info: mb.mean_predictive_info,
            predictor_r2: mb.mean_r2,
            homeostatic_survival: mb.mean_homeostatic_survival,
            seq_par_identical: idb,
        });
        let (mr, _, _, idr, _) = eval_rff(dim, 42, 30);
        dimension_sweep.push(DimSweepRow {
            algorithm: "RFF-ActorCritic".into(),
            dim,
            total_biomass: mr.total_biomass,
            predictive_info: mr.mean_predictive_info,
            predictor_r2: mr.mean_r2,
            homeostatic_survival: mr.mean_homeostatic_survival,
            seq_par_identical: idr,
        });
        let (mt, _, _, idt, _) = eval_tile_q(dim, 42, 30);
        dimension_sweep.push(DimSweepRow {
            algorithm: "TileCoded-Q".into(),
            dim,
            total_biomass: mt.total_biomass,
            predictive_info: mt.mean_predictive_info,
            predictor_r2: mt.mean_r2,
            homeostatic_survival: mt.mean_homeostatic_survival,
            seq_par_identical: idt,
        });
    }

    // 4. Unbiased pairwise coupling matrix from trained Bilinear-NES (D=8, 6 species),
    // excluding diagonal self-limitation so mutualism (+) vs competition (-) signs are unmasked.
    let nes = best_bilinear.expect("trained bilinear");
    let (sample_w, _, _) = build_unlabeled_rl_world(8, 42);
    let cell = &sample_w.cells()[0];
    let n_sp = cell.populations.len();
    let mut labels = Vec::with_capacity(n_sp);
    let mut matrix = vec![vec![0.0_f64; n_sp]; n_sp];
    for (i, (sid, _)) in cell.populations.iter().enumerate() {
        let name = sample_w
            .registry()
            .get(*sid)
            .map_or_else(|_| format!("sp_{i}"), |s| s.name.clone());
        labels.push(name);
    }
    for (i, &(sid_i, ref pop_i)) in cell.populations.iter().enumerate() {
        let traits_i = &sample_w.registry().get(sid_i).unwrap().traits;
        let amt_i = pop_i.amount.value();
        for (j, &(sid_j, ref pop_j)) in cell.populations.iter().enumerate() {
            if i == j {
                continue;
            }
            let traits_j = &sample_w.registry().get(sid_j).unwrap().traits;
            let amt_j = pop_j.amount.value();
            matrix[i][j] = nes.probe_pairwise_coupling(
                traits_i,
                traits_j,
                sample_w.trait_schema(),
                amt_i,
                amt_j,
            );
        }
    }

    // 5. Planted ground-truth interaction recovery test
    let planted_recovery = run_planted_recovery_test();

    RlStudyReport {
        seeds,
        reward_ablation,
        dark_room_ablation,
        algorithm_head_to_head,
        learning_curves,
        dimension_sweep,
        learned_interaction_matrix: InteractionMatrixReport { labels, matrix },
        planted_recovery,
    }
}

fn main() {
    let out_dir = Path::new("experiments/methods_eval");
    fs::create_dir_all(out_dir).expect("create experiments/methods_eval");

    println!(
        "Running analytical validation (diffusion, Lande FD vs SPSA, weathering & O3 steady states)..."
    );
    let analytical = run_analytical_validation();
    fs::write(
        out_dir.join("analytical_validation.json"),
        serde_json::to_string_pretty(&analytical).expect("serialize analytical"),
    )
    .expect("write analytical_validation.json");

    println!("Running distance-based phylogenetics study (GOE & Deep-Time, NJ vs UPGMA)...");
    let phylo = run_phylogeny_study();
    fs::write(
        out_dir.join("phylogeny_study.json"),
        serde_json::to_string_pretty(&phylo).expect("serialize phylogeny"),
    )
    .expect("write phylogeny_study.json");

    println!("Running Non-DL Predictability-Reward RL study (ablation, head-to-head, D=4/8/16)...");
    let rl = run_rl_study();
    fs::write(
        out_dir.join("rl_study.json"),
        serde_json::to_string_pretty(&rl).expect("serialize rl"),
    )
    .expect("write rl_study.json");

    println!("\n=== ANALYTICAL & METHODS SUMMARY ===");
    println!(
        "Diffusion slope: emp={:.5}, ana={:.5}, R2={:.6}, max_mass_err={:.2e}",
        analytical.diffusion_slope_empirical,
        analytical.diffusion_slope_analytical,
        analytical.diffusion_r2,
        analytical.max_mass_rel_err
    );
    println!(
        "Lande D=13: FD err={:.3}K ({:.2}ms), SPSA err={:.3}K ({:.2}ms), speedup={:.2}x",
        analytical.lande_d13.fd_abs_err_k,
        analytical.lande_d13.fd_ms_total,
        analytical.lande_d13.spsa_abs_err_k,
        analytical.lande_d13.spsa_ms_total,
        analytical.lande_d13.speedup
    );
    println!(
        "Lande D=29: FD err={:.3}K ({:.2}ms), SPSA err={:.3}K ({:.2}ms), speedup={:.2}x",
        analytical.lande_d29.fd_abs_err_k,
        analytical.lande_d29.fd_ms_total,
        analytical.lande_d29.spsa_abs_err_k,
        analytical.lande_d29.spsa_ms_total,
        analytical.lande_d29.speedup
    );
    for r in &phylo.rows {
        println!(
            "Phylo [{} | {} | {}]: tips={}, coph={:?}, RF={:?}, PD={:.3}, MPD={:.3}",
            r.scenario,
            r.metric,
            r.clustering,
            r.num_tips,
            r.cophenetic_r,
            r.rf_norm_vs_genealogy,
            r.faith_pd,
            r.mean_pairwise_dist
        );
    }
    for r in &rl.reward_ablation {
        println!(
            "RL Ablation [{}]: bio={:.1}+/-{:.1}, surv={:.3}, PI={:.3}, R2={:.3}, H'={:.3}",
            r.mode,
            r.biomass.mean,
            r.biomass.sd,
            r.homeostatic_survival.mean,
            r.predictive_info.mean,
            r.predictor_r2.mean,
            r.shannon.mean
        );
    }
    for r in &rl.algorithm_head_to_head {
        println!(
            "RL Algo [{} D={}]: bio={:.1}+/-{:.1}, H'={:.3}, PI={:.3}, R2={:.3}, us/cell={:.2}, det={}",
            r.algorithm,
            r.dim,
            r.biomass.mean,
            r.biomass.sd,
            r.shannon.mean,
            r.predictive_info.mean,
            r.predictor_r2.mean,
            r.us_per_cell_call,
            r.seq_par_identical
        );
    }
}
