= Methodology

To investigate large-scale ecosystem dynamics without sacrificing spatial realism, long-horizon physical stability, or reproducibility, the simulation combines a discrete planetary cellular automaton with continuous trait-distribution evolution and modular interaction ports. Rather than delegating physical laws to black-box predictors or hardcoding high-level biological labels, the methodology separates abiotic planetary physics, evolutionary bookkeeping, and interchangeable behavioral controllers into strictly typed architectural layers.

== Design Principle: Universal Biophysical Affordances Over Hardcoded Niches

Open-ended evolutionary simulations cannot hardcode taxonomic outcomes such as discrete `Cyanobacteria` labels or boolean `can_fly` flags. Instead, the framework models *low-level physical, chemical, and biomechanical affordances* across a single universal biophysical trait manifold so that macroscopic transitions emerge continuously along environmental gradients:

- *Anaerobic methanogenesis to oxygenic photosynthesis (Great Oxidation Event):* Phototrophic and redox capabilities evolve along continuous enzymatic investment axes (`ChemotrophyEffort`, `PhototrophyEffort`, `AerobicRedox`). Water-splitting photosynthesis becomes net beneficial only once lineages pair light harvesting with sufficient `DefenseInvestment` against intracellular reactive oxygen species (ROS), gradually flooding the atmosphere with `O2`, forming UV-shielding ozone (`O3`), oxidizing methane (`CH4`), and unlocking aerobic heterotrophic niches @src:holland-2006-goe @src:lyons-2014-oxygen.
- *Thermal insulation to aerodynamic dispersal (exaptation):* Surface structures (`SurfaceExchange`) initially reduce heat loss in cold regions @src:gould-vrba-1982-exaptation. Once elevated atmospheric `O2` supports sustained `LocomotorPower` and rugged terrain or predation favors lighter bodies, an increasing aerodynamic loading ratio $("SurfaceExchange" dot rho_"air") slash (M dot g)$ crosses a physical gliding and flight threshold without any hardcoded `can_fly` rule.

== Planetary Environment Simulation (`env <-> env`)

The physical environment runs on a two-dimensional cell grid (`World`) with configurable boundary topologies (`Planetary` wrapping longitude and mirroring poles, `Toroidal`, or `Clamped`). All abiotic rules live inside `pbma-core` under `PlanetPhysicsConfig`, reuse pre-allocated buffers with zero hot-loop heap allocations, and remain bit-identical across single-threaded and `rayon` chunk-parallel execution (`CHUNK_SIZE = 16`). Each cell updates from the previous tick's frozen snapshot and its eight Moore neighbors:

- *Orbital solar insolation:* Latitude, day length, and axial tilt determine incident sunlight (`light`) and top-of-atmosphere ultraviolet flux (`toa_uv_wm2`).
- *Atmospheric composition, Moore diffusion, and normalized wind advection:* Each cell tracks explicit `Atmosphere` quantities for `O2`, `CO2`, `CH4`, `H2O`, `O3`, `N2`, and `H2`, plus optional custom gases (`CustomGasId`). Gases diffuse conservatively across the 8 neighbors weighted by $1$ on cardinal edges and $1 slash sqrt(2)$ on diagonals. Local `AmbientPressure` (surface pressure $P$ in Pascals, air density $rho_"air"$, and scale height) derives from column mass, molar mass, temperature, and gravity $g$. Crucially, wind acceleration is driven by *normalized relative pressure gradients* $nabla P slash P_"center"$ combined with latitude Coriolis deflection, preventing the `±35 m/s` velocity saturation observed when scaling raw Pascal differences directly.
- *Closed biogeochemical and thermodynamic loops:* Long deep-time runs (5,000+ ticks) require bounded atmospheric mass and temperature rather than artificial hard clamps that erase climate--biosphere feedbacks:
  + *Temperature-dependent silicate weathering sink:* Hydrothermal `CO2` injection is balanced by a weathering and carbon-burial sink $-gamma_w ["CO"_2] exp((T - T_0) slash T_w)$, creating a self-regulating habitable steady state (while remaining toggleable via `weathering_enabled = false` for exact closed-transport verification tests).
  + *Gravity-scaled `H2` escape and Clausius–Clapeyron `H2O` cap:* Light molecular hydrogen escapes to space proportionally to planetary thermal velocity relative to surface gravity $g$, and atmospheric water vapor is bounded by a temperature-dependent saturation curve mimicking Clausius–Clapeyron condensation.
  + *Ozone, UV shielding, and radiative greenhouse balance:* Oxygen feeds the Chapman ozone cycle (`3 O2 <-> 2 O3`) @src:chapman-1930-ozone, whose column attenuates incoming UV exponentially via Beer–Lambert absorption (`UvState`, `UvShieldingLevel`). Free `O2` oxidizes methane (`CH4 + 2 O2 -> CO2 + 2 H2O`), tying biological gas release to greenhouse warming, thermal diffusion, and strict mortality-only recycling into `organic_matter`.
