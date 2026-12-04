//! Kernel-level evolution integration: Lande/Fisher microevolution, Gaussian-mixture
//! gene flow, allopatric/disruptive speciation into PhylogeneticTree, and
//! extinction pruning preserving historical lineage records.

use pbma_core::model::{
    CoreTrait, CustomTraitId, NeutralDrift, Population, PositiveF64, Species, SpeciesId, TraitDef,
    TraitKey, TraitSchema, TraitVector,
};
use pbma_core::phylogeny::{
    DistanceMatrix, DistanceMetric, build_neighbor_joining, build_upgma, cophenetic_correlation,
    distribution_distance, faith_pd, robinson_foulds_distance,
};
use pbma_core::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, Flux, MigrationPolicy, Recorder,
    SpeciesInteraction, SpeciesInteractionEffect,
};
use pbma_core::{
    BranchLengthMode, CompatibilityRegime, Direction, EvolutionConfig, GradientEstimator,
    PhylogeneticTree, PlanetPhysicsConfig, SpeciationCause, TickDriver, World, WorldBuilder,
};

struct ThermalGradientSelection;

impl EnvironmentInteraction for ThermalGradientSelection {
    fn evaluate_fitness(
        &self,
        _species: SpeciesId,
        traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    ) {
        let diff = cell.env.temperature_k - traits.core.optimal_temperature_k;
        let tol = traits.core.temperature_tolerance_k.max(1.0);
        let fit = (-0.5 * (diff / tol).powi(2)).exp();
        let crowd = population_amount / 80.0;
        out.net_per_capita_growth = 0.25 * fit - 0.05 * crowd - 0.05;
    }
}

struct NullSpeciesInteraction;

impl SpeciesInteraction for NullSpeciesInteraction {
    fn interact(&self, cell: &CellContext<'_>, out_effects: &mut Vec<SpeciesInteractionEffect>) {
        out_effects.clear();
        out_effects.resize(cell.populations.len(), SpeciesInteractionEffect::default());
    }
}

struct NullMigration;

impl MigrationPolicy for NullMigration {
    fn fluxes(&self, _cell: &CellContext<'_>, _out: &mut Vec<Flux>) {}
}

struct SinkRecorder;

impl Recorder for SinkRecorder {
    fn record(&mut self, _tick: u64, _world: &World) {}
}

fn bare_driver(evo: EvolutionConfig) -> TickDriver {
    TickDriver::new(
        Box::new(ThermalGradientSelection),
        Box::new(NullSpeciesInteraction),
        Box::new(NullMigration),
        Box::new(SinkRecorder),
    )
    .with_physics_config(PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    })
    .with_evolution_config(evo)
}

#[test]
fn extinct_species_is_pruned_and_recorded_in_phylogeny() {
    let mut world = WorldBuilder::new(2, 1)
        .temperature_and_light(300.0, 0.5)
        .build()
        .unwrap();
    let id = world
        .register_root_species(Species::new("doomed", TraitVector::default()))
        .expect("fresh registry");
    assert_eq!(world.registry().len(), 1);
    assert_eq!(world.phylogeny().len(), 1);

    let mut driver = bare_driver(EvolutionConfig::standard());
    driver.tick(&mut world, 7);

    assert_eq!(world.registry().len(), 0, "extinct species must be pruned");
    assert!(world.registry().get(id).is_err(), "stale key detected");
    let node = world
        .phylogeny()
        .get(id)
        .expect("extinct lineage kept in phylogenetic tree");
    assert_eq!(node.extinct_tick, Some(7));
}

#[test]
fn microevolution_shifts_local_trait_offset_toward_ambient_temperature() {
    let mut traits = TraitVector::default();
    traits.core.optimal_temperature_k = 280.0;
    traits.core.temperature_tolerance_k = 12.0;

    let mut world = WorldBuilder::new(1, 1)
        .temperature_and_light(305.0, 1.0)
        .seed_species_at(Species::new("adaptor", traits), 0, 0, 20.0)
        .build()
        .unwrap();

    let evo = EvolutionConfig {
        speciation_threshold: 50.0,
        disruptive_variance_threshold: 50.0,
        drift_strength: 0.0,
        trait_jump_probability: 0.0,
        ..EvolutionConfig::standard()
    };
    let mut driver = bare_driver(evo);

    for t in 0..45 {
        driver.tick(&mut world, t);
    }

    let (sp_id, pop) = &world.cell(0, 0).unwrap().populations[0];
    let sp = world.registry().get(*sp_id).unwrap();
    let eff_ot = sp.traits.core.optimal_temperature_k
        + pop
            .trait_mean_offset
            .core
            .get(CoreTrait::OptimalTemperatureK);
    let shift = eff_ot - 280.0;
    assert!(
        shift > 1.0,
        "expected warm selection to increase effective optimal temperature, got {shift}"
    );
}

