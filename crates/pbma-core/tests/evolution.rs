//! Kernel-level evolution integration: Lande/Fisher microevolution, Gaussian-mixture
//! gene flow, allopatric/disruptive speciation into PhylogeneticTree, and
//! extinction pruning preserving historical lineage records.

use pbma_core::model::{
    CoreTrait, CustomTraitId, NeutralDrift, Population, PositiveF64, Species, SpeciesId, TraitDef,
    TraitKey, TraitSchema, TraitVector,
};
use pbma_core::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, Flux, MigrationPolicy, Recorder,
    SpeciesInteraction, SpeciesInteractionEffect,
};
use pbma_core::{
    CompatibilityRegime, Direction, EvolutionConfig, PhylogeneticTree, PlanetPhysicsConfig,
    SpeciationCause, TickDriver, World, WorldBuilder,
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
        let crowd = population_amount / traits.core.crowding_threshold.max(1.0);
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

    let (_, pop) = &world.cell(0, 0).unwrap().populations[0];
    let shift = pop
        .trait_mean_offset
        .core
        .get(CoreTrait::OptimalTemperatureK);
    assert!(
        shift > 1.0,
        "expected warm selection to increase optimal temperature offset, got {shift}"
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
        .set(CoreTrait::OxygenicPhototrophy, 0.8);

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
    close_t.core.set(CoreTrait::UvShielding, 0.35);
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
    hgt_t.core.set(CoreTrait::OxygenicPhototrophy, 0.9);
    hgt_t.core.set(CoreTrait::OxidativeDefense, 0.8);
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
    far_t.core.set(CoreTrait::OxygenicPhototrophy, 1.0);
    far_t.core.set(CoreTrait::BodyMass, 250.0);
    far_t.core.set(CoreTrait::ArmorInvestment, 1.0);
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

    let newick = tree.to_newick(60);
    assert!(newick.ends_with(';'));
    assert_eq!(newick.matches('(').count(), newick.matches(')').count());
    assert!(newick.contains("anc:60"));
    assert!(newick.contains("close:35"));
    assert!(newick.contains("hgt_cousin:40"));
    assert!(newick.contains("isolated:30"));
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
        off.core.set(CoreTrait::OxygenicPhototrophy, 0.8);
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