- *Terrain geometry and proportional substrate conservation:* Each cell stores a `TerrainProfile` (`SurfaceCover`, `UnevennessHistogram`, `shelter_cover`, and hydrothermal `H2`/`CO2` vents). When multiple species draw from the same abiotic pool, cell-level demand scaling prorates consumption whenever total demand exceeds available supply, enforcing strict stoichiometric conservation regardless of species ordering.

== Universal Trait Space, Metabolic Scaling, and Evolutionary Mechanics

To bridge microbial origins, pelagic macrofauna, terrestrial colonization, and endothermic flight inside one continuous state space, the framework pairs a 13-axis biophysical trait manifold with MTE-grounded parameter reduction and quantitative-genetic dynamics.

=== MTE Allometric Parameter Reduction (`AllometricBaseParams`)

Rather than tuning over a hundred independent constants across pathways and biomechanics, biological rates derive from eight fundamental `AllometricBaseParams` grounded in the Metabolic Theory of Ecology (MTE) @src:brown-2004-mte, Dynamic Energy Budget (DEB) theory @src:kooijman-2010-deb, and the Madingley General Ecosystem Model @src:harfoot-2014-madingley. Individual metabolic demand scales with body mass $M$ (in kg) and temperature $T$ (in K) as
$
  B(M, T) = b_0 M^(3 slash 4) exp(-frac(E_a, k_B T))
$ <eq:mte-metabolic-rate>
Dividing by $M$ yields mass-specific basal maintenance, generation turnover, and evolutionary rate scaling proportionally to $M^(-1 slash 4) exp(-E_a slash (k_B T))$. Thermal inertia, dispersal speed, and optimal predator--prey body-mass ratios likewise derive directly from $(M, T)$ and planetary gravity $g$, collapsing free biological constants onto physical master parameters.

=== The 13 Universal Biophysical Traits and Tier 1 Threshold Gating

Each species occupies a shared $RR^13$ continuous manifold (`CoreTrait`) spanning 20 orders of magnitude in body mass:
+ `LogBodyMass` ($log_(10) M in [-15, 5]$ kg, from $10^(-15)$ kg microbes to $10^5$ kg megafauna),
+ `OptimalTemperatureK` ($[180, 400]$ K),
+ `TemperatureToleranceK` ($[1.5, 60]$ K),
+ `EndothermyEffort` ($[0, 1]$, metabolic thermoregulation),
+ `ChemotrophyEffort` ($[0, 1]$, inorganic/methane/`H2` redox metabolism),
+ `PhototrophyEffort` ($[0, 1]$, solar harvesting from anoxygenic to oxygenic),
+ `HeterotrophyEffort` ($[0, 1]$, detrital uptake from fermentation to aerobic respiration),
+ `PredationEffort` ($[0, 1]$, active heterotrophic capture),
+ `AerobicRedox` ($[0, 1]$, anaerobic tolerance to obligate oxidative metabolism),
+ `DefenseInvestment` ($[0, 1]$, cell walls, ROS/UV defense, scales, and armor),
+ `SurfaceExchange` ($[0, 1]$, membrane area, gills, lungs, plumage, and wings),
+ `LocomotorPower` ($[0, 1]$, flagella, fins, limbs, and flight power), and
+ `MediumAffinity` ($[-1, 1]$, aquatic $-1$ to terrestrial/aerial $+1$).

