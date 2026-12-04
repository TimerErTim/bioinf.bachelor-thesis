//! World state and double-buffered, chunk-parallel tick orchestration.

use rayon::prelude::*;

use crate::environment::{PlanetPhysicsConfig, step_environment};
use crate::evolution::{
    EvolutionConfig, MicroEvolutionScratch, step_cell_microevolution, step_macroevolution,
};
use crate::grid::coords::{Direction, MooreNeighbors, lat_lon_rad, resolve_direction};
use crate::grid::{DoubleBuffer, Grid};
use crate::model::{
    EnvState, GasRegistry, GlobalParams, NeutralDrift, OrbitalState, Population, PositiveF64,
    Species, SpeciesId, TraitSchema, TraitVector, cell_insolation, orbital_state,
};
use crate::phylogeny::PhylogeneticTree;
use crate::ports::{
    CellContext, EnvironmentInteraction, FitnessEval, Flux, MigrationPolicy, Recorder,
    SpeciesInteraction, SpeciesInteractionEffect,
};
use crate::registry::SpeciesRegistry;
use crate::{Error, Result};

/// One cell of the world: environment plus the local species demes present.
#[derive(Debug, Clone)]
pub struct Cell {
    /// Environment state of this cell.
    pub env: EnvState,
    /// Populations present, sorted ascending by [`SpeciesId::raw`].
    pub populations: Vec<(SpeciesId, Population)>,
}

impl Cell {
    /// Empty cell with the given environment.
    #[must_use]
    pub fn new(env: EnvState) -> Self {
        Self {
            env,
            populations: Vec::new(),
        }
    }
}

/// The world: a chunk-ordered double-buffered grid of cells plus registries
/// for species, phylogeny, gases, and trait dimensions.
pub struct World {
    cells: DoubleBuffer<Cell>,
    pub(crate) registry: SpeciesRegistry,
    pub(crate) phylogeny: PhylogeneticTree,
    pub(crate) gases: GasRegistry,
    pub(crate) trait_schema: TraitSchema,
    params: GlobalParams,
}

impl World {
    /// Creates a world filled with one initial environment state and default
    /// gas and trait registries.
    #[must_use]
    pub fn new(width: u32, height: u32, initial: EnvState, params: GlobalParams) -> Self {
        Self::with_registries(
            width,
            height,
            initial,
            params,
            GasRegistry::with_defaults(),
            TraitSchema::with_defaults(),
        )
    }

    /// Creates a world with custom gas and trait registries, ensuring every
    /// cell's custom gas storage matches `gases.custom_len()`.
    #[must_use]
    pub fn with_registries(
        width: u32,
        height: u32,
        mut initial: EnvState,
        params: GlobalParams,
        gases: GasRegistry,
        trait_schema: TraitSchema,
    ) -> Self {
        initial.atmosphere.resize_custom(gases.custom_len());
        let cells = DoubleBuffer::filled(width as usize, height as usize, Cell::new(initial));
        Self {
            cells,
            registry: SpeciesRegistry::new(),
            phylogeny: PhylogeneticTree::new(),
            gases,
            trait_schema,
            params,
        }
    }

