# PBMA Roadmap

Progress tracker for the framework. Check off items and append a dated line to the progress log at the end of every increment.

## Milestones

### M0 — Docs & scaffolding

- [x] `docs/ARCHITECTURE.md` (crate map, tick pipeline, determinism rules, ADR log)
- [x] `docs/GUIDELINES.md` (software practices, jj workflow, thesis-sync rule, DoD)
- [x] `docs/ROADMAP.md` (this file)

### M1 — Vertical slice

- [x] Workspace restructure: `crates/*` + `runnables/*` members, workspace deps, `[workspace.lints]`
- [x] `pbma-core` domain model (`EnvState`, `Species`, `Population`, `GlobalParams`), chunked `Grid<T>` + `DoubleBuffer<Cell>`
- [x] `pbma-core` port traits, `SpeciesRegistry` (slotmap), `TickDriver`, errors
- [x] `pbma-cli` headless runner + CSV/CBOR metrics, `criterion` 1M-cell bench
- [x] Tests: golden-trace determinism, gas-mass conservation property, migration bookkeeping

### M2 — Evolutionary framework refactor (Idiomatic Rust + Mechanistic Physics + Phylogeny)

- [x] Idiomatic domain enums (`CoreGas`, `GasKey`, `CoreTrait`, `TraitKey`, `Direction`, `CardinalDirection`, `UvShieldingLevel`, `CompatibilityRegime`, `SpeciationCause`) and concrete structs (`Atmosphere`, `CoreTraits`, `TraitVector`, `SurfaceCover`, `UnevennessHistogram`, `TerrainProfile`, `WindVector`, `AmbientPressure`, `UvState`, `MooreNeighbors`, `NeutralDrift`)
- [x] Runtime-extensible `CustomGasId` / `CustomTraitId` slots via `GasRegistry` and `TraitSchema`
- [x] Core-owned planetary `env <-> env` physics (`environment::step_environment` + `PlanetPhysicsConfig`): insolation, mass-conserving Moore diffusion & face-centered wind advection, derived pressure/density/wind, Chapman ozone & Beer-Lambert UV, methane oxidation, radiative greenhouse & thermal diffusion, hydrothermal vents, abiotic mineralization
- [x] Core-owned population distributions (`Population` mean offset + variance + `NeutralDrift`), exact Gaussian-mixture `merge_gene_flow`, Lande/Fisher finite-difference selection + drift (`EvolutionConfig`), and `PhylogeneticTree` (live+extinct nodes, patristic distance, compatibility regimes, Newick export)
- [x] Pluggable `EnvironmentInteraction`, `SpeciesInteraction`, and `MigrationPolicy` ports implemented in `pbma-sim` (`BiochemicalEnvInteraction` with all 5 anti-god-species trade-offs, `EcologicalSpeciesInteraction`, `BiomechanicsMigration`)
- [x] Scenarios (`early_earth_goe_world`, `rugged_radiation_world`) and `TRACE_FORMAT_VERSION = 2` CBOR trace schema with lineage tables & terrain headers
- [x] Thesis `implementation.typ` and `docs/ARCHITECTURE.md` synchronized with refactored framework

### M3 — Parallel scaling

- [x] Chunk-parallel phases with `rayon`, verified bit-identical to sequential runs
- [ ] Halo exchange / ghost cells for chunk locality
- [ ] Scaling benches (1 vs N threads), memory profile

### M4 — GUI

- [x] `pbma-gui` synced to compile against `TRACE_FORMAT_VERSION = 2`
- [ ] Live / Interactive Phylogenetic Tree View (parent-child splits, extinction endpoints, patristic branch lengths)
- [ ] 2D Trait-Space & Niche Plots + Atmosphere/Wind/Terrain grid layers

### M5 — Hypothesis experiments

- [x] Great Oxidation Event (`early_earth_goe_world`) and Exaptation/Flight (`rugged_radiation_world`) scenario configs
- [x] Biodiversity metrics ($\alpha/\beta/\gamma$, Shannon, Simpson, lineage count) in `EcologicalMetricsRecorder`
- [x] Long-horizon experiment runs + thesis results chapter

## Progress log

- 2026-10-02: M0 complete. Architecture, guidelines, roadmap written.
- 2026-10-02: M1 complete. Multi-crate workspace, kernel ports, slotmap registry, chunked grid with double buffer, headless CLI, determinism & conservation tests, thesis implementation chapter synced.
- 2026-10-02: M2 baseline. Traits-driven behavior/migration, `SplitMixRng`, registry pruning tests.
- 2026-10-08: Review batch. Merged model/grid into `pbma-core`, Moore ring with $1/\sqrt{2}$ weights, consumer-defined `Recorder`.
- 2026-11-16: Optimization batch. Chunk-first `Grid<T>`, `DoubleBuffer<Cell>`, `rayon` chunk parallelism, topologies, orbital/ozone physics, `WorldBuilder`.
- 2026-11-30: Trace & GUI replay batch. Added `TRACE_FORMAT_VERSION = 1` CBOR traces, `MultiRecorder`/`SharedRecorder`, `EcologicalMetricsRecorder`, and `pbma-gui`.
- 2026-12-02: Evolutionary framework refactor. Replaced baseline closed-form adapters with core-owned planetary `env <-> env` physics (`environment.rs`), population-as-distribution (`Population`, `NeutralDrift`, exact Gaussian-mixture `merge_gene_flow`), Lande/Fisher selection & macroevolution (`evolution.rs`), `PhylogeneticTree` (`phylogeny.rs`), idiomatic domain enums/structs, `TRACE_FORMAT_VERSION = 2`, and mechanistic `pbma-sim` adapters (`BiochemicalEnvInteraction` enforcing all five anti-god-species trade-offs, `EcologicalSpeciesInteraction`, `BiomechanicsMigration`, `early_earth_goe_world`, `rugged_radiation_world`). Excluded `pbma-laya` from workspace; synced `pbma-cli`, `pbma-gui`, `docs/`, and `thesis/chapters/implementation.typ`.
- 2026-12-02: M5 hypothesis experiments & thesis completion. Added `hyperoptimal_vs_harsh_worlds`, `prehistoric_exaptation_world`, and `eval_evolution` reproducing five scenarios (`experiments/evolution_eval/summary.json`), generated 5 SVG figures (`scripts/generate_figures.py`), fixed `bib.yaml` citations, simplified prose across chapters, and completed `results.typ`, `conclusion.typ`, `abstract.typ`, `kurzfassung.typ`, and `appendix.typ`.
