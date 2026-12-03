# PBMA Architectural Decision Records (ADR-7 through ADR-14)

*(ADR-1 through ADR-6 live in [ARCHITECTURE.md](./ARCHITECTURE.md#decision-log-adr-style).)*

---

## ADR-7: Closed Biogeochemical Loops, Normalized Wind, Multi-Timescale Integration, and Adaptive Chunking

- **Status:** Accepted (Implemented in M3/M6 overhaul)
- **Context:** In 200-tick runs of the refactored baseline, unbounded `hydrothermal_co2_flux` and non-conservative `turnover -> organic_matter` caused $\text{CO}_2$ to rise 27× and mean temperature to climb from `285.7 K` to `332.5 K`, guaranteeing thermal sterilization over 5,000–100,000 ticks. Simultaneously, raw Pascal wind gradients saturated `±35 m/s`, unclamped Euler population steps created subnormal "zombie demes" (`1e-300`), independent substrate reads allowed multi-species double-dipping, and `DEFAULT_CHUNK_SIZE = 64` collapsed `64×32` grids to 1 chunk (`0.93×` parallel speedup).
- **Mutually Exclusive Options Considered:**
  1. *Option A (Closed biogeochemistry + proportional demand + exponential integration + `CHUNK_SIZE = 16`)* vs. *Option B (Hard caps/clamps on `CO2`/temperature without physical sinks, fixed Euler step, keep `CHUNK_SIZE = 64`)*.
- **Analytical Reasoning:** Hard caps destroy climate-biosphere feedbacks (like GOE methane cooling or greenhouse transitions), whereas a temperature-dependent silicate weathering sink $-\gamma_w [\text{CO}_2] e^{(T - T_0)/T_w}$, gravity-scaled $\text{H}_2$ escape, and Clausius-Clapeyron $\text{H}_2\text{O}$ condensation cap establish a self-regulating habitable steady state while remaining toggleable (`weathering_enabled = false`) for exact closed-transport tests. Log-space updates $N_{t+1} = N_t \exp(\text{clamp}(r \Delta t_{\text{eco}}, -2.5, 1.5))$ guarantee positivity without Euler overshoot, and proportional cell-level demand scaling enforces strict substrate conservation regardless of species ordering.
- **Empirical Validation Plan:** Analytical steady-state check of weathering equilibrium; 5,000-tick closed vs. open-loop climate comparison; `64×32`, `128×64`, `256×128` sequential vs. `rayon` scaling benchmarks with `bit_identical_cbor = true`.
- **Decision:** Adopt **Option A**.
- **Consequences:** Long-horizon runs remain thermally and stoichiometrically bounded over thousands of ticks; parallel speedups hold on medium grids (`64×32`) as well as large grids; `weathering_enabled = false` preserves exact mass-conservation invariants for diffusion/advection unit tests.

---

## ADR-8: Including `SpeciesInteraction` in Lande–Fisher Selection and Comparing FD vs. SPSA Gradients

- **Status:** Accepted (Empirically benchmarked)
- **Context:** `step_cell_microevolution` previously differentiated only `EnvironmentInteraction::evaluate_fitness`. As a result, `ArmorInvestment`, `PredationEffort`, and defensive `BodyMass` incurred metabolic maintenance costs with zero selection benefit (`mean_armor = 0.000117`, `min_body_mass = 0.01`). Moreover, central finite differences (`CentralFiniteDiff`) required $1 + 2D$ fitness evaluations per deme per tick (27–31+ calls/deme/tick).
- **Mutually Exclusive Options Considered:**
  1. *Include `SpeciesInteraction` focal fitness alongside `EnvironmentInteraction`* vs. *Keep selection purely abiotic*.
  2. *Gradient estimation:* `CentralFiniteDiff` ($2D$ evaluations, exact axis-aligned partial derivatives) vs. `SpsaPerturbation` (Spall 1992; 2 antithetic Rademacher evaluations independent of dimension $D$) vs. *Hand-written analytical derivatives per adapter*.
- **Analytical Reasoning:** Hand-written analytical derivatives break port modularity (every pluggable adapter, including learned RL adapters, would have to supply custom Jacobians). Supporting both `CentralFiniteDiff` and `SpsaPerturbation` (paired with optional `microevolution_stride`) keeps `EnvironmentInteraction` and `SpeciesInteraction` completely black-box and pluggable while allowing a controlled accuracy-vs-throughput trade-off as trait dimensionality $D$ scales. Including `SpeciesInteraction` in focal fitness is mandatory for predation/defense coevolution.
- **Empirical Validation Plan:** Unit test proving defense/predation traits evolve positively under predation pressure; analytical Gaussian-optimum convergence and wall-clock speedup comparison between `CentralFiniteDiff` and `SpsaPerturbation`.
- **Decision:** Always include `SpeciesInteraction` (configurable via `include_species_interaction_gradient = true`), and expose `GradientEstimator::{CentralFiniteDiff, SpsaPerturbation}` plus `microevolution_stride` on `EvolutionConfig`.
- **Consequences:** Coevolutionary arms races (predation, armor, body-size diversification) emerge naturally; long-horizon 5,000-tick runs can use `SpsaPerturbation` or `microevolution_stride > 1` for major speedups without sacrificing black-box port generality.

---

## ADR-9: MTE / Allometric Parameter Reduction (`AllometricBaseParams`)

- **Status:** Accepted
- **Context:** Over 170 configurable and hardcoded constants across physics and biology adapters hindered interpretability, sensitivity analysis, and generality across body-size regimes.
- **Mutually Exclusive Options Considered:**
  1. *Keep independent per-pathway and per-biomechanics constants* vs. *Derive rates from 8 fundamental `AllometricBaseParams` grounded in the Metabolic Theory of Ecology (Brown et al. 2004; West, Brown & Enquist 1997) and Madingley-style universal scaling*.
- **Analytical Reasoning:** Under MTE, $B(M, T) = b_0 M^{3/4} e^{-E_a / (k_B T)}$ collapses metabolic rate, mass-specific generation rate ($\propto M^{-1/4}$), thermal inertia, dispersal speed, and optimal predator-prey body-mass ratios onto two physical master variables ($M, T$) and a single convex proteome/energy exponent $\gamma > 1$ preventing Darwinian Demons.
- **Empirical Validation Plan:** Multi-seed anti-demon ablation ($\gamma = 1.0$ vs. $\gamma = 1.75$) and verification of monotonic allometric scaling across 20 orders of magnitude in body mass.
- **Decision:** Introduce `AllometricBaseParams` on `GlobalParams` and refactor `BiochemicalEnvInteraction`, `EcologicalSpeciesInteraction`, and `BiomechanicsMigration` to derive biological rates from it.
- **Consequences:** Dramatic reduction in free biological constants; cross-scale coherence from bacteria to megafauna; enables clean sensitivity analysis in the thesis.

---

## ADR-10: Universal 13-Axis Biophysical Trait Space and Tier 1 Threshold Gating

- **Status:** Accepted
- **Context:** The original `CoreTrait` enum mixed prokaryote-specific pathways (`MethanogenesisEffort`, `AnoxygenicPhototrophy`) with vertebrate traits (`IntegumentArea`, `ArmorInvestment`) and bounded `BodyMass` to `[0.01, 500]`, preventing a single continuous simulation from spanning microbial origins to fish, terrestrial vertebrates, and endothermic fliers.
- **Mutually Exclusive Options Considered:**
  1. *Tier 1: Fixed universal 13-axis biophysical trait space (`LogBodyMass ∈ [-15, 5]`, redox/energy axes, `MediumAffinity ∈ [-1, 1]`, `EndothermyEffort`) with smooth biophysical threshold gating* (e.g., $\text{O}_2$ gating macrofauna, UV/gravity gating terrestrial life, aerodynamic loading gating flight).
  2. *Tier 2: Dynamic creation of new named/unlabeled `CustomTraitId` axes during macroevolution* (gene/module duplication).
- **Analytical Reasoning:** Hand-written biophysical rules cannot assign physical meaning to dynamically spawned unlabeled axes, and dynamic dimensionality breaks continuous phylogenetic distance alignment across extinct and extant taxa unless paired with an unlabeled learned interaction law. Tier 1 lets bacteria, pelagic macrofauna, terrestrial megafauna, and endothermic fliers occupy coordinates in one shared $\mathbb{R}^{13}$ manifold for post-hoc functional guild clustering, while keeping `CustomTraitId` intact for arbitrary-$D$ unlabeled RL experiments (ADR-13).
- **Empirical Validation Plan:** 5,000-tick `deep_time_biosphere_world` demonstrating sequential emergence of anaerobic microbes, oxygenic phototrophs, aquatic macrofauna, terrestrial fauna, and endothermic gliders/fliers in one run, verified by post-hoc `FunctionalGuildClassifier`.
- **Decision:** Adopt **Tier 1** (`CoreTrait` 13 universal axes + biophysical gating) for the mechanistic suite, preserving `CustomTraitId` for downstream extensibility and unlabeled RL.
- **Consequences:** Unifies microbial GOE and vertebrate exaptation into one evolutionary framework without discrete species tags.

---

## ADR-11: Distance-Based Phylogenetics on Live Trait Distributions (Hellinger / NJ vs. UPGMA)

- **Status:** Accepted
- **Context:** `PhylogeneticTree` previously stored only birth-time centroids, omitted standing trait variances, exported node lifespans instead of bifurcating branch lengths in `to_newick`, and lacked pairwise continuous-distribution distances or clustering algorithms.
- **Mutually Exclusive Options Considered:**
  1. *Distance metric:* Point-centroid Euclidean vs. `VarianceScaledEuclidean` vs. `Wasserstein2` vs. closed-form diagonal Gaussian `Hellinger` ($D_H = \sqrt{1 - e^{-D_B}}$ from Bhattacharyya divergence).
  2. *Clustering algorithm:* `UPGMA` (strict ultrametric clock) vs. `NeighborJoining` (additive, variable-rate trees; Saitou & Nei 1987).
- **Analytical Reasoning:** PBMA populations are Gaussian trait distributions $\mathcal{N}(\boldsymbol{\mu}_s, \text{diag}(\boldsymbol{\sigma}_s^2))$; point distances discard niche breadth, whereas `Hellinger` naturally accounts for both mean separation and variance divergence while guaranteeing $[0,1]$ metric axioms. Furthermore, evolutionary rates scale as $M^{-1/4}$ (violating UPGMA's molecular-clock assumption), making `NeighborJoining` theoretically superior.
- **Empirical Validation Plan:** Exact recovery test on 4-taxon additive trees, plus empirical comparison of `Hellinger`, `VarianceScaledEuclidean`, and `Wasserstein2` under both `NJ` and `UPGMA` via cophenetic correlation, normalized Robinson–Foulds distance against exact genealogy, Faith's PD, and convergent-evolution pair detection.
- **Decision:** Track live biomass-weighted $(\mu_s(t), \sigma_s^2(t))$ and cumulative phenotypic path length; fix bifurcating `to_newick`; implement all three metrics plus both `NeighborJoining` and `UPGMA` (with `Hellinger + NJ` as primary distance tree).
- **Consequences:** Enables direct quantitative comparison between true genealogical trees and trait-inferred phylogenies (detecting convergence and adaptive radiations).

---

## ADR-12: Strided, Phylogeny-Separated CBOR Traces (`TRACE_FORMAT_VERSION = 3`) and Streaming Metrics

- **Status:** Accepted
- **Context:** CBOR v2 re-serialized the entire growing `PhylogeneticTree` inside every single `TickSnapshot`, causing $O(T \cdot L)$ trace growth (`35 MB` for `16×10 × 200` ticks $\to$ `17.5–224 GB` at 100k ticks) and OOMing `read_trace_cbor`.
- **Mutually Exclusive Options Considered:**
  1. *Keep v2 per-tick embedded lineages* vs. *Introduce `TRACE_FORMAT_VERSION = 3` with `snapshot_stride` and a dedicated `TraceFrame::Phylogeny` frame written at trace end (plus streaming CSV in `EcologicalMetricsRecorder`)*.
- **Analytical Reasoning:** Since `PhylogeneticTree` is append-only/cumulative, writing it once at trace completion (or sparsely) eliminates $O(T \cdot L)$ duplication while preserving complete replay compatibility for `pbma-gui`.
- **Empirical Validation Plan:** Verify CBOR v3 round-trip fidelity and measure trace-file size reduction on 5,000-tick runs.
- **Decision:** Adopt `TRACE_FORMAT_VERSION = 3` with `CborTraceRecorder::with_stride` and streaming CSV support.
- **Consequences:** Multi-thousand-tick runs remain compact in disk and RAM while staying deterministic and GUI-replayable.

---

## ADR-13: Non-Deep-Learning Predictability-Reward RL on Arbitrary Unlabeled Traits

- **Status:** Accepted (Implemented & Empirically Benchmarked)
- **Context:** To replace hand-written `env -> species` and `species <-> species` interaction rules without relying on semantic trait labels, the user proposed rewarding agents by the **predictability of other RL agents' population/evolutionary behavior**.
- **Mutually Exclusive Options Considered:**
  1. *Reward formulation:* `RawPredictability` ($-\text{MSE}$ on peer changes) vs. `SurvivalOnly` vs. **`PredictiveInformation` + Homeostatic Survival** ($u_{\text{homeo}}(N_i) + \frac{1}{2}\sum_j \ln\frac{\sigma^2_{\text{marg}, j} + \epsilon}{\sigma^2_{\text{cond}, j} + \epsilon}$) paired with a minimal `ThermodynamicFloor` conservation constraint.
  2. *Non-DL policy parameterization:* **Bilinear Symmetric+Skew + NES** vs. **Random Fourier Features (RFF) + Linear Actor-Critic** vs. **CMAC Tile-Coded Q-Learning**.
- **Analytical Reasoning:**
  - *Reward:* Raw predictability suffers from a fatal **Dark Room / Extinction degeneracy**—driving peers to extinction ($0 \to 0$) or freezing all interaction yields zero prediction error and maximal reward. Maximizing **Predictive Information** (conditional vs. marginal log-variance ratio from an online RLS forward predictor, analogous to SMiRL/EMIX/Homeokinesis) combined with homeostatic survival rewards *non-trivial, law-like, predictable ecological coupling* and penalizes dead/frozen worlds.
  - *Algorithms:* Bilinear Symmetric+Skew enforces exact mass-conserving antisymmetry ($W_{\text{skew}} = A - A^\top$) by construction and scales effortlessly to arbitrary trait dimension $D$; RFF-AC lifts $(z_i, z_j, e)$ nonlinearly in closed pure-Rust microsecond operations; Tile-Q tests classic tabular non-DL RL over unlabeled trait-geometry invariants (`||z_i - z_j||`, dot product, biomass ratio, crowding) for discrete interaction modes.
- **Empirical Validation Plan:** Multi-seed reward ablation proving Dark Room collapse under `RawPredictability` vs. thriving coexistence under `PredictiveInformation`; head-to-head latency/coexistence/$R^2$ benchmark of `Bilinear-NES`, `RFF-AC`, and `Tile-Q`; generalization test across $D \in \{4, 8, 16\}$ unlabeled `CustomTraitId` dimensions.
- **Decision:** Implement all three non-DL RL controllers (`bilinear`, `rff_ac`, `tile_q`) behind `EnvironmentInteraction` / `SpeciesInteraction` over arbitrary unlabeled trait vectors with `ThermodynamicFloor` + `RLS` Predictive Information, and compare them empirically.
- **Consequences:** Demonstrates rule-free emergent ecological interactions on unlabeled traits in pure safe Rust (`#![deny(unsafe_code)]`) at microsecond latency—bridging Stage 1's `pbma-laya` failure directly into viable lightweight adaptive controllers.

---

## ADR-14: Deferring Deep RL (Deep Sets / Pairwise GNN + Forward World Model) to Future Work

- **Status:** Deferred (Kernel Ports Prepared Now)
- **Context:** Full multi-agent deep reinforcement learning (permutation-invariant Deep Sets / GNN message passing over variable species counts $S$, coupled with neural forward world models and CTDE PPO/ES) requires significant GPU/training infrastructure and hyperparameter tuning beyond the current bachelor-thesis implementation scope.
- **Mutually Exclusive Options Considered:**
  1. *Implement full `burn`/`candle` neural MARL trainer now* vs. *Defer Deep RL training to future work while preparing zero-compromise `pbma-core` ports now and validating the predictability-reward hypothesis via fast non-DL RL (ADR-13)*.
- **Analytical Reasoning:** Non-DL RL (`Bilinear-NES`, `RFF-AC`, `Tile-Q`) tests the exact same mathematical core (unlabeled traits + RLS Predictive Information + Dark Room avoidance + conservation floor) cleanly in pure Rust with deterministic sub-millisecond execution. Meanwhile, exposing sequential `&mut` policy accessors between ticks on `TickDriver` (`env_interaction_mut`, `species_interaction_mut`, `migration_mut`), stateless `CellRng`, and neighbor-biomass visibility on `CellContext` ensures future Deep RL / `burn` chunk-batched networks can drop in without rewriting `pbma-core`.
- **Decision:** Defer Deep RL implementation to future work; prepare `pbma-core` ports now and document the exact Deep Sets + PMI world-model blueprint in the thesis roadmap.
- **Consequences:** Keeps the workspace dependency-lean, reproducible on CPU in seconds, and strictly verified while preserving a clean upgrade path for neural MARL.