    /// Width in cells.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.cells.front().width() as u32
    }

    /// Height in cells.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.cells.front().height() as u32
    }

    /// Global planetary and orbital parameters.
    #[must_use]
    pub const fn params(&self) -> &GlobalParams {
        &self.params
    }

    /// Registered atmospheric gases.
    #[must_use]
    pub const fn gases(&self) -> &GasRegistry {
        &self.gases
    }

    /// Registered species trait schema.
    #[must_use]
    pub const fn trait_schema(&self) -> &TraitSchema {
        &self.trait_schema
    }

    /// Live species registry.
    #[must_use]
    pub const fn registry(&self) -> &SpeciesRegistry {
        &self.registry
    }

    /// Mutable live species registry.
    pub fn registry_mut(&mut self) -> &mut SpeciesRegistry {
        &mut self.registry
    }

    /// Phylogenetic tree of all historical and live lineages.
    #[must_use]
    pub const fn phylogeny(&self) -> &PhylogeneticTree {
        &self.phylogeny
    }

    /// Mutable phylogenetic tree.
    pub fn phylogeny_mut(&mut self) -> &mut PhylogeneticTree {
        &mut self.phylogeny
    }

    /// Inserts a root seed species into both [`SpeciesRegistry`] and [`PhylogeneticTree`].
    ///
    /// # Errors
    /// Returns [`Error::DuplicateSpecies`] if the species name is already registered.
    pub fn register_root_species(&mut self, species: Species) -> Result<SpeciesId> {
        let name = species.name.clone();
        let traits = species.traits.clone();
        let spawn_tick = species.spawn_tick;
        let id = self.registry.insert(species)?;
        if let Err(err) =
            self.phylogeny
                .register_root(id, name, spawn_tick, traits, NeutralDrift::ZERO)
        {
            self.registry.remove(id);
            return Err(err);
        }
        Ok(id)
    }

    /// Front-buffer grid view (read-only).
    #[must_use]
    pub const fn grid(&self) -> &Grid<Cell> {
        self.cells.front()
    }

    /// Mutable access to the front-buffer grid for setup between ticks.
    pub fn grid_mut(&mut self) -> &mut Grid<Cell> {
        self.cells.front_mut()
    }

    /// Shared reference to one cell.
    ///
    /// # Errors
    /// [`Error::OutOfBounds`] when outside the grid.
    pub fn cell(&self, x: u32, y: u32) -> Result<&Cell> {
        self.cells
            .front()
            .get(x as usize, y as usize)
            .ok_or(Error::OutOfBounds {
                x,
                y,
                width: self.width(),
                height: self.height(),
            })
    }

    /// Mutable reference to one cell in the front buffer.
    ///
    /// # Errors
    /// [`Error::OutOfBounds`] when outside the grid.
    pub fn cell_mut(&mut self, x: u32, y: u32) -> Result<&mut Cell> {
        let width = self.width();
        let height = self.height();
        self.cells
            .front_mut()
            .get_mut(x as usize, y as usize)
            .ok_or(Error::OutOfBounds {
                x,
                y,
                width,
                height,
            })
    }

    /// All cells in chunk-first storage order (front buffer).
    #[must_use]
    pub const fn cells(&self) -> &[Cell] {
        self.cells.front().as_slice()
    }

    /// Mutable access to all cells in chunk-first storage order (front buffer).
    pub fn cells_mut(&mut self) -> &mut [Cell] {
        self.cells.front_mut().as_mut_slice()
    }
}

/// Pre-allocated per-deme evaluation slot reused across cells.
struct DemeEvalScratch {
    effective_traits: TraitVector,
    fitness_eval: FitnessEval,
    valid: bool,
}

impl DemeEvalScratch {
    fn new() -> Self {
        Self {
            effective_traits: TraitVector::default(),
            fitness_eval: FitnessEval::default(),
            valid: false,
        }
    }
}

/// Pre-allocated per-chunk scratch buffers keeping the tick hot loop allocation-free.
struct ChunkScratch {
    fluxes: Vec<Flux>,
    deme_evals: Vec<DemeEvalScratch>,
    custom_gas_demands: Vec<f64>,
    effects: Vec<SpeciesInteractionEffect>,
    micro: MicroEvolutionScratch,
}

impl ChunkScratch {
    fn new() -> Self {
        Self {
            fluxes: Vec::new(),
            deme_evals: Vec::new(),
            custom_gas_demands: Vec::new(),
            effects: Vec::new(),
            micro: MicroEvolutionScratch::new(),
        }
    }
}

/// Drives the tick loop across core planetary physics, pluggable biological
/// ports, canonical gene-flow migration, macroevolution, and recording.
pub struct TickDriver {
    env_interaction: Box<dyn EnvironmentInteraction>,
    species_interaction: Box<dyn SpeciesInteraction>,
    migration: Box<dyn MigrationPolicy>,
    recorder: Box<dyn Recorder>,
    physics_config: PlanetPhysicsConfig,
    evolution_config: EvolutionConfig,
    chunk_scratches: Vec<ChunkScratch>,
    migrant_scratch: Population,
    parallel: bool,
}

impl TickDriver {
    /// Assembles a driver from pluggable interaction/migration/recorder ports
    /// with Earth-like core physics, standard evolution, and `rayon` chunk
    /// parallelism enabled.
    #[must_use]
    pub fn new(
        env_interaction: Box<dyn EnvironmentInteraction>,
        species_interaction: Box<dyn SpeciesInteraction>,
        migration: Box<dyn MigrationPolicy>,
        recorder: Box<dyn Recorder>,
    ) -> Self {
        Self {
            env_interaction,
            species_interaction,
            migration,
            recorder,
            physics_config: PlanetPhysicsConfig::earth_like(),
            evolution_config: EvolutionConfig::standard(),
            chunk_scratches: Vec::new(),
            migrant_scratch: Population::new(PositiveF64::ZERO, 0),
            parallel: true,
        }
    }