#[test]
fn divergence_branches_new_species_into_phylogenetic_tree() {
    let mut traits = TraitVector::default();
    traits.core.optimal_temperature_k = 285.0;
    let mut world = WorldBuilder::new(2, 1)
        .temperature_and_light(320.0, 1.0)
        .seed_species_everywhere(Species::new("anc", traits), 25.0)
        .build()
        .unwrap();
    let root_id = world.registry().iter().next().unwrap().0;

    // Pre-seed a diverged local offset just above threshold so speciation triggers cleanly.
    world.cell_mut(0, 0).unwrap().populations[0]
        .1
        .trait_mean_offset
        .core
        .set(CoreTrait::OptimalTemperatureK, 25.0);
    world.cell_mut(0, 0).unwrap().populations[0]
        .1
        .trait_mean_offset
        .core
        .set(CoreTrait::PhototrophyEffort, 0.8);

    let evo = EvolutionConfig {
        speciation_threshold: 0.25,
        ..EvolutionConfig::standard()
    };
    let mut driver = bare_driver(evo);
    driver.tick(&mut world, 4);

    assert_eq!(
        world.registry().len(),
        2,
        "speciation should fork a daughter"
    );
    assert_eq!(world.phylogeny().nodes().len(), 2);
    let daughter = world
        .phylogeny()
        .nodes()
        .iter()
        .find(|n| n.id != root_id)
        .expect("daughter node present");
    assert_eq!(daughter.parent, Some(root_id));
    assert_eq!(daughter.spawn_tick, 4);
    assert!(
        world
            .phylogeny()
            .patristic_distance(root_id, daughter.id, 10)
            .unwrap()
            > 0.0
    );
}

#[test]
fn migration_gene_flow_mixes_trait_distributions_between_cells() {
    struct EastHalfMigration;
    impl MigrationPolicy for EastHalfMigration {
        fn fluxes(&self, cell: &CellContext<'_>, out: &mut Vec<Flux>) {
            if cell.x == 0 {
                for (id, pop) in cell.populations {
                    out.push(Flux {
                        from_x: cell.x,
                        from_y: cell.y,
                        direction: Direction::East,
                        species: *id,
                        amount: pop.amount.value() * 0.5,
                    });
                }
            }
        }
    }

    let mut world = WorldBuilder::new(2, 1)
        .temperature_and_light(288.0, 1.0)
        .seed_species_everywhere(Species::new("sp", TraitVector::default()), 20.0)
        .build()
        .unwrap();

    // Give cell (0,0) a positive offset and cell (1,0) a negative offset.
    world.cell_mut(0, 0).unwrap().populations[0]
        .1
        .trait_mean_offset
        .core
        .set(CoreTrait::OptimalTemperatureK, 4.0);
    world.cell_mut(1, 0).unwrap().populations[0]
        .1
        .trait_mean_offset
        .core
        .set(CoreTrait::OptimalTemperatureK, -4.0);

    struct ZeroGrowthEnvInteraction;
    impl EnvironmentInteraction for ZeroGrowthEnvInteraction {
        fn evaluate_fitness(
            &self,
            _species: SpeciesId,
            _traits: &TraitVector,
            _population_amount: f64,
            _cell: &CellContext<'_>,
            out: &mut FitnessEval,
        ) {
            out.net_per_capita_growth = 0.0;
        }
    }

    let mut driver = TickDriver::new(
        Box::new(ZeroGrowthEnvInteraction),
        Box::new(NullSpeciesInteraction),
        Box::new(EastHalfMigration),
        Box::new(SinkRecorder),
    )
    .with_physics_config(PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    })
    .with_evolution_config(EvolutionConfig::disabled());

    driver.tick(&mut world, 0);

    let target_pop = &world.cell(1, 0).unwrap().populations[0].1;
    let mixed_offset = target_pop
        .trait_mean_offset
        .core
        .get(CoreTrait::OptimalTemperatureK);
    let mixed_var = target_pop
        .trait_variance
        .core
        .get(CoreTrait::OptimalTemperatureK);
    // 1/3 from (0,0) (+4.0) + 2/3 from (1,0) (-4.0) => mean = -4/3, plus between-group variance!
    assert!((mixed_offset - (-4.0 / 3.0)).abs() < 0.2);
    assert!(
        mixed_var > 10.0,
        "law of total variance should inflate variance upon admixture, got {mixed_var}"
    );
    let _ = PositiveF64::ZERO;
}

#[test]
fn gaussian_mixture_gene_flow_exact_mean_and_law_of_total_variance() {
    let custom_key = TraitKey::Custom(CustomTraitId(0));
    let mut resident = Population::new(PositiveF64::new(30.0), 1);
    resident
        .trait_mean_offset
        .core
        .set(CoreTrait::OptimalTemperatureK, -10.0);
    resident
        .trait_variance
        .core
        .set(CoreTrait::OptimalTemperatureK, 4.0);
    resident.trait_mean_offset.set(custom_key, 0.2);
    resident.trait_variance.set(custom_key, 0.01);
    resident.neutral_drift = NeutralDrift {
        locus_a: 1.0,
        locus_b: -2.0,
        locus_c: 0.0,
        locus_d: 4.0,
    };

    let mut migrant_off = TraitVector::zeroed(1);
    migrant_off.core.set(CoreTrait::OptimalTemperatureK, 20.0);
    migrant_off.set(custom_key, 0.6);

    let mut migrant_var = TraitVector::zeroed(1);
    migrant_var.core.set(CoreTrait::OptimalTemperatureK, 9.0);
    migrant_var.set(custom_key, 0.05);

    let migrant_drift = NeutralDrift {
        locus_a: 0.0,
        locus_b: 8.0,
        locus_c: 10.0,
        locus_d: 0.0,
    };

    resident.merge_gene_flow(
        PositiveF64::new(70.0),
        &migrant_off,
        &migrant_var,
        &migrant_drift,
    );

    // w1 = 0.3, w2 = 0.7
    assert!((resident.amount.value() - 100.0).abs() < 1e-12);
    let expected_ot_mean: f64 = 0.3 * (-10.0) + 0.7 * 20.0; // 11.0
    let expected_ot_var: f64 = 0.3 * (4.0 + (-10.0_f64 - expected_ot_mean).powi(2))
        + 0.7 * (9.0 + (20.0_f64 - expected_ot_mean).powi(2));
    assert!(
        (resident
            .trait_mean_offset
            .core
            .get(CoreTrait::OptimalTemperatureK)
            - expected_ot_mean)
            .abs()
            < 1e-12
    );
    assert!(
        (resident
            .trait_variance
            .core
            .get(CoreTrait::OptimalTemperatureK)
            - expected_ot_var)
            .abs()
            < 1e-12
    );

    let expected_c_mean: f64 = 0.3 * 0.2 + 0.7 * 0.6; // 0.48
    let expected_c_var: f64 = 0.3 * (0.01 + (0.2_f64 - expected_c_mean).powi(2))
        + 0.7 * (0.05 + (0.6_f64 - expected_c_mean).powi(2));
    assert!((resident.trait_mean_offset.get(custom_key) - expected_c_mean).abs() < 1e-12);
    assert!((resident.trait_variance.get(custom_key) - expected_c_var).abs() < 1e-12);

    assert!((resident.neutral_drift.locus_a - 0.3).abs() < 1e-12);
    assert!((resident.neutral_drift.locus_b - 5.0).abs() < 1e-12);
    assert!((resident.neutral_drift.locus_c - 7.0).abs() < 1e-12);
    assert!((resident.neutral_drift.locus_d - 1.2).abs() < 1e-12);
}

