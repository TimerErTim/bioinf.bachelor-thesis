#import "../deps.typ": *

= External Resources

- Source Code Repository: https://github.com/TimerErTim/bioinf.bachelor-thesis
- Latorre et al. (2025) Supplementary Data: https://github.com/rlatorre-uam/EcoEvoData
- PredPreyGrass Reference Implementation: https://github.com/doesburg11/PredPreyGrass

= Workspace Crate Overview and Reproduction

The active Cargo workspace comprises four crates alongside reusable native Typst figure modules, while the superseded Stage 1 neural bridge remains archived at `crates/pbma-laya` outside the active workspace members:

- `crates/pbma-core`: deterministic kernel, planetary `env <-> env` cellular automaton (`weathering_enabled`, `silicate_weathering_rate`, `h2_escape_rate`, `h2o_saturation_cap`, normalized pressure-gradient wind), 13 universal `CoreTrait` axes + `AllometricBaseParams`, proportional substrate scaling, Lande--Fisher gradients (`CentralFiniteDiff` and `SpsaPerturbation`), distribution-aware distance phylogenetics (`Hellinger`, `VarianceScaledEuclidean`, `Wasserstein2`, `NeighborJoining`, `UPGMA`), strided `TRACE_FORMAT_VERSION = 3` CBOR codec, and `&mut` `TickDriver` ports.
- `crates/pbma-sim`: MTE-grounded biological adapters (`BiochemicalEnvInteraction`, `EcologicalSpeciesInteraction`, `BiomechanicsMigration`), `FunctionalGuildClassifier`, streaming CSV `EcologicalMetricsRecorder`, pure-Rust non-DL predictability RL suite (`rl::{conservation, predictor, bilinear, rff_ac, tile_q}`), scenarios (including `deep_time_biosphere_world`), and the `eval_evolution` / `eval_rl_and_methods` benchmarks.
- `runnables/pbma-cli`: headless runner supporting `--scenario` (including `deep-time`) and `--stride` for CSV/CBOR export.
- `runnables/pbma-gui`: `eframe` (`wgpu`) replay inspector reading normalized CBOR trace streams.
- `thesis/figures/`: native Typst figure components (`common.typ`, `architecture_pipeline.typ`, `hyperoptimal_vs_harsh.typ`, `goe_atmosphere_traits.typ`, `goe_phylogeny.typ`, `goe_spatial_grid.typ`, `tradeoff_and_exaptation.typ`, `exaptation_spatial_grid.typ`, `scaling_and_gradients.typ`, `long_horizon_macroevolution.typ`, `distance_phylogeny.typ`, `rl_predictability_eval.typ`).

== Summary of Architectural Decision Records (ADR-1 to ADR-14)

