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
  `TickDriver`, strided version-3 CBOR trace serialization (`snapshot`), and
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
  (`TRACE_FORMAT_VERSION = 3`) with zero simulation logic in the interface.

An earlier standalone prototype crate (`crates/pbma-laya`) is explicitly
excluded from the workspace `Cargo.toml` (`exclude = ["crates/pbma-laya"]`)
because its fixed, non-evolutionary world model sits outside the thesis
framework.

Dependencies point strictly inward (`pbma-sim -> pbma-core`, binaries on both).
Workspace-wide lints deny missing documentation (`missing_docs`) and `unsafe`
code (`unsafe_code`), and all library paths return typed `Result` errors via
`thiserror` without panicking. Across design revisions, architectural decisions
ADR-7 through ADR-14 govern this separation: closed abiotic cycles and
normalized pressure-gradient wind live in `pbma-core` (ADR-7, ADR-8); `16x16`
chunks, proportional substrate sharing, and `SpeciesInteraction` plus
`SpsaPerturbation` selection govern fitness updates (ADR-9, ADR-10);
`AllometricBaseParams` and the 13-axis universal `CoreTrait` space replace
pathway-specific traits (ADR-11); distance-based phylogenetics and strided CBOR
v3 traces capture long-horizon evolution (ADR-12, ADR-13); and `TickDriver`
exposes port accessors for lightweight non-deep-learning predictive-information
reinforcement learning without adding tensor dependencies to the kernel
(ADR-14).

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
- *Traits, allometry, and populations:* `CoreTraits` holds thirteen universal
  biophysical traits (`log_body_mass`, `optimal_temperature_k`,
  `temperature_tolerance_k`, `endothermy_effort`, `chemotrophy_effort`,
  `phototrophy_effort`, `heterotrophy_effort`, `predation_effort`,
  `aerobic_redox`, `defense_investment`, `surface_exchange`, `locomotor_power`,
  and `medium_affinity`), wrapped by `TraitVector` with optional custom slots
  (`CustomTraitId`). This replaces pathway-named switches with continuous
  allocation budgets (`proteome_cost`), allometric generation rates
  (`allometric_generation_rate`), and substrate-gated gliding
  (`glide_factor`). `GlobalParams` carries `AllometricBaseParams` (`allometry`,
  configurable via `WorldBuilder::allometry`), bundling eight Metabolic Theory
  of Ecology (MTE) base parameters (`metabolic_norm_b0`,
  `activation_energy_ev`, `reference_temp_k`, `allocation_convexity_gamma`,
  `trophic_assimilation_eta`, `predator_prey_log_ratio`,
  `dispersal_allometry_exp`, `carrying_capacity_energy`) and deterministic
  helpers (`boltzmann_factor`, `mass_specific_rate`, `thermal_inertia_factor`,
  `dispersal_speed_factor`, `optimal_prey_log_mass`). Each cell stores a local
  `Population` distribution: biomass `amount`, local `trait_mean_offset`,
  standing `trait_variance`, and four `NeutralDrift` loci.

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
  `organic_matter`, stoichiometric methane oxidation
  ($upright("CH")_4 + 2 upright("O")_2 -> upright("CO")_2 + 2 upright("H")_2 upright("O")$),
  temperature-dependent silicate weathering (`silicate_weathering_rate`, gated
  by `weathering_enabled`) acting as a closed planetary $upright("CO")_2$ sink,
  and gravity-scaled Jeans $upright("H")_2$ escape (`h2_escape_rate`).
4. Chapman ozone photochemistry (`ozone_net_delta`), Beer--Lambert surface UV
  attenuation (`surface_uv_fraction`), updating `UvState` and
  `UvShieldingLevel`, and Clausius--Clapeyron atmospheric water saturation
  (`h2o_saturation_cap`) with rainout relaxation.
