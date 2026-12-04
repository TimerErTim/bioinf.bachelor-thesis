//! Port traits: the pluggable hexagonal boundary of the kernel.

use crate::World;
use crate::grid::coords::{Direction, MooreNeighbors};
use crate::model::{
    CustomGasId, EnvState, GasKey, GasRegistry, GlobalParams, Insolation, Population, SpeciesId,
    TraitSchema, TraitVector,
};
use crate::phylogeny::PhylogeneticTree;
use crate::registry::SpeciesRegistry;

/// Read-only context handed to phases for one grid cell.
///
/// All views point into the frozen `front` snapshot of the previous tick;
/// `populations` is sorted in ascending [`SpeciesId`] order (determinism rule).
pub struct CellContext<'a> {
    /// Cell X coordinate.
    pub x: u32,
    /// Cell Y coordinate.
    pub y: u32,
    /// World width in cells.
    pub width: u32,
    /// World height in cells.
    pub height: u32,
    /// Current simulation tick index.
    pub tick: u64,
    /// Cell center latitude in radians (`+pi/2` north to `-pi/2` south).
    pub latitude_rad: f64,
    /// Cell center longitude in radians (`[0, 2*pi)`).
    pub longitude_rad: f64,
    /// Instantaneous top-of-atmosphere orbital insolation at this cell.
    pub insolation: Insolation,
    /// Environment state from the previous tick (frozen snapshot).
    pub env: &'a EnvState,
    /// Named Moore neighborhood views resolved under [`GlobalParams::topology`].
    pub neighbors: MooreNeighbors<'a, EnvState>,
    /// Total biomass summed across all species in each Moore neighbor cell.
    pub neighbor_biomass: MooreNeighbors<'a, f64>,
    /// Populations present in this cell, sorted ascending by [`SpeciesId::raw`].
    pub populations: &'a [(SpeciesId, Population)],
    /// Global planetary and orbital parameters, constant for the run.
    pub params: &'a GlobalParams,
    /// Registered atmospheric gases and physical properties.
    pub gases: &'a GasRegistry,
    /// Registered species trait dimensions.
    pub trait_schema: &'a TraitSchema,
    /// Live species table. Populations may reference stale (extinct) ids.
    pub registry: &'a SpeciesRegistry,
    /// Historical and active phylogenetic tree of lineages.
    pub phylogeny: &'a PhylogeneticTree,
}

impl CellContext<'_> {
    /// Resolves effective local mean traits (`species.traits + pop.trait_mean_offset`)
    /// into `out` without reallocating when capacities match.
    ///
    /// Returns `false` if `species` is stale/unknown.
    pub fn resolve_effective_traits(
        &self,
        species: SpeciesId,
        pop: &Population,
        out: &mut TraitVector,
    ) -> bool {
        let Ok(def) = self.registry.get(species) else {
            return false;
        };
        def.traits
            .add_offset_into(&pop.trait_mean_offset, self.trait_schema, out);
        true
    }
}

/// Stoichiometric gas and organic-matter exchange emitted by a population
/// into its local grid cell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetabolicFlux {
    /// Net $\mathrm{O_2}$ flux.
    pub o2_delta: f64,
    /// Net $\mathrm{CO_2}$ flux.
    pub co2_delta: f64,
    /// Net $\mathrm{CH_4}$ flux.
    pub ch4_delta: f64,
    /// Net $\mathrm{H_2O}$ flux.
    pub h2o_delta: f64,
    /// Net $\mathrm{O_3}$ flux.
    pub o3_delta: f64,
    /// Net $\mathrm{N_2}$ flux.
    pub n2_delta: f64,
    /// Net $\mathrm{H_2}$ flux.
    pub h2_delta: f64,
    /// Net organic detritus flux (positive = detritus deposition, negative = heterotrophic uptake).
    pub organic_matter_delta: f64,
    /// Fluxes for runtime-registered custom gases.
    pub custom_gas_deltas: Vec<(CustomGasId, f64)>,
}