Under *Tier 1 biophysical threshold gating*, macroscopic capabilities unlock smoothly when physical prerequisites are satisfied: macrofauna (`LogBodyMass > -6`) require ambient `O2` paired with `AerobicRedox`; terrestrial life (`MediumAffinity > 0`) incurs UV damage unless ozone or `DefenseInvestment` shields it alongside gravitational support cost; and gliding/flight emerges when `SurfaceExchange * rho_air / (M * g)` and `LocomotorPower` cross aerodynamic thresholds. Dynamically spawning new unlabeled `CustomTraitId` axes during a run (*Tier 2*) is intentionally not mixed into hand-written biophysical rules because mechanistic physics cannot assign physical meaning to arbitrary unlabeled dimensions; instead, arbitrary-$D$ unlabeled `CustomTraitId` vectors are evaluated directly in the rule-free RL track below.

=== Population Distributions, Exponential Integration, and Gene Flow

Each cell holds a sorted list of `(SpeciesId, Population)` demes representing local Gaussian trait distributions with `amount` ($N$, biomass), `trait_mean_offset` ($Delta mu$), `trait_variance` ($sigma^2$), and four `NeutralDrift` loci. To preserve strict positivity without Euler overshoot or subnormal "zombie demes" (`1e-300`), local biomass integrates in log-space over ecological step $Delta t_"eco"$:
$
  N_(t+1) = N_t exp("clamp"(r dot Delta t_"eco", -2.5, 1.5))
$ <eq:exp-biomass-update>
where $r approx ln W$ is the net per-capita Malthusian growth rate. Any deme falling below `extinction_floor = 1e-4` is pruned cleanly. When migrating individuals join a resident deme of the same species, `merge_gene_flow` combines them using exact Gaussian-mixture statistics (law of total mean and variance):
$
  mu_"new" = frac(N_1 mu_1 + N_2 mu_2, N_1 + N_2)
$
$
  sigma_"new"^2 = frac(N_1 (sigma_1^2 + (mu_1 - mu_"new")^2) + N_2 (sigma_2^2 + (mu_2 - mu_"new")^2), N_1 + N_2)
$
Mixing differently adapted subpopulations naturally widens local standing variance without artificial noise.

=== Lande–Fisher Selection, Coevolutionary Gradients, and SPSA

Following Fisher @src:fisher-1930, Price @src:price-1970, and Lande @src:lande-1979, local trait means shift proportionally to standing variance $sigma_k^2$, the MTE rate factor $M^(-1 slash 4)$, and the gradient of the Malthusian growth rate $r approx ln W$:
$
  Delta mu_k prop M^(-1 slash 4) dot sigma_k^2 dot frac(partial r, partial z_k)
$ <eq:lande-selection>
Standing variance $sigma_k^2$ updates via stabilizing/disruptive curvature $partial^2 r slash partial z_k^2$, mutational replenishment, and genetic drift scaling as $1 slash sqrt(N)$, alongside rare structural trait jumps. Crucially, `pbma-core` evaluates selection gradients over *both* `EnvironmentInteraction` and focal `SpeciesInteraction` (`include_species_interaction_gradient = true`), ensuring that predation, `DefenseInvestment`, and defensive `LogBodyMass` experience genuine coevolutionary selection rather than paying pure maintenance costs.

To keep all interaction ports black-box and pluggable without requiring hand-written Jacobians, `EvolutionConfig` supports two derivative estimators (paired with optional `microevolution_stride`):
- *`CentralFiniteDiff`:* perturbs each active trait axis $plus.minus epsilon$, requiring $1 + 2 D$ fitness evaluations per deme for exact axis-aligned partial derivatives.
- *`SpsaPerturbation`:* uses Spall's Simultaneous Perturbation Stochastic Approximation @src:spall-1992-spsa, perturbing all $D$ dimensions simultaneously along a random Rademacher vector $bold(Delta) in {-1, +1}^D$ with only *two* evaluations independent of dimension $D$:
  $
    hat(g)_k = frac(r(bold(z) + c bold(Delta)) - r(bold(z) - c bold(Delta)), 2 c Delta_k)
  $ <eq:spsa-gradient>

=== Speciation, Compatibility Tiers, and Distribution-Aware Phylogenetics

