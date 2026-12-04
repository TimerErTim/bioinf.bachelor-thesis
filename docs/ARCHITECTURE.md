# PBMA Architecture

Framework for the bachelor thesis "A population-based multi-agent approach for simulating large-scale system dynamics in discrete environments". The framework is designed as a downstream-consumable product: external code (CLI, GUI, experiment scripts) builds on a stable kernel API instead of being entangled with it.

## Domain model

- World = 2D grid of cells. Each cell holds an `EnvState` (`Atmosphere` with `O2`, `CO2`, `CH4`, `H2O`, `O3`, `N2`, `H2` + custom gases, `organic_matter`, `temperature_k`, `light`, `UvState`, `AmbientPressure`, `WindVector`, and `TerrainProfile`) and a sorted list of local species demes `(SpeciesId, Population)`.
- One agent == one local species deme in one cell, represented as a Gaussian trait distribution (`amount`, `trait_mean_offset`, `trait_variance`, `NeutralDrift`) over a universal 13-axis biophysical `CoreTrait` space (`LogBodyMass` through `MediumAffinity`, extensible via `CustomTraitId`) anchored to the species' global centroid in `SpeciesRegistry` and scaled by `AllometricBaseParams` on `GlobalParams`.
- Planetary `env <-> env` physics (including silicate weathering, gravity-scaled $\text{H}_2$ escape, Clausius-Clapeyron $\text{H}_2\text{O}$ condensation, and normalized pressure-gradient wind), proportional substrate sharing, exponential population integration, population trait distributions, Gaussian-mixture gene flow, Lande/Fisher + SPSA selection (`CentralFiniteDiff` / `SpsaPerturbation`) incorporating `SpeciesInteraction::evaluate_focal_rate`, and distribution-aware distance phylogenetics (`PhylogeneticTree`, `Hellinger`/`Wasserstein2`/`VarianceScaledEuclidean`, `NeighborJoining`/`UPGMA`) are built directly into `pbma-core`.
- Biological coupling (`env <-> species` via `EnvironmentInteraction`, `species <-> species` via `SpeciesInteraction`, and dispersal via `MigrationPolicy` with `CellContext::neighbor_biomass`) sits behind clean pluggable ports implemented in `pbma-sim` (with sequential between-tick `&mut` accessors on `TickDriver` for future/non-DL RL controllers).

## Crate layout

```
crates/
  pbma-core    kernel: 13-axis domain types/enums, AllometricBaseParams,
               16x16 chunked DoubleBuffer<Cell>, closed-loop planetary
               env <-> env physics, micro/macroevolution (FD & SPSA),
               distance-based PhylogeneticTree (NJ/UPGMA, Hellinger/W2),
               SpeciesRegistry, World, TickDriver, strided CBOR v3 traces, ports
  pbma-sim     experimental adapters: MTE-derived BiochemicalEnvInteraction,
               EcologicalSpeciesInteraction (with evaluate_focal_rate),
               BiomechanicsMigration, post-hoc FunctionalGuildClassifier
               (analysis), non-DL Predictability-Reward RL suite (rl::{
               predictor, conservation, bilinear, rff_ac, tile_q}),
               scenarios (early_earth_goe_world, rugged_radiation_world,
               deep_time_biosphere_world, ...), streaming
               EcologicalMetricsRecorder, SplitMixRng
runnables/
  pbma-cli     headless runner: scenario/config (--scenario deep-time,
               --stride <N>) -> tick loop -> CSV/CBOR
  pbma-gui     offline replay inspector consuming pbma-core TRACE_FORMAT_VERSION = 3
```

(`crates/pbma-laya` is excluded from the Cargo workspace per `docs/EVOLUTION_DESIGN.md` and `Cargo.toml`.)

Dependency direction (hexagonal / ports & adapters):

