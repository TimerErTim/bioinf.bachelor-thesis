# PBMA Architecture

Framework for the bachelor thesis "A population-based multi-agent approach for simulating large-scale system dynamics in discrete environments". The framework is designed as a downstream-consumable product: external code (CLI, GUI, experiment scripts) builds on a stable kernel API instead of being entangled with it.

## Domain model

- World = 2D grid of cells. Each cell holds an `EnvState` (`Atmosphere` with `O2`, `CO2`, `CH4`, `H2O`, `O3`, `N2`, `H2` + custom gases, `organic_matter`, `temperature_k`, `light`, `UvState`, `AmbientPressure`, `WindVector`, and `TerrainProfile`) and a sorted list of local species demes `(SpeciesId, Population)`.
- One agent == one local species deme in one cell, represented as a Gaussian trait distribution (`amount`, `trait_mean_offset`, `trait_variance`, `NeutralDrift`) anchored to the species' global centroid in `SpeciesRegistry`.
- Planetary `env <-> env` physics, population trait distributions, Gaussian-mixture gene flow, Lande/Fisher selection, and phylogenetic branching (`PhylogeneticTree`) are built directly into `pbma-core`.
- Biological coupling (`env <-> species` via `EnvironmentInteraction`, `species <-> species` via `SpeciesInteraction`, and dispersal via `MigrationPolicy`) sits behind clean pluggable ports implemented in `pbma-sim`.

## Crate layout

```
crates/
  pbma-core    kernel: domain types/enums, chunked DoubleBuffer<Cell>, planetary
               env <-> env physics, micro/macroevolution, PhylogeneticTree,
               SpeciesRegistry, World, TickDriver, CBOR v2 snapshot traces, ports
  pbma-sim     experimental adapters: BiochemicalEnvInteraction,
               EcologicalSpeciesInteraction, BiomechanicsMigration,
               experiments (early_earth_goe_world, rugged_radiation_world),
               EcologicalMetricsRecorder, SplitMixRng
runnables/
  pbma-cli     headless runner: scenario/config -> tick loop -> CSV/CBOR
  pbma-gui     offline replay inspector consuming pbma-core TRACE_FORMAT_VERSION = 2
```

(`crates/pbma-laya` is excluded from the Cargo workspace per `docs/EVOLUTION_DESIGN.md`.)

Dependency direction (hexagonal / ports & adapters):

```mermaid
flowchart LR
    core["pbma-core (kernel + physics + evolution + phylogeny + ports)"]
    sim["pbma-sim (biochemistry + ecology + biomechanics + scenarios)"]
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
| `EnvironmentInteraction` | `env <-> species` fitness (`net_per_capita_growth`) and stoichiometric `MetabolicFlux` (`BiochemicalEnvInteraction`) |
| `SpeciesInteraction` | `species <-> species` competition/predation/MARL hook reading `&PhylogeneticTree` (`EcologicalSpeciesInteraction`) |
| `MigrationPolicy` | Emits directional `Flux`es over Moore `Direction`s (`BiomechanicsMigration`), mixed by core `merge_gene_flow` |
| `Rng` | Deterministic, seedable randomness for external consumers |
| `Recorder` | Consumer-defined telemetry / CBOR snapshot recording against immutable `&World` |

### Idiomatic domain enums & concrete structs

- Domain enums replace `const usize` index aliases: `CoreGas`, `GasKey`, `CoreTrait`, `TraitKey`, `Direction`, `CardinalDirection`, `UvShieldingLevel`, `CompatibilityRegime`, `SpeciationCause`.
- Concrete named structs replace magic arrays: `Atmosphere`, `CoreTraits`, `TraitVector`, `SurfaceCover`, `UnevennessHistogram`, `TerrainProfile`, `WindVector`, `AmbientPressure`, `UvState`, `MooreNeighbors<'a, T>`, `NeutralDrift`.
- Downstream runtime extensibility is preserved via `CustomGasId`, `CustomTraitId`, `GasRegistry`, `TraitSchema`, `GasKey`, and `TraitKey`.

### Species registry & phylogenetic tree

- `SpeciesRegistry` wraps `SlotMap<DefaultKey, Species>` with generational `SpeciesId` keys so stale keys are detected immediately upon extinction.
- `PhylogeneticTree` retains both live and extinct `LineageNode` records (`id`, `name`, `parent`, `children`, `spawn_tick`, `extinct_tick`, `SpeciationCause`, `centroid_traits`, `centroid_neutral`) in deterministic insertion order, supporting `common_ancestor`, `patristic_distance`, `trait_distance`, `compatibility` (`CompatibilityRegime`), and `to_newick`.

### Determinism & zero-allocation hot loop

1. Per-cell phases read an immutable `front` snapshot and write into pre-allocated `back` buffers and per-chunk `ChunkScratch` buffers (`rayon` chunk-parallel or sequential).
2. Neighbor aggregation iterates `Direction::ALL` via `MooreNeighbors::iter_weighted()`.
3. No `HashMap`/`HashSet` iteration anywhere in simulation logic; per-cell populations are sorted by `SpeciesId::raw`.
4. Per-cell microevolution uses deterministic `CellRng` seeded from `(evolution_seed, tick, x, y, species_raw)`.
5. Migration fluxes and macroevolution execute in canonical chunk / row-major `(y, x, species_id)` order, guaranteeing bit-identical traces between sequential and `rayon` parallel execution.

## Grid and parallel execution

- `Grid<T, CHUNK_SIZE>` in `pbma-core::grid`: chunk-first dense storage (`64x64` chunks by default) supporting zero-copy disjoint mutable chunk iteration (`for_each_chunk_mut`, `par_for_each_chunk_mut`) with `#![deny(unsafe_code)]`.
- Topologies (`Clamped`, `Planetary`, `Toroidal`): `resolve_neighbor` mirrors wall-crossing edges on `Clamped` and planetary poles so both diffusion and face-centered wind advection conserve gas mass exactly.
- `WorldBuilder`: fluent validated scenario construction with terrain/vent initializers, custom gases/traits, and species seeding.

## Decision log (ADR-style)

- ADR-1: multi-crate workspace, kernel + adapters split (`pbma-core` / `pbma-sim` / runnables).
- ADR-2: generational slotmap for live `SpeciesRegistry`, dense chunked grid for cells, deterministic `Vec` + `BTreeMap` for `PhylogeneticTree`.
- ADR-3: core owns planetary `env <-> env` physics, population distributions, gene flow, selection, and phylogeny; adapters own `EnvironmentInteraction`, `SpeciesInteraction`, and `MigrationPolicy`.
- ADR-4: determinism-first parallelism (pre-allocated `ChunkScratch` buffers, canonical chunk reduction, keyed `CellRng`).
- ADR-5: versioned CBOR snapshots (`TRACE_FORMAT_VERSION = 2`) with static terrain in header and lineage/trait summaries per tick.
- ADR-6: exclude `pbma-laya` from the workspace; reserve `SpeciesInteraction` as a clean hook for future MARL controllers.
