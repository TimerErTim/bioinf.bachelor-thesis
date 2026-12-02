//! Kernel-level evolution integration: Lande/Fisher microevolution, Gaussian-mixture
//! gene flow, allopatric/disruptive speciation into PhylogeneticTree, and
//! extinction pruning preserving historical lineage records.

use pbma_core::model::{CoreTrait, PositiveF64, Species, SpeciesId, TraitVector};
use pbma_core::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, Flux, MigrationPolicy, Recorder,
    SpeciesInteraction, SpeciesInteractionEffect,
};
use pbma_core::{Direction, EvolutionConfig, PlanetPhysicsConfig, TickDriver, World, WorldBuilder};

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
        .seed_species_at(Species::new("anc", traits), 0, 0, 25.0)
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