```mermaid
flowchart LR
    core["pbma-core (kernel + physics + evolution + phylogeny + ports)"]
    sim["pbma-sim (MTE adapters + analysis + rl + scenarios)"]
    cli[pbma-cli]
    gui[pbma-gui]
    cli --> core
    cli --> sim
    gui --> core
    sim --> core
```

Rules:

- `pbma-core` defines all ports (traits) and domain types. It never depends on `pbma-sim`.
- Adapters (`pbma-sim`) depend on `pbma-core`, never the reverse.
- Runnables wire concrete adapters to the kernel.

## Kernel design

### Tick pipeline

`TickDriver` orchestrates one discrete tick against `DoubleBuffer<Cell>`:

```mermaid
sequenceDiagram
    participant D as TickDriver
    participant P as Core step_environment
    participant E as EnvironmentInteraction port
    participant V as Core Microevolution
    participant S as SpeciesInteraction port
    participant M as MigrationPolicy port + Gene Flow
    participant T as Core Macroevolution + Phylogeny
    participant R as Recorder port
    D->>P: step_environment(front ctx -> back.env)
    D->>E: evaluate_fitness(effective traits -> growth + MetabolicFlux)
    D->>V: Lande/Fisher gradient + drift + variance update
    D->>S: interact(front ctx + phylogeny -> population/detritus effects)
    D->>M: fluxes(front ctx) -> canonical merge_gene_flow on back
    Note over D: swap front <-> back
    D->>T: speciation, microbial HGT, extinct pruning -> PhylogeneticTree
    D->>R: record(tick, world)
```

Ports in `pbma-core::ports`:

| Port | Purpose |
| --- | --- |
| `EnvironmentInteraction` | `env <-> species` fitness (`net_per_capita_growth`) and stoichiometric `MetabolicFlux`, proportioned by core against `front` substrate availability |
| `SpeciesInteraction` | `species <-> species` competition/predation/MARL hook reading `&PhylogeneticTree`, plus zero-alloc `evaluate_focal_rate` for selection gradients |
| `MigrationPolicy` | Emits directional `Flux`es over Moore `Direction`s (observing `CellContext::neighbor_biomass`), mixed by core `merge_gene_flow` |
| `Rng` | Deterministic, seedable randomness for external consumers |
| `Recorder` | Consumer-defined telemetry / CBOR v3 snapshot recording against immutable `&World` |

### Idiomatic domain enums & concrete structs

- Domain enums replace `const usize` index aliases: `CoreGas`, `GasKey`, `CoreTrait` (13 universal axes), `TraitKey`, `Direction`, `CardinalDirection`, `UvShieldingLevel`, `CompatibilityRegime`, `SpeciationCause`, `GradientEstimator`, `BranchLengthMode`, `DistanceMetric`.
- Concrete named structs replace magic arrays: `Atmosphere`, `CoreTraits`, `TraitVector`, `AllometricBaseParams`, `SurfaceCover`, `UnevennessHistogram`, `TerrainProfile`, `WindVector`, `AmbientPressure`, `UvState`, `MooreNeighbors<'a, T>`, `NeutralDrift`, `DistanceMatrix`, `ClusterTree`.
- Downstream runtime extensibility is preserved via `CustomGasId`, `CustomTraitId`, `GasRegistry`, `TraitSchema`, `GasKey`, and `TraitKey`.

### Species registry & phylogenetic tree