    /// Configures core planetary `env <-> env` physics.
    #[must_use]
    pub fn with_physics_config(mut self, config: PlanetPhysicsConfig) -> Self {
        self.physics_config = config;
        self
    }

    /// Mutably sets core planetary `env <-> env` physics.
    pub fn set_physics_config(&mut self, config: PlanetPhysicsConfig) -> &mut Self {
        self.physics_config = config;
        self
    }

    /// Configures core microevolution & macroevolution.
    #[must_use]
    pub fn with_evolution_config(mut self, config: EvolutionConfig) -> Self {
        self.evolution_config = config;
        self
    }

    /// Mutably sets core microevolution & macroevolution.
    pub fn set_evolution_config(&mut self, config: EvolutionConfig) -> &mut Self {
        self.evolution_config = config;
        self
    }

    /// Enables or disables `rayon` chunk parallelism (deterministic in both modes).
    pub fn set_parallel(&mut self, parallel: bool) -> &mut Self {
        self.parallel = parallel;
        self
    }

    /// Builder-style toggle for `rayon` chunk parallelism.
    #[must_use]
    pub fn with_parallel(mut self, parallel: bool) -> Self {
        self.parallel = parallel;
        self
    }

    /// Immutable reference to the `env <-> species` interaction adapter.
    #[must_use]
    pub fn env_interaction(&self) -> &dyn EnvironmentInteraction {
        &*self.env_interaction
    }

    /// Mutable reference to the `env <-> species` interaction adapter for between-tick updates.
    pub fn env_interaction_mut(&mut self) -> &mut dyn EnvironmentInteraction {
        &mut *self.env_interaction
    }

    /// Immutable reference to the `species <-> species` interaction adapter.
    #[must_use]
    pub fn species_interaction(&self) -> &dyn SpeciesInteraction {
        &*self.species_interaction
    }

    /// Mutable reference to the `species <-> species` interaction adapter for between-tick updates.
    pub fn species_interaction_mut(&mut self) -> &mut dyn SpeciesInteraction {
        &mut *self.species_interaction
    }

    /// Immutable reference to the migration policy adapter.
    #[must_use]
    pub fn migration(&self) -> &dyn MigrationPolicy {
        &*self.migration
    }

    /// Mutable reference to the migration policy adapter for between-tick updates.
    pub fn migration_mut(&mut self) -> &mut dyn MigrationPolicy {
        &mut *self.migration
    }

