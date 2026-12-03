# PBMA Research & Architecture Brainstorm Archive

**Date:** 2026-12-04  
**Scope:** Full preservation of the technical audit, long-horizon scaling analysis, thesis/bibliography critique, MTE/DEB parameter reduction, universal biophysical trait space, distance-based phylogenetics, and predictability-reward RL investigation.

---

## 1. Shortcomings of the Refactored Baseline

1. **Selection Blindness to `SpeciesInteraction` (and `MigrationPolicy`):**
   - `step_cell_microevolution` in `crates/pbma-core/src/evolution.rs` differentiated **only** `EnvironmentInteraction::evaluate_fitness`. Neither `SpeciesInteraction::interact` nor `MigrationPolicy::fluxes` entered the Lande–Fisher selection gradient.
   - As a result, `ArmorInvestment`, `PredationEffort`, large `BodyMass` (predation defense), and niche partitioning paid maintenance costs while receiving zero directional selection benefit. Empirically, tick 199 of `experiments/evolution_eval/summary.json` collapsed to `min_body_mass = 0.01`, `mean_armor = 0.000117`, and `mean_locomotor = 0.0071`.
2. **Non-Conservative Mass & Greenhouse Runaway:**
   - `crates/pbma-core/src/environment.rs` injected `hydrothermal_co2_flux` and `hydrothermal_h2_flux` indefinitely with no silicate weathering / carbon burial sink, no $\text{H}_2$ thermal escape, and no $\text{H}_2\text{O}$ condensation cap.
   - `crates/pbma-sim/src/biochemistry.rs` added `turnover` to `organic_matter` every tick even when net growth was positive, without deducting equivalent carbon from biomass or $\text{CO}_2$.
   - Over just 200 ticks in GOE, total $\text{CO}_2$ rose 27× (`1,920 -> 52,711`) and mean temperature climbed `285.7 K -> 332.5 K`, contradicting the GOE cooling narrative and guaranteeing planetary sterilization (`1500 K` clamp) over 10,000+ ticks.
3. **Substrate Double-Dipping Across Species:**
   - In `crates/pbma-core/src/world.rs`, all species in a cell read the frozen `front` substrate pool independently (each up to 45%), then accumulated deltas onto `back_cell.env`. With $\ge 3$ competing species, combined demand exceeded 100% of available substrate, creating free energy and introducing species-order clamping bias.
4. **Wind Saturation & Explicit Euler Overshoot:**
   - `derive_wind` scaled raw Pascals ($\sim 10^5$) by `0.004`, so a 1% gradient injected `4 m/s/tick` and saturated the `±35 m/s` clamp (`mean_wind_ms = 46.98 m/s` in exaptation).
   - Population updates used unclamped explicit Euler $N_{t+1} = N_t(1+r)$ with no minimum extinction floor (`> 0.0` allowed `1e-300` subnormal "zombie demes" to survive, consume 31 fitness calls/tick, and occupy `max_live_species` slots).
5. **Speciation Burst Followed by Permanent Freeze:**
   - All 24 speciations in GOE happened in ticks `62..72`, hitting `max_live_species = 24` and freezing macroevolution thereafter. `Species::centroid` was never updated after birth, letting demes drift arbitrarily far from their birth centroid once capped.
6. **Parameter Explosion:**
   - 54 configurable fields across 6 config structs plus >120 hardcoded magic constants (~55 in `biochemistry.rs`, ~16 in `ecology.rs`, ~17 in `evolution.rs`, ~30+ in physics/env/species) without shared physical derivations or sensitivity testing.
7. **State of `crates/pbma-laya`:**
   - Excluded from workspace (`Cargo.toml:3`) and bit-rotted against pre-refactor APIs. Performed supervised imitation of an old closed-form formula (`R² = -0.0471` at `~2.9 s/call`), hardcoded to 13 English-named fields and one scalar output.

---

## 2. Extending Simulation Capabilities to 5,000–100,000+ Steps