#[test]
fn selection_clamps_variance_and_drift_scales_inversely_with_population_size() {
    struct FlatFitness;
    impl EnvironmentInteraction for FlatFitness {
        fn evaluate_fitness(
            &self,
            _species: SpeciesId,
            _traits: &TraitVector,
            _population_amount: f64,
            _cell: &CellContext<'_>,
            out: &mut FitnessEval,
        ) {
            out.net_per_capita_growth = 0.0;
        }
    }

    // 1. Variance clamping under strong stabilizing selection.
    let mut custom_key = TraitKey::Custom(CustomTraitId(0));
    let mut world = WorldBuilder::new(2, 1)
        .temperature_and_light(288.0, 1.0)
        .register_trait(
            TraitDef {
                key: "res".into(),
                description: "Custom resistance".into(),
                default_value: 0.5,
                min_value: 0.0,
                max_value: 1.0,
                distance_scale: 1.0,
            },
            Some(&mut custom_key),
        )
        .seed_species_at(Species::new("sp", TraitVector::default()), 0, 0, 50.0)
        .build()
        .unwrap();

    // Inject extreme variances above ceiling and below floor before running ticks.
    {
        let pop = &mut world.cell_mut(0, 0).unwrap().populations[0].1;
        pop.trait_variance
            .core
            .set(CoreTrait::OptimalTemperatureK, 10_000.0);
        pop.trait_variance
            .core
            .set(CoreTrait::TemperatureToleranceK, 1e-12);
        pop.trait_variance.set(custom_key, 10.0);
    }

    let evo = EvolutionConfig {
        speciation_threshold: 100.0,
        disruptive_variance_threshold: 100.0,
        trait_jump_probability: 0.0,
        ..EvolutionConfig::standard()
    };
    let mut driver = bare_driver(evo);
    for t in 0..5 {
        driver.tick(&mut world, t);
    }

    let pop = &world.cell(0, 0).unwrap().populations[0].1;
    let ot_scale = world
        .trait_schema()
        .get_core(CoreTrait::OptimalTemperatureK)
        .distance_scale;
    let tt_scale = world
        .trait_schema()
        .get_core(CoreTrait::TemperatureToleranceK)
        .distance_scale;
    let ot_var = pop.trait_variance.core.get(CoreTrait::OptimalTemperatureK);
    let tt_var = pop
        .trait_variance
        .core
        .get(CoreTrait::TemperatureToleranceK);
    let c_var = pop.trait_variance.get(custom_key);

    assert!(
        (1e-6 * ot_scale * ot_scale - 1e-12..=0.55 * ot_scale * ot_scale + 1e-9).contains(&ot_var),
        "OptimalTemperatureK variance {ot_var} out of clamped bounds"
    );
    assert!(
        (1e-6 * tt_scale * tt_scale - 1e-12..=0.55 * tt_scale * tt_scale + 1e-9).contains(&tt_var),
        "TemperatureToleranceK variance {tt_var} out of clamped bounds"
    );
    assert!(
        (1e-6 - 1e-12..=0.55 + 1e-9).contains(&c_var),
        "custom trait variance {c_var} out of clamped bounds"
    );

    // 2. Genetic drift dispersion under flat fitness is strictly larger in small N than large N.
    let mut small_world = WorldBuilder::new(8, 8)
        .seed_species_everywhere(Species::new("small", TraitVector::default()), 4.0)
        .build()
        .unwrap();
    let mut large_world = WorldBuilder::new(8, 8)
        .seed_species_everywhere(Species::new("large", TraitVector::default()), 4000.0)
        .build()
        .unwrap();

    let drift_evo = EvolutionConfig {
        selection_rate: 0.0,
        drift_strength: 0.08,
        neutral_mutation_rate: 0.0,
        trait_jump_probability: 0.0,
        speciation_threshold: 100.0,
        disruptive_variance_threshold: 100.0,
        ..EvolutionConfig::standard()
    };

    let mut d_small = TickDriver::new(
        Box::new(FlatFitness),
        Box::new(NullSpeciesInteraction),
        Box::new(NullMigration),
        Box::new(SinkRecorder),
    )
    .with_physics_config(PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    })
    .with_evolution_config(drift_evo);
    let mut d_large = TickDriver::new(
        Box::new(FlatFitness),
        Box::new(NullSpeciesInteraction),
        Box::new(NullMigration),
        Box::new(SinkRecorder),
    )
    .with_physics_config(PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    })
    .with_evolution_config(drift_evo);

    for t in 0..20 {
        d_small.tick(&mut small_world, t);
        d_large.tick(&mut large_world, t);
    }

    let rms_drift = |w: &World| -> f64 {
        let sum_sq: f64 = w
            .cells()
            .iter()
            .map(|c| {
                let n = c.populations[0].1.neutral_drift;
                n.locus_a * n.locus_a
                    + n.locus_b * n.locus_b
                    + n.locus_c * n.locus_c
                    + n.locus_d * n.locus_d
            })
            .sum();
        (sum_sq / (w.cells().len() as f64 * 4.0)).sqrt()
    };

    let small_drift = rms_drift(&small_world);
    let large_drift = rms_drift(&large_world);
    assert!(
        small_drift > large_drift * 5.0,
        "small population drift ({small_drift}) must greatly exceed large population drift ({large_drift})"
    );
}

