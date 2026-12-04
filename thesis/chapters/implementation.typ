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
- `pbma-sim`: concrete experimental and learning adapters implementing the
  kernel ports: `BiochemicalEnvInteraction` (`EnvironmentInteraction`),
  `EcologicalSpeciesInteraction` (`SpeciesInteraction`), `BiomechanicsMigration`
  (`MigrationPolicy`), post-hoc `FunctionalGuildClassifier` (`analysis`), the
  non-deep-learning Predictability-Reward RL suite (`rl::{conservation,
  predictor, bilinear, rff_ac, tile_q}`), `EcologicalMetricsRecorder` and
  `VecRecorder` (`Recorder`), `SplitMixRng` (`Rng`), and preconfigured scenario
  builders (`early_earth_goe_world`, `rugged_radiation_world`,
  `deep_time_biosphere_world`).
- `runnables/pbma-cli` and `runnables/pbma-gui`: binaries that wire concrete
  adapters to `TickDriver` or inspect recorded traces. `pbma-cli` runs headless
  simulations (`--scenario`, `--stride <N>`) and outputs CSV metrics and
  optional strided CBOR traces via `MultiRecorder`, while `pbma-gui` replays
  `pbma-core::snapshot` CBOR traces (`TRACE_FORMAT_VERSION = 3`) with zero
  simulation logic in the interface.

Dependencies point strictly inward (`pbma-sim -> pbma-core`, binaries on both).
Workspace-wide lints deny missing documentation (`missing_docs`) and `unsafe`
code (`unsafe_code`), and all library paths return typed `Result` errors via
`thiserror` without panicking. This hexagonal separation keeps closed abiotic
cycles, `16x16` chunked grids, `AllometricBaseParams`, the 13-axis universal
`CoreTrait` space, distance-based phylogenetics, and strided CBOR v3 telemetry
inside `pbma-core`, while exposing mutable and immutable port accessors on
`TickDriver` for mechanistic adapters and lightweight non-deep-learning RL
controllers in `pbma-sim` without introducing tensor dependencies into the
kernel.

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
modifying `pbma-core`. @tbl:symbol-to-code maps the mathematical notation of the
conceptual model to its corresponding Rust types and fields.

#figure(
  {
    show table: set text(size: 8.5pt)
    show raw: set text(size: 7.8pt)
    table(
      columns: (7.8em, 1.35fr, 1.15fr),
      align: (left, left, left),
      table.header(
        [*Model Symbol*], [*Rust Type / Symbol*], [*Role in Kernel or Adapter*]
      ),
      [$M$, $T$, $g$],
      [`log_body_mass`, `temperature_k`, `PlanetParams::gravity`],
      [Organism mass ($10^("lbm")$ kg), cell temperature, surface gravity],

      [$B_0, E_a, T_0, gamma_"alloc"$],
      [`AllometricBaseParams`],
      [Eight MTE master parameters on `GlobalParams::allometry`],

      [$z_k$, $sigma_k^2$],
      [`TraitVector`, `Population::trait_variance`],
      [13-axis `CoreTrait` + `CustomTraitId` mean and standing variance],

      [$r = r_"env" + r_"int"$],
      [`FitnessEval::net_per_capita_growth`, `evaluate_focal_rate`],
      [Malthusian growth rate combining abiotic and biotic ports],

      [$C_"maint"$],
      [`TraitVector::proteome_cost`],
      [Convex metabolic allocation penalty ($gamma_"alloc" = 1.75$)],

      [$partial r \/ partial z_k$],
      [`GradientEstimator::{CentralFiniteDiff, SpsaPerturbation}`],
      [Lande--Fisher selection gradient in `step_cell_microevolution`],

      [$D_H, W_2$],
      [`DistanceMetric::{Hellinger, Wasserstein2}`],
      [Diagonal Gaussian distribution distances in `PhylogeneticTree`],

      [$alpha, beta, gamma, H'$],
      [`EcologicalTickMetrics`],
      [Whittaker diversity partition and Shannon entropy],

      [$I_"pred", u_"homeo"$],
      [`OnlineRlsPredictor`, `homeostatic_survival`],
      [Predictive information reward and carrying-capacity floor],
    )
  },
  caption: [Mapping from mathematical model notation to Rust types and fields across `pbma-core` and `pbma-sim`.],
) <tbl:symbol-to-code>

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
  `step_cell_microevolution` probes net growth-rate gradients
  $partial r \/ partial z_k$ along every active core and custom trait axis using
  either deterministic `GradientEstimator::CentralFiniteDiff` or two-evaluation
  Rademacher `GradientEstimator::SpsaPerturbation`. When
  `include_species_interaction_gradient` is active, total fitness combines
  `EnvironmentInteraction::evaluate_fitness` with
  `SpeciesInteraction::evaluate_focal_rate` so biotic predation and defense
  also drive selection. Because `BiochemicalEnvInteraction` already scales $r$
  by `AllometricBaseParams::mass_specific_rate` ($prop M^(-1\/4)$), local mean
  offsets update via Lande's selection equation scaled by `dt_evo` and standing
  `trait_variance` (avoiding a double $M^(-1\/2)$ slowdown), alongside
  generation-scaled ($M^(-1\/4)$) mutational variance replenishment, genetic
  drift ($prop 1 \/ sqrt(N)$), neutral locus drift, stabilizing/disruptive
  curvature updates across both `CoreTrait` and `CustomTraitId` axes, and rare
  structural jump mutations.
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
  `disruptive_variance_threshold` on any core or custom trait split symmetrically
  (`DisruptiveSelection`), recording `split_divergence` on the daughter lineage. Same-tick sibling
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