1. **Close Biogeochemical Mass Loops:** Temperature-dependent silicate weathering / carbon burial sink balancing hydrothermal $\text{CO}_2$, planetary gravity-scaled $\text{H}_2$ escape, Clausius-Clapeyron-like $\text{H}_2\text{O}$ vapor cap, strict mortality-only detritus conservation, and proportional multi-species substrate demand scaling.
2. **Explicit Multi-Timescale Separation (`dt_eco`, `dt_evo`, `microevolution_stride`):** Normalized relative pressure gradients $\nabla P / P_{\text{center}}$, log-space exponential biomass integration $N_{t+1} = N_t \exp(\text{clamp}(r \Delta t_{\text{eco}}, -2.5, 1.5))$ with `extinction_floor = 1e-4`, and scaled neutral/patristic compatibility checks so HGT does not freeze permanently after ~1,350 ticks.
3. **Eliminate the 31× Compute & Chunk Bottlenecks:**
   - `DEFAULT_CHUNK_SIZE = 64` placed grids $\le 64\times 64$ (like `64×32`) into 1 single chunk (`0.93×` speedup). Lowering to `16` restores parallel chunking across CPU cores.
   - Add SPSA 2-evaluation gradient estimation (Spall 1992) alongside central finite differences ($2D$ evals) plus `microevolution_stride`, cache per-cell effective traits in `ecology.rs`, exploit distance symmetry, eliminate unconditional `.clone()` in `step_macroevolution`, and fix `common_ancestor` to $O(\text{depth})$.
4. **Dynamic Speciation & Extinction Turnover:** Recenter living centroids slowly (`centroid_recenter_rate`), prune zombie demes below `extinction_floor`, raise live species capacity, and verify turnover over thousands of ticks.
5. **Streaming, Strided CBOR Traces (`TRACE_FORMAT_VERSION = 3`):** Separate `TraceFrame::Phylogeny` from per-tick cell frames (eliminating $O(T \cdot L)$ storage blowup that would produce 17–224 GB traces at 100k ticks) and support configurable `snapshot_stride` and streaming CSV metrics.

---

## 3. Thesis & Bibliography Audit Findings

- **Concrete Errata Identified:**
  1. `thesis/main.typ:122-123` includes `chapters/conclusion.typ` twice.
  2. `thesis/chapters/results.typ:471-476` (`tbl:laya-eval-dataset`) `Oracle RF` row is missing its 6th cell (`predict_us_mean`); L430 uses `format-table.with(...)`; L423/501 use `==` instead of `===`.
  3. Stale/inaccurate numbers: `abstract.typ:5` & `kurzfassung.typ:5` state `4.58×` instead of `4.48×`; `results.typ:223` states demon collapsed "by $t=3$" while `god_pop = 0` at `t=0`; `results.typ:80` & `conclusion.typ:9` state `~7×` while `348,188 / 40,422 = 8.61×`.
  4. `results.typ:273-313` omits that `256×128` (`4.48×`) ran with `evolution_enabled: false` (4 ticks) while `64×32` (`0.93×`) ran with `evolution_enabled: true` (8 ticks).
  5. Code-vs-prose drift: `pbma-laya` omitted from `implementation.typ` and `appendix.typ`; `JevK5` promised in `introduction.typ` but never evaluated; `CompatibilityRegime::Hybridizable` overstated as interbreeding when it only triggers HGT; `Huey--Slatkin` cited in prose without a `bib.yaml` entry; uncited MIRL/curiosity/social-influence mentions.
