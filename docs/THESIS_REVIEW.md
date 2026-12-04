# Unified Thesis Review, Brainstorm Audit & Revision Plan

**Scope:** [`docs/BRAINSTORM_ARCHIVE.md`](./BRAINSTORM_ARCHIVE.md), [`docs/ADRS.md`](./ADRS.md), `crates/pbma-core`, `crates/pbma-sim`, `runnables/`, `crates/pbma-sim/examples/eval_*.rs`, `experiments/`, `bib.yaml`, `thesis/main.typ`, `thesis/chapters/*.typ`, and `thesis/figures/*.typ`.  
**Cross-Reference:** Synthesizes the manuscript revision plan with the code, ADR, and brainstorm fidelity audit ([`docs/BRAINSTORM_AUDIT.md`](./BRAINSTORM_AUDIT.md)).

## Locked-In Decisions

1. **Pretrained decision-model (`laya-rs`) placement:** Keep the `laya-rs` evaluation in `Results`, placed immediately **before** the predictability-reward RL section so the narrative flows linearly: *pretrained model fails on latency, calibration, and label-coupling -> lightweight rule-free predictability RL partly succeeds*.
2. **Code, RL & experiment fixes before re-runs:** Fix the RL evaluation comparability defects and controller bugs (`eval_rl_and_methods.rs`, `rff_ac.rs`, `tile_q.rs`, unbiased pairwise coupling matrix probe), audit the unintended double $M^{-1/4}$ scaling in `BiochemicalEnvInteraction` + `step_cell_microevolution`, add per-species/guild time-series exports, RL learning curves, and a phylogeny random-tree null model, then re-run experiments so all thesis figures and tables reflect verified data.
3. **Species cap (`max_live_species`):** Raise the species cap in the evaluation scenarios (`hyperoptimal_vs_harsh_worlds` and `deep_time_biosphere_world`) so global richness $\gamma$ is no longer clipped at `40` vs. `39` (making Hypothesis H3 genuinely testable) and higher guilds in deep time have room to stabilize, then re-evaluate.
4. **Separate Discussion chapter:** Promote discussion, hypothesis verdicts (`H1`–`H4`), biological/methodological interpretation, and threats to validity into a dedicated `Discussion` chapter before `Conclusion & Future Work`.

---

## 1. Brainstorm Fidelity Scorecard & Prioritized Verdict

### 1.1 Alignment Against [`docs/BRAINSTORM_ARCHIVE.md`](./BRAINSTORM_ARCHIVE.md)