#[test]
fn phylogenetic_compatibility_regimes_and_newick_output() {
    let schema = TraitSchema::with_defaults();
    let mut tree = PhylogeneticTree::new();
    let sid = |raw: u64| SpeciesId { raw };

    let root_t = TraitVector::default();
    tree.register_root(sid(1), "anc".into(), 0, root_t.clone(), NeutralDrift::ZERO)
        .unwrap();

    // Close relative -> Hybridizable.
    let mut close_t = root_t.clone();
    close_t.core.set(CoreTrait::DefenseInvestment, 0.35);
    tree.register_branch(
        sid(2),
        "close".into(),
        sid(1),
        10,
        SpeciationCause::AllopatricDrift,
        close_t,
        NeutralDrift::ZERO,
    )
    .unwrap();

    // Moderately diverged relative -> HorizontalGeneTransfer.
    let mut hgt_t = root_t.clone();
    hgt_t.core.set(CoreTrait::PhototrophyEffort, 0.9);
    hgt_t.core.set(CoreTrait::DefenseInvestment, 0.8);
    hgt_t.core.set(CoreTrait::OptimalTemperatureK, 315.0);
    tree.register_branch(
        sid(3),
        "hgt_cousin".into(),
        sid(1),
        20,
        SpeciationCause::DisruptiveSelection,
        hgt_t,
        NeutralDrift {
            locus_a: 0.6,
            locus_b: 0.6,
            locus_c: 0.0,
            locus_d: 0.0,
        },
    )
    .unwrap();

    // Distantly diverged relative -> Isolated.
    let mut far_t = root_t;
    far_t.core.set(CoreTrait::PhototrophyEffort, 1.0);
    far_t.core.set(CoreTrait::LogBodyMass, 2.5);
    far_t.core.set(CoreTrait::DefenseInvestment, 1.0);
    far_t.core.set(CoreTrait::OptimalTemperatureK, 370.0);
    tree.register_branch(
        sid(4),
        "isolated".into(),
        sid(3),
        30,
        SpeciationCause::TraitJump,
        far_t,
        NeutralDrift {
            locus_a: 3.0,
            locus_b: -3.0,
            locus_c: 3.0,
            locus_d: -3.0,
        },
    )
    .unwrap();
    tree.mark_extinct(sid(2), 45);

    assert_eq!(
        tree.compatibility(sid(1), sid(1), 50, &schema, 0.50, 1.35),
        CompatibilityRegime::SameSpecies
    );
    assert_eq!(
        tree.compatibility(sid(1), sid(2), 50, &schema, 0.50, 1.35),
        CompatibilityRegime::Hybridizable
    );
    assert_eq!(
        tree.compatibility(sid(1), sid(3), 50, &schema, 0.50, 1.35),
        CompatibilityRegime::HorizontalGeneTransfer
    );
    assert_eq!(
        tree.compatibility(sid(1), sid(4), 50, &schema, 0.50, 1.35),
        CompatibilityRegime::Isolated
    );

    let newick = tree.to_newick(60, BranchLengthMode::ChronogramTicks);
    assert!(newick.ends_with(';'));
    assert_eq!(newick.matches('(').count(), newick.matches(')').count());
    assert!(newick.contains("anc:40"), "got {newick}");
    assert!(newick.contains("close:35"), "got {newick}");
    assert!(newick.contains("hgt_cousin:30"), "got {newick}");
    assert!(newick.contains("isolated:30"), "got {newick}");
}

#[test]
fn allopatric_speciation_does_not_bud_repeated_clones_from_same_deme() {
    let mut traits = TraitVector::default();
    traits.core.optimal_temperature_k = 285.0;
    let mut world = WorldBuilder::new(1, 1)
        .temperature_and_light(320.0, 1.0)
        .seed_species_at(Species::new("anc", traits), 0, 0, 50.0)
        .build()
        .unwrap();

    {
        let off = &mut world.cell_mut(0, 0).unwrap().populations[0]
            .1
            .trait_mean_offset;
        off.core.set(CoreTrait::OptimalTemperatureK, 25.0);
        off.core.set(CoreTrait::PhototrophyEffort, 0.8);
    }

    let evo = EvolutionConfig {
        speciation_threshold: 0.5,
        trait_jump_probability: 0.0,
        ..EvolutionConfig::standard()
    };
    let mut driver = bare_driver(evo);
    for t in 0..5 {
        driver.tick(&mut world, t);
    }

    // One diverged deme in 1 cell should fork once into a daughter species,
    // not repeatedly bud identical clones on ticks 1, 2, 3, 4.
    assert_eq!(
        world.phylogeny().len(),
        2,
        "same diverged deme budded {} lineages instead of 2: {:?}",
        world.phylogeny().len(),
        world
            .phylogeny()
            .nodes()
            .iter()
            .map(|n| (&n.name, n.spawn_tick, n.cause))
            .collect::<Vec<_>>()
    );
}