`TickDriver::tick` orchestrates six phases in fixed order
(@fig:architecture-pipeline) against a chunk-first `DoubleBuffer<Cell>`
(`DEFAULT_CHUNK_SIZE = 16`, yielding `16x16` tiles for fine-grained core
parallelism) and exposes `env_interaction_mut`, `species_interaction_mut`, and
`migration_mut` (with immutable counterparts) for sequential between-tick policy
adaptation:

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

== Pluggable MTE adapters and non-deep-learning RL controllers

In `pbma-sim`, both mechanistic MTE-derived adapters and rule-free adaptive RL
controllers implement the kernel ports cleanly without hardcoding discrete
species labels:

- `BiochemicalEnvInteraction` derives kinetic rates, mass-specific scaling
  (`mass_specific_rate`), thermal inertia (`thermal_inertia_factor`), and
  allocation convexity (`allocation_convexity_gamma`) from
  `GlobalParams::allometry`. It applies Tier 1 biophysical threshold gating across
  the 13-axis manifold: `O2`-gated internal oxygen transport above
  `log_body_mass > -6.0`, terrestrial UV exposure and gravitational support costs
  when `medium_affinity > 0.0`, `endothermy_effort` cold buffering at basal
  metabolic cost, smooth redox bridging across anoxygenic/oxygenic phototrophy
  and anaerobic/aerobic heterotrophy, convex `proteome_cost`, and strictly
  conservative mortality-only detritus return to `organic_matter`.
- `EcologicalSpeciesInteraction` caches per-cell effective `CoreTraits` on the
  stack, exploits distance symmetry (`d(i, j) == d(j, i)`) for niche-overlap
  competition, computes MTE allometric predation using `optimal_prey_log_mass`,
  `trophic_assimilation_eta`, `medium_affinity` overlap, `defense_investment`,
  and terrain `shelter_cover`, and overrides `evaluate_focal_rate` with zero heap
  allocations so Lande/Fisher selection includes predation and competition.
- `BiomechanicsMigration` combines `MediumAffinity` habitat matching,
  `dispersal_speed_factor`, `locomotor_power`, and `CellContext::neighbor_biomass`
  crowding avoidance across Moore directions, smoothly shifting to
  `WindVector`-coupled aerial dispersal as `CoreTraits::glide_factor` rises.
- *Post-hoc analysis and `deep_time_biosphere_world`:* `FunctionalGuildClassifier`
  (`analysis`) maps continuous traits purely post-hoc into seven `FunctionalGuild`
  categories (`AnaerobicChemotroph` through `EndothermicFlier`). A single
  5,000-tick `deep_time_biosphere_world` simulation seeded solely with anaerobic
  microbes traverses GOE oxygenation, aquatic macrofauna radiation, terrestrial
  colonization, and endothermic gliders/fliers while silicate weathering
  prevents climate runaway.
- *Predictability-Reward RL suite (`pbma-sim::rl`):* `UnlabeledStateEncoder` maps
  arbitrary trait vectors (including `custom_only` dimensions $D in \{4, 8, 16\}$)
  into bounded `[-1, 1]` slices without reading trait keys, paired with
  `ThermodynamicFloor` energy and trophic-transfer ($eta <= 0.35$) safeguards.
  `OnlineRlsPredictor` maintains zero-allocation Sherman--Morrison forward
  predictions of peer biomass deltas alongside Welford marginal variance to
  score `RewardMode` (`RawPredictability`, `SurvivalOnly`, and
  `PredictiveInformation`). Three pure-Rust controllers implement the kernel
  ports: `BilinearNesAdapter` (symmetric + skew-antisymmetric pairwise matrix
  trained via antithetic `train_episode_nes`), `RffActorCriticAdapter`
  (64-feature Random Fourier Feature linear-Gaussian Actor--Critic), and
  `TileCodedQAdapter` (overlapping CMAC tile-coded Q-learning over four
  unlabeled pairwise geometric invariants).

== Telemetry and verification

`MultiRecorder` fans out immutable `&World` snapshots across `rayon` threads to
multiple recorders wrapped in `SharedRecorder`, such as
`EcologicalMetricsRecorder` ($alpha$, $beta$ @src:whittaker-alpha-beta-diversity,
$gamma$, Shannon @src:shannon-1948, Gini--Simpson @src:simpson-1949, lineage
counts, wind/pressure/gas summaries, and $O(1)$-memory streaming via
`with_csv_writer`) and `CborTraceRecorder` (`TRACE_FORMAT_VERSION = 3`,
@src:cbor-rfc8949). Version-3 traces support configurable tick strides
(`CborTraceRecorder::with_stride`, exposed as `--stride <N>` in `pbma-cli`) and
separate phylogenetic history (`LineageSnapshot` carrying `current_traits`,
`current_variance`, and `cumulative_phenotypic_path`) into a single terminal
`TraceFrame::Phylogeny` frame written on `finish()` rather than repeating
every lineage on every tick. Unit and integration tests verify gas mass
conservation across all topologies under diffusion and wind advection, exact
Gaussian-mixture gene flow variance, anti-demon proteome and ROS valley
trade-offs, proportional substrate sharing, silicate weathering and $upright("H")_2$
escape, `SpsaPerturbation` and predation-driven defense selection, NJ/UPGMA
phylogenetic distance metrics, strided CBOR v3 roundtrips, non-DL RL training on
unlabeled $D in \{4, 8, 16\}$ traits, and bit-identical traces across sequential
and `rayon` parallel runs.
