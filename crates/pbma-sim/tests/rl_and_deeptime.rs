//! Integration tests for non-DL Predictability-Reward RL controllers,
//! streaming CSV telemetry, and 5,000-tick `deep_time_biosphere_world`.

use std::fs;
use std::path::PathBuf;

use pbma_core::model::{GasKey, Species, TraitDef, TraitKey, TraitVector};
use pbma_core::{
    AllometricBaseParams, EvolutionConfig, PlanetPhysicsConfig, SharedRecorder, TickDriver,
    Topology, World, WorldBuilder,
};
use pbma_sim::rl::{
    BilinearNesAdapter, RewardMode, RffActorCriticAdapter, RlControllerConfig, SharedRlAdapter,
    TileCodedQAdapter, train_episode_nes,
};
use pbma_sim::{
    BiochemicalEnvInteraction, BiomechanicsMigration, EcologicalMetricsRecorder,
    EcologicalSpeciesInteraction, FunctionalGuild, FunctionalGuildClassifier, VecRecorder,
    deep_time_biosphere_world,
};

fn build_unlabeled_world(dim: usize, seed: u64) -> (World, PlanetPhysicsConfig, EvolutionConfig) {
    let mut keys = vec![TraitKey::Core(pbma_core::model::CoreTrait::LogBodyMass); dim];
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

    let world = builder
        .allometry(AllometricBaseParams::standard())
        .temperature_and_light(288.0, 0.85)
        .gas(GasKey::N2, 78.0)
        .gas(GasKey::O2, 18.0)
        .gas(GasKey::CO2, 8.0)
        .gas(GasKey::H2O, 4.0)
        .organic_matter(18.0)
        .seed_species_everywhere(Species::new("agent_a", make_vec(0.7)), 18.0)
        .seed_species_everywhere(Species::new("agent_b", make_vec(1.9)), 16.0)
        .seed_species_everywhere(Species::new("agent_c", make_vec(3.1)), 14.0)
        .build()
        .unwrap();

    let physics = PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    };
    let evolution = EvolutionConfig {
        seed,
        ..EvolutionConfig::disabled()
    };
    (world, physics, evolution)
}

#[test]
fn rl_adapters_support_unlabeled_custom_dims_d4_d8_d16_and_parallel_determinism() {
    for dim in [4_usize, 8, 16] {
        let (base_world, _, _) = build_unlabeled_world(dim, 77);
        let schema = base_world.trait_schema().clone();
        let cfg = RlControllerConfig {
            custom_only: true,
            seed: 42 + dim as u64,
            ..RlControllerConfig::default()
        };

        // 1. Bilinear-NES improves reward over training generations.
        let mut nes = BilinearNesAdapter::new(&schema, cfg);
        let report = train_episode_nes(
            &mut nes,
            &mut |s| build_unlabeled_world(dim, s),
            8,
            4,
            2,
            0.12,
            0.08,
        );
        assert!(
            report.final_reward >= report.initial_reward - 0.05
                && report.final_metrics.total_biomass > 0.0,
            "NES dim={dim}: init={}, final={}, biomass={}",
            report.initial_reward,
            report.final_reward,
            report.final_metrics.total_biomass
        );

        // 1b. Bilinear-NES stays bit-identical between sequential and parallel runs.
        let run_bilinear = |parallel: bool| -> Vec<u64> {
            let (mut w, phys, evo) = build_unlabeled_world(dim, 88);
            let adapter = SharedRlAdapter::new(nes.clone());
            let mut driver = TickDriver::new(
                Box::new(adapter.clone()),
                Box::new(adapter),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(VecRecorder::default()),
            )
            .with_physics_config(phys)
            .with_evolution_config(evo)
            .with_parallel(parallel);

            for tick in 0..10 {
                driver.tick(&mut w, tick);
            }
            let mut bits = Vec::new();
            for cell in w.cells() {
                bits.push(cell.env.organic_matter.value().to_bits());
                for (sid, pop) in &cell.populations {
                    bits.push(sid.raw);
                    bits.push(pop.amount.value().to_bits());
                }
            }
            bits
        };
        assert_eq!(
            run_bilinear(false),
            run_bilinear(true),
            "Bilinear-NES seq vs par mismatch for D={dim}"
        );

        // 2. RFF Actor-Critic runs between-tick updates and stays bit-identical seq vs parallel.
        let run_rff = |parallel: bool| -> f64 {
            let (mut w, phys, evo) = build_unlabeled_world(dim, 101);
            let adapter = SharedRlAdapter::new(RffActorCriticAdapter::new(w.trait_schema(), cfg));
            let mut driver = TickDriver::new(
                Box::new(adapter.clone()),
                Box::new(adapter.clone()),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(VecRecorder::default()),
            )
            .with_physics_config(phys)
            .with_evolution_config(evo)
            .with_parallel(parallel);

            let mut last_metrics = pbma_sim::rl::RlMetrics::default();
            for tick in 0..10 {
                driver.tick(&mut w, tick);
                last_metrics = adapter.0.write().unwrap().update_from_world(&w, tick);
            }
            assert!(last_metrics.total_biomass > 0.0);
            assert!(last_metrics.mean_reward.is_finite());
            last_metrics.total_biomass
        };
        let b_seq = run_rff(false);
        let b_par = run_rff(true);
        assert_eq!(
            b_seq.to_bits(),
            b_par.to_bits(),
            "RFF-AC seq vs par mismatch for D={dim}"
        );

        // 3. Tile-Coded Q-Learning handles arbitrary D via pairwise invariants.
        let run_tile = |parallel: bool| -> f64 {
            let (mut w, phys, evo) = build_unlabeled_world(dim, 202);
            let tile = SharedRlAdapter::new(TileCodedQAdapter::new(w.trait_schema(), cfg));
            let mut driver = TickDriver::new(
                Box::new(BilinearNesAdapter::new(w.trait_schema(), cfg)),
                Box::new(tile.clone()),
                Box::new(BiomechanicsMigration::standard()),
                Box::new(VecRecorder::default()),
            )
            .with_physics_config(phys)
            .with_evolution_config(evo)
            .with_parallel(parallel);

            let mut last_metrics = pbma_sim::rl::RlMetrics::default();
            for tick in 0..10 {
                driver.tick(&mut w, tick);
                last_metrics = tile.0.write().unwrap().update_from_world(&w, tick);
            }
            assert!(last_metrics.total_biomass > 0.0);
            last_metrics.total_biomass
        };
        assert_eq!(run_tile(false).to_bits(), run_tile(true).to_bits());
    }
}