5. Moore-weighted thermal diffusion and relaxation toward radiative greenhouse
  equilibrium (`radiative_equilibrium_temperature`) using a band-saturated
  logarithmic greenhouse optical depth where $upright("CH")_4$ is markedly more
  potent than $upright("CO")_2$ and $upright("H")_2 upright("O")$.
6. Hydrostatic gravity-scaled `AmbientPressure` ($P = m_"col" g$, ideal-gas
  `air_density_kg_m3`, `scale_height_m`) and updated `WindVector` driven by
  the normalized relative pressure gradient `dp / p_center.max(1.0)` scaled by
  `wind_pressure_scale` with latitude-dependent Coriolis deflection.

== Population evolution and phylogeny

Evolutionary mechanics are owned by `pbma-core` (`evolution` and `phylogeny`)
so experiments share consistent population genetics and lineage tracking:

- *Microevolution:* On ticks satisfying `tick % microevolution_stride == 0`,
  `step_cell_microevolution` probes fitness gradients $partial W \/ partial z_k$
  along every active core and custom trait axis using either deterministic
  `GradientEstimator::CentralFiniteDiff` or two-evaluation Rademacher
  `GradientEstimator::SpsaPerturbation`. When
  `include_species_interaction_gradient` is active, total fitness combines
  `EnvironmentInteraction::evaluate_fitness` with
  `SpeciesInteraction::evaluate_focal_rate` so biotic predation and defense
  also drive selection. Local mean offsets update via Lande's selection
  equation scaled by `dt_evo`, standing `trait_variance`, and the allometric
  generation rate $10^(-0.25 dot "lbm")$, alongside genetic drift proportional to
  $1 \/ sqrt(N)$, neutral locus drift, stabilizing/disruptive variance updates
  with mutational replenishment, and rare structural jump mutations.
- *Gene flow:* When `MigrationPolicy` moves biomass between cells,
  `Population::merge_gene_flow` combines resident and incoming demes via exact
  biomass-weighted Gaussian-mixture means and the law of total variance.
- *Macroevolution and distance-based phylogeny:* After the double-buffer swap,
  `step_macroevolution` scans cells in canonical row-major order without
  unnecessary population clones unless speciation triggers, gently recenters
  live `centroid_traits` (`centroid_recenter_rate`) while preserving local
  effective traits, and updates each `LineageNode` in `PhylogeneticTree` with
  biomass-weighted global `current_traits`, `current_variance`,
  `current_neutral`, `current_biomass`, and accumulated
  `cumulative_phenotypic_path`. Demes whose functional and neutral divergence
  exceeds `speciation_threshold` transfer cleanly to a daughter `SpeciesId`
  (`AllopatricDrift`), while demes whose standing variance exceeds
  `disruptive_variance_threshold` split symmetrically (`DisruptiveSelection`),
  recording `split_divergence` on the daughter lineage. Same-tick sibling
  divergences cluster within `0.45 * speciation_threshold`, and live species are
  capped at `max_live_species` (default `48`). Co-occurring microbial demes
  (`log_body_mass <= -4.0`) exchange metabolic and defense offsets via HGT when
  their compatibility (using a sublinear patristic penalty) permits.
  `PhylogeneticTree` resolves `common_ancestor` in $O("depth")$ without heap
  churn, exports bifurcating Newick trees via `to_newick(current_tick, mode)`
  for `BranchLengthMode` (`ChronogramTicks`, `PhenotypicPath`, `NeutralDrift`),
  and supports distance-based tree reconstruction (`DistanceMetric` variants
  `VarianceScaledEuclidean`, `Hellinger`, `Wasserstein2`; `DistanceMatrix`;
  `build_neighbor_joining`; `build_upgma`; `ClusterTree`) together with
  comparative metrics (`cophenetic_correlation`, `robinson_foulds_distance`,
  `faith_pd`, `mean_pairwise_distance`, and `detect_convergent_pairs`).

== Tick pipeline and determinism