    /// Runs one complete simulation tick against `world`:
    ///
    /// 1. Core planetary `env <-> env` physics (`environment::step_environment`).
    /// 2. `EnvironmentInteraction` (`env <-> species` fitness & metabolic flux)
    ///    and core Lande/Fisher microevolution into the back buffer.
    /// 3. `SpeciesInteraction` (`species <-> species` competition/predation/MARL).
    /// 4. `MigrationPolicy` flux collection and canonical Gaussian-mixture gene flow.
    /// 5. Double-buffer swap and core macroevolution (speciation, HGT, extinction).
    /// 6. Consumer-defined `Recorder` telemetry.
    pub fn tick(&mut self, world: &mut World, tick: u64) {
        let width = world.width();
        let height = world.height();
        if width == 0 || height == 0 {
            self.recorder.record(tick, world);
            return;
        }

        let orbital = orbital_state(tick, world.params());
        let (ccx, ccy) = world.cells.front().chunk_counts();
        let num_chunks = ccx * ccy;
        if self.chunk_scratches.len() != num_chunks {
            self.chunk_scratches
                .resize_with(num_chunks, ChunkScratch::new);
        }
        for scratch in &mut self.chunk_scratches {
            scratch.fluxes.clear();
        }

        let params = &world.params;
        let gases = &world.gases;
        let trait_schema = &world.trait_schema;
        let registry = &world.registry;
        let phylogeny = &world.phylogeny;
        let physics_config = &self.physics_config;
        let evolution_config = &self.evolution_config;
        let env_interaction = &*self.env_interaction;
        let species_interaction = &*self.species_interaction;
        let migration = &*self.migration;

        let (front, back) = world.cells.split_mut();
        let chunk_size = crate::grid::storage::DEFAULT_CHUNK_SIZE;
        let w_usize = width as usize;
        let h_usize = height as usize;

        if self.parallel {
            let scratches = &mut self.chunk_scratches;
            back.as_mut_slice()
                .par_chunks_mut(chunk_size * w_usize)
                .zip(scratches.par_chunks_mut(ccx))
                .enumerate()
                .for_each(|(cy, (row_cells, row_scratches))| {
                    let y0 = cy * chunk_size;
                    let chunk_h = (h_usize - y0).min(chunk_size);
                    row_cells
                        .par_chunks_mut(chunk_size * chunk_h)
                        .zip(row_scratches.par_iter_mut())
                        .enumerate()
                        .for_each(|(cx, (chunk_cells, chunk_scratch))| {
                            let x0 = cx * chunk_size;
                            let chunk_w = (w_usize - x0).min(chunk_size);
                            process_chunk(
                                x0,
                                y0,
                                chunk_w,
                                chunk_h,
                                width,
                                height,
                                tick,
                                &orbital,
                                front,
                                chunk_cells,
                                chunk_scratch,
                                params,
                                gases,
                                trait_schema,
                                registry,
                                phylogeny,
                                physics_config,
                                evolution_config,
                                env_interaction,
                                species_interaction,
                                migration,
                            );
                        });
                });
        } else {
            for (cy, (row_cells, row_scratches)) in back
                .as_mut_slice()
                .chunks_mut(chunk_size * w_usize)
                .zip(self.chunk_scratches.chunks_mut(ccx))
                .enumerate()
            {
                let y0 = cy * chunk_size;
                let chunk_h = (h_usize - y0).min(chunk_size);
                for (cx, (chunk_cells, chunk_scratch)) in row_cells
                    .chunks_mut(chunk_size * chunk_h)
                    .zip(row_scratches.iter_mut())
                    .enumerate()
                {
                    let x0 = cx * chunk_size;
                    let chunk_w = (w_usize - x0).min(chunk_size);
                    process_chunk(
                        x0,
                        y0,
                        chunk_w,
                        chunk_h,
                        width,
                        height,
                        tick,
                        &orbital,
                        front,
                        chunk_cells,
                        chunk_scratch,
                        params,
                        gases,
                        trait_schema,
                        registry,
                        phylogeny,
                        physics_config,
                        evolution_config,
                        env_interaction,
                        species_interaction,
                        migration,
                    );
                }
            }
        }

        // Phase 4b: apply migration fluxes in canonical chunk order with exact
        // Gaussian-mixture gene flow (bit-identical across thread counts).
        let topology = world.params.topology;
        let custom_trait_count = world.trait_schema.custom_len();
        let back_mut = world.cells.back_mut();

        for chunk_scratch in &self.chunk_scratches {
            for flux in &chunk_scratch.fluxes {
                let (tx, ty) = resolve_direction(
                    flux.from_x as usize,
                    flux.from_y as usize,
                    flux.direction,
                    width as usize,
                    height as usize,
                    topology,
                );
                if tx == flux.from_x as usize && ty == flux.from_y as usize {
                    continue;
                }
                if flux.amount <= 0.0 {
                    continue;
                }

                let Some(source) = back_mut.get_mut(flux.from_x as usize, flux.from_y as usize)
                else {
                    continue;
                };
                let Some(src_entry) = source
                    .populations
                    .iter_mut()
                    .find(|(pid, _)| pid.raw == flux.species.raw)
                else {
                    continue;
                };
                let avail = src_entry.1.amount.value();
                let actual_moved = flux.amount.min(avail);
                if actual_moved <= 0.0 {
                    continue;
                }
                let moved = PositiveF64::new(actual_moved);
                src_entry.1.amount = src_entry.1.amount.saturating_sub(moved);
                self.migrant_scratch.copy_from(&src_entry.1);

                if let Some(target) = back_mut.get_mut(tx, ty) {
                    match target
                        .populations
                        .iter_mut()
                        .find(|(pid, _)| pid.raw == flux.species.raw)
                    {
                        Some(entry) => {
                            entry.1.merge_gene_flow(
                                moved,
                                &self.migrant_scratch.trait_mean_offset,
                                &self.migrant_scratch.trait_variance,
                                &self.migrant_scratch.neutral_drift,
                            );
                        }
                        None => {
                            let mut pop = Population::new(PositiveF64::ZERO, custom_trait_count);
                            pop.merge_gene_flow(
                                moved,
                                &self.migrant_scratch.trait_mean_offset,
                                &self.migrant_scratch.trait_variance,
                                &self.migrant_scratch.neutral_drift,
                            );
                            target.populations.push((flux.species, pop));
                            target.populations.sort_by_key(|(id, _)| id.raw);
                        }
                    }
                }
            }
        }

        // Clean extinct / sub-floor local demes and publish back -> front.
        let floor = self.evolution_config.extinction_floor.max(0.0);
        for cell in back_mut.as_mut_slice() {
            cell.populations
                .retain(|(_, p)| p.amount.value() > 0.0 && p.amount.value() >= floor);
        }
        world.cells.swap();

        // Phase 5: macroevolution (speciation, microbial HGT, extinction pruning).
        step_macroevolution(tick, world, &self.evolution_config);

        // Phase 6: record consumer-defined telemetry.
        self.recorder.record(tick, world);
    }
}

