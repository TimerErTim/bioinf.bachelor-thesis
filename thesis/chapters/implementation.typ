#import "../figures/architecture_pipeline.typ": architecture-pipeline

= Rust Implementation

The framework is built as a Rust (Edition 2024) workspace. Rust provides
zero-cost abstractions without garbage collection, strict type safety for
invariants, and integrated testing and benchmarking tools. The workspace follows
a hexagonal (ports-and-adapters) architecture: the kernel (`pbma-core`) owns
all domain types, planetary environment physics, evolutionary mechanics, and
orchestration, while pluggable biological and ecological rules live in a
separate adapter crate (`pbma-sim`) and binary runners (`pbma-cli`, `pbma-gui`).

== Crate structure

The workspace consists of two library crates and two runnable binaries:

- `pbma-core`: the simulation kernel. It defines the domain types and enums
  (`CoreGas`, `GasKey`, `CoreTrait`, `TraitKey`, `Direction`,
  `CardinalDirection`, `UvShieldingLevel`, `CompatibilityRegime`,
  `SpeciationCause`), concrete state structs (`Atmosphere`, `CoreTraits`,
  `TraitVector`, `SurfaceCover`, `UnevennessHistogram`, `TerrainProfile`,
  `WindVector`, `AmbientPressure`, `UvState`, `MooreNeighbors`,
  `NeutralDrift`), the chunked double-buffered grid (`Grid`, `DoubleBuffer`),
  the generational `SpeciesRegistry` and `PhylogeneticTree`, the hardcoded
  planetary `env <-> env` physics step (`environment::step_environment`), the
  micro- and macroevolution engine (`evolution`), the fluent `WorldBuilder`, the
  `TickDriver`, normalized version-2 CBOR trace serialization (`snapshot`), and
  the pluggable port traits (`ports`).
- `pbma-sim`: concrete experimental adapters implementing the kernel ports:
  `BiochemicalEnvInteraction` (`EnvironmentInteraction`),
  `EcologicalSpeciesInteraction` (`SpeciesInteraction`), `BiomechanicsMigration`
  (`MigrationPolicy`), `EcologicalMetricsRecorder` and `VecRecorder`
  (`Recorder`), `SplitMixRng` (`Rng`), and preconfigured scenario builders
  (`early_earth_goe_world`, `rugged_radiation_world`).
- `runnables/pbma-cli` and `runnables/pbma-gui`: binaries that wire concrete
  adapters to `TickDriver` or inspect recorded traces. `pbma-cli` runs headless
  simulations and outputs CSV metrics and optional CBOR traces via
  `MultiRecorder`, while `pbma-gui` replays `pbma-core::snapshot` CBOR traces
  (`TRACE_FORMAT_VERSION = 2`) with zero simulation logic in the interface.

Dependencies point strictly inward (`pbma-sim -> pbma-core`, binaries on both).
Workspace-wide lints deny missing documentation (`missing_docs`) and `unsafe`
code (`unsafe_code`), and all library paths return typed `Result` errors via
`thiserror` without panicking.

== Domain model and extensibility

Instead of fixed-size primitive arrays indexed by raw integer constants, core
quantities use named struct fields and typed enums:

- *Atmosphere and terrain:* `Atmosphere` stores the seven core gases (`O2`,
  `CO2`, `CH4`, `H2O`, `O3`, `N2`, `H2`) directly as `PositiveF64` fields while
  spilling runtime-registered custom gases (`CustomGasId`) into a `Vec`. Each
  cell's `EnvState` also carries `organic_matter`, `temperature_k`, `light`,
  `UvState` (classified into `UvShieldingLevel`), `AmbientPressure` (`total_pa`,
  `air_density_kg_m3`, `scale_height_m`), `WindVector` (`east_ms`, `north_ms`),
  and a static `TerrainProfile` combining normalized `SurfaceCover` fractions
  (`deep_water`, `shallow_water`, `lowland`, `highland`, `alpine`),
  `UnevennessHistogram` slope classes (`flat`, `rolling`, `rugged`, `steep`),
  mean elevation, `shelter_cover`, and hydrothermal `H2`/`CO2` vent fluxes.