#[test]
fn spsa_gradient_estimator_shifts_optimal_temperature_and_species_interaction_selects_defense() {
    // 1. SPSA shifts optimal temperature toward ambient 305 K.
    let mut traits = TraitVector::default();
    traits.core.optimal_temperature_k = 280.0;
    traits.core.temperature_tolerance_k = 12.0;

    let mut world = WorldBuilder::new(1, 1)
        .temperature_and_light(305.0, 1.0)
        .seed_species_at(Species::new("spsa_sp", traits), 0, 0, 25.0)
        .build()
        .unwrap();

    let evo = EvolutionConfig {
        gradient_estimator: GradientEstimator::SpsaPerturbation,
        speciation_threshold: 50.0,
        disruptive_variance_threshold: 50.0,
        drift_strength: 0.0,
        trait_jump_probability: 0.0,
        ..EvolutionConfig::standard()
    };
    let mut driver = bare_driver(evo);
    for t in 0..80 {
        driver.tick(&mut world, t);
    }
    let (sp_id, pop) = &world.cell(0, 0).unwrap().populations[0];
    let sp = world.registry().get(*sp_id).unwrap();
    let eff_ot = sp.traits.core.optimal_temperature_k
        + pop
            .trait_mean_offset
            .core
            .get(CoreTrait::OptimalTemperatureK);
    assert!(
        eff_ot > 282.0,
        "SPSA should shift optimal temperature toward 305K, got {eff_ot}"
    );

    // 2. SpeciesInteraction::evaluate_focal_rate drives DefenseInvestment upward under predation.
    struct PredationDefenseInteraction;
    impl SpeciesInteraction for PredationDefenseInteraction {
        fn interact(
            &self,
            cell: &CellContext<'_>,
            out_effects: &mut Vec<SpeciesInteractionEffect>,
        ) {
            out_effects.clear();
            out_effects.resize(cell.populations.len(), SpeciesInteractionEffect::default());
        }

        fn evaluate_focal_rate(
            &self,
            _focal_idx: usize,
            focal_traits: &TraitVector,
            _cell: &CellContext<'_>,
        ) -> f64 {
            let def = focal_traits.core.defense_investment.clamp(0.0, 1.0);
            -0.25 * (1.0 - def)
        }
    }

    let mut prey_traits = TraitVector::default();
    prey_traits.core.defense_investment = 0.1;
    let mut prey_world = WorldBuilder::new(1, 1)
        .temperature_and_light(288.0, 1.0)
        .seed_species_at(Species::new("prey", prey_traits), 0, 0, 30.0)
        .build()
        .unwrap();

    let mut def_driver = TickDriver::new(
        Box::new(ThermalGradientSelection),
        Box::new(PredationDefenseInteraction),
        Box::new(NullMigration),
        Box::new(SinkRecorder),
    )
    .with_physics_config(PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    })
    .with_evolution_config(EvolutionConfig {
        include_species_interaction_gradient: true,
        speciation_threshold: 50.0,
        disruptive_variance_threshold: 50.0,
        drift_strength: 0.0,
        trait_jump_probability: 0.0,
        ..EvolutionConfig::standard()
    });

    for t in 0..40 {
        def_driver.tick(&mut prey_world, t);
    }
    let (pid, ppop) = &prey_world.cell(0, 0).unwrap().populations[0];
    let psp = prey_world.registry().get(*pid).unwrap();
    let eff_def = psp.traits.core.defense_investment
        + ppop
            .trait_mean_offset
            .core
            .get(CoreTrait::DefenseInvestment);
    assert!(
        eff_def > 0.12,
        "SpeciesInteraction focal gradient must select for higher DefenseInvestment, got {eff_def}"
    );
}

#[test]
fn spsa_and_central_fd_converge_to_analytical_gaussian_optimum() {
    let run_estimator = |estimator: GradientEstimator| -> f64 {
        let mut traits = TraitVector::default();
        traits.core.optimal_temperature_k = 290.0;
        traits.core.temperature_tolerance_k = 12.0;

        let mut world = WorldBuilder::new(1, 1)
            .temperature_and_light(305.0, 1.0)
            .seed_species_at(Species::new("opt", traits), 0, 0, 25.0)
            .build()
            .unwrap();

        // Keep standing variance healthy on optimal_temperature_k while avoiding drift/speciation noise.
        world.cell_mut(0, 0).unwrap().populations[0]
            .1
            .trait_variance
            .core
            .set(CoreTrait::OptimalTemperatureK, 9.0);

        let evo = EvolutionConfig {
            gradient_estimator: estimator,
            selection_rate: 0.45,
            mutation_variance_rate: 0.015,
            variance_erosion_rate: 0.005,
            drift_strength: 0.0,
            trait_jump_probability: 0.0,
            speciation_threshold: 100.0,
            disruptive_variance_threshold: 100.0,
            ..EvolutionConfig::standard()
        };
        let mut driver = bare_driver(evo);
        for t in 0..250 {
            driver.tick(&mut world, t);
        }
        let (sp_id, pop) = &world.cell(0, 0).unwrap().populations[0];
        let sp = world.registry().get(*sp_id).unwrap();
        sp.traits.core.optimal_temperature_k
            + pop
                .trait_mean_offset
                .core
                .get(CoreTrait::OptimalTemperatureK)
    };

    let fd_opt = run_estimator(GradientEstimator::CentralFiniteDiff);
    let spsa_opt = run_estimator(GradientEstimator::SpsaPerturbation);
    assert!(
        (fd_opt - 305.0).abs() < 0.5,
        "CentralFiniteDiff must converge to analytical optimum 305.0 K, got {fd_opt}"
    );
    assert!(
        (spsa_opt - 305.0).abs() < 1.5,
        "SpsaPerturbation must converge near analytical optimum 305.0 K, got {spsa_opt}"
    );
}

