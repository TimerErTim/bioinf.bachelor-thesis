# Audit: Brainstorm Appropriateness, Implementation Accuracy, and Thesis Integration

**Reviewed Target:** [`docs/BRAINSTORM_ARCHIVE.md`](./BRAINSTORM_ARCHIVE.md) against `crates/pbma-core`, `crates/pbma-sim`, `runnables/`, `experiments/`, `docs/ADRS.md`, `bib.yaml`, and `thesis/`.  
**Review Date:** 2026-12-04  
**Related Review:** [`docs/THESIS_REVIEW.md`](./THESIS_REVIEW.md) (focuses independently on thesis structure, prose hygiene, and planned revisions).

---

## 1. Executive Summary & Scorecard

Overall, the technical substance of [`docs/BRAINSTORM_ARCHIVE.md`](./BRAINSTORM_ARCHIVE.md) was **highly appropriate** for rescuing the PBMA framework from parameter bloat, greenhouse runaway, and trait fragmentation while keeping scope realistic for a bachelor's thesis (notably deferring Deep RL in ADR-14). **Kernel and mechanistic implementation (`pbma-core` and `pbma-sim` adapters)** achieved **high fidelity**, delivering closed biogeochemistry, universal 13-trait scaling, SPSA gradients, distance-based phylogenetics, strided CBOR v3 traces, and machine-precision analytical checks (`R² = 0.9999996` diffusion, `2.16e-15` max mass error).

By contrast, **non-DL RL evaluation quality (`crates/pbma-sim/examples/eval_rl_and_methods.rs`) and final thesis integration (`thesis/chapters/*.typ`) show significant accuracy and rigor defects**: asymmetric train-vs-eval metric reporting for `Bilinear-NES`, an untrained `BilinearNesAdapter` environment partner for `TileCoded-Q`, buggy policy updates in `RffActorCriticAdapter`, mischaracterized negative interaction matrix entries, conflicting ADR numbers across thesis chapters (`ADR-7..14` in `methodology.typ`/`appendix.typ` vs. `implementation.typ`), stale legacy trait names in `results.typ`, unreferenced equations, and conflated single-pass vs. 10-seed numbers in `conclusion.typ`.