- **Scientifically Missing:** Multi-seed statistics (everything was single seed `42`), ablation/sensitivity studies ($\gamma=1.0$ vs $1.75$, weathering on/off, FD vs SPSA), analytical verification baselines (diffusion, Lande optimum, Chapman $\text{O}_3$, weathering equilibrium), long-horizon turnover runs, phylogenetic metrics in evaluation (Faith's PD, NJ/UPGMA, cophenetic correlation, Robinson–Foulds), honest threats to validity, and point-by-point RQ/hypothesis closure.
- **Clarity & Narrative Improvements:** Reframe Stage 1 (`laya-rs` feasibility & distillation) $\to$ Stage 2 (universal evolutionary kernel + distance phylogeny + non-DL predictability RL) cleanly; document core equations and base parameters; explain why `laya-rs` collapsed (`mean_confidence = 0.053`, near-uniform probabilities); add missing native Typst plots.

---

## 4. Parameter Reduction via Metabolic Theory (MTE / DEB / Madingley)

Derive rates from 8 universal `AllometricBaseParams` + planetary physics rather than ~175 ad-hoc constants:
- **Master MTE Scaling:** $B(M, T) = b_0 M^{3/4} e^{-E_a / (k_B T)}$, yielding mass-specific generation & maintenance rate $\propto M^{-1/4} e^{-E_a / (k_B T)}$, thermal inertia scaling with $M$, dispersal scaling with $M^{\alpha}$, and optimal prey mass ratio $M_{\text{prey}}^* \propto M_{\text{pred}}^{\beta}$.
- **Convex Energy/Allocation Budget:** Penalize total pathway and functional investments superlinearly ($\gamma > 1$) so redundant generalists are automatically outcompeted without per-pathway arbitrary maintenance constants.

---

## 5. Universal Biophysical Trait Space (Bacteria $\to$ Fish $\to$ Dinosaurs $\to$ Birds)

Replace taxon-specific prokaryote/vertebrate axes with **13 universal continuous biophysical axes**:
1. `LogBodyMass` ($\log_{10} M \in [-15, +5]\text{ kg}$, spanning $10^{-15}\text{ kg}$ microbes to $10^5\text{ kg}$ megafauna),
2. `OptimalTemperatureK` ($[180, 400]\text{ K}$),
3. `TemperatureToleranceK` ($[1.5, 60]\text{ K}$),
4. `EndothermyEffort` ($[0, 1]$, metabolic thermoregulation),
5. `ChemotrophyEffort` ($[0, 1]$, inorganic/methane/$\text{H}_2$ redox metabolism),
6. `PhototrophyEffort` ($[0, 1]$, solar harvesting, bridging anoxygenic $\to$ oxygenic via `AerobicRedox`),
7. `HeterotrophyEffort` ($[0, 1]$, detrital absorption/osmotrophy/herbivory, bridging fermentation $\to$ aerobic respiration),
8. `PredationEffort` ($[0, 1]$, live heterotrophic capture),
9. `AerobicRedox` ($[0, 1]$, anaerobic tolerance $\to$ obligate aerobic/oxidative metabolism),
10. `DefenseInvestment` ($[0, 1]$, cell wall/ROS/UV/scales/armor),
11. `SurfaceExchange` ($[0, 1]$, membrane area/gills/lungs/plumes/wings),
12. `LocomotorPower` ($[0, 1]$, flagella/fins/limbs/flight),
13. `MediumAffinity` ($[-1, +1]$, aquatic $-1$ $\to$ terrestrial/aerial $+1$).

- **Tier 1 (Chosen): Biophysical Threshold Gating:** Macrofauna ($\log_{10} M > -6$) require ambient $\text{O}_2$ + `AerobicRedox`; land colonization (`MediumAffinity > 0`) faces UV damage unless ozone/`DefenseInvestment` shields it plus gravitational support cost; aerial gliding/flight emerges when `SurfaceExchange * air_density / (mass * gravity)` and `LocomotorPower` cross physical thresholds.
- **Tier 2 (Deferred/RL-paired):** Unlabeled dynamic `CustomTraitId` axis duplication requires rule-free learned interaction laws (covered via unlabeled RL generalization tests).

---

## 6. Distance-Based Phylogenetics

- Maintain live biomass-weighted $\boldsymbol{\mu}_s(t)$, within-species standing variances $\boldsymbol{\sigma}_s^2(t)$, neutral centroid, and cumulative phenotypic path length $\ell_s$ on `LineageNode`.
- Convert budding lineages to proper bifurcating Newick trees with selectable `BranchLengthMode` (`ChronogramTicks`, `PhenotypicPath`, `NeutralDrift`).
- Pairwise continuous-distribution distance metrics:
  1. **Variance-Scaled Euclidean** (global variance standardization across extant taxa),
  2. **Bhattacharyya & Hellinger Distance** ($D_H = \sqrt{1 - e^{-D_B}} \in [0, 1]$, closed-form over diagonal Gaussians $\mathcal{N}(\mu, \sigma^2)$, capturing both mean divergence and niche-breadth divergence while satisfying the metric triangle inequality),
  3. **2-Wasserstein Distance ($W_2$)** on z-scored $(\mu, \sigma)$ pairs.
- Tree reconstruction & comparison: **Neighbor-Joining** (Saitou & Nei 1987, additive non-clock trees suited to $M^{-1/4}$ rate heterogeneity) vs **UPGMA** (ultrametric baseline), evaluated via **cophenetic correlation**, **unrooted Robinson–Foulds distance** against true genealogy, **Faith's PD**, **Mean Pairwise Distance**, and **convergent-evolution detection** (phenotypically close pairs with large genealogical patristic distance).

---

## 7. Rule-Free RL via Predictability Rewards (Non-DL vs Deferred Deep RL)

- **Literature Foundation:** SMiRL (Berseth et al. 2021), EMIX (Suri et al. 2022), Social Influence as Intrinsic Motivation (Jaques et al. 2019), Homeokinesis / Predictive Information (Ay et al. 2008; Der & Martius 2012), Active Inference / FEP, plus Webworld / Tangled Nature bilinear trait coupling.
- **The Dark Room / Extinction Degeneracy Proof:** Rewarding raw negative prediction error $-\|\hat{x}_{-i,t+1} - x_{-i,t+1}\|^2$ incentivizes driving peers to zero or freezing all dynamics ($0 = 0$ gives maximal reward).
- **Mandatory Solution:** Pair a minimal **thermodynamic conservation floor** (bounded cell energy budget + mass-conserving trophic transfer $\eta$) with **Homeostatic Survival + Predictive Information**:
  $$R_i(t) = w_{\text{surv}} \, u_{\text{homeo}}(N_i) + w_{\text{PI}} \cdot \frac{1}{2} \sum_j \ln \frac{\sigma^2_{\text{marg}, j} + \epsilon}{\sigma^2_{\text{cond}, j} + \epsilon} - w_{\text{cost}} \|a_i\|^2$$
  where $\sigma^2_{\text{cond}, j}$ comes from a fast online Recursive Least Squares (RLS) forward predictor of peer population changes and $\sigma^2_{\text{marg}, j}$ is the Welford marginal variance (penalizing trivial constant/dead states).
- **Non-DL Track (Implemented & Benchmarked):**
  1. **Bilinear Symmetric + Skew Policy + NES** (`env -> sp`: $e^\top W_e z_i$; `sp <-> sp`: $z_i^\top W_{\text{sym}} z_j + z_i^\top (A - A^\top) z_j$),
  2. **Random Fourier Features (RFF) + Linear Actor-Critic** (seeded $\phi(x) = \sqrt{2/M}\cos(\Omega x + b)$ lifting arbitrary unlabeled $(z_i, z_j, e)$),
  3. **CMAC Tile-Coded Tabular Q-Learning** over unlabeled trait-geometry invariants (`||z_i - z_j||`, dot product, biomass ratio, crowding) for discrete `SpeciesInteraction` actions.
- **Deep RL Track (Explicitly Deferred to ADR-14):** Permutation-invariant Deep Sets / Pairwise GNN + Forward World Model + CTDE PPO/ES, with core `pbma-core` port readiness (`TickDriver` mutable hooks between ticks, stateless `CellRng`, neighbor biomass visibility) prepared now.