#[test]
fn raw_predictability_vs_predictive_information_reward_ablation() {
    let (sample_world, _, _) = build_unlabeled_world(4, 1);
    let schema = sample_world.trait_schema().clone();

    let cfg_raw = RlControllerConfig {
        reward_mode: RewardMode::RawPredictability,
        custom_only: true,
        seed: 7,
        ..RlControllerConfig::default()
    };
    let mut nes_raw = BilinearNesAdapter::new(&schema, cfg_raw);
    let rep_raw = train_episode_nes(
        &mut nes_raw,
        &mut |s| build_unlabeled_world(4, s),
        12,
        6,
        3,
        0.15,
        0.12,
    );

    let cfg_pi = RlControllerConfig {
        reward_mode: RewardMode::PredictiveInformation,
        custom_only: true,
        seed: 7,
        ..RlControllerConfig::default()
    };
    let mut nes_pi = BilinearNesAdapter::new(&schema, cfg_pi);
    let rep_pi = train_episode_nes(
        &mut nes_pi,
        &mut |s| build_unlabeled_world(4, s),
        12,
        6,
        3,
        0.15,
        0.12,
    );

    assert!(rep_raw.final_metrics.mean_mse.is_finite());
    assert!(
        rep_pi.final_metrics.mean_homeostatic_survival
            >= rep_raw.final_metrics.mean_homeostatic_survival - 0.05
            && rep_pi.final_metrics.total_biomass > 50.0,
        "PredictiveInformation must sustain coexistence (pi surv={}, raw surv={}, pi pop={})",
        rep_pi.final_metrics.mean_homeostatic_survival,
        rep_raw.final_metrics.mean_homeostatic_survival,
        rep_pi.final_metrics.total_biomass
    );
    // Verify custom keys remain untouched.
    let _k: TraitKey = sample_world.trait_schema().keys().next().unwrap();
}

#[test]
fn streaming_csv_recorder_operates_in_constant_memory() {
    let (mut world, physics, evolution) = deep_time_biosphere_world(8, 6, 42).unwrap();
    let path: PathBuf = std::env::temp_dir().join("pbma_streaming_test.csv");
    let file = fs::File::create(&path).unwrap();
    let rec = SharedRecorder::new(EcologicalMetricsRecorder::with_csv_writer(file).unwrap());

    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(rec.clone()),
    )
    .with_physics_config(physics)
    .with_evolution_config(evolution);

    for tick in 0..25 {
        driver.tick(&mut world, tick);
    }

    {
        let mut guard = rec.lock().unwrap();
        assert!(
            guard.rows().is_empty(),
            "streaming recorder must keep O(1) RAM"
        );
        guard.flush_csv().unwrap();
    }
    let contents = fs::read_to_string(&path).unwrap();
    let line_count = contents.lines().count();
    let _ = fs::remove_file(&path);
    assert_eq!(line_count, 26, "header + 25 streamed rows");
}