#[test]
fn hellinger_metric_axioms_nj_upgma_newick_rf_and_faith_pd() {
    let mut schema = TraitSchema::with_defaults();
    let custom_key = schema
        .register(TraitDef {
            key: "sal".into(),
            description: "Salinity".into(),
            default_value: 0.5,
            min_value: 0.0,
            max_value: 1.0,
            distance_scale: 1.0,
        })
        .unwrap();

    // Build 5 diverse trait distributions (varying means and variances, including custom trait).
    let make_dist = |ot: f64, pht: f64, lbm: f64, sal: f64, var_scale: f64| {
        let mut mean = schema.default_traits();
        mean.core.optimal_temperature_k = ot;
        mean.core.phototrophy_effort = pht;
        mean.core.log_body_mass = lbm;
        mean.set(custom_key, sal);

        let mut var = TraitVector::default_standing_variance(schema.custom_len());
        for t in CoreTrait::ALL {
            let cur = var.core.get(t);
            var.core.set(t, cur * var_scale);
        }
        var.set(custom_key, 0.02 * var_scale);
        (mean, var)
    };

    let dists = [
        make_dist(275.0, 0.1, -12.0, 0.1, 0.5),
        make_dist(290.0, 0.8, -11.0, 0.4, 1.0),
        make_dist(305.0, 0.4, -4.0, 0.7, 2.5),
        make_dist(320.0, 0.0, 1.0, 0.9, 4.0),
        make_dist(285.0, 0.6, -2.0, 0.2, 0.2),
    ];

    let d_h = |i: usize, j: usize| {
        distribution_distance(
            &dists[i].0,
            &dists[i].1,
            &dists[j].0,
            &dists[j].1,
            &schema,
            DistanceMetric::Hellinger,
        )
    };

    for i in 0..dists.len() {
        assert!(d_h(i, i).abs() < 1e-12, "reflexivity failed for {i}");
        for j in 0..dists.len() {
            let dij = d_h(i, j);
            let dji = d_h(j, i);
            assert!((0.0..=1.0).contains(&dij), "Hellinger out of [0, 1]: {dij}");
            assert!((dij - dji).abs() < 1e-12, "symmetry failed");
            if i != j {
                assert!(dij > 0.0, "indiscernibles failed");
            }
            for k in 0..dists.len() {
                let dik = d_h(i, k);
                let djk = d_h(j, k);
                assert!(
                    dik <= dij + djk + 1e-12,
                    "triangle inequality failed for ({i},{j},{k}): {dik} > {dij} + {djk}"
                );
            }
        }
    }

    // 2. Neighbor-Joining exact recovery on non-ultrametric 4-taxon additive tree.
    let labels = vec!["A".into(), "B".into(), "C".into(), "D".into()];
    let additive = DistanceMatrix::new(
        labels.clone(),
        vec![
            0.0, 3.0, 5.0, 6.0, //
            3.0, 0.0, 6.0, 7.0, //
            5.0, 6.0, 0.0, 5.0, //
            6.0, 7.0, 5.0, 0.0,
        ],
    )
    .unwrap();
    let nj = build_neighbor_joining(&additive).unwrap();
    let nj_coph = nj.cophenetic_distances();
    for i in 0..4 {
        for j in 0..4 {
            assert!((nj_coph.get(i, j) - additive.get(i, j)).abs() < 1e-9);
        }
    }
    assert!((cophenetic_correlation(&additive, &nj).unwrap() - 1.0).abs() < 1e-9);

    // 3. UPGMA ultrametric property: all leaves are equidistant from root.
    let ultrametric = DistanceMatrix::new(
        labels.clone(),
        vec![
            0.0, 2.0, 6.0, 6.0, //
            2.0, 0.0, 6.0, 6.0, //
            6.0, 6.0, 0.0, 4.0, //
            6.0, 6.0, 4.0, 0.0,
        ],
    )
    .unwrap();
    let upgma = build_upgma(&ultrametric).unwrap();
    let mut root_dists = Vec::new();
    for node in &upgma.nodes {
        if node.label.is_some() {
            let mut cur = node.index;
            let mut d = 0.0;
            while let Some(p) = upgma.nodes[cur].parent {
                let len = upgma.nodes[p]
                    .children
                    .iter()
                    .find(|&&(c, _)| c == cur)
                    .map_or(0.0, |&(_, l)| l);
                d += len;
                cur = p;
            }
            root_dists.push(d);
        }
    }
    assert_eq!(root_dists.len(), 4);
    for d in &root_dists {
        assert!(
            (d - root_dists[0]).abs() < 1e-9,
            "UPGMA tree must be ultrametric, root distances: {root_dists:?}"
        );
    }
    assert!((cophenetic_correlation(&ultrametric, &upgma).unwrap() - 1.0).abs() < 1e-9);

    // 4. Robinson-Foulds distinguishes matching vs swapped topologies, and Faith's PD is monotonic.
    let alt_mat = DistanceMatrix::new(
        labels,
        vec![
            0.0, 6.0, 2.0, 6.0, //
            6.0, 0.0, 6.0, 4.0, //
            2.0, 6.0, 0.0, 6.0, //
            6.0, 4.0, 6.0, 0.0,
        ],
    )
    .unwrap();
    let alt_upgma = build_upgma(&alt_mat).unwrap();
    assert_eq!(robinson_foulds_distance(&upgma, &upgma), Some(0.0));
    assert_eq!(robinson_foulds_distance(&upgma, &alt_upgma), Some(1.0));
    assert!(faith_pd(&upgma, &["A", "B", "C", "D"]) > faith_pd(&upgma, &["A", "B"]));

    // 5. Bifurcating Newick validity across all BranchLengthModes on PhylogeneticTree.
    let mut ptree = PhylogeneticTree::new();
    let sid = |raw: u64| SpeciesId { raw };
    let r_t = TraitVector::default();
    let mut c1_t = r_t.clone();
    c1_t.core.set(CoreTrait::PhototrophyEffort, 0.7);
    let mut c2_t = r_t.clone();
    c2_t.core.set(CoreTrait::ChemotrophyEffort, 0.8);
    ptree
        .register_root(sid(1), "root".into(), 0, r_t, NeutralDrift::ZERO)
        .unwrap();
    ptree
        .register_branch(
            sid(2),
            "c1".into(),
            sid(1),
            10,
            SpeciationCause::AllopatricDrift,
            c1_t,
            NeutralDrift {
                locus_a: 0.4,
                ..NeutralDrift::ZERO
            },
        )
        .unwrap();
    ptree
        .register_branch(
            sid(3),
            "c2".into(),
            sid(1),
            25,
            SpeciationCause::DisruptiveSelection,
            c2_t,
            NeutralDrift {
                locus_b: 0.5,
                ..NeutralDrift::ZERO
            },
        )
        .unwrap();
    ptree.set_split_divergence(sid(2), 0.35);
    ptree.set_split_divergence(sid(3), 0.40);

    for mode in [
        BranchLengthMode::ChronogramTicks,
        BranchLengthMode::PhenotypicPath,
        BranchLengthMode::NeutralDrift,
    ] {
        let newick = ptree.to_newick(50, mode);
        assert!(newick.starts_with('(') && newick.ends_with(';'));
        assert_eq!(newick.matches('(').count(), newick.matches(')').count());
        assert_eq!(newick.matches('(').count(), newick.matches(',').count());
        let ct = ptree.to_cluster_tree(50, mode, false).unwrap();
        assert_eq!(ct.leaf_count, 3);
        assert_eq!(robinson_foulds_distance(&ct, &ct), Some(0.0));
    }
}