#[allow(clippy::too_many_arguments)]
fn process_chunk(
    x0: usize,
    y0: usize,
    chunk_w: usize,
    chunk_h: usize,
    width: u32,
    height: u32,
    tick: u64,
    orbital: &OrbitalState,
    front: &Grid<Cell>,
    back_chunk: &mut [Cell],
    scratch: &mut ChunkScratch,
    params: &GlobalParams,
    gases: &GasRegistry,
    trait_schema: &TraitSchema,
    registry: &SpeciesRegistry,
    phylogeny: &PhylogeneticTree,
    physics_config: &PlanetPhysicsConfig,
    evolution_config: &EvolutionConfig,
    env_interaction: &dyn EnvironmentInteraction,
    species_interaction: &dyn SpeciesInteraction,
    migration: &dyn MigrationPolicy,
) {
    let w_usize = width as usize;
    let h_usize = height as usize;
    let topology = params.topology;

    for ry in 0..chunk_h {
        let y = (y0 + ry) as u32;
        let (lat, _) = lat_lon_rad(0, y, width, height);
        for rx in 0..chunk_w {
            let x = (x0 + rx) as u32;
            let Some(front_cell) = front.get(x as usize, y as usize) else {
                continue;
            };
            let back_cell = &mut back_chunk[ry * chunk_w + rx];

            let (_, lon) = lat_lon_rad(x, y, width, height);
            let insolation = cell_insolation(lat, lon, orbital, params);
            let neighbors =
                resolve_neighbors(front, x as usize, y as usize, w_usize, h_usize, topology);
            let mut nb_biomass = [0.0_f64; 8];
            for (di, dir) in Direction::ALL.into_iter().enumerate() {
                let (nx, ny) =
                    resolve_direction(x as usize, y as usize, dir, w_usize, h_usize, topology);
                if let Some(nc) = front.get(nx, ny) {
                    nb_biomass[di] = nc.populations.iter().map(|(_, p)| p.amount.value()).sum();
                }
            }
            let neighbor_biomass = MooreNeighbors {
                north: &nb_biomass[0],
                north_east: &nb_biomass[1],
                east: &nb_biomass[2],
                south_east: &nb_biomass[3],
                south: &nb_biomass[4],
                south_west: &nb_biomass[5],
                west: &nb_biomass[6],
                north_west: &nb_biomass[7],
            };

            let ctx = CellContext {
                x,
                y,
                width,
                height,
                tick,
                latitude_rad: lat,
                longitude_rad: lon,
                insolation,
                env: &front_cell.env,
                neighbors,
                neighbor_biomass,
                populations: &front_cell.populations,
                params,
                gases,
                trait_schema,
                registry,
                phylogeny,
            };

            // Phase 1: hardcoded core planetary env <-> env physics step.
            step_environment(&ctx, physics_config, &mut back_cell.env);

            // Sync population buffer slots without heap reallocation when sizes match.
            sync_populations(&mut back_cell.populations, &front_cell.populations);

            // Phase 2a: evaluate all local species' baseline FitnessEval + MetabolicFlux
            // into pre-allocated ChunkScratch buffers and sum substrate demands.
            let n_pops = front_cell.populations.len();
            if scratch.deme_evals.len() < n_pops {
                scratch.deme_evals.resize_with(n_pops, DemeEvalScratch::new);
            }
            let custom_gas_len = gases.custom_len();
            if scratch.custom_gas_demands.len() != custom_gas_len {
                scratch.custom_gas_demands.resize(custom_gas_len, 0.0);
            }
            scratch.custom_gas_demands.fill(0.0);

            let mut demand_core = [0.0_f64; 7];
            let mut demand_om = 0.0_f64;

            for (idx, (species_id, front_pop)) in front_cell.populations.iter().enumerate() {
                let slot = &mut scratch.deme_evals[idx];
                let Ok(species_def) = registry.get(*species_id) else {
                    slot.valid = false;
                    back_cell.populations[idx].1.amount = PositiveF64::ZERO;
                    continue;
                };
                slot.valid = true;
                species_def.traits.add_offset_into(
                    &front_pop.trait_mean_offset,
                    trait_schema,
                    &mut slot.effective_traits,
                );
                let amount = front_pop.amount.value();
                slot.fitness_eval.clear();
                env_interaction.evaluate_fitness(
                    *species_id,
                    &slot.effective_traits,
                    amount,
                    &ctx,
                    &mut slot.fitness_eval,
                );

                let flux = &slot.fitness_eval.metabolic_flux;
                demand_core[0] += (-flux.o2_delta).max(0.0);
                demand_core[1] += (-flux.co2_delta).max(0.0);
                demand_core[2] += (-flux.ch4_delta).max(0.0);
                demand_core[3] += (-flux.h2o_delta).max(0.0);
                demand_core[4] += (-flux.o3_delta).max(0.0);
                demand_core[5] += (-flux.n2_delta).max(0.0);
                demand_core[6] += (-flux.h2_delta).max(0.0);
                demand_om += (-flux.organic_matter_delta).max(0.0);
                for &(cid, delta) in &flux.custom_gas_deltas {
                    if delta < 0.0 && cid.index() < custom_gas_len {
                        scratch.custom_gas_demands[cid.index()] += -delta;
                    }
                }
            }

            // Compute proportional substrate availability ratios against frozen front state.
            let ratio_for = |avail: f64, demand: f64| -> f64 {
                if demand > avail && demand > 0.0 {
                    (avail / demand).clamp(0.0, 1.0)
                } else {
                    1.0
                }
            };
            let ratios_core = [
                ratio_for(front_cell.env.atmosphere.o2.value(), demand_core[0]),
                ratio_for(front_cell.env.atmosphere.co2.value(), demand_core[1]),
                ratio_for(front_cell.env.atmosphere.ch4.value(), demand_core[2]),
                ratio_for(front_cell.env.atmosphere.h2o.value(), demand_core[3]),
                ratio_for(front_cell.env.atmosphere.o3.value(), demand_core[4]),
                ratio_for(front_cell.env.atmosphere.n2.value(), demand_core[5]),
                ratio_for(front_cell.env.atmosphere.h2.value(), demand_core[6]),
            ];
            let ratio_om = ratio_for(front_cell.env.organic_matter.value(), demand_om);

            // Phase 2b: apply scaled fluxes, clamped exponential population integration,
            // extinction floor pruning, and stride-gated microevolution.
            let dt_eco = evolution_config.dt_eco.max(0.0);
            let floor = evolution_config.extinction_floor.max(0.0);
            let run_micro = evolution_config.enabled
                && tick.is_multiple_of(evolution_config.microevolution_stride.max(1));

            for (idx, (species_id, front_pop)) in front_cell.populations.iter().enumerate() {
                let slot = &mut scratch.deme_evals[idx];
                if !slot.valid {
                    continue;
                }
                let Ok(species_def) = registry.get(*species_id) else {
                    continue;
                };

                let mut scale_i = 1.0_f64;
                {
                    let flux = &slot.fitness_eval.metabolic_flux;
                    if flux.o2_delta < 0.0 {
                        scale_i = scale_i.min(ratios_core[0]);
                    }
                    if flux.co2_delta < 0.0 {
                        scale_i = scale_i.min(ratios_core[1]);
                    }
                    if flux.ch4_delta < 0.0 {
                        scale_i = scale_i.min(ratios_core[2]);
                    }
                    if flux.h2o_delta < 0.0 {
                        scale_i = scale_i.min(ratios_core[3]);
                    }
                    if flux.o3_delta < 0.0 {
                        scale_i = scale_i.min(ratios_core[4]);
                    }
                    if flux.n2_delta < 0.0 {
                        scale_i = scale_i.min(ratios_core[5]);
                    }
                    if flux.h2_delta < 0.0 {
                        scale_i = scale_i.min(ratios_core[6]);
                    }
                    if flux.organic_matter_delta < 0.0 {
                        scale_i = scale_i.min(ratio_om);
                    }
                    for &(cid, delta) in &flux.custom_gas_deltas {
                        if delta < 0.0 && cid.index() < custom_gas_len {
                            let avail = front_cell
                                .env
                                .atmosphere
                                .get(crate::GasKey::Custom(cid))
                                .value();
                            let r = ratio_for(avail, scratch.custom_gas_demands[cid.index()]);
                            scale_i = scale_i.min(r);
                        }
                    }
                }

                if scale_i < 1.0 {
                    slot.fitness_eval.metabolic_flux.scale_consumption(scale_i);
                }

                let amount = front_pop.amount.value();
                let raw_r = slot.fitness_eval.net_per_capita_growth;
                let r_scaled = if raw_r > 0.0 { raw_r * scale_i } else { raw_r };
                let new_amount = amount * (r_scaled * dt_eco).clamp(-2.5, 1.5).exp();
                back_cell.populations[idx].1.amount = if new_amount < floor {
                    PositiveF64::ZERO
                } else {
                    PositiveF64::new(new_amount)
                };
                slot.fitness_eval
                    .metabolic_flux
                    .apply_to(&mut back_cell.env);

                if run_micro && amount > 0.0 {
                    let baseline_fitness = raw_r
                        + if evolution_config.include_species_interaction_gradient {
                            species_interaction.evaluate_focal_rate(
                                idx,
                                &slot.effective_traits,
                                &ctx,
                            )
                        } else {
                            0.0
                        };
                    step_cell_microevolution(
                        *species_id,
                        idx,
                        &species_def.traits,
                        front_pop,
                        &slot.effective_traits,
                        baseline_fitness,
                        &ctx,
                        env_interaction,
                        species_interaction,
                        evolution_config,
                        &mut scratch.micro,
                        &mut back_cell.populations[idx].1,
                    );
                }
            }

            // Phase 3: pluggable species <-> species interaction.
            scratch.effects.clear();
            species_interaction.interact(&ctx, &mut scratch.effects);
            for (idx, effect) in scratch.effects.iter().enumerate() {
                if idx < back_cell.populations.len() {
                    let cur = back_cell.populations[idx].1.amount.value();
                    let next = cur + effect.population_delta;
                    back_cell.populations[idx].1.amount = if next < floor {
                        PositiveF64::ZERO
                    } else {
                        PositiveF64::new(next)
                    };
                }
                if effect.organic_matter_delta != 0.0 {
                    back_cell.env.organic_matter = PositiveF64::new(
                        back_cell.env.organic_matter.value() + effect.organic_matter_delta,
                    );
                }
            }

            back_cell
                .populations
                .retain(|(_, p)| p.amount.value() > 0.0 && p.amount.value() >= floor);

            // Phase 4a: emit migration fluxes from frozen snapshot.
            migration.fluxes(&ctx, &mut scratch.fluxes);
        }
    }
}

fn sync_populations(dst: &mut Vec<(SpeciesId, Population)>, src: &[(SpeciesId, Population)]) {
    let common = dst.len().min(src.len());
    for i in 0..common {
        dst[i].0 = src[i].0;
        dst[i].1.copy_from(&src[i].1);
    }
    if dst.len() > src.len() {
        dst.truncate(src.len());
    } else {
        for item in &src[common..] {
            dst.push(item.clone());
        }
    }
}

#[inline]
fn resolve_neighbors(
    grid: &Grid<Cell>,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    topology: crate::grid::coords::Topology,
) -> MooreNeighbors<'_, EnvState> {
    MooreNeighbors::from_fn(|dir: Direction| {
        let (nx, ny) = resolve_direction(x, y, dir, width, height, topology);
        // SAFETY invariant: resolve_direction always returns in-bounds coordinates
        // when width > 0 and height > 0; fallback to (x, y) avoids any panic.
        &grid
            .get(nx, ny)
            .or_else(|| grid.get(x, y))
            .unwrap_or(&grid.as_slice()[0])
            .env
    })
}