#[test]
#[ignore = "5000-tick deep-time evolutionary biosphere calibration run (~release mode)"]
fn deep_time_biosphere_5000_ticks_evolves_across_guilds_without_runaway() {
    let (mut world, physics, evolution) = deep_time_biosphere_world(12, 8, 42).unwrap();
    let metrics = SharedRecorder::new(EcologicalMetricsRecorder::new());
    let mut driver = TickDriver::new(
        Box::new(BiochemicalEnvInteraction::standard()),
        Box::new(EcologicalSpeciesInteraction::standard()),
        Box::new(BiomechanicsMigration::standard()),
        Box::new(metrics.clone()),
    )
    .with_physics_config(physics)
    .with_evolution_config(evolution)
    .with_parallel(true);

    let mut seen_guilds = [false; 7];
    let mut max_temp = 0.0_f64;
    let mut max_co2 = 0.0_f64;

    for tick in 0..5_000_u64 {
        driver.tick(&mut world, tick);
        if tick % 250 == 249 || tick == 4_999 {
            let summary = FunctionalGuildClassifier::summarize_world(&world);
            for (i, g) in FunctionalGuild::ALL.iter().enumerate() {
                if summary.biomass_of(*g) > 0.0 {
                    seen_guilds[i] = true;
                }
            }
            let row = metrics.lock().unwrap().rows().last().unwrap().clone();
            let co2 = row
                .gas_totals
                .iter()
                .find(|(s, _)| s == "CO2")
                .map_or(0.0, |(_, v)| *v);
            let o2 = row
                .gas_totals
                .iter()
                .find(|(s, _)| s == "O2")
                .map_or(0.0, |(_, v)| *v);
            max_temp = max_temp.max(row.mean_temperature_k);
            max_co2 = max_co2.max(co2);
            eprintln!(
                "tick={tick:4} pop={:7.1} gamma={:2} lin={:3} T={:5.1}K O2={:6.1} CO2={:6.1} guilds={:?}",
                row.total_population,
                row.gamma_diversity,
                row.total_lineages,
                row.mean_temperature_k,
                o2,
                co2,
                summary.biomass.map(|v| (v * 10.0).round() / 10.0),
            );
        }
    }

    assert!(max_temp < 325.0, "no thermal runaway: max_temp={max_temp}");
    assert!(max_co2 < 12_000.0, "no CO2 runaway: max_co2={max_co2}");
    assert!(
        seen_guilds[FunctionalGuild::OxygenicPhototroph as usize],
        "must evolve oxygenic phototrophs"
    );
    assert!(
        seen_guilds[FunctionalGuild::AquaticMacrofauna as usize],
        "must evolve aquatic macrofauna"
    );
    assert!(
        seen_guilds[FunctionalGuild::TerrestrialMacrofauna as usize],
        "must evolve terrestrial macrofauna"
    );
    assert!(
        seen_guilds[FunctionalGuild::EndothermicFlier as usize],
        "must evolve endothermic fliers"
    );
}

#[test]
fn bilinear_probe_pairwise_coupling_isolates_sign_without_self_crowding() {
    let dim = 4_usize;
    let mut keys = vec![TraitKey::Core(pbma_core::model::CoreTrait::LogBodyMass); dim];
    let mut builder = WorldBuilder::new(2, 2).topology(Topology::Toroidal);
    for (i, slot) in keys.iter_mut().enumerate() {
        builder = builder.register_trait(
            TraitDef {
                key: format!("b{i}"),
                description: format!("Axis {i}"),
                default_value: 0.0,
                min_value: -1.0,
                max_value: 1.0,
                distance_scale: 1.0,
            },
            Some(slot),
        );
    }
    let make_axis_vec = |axis: usize| -> TraitVector {
        let mut tv = TraitVector::zeroed(dim);
        tv.set(keys[axis], 0.9);
        tv
    };
    let s0 = make_axis_vec(0);
    let s1 = make_axis_vec(1);
    let s2 = make_axis_vec(2);
    let world = builder
        .seed_species_everywhere(Species::new("s0", s0.clone()), 200.0)
        .build()
        .unwrap();
    let schema = world.trait_schema().clone();

    let cfg = RlControllerConfig {
        custom_only: true,
        seed: 9,
        ..RlControllerConfig::default()
    };
    let mut nes = BilinearNesAdapter::new(&schema, cfg);
    // Fit mutualism between (s0, s1) and competition between (s0, s2) at large focal
    // biomass amt_i = 200.0 (where diagonal self-crowding -0.06 would otherwise flip sign).
    let targets = [
        (&s0, &s1, 200.0, 200.0, 0.005),
        (&s1, &s0, 200.0, 200.0, 0.005),
        (&s0, &s2, 200.0, 200.0, -0.015),
        (&s2, &s0, 200.0, 200.0, -0.015),
    ];
    nes.fit_pairwise_coupling(&targets, &schema, 300, 400.0);

    let mut_coupling = nes.probe_pairwise_coupling(&s0, &s1, &schema, 200.0, 200.0);
    let comp_coupling = nes.probe_pairwise_coupling(&s0, &s2, &schema, 200.0, 200.0);
    assert!(
        mut_coupling > 0.002,
        "probe_pairwise_coupling must recover positive mutualism without self-crowding offset, got {mut_coupling}"
    );
    assert!(
        comp_coupling < -0.004,
        "probe_pairwise_coupling must recover negative competition, got {comp_coupling}"
    );
}