- *Traits and populations:* `CoreTraits` holds fifteen continuous physiological,
  metabolic, and biomechanical traits (`optimal_temperature_k`,
  `temperature_tolerance_k`, `uv_shielding`, `oxidative_defense`,
  `crowding_threshold`, `methanogenesis_effort`, `anoxygenic_phototrophy`,
  `oxygenic_phototrophy`, `fermentation_effort`, `aerobic_respiration`,
  `predation_effort`, `body_mass`, `integument_area`, `armor_investment`,
  `locomotor_power`), wrapped by `TraitVector` with optional custom slots
  (`CustomTraitId`). Rather than treating every individual of a species as
  identical, each cell stores a local `Population` distribution: biomass
  `amount`, local `trait_mean_offset`, standing `trait_variance`, and four
  `NeutralDrift` loci.

Downstream experiments can register extra gases (`GasRegistry::register`) and
traits (`TraitSchema::register`) through `WorldBuilder` at setup time without
modifying `pbma-core`.

== Planetary environment physics

Purely abiotic `env <-> env` dynamics are built directly into
`pbma-core::environment::step_environment` (configured by
`PlanetPhysicsConfig`). In each tick, a cell computes:

1. Orbital solar insolation (`light`, top-of-atmosphere `toa_uv_wm2`) from
  Keplerian orbital geometry (`orbital_state`, `cell_insolation`).
2. Mass-conserving gas transport across the eight `MooreNeighbors` (axis weight
  `1.0`, diagonal weight `1 / sqrt(2)`), combining pairwise concentration
  diffusion with symmetric face-centered upwind advection driven by the
  neighbor-averaged `WindVector`. Boundary edges mirror self-cells under
  `Clamped` and planetary poles so no gas mass crosses domain walls.
3. Hydrothermal `H2`/`CO2` vent injection, abiotic mineralization of
  `organic_matter`, and stoichiometric methane oxidation
  ($upright("CH")_4 + 2 upright("O")_2 -> upright("CO")_2 + 2 upright("H")_2 upright("O")$).
4. Chapman ozone photochemistry (`ozone_net_delta`) and Beer--Lambert surface UV
  attenuation (`surface_uv_fraction`), updating `UvState` and
  `UvShieldingLevel`.
5. Moore-weighted thermal diffusion and relaxation toward radiative greenhouse
  equilibrium (`radiative_equilibrium_temperature`) using a band-saturated
  logarithmic greenhouse optical depth where $upright("CH")_4$ is markedly more
  potent than $upright("CO")_2$ and $upright("H")_2 upright("O")$.
6. Hydrostatic gravity-scaled `AmbientPressure` ($P = m_"col" g$, ideal-gas
  `air_density_kg_m3`, `scale_height_m`) and updated `WindVector` from neighbor
  pressure gradients and latitude-dependent Coriolis deflection.

== Population evolution and phylogeny

Evolutionary mechanics are owned by `pbma-core` (`evolution` and `phylogeny`)
so experiments share consistent population genetics and lineage tracking:

- *Microevolution:* Within each cell, `step_cell_microevolution` evaluates
  finite-difference fitness gradients $partial W \/ partial z_k$ against the
  injected `EnvironmentInteraction` port. Local mean offsets update according to
  Lande's selection equation scaled by standing `trait_variance` and the
  allometric generation rate $M^(-0.25)$, combined with genetic drift
  proportional to $1 \/ sqrt(N)$, neutral locus drift, stabilizing/disruptive
  variance updates with mutational replenishment, and rare structural jump
  mutations.
- *Gene flow:* When `MigrationPolicy` moves biomass between cells,
  `Population::merge_gene_flow` combines resident and incoming demes via exact
  biomass-weighted Gaussian-mixture means and the law of total variance.
- *Macroevolution and phylogeny:* After the double-buffer swap,
  `step_macroevolution` scans cells in canonical row-major order. Demes whose
  functional and neutral divergence exceeds `speciation_threshold` transfer
  their diverged deme cleanly to a daughter `SpeciesId` (`AllopatricDrift`),
  while demes whose standing variance exceeds `disruptive_variance_threshold`
  split symmetrically into divergent daughter and parent sub-populations
  (`DisruptiveSelection`). Same-tick sibling divergences from the same parent
  cluster into one shared daughter species when within `0.45 * speciation_threshold`,
  and total active lineages are bounded by `max_live_species` (default `24`) to
  reflect ecological niche packing. Every branch records `SpeciationCause`,
  parent/child links, and centroid traits in `SpeciesRegistry` and
  `PhylogeneticTree`. Co-occurring microbial demes within
  `CompatibilityRegime::HorizontalGeneTransfer` or `Hybridizable` regimes can
  exchange metabolic/defense trait offsets via HGT. Extinct lineages are removed
  from `SpeciesRegistry` (making stale keys detectable) while their historical
  `LineageNode` records are retained with `extinct_tick` in `PhylogeneticTree`,
  enabling `patristic_distance`, `common_ancestor`, and Newick export.