impl MetabolicFlux {
    /// Resets all flux components to zero while preserving `custom_gas_deltas` capacity.
    pub fn clear(&mut self) {
        self.o2_delta = 0.0;
        self.co2_delta = 0.0;
        self.ch4_delta = 0.0;
        self.h2o_delta = 0.0;
        self.o3_delta = 0.0;
        self.n2_delta = 0.0;
        self.h2_delta = 0.0;
        self.organic_matter_delta = 0.0;
        self.custom_gas_deltas.clear();
    }

    /// Adds a signed flux delta to `key`.
    pub fn add_gas_delta(&mut self, key: GasKey, delta: f64) {
        match key {
            GasKey::Core(core) => match core {
                crate::model::CoreGas::O2 => self.o2_delta += delta,
                crate::model::CoreGas::CO2 => self.co2_delta += delta,
                crate::model::CoreGas::CH4 => self.ch4_delta += delta,
                crate::model::CoreGas::H2O => self.h2o_delta += delta,
                crate::model::CoreGas::O3 => self.o3_delta += delta,
                crate::model::CoreGas::N2 => self.n2_delta += delta,
                crate::model::CoreGas::H2 => self.h2_delta += delta,
            },
            GasKey::Custom(id) => {
                if let Some(entry) = self
                    .custom_gas_deltas
                    .iter_mut()
                    .find(|(cid, _)| *cid == id)
                {
                    entry.1 += delta;
                } else {
                    self.custom_gas_deltas.push((id, delta));
                }
            }
        }
    }

    /// Scales metabolic gas fluxes and organic-matter consumption (`< 0`) by `scale`,
    /// preserving positive detritus deposition (`> 0`) from basal turnover/mortality.
    pub fn scale_consumption(&mut self, scale: f64) {
        let s = scale.clamp(0.0, 1.0);
        self.o2_delta *= s;
        self.co2_delta *= s;
        self.ch4_delta *= s;
        self.h2o_delta *= s;
        self.o3_delta *= s;
        self.n2_delta *= s;
        self.h2_delta *= s;
        if self.organic_matter_delta < 0.0 {
            self.organic_matter_delta *= s;
        }
        for (_, delta) in &mut self.custom_gas_deltas {
            *delta *= s;
        }
    }

    /// Applies this metabolic flux to a back-buffer [`EnvState`], saturating at zero.
    pub fn apply_to(&self, env: &mut EnvState) {
        use crate::model::PositiveF64;
        if self.o2_delta != 0.0 {
            env.atmosphere.add_delta(GasKey::O2, self.o2_delta);
        }
        if self.co2_delta != 0.0 {
            env.atmosphere.add_delta(GasKey::CO2, self.co2_delta);
        }
        if self.ch4_delta != 0.0 {
            env.atmosphere.add_delta(GasKey::CH4, self.ch4_delta);
        }
        if self.h2o_delta != 0.0 {
            env.atmosphere.add_delta(GasKey::H2O, self.h2o_delta);
        }
        if self.o3_delta != 0.0 {
            env.atmosphere.add_delta(GasKey::O3, self.o3_delta);
        }
        if self.n2_delta != 0.0 {
            env.atmosphere.add_delta(GasKey::N2, self.n2_delta);
        }
        if self.h2_delta != 0.0 {
            env.atmosphere.add_delta(GasKey::H2, self.h2_delta);
        }
        if self.organic_matter_delta != 0.0 {
            env.organic_matter =
                PositiveF64::new(env.organic_matter.value() + self.organic_matter_delta);
        }
        for &(cid, delta) in &self.custom_gas_deltas {
            if delta != 0.0 {
                env.atmosphere.add_delta(GasKey::Custom(cid), delta);
            }
        }
    }
}

/// Result of evaluating `env <-> species` interaction for a population at one cell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FitnessEval {
    /// Net per-capita growth rate (1 / tick): births minus maintenance/stress deaths.
    pub net_per_capita_growth: f64,
    /// Total population metabolic gas and detritus exchange into the cell.
    pub metabolic_flux: MetabolicFlux,
}