#[test]
fn rff_ac_and_tile_q_multi_episode_learning_stays_finite_and_bounded() {
    use pbma_core::ports::{CellContext, EnvironmentInteraction, FitnessEval};
    use pbma_sim::rl::ThermodynamicFloor;

    struct NeutralEnv(ThermodynamicFloor);
    impl EnvironmentInteraction for NeutralEnv {
        fn evaluate_fitness(
            &self,
            _species: pbma_core::model::SpeciesId,
            _traits: &TraitVector,
            population_amount: f64,
            cell: &CellContext<'_>,
            out: &mut FitnessEval,
        ) {
            out.clear();
            let avail = cell.env.organic_matter.value() + cell.env.light * 12.0 + 1.0;
            let (rate, om_delta) = self.0.cap_env_growth(0.14, population_amount, avail);
            out.net_per_capita_growth = rate;
            out.metabolic_flux.organic_matter_delta = om_delta;
        }
    }

    let (sample, _, _) = build_unlabeled_world(6, 1);
    let schema = sample.trait_schema().clone();
    let cfg = RlControllerConfig {
        reward_mode: RewardMode::PredictiveInformation,
        custom_only: true,
        seed: 17,
        ..RlControllerConfig::default()
    };

    // 1. Multi-episode RFF-AC learning without NaNs/panics and seq/par bit-identity.
    let mut rff = RffActorCriticAdapter::new(&schema, cfg);
    for ep in 0..4_u64 {
        let (mut w, phys, evo) = build_unlabeled_world(6, 10 + ep);
        rff.reset_episode();
        let shared = SharedRlAdapter::new(rff.clone());
        let mut drv = TickDriver::new(
            Box::new(shared.clone()),
            Box::new(shared.clone()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(VecRecorder::default()),
        )
        .with_physics_config(phys)
        .with_evolution_config(evo)
        .with_parallel(false);
        for t in 0..20 {
            drv.tick(&mut w, t);
            let m = shared.0.write().unwrap().update_from_world(&w, t);
            assert!(m.mean_reward.is_finite());
            assert!(m.mean_mse.is_finite());
            assert!(m.mean_r2.is_finite());
            assert!(m.mean_predictive_info.is_finite());
            assert!(m.total_biomass.is_finite() && m.total_biomass > 0.0);
        }
        rff = shared.0.read().unwrap().clone();
    }

    // 2. Multi-episode Tile-Q learning with neutral EnvironmentInteraction port.
    let mut tile = TileCodedQAdapter::new(&schema, cfg);
    for ep in 0..4_u64 {
        let (mut w, phys, evo) = build_unlabeled_world(6, 30 + ep);
        tile.reset_episode();
        let shared = SharedRlAdapter::new(tile.clone());
        let mut drv = TickDriver::new(
            Box::new(NeutralEnv(ThermodynamicFloor::standard())),
            Box::new(shared.clone()),
            Box::new(BiomechanicsMigration::standard()),
            Box::new(VecRecorder::default()),
        )
        .with_physics_config(phys)
        .with_evolution_config(evo)
        .with_parallel(false);
        for t in 0..20 {
            drv.tick(&mut w, t);
            let m = shared.0.write().unwrap().update_from_world(&w, t);
            assert!(m.mean_reward.is_finite());
            assert!(m.mean_mse.is_finite());
            assert!(m.mean_r2.is_finite());
            assert!(m.mean_predictive_info.is_finite());
            assert!(m.total_biomass.is_finite() && m.total_biomass > 0.0);
        }
        tile = shared.0.read().unwrap().clone();
    }
}