== Tick pipeline and determinism

`TickDriver::tick` orchestrates six phases in fixed order against a
chunk-first `DoubleBuffer<Cell>` (`64x64` tiles):

1. Core `step_environment` (`front` $arrow.r$ `back`).
2. `EnvironmentInteraction::evaluate_fitness` and core microevolution (`front` $arrow.r$ `back`).
3. `SpeciesInteraction::interact` (`front` $arrow.r$ `back`).
4. `MigrationPolicy::fluxes` collected into pre-allocated per-chunk
  `ChunkScratch` buffers, then merged sequentially in canonical chunk order
  into `back` via `merge_gene_flow`.
5. Buffer swap (`back` $arrow.r$ `front`) and core `step_macroevolution`.
6. `Recorder::record` against the finalized immutable `&World`.

#figure(
  architecture-pipeline(),
  kind: image,
  caption: [Crate structure and six-phase tick pipeline separating core abiotic physics and evolutionary bookkeeping from pluggable ecological adapters.],
) <fig:architecture-pipeline>

All per-cell phases read only the frozen `front` snapshot and write to disjoint
chunk slices or pre-allocated `ChunkScratch` structs, eliminating per-tick heap
allocations after warm-up. Random numbers in `step_cell_microevolution` and
`step_macroevolution` derive deterministically from `(seed, tick, x, y, species)`
via a stack-allocated SplitMix64 generator (`CellRng`), guaranteeing
bit-identical results between sequential and `rayon` parallel execution.

== Pluggable adapters and anti-demon trade-offs

In `pbma-sim`, concrete adapters model ecological mechanisms without hardcoding
high-level species labels:

- `BiochemicalEnvInteraction` couples metabolic pathways (anaerobic
  $upright("O")_2$-inhibited methanogenesis and fermentation, saturating
  Michaelis--Menten anoxygenic and oxygenic water-splitting phototrophy, and
  aerobic respiration) to local substrates (`CO2`, `H2`, `H2O`, `O2`,
  `organic_matter`, `light`) and enforces five trade-offs to prevent
  unconstrained generalists ("Darwinian Demons"): superlinear proteome
  maintenance cost (`proteome_cost` with $gamma = 1.75$), Huey--Slatkin
  area-conserving thermal efficiency buffered by `integument_area` insulation,
  stoichiometric substrate caps with detritus return to `organic_matter`,
  intracellular ROS stress on oxygenic phototrophy requiring
  `oxidative_defense`, and allometric body-mass scaling ($M^(-0.25)$) with
  $upright("O")_2$-gated `locomotor_power`.
- `EcologicalSpeciesInteraction` models niche-overlap competition and
  allometric predation (governed by predator-prey mass ratio,
  `predation_effort`, `armor_investment`, `locomotor_power`, and terrain
  `shelter_cover`), recycling unassimilated prey biomass to `organic_matter`.
- `BiomechanicsMigration` drives dispersal from overcrowding and active
  locomotion across Moore directions, gated by `TerrainProfile::traversability()`
  and smoothly transitioning to terrain-bypassing, `WindVector`-coupled aerial
  dispersal as `aerodynamic_glide_factor` increases with
  `(integument_area * air_density) / (body_mass * gravity)`.

== Telemetry and verification

`MultiRecorder` fans out immutable `&World` snapshots across `rayon` threads to
multiple recorders wrapped in `SharedRecorder`, such as
`EcologicalMetricsRecorder` ($alpha$, $beta$ @src:whittaker-alpha-beta-diversity,
$gamma$, Shannon @src:shannon-1948, Gini--Simpson @src:simpson-1949, lineage
counts, wind/pressure/gas summaries) and `CborTraceRecorder`
(`TRACE_FORMAT_VERSION = 2`, @src:cbor-rfc8949). Unit and integration tests verify
gas mass conservation across all topologies under diffusion and wind advection,
exact Gaussian-mixture gene flow variance, anti-demon proteome and ROS valley
trade-offs, phylogenetic branching and pruning, and bit-identical traces across
sequential and `rayon` parallel runs.