#[test]
fn single_quarter_power_allometric_microevolution_scaling() {
    struct AllometricThermalSelection;
    impl EnvironmentInteraction for AllometricThermalSelection {
        fn evaluate_fitness(
            &self,
            _species: SpeciesId,
            traits: &TraitVector,
            _population_amount: f64,
            cell: &CellContext<'_>,
            out: &mut FitnessEval,
        ) {
            let m_rate = cell
                .params
                .allometry
                .mass_specific_rate(traits.core.log_body_mass, cell.env.temperature_k);
            let diff = (cell.env.temperature_k - traits.core.optimal_temperature_k) / 10.0;
            out.net_per_capita_growth = m_rate * (0.15 - 0.10 * diff * diff);
        }
    }

    let run_shift = |log_mass: f64| -> f64 {
        let mut traits = TraitVector::default();
        traits.core.log_body_mass = log_mass;
        traits.core.optimal_temperature_k = 280.0;

        let mut world = WorldBuilder::new(1, 1)
            .temperature_and_light(288.0, 1.0)
            .seed_species_at(Species::new("sp", traits), 0, 0, 25.0)
            .build()
            .unwrap();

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
            gradient_estimator: GradientEstimator::CentralFiniteDiff,
            ..EvolutionConfig::standard()
        };
        let mut driver = TickDriver::new(
            Box::new(AllometricThermalSelection),
            Box::new(NullSpeciesInteraction),
            Box::new(NullMigration),
            Box::new(SinkRecorder),
        )
        .with_physics_config(PlanetPhysicsConfig {
            enabled: false,
            ..PlanetPhysicsConfig::earth_like()
        })
        .with_evolution_config(evo);

        driver.tick(&mut world, 0);
        let (_, pop) = &world.cell(0, 0).unwrap().populations[0];
        pop.trait_mean_offset
            .core
            .get(CoreTrait::OptimalTemperatureK)
    };

    // M = 10^-12 kg => (M / M0)^-1/4 = 1.0; M = 10^-8 kg => (M / M0)^-1/4 = 0.1.
    // Single-power scaling yields a 10:1 shift ratio (vs. 100:1 under double M^-1/4).
    let shift_microbe = run_shift(-12.0);
    let shift_macro = run_shift(-8.0);
    let ratio = shift_microbe / shift_macro;
    assert!(
        shift_microbe > 0.0 && shift_macro > 0.0 && (9.5..=10.5).contains(&ratio),
        "expected single M^-1/4 scaling ratio ~10.0 (10^0 vs 10^-1), got ratio={ratio} (microbe={shift_microbe}, macro={shift_macro})"
    );
}