`TickDriver::tick` orchestrates six phases in fixed order against a
chunk-first `DoubleBuffer<Cell>` (`DEFAULT_CHUNK_SIZE = 16`, yielding `16x16`
tiles for fine-grained core parallelism) and exposes `env_interaction_mut`,
`species_interaction_mut`, and `migration_mut` (with immutable counterparts)
for sequential between-tick policy adaptation:

1. Core `step_environment` (`front` $arrow.r$ `back`).
2. `EnvironmentInteraction::evaluate_fitness` and core microevolution (`front`
  $arrow.r$ `back`). All local species are evaluated into pre-allocated
  `ChunkScratch` buffers first; if aggregate substrate demand exceeds frozen
  `front` availability, consumption fluxes and net growth scale proportionally
  to prevent species-order double-dipping. Populations integrate via clamped
  exponential growth `(r * dt_eco).clamp(-2.5, 1.5).exp()`, pruning demes
  below `extinction_floor`.
3. `SpeciesInteraction::interact` (`front` $arrow.r$ `back`).
4. `MigrationPolicy::fluxes` (receiving adjacent biomass totals via
  `CellContext::neighbor_biomass`) collected into pre-allocated per-chunk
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

- `BiochemicalEnvInteraction` maps the universal metabolic axes
  (`chemotrophy_effort`, `phototrophy_effort`, `heterotrophy_effort`,
  `aerobic_redox`) to local substrates (`CO2`, `H2`, `H2O`, `O2`,
  `organic_matter`, `light`) while enforcing anti-demon constraints: superlinear
  proteome maintenance cost (`proteome_cost` with $gamma = 1.75$),
  Huey--Slatkin thermal efficiency buffered by `surface_exchange`,
  stoichiometric substrate caps with detritus return to `organic_matter`,
  intracellular ROS stress requiring `defense_investment`, and allometric
  body-mass scaling ($M^(-0.25)$) with $upright("O")_2$-gated `locomotor_power`.
- `EcologicalSpeciesInteraction` models niche-overlap competition and
  allometric predation (governed by `log_body_mass`, `predation_effort`,
  `defense_investment`, `locomotor_power`, and terrain `shelter_cover`) and
  implements `evaluate_focal_rate` so selection gradients reflect predation risk
  and competition, recycling unassimilated prey biomass to `organic_matter`.
- `BiomechanicsMigration` drives dispersal from crowding (observing
  `CellContext::neighbor_biomass`) and active locomotion across Moore directions,
  gated by `TerrainProfile::traversability()` and transitioning to
  `WindVector`-coupled aerial dispersal as `CoreTraits::glide_factor`
  increases with `surface_exchange` and `medium_affinity`.

== Telemetry and verification

`MultiRecorder` fans out immutable `&World` snapshots across `rayon` threads to
multiple recorders wrapped in `SharedRecorder`, such as
`EcologicalMetricsRecorder` ($alpha$, $beta$ @src:whittaker-alpha-beta-diversity,
$gamma$, Shannon @src:shannon-1948, Gini--Simpson @src:simpson-1949, lineage
counts, wind/pressure/gas summaries) and `CborTraceRecorder`
(`TRACE_FORMAT_VERSION = 3`, @src:cbor-rfc8949). Version-3 traces support
configurable tick strides (`CborTraceRecorder::with_stride`) and separate
phylogenetic history (`LineageSnapshot` carrying `current_traits`,
`current_variance`, and `cumulative_phenotypic_path`) into a single terminal
`TraceFrame::Phylogeny` frame written on `finish()` rather than repeating
every lineage on every tick. Unit and integration tests verify gas mass
conservation across all topologies under diffusion and wind advection, exact
Gaussian-mixture gene flow variance, anti-demon proteome and ROS valley
trade-offs, proportional substrate sharing, silicate weathering and $upright("H")_2$
escape, `SpsaPerturbation` and predation-driven defense selection, NJ/UPGMA
phylogenetic distance metrics, strided CBOR v3 roundtrips, and bit-identical
traces across sequential and `rayon` parallel runs.
