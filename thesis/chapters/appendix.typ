= External Resources

- Source Code Repository: https://github.com/TimerErTim/bioinf.bachelor-thesis
- Latorre et al. (2025) Supplementary Data: https://github.com/rlatorre-uam/EcoEvoData
- PredPreyGrass Reference Implementation: https://github.com/doesburg11/PredPreyGrass

= Workspace Crate Overview and Reproduction

The active Cargo workspace consists of four Rust crates plus reusable Typst figure modules:

- `crates/pbma-core`: simulation kernel, planetary `env <-> env` cellular automaton, population trait distributions, gene flow, Lande–Fisher selection, phylogenetic tree, normalized v2 CBOR trace codec, and port definitions.
- `crates/pbma-sim`: biological/ecological experiment adapters (`BiochemicalEnvInteraction`, `EcologicalSpeciesInteraction`, `BiomechanicsMigration`), diversity telemetry (`EcologicalMetricsRecorder`), scenarios (`early_earth_goe_world`, `hyperoptimal_vs_harsh_worlds`, `prehistoric_exaptation_world`, `rugged_radiation_world`), and the `eval_evolution` suite.
- `runnables/pbma-cli`: headless runner exporting CSV summaries and CBOR traces.
- `runnables/pbma-gui`: `eframe` (`wgpu`) replay inspector consuming normalized CBOR trace streams.
- `thesis/figures/`: modular native Typst drawing components (`common.typ`, `architecture_pipeline.typ`, `hyperoptimal_vs_harsh.typ`, `goe_atmosphere_traits.typ`, `goe_phylogeny.typ`, `goe_spatial_grid.typ`, `tradeoff_and_exaptation.typ`, `exaptation_spatial_grid.typ`) that can be imported cleanly into both thesis chapters and slides.

== Reproduction Commands

All verification checks, benchmark runs, and simulation data used by the Typst figures can be regenerated from the repository root:

```bash
# 1. Verify formatting, strict lints, and all unit/integration/emergence tests
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 2. Run all five evolutionary evaluation scenarios and export 2D snapshots
#    into experiments/evolution_eval/ (summary.json and single_pass_snapshots.json)
cargo run --release -p pbma-sim --example eval_evolution
```