Inspired by Dobzhansky–Muller incompatibilities @src:orr-1995-incompatibilities @src:coyne-orr-2004-speciation, when a local deme diverges past `speciation_threshold` or disruptive variance exceeds `disruptive_variance_threshold`, the kernel splits a daughter `SpeciesId` into `PhylogeneticTree` and slowly recenters living species centroids (`centroid_recenter_rate`) so long-horizon turnover continues without freezing. `CompatibilityRegime` classifies lineage pairs into four tiers (`SameSpecies`, `Hybridizable`, `HorizontalGeneTransfer`, and `Isolated`), where both `Hybridizable` and `HorizontalGeneTransfer` are currently operationalized as microbial horizontal gene transfer (HGT) of beneficial trait offsets.

Rather than recording only static birth-time centroids, each `LineageNode` maintains live biomass-weighted $(bold(mu)_s (t), bold(sigma)_s^2 (t))$, neutral drift markers, and cumulative phenotypic path length $ell_s$, and exports proper bifurcating Newick trees with selectable `BranchLengthMode` (`ChronogramTicks`, `PhenotypicPath`, `NeutralDrift`). Continuous-distribution tree inference compares three pairwise metrics across extant Gaussian populations $cal(N)(bold(mu)_a, "diag"(bold(sigma)_a^2))$:
+ *Variance-Scaled Euclidean:* centroid distance standardized by global trait variance.
+ *Bhattacharyya and Hellinger Distance:* from the closed-form diagonal Gaussian Bhattacharyya divergence $D_B$ @src:bhattacharyya-1943, the *Hellinger distance* $D_H = sqrt(1 - exp(-D_B)) in [0, 1]$ captures both mean divergence and niche-breadth overlap while satisfying all metric axioms.
+ *2-Wasserstein Distance ($W_2$):* Euclidean distance over standardized $(bold(mu), bold(sigma))$ pairs.

Because mass-specific evolutionary rates scale as $M^(-1 slash 4)$ and violate a strict molecular clock, we reconstruct trees using *Neighbor-Joining (NJ)* @src:saitou-nei-1987-nj alongside *UPGMA* as an ultrametric baseline. Inferred trees are audited against the exact genealogical `PhylogeneticTree` using cophenetic correlation, normalized unrooted Robinson–Foulds distance, *Faith's Phylogenetic Diversity (PD)* @src:faith-1992-pd, and *convergent-evolution detection* @src:felsenstein-1985-pcm (pairs with small phenotypic $D_H$ despite large genealogical patristic distance).

== Mandatory Evolutionary Trade-Offs (Preventing a "God Species")

Five physical constraints in the mechanistic adapters prevent unrealistic "Darwinian Demons" @src:law-1979-demon:

+ *Convex proteome allocation budget:* Following the principle of allocation @src:levins-1968 @src:stearns-1989-tradeoffs, carrying multiple metabolic and functional investments $w_k$ imposes superlinear maintenance cost:
  $
    C_"maint" = sum_k alpha_k w_k^gamma, quad gamma approx 1.75 > 1
  $
  so lean specialists outcompete bloated generalists in any stable niche.
+ *Area-conserving thermal performance:* Following Huey and Slatkin @src:huey-slatkin-1976 and Huey and Kingsolver @src:huey-kingsolver-1989, widening `TemperatureToleranceK` lowers peak efficiency at `OptimalTemperatureK` to conserve the area under the thermal performance curve.
+ *Stoichiometric limitation:* Per Liebig's law of the minimum @src:liebig-1840, biomass synthesis is capped by the scarcest local substrate and proportional cell demand, and dead biomass recycles into `organic_matter`.
+ *Oxidative stress barrier:* Oxygenic phototrophy creates harmful intracellular ROS until `DefenseInvestment` co-evolves alongside it.
+ *Allometric scaling:* Under MTE @src:brown-2004-mte, larger `LogBodyMass` slows turnover ($M^(-1 slash 4)$) while improving thermal inertia and predation advantage.

== Measuring Spatial and Abundance-Weighted Biodiversity