#{
  show figure: set block(breakable: true)
  show: it => [#it <tbl:adr-summary>]
  show: figure.with(
    caption: [Design decisions documented in `docs/ARCHITECTURE.md` (ADR-1--ADR-6) and `docs/ADRS.md` (ADR-7--ADR-14).],
  )
  show: format-table(none, none, none)

  table(
    columns: 3,
    align: (left, left, left),
    table.header([*ID*], [*Decision Taken*], [*Core Rationale*]),
    [ADR-1],
    [Kernel (`pbma-core`) + Adapter (`pbma-sim`) split],
    [Enforces hexagonal isolation of physics vs. replaceable biological rules.],

    [ADR-2],
    [Generational `SlotMap` + dense chunked grid],
    [Detects extinct IDs safely without `HashMap` iteration nondeterminism.],

    [ADR-3],
    [`SpeciesInteraction` & `EnvironmentInteraction` ports],
    [Prepares rule-based ecology to swap cleanly for learned MARL policies.],

    [ADR-4],
    [Double-buffered `ChunkScratch` + `CellRng`],
    [Guarantees byte-identical traces between sequential and `rayon` execution.],

    [ADR-5],
    [Canonical trace serialization (`CBOR`)],
    [Decouples headless HPC simulation from offline GUI replay and thesis figures.],

    [ADR-6],
    [Exclude `pbma-laya` from active runtime loop],
    [Stage 1 `~2.9 s` CPU latency and poor zero-shot $R^2 = -0.0104$ prohibit tick use.],

    [ADR-7],
    [Closed geochemistry + `CHUNK_SIZE = 16` + exp. step],
    [Bounds climate over 5,000+ ticks and unlocks `64 × 32` `rayon` scaling.],

    [ADR-8],
    [`SpeciesInteraction` gradients + FD / SPSA],
    [Enables arms-race defense coevolution and $O(1)$ per-deme SPSA scaling.],

    [ADR-9],
    [`AllometricBaseParams` MTE parameter reduction],
    [Collapses disparate species parameters onto body mass $M$, temp $T$, and $gamma$.],

    [ADR-10],
    [Tier 1 universal 13-trait biophysical space],
    [Simulates bacteria to endothermic fliers in one manifold; reserves `CustomTraitId`.],

    [ADR-11],
    [Live Gaussian `Hellinger` + `NeighborJoining`],
    [Captures trait variance and variable $M^(-0.25)$ evolutionary rates accurately.],

    [ADR-12],
    [Strided CBOR v3 (`TraceFrame::Phylogeny`)],
    [Eliminates $O(T dot L)$ bloat (`16.6×` disk savings on 5,000-tick runs).],

    [ADR-13],
    [Pure-Rust Predictive-Information non-DL RL],
    [Mitigates Dark Room collapse and learns asymmetric couplings at `~11 µs`/call.],

    [ADR-14],
    [Defer Deep RL (Deep Sets / GNN) to Future Work],
    [Keeps runtime CPU-reproducible while exposing `TickDriver` `&mut` MARL ports.],
  )
}

== Master Parameter Reference (`AllometricBaseParams`)

#{
  show: it => [#it <tbl:allometric-params>]
  show: figure.with(
    caption: [Default MTE master parameters defined in `pbma-core::model::params::AllometricBaseParams::standard()`.],
  )
  show: format-table(none, (digits: 2), none)

  table(
    columns: 3,
    align: (left, right, left),
    table.header([*Field Name*], [*Default*], [*Biophysical Role*]),
    [`metabolic_norm_b0`],
    [1.00],
    [Baseline metabolic normalization at $10^(-12)" kg"$ and $T_0$.],

    [`activation_energy_ev`],
    [0.65],
    [Arrhenius activation energy $E_a$ (`eV`) governing thermal kinetics.],

    [`reference_temp_k`],
    [288.00],
    [Reference normalization temperature $T_0$ (`K`).],

    [`allocation_convexity_gamma`],
    [1.75],
    [Convex proteome upkeep exponent $gamma > 1$ preventing generalist demons.],

    [`trophic_assimilation_eta`],
    [0.35],
    [Metabolic conversion efficiency during predation and recycling.],

    [`predator_prey_log_ratio`],
    [1.00],
    [Optimal `log10(M_pred / M_prey)` foraging size offset.],

    [`dispersal_allometry_exp`],
    [0.25],
    [Biomechanical dispersal speed exponent vs. body mass.],

    [`carrying_capacity_energy`],
    [120.00],
    [Cell carrying-capacity energy baseline for allometric scaling.],
  )
}

== Reproduction Commands

All verification gates, analytical checks, multi-seed runs, and long-horizon exports run deterministically from the repository root:

```bash
# 1. Verify formatting, strict lints, and all unit/integration tests
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 2. Run evolutionary scenarios, 10-seed replication, scaling, and 5,000-tick run
#    -> experiments/evolution_eval/{summary,single_pass_snapshots,deep_time_summary}.json
cargo run --release -p pbma-sim --example eval_evolution

# 3. Run analytical baselines, phylogeny study, and non-DL RL suite (D=4,8,16)
#    -> experiments/methods_eval/{analytical_validation,phylogeny_study,rl_study}.json
cargo run --release -p pbma-sim --example eval_rl_and_methods

# 4. Run standalone 5,000-tick CLI trace with CBOR v3 striding
cargo run --release -p pbma-cli -- --scenario deep-time --ticks 5000 --stride 20

# 5. Format Typst files and export PDF/A-3u thesis and presentation artifacts
mise run fmt:typst
mise run export:thesis
```
