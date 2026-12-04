#import "../deps.typ": *

= External Resources

- Source Code Repository: https://github.com/TimerErTim/bioinf.bachelor-thesis
- Latorre et al. (2025) Supplementary Data: https://github.com/rlatorre-uam/EcoEvoData
- PredPreyGrass Reference Implementation: https://github.com/doesburg11/PredPreyGrass

= Artifact Reproduction <chp:artifact-reproduction>

== Workspace Layout and Experiment Datasets

All experiments and figures compile reproducibly from the workspace crates and archived datasets:

- *Simulation kernel (`crates/pbma-core`):* Deterministic chunked grid, closed abiotic biogeochemical cellular automaton, 13 universal biophysical traits and eight allometric master parameters, proportional substrate sharing, Lande--Fisher gradients (central finite differences and SPSA), distribution-aware distance phylogenetics, strided `CBOR` telemetry (`TRACE_FORMAT_VERSION = 3`), and sequential between-tick policy hooks.
- *Ecological and RL adapters (`crates/pbma-sim`):* MTE biochemical environment interaction, ecological predation/competition, biomechanical wind-assisted migration, post-hoc functional guild classifier, streaming CSV metrics recorder, pure-Rust predictability-reward RL suite (`crates/pbma-sim/src/rl/`), benchmark scenarios, and release drivers (`crates/pbma-sim/examples/eval_evolution.rs` and `eval_rl_and_methods.rs`).
- *Headless runner and visual inspector (`runnables/pbma-cli`, `runnables/pbma-gui`):* CLI scenario runner supporting strided export (`--stride`) and `eframe`/`wgpu` replay inspector.
- *Superseded typed decision-model bridge (`crates/pbma-laya`):* Archived outside the active Cargo workspace members for reproducibility of Stage 1 latency, calibration, and Random Forest distillation measurements.
- *Generated experimental datasets (`experiments/`):* Quantitative metrics, spatial snapshots, phylogeny reconstructions, and RL learning curves reside under `experiments/evolution_eval/{summary,single_pass_snapshots,deep_time_summary}.json` and `experiments/methods_eval/{analytical_validation,phylogeny_study,rl_study}.json`.
- *Reusable Typst visualization modules (`thesis/figures/`):* Pure-Typst figure components built on `lilaq`, `fletcher`, and `cetz` importing root-relative JSON datasets.

== Reproduction Commands

All verification checks, analytical validations, multi-seed runs, deep-time exports, and PDF/A-3u builds run deterministically from the repository root:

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