As illustrated in @tbl:example-beta-gamma-alpha-calculation of @chp:ecosystem-diversities, pairwise ecosystem comparisons scale quadratically. Instead, @eq:beta-gamma-alpha-relation defines Whittaker's multiplicative turnover @src:whittaker-alpha-beta-diversity @src:whittaker-vegetation-1960. Explicitly, a species counts toward local cell richness $alpha_c$ whenever its local biomass exceeds `extinction_floor = 1e-4`, $alpha$ is the mean richness across inhabited cells, and global richness $gamma$ counts species exceeding `extinction_floor` in at least one cell:
$
  beta = gamma slash alpha
$ <eq:beta-gamma-alpha-relation>
This ratio spans two boundary regimes: *global homogenization* ($beta -> 1$, $alpha approx gamma$) and *complete regional specialization* ($beta -> N$ across $N$ disjoint communities). Because presence-only counts treat rare and dominant species equally, telemetry also records two abundance-weighted indices over global biomass shares $p_i = N_i slash sum_(j=1)^S N_j$:
- *Shannon Diversity Index ($H'$)* @src:shannon-1948:
  $
    H' = -sum_(i=1)^S p_i ln p_i
  $ <eq:shannon-diversity>
- *Gini--Simpson Diversity Index ($D_"GS"$)* @src:simpson-1949:
  $
    D_"GS" = 1 - sum_(i=1)^S p_i^2
  $ <eq:simpson-diversity>

== Architectural Separation of Interaction Rules and Adaptive Control <approaches-agent-control>

The refactored architecture cleanly isolates `pbma-core` (planetary physics, trait evolution, phylogeny, and strided phylogeny-separated `TRACE_FORMAT_VERSION = 3` CBOR traces) from pluggable biological interaction ports.

=== Stage 1: Empirical Evaluation of Typed Decision Models (`laya-rs`) <laya-protocol>

To test RQ1 and RQ3 before designing Stage 2, we evaluated non-autoregressive "System 1" typed decision models via `laya-rs` @src:laya-rs running Laya (`convaiinnovations/laya`) @src:laya (with JevK5 @src:jevk5 noted only as an earlier open-weight candidate not evaluated in this thesis) as a drop-in controller for non-evolutionary single-trait growth. Each `(cell, species)` state is serialized as a rounded JSON object (`EcoStateFeatures`: `species`, `temp_k`, `opt_temp_k`, `temp_diff_k`, `temp_z`, `light`, `pop`, `total_pop`, `crowd_ratio`, `growth_trait`) paired with a five-level ordinal `QType::Score` prompt spanning `r_0 = -0.08` (*strong decline*), `r_1 = -0.02` (*mild decline*), `r_2 = 0.00` (*equilibrium*), `r_3 = +0.08` (*moderate growth*), and `r_4 = +0.20` (*strong growth*), decoded via expectation $hat(r) = sum_(i=0)^4 p_i r_i$ and $Delta N = N dot hat(r)$.

We benchmarked three progressive stages against a held-out reference surface: (1) *zero-shot baseline* inference, (2) *RLCD fine-tuning* via `laya::Trainer` measuring regression $R^2$ and Expected Calibration Error (ECE) @src:guo-calibration-2017, and (3) *knowledge distillation* @src:hinton-2015-distillation into a 64-tree `smartcore` @src:smartcore Random Forest regressor @src:breiman-random-forests-2001 over 13-dimensional feature vectors (adding `tolerance_k`, `o2`, `co2`, and `crowding_thresh`). As shown in the Stage 1 benchmark, executing a 421M-parameter transformer per `(cell, species, tick)` (`~2.9 s` uncached on CPU) is prohibitive for cellular automata, yields poor zero-shot fit ($R^2 approx -0.01$) and severe miscalibration, and couples decisions to fixed English JSON field names. Consequently, `crates/pbma-laya` is retained as a Stage 1 benchmark artifact outside the active workspace.

=== Stage 2: Non-DL Predictability-Reward RL on Arbitrary Unlabeled Traits

To eliminate hand-coded `EnvironmentInteraction` and `SpeciesInteraction` formulas without inheriting Stage 1's transformer latency or semantic trait-label coupling, Stage 2 introduces rule-free reinforcement learning over *arbitrary unlabeled `CustomTraitId` vectors* $bold(z)_i in RR^D$. Each agent (local species deme $i$) receives an intrinsic reward grounded in homeostatic RL @src:homeostatic-rl, surprise minimization @src:berseth-2021-smirl @src:suri-2022-emix, social influence @src:jaques-2019-social-influence, and predictive information @src:ay-2008-predictive-info @src:der-martius-2012-playful.

*Avoiding the Dark Room / Extinction Degeneracy:* Rewarding raw negative prediction error $-\|hat(bold(x))_(-i,t+1) - bold(x)_(-i,t+1)\|^2$ fails immediately: an agent maximizes predictability by driving co-occurring peers to extinction ($0 -> 0$) or freezing all ecological interaction. To prevent this trivial collapse, we enforce a minimal `ThermodynamicFloor` (bounded cell energy budget and mass-conserving trophic transfer efficiency $eta$) and combine *homeostatic survival* $u_"homeo"(N_i)$ with *Predictive Information*—the log-ratio of Welford marginal variance $sigma_("marg", j)^2$ to online Recursive Least Squares (RLS) conditional prediction-error variance $sigma_("cond", j)^2$:
$
  R_i(t) = w_"surv" u_"homeo"(N_i) + w_"PI" dot frac(1, 2) sum_j ln frac(sigma_("marg", j)^2 + epsilon, sigma_("cond", j)^2 + epsilon) - w_"cost" ||bold(a)_i||^2
$ <eq:predictive-info-reward>
Here, driving the ecosystem to a static or dead state collapses $sigma_("marg", j)^2 -> 0$ alongside $sigma_("cond", j)^2$, eliminating the predictive-information gain, whereas thriving, law-like coexistence yields high conditional predictability relative to rich marginal dynamics.

We implement and benchmark three pure-Rust (`#![deny(unsafe_code)]`) non-DL controllers @src:sutton-barto-2018 behind the kernel ports:
+ *`Bilinear-NES`:* Parameterizes environment coupling as $bold(e)^top W_e bold(z)_i$ and species coupling as $bold(z)_i^top W_"sym" bold(z)_j + bold(z)_i^top (A - A^top) bold(z)_j$ trained via Natural Evolution Strategies. The skew-symmetric term $A - A^top$ enforces exact antisymmetric (predator--prey / donor--recipient) conservation by construction and scales effortlessly across arbitrary unlabeled dimensions $D$.
+ *`RFF-AC`:* Maps unlabeled `(z_i, z_j, e)` inputs through deterministic Random Fourier Features $bold(phi)(bold(x)) = sqrt(2 slash M) cos(Omega bold(x) + bold(b))$ feeding a linear Actor-Critic updated online at microsecond cost.
+ *`Tile-Q`:* Applies CMAC tile-coded tabular Q-learning over permutation- and label-invariant trait geometry (`||z_i - z_j||`, dot product `z_i · z_j`, biomass ratio, and crowding) to select discrete interaction modes.

=== Architectural Trade-Offs and Deferred Deep RL Roadmap (ADR-7 to ADR-14)

The Stage 2 design reflects a coherent set of architectural trade-offs (documented as ADR-7 through ADR-14): closing biogeochemical loops rather than imposing artificial clamps (ADR-7); incorporating `SpeciesInteraction` in Lande–Fisher gradients with selectable FD/SPSA estimators (ADR-8); deriving rates from `AllometricBaseParams` (ADR-9); adopting Tier 1 universal 13-axis gating while reserving unlabeled `CustomTraitId` axes for RL (ADR-10); using Hellinger + NJ over live trait distributions (ADR-11); separating `PhylogeneticTree` into strided `TRACE_FORMAT_VERSION = 3` CBOR frames (ADR-12); and validating predictability-reward RL via fast non-DL controllers in pure Rust (ADR-13). Full neural MARL (permutation-invariant Deep Sets or pairwise GNNs coupled with a forward world model and CTDE PPO) is deliberately deferred to future work (ADR-14), while `pbma-core` already exposes sequential `&mut` policy hooks between ticks on `TickDriver`, stateless `CellRng`, and neighbor-biomass context so GPU-accelerated neural policies can drop in without altering the kernel.