impl FitnessEval {
    /// Resets values to zero while retaining heap capacity.
    pub fn clear(&mut self) {
        self.net_per_capita_growth = 0.0;
        self.metabolic_flux.clear();
    }
}

/// Pluggable `env <-> species` port defining organismal physiology, metabolism,
/// trade-offs, and fitness in a local [`CellContext`].
///
/// The kernel calls [`Self::evaluate_fitness`] both to advance population biomass
/// and metabolic fluxes, and with perturbed `traits` to estimate Lande/Fisher
/// selection gradients during microevolution.
pub trait EnvironmentInteraction: Send + Sync {
    /// Evaluates net per-capita growth fitness and total population metabolic
    /// fluxes for `species` expressing `traits` at `population_amount` inside `cell`.
    fn evaluate_fitness(
        &self,
        species: SpeciesId,
        traits: &TraitVector,
        population_amount: f64,
        cell: &CellContext<'_>,
        out: &mut FitnessEval,
    );
}

/// Per-species outcome of the `species <-> species` interaction phase in a cell.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpeciesInteractionEffect {
    /// Net biomass gain or loss from interspecific competition and predation.
    pub population_delta: f64,
    /// Unassimilated prey biomass returned to cell `organic_matter`.
    pub organic_matter_delta: f64,
}

/// Pluggable `species <-> species` port covering competition, predation,
/// symbiosis, or future Multi-Agent Reinforcement Learning (MARL) controllers.
pub trait SpeciesInteraction: Send + Sync {
    /// Computes interaction effects aligned with `cell.populations` into
    /// `out_effects` (cleared and populated with one entry per population).
    fn interact(&self, cell: &CellContext<'_>, out_effects: &mut Vec<SpeciesInteractionEffect>);

    /// Zero-allocation focal per-capita interaction fitness rate evaluated at
    /// hypothetical `focal_traits` for population index `focal_idx` inside `cell`.
    ///
    /// Used by microevolution (`step_cell_microevolution`) when
    /// `EvolutionConfig::include_species_interaction_gradient` is enabled so
    /// predation, defense, and interspecific competition exert direct selection
    /// gradients without breaking black-box port encapsulation.
    fn evaluate_focal_rate(
        &self,
        _focal_idx: usize,
        _focal_traits: &TraitVector,
        _cell: &CellContext<'_>,
    ) -> f64 {
        0.0
    }
}

/// A migration flux: individuals moving from one cell to a neighbor in [`Direction`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flux {
    /// Source cell X coordinate.
    pub from_x: u32,
    /// Source cell Y coordinate.
    pub from_y: u32,
    /// Moore movement direction.
    pub direction: Direction,
    /// Migrating species id.
    pub species: SpeciesId,
    /// Biomass / individual units moving.
    pub amount: f64,
}

/// Pluggable dispersal policy emitting outgoing [`Flux`]es per cell.
///
/// Fluxes are collected per chunk and applied in canonical order via exact
/// Gaussian-mixture gene flow (`Population::merge_gene_flow`).
pub trait MigrationPolicy: Send + Sync {
    /// Appends outgoing fluxes leaving `cell` in deterministic order.
    fn fluxes(&self, cell: &CellContext<'_>, out: &mut Vec<Flux>);
}

/// Deterministic, seedable random number generator port for external consumers.
pub trait Rng {
    /// Returns the next uniform float in `[0, 1)`.
    fn next_f64(&mut self) -> f64;

    /// Derives an independent child generator from a salt.
    fn child(&self, salt: u64) -> Box<dyn Rng>;
}

/// Consumer-defined metric recording and world observation port, called once at
/// the end of each tick.
pub trait Recorder {
    /// Called once per tick with the final [`World`] state after all phases.
    fn record(&mut self, tick: u64, world: &World);
}