- `SpeciesRegistry` wraps `SlotMap<DefaultKey, Species>` with generational `SpeciesId` keys so stale keys are detected immediately upon extinction.
- `PhylogeneticTree` retains both live and extinct `LineageNode` records (birth-time centroids, live biomass-weighted `current_traits` and `current_variance`, `cumulative_phenotypic_path`, `split_divergence`) in deterministic insertion order, supporting $O(\mathrm{depth})$ `common_ancestor`, `patristic_distance`, `trait_distance`, sublinearly bounded `compatibility` (`CompatibilityRegime`), bifurcating `to_newick(current_tick, mode)`, distribution metrics (`Hellinger`, `Wasserstein2`, `VarianceScaledEuclidean`), `build_neighbor_joining`, `build_upgma`, `cophenetic_correlation`, `robinson_foulds_distance`, `faith_pd`, `mean_pairwise_distance`, and `detect_convergent_pairs`.
- `evolution::step_cell_microevolution` integrates Lande selection using `dt_evo` directly (since `net_per_capita_growth` $r$ already incorporates MTE $M^{-1/4}$ scaling via `AllometricBaseParams::mass_specific_rate`), and `step_macroevolution` supports both `CoreTrait` and `CustomTraitId` axes in variance curvature and `DisruptiveSelection`.

### Determinism & zero-allocation hot loop

1. Per-cell phases read an immutable `front` snapshot and write into pre-allocated `back` buffers and per-chunk `ChunkScratch` buffers (`rayon` chunk-parallel or sequential).
2. Neighbor aggregation iterates `Direction::ALL` via `MooreNeighbors::iter_weighted()`.
3. No `HashMap`/`HashSet` iteration anywhere in simulation logic; per-cell populations are sorted by `SpeciesId::raw`.
4. Per-cell microevolution uses deterministic `CellRng` seeded from `(evolution_seed, tick, x, y, species_raw)`.
5. Migration fluxes and macroevolution execute in canonical chunk / row-major `(y, x, species_id)` order, guaranteeing bit-identical traces between sequential and `rayon` parallel execution.

## Grid and parallel execution

- `Grid<T, CHUNK_SIZE>` in `pbma-core::grid`: chunk-first dense storage (`16x16` chunks by default via `DEFAULT_CHUNK_SIZE = 16`, enabling parallel scaling on `32x32` and `64x32` grids) supporting zero-copy disjoint mutable chunk iteration (`for_each_chunk_mut`, `par_for_each_chunk_mut`) with `#![deny(unsafe_code)]`.
- Topologies (`Clamped`, `Planetary`, `Toroidal`): `resolve_neighbor` mirrors wall-crossing edges on `Clamped` and planetary poles so both diffusion and face-centered wind advection conserve gas mass exactly.
- `WorldBuilder`: fluent validated scenario construction with terrain/vent initializers, `allometry(AllometricBaseParams)`, custom gases/traits, and species seeding.

## Decision log (ADR-style)

- ADR-1: multi-crate workspace, kernel + adapters split (`pbma-core` / `pbma-sim` / runnables).
- ADR-2: generational slotmap for live `SpeciesRegistry`, dense chunked grid for cells, deterministic `Vec` + `BTreeMap` for `PhylogeneticTree`.
- ADR-3: core owns planetary `env <-> env` physics, population distributions, gene flow, selection, and phylogeny; adapters own `EnvironmentInteraction`, `SpeciesInteraction`, and `MigrationPolicy`.
- ADR-4: determinism-first parallelism (pre-allocated `ChunkScratch` buffers, canonical chunk reduction, keyed `CellRng`).
- ADR-5: versioned strided CBOR snapshots (`TRACE_FORMAT_VERSION = 3`) with static terrain in header, strided ticks, and a single trailing `TraceFrame::Phylogeny`.
- ADR-6: exclude `pbma-laya` from the workspace; reserve `SpeciesInteraction` as a clean hook for future MARL controllers.
- ADR-7 through ADR-14: closed biogeochemical loops, normalized relative pressure-gradient wind, `CHUNK_SIZE = 16`, proportional substrate sharing, exponential integration, `SpeciesInteraction` focal gradient + `SpsaPerturbation`, `AllometricBaseParams` MTE reduction, 13 universal traits, distance-based phylogenetics (`Hellinger` + `NJ`/`UPGMA`), CBOR v3 traces, non-DL Predictive-Information RL, and deferred Deep RL ports (see [ADRS.md](./ADRS.md)).