| Brainstorm Section | Brainstorm Appropriateness | Code & Experiment Accuracy | Thesis Integration Quality | Overall |
| --- | --- | --- | --- | --- |
| **§1–§2: Baseline Fixes & 5,000-Tick Scaling** | High | High *(closed biogeochemistry, proportional sharing, `CHUNK_SIZE = 16`, SPSA, CBOR v3 `16.6×`; double $M^{-1/4}$ bug & transient upper guilds remain)* | Medium-High *(analytical baselines & `locomotor_power` caveat included; omits transient vs. final DeepTime extinction & double $M^{-1/4}$)* | **Strong** |
| **§3: Thesis & Bibliography Audit** | High | N/A | Medium *(surface errata fixed, `bib.yaml` has `0` missing keys; ADR leaks, unreferenced equations, stale trait names, and H1/H3/stats drift remain)* | **Needs Revision** |
| **§4: MTE Parameter Reduction (`AllometricBaseParams`)** | High | High *(8 master params cleanly wired; ~30 proportionality coefficients remain in `pbma-sim`)* | Medium *(proteome equation omits `0.65 * (sum w)^gamma` cross-term; param table split to Appendix)* | **Solid** |
| **§5: Universal 13-Axis Trait Space & Tier-1 Gating** | Very High | High *(13-axis manifold + smooth Tier-1 gates + post-hoc guilds; `DisruptiveSelection` skips `CustomTraitId`)* | Medium *(prose overview only; gating equations & archetype vectors absent; legacy trait names leak in `results.typ`)* | **Solid** |
| **§6: Distance-Based Phylogenetics** | High | High *(live variance/path tracking, NJ vs. UPGMA, Hellinger/$W_2$/VarScaled, RF, Faith's PD; lacks random-tree null baseline)* | Medium *(empirical win shown `r = 0.956 vs. 0.839`, but closed-form distance equations omitted & high RF uncalibrated)* | **Strong** |
| **§7: Predictability-Reward RL & ADR-14 Deferral** | High scope judgment *(3 algos stretched validation)* | Low-Medium *(strong `OnlineRlsPredictor`, `ThermodynamicFloor`, `Bilinear-NES`; broken comparability in `eval_rl_and_methods.rs` & update bugs in `rff_ac.rs`/`tile_q.rs`)* | Low-Medium *(under-specified setup; `results.typ` misreads an all-negative matrix as mutualistic/competitive)* | **Flawed / Needs Re-run** |

### 1.2 Top 13 Issues (by Priority)

| # | Issue | Where | Severity |
|---|---|---|---|
| 1 | **Project management, repo paths, and contradictory ADR numbers leak into the thesis.** `ADR-1`..`ADR-14` appear repeatedly across chapters alongside an appendix section on ADRs, process phrasing (`"refactored architecture"`, `"across design revisions"`, `"earlier standalone prototype"`), debugging history (`"observed ±35 m/s velocity saturation"`, `"zombie demes (1e-300)"`), and internal repo paths (`experiments/...`, `crates/pbma-laya`, `eval_*.rs`, `Cargo.toml` `exclude`). Worse, **`implementation.typ` (L54–63) disagrees with `docs/ADRS.md`, `methodology.typ` (L153), `results.typ`, and `appendix.typ` (L57–88)** by assigning closed abiotic cycles to `(ADR-7, ADR-8)`, `16x16` chunks + SPSA to `(ADR-9, ADR-10)`, `AllometricBaseParams` + 13 traits to `(ADR-11)`, phylogenetics + CBOR v3 to `(ADR-12, ADR-13)`, and `TickDriver` RL ports to `(ADR-14)`. | `methodology.typ`, `implementation.typ`, `results.typ`, `conclusion.typ`, `appendix.typ` | Critical |
| 2 | **Core model equations are missing or diverge from code.** Net Malthusian growth rate $r$ drives exponential integration, Lande–Fisher selection, SPSA, and predictive-information reward, yet `EnvironmentInteraction`, Tier-1 gates, `SpeciesInteraction`, and `MigrationPolicy` appear only as Rust identifiers. Furthermore, `methodology.typ` L102 writes $C_{\mathrm{maint}} = \sum_k \alpha_k w_k^\gamma$, omitting the dominant cross-pathway coupling term `0.65 * (sum w_k)^gamma` actually implemented in `crates/pbma-core/src/model/species.rs` L744–760, and `methodology.typ` L91 omits the per-dimension averaging `acc / d_f64` inside diagonal Hellinger distance (`phylogeny.rs` L834). | `methodology.typ` | Critical |
| 3 | **RL results are buried, under-specified, and misinterpret data.** The RL study occupies ~70 lines (`results.typ` L521–590) inside `Evolutionary Framework Evaluation`. The setup (`4 x 4` grid, 6 sinusoidal `custom_only` species, `EvolutionConfig::disabled()`, 40–45 ticks, NES 10 gens × 4 pairs × 35 ticks = `3,150` training ticks) and exact definitions (`ENV_FEATURE_DIM = 9`, `u_homeo`, RLS `[delta_peer, delta_self]` targets, action bounds) are absent, and no learning curves exist. Worse, **`results.typ` L590 claims `Bilinear-NES` recovers "asymmetric mutualistic/competitive biomass couplings", whereas all off-diagonal entries in `experiments/methods_eval/rl_study.json` (L264–313) are negative (`-0.0110` to `-0.0031`)** due to `-0.0048` diagonal self-limitation inside `evaluate_focal_rate` (`bilinear.rs` L304). | `methodology.typ` (Stage 2), `results.typ` (RL) | Critical |
| 4 | **RL code & evaluation have comparability and algorithmic defects.** In `crates/pbma-sim/examples/eval_rl_and_methods.rs` (L828–1005): (a) `eval_bilinear` copies `rep.final_metrics` from the **last training epoch** (`L884`) into held-out results while only reading `total_biomass` and `shannon` from evaluation, whereas `RffActorCriticAdapter` and `TileCodedQAdapter` learn cold online with zero offline training; (b) `eval_tile_q` (`L965–970`) pairs `TileCoded-Q` with an **untrained random `BilinearNesAdapter`** as its `EnvironmentInteraction` port; (c) `RffActorCriticAdapter` (`rff_ac.rs` L252–268) omits `(action - mean)` in `theta_pair_sym` updates and updates pairwise weights using 1-species `prev.rff_env` features instead of pairwise `omega_pair` features; (d) `TileCodedQAdapter` (`tile_q.rs` L266–327) updates Q-tiles against only the single strongest peer while `interact()` loops over all pairs; (e) in 45-tick fixed-trait rollouts bounded by `ThermodynamicFloor` and `env_bias = 0.2`, `RawPredictability` never collapses (`1822.0` vs. `1774.4` biomass), making `Conclusion` L26–28's Dark Room collapse claim too sweeping; and (f) comparing `10.75 us` 16-cell dot products against `2.9 s` ModernBERT-421M CPU inference (`> 250,000x`) compares mismatched workloads. | `crates/pbma-sim/src/rl/{rff_ac,tile_q}.rs`, `crates/pbma-sim/examples/eval_rl_and_methods.rs` | Critical |
| 5 | **Unintended double $M^{-1/4}$ scaling and SPSA/custom-trait evolution bugs in code.** `BiochemicalEnvInteraction::evaluate_fitness` (`biochemistry.rs` L112, L244) scales $r$ by `allom.mass_specific_rate` ($\propto M^{-1/4}$), and `step_cell_microevolution` (`evolution.rs` L248, L315, L530) multiplies $\partial r / \partial z_k$ *again* by `effective_traits.allometric_generation_rate()` ($\propto M^{-1/4}$, which also hardcodes $M_0 = 10^{-12}$ without temperature or $b_0$), producing $M^{-1/2}$ microevolution (`10^-6` per tick at 1 kg) unmentioned in `methodology.typ` L74. Additionally, `SpsaPerturbation` (`evolution.rs` L525) applies dimension-averaged curvature $\mathrm{Tr}(H)/D$ uniformly to all core traits, custom traits lack curvature adaptation (`L411`, `L589`), and `DisruptiveSelection` (`L739–746`) ignores `CustomTraitId`. | `crates/pbma-core/src/evolution.rs`, `crates/pbma-sim/src/biochemistry.rs`, `methodology.typ` | High |
| 6 | **Hypothesis verdicts overclaim, shift definitions, or overstate DeepTime persistence.** H1 predicts $\beta = \gamma / \alpha \to 1$, yet measured $\beta = 2.51$ (`2.20 ± 0.09` over 10 seeds) and is still marked "confirmed". H3 predicts higher $\gamma$ under hyperoptimal conditions, yet measured $\gamma$ is `40` vs. `39` (`40.0` vs. `39.9` over 10 seeds)—a ceiling artifact of `max_live_species = 40` (`eval_evolution.rs` L529)—and prose redefines H3 post hoc as "confirmed for divergence rate". H4 never receives an explicit verdict tag (`conclusion.typ` L28 mentions `H1--H3` only). Finally, `results.typ` L478 and `conclusion.typ` L28 claim *"all 7 functional guilds emerge"* in the 5,000-tick DeepTime run without noting that `TerrestrialMacrofauna` (`t = 1350..2950`) and `EndothermicFlier` (`4/101` samples `t = 1650..2500`, max `4.29`) went **extinct before `t = 4,999`**, leaving only 4 guilds extant (`deep_time_summary.json`). | `results.typ`, `conclusion.typ`, `experiments/evolution_eval/deep_time_summary.json` | High |
| 7 | **Single-pass `16 x 10` vs. 10-seed `12 x 8` numbers are conflated.** `conclusion.typ` L28 writes *"Across 10 random seeds, hyperoptimal habitats yielded 13.8x greater final biomass while heterogeneous harsh terrains sustained 3.65x higher spatial turnover (beta = 9.18 vs. 2.51) and more speciation events (72 vs. 47)"*—those numbers come from the single-pass `16 x 10` run, whereas the actual 10-seed `12 x 8` run (`multiseed`) yielded **`15.39x`** biomass (`9993.44 / 649.50`) and **`3.85x`** turnover (`8.47 ± 0.68` vs `2.20 ± 0.09`). `abstract.typ` similarly mixes them, and `results.typ` L206 cites `multiseed` GOE (`early_earth_goe_world`, seeded with `methanogen` + `anoxyphoto`) directly below single-pass `run_goe_emergence` (seeded *only* with `methanogen`). | `abstract.typ`, `results.typ`, `conclusion.typ` | High |
| 8 | **$\beta$-diversity has inconsistent definitions.** `introduction.typ` (`@tbl:example-beta-gamma-alpha-calculation`, L26) defines $\beta$ as pairwise unique-species turnover between ecosystem pairs, whereas `foundation.typ` (L97) and `methodology.typ` (L112–115) define Whittaker's multiplicative $\beta = \gamma / \alpha$. | `introduction.typ`, `foundation.typ`, `methodology.typ` | High |
| 9 | **Stale pre-refactor trait vocabulary.** GOE and Exaptation sections (`results.typ` L210, L295–296, L360–404) and JSON keys in `eval_evolution.rs` cite legacy trait names (`methanogenesis_effort`, `oxygenic_phototrophy`, `anoxygenic_phototrophy`, `oxidative_defense`, `mean_mth`, `mean_oph`, `integument_area`, `armor`), none matching the 13 `CoreTrait` names in `methodology.typ`. | `results.typ`, `eval_evolution.rs` | High |
| 10 | **Cross-chapter references are largely missing.** `results.typ` references only its own tables and figures. Seven of eight labeled equations in `methodology.typ` (`@eq:mte-metabolic-rate`, `@eq:exp-biomass-update`, `@eq:lande-selection`, `@eq:spsa-gradient`, `@eq:shannon-diversity`, `@eq:simpson-diversity`, `@eq:predictive-info-reward`) are never referenced anywhere; `implementation.typ` never references `@fig:architecture-pipeline`; and zero back-references link `methodology.typ` or `results.typ` to `foundation.typ`. | All chapters | High |
| 11 | **Definitions are duplicated and inconsistent.** MTE, Lande's equation, Hellinger distance, and Whittaker diversity are each introduced twice across `foundation.typ` and `methodology.typ` with mismatched notation (`\partial W / \partial z_k` in `implementation.typ` L142 vs. $\partial r / \partial z_k$ in `methodology.typ` L74 vs. $\partial \ln W / \partial \overline{z}$ in `foundation.typ` L51 without mapping $G \to \sigma_k^2$ and $\ln W \to r$). | `foundation.typ`, `methodology.typ`, `implementation.typ` | Medium |
| 12 | **Statistical rigor gaps.** The 10-seed anti-demon ablation (`eval_evolution.rs` L1269) runs deterministic `EvolutionConfig::disabled()` across `seeds 42..51` (`sd ~ 1e-14..2.4e-13`, vacuous replication). Phylogeny normalized RF distances (`0.89–1.00`) lack a random-tree null baseline. RL `predictor_r2` differences (`0.788` vs. `0.826`) lack confidence intervals/tests. Stage 2 -> Stage 1 ordering in `results.typ` reverses the narrative. | `eval_evolution.rs`, `eval_rl_and_methods.rs`, `results.typ` | Medium |
| 13 | **Minor documentation & structural polish.** `introduction.typ` lacks a Thesis Outline and physical units/timescale table (`tick`, biomass, gas quantities `O2 = 47.98`); `docs/EVOLUTION_DESIGN.md` L83 still mentions `TRACE_FORMAT_VERSION = 2` for GUI; `docs/ROADMAP.md` L58 leaves Milestone 3 unchecked; `pbma-gui` still lacks live phylogeny/RL views. *(Note: `bib.yaml` key parity is already clean with 0 missing keys.)* | `introduction.typ`, `methodology.typ`, `docs/` | Low-Medium |

---

## 2. Proposed Linear Thesis Structure

Current structural friction:
- `methodology.typ` mixes mathematical modeling with Rust struct/flag names and ADR labels.
- `implementation.typ` reads like a dense symbol inventory with shifted ADR numbers and never references `@fig:architecture-pipeline`.
- `results.typ` runs **Stage 2 -> Stage 1**, reversing the motivating narrative.
- `conclusion.typ` absorbs interpretation, limitations, and mixes `16 x 10` single-pass vs. `12 x 8` 10-seed numbers.

Target linear chapter flow:

```
1. Introduction
   Motivation -> Problem -> Research Questions (RQ1-RQ3) -> Labeled Hypotheses (H1-H4)
   -> Contributions -> Thesis Outline
2. Foundational Works & Theoretical Background
   ALife & OEE -> PBM vs. ABM -> Quantitative Genetics, MTE & Trade-offs
   -> Speciation & Exaptation -> Distance-Based Phylogenetics -> Biodiversity Metrics
   -> Planetary Geochemistry (GOE) -> RL & Intrinsic Predictability
3. Mathematical & Conceptual Model
   World, Cell, Deme & Units -> 13-Axis Universal Trait Space & Tier-1 Gates
   -> Abiotic Planetary Physics -> Growth Rate r (Assimilation, Maintenance, Damage)
   -> Species Interactions & Migration -> Evolution (Lande, SPSA, Speciation, Gene Flow)
   -> Distance Phylogenetics -> Rule-Free RL Formulation -> Design Alternatives
4. Rust Implementation
   Hexagonal Architecture & Crates -> Domain Model & Symbol Mapping
   -> Six-Phase Tick Pipeline (@fig:architecture-pipeline) -> Determinism & Chunking
   -> Telemetry (CBOR v3) & Verification
5. Experimental Design
   Master Experiment Matrix (E1-E10 mapped to RQ/H) -> World Setups, Seeds & Metrics
6. Results (ordered by RQ & narrative progression)
   6.1 Kernel Verification (Analytical Baselines)
   6.2 Ecological Sorting & Trade-offs (Hyperoptimal vs. Harsh, Multi-Seed, Anti-Demon)
   6.3 Emergent Macroevolution (GOE & Exaptation)
   6.4 Long-Horizon Deep Time & Distance-Based Phylogenetics (with Null Model)
   6.5 Pretrained Typed Decision Models (laya-rs Feasibility & Distillation)
   6.6 Lightweight Predictability-Reward RL on Unlabeled Traits
   6.7 Parallel Scaling & Gradient Estimator Performance
7. Discussion
   Hypothesis Verdict Table (H1-H4) -> Synthesis of Findings -> Limitations & Threats to Validity
8. Conclusion & Future Work
```

Every experiment subsection in `Results` should follow a uniform template: **Question -> Setup Summary (grid, ticks, seeds, initial lineages, varied factor) -> Result (chart + table) -> Interpretation (with explicit back-references to Model & Background)**.

---

## 3. Removing Project-Management Leaks

The thesis must read as a self-contained scientific monograph, not internal engineering documentation.

| Remove / Rewrite | Replace With |
|---|---|
| `ADR-1`..`ADR-14` citations across chapters, contradictory ADR numbers in `implementation.typ`, and appendix subsection `"Summary of Architectural Decision Records (ADR-1 to ADR-14)"` | A `"Design Alternatives & Trade-Offs"` subsection in Model/Discussion arguing each choice scientifically (e.g., *Neighbor-Joining vs. UPGMA under allometric rate heterogeneity*). Keep ADR logs strictly in `docs/ADRS.md`. |
| Process/history phrasing (`"refactored architecture"`, `"across design revisions"`, `"earlier standalone prototype"`, `"observed ±35 m/s velocity saturation"`, `"zombie demes (1e-300)"`) | Timeless scientific rationale (e.g., *"normalizing pressure gradients by local pressure keeps wind acceleration scale-invariant across planetary atmospheres"*). |
| Repo paths (`experiments/...`, `crates/pbma-laya`, `eval_*.rs`, `Cargo.toml` `exclude`) in main text, abstract, Kurzfassung, and conclusion | Keep reproduction paths strictly inside an `Appendix: Artifact Reproduction` section. |
| Raw Rust field/config names inside `methodology.typ` (`include_species_interaction_gradient = true`, `extinction_floor = 1e-4`, `CoreTrait` backticks) | Mathematical notation ($N_{\min}$, $\nabla_z r_{\text{int}}$) in the Model chapter, linked to a symbol-to-code mapping table in `implementation.typ`. |
| Dense raw numbers, code identifiers, and conflated `16 x 10` / `12 x 8` metrics in `abstract.typ` / `kurzfassung.typ` / `conclusion.typ` | Summarize 3–4 headline scientific results cleanly in prose with verified scope matching. |

---

## 4. Formula & Concept Explanations Needed

1. **Net growth rate $r$:** Explicitly decompose $r = r_{\text{assim}} - r_{\text{maint}}(M,T) - C_{\text{maint}} - d_{\text{UV/ROS}} - d_{\text{mort}}$, showing how `EnvironmentInteraction` and `SpeciesInteraction` sum into $r$.
2. **Allometric parameter reduction:** Explain each of the 8 `AllometricBaseParams` in the Model chapter and show how metabolic rate, turnover, thermal inertia, dispersal speed, and optimal prey mass derive from $(M, T, g)$ (and note/resolve why ~30 calibration pre-factors remain in `pbma-sim`).
3. **Tier-1 threshold gating:** State the exact gating equations (`macro_gate`, `o2_avail`, `gravity_cost`, `habitat_mismatch`, `uv_exposure`, and aerodynamic loading `(S * 2 * rho_air) / (M * g)` in `glide_factor`).
4. **Convex proteome cost:** Align `methodology.typ` L102 with the actual `TraitVector::proteome_cost` implementation (`species.rs` L744–760): $C_{\mathrm{maint}} = 0.35 \sum_k w_k^\gamma + 0.65 \bigl(\sum_k w_k\bigr)^\gamma$ (`gamma = 1.75`), list the weighted trait vector $w_k$, add an intuition curve ($w^1$ vs. $w^{1.75}$), and resolve the $\gamma$ symbol clash ($\gamma_{\text{alloc}}$ vs. $\gamma_{\text{div}}$).
5. **Area-conserving thermal performance curve:** Write the explicit Gaussian thermal curve (`peak_efficiency = (10 / tol)^0.55`, `insul`, `endo_active`, `inertia_boost` in `biochemistry.rs` L86–105) and explain why area conservation forces specialist vs. generalist trade-offs.
6. **Planetary physics terms:** Define the silicate weathering sink (`(T - 288) / 15` exponent, land fraction weighting), $\text{H}_2$ escape, Clausius–Clapeyron $\text{H}_2\text{O}$ cap, the biomass clamp $[-2.5, 1.5]$, and physical units for ticks, biomass, and gases.
7. **Lande–Fisher & variance update:** Connect $\Delta \overline{z} = G \nabla \ln W$ (Background) explicitly to $\Delta \mu_k$ (Model) **after resolving/documenting the double $M^{-1/4}$ scaling bug** between `mass_specific_rate` and `allometric_generation_rate()`, unify $\partial W / \partial z_k$ vs. $\partial r / \partial z_k$, and write the stabilizing/disruptive curvature, mutation, drift ($1/\sqrt{N}$), and `CustomTraitId` variance/speciation behavior accurately.
8. **Speciation & gene flow:** State the exact functional + neutral divergence metric and threshold condition for `AllopatricDrift` vs. `DisruptiveSelection`.
9. **Continuous-trait distances:** Write the closed-form equations once in `foundation.typ` for Variance-Scaled Euclidean, dimension-normalized diagonal Gaussian Bhattacharyya $D_B / D$ -> Hellinger $D_H = \sqrt{1 - \exp(-D_B / D)}$ (`phylogeny.rs` L834), and $W_2$, then cross-reference them from `methodology.typ` and `results.typ`.
10. **RL formulation:** Explicitly define `UnlabeledStateEncoder` (`ENV_FEATURE_DIM = 9` + bounded `[-1, 1]` traits), action outputs (`tanh` uptake, sym, skew), `ThermodynamicFloor` ($\eta \le 0.35$, `basal_maintenance = 0.06`), $u_{\text{homeo}}(N_i) = 1 - (N_i - N^*)^2 / ((N^*)^2 + N_i^2)$ (`N^* = 25`), RLS target vector `[delta_peer, delta_self]` in log biomass, Sherman–Morrison SPD regularization (`OnlineRlsPredictor`), weights $w_*$, $\epsilon$, and exact parameterizations of `Bilinear-NES` (`env_bias = 0.2`, $W_e, W_{\text{sym}}, A - A^\top$, minus `-0.03 * amt_i * (amt_i/100)` self-limitation when reporting pairwise matrix entries), `RFF-AC` ($\Omega, \mathbf{b}, M = 64$), and `Tile-Q` (4 geometric invariants and 5 `EcologicalAction`s).
11. **Post-hoc guild classifier:** List the 7 `FunctionalGuild` categories and exact classification thresholds from `analysis.rs` L71–106.
12. **Worked numeric examples (boxed):** (a) one cell, two species, one tick (assimilation, proportional sharing, clamp, pruning); (b) `merge_gene_flow` of two demes; (c) Hellinger distance between two 1-D Gaussians; (d) unified $\beta = \gamma / \alpha$ on the Introduction table.

---

## 5. Cross-Reference Plan

- `introduction.typ`: Label `H1`–`H4` individually; add a Thesis Outline referencing every chapter; align `@tbl:example-beta-gamma-alpha-calculation` with $\beta = \gamma / \alpha$.
- `foundation.typ` -> `methodology.typ` -> `results.typ`: Label all core equations (MTE, Lande, proteome cost, Variance-Scaled Euclidean, normalized Bhattacharyya/Hellinger, $W_2$, Whittaker $\alpha/\beta/\gamma$, Shannon, Gini–Simpson, Predictive Information) once in Background/Model and reference every `@eq:*` label where applied.
- `implementation.typ`: Reference `@fig:architecture-pipeline` directly in the tick pipeline section and align design choices with the Model chapter without ADR IDs.
- `results.typ`: Every subsection references its corresponding Model equations, Background concepts, and Setup summary.
- `discussion.typ`: Hypothesis verdict table (`H1`–`H4`) and Limitations link back to exact Result tables/figures and Hypotheses.

---

## 6. Tables to Add

1. **Notation & Units Table** (Model chapter start).
2. **13 Universal Biophysical Traits Table** (symbol, range, biological interpretation across scales, governing trade-offs, Tier-1 gates).
3. **Cross-Scale Archetype Vectors Table** (expressing bacterium, cyanobacterium, fish, dinosaur, and bird in the same 13-trait space).
4. **8 `AllometricBaseParams` Table** (moved from Appendix into Model: symbol, value, ecological role, derived rates) + acknowledgement of `pbma-sim` calibration coefficients.
5. **Tier-1 Biophysical Gates & Functional Guilds Table** (capability/guild, mathematical trigger, physical rationale).
6. **Phylogenetic Distance Metrics Comparison Table** (exact normalized formula, variance-sensitivity, metric axioms, range).
7. **Master Experiment Overview (`E1`–`E10`)** in `Experimental Design` (RQ/H link, grid, ticks, seeds, varied factor, primary metrics).
8. **RL Controllers Comparison Table** (function class, update rule, invariances, parameter count, CPU cost).
9. **Hypothesis Verdict Table (`H1`–`H4`)** in `Discussion`.
10. **Symbol-to-Code Mapping Table** in `Implementation` (bridging mathematical notation to Rust types).

---

## 7. Visualization Standardization (`lilaq`, `fletcher`, `cetz`)

`lilaq`, `fletcher`, and `cetz` are installed in the local Typst package cache (`~/.cache/typst/packages/preview`). Currently, figures use a custom `line-plot` / `grid-heatmap` helper in `thesis/figures/common.typ`.

- **Standardize on `lilaq` (`lq.diagram`, `lq.plot`, `lq.bar`, `lq.colormesh`)** for all line, area, scatter, bar, and spatial heatmap charts with one unified theme in `common.typ`.
- **Standardize on `fletcher`** for flowcharts and system architecture diagrams.
- **Keep `cetz`** for phylogenetic tree layouts.

### Planned New Charts & Diagrams
- **New data-driven charts (requiring JSON export extensions):**
  1. GOE **biomass per lineage over time** (stacked area / Muller-style plot colored by metabolism).
  2. GOE & Deep-Time **richness per guild over time** + Lineage-Through-Time (LTT) curve (highlighting transient vs. persistent guilds).
  3. Deep-Time **PCA / 2D trait-space trajectory** of extant tips colored by guild (`trait_snapshots` already exist in `deep_time_summary.json`, though sampled intervals missed transient guilds).
  4. **Phylogeny null-model comparison** (empirical NJ vs. UPGMA vs. random-tree null distribution for cophenetic $r$ and RF).
  5. **RL learning curves** (predictive information, $R^2$, and reward over training episodes/ticks with mean ± SD bands).
  6. **RL planted ground-truth recovery** + **unbiased net interaction matrix** (testing `Bilinear-NES` recovery against known ground truth without diagonal self-limitation distortion).
- **Analytic intuition plots (no new sim runs needed):**
  7. Convex allocation cost ($w^1$ vs. `0.35 sum + 0.65 (sum w)^1.75`) + area-conserving thermal performance curves.
  8. 1-D Hellinger distance toy diagram (same mean separation, different variances).
  9. 2-D FD vs. SPSA perturbation illustration.
- **Flowcharts (`fletcher`):**
  10. Research Track overview (RQs -> Track A `laya-rs` & Track B Universal Kernel + RL -> Hypotheses).
  11. "One tick in one cell" dataflow walkthrough.
  12. Speciation & compatibility decision flowchart.
  13. RL agent–environment predictive-information loop.

---

## 8. Kernel, Code & Experiment Remediation Checklist

### 8.1 Evolutionary Kernel & Scenarios (`pbma-core`, `pbma-sim`, `eval_evolution.rs`)
1. **Audit double $M^{-1/4}$ scaling (`evolution.rs` L248 vs. `biochemistry.rs` L112, L244):** Decide whether allometric generation scaling sits in `net_per_capita_growth` ($r$) or in `step_cell_microevolution` (avoiding $M^{-1/2}$ slowdown on large organisms unless intentional and explicitly modeled), and pass `AllometricBaseParams` + temperature consistently instead of hardcoding $M_0 = 10^{-12}$.
2. **Fix `SpsaPerturbation` curvature & `CustomTraitId` gaps (`evolution.rs`):** Document or restrict SPSA curvature updates so `OptimalTemperatureK` curvature is not smeared evenly across unrelated traits (`L525`), and handle `CustomTraitId` inside `DisruptiveSelection` (`L739–746`) and custom-trait variance curvature.
3. **Unclip H3 & DeepTime diversity:** Raise `max_live_species` in `eval_evolution.rs` (`L529`, `L1081`) and `deep_time_biosphere_world` (`experiments.rs` L663) so H3 is testable and verify whether fixing single-power $M^{-1/4}$ lets `TerrestrialMacrofauna` and `EndothermicFlier` establish persistently to `t = 4,999`.
4. **Fix JSON naming & deterministic noise test:** Rename legacy JSON fields (`mean_mth`, `mean_oph`, `mean_oxd`, `mean_integument`, `mean_armor`) in `eval_evolution.rs` to match `CoreTrait`, and avoid presenting deterministic `EvolutionConfig::disabled()` runs across `seed 42..51` (`L1269`) as stochastic multi-seed replication.
5. **Phylogeny null baseline (`eval_rl_and_methods.rs`):** Generate a random-tree permutation null distribution so normalized RF (`0.89–1.00`) is statistically calibrated against random expectations.

### 8.2 RL Controllers & Evaluation Harness (`crates/pbma-sim/src/rl/`, `eval_rl_and_methods.rs`)
1. **Symmetric held-out evaluation (`eval_rl_and_methods.rs` L828–1005):** Compute `predictive_info`, `predictor_r2`, `homeostatic_survival`, and `total_biomass` for `Bilinear-NES` from the **held-out evaluation rollout**—never copy `rep.final_metrics` from the 3,150-tick training run—and equalize training/evaluation rollout budgets across `Bilinear-NES`, `RFF-ActorCritic`, and `TileCoded-Q`.
2. **Consistent environment port for `TileCoded-Q` (`L965–970`):** Replace the untrained random `BilinearNesAdapter` environment partner with a trained/shared or fixed neutral environment adapter so comparisons are fair.
3. **Fix `RffActorCriticAdapter` & `TileCodedQAdapter` learning bugs (`rff_ac.rs` L252–268, `tile_q.rs` L266–327):** Include `(action - mean)` and pairwise `omega_pair` features in `RffActorCriticAdapter`'s `theta_pair_*` updates, and align `TileCodedQAdapter`'s TD update across all interacting pairs rather than only the single highest-biomass peer.
4. **Fix interaction matrix probe & Dark Room test:** Separate diagonal self-limitation (`-0.03 * amt_i * (amt_i/100)`) from pairwise net effects when probing `Bilinear-NES`'s `6 x 6` matrix so mutualism vs. competition signs are unmasked, export per-episode RL learning curves with CIs, and include a Dark Room ablation configuration where `RawPredictability` vs. `PredictiveInformation` is not artificially masked by short 45-tick carrying-capacity transients (`env_bias = 0.2`).
5. **Honest framing & ancillary docs cleanup:** State clearly in Model, Results, and Discussion that the RL study validates rule-free interaction learning on a fixed-trait `4 x 4` proof-of-concept world (`EvolutionConfig::disabled()`), avoid inflated `> 250,000x` comparisons against 421M-parameter ModernBERT queries, and update stale `TRACE_FORMAT_VERSION = 2` / `Milestone 3` notes in `docs/EVOLUTION_DESIGN.md` and `docs/ROADMAP.md`.