| Brainstorm Section | Brainstorm Appropriateness | Code & Experiment Accuracy | Thesis Integration Quality | Overall Rating |
| --- | --- | --- | --- | --- |
| **§1–§2: Baseline Fixes & 5,000-Tick Scaling** | High | High *(with double $M^{-1/4}$ scaling & transient upper guilds)* | Medium-High *(honest `locomotor_power` caveat; misses double $M^{-1/4}$ & transient-vs-final distinction)* | **Strong** |
| **§3: Thesis & Bibliography Audit** | High | N/A | Medium *(surface errata fixed, `bib.yaml` clean; ADR leaks, unreferenced eqs, stale trait names, H1/H3 spin remain)* | **Needs Revision** |
| **§4: MTE Parameter Reduction (`AllometricBaseParams`)** | High | High *(clean 8-param core; ~30 proportionality constants remain in `pbma-sim`)* | Medium *(equation in `methodology.typ` omits `0.65 * (sum w)^gamma`; params split into Appendix)* | **Solid** |
| **§5: Universal 13-Axis Trait Space & Tier-1 Gating** | Very High | High *(exact 13-axis manifold + Tier-1 gates; disruptive split skips `CustomTraitId`)* | Medium *(prose in `methodology.typ`; exact formulas missing; legacy names leak in `results.typ`)* | **Solid** |
| **§6: Distance-Based Phylogenetics** | High | High *(clean NJ/UPGMA, Hellinger/$W_2$/VarScaled, RF, Faith's PD; lacks random null baseline)* | Medium *(empirically shown, but closed-form distance math missing & high RF lacks null model)* | **Strong** |
| **§7: Predictability-Reward RL & ADR-14 Deferral** | High scope judgment *(3 algos stretched validation)* | Low-Medium *(clean `OnlineRlsPredictor`/`ThermodynamicFloor`/`Bilinear-NES`, but `eval_rl_and_methods.rs` & `rff_ac.rs` have serious comparability/update bugs)* | Low-Medium *(under-specified setup; `results.typ` misreads all-negative matrix as mutualistic/competitive)* | **Flawed / Partial** |
| **ADR Documentation (`docs/ADRS.md`)** | High | High *(ADRs 7–14 recorded with options & reasoning)* | Poorly isolated *(raw ADR IDs leak into thesis body with off-by-one numbering in `implementation.typ`)* | **Good Docs / Leaky Prose** |

---

## 2. Detailed Evaluation by Brainstorm Section

### 2.1 Sections 1 & 2: Shortcomings of the Refactored Baseline & Long-Horizon Scaling

#### Appropriateness
Diagnosing selection blindness, non-conservative detritus, greenhouse runaway, Euler overshoot, substrate double-dipping, and `CHUNK_SIZE = 64` chunk starvation addressed every root blocker to long-horizon stability. Leaving `MigrationPolicy` out of local single-cell Lande gradients (and explicitly documenting the resulting passive-gliding-without-powered-flight boundary) was also an appropriate scope boundary for local cell parallelism.

#### Implementation Accuracy & Code Quality
- **Closed biogeochemistry (`crates/pbma-core/src/environment.rs` L194–235):** Temperature-dependent silicate weathering (`weathering_enabled`, `silicate_weathering_rate`), gravity-scaled `H2` escape (`h2_escape_rate`), and Clausius–Clapeyron `H2O` condensation (`h2o_saturation_cap`) are cleanly implemented without allocating in hot loops. `derive_wind` (`L285–316`) normalizes pressure gradients by `p_center.max(1.0)`.
- **Substrate & integration invariants (`crates/pbma-core/src/world.rs`):** Phase 2a–2b (`L684–844`) prorates multi-species substrate demand proportionally before integration (`ratios_core`, `ratio_om`), integrates biomass via `(r_scaled * dt_eco).clamp(-2.5, 1.5).exp()` (`L808`), and enforces `extinction_floor = 1e-4` (`evolution.rs` L95). `BiochemicalEnvInteraction` (`crates/pbma-sim/src/biochemistry.rs` L256–259) returns detritus strictly on `net_rate < 0.0`.
- **Chunking & gradients (`crates/pbma-core/src/grid/storage.rs` L10, `evolution.rs` L46 & L418–595):** `DEFAULT_CHUNK_SIZE = 16` unlocks parallel speedup on `64 × 32` (`3.57x` FD) through `256 × 128` (`2.93x` SPSA) with byte-identical CBOR traces (`summary.json` / `eval_evolution.rs`). `SpeciesInteraction::evaluate_focal_rate` enters Lande selection gradients alongside `SpsaPerturbation`, and `AnalyticalValidationReport` verifies Moore diffusion (`R² = 0.9999996`, mass err `2.16e-15`), weathering equilibria (`9.971`/`9.989` vs `10.000`), and Chapman `O3` (`0.68%` error).
- **CBOR v3 striding (`crates/pbma-core/src/snapshot.rs` L24, L421):** Separating `TraceFrame::Phylogeny` to trace end and adding `with_stride` reduced a 5,000-tick `12 × 8` trace from `328.2 MB` projected unstrided to `19.8 MB` (`16.6x` savings in `deep_time_summary.json`).

**Concrete Implementation Flaws Found:**
1. **Unintended double $M^{-1/4}$ scaling on macroevolution:** `BiochemicalEnvInteraction::evaluate_fitness` (`biochemistry.rs` L112, L244) scales `out.net_per_capita_growth` ($r$) by `allom.mass_specific_rate(log_mass, t_body)` ($\propto M^{-1/4}$). Subsequently, `step_cell_microevolution` (`evolution.rs` L248, L315, L530) differentiates $r$ ($\partial r / \partial z_k$, which already contains $M^{-1/4}$) and multiplies *again* by `effective_traits.allometric_generation_rate()` ($\propto M^{-1/4}$). For microbes (`log_body_mass = -12`), $10^0 = 1$, so this cancels; for a `1 kg` animal (`log_body_mass = 0`), microevolution slows by $M^{-1/2} = 10^{-6}$ instead of $M^{-1/4} = 10^{-3}$, severely suppressing macrofaunal adaptation in 5,000-tick runs.
2. **SPSA curvature averaging and missing custom-trait curvature (`evolution.rs` L514–593):** In `GradientEstimator::SpsaPerturbation`, `curv_num / (eps_mag * eps_mag * active_dims)` (`L525`) estimates the *dimension-averaged* Hessian trace $\mathrm{Tr}(H)/D$ and applies it uniformly to every `CoreTrait`, coupling strong thermal curvature (`OptimalTemperatureK`) into flat or weakly curved axes (`SurfaceExchange`). Custom traits in both `CentralFiniteDiff` (`L411–414`) and `SpsaPerturbation` (`L589–592`) skip curvature adaptation altogether.
3. **Rapid cap saturation & transient (not persistent) higher guilds in DeepTime:** `deep_time_biosphere_world` (`crates/pbma-sim/src/experiments.rs` L663) sets `max_live_species = 28`, which already reaches `gamma = 27` by `t = 50` (`deep_time_summary.json` L50). Inspecting all 101 sampled rows in `experiments/evolution_eval/deep_time_summary.json` shows that `TerrestrialMacrofauna` appears in `30/101` samples (`t = 1350..2950`, max `45.84`) and is **`0.0` at `t = 4999`**, while `EndothermicFlier` appears in only `4/101` samples (`t = 1650..2500`, max `4.29`). Only `4` of the `7` guilds survive at `t = 4999` (`[0.25, 56.26, 202.20, 24.36, 8.07, 0.0, 0.0]`), and `10,000–100,000` tick horizons were never benchmarked.
4. **`pbma-gui` still lacks interactive phylogeny inspection:** `runnables/pbma-gui/src/main.rs` compiles against v3 traces (`model.rs`), but phylogenetic tree visualization and RL graph inspection remain unimplemented (`docs/ROADMAP.md` L40–41).

#### Thesis Integration Quality
- `results.typ` (`tbl:analytical-baselines`, `@fig:deep-time`, `@tbl:evo-bench`, `@fig:scaling-gradients`) reports analytical checks, `CHUNK_SIZE = 16` scaling, `16.6x` CBOR savings, and the honest `locomotor_power` decline (`0.307 -> 0.109`) well.
- However, `results.typ` L478 and `conclusion.typ` L28 write *"all 7 functional guilds ... emerge"* without noting that terrestrial macrofauna and endothermic fliers were transient mid-run populations extinct before `t = 4999`, and `methodology.typ` L74 omits the double $M^{-1/4}$ coupling inside $r$.

---

### 2.2 Section 3: Thesis & Bibliography Audit Findings

#### What Was Successfully Fixed
1. Duplicate `#include "chapters/conclusion.typ"` removed from `thesis/main.typ`.
2. `tbl:laya-eval-dataset` (`results.typ` L748–753) fixed (missing `Oracle RF` latency cell added), raw-backtick `#num(...)` bugs and Typst `#show: format-table(...)` syntax errors fixed.
3. Missing bibliography entries from the brainstorm (`@src:huey-slatkin-1976`, `@src:huey-kingsolver-1989`, `@src:berseth-2021-smirl`, `@src:suri-2022-emix`, `@src:jaques-2019-social-influence`, `@src:ay-2008-predictive-info`, `@src:der-martius-2012-playful`, `@src:brown-2004-mte`, `@src:saitou-nei-1987-nj`, `@src:faith-1992-pd`, `@src:spall-1992-spsa`, `@src:bhattacharyya-1943`, etc.) were all added; automated key parity check confirms **0 missing keys** in `bib.yaml` (only `src:coronavirus-pictogram` remains intentionally reserved for `presentations/midterm.typ`).
4. Added 10-seed replication (`seeds 42..51`), anti-demon ablation (`gamma = 1.75 vs 1.00`), analytical verification, 5,000-tick deep time, phylogeny study, non-DL RL study, explicit `JevK5` clarification (`methodology.typ` L132), and HGT clarification (`methodology.typ` L87).

#### Remaining Defects in the Thesis Writeup (Confirmed Independently)
1. **Engineering & ADR Leaks With Cross-Chapter Numbering Contradictions:** `ADR-1..ADR-14` appear repeatedly in prose across `methodology.typ`, `implementation.typ`, `results.typ`, `conclusion.typ`, and `appendix.typ`. Worse, **`implementation.typ` (L54–63) disagrees with `docs/ADRS.md`, `methodology.typ` (L153), `results.typ` (L206/459/519/588), and `appendix.typ` (L57–88)** on ADR numbering:
   - `implementation.typ` assigns closed abiotic cycles to `(ADR-7, ADR-8)`, `16x16` chunks + SPSA to `(ADR-9, ADR-10)`, `AllometricBaseParams` + 13 traits to `(ADR-11)`, phylogenetics + CBOR v3 to `(ADR-12, ADR-13)`, and `TickDriver` RL ports to `(ADR-14)`.
   - `ADRS.md` and `appendix.typ` assign closed loops + `CHUNK_SIZE = 16` to `ADR-7`, `SpeciesInteraction`/SPSA to `ADR-8`, `AllometricBaseParams` to `ADR-9`, 13 traits to `ADR-10`, phylogeny to `ADR-11`, CBOR v3 to `ADR-12`, non-DL RL to `ADR-13`, and Deep RL deferral to `ADR-14`.
2. **Stale Pre-Refactor Trait Names in `results.typ` & `eval_evolution.rs`:** Although scenarios now use `CoreTrait`, `results.typ` still uses legacy trait identifiers in prose and table headers: `methanogenesis_effort`, `oxygenic_phototrophy`, `anoxygenic_phototrophy`, `oxidative_defense` (`L210`), `mean_oxd`, `mean_oph`, `mean_mth`, `mean_aer` (`L295–296`), and `integument_area` / `armor` (`L360–403`), mirroring legacy JSON keys in `eval_evolution.rs`.
3. **Orphaned Equations and Missing Cross-References:** Of seven numbered equations in `methodology.typ` (`@eq:mte-metabolic-rate`, `@eq:exp-biomass-update`, `@eq:lande-selection`, `@eq:spsa-gradient`, `@eq:beta-gamma-alpha-relation`, `@eq:shannon-diversity`, `@eq:simpson-diversity`, `@eq:predictive-info-reward` — actually 8 labeled equations), **only `@eq:beta-gamma-alpha-relation` is referenced anywhere** (`methodology.typ` L112). `@fig:architecture-pipeline` is never referenced inside `implementation.typ`. Neither MTE, Lande's equation, nor Hellinger distance is cross-referenced back to `foundation.typ`.
4. **Inconsistent $\beta$-Diversity Definition:** `introduction.typ` (`L26`, `L61–79`, `@tbl:example-beta-gamma-alpha-calculation`) defines $\beta$-diversity as pairwise unique-species difference between ecosystems, whereas `foundation.typ` (`L97`) and `methodology.typ` (`L112–115`) define Whittaker's multiplicative $\beta = \gamma / \alpha$.
5. **Single-Pass vs. 10-Seed Conflation in `conclusion.typ` & `results.typ`:**
   - `conclusion.typ` L28 states: *"Across 10 random seeds, hyperoptimal habitats yielded 13.8x greater final biomass while heterogeneous harsh terrains sustained 3.65x higher spatial turnover (beta = 9.18 vs. 2.51) and more speciation events (72 vs. 47)"*. Checking `experiments/evolution_eval/summary.json` shows `13.8x` (`15335.39 / 1111.18`), `9.18 vs. 2.51`, and `72 vs. 47` all come from the **single-pass `16 × 10` run**, whereas the **10-seed `12 × 8` run (`multiseed`)** yielded `15.39x` biomass (`9993.44 / 649.50`) and `3.85x` turnover (`8.47 ± 0.68` vs `2.20 ± 0.09`).
   - Similarly, `results.typ` L206 attaches `47.98 ± 4.27 O2` (from `multiseed` using `early_earth_goe_world` with both `methanogen` and `anoxyphoto` seeds) right after a section whose single-pass `run_goe_emergence` (`eval_evolution.rs` L576–625) seeds *only* `methanogen`.
6. **Hypothesis Verdict Rigor & Vacuous Multi-Seed Test:**
   - **H1** predicts $\beta \to 1$, yet measured $\beta = 2.51$ (`2.20 ± 0.09` across 10 seeds), and `results.typ` L155 still declares *"H1 confirmed"*.
   - **H3** (`hyperoptimal > harsh` $\gamma$) yields `40 vs 39` (`40.0 ± 0.0` vs `39.9 ± 0.32` across 10 seeds) because `eval_evolution.rs` L529 & L1081–1082 set `max_live_species = 40`, and prose redefines H3 post hoc to *"confirmed for divergence rate"*.
   - **H4** (`introduction.typ` L128) is missing from `Conclusion` L28's explicit hypothesis list (`Hypotheses H1--H3`).
   - In `eval_evolution.rs` L1269, the 10-seed anti-demon ablation runs `EvolutionConfig::disabled()` across `seed 42..51` on an identical world, yielding zero true stochastic variation (`sd = 2.4e-13..1.5e-14` floating-point noise only).
7. **Inverted Narrative Flow in `results.typ`:** `introduction.typ`, `methodology.typ`, and `conclusion.typ` present **Stage 1 (`laya-rs`) -> Stage 2 (MTE + Universal Kernel + RL)** as the causal story, whereas `results.typ` puts Stage 2 first (`L39–590`) and buries Stage 1 at the end (`L592–852`).

---

### 2.3 Section 4: Parameter Reduction via Metabolic Theory (`AllometricBaseParams`)

- **Appropriateness:** High. Anchoring turnover, thermal kinetics, trophic efficiency, predator-prey size ratio, dispersal scaling, and allocation convexity in `AllometricBaseParams` aligns PBMA with MTE (`Brown et al. 2004`) and Madingley (`Harfoot et al. 2014`).
- **Implementation Accuracy (`crates/pbma-core/src/model/params.rs` L33–100, `species.rs` L744–760):**
  - All 8 fields and formulas (`boltzmann_factor`, `mass_specific_rate`, `thermal_inertia_factor`, `dispersal_speed_factor`, `optimal_prey_log_mass`) are cleanly implemented and wired into `biochemistry.rs`, `ecology.rs`, and `biomechanics.rs`.
  - Caveats: (a) `CoreTraits::allometric_generation_rate` (`species.rs` L518–520) hardcodes $M_0 = 10^{-12}$ without temperature or `metabolic_norm_b0`; (b) `biochemistry.rs` still retains ~30 empirical rate/stress pre-factors (justified for calibration, though not zero-constant pure physics); and (c) `TraitVector::proteome_cost` (`species.rs` L744–760) actually computes `0.35 * sum_pow + 0.65 * total_sum.powf(g)` with unequal trait weights `(1.0, ..., 0.85, 0.25, 0.50, 0.40, 0.65)`.
- **Thesis Integration:**
  - `methodology.typ` L102 writes $C_{\mathrm{maint}} = \sum_k \alpha_k w_k^\gamma$, which **inaccurately omits the dominant $0.65 (\sum_k w_k)^\gamma$ cross-pathway coupling term** actually implemented in `species.rs` L759 (essential because $(\sum w_k)^\gamma$ creates the cross-pathway penalty between equal-magnitude pathways).
  - `methodology.typ` L30–34 refers to the eight parameters without listing them (`appendix.typ` `tbl:allometric-params` holds the table) and uses $\gamma$ for both `allocation_convexity_gamma` (`L102`) and $\gamma$-diversity (`L114`).

---

### 2.4 Section 5: Universal Biophysical Trait Space & Tier-1 Threshold Gating

- **Appropriateness:** Very high. Replacing taxon-specific traits with 13 universal axes (`LogBodyMass ∈ [-15, 5]` .. `MediumAffinity ∈ [-1, 1]`) and reserving `CustomTraitId` for RL rather than ad-hoc Tier-2 biophysical invention is clean and coherent.
- **Implementation Accuracy (`crates/pbma-core/src/model/species.rs` L49–559, `biochemistry.rs` L80–129, `analysis.rs` L13–133):**
  - All 13 traits, bounds, distance scales, `glide_factor`, smooth Tier-1 gates (`macro_gate`, `o2_avail`, `gravity_cost`, `habitat_mismatch`, `uv_exposure`), and post-hoc `FunctionalGuildClassifier` (7 guilds) match the brainstorm accurately.
  - Gap: `step_macroevolution` (`evolution.rs` L739–746, L769–905) inspects only `CoreTrait::ALL` for `DisruptiveSelection` variance thresholds, ignoring `CustomTraitId` slots.
- **Thesis Integration:**
  - `methodology.typ` L38–53 describes the 13 traits and Tier-1 vs. Tier-2 rationale clearly, but omits explicit equations for Tier-1 gates and guild thresholds, omits a cross-scale archetype vector comparison table (bacterium vs. fish vs. dinosaur vs. bird), and suffers from legacy trait names in `results.typ`.

---

### 2.5 Section 6: Distance-Based Phylogenetics

- **Appropriateness:** Very high. Live Gaussian `(current_traits, current_variance)` tracking paired with Bhattacharyya/Hellinger distance and `NeighborJoining` (which relaxes UPGMA's equal-clock assumption violated by $M^{-1/4}$) is theoretically tight and empirically validated (`r = 0.956` vs. UPGMA `0.839` at `5,000` ticks).
- **Implementation Accuracy (`crates/pbma-core/src/phylogeny.rs` L57–1532, `evolution.rs` L1062–1187):**
  - Law-of-total-variance aggregation across within-cell and between-cell variance, cumulative phenotypic path tracking, bifurcating `to_newick`, `VarianceScaledEuclidean`, `Hellinger`, `Wasserstein2`, `build_neighbor_joining`, `build_upgma`, `cophenetic_correlation`, `robinson_foulds_distance`, `faith_pd`, `mean_pairwise_distance`, and `detect_convergent_pairs` are cleanly implemented in safe Rust and thoroughly unit-tested.
  - Note: `distribution_distance` (`phylogeny.rs` L834) averages per-axis Bhattacharyya terms (`acc / d_f64`) inside $D_H = \sqrt{1 - \exp(-D_B / D)}$ rather than summing across all $D$ dimensions (which avoids exponential saturation to `1.0` in 13D), and `phylogeny_study.json` lacks a random-tree null distribution for normalized RF (`0.89–1.00`), leaving topological claims uncalibrated.
- **Thesis Integration:**
  - `@tbl:phylogeny-study` and `@fig:distance-phylogeny` communicate NJ vs. UPGMA and convergence (`archean_s8` vs `archean_s47`, `9986` ticks, `D_H = 0.0144`) effectively, but `foundation.typ` and `methodology.typ` omit the explicit equations for all three continuous distribution metrics.

---

### 2.6 Section 7: Rule-Free RL via Predictability Rewards & ADR-14 Deferral

#### Appropriateness
The theoretical formulation—SMiRL/EMIX/Social Influence/Homeokinesis, explicit recognition of Dark Room extinction degeneracy, `ThermodynamicFloor`, pure-Rust non-DL evaluation, and ADR-14 deferral of Deep RL with `&mut TickDriver` ports—is a genuine conceptual highlight of the brainstorm. Practically, implementing **three** full RL architectures (`Bilinear-NES`, `RFF-AC`, `Tile-Q`) alongside `OnlineRlsPredictor` under tight time led to uneven verification in the benchmark harness.

#### Implementation Accuracy & Code Quality
- **Strong Core Modules:**
  - `OnlineRlsPredictor` (`crates/pbma-sim/src/rl/predictor.rs` L201–236): SPD-preserving Sherman–Morrison RLS update (scalar contraction + isotropic leak `1e-4`), Welford variance, Predictive Information, tested over `5,000` rank-deficient steps (`r2 > 0.9`).
  - `ThermodynamicFloor` (`crates/pbma-sim/src/rl/conservation.rs`): enforces $\eta \le 0.35$ and exact trophic mass balance.
  - `UnlabeledStateEncoder` (`crates/pbma-sim/src/rl/mod.rs` L117–228) and `BilinearNesAdapter` (`bilinear.rs`): key-blind over `CustomTraitId`, zero hot-loop allocations, enforces $W_{\mathrm{sym}} + (A - A^\top)$ conservation by construction.
- **Serious Defects in Competitors & Evaluation (`crates/pbma-sim/src/rl/{rff_ac,tile_q}.rs`, `examples/eval_rl_and_methods.rs`):**
  1. **Asymmetric Train-vs-Eval Metric Reporting (`eval_rl_and_methods.rs` L843–887):** `eval_bilinear` trains `BilinearNesAdapter` via `train_episode_nes` for `35` ticks × `10` generations × `4` pairs (`3,150` rollout ticks), then runs a held-out evaluation rollout (`seed + 100`, `40` ticks), **but copies `rep.final_metrics` (`predictive_info`, `predictor_r2`, `homeostatic_survival`) from the last training epoch (`L884`) instead of running RLS diagnostics on the held-out rollout!** Only `total_biomass` and `shannon` come from held-out eval. Meanwhile `RffActorCriticAdapter` (`L902–950`) and `TileCodedQAdapter` (`L952–1005`) are evaluated online from random initialization with zero offline training epochs, making `@tbl:rl-study` fundamentally non-comparable.
  2. **Untrained Partner Environment Bug for `TileCoded-Q` (`eval_rl_and_methods.rs` L965–970):** `TileCodedQAdapter` implements only `SpeciesInteraction`, so `eval_tile_q` passes an **untrained random `BilinearNesAdapter::new`** as `EnvironmentInteraction`, handicapping `TileCoded-Q` relative to the self-paired controllers.
  3. **Actor-Critic Update Bugs in `RffActorCriticAdapter` (`crates/pbma-sim/src/rl/rff_ac.rs` L256–268):**
     - `theta_pair_sym[m] += 0.5 * lr_a * adv * phi_m` (`L263–264`) omits the score-function gradient factor `(action - mean)` entirely.
     - Both `theta_pair_sym` and `theta_pair_pred` (`phi_m`) are updated using **1-species `prev.rff_env`** features (`L253`) rather than the pairwise `omega_pair` RFF vector actually used inside `interact()` (`L419–436`).
     - Similarly, `TileCodedQAdapter::update_from_world` (`tile_q.rs` L266–327) updates Q-tiles against only the single highest-biomass peer per cell rather than all interacting pairs.
  4. **Mild Ablation Contrast & Misinterpreted Matrix (`experiments/methods_eval/rl_study.json` L9–91, L255–314):**
     - Because `ThermodynamicFloor` (`cap_env_growth`) and `BilinearNesAdapter`'s positive `env_bias = 0.2` bound short 45-tick fixed-trait rollouts near carrying capacity, `RawPredictability` never collapses (`biomass = 1822.0 ± 39.8`, `R² = 0.788` vs. `PredictiveInformation`'s `1774.4 ± 31.3`, `R² = 0.826`).
     - In `learned_interaction_matrix` (`rl_study.json` L264–313), **every single off-diagonal entry is negative** (`-0.01099` to `-0.00314`), because `BilinearNesAdapter::evaluate_focal_rate` (`bilinear.rs` L304) includes diagonal self-crowding (`-0.03 * 16 * 0.16 / 16 = -0.0048`), shifting net focal rates downward. While asymmetric predation still creates row/column asymmetry (`matrix[4][2] = -0.0110` vs `matrix[2][4] = -0.0041`), claiming in `results.typ` L590 that it *"recovers asymmetric mutualistic/competitive biomass couplings"* contradicts the actual negative matrix entries.

#### Thesis Integration Quality
- `methodology.typ` L136–150 introduces Eq. `predictive-info-reward` cleanly, but omits definitions of observations (`ENV_FEATURE_DIM = 9`), actions, `u_homeo(N_i)`, RLS target `[delta_peer, delta_self]`, and `ThermodynamicFloor`.
- `results.typ` L521–591 omits the entire experimental protocol (`4 × 4` grid, 6 sinusoidal `custom_only` species, `EvolutionConfig::disabled()`, 40–45 ticks) and pairs a `> 250,000x` speedup headline against `laya-rs` despite comparing 16-cell linear dot products to a 421M-parameter ModernBERT transformer.

---

## 3. ADR Log & Ancillary Docs Consistency (`docs/`)

- `docs/ADRS.md` (ADR-7 through ADR-14) is crisp, matches the brainstorm choices accurately, and articulates mutually exclusive alternatives, analytical reasoning, and validation plans clearly.
- Minor drift across `docs/`:
  - `docs/ARCHITECTURE.md` L120–126 summarizes ADR-1–14 accurately.
  - `docs/EVOLUTION_DESIGN.md` L83 still refers to `TRACE_FORMAT_VERSION = 2` for GUI sync.
  - `docs/ROADMAP.md` L58 leaves Milestone 3 (`Full thesis experiment runner & figure generation`) unchecked despite `eval_evolution.rs` and `eval_rl_and_methods.rs` having run.

---

## 4. Prioritized Actionable Remediation Checklist

1. **Fix RL Experiment Fairness & Bugs (`crates/pbma-sim/examples/eval_rl_and_methods.rs`, `src/rl/rff_ac.rs`):**
   - Measure `Bilinear-NES`'s `predictive_info`, `predictor_r2`, and `homeostatic_survival` on the **held-out evaluation rollout** rather than `rep.final_metrics` from training.
   - Give `TileCoded-Q` a consistent trained (or fixed analytic) `EnvironmentInteraction` partner, fix `RffActorCriticAdapter`'s score-function/pairwise-feature update bug, export RL learning curves, and report zero-self-limitation net pairwise coupling (`evaluate_focal_rate` minus `-0.03 * amt * ...`) if plotting positive/negative mutualism vs. competition.
2. **Audit Double $M^{-1/4}$ Microevolution Scaling (`evolution.rs` vs. `biochemistry.rs`):**
   - Decide whether $M^{-1/4}$ belongs inside `mass_specific_rate` on $r$ or inside `step_cell_microevolution`, document the exact effective exponent cleanly in `methodology.typ`, and check if fixing single-power $M^{-1/4}$ allows `TerrestrialMacrofauna` and `EndothermicFlier` to persist to `t = 4,999` in `deep_time_biosphere_world`.
3. **Add Random-Tree Phylogeny Null Model & Raise Hyperoptimal vs. Harsh Cap:**
   - As also flagged in `docs/THESIS_REVIEW.md`, raise `max_live_species` above `40` so H3 is unclipped, add a random-tree null baseline for normalized RF (`0.89–1.00`), and drop `seed` sweeps on deterministic `EvolutionConfig::disabled()` runs unless initial perturbations actually vary.
4. **Sanitize Thesis Writeup (`thesis/chapters/*.typ`):**
   - Strip raw `ADR-7..ADR-14` citations and `implementation.typ` numbering inconsistencies from main text (replacing with scientific *"Design Alternatives"*), reconcile single-pass `16 × 10` vs. 10-seed `12 × 8` statistics in `conclusion.typ` and `results.typ`, update all legacy trait names in `results.typ`, unify $\beta = \gamma / \alpha$ with `introduction.typ`, explicitly label all H1–H4 verdicts honestly, cross-reference `@eq:*` and `@fig:architecture-pipeline`, write out the full `0.35 sum + 0.65 (sum w)^gamma` proteome formula and distribution distances in `methodology.typ`, and specify the exact RL setup & Stage 1 -> Stage 2 narrative order.