#[test]
fn custom_trait_curvature_adaptation_and_disruptive_speciation() {
    struct CustomCurvatureFitness {
        key: TraitKey,
        curvature_sign: f64,
    }
    impl EnvironmentInteraction for CustomCurvatureFitness {
        fn evaluate_fitness(
            &self,
            _species: SpeciesId,
            traits: &TraitVector,
            _population_amount: f64,
            _cell: &CellContext<'_>,
            out: &mut FitnessEval,
        ) {
            let v = traits.get(self.key);
            out.net_per_capita_growth = 0.05 + self.curvature_sign * 0.5 * v * v;
        }
    }

    // 1. Verify curvature adaptation on CustomTraitId under both CentralFiniteDiff and SPSA.
    for estimator in [
        GradientEstimator::CentralFiniteDiff,
        GradientEstimator::SpsaPerturbation,
    ] {
        let eval_var = |curvature_sign: f64| -> f64 {
            let mut key = TraitKey::Custom(CustomTraitId(0));
            let mut world = WorldBuilder::new(1, 1)
                .temperature_and_light(288.0, 1.0)
                .register_trait(
                    TraitDef {
                        key: "niche_axis".into(),
                        description: "Disruptive custom axis".into(),
                        default_value: 0.0,
                        min_value: -2.0,
                        max_value: 2.0,
                        distance_scale: 1.0,
                    },
                    Some(&mut key),
                )
                .seed_species_at(Species::new("sp", TraitVector::zeroed(1)), 0, 0, 30.0)
                .build()
                .unwrap();
            world.cell_mut(0, 0).unwrap().populations[0]
                .1
                .trait_variance
                .set(key, 0.20);

            let evo = EvolutionConfig {
                selection_rate: 0.0,
                mutation_variance_rate: 0.0,
                variance_erosion_rate: 0.20,
                drift_strength: 0.0,
                neutral_mutation_rate: 0.0,
                trait_jump_probability: 0.0,
                speciation_threshold: 100.0,
                disruptive_variance_threshold: 100.0,
                include_species_interaction_gradient: false,
                gradient_estimator: estimator,
                ..EvolutionConfig::standard()
            };
            let mut driver = TickDriver::new(
                Box::new(CustomCurvatureFitness {
                    key,
                    curvature_sign,
                }),
                Box::new(NullSpeciesInteraction),
                Box::new(NullMigration),
                Box::new(SinkRecorder),
            )
            .with_physics_config(PlanetPhysicsConfig {
                enabled: false,
                ..PlanetPhysicsConfig::earth_like()
            })
            .with_evolution_config(evo);

            for t in 0..5 {
                driver.tick(&mut world, t);
            }
            world.cell(0, 0).unwrap().populations[0]
                .1
                .trait_variance
                .get(key)
        };

        let var_stabilizing = eval_var(-1.0);
        let var_disruptive = eval_var(1.0);
        assert!(
            var_stabilizing < 0.20 && var_disruptive > 0.20,
            "{estimator:?}: stabilizing ({var_stabilizing}) must erode and disruptive ({var_disruptive}) must inflate custom-trait variance"
        );
    }

    // 2. Verify DisruptiveSelection triggers directly on CustomTraitId variance threshold.
    let mut custom_key = TraitKey::Custom(CustomTraitId(0));
    let mut world = WorldBuilder::new(1, 1)
        .temperature_and_light(288.0, 1.0)
        .register_trait(
            TraitDef {
                key: "niche_axis".into(),
                description: "Disruptive custom axis".into(),
                default_value: 0.0,
                min_value: -2.0,
                max_value: 2.0,
                distance_scale: 1.0,
            },
            Some(&mut custom_key),
        )
        .seed_species_at(Species::new("anc", TraitVector::zeroed(1)), 0, 0, 40.0)
        .build()
        .unwrap();
    let root_id = world.registry().iter().next().unwrap().0;
    {
        let pop = &mut world.cell_mut(0, 0).unwrap().populations[0].1;
        for t in CoreTrait::ALL {
            pop.trait_variance.core.set(t, 1e-6);
        }
        pop.trait_variance.set(custom_key, 0.42);
    }

    let evo = EvolutionConfig {
        selection_rate: 0.0,
        mutation_variance_rate: 0.0,
        variance_erosion_rate: 0.0,
        drift_strength: 0.0,
        neutral_mutation_rate: 0.0,
        trait_jump_probability: 0.0,
        centroid_recenter_rate: 0.0,
        speciation_threshold: 100.0,
        disruptive_variance_threshold: 0.35,
        include_species_interaction_gradient: false,
        ..EvolutionConfig::standard()
    };
    let mut driver = TickDriver::new(
        Box::new(CustomCurvatureFitness {
            key: custom_key,
            curvature_sign: 0.0,
        }),
        Box::new(NullSpeciesInteraction),
        Box::new(NullMigration),
        Box::new(SinkRecorder),
    )
    .with_physics_config(PlanetPhysicsConfig {
        enabled: false,
        ..PlanetPhysicsConfig::earth_like()
    })
    .with_evolution_config(evo);

    driver.tick(&mut world, 0);

    assert_eq!(
        world.registry().len(),
        2,
        "DisruptiveSelection on CustomTraitId must fork a daughter species"
    );
    let daughter_node = world
        .phylogeny()
        .nodes()
        .iter()
        .find(|n| n.id != root_id)
        .expect("daughter lineage recorded");
    assert_eq!(daughter_node.cause, SpeciationCause::DisruptiveSelection);
    let daughter_val = daughter_node.centroid_traits.get(custom_key);
    assert!(
        daughter_val > 0.3,
        "daughter centroid on CustomTraitId must split upward (+0.65 * sd), got {daughter_val}"
    );
    let cell_pops = &world.cell(0, 0).unwrap().populations;
    let (_, parent_pop) = cell_pops.iter().find(|(id, _)| *id == root_id).unwrap();
    let (_, child_pop) = cell_pops
        .iter()
        .find(|(id, _)| *id == daughter_node.id)
        .unwrap();
    assert!(
        parent_pop.trait_mean_offset.get(custom_key) < -0.15,
        "parent offset must shift downward (-0.35 * sd)"
    );
    assert!(
        parent_pop.trait_variance.get(custom_key) < 0.20
            && child_pop.trait_variance.get(custom_key) < 0.20,
        "post-split CustomTraitId variance must be reduced on both parent and daughter"
    );
}
