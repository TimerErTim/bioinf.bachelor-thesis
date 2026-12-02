= Methodology

To investigate large-scale ecosystem dynamics without sacrificing spatial realism or reproducibility, the simulation combines a discrete planetary cellular automaton with population-level evolutionary mechanics. Rather than treating evolution as random parameter perturbation or delegating physical laws to black-box predictors, the methodology separates abiotic planetary physics, evolutionary bookkeeping, and ecological interaction ports into distinct architectural layers.

== Design Principle: Physics of Affordances Over Hardcoded Niches

Open-ended evolutionary simulations cannot hardcode high-level outcomes such as discrete `Cyanobacteria` labels or boolean `can_fly` flags. Instead, the framework models *low-level physical, chemical, and biomechanical affordances* so that macroscopic transitions emerge continuously as lineages combine traits along environmental gradients:

- *Anaerobic methanogenesis to oxygenic photosynthesis (Great Oxidation Event):* Oxygenic phototrophy is represented as a continuous enzymatic pathway investment (`oxygenic_phototrophy`) that splits abundant water (`H2O`) using solar photons at high metabolic maintenance cost and intracellular oxidative stress (ROS). Only after lineages first harvest light via simpler anoxygenic pathways and invest in antioxidant repair (`oxidative_defense`) does water-splitting become net beneficial—gradually flooding the atmosphere with `O2`, forming UV-shielding ozone (`O3`), oxidizing methane (`CH4`), and opening aerobic heterotrophic niches @src-holland-2006-goe @src-lyons-2014-oxygen.
- *Thermal insulation to aerodynamic dispersal (exaptation):* Dermal appendages (`integument_area`) initially evolve to reduce conductive and convective heat loss in cooler habitats @src-gould-vrba-1982-exaptation. Once ambient `O2` supports higher muscular output (`locomotor_power`) and predation or rugged terrain favors smaller, lightly built organisms, increasing the lift-to-weight ratio $("integument_area" dot rho_"air") slash (M dot g)$ smoothly crosses aerodynamic glide and flight thresholds—bypassing terrain penalties and coupling dispersal directly to local wind vectors.

== Planetary Environment Simulation (`env <-> env`)

The abiotic environment is simulated on a two-dimensional discrete Euclidean grid (`World`) with configurable planetary boundary topology (polar-wrapping longitude and clamped latitude). All purely environmental physics live directly inside `pbma-core` under `PlanetPhysicsConfig`, execute without per-tick heap allocations, and produce bit-identical results across sequential and `rayon` chunk-parallel runs. Each cell maintains a rich physical state updated from a frozen snapshot of its previous state and its eight Moore neighbors:

- *Orbital solar insolation:* Each cell receives latitude- and day/night-dependent normalized irradiance (`light`) and top-of-atmosphere ultraviolet flux (`toa_uv_wm2`), governed by planetary parameters such as day length and axial tilt.
- *Atmospheric composition and Moore diffusion:* Each cell stores explicit `Atmosphere` gas amounts for `O2`, `CO2`, `CH4`, `H2O`, `O3`, `N2`, and `H2`, plus runtime-extensible `CustomGasId` slots. Pressure equalization operates via mass-conserving 8-neighbor diffusion across canonical `Direction` offsets, weighted by $1$ for cardinal neighbors and $1 slash sqrt(2)$ for diagonal neighbors.
- *Derived ambient pressure and wind advection:* Local `AmbientPressure` (`total_pa`, `air_density_kg_m3`, and barometric `scale_height_m`) is computed directly from local gas concentrations, molar masses, temperature, and planetary gravity. Spatial pressure gradients between neighboring cells, together with latitude-dependent deflection, yield a `WindVector` (`east_ms`, `north_ms`) that drives mass-conserving advective gas transport across cells.
- *Terrain geometry and geological fluxes:* Each cell carries an explicit `TerrainProfile` composed of normalized `SurfaceCover` fractions (deep water, shallow water, lowland, highland, alpine), an `UnevennessHistogram` (flat, rolling, rugged, steep), structural `shelter_cover`, and steady hydrothermal `H2`/`CO2` vent fluxes supporting early chemotrophic life.
- *Photochemistry, UV attenuation, and greenhouse balance:* Atmospheric oxygen participates in the Chapman photochemical cycle (`3 O2 <-> 2 O3`) @src-chapman-1930-ozone, and the resulting ozone column attenuates incoming `toa_uv_wm2` via Beer–Lambert absorption into surface `UvState` and discrete `UvShieldingLevel` regimes. Free `O2` also oxidizes atmospheric methane (`CH4 + 2 O2 -> CO2 + 2 H2O`), coupling biogenic gas emissions directly to radiative greenhouse equilibrium temperatures, lateral thermal diffusion, and abiotic detritus mineralization.

== Population-as-Distribution and Evolutionary Mechanics

To capture gradual local adaptation, spatial gene flow, and branching speciation without tracking individual organisms, evolutionary state and mechanics are owned directly by `pbma-core`.

=== Population State and Trait Distributions

Each cell stores a sorted vector of `(SpeciesId, Population)` entries. Rather than sharing a single immutable trait vector across the entire planet, each local `Population` entry models a deme as a continuous probability distribution over traits, storing:
- `amount`: local biomass (`PositiveF64`),
- `trait_mean_offset`: local shift relative to the parent species' centroid (`TraitVector`),
- `trait_variance`: local standing additive trait variance (`TraitVector`), and
- `neutral_drift`: neutral genetic markers tracking reproductive divergence independently of selection (`NeutralDrift`).

=== Gene Flow via Exact Gaussian-Mixture Mixing

When dispersal transfers a fraction of biomass from a source cell to a neighboring cell of the same species, the incoming and resident cohorts combine into a single distribution using exact Gaussian-mixture moments. For a resident biomass $N_1$ with local mean $mu_1$ and variance $sigma_1^2$, and an incoming biomass $N_2$ with mean $mu_2$ and variance $sigma_2^2$ (total $N = N_1 + N_2$), the merged mean and variance follow the law of total variance:
$
  mu_"new" = frac(N_1 mu_1 + N_2 mu_2, N)
$
$
  sigma_"new"^2 = frac(N_1 (sigma_1^2 + (mu_1 - mu_"new")^2) + N_2 (sigma_2^2 + (mu_2 - mu_"new")^2), N)
$
This ensures that mixing two differently adapted subpopulations naturally preserves and increases local standing variance, fueling subsequent selection without artificial variance injection.

=== Lande–Fisher Selection and Genetic Drift

During each tick's deterministic microevolution step, the kernel evaluates finite-difference fitness gradients $partial W slash partial z_k$ for each trait axis $k$ through the injected `EnvironmentInteraction` port. Following quantitative genetic theory @src-lande-1979 @src-price-1970, the local trait mean shifts proportionally to the standing variance $sigma_k^2$, the fitness gradient, and the species' allometric generation rate $M^(-1 slash 4)$:
$
  Delta mu_k prop M^(-1 slash 4) dot sigma_k^2 dot frac(partial W, partial z_k)
$
In small populations, finite sampling introduces stochastic genetic drift scaling as $1 slash sqrt(N)$ on both functional traits and neutral loci. Stabilizing or directional selection compresses standing variance, while mutational input replenishes it and rare structural jumps permit occasional larger innovations.

=== Phylogenetic Tree and Speciation Thresholds

A species is defined operationally as an evolutionary lineage whose local demes remain mutually compatible within a shared trait and genetic neighborhood. `World` maintains an explicit `PhylogeneticTree` containing all historical and extant `LineageNode` records (`id`, `name`, `parent`, `children`, `spawn_tick`, `extinct_tick`, `centroid_traits`, `centroid_neutral`, and `SpeciationCause`).

Following the Dobzhansky–Muller incompatibility principle @src-orr-1995-incompatibilities @src-coyne-orr-2004-speciation, when a local deme's combined functional and neutral divergence from its species centroid exceeds `speciation_threshold`—or when disruptive selection pushes local `trait_variance` beyond `disruptive_variance_threshold`—the kernel forks a new child `SpeciesId`, transfers the diverged deme, and re-centers its local offsets around the new centroid. Pairwise patristic and genetic distances across the tree expose four explicit `CompatibilityRegime` levels: `SameSpecies`, `HorizontalGeneTransfer`, `Hybridizable`, and `Isolated`.

== Mandatory Evolutionary Trade-Offs (Preventing a Darwinian Demon)

To prevent a single "Darwinian Demon" @src-law-1979-demon from acquiring every metabolic pathway, defensive mechanism, and broad tolerance at zero cost, the interaction physics enforce five universal constraints grounded in evolutionary ecology:

+ *Convex proteome and energy budget:* Following the principle of allocation @src-levins-1968 @src-stearns-1989-tradeoffs, active metabolic pathways and defensive traits $w_k$ contribute superlinearly to basal maintenance cost:
  $
    C_"maint" = sum_k alpha_k w_k^gamma, quad gamma approx 1.75 > 1
  $
  Because maintenance grows faster than linearly with total investment, a bloated generalist carrying unused pathways is outcompeted by lean specialists in any stable niche.
+ *Area-conserving thermal performance curve:* Following Huey and Kingsolver @src-huey-kingsolver-1989, widening a lineage's `temperature_tolerance_k` lowers its peak metabolic efficiency proportionally, preserving the integrated area under the thermal performance curve. Specialists dominate thermally stable regions while generalists retain an advantage in strongly fluctuating climates.
+ *Stoichiometric substrate limitation and mass conservation:* In accordance with Liebig's law of the minimum @src-liebig-1840, biomass synthesis cannot exceed locally available substrates (`CO2`, `H2`, `O2`, `H2O`, light, or `organic_matter`). All consumed gases are deducted from the cell's atmosphere, metabolic byproducts are emitted stoichiometrically, and dead biomass returns to `organic_matter` for detrital recycling.
+ *Redox activation valley and ROS penalty:* Water-splitting oxygenic phototrophy imposes intracellular reactive oxygen species (ROS) damage until `oxidative_defense` is sufficiently expressed, preventing unrealistic single-tick jumps across metabolic adaptive valleys.
+ *Allometric body-mass scaling:* Consistent with Kleiber's law @src-kleiber-1932 and metabolic scaling theory @src-west-1997-allometry, increasing `body_mass` ($M$) slows intrinsic reproduction ($r prop M^(-1 slash 4)$) and increases per-capita resource demand, while conferring thermal inertia and resistance against size-selective predation.

== Measuring Species Diversity

As illustrated in @tbl:example-beta-gamma-alpha-calculation of @chp:ecosystem-diversities, the number of pairwise $beta$-diversities grows quadratically with the number of $n$ local ecosystems as $vec(n, 2)$. Instead, @eq:beta-gamma-alpha-relation defines Whittaker's multiplicative relationship between mean local diversity ($alpha$), global diversity ($gamma$), and spatial differentiation ($beta$) @src:whittaker-alpha-beta-diversity @src:whittaker-vegetation-1960, yielding a single planetary turnover measure suitable for testing @chp:hypothesis:
$
  beta = gamma slash alpha
$ <eq:beta-gamma-alpha-relation>
This ratio exhibits two clear boundary regimes:
- *Minimum differentiation ($beta = 1$):* Every local ecosystem contains essentially the same species as the global pool ($alpha = gamma$), confirming global homogenization by generalists.
- *Maximum differentiation ($beta = N$):* $N$ isolated ecosystems share zero species in common ($gamma = alpha times N$), indicating complete regional specialization.

Because presence-only richness treats a community with balanced shares identically to one where a single species accounts for 99% of all biomass, the telemetry layer also evaluates two abundance-weighted indices over global relative species shares $p_i = N_i slash sum_(j=1)^S N_j$ (for $S$ live species with $N_i > 0$):
- *Shannon Diversity Index ($H'$)* @src-shannon-1948: measures information entropy in nats, equaling $0$ when one species dominates completely and $ln S$ when all $S$ species have equal biomass:
  $
    H' = -sum_(i=1)^S p_i ln p_i
  $ <eq:shannon-diversity>
- *Gini--Simpson Diversity Index ($D_"GS"$)* @src-simpson-1949: gives the probability that two individuals sampled independently at random belong to different species, bounded in $[0, 1 - 1 slash S]$:
  $
    D_"GS" = 1 - sum_(i=1)^S p_i^2
  $ <eq:simpson-diversity>

== Architectural Separation of Interaction Rules and Agent Control <approaches-agent-control>

Rather than routing all ecological dynamics through a single monolithic behavior hook, the refactored architecture separates organism–environment physics from organism–organism behavioral interactions behind strictly typed kernel ports:

=== `env <-> species` and Migration: Mechanistic Rule-Based Adapters

Interactions between organisms and their abiotic environment (`EnvironmentInteraction`, implemented in `pbma-sim` as `BiochemicalEnvInteraction`) and spatial dispersal (`MigrationPolicy`, implemented as `BiomechanicsMigration`) are intentionally kept *explicit and deterministic* (RQ2). Metabolism is governed directly by enzyme stoichiometry, thermal kinetics, and mass conservation, while dispersal combines overcrowding and habitat gradients with terrain traversability and continuous aerodynamic wind coupling. Keeping this boundary purely physical prevents uncontrolled mass or energy leaks and allows atmospheric outputs to be compared transparently against geochemical expectations such as the Great Oxidation Event.

=== `species <-> species`: Pluggable Port for Future MARL Control

Inter-species interactions (`SpeciesInteraction`, currently implemented in `pbma-sim` as `EcologicalSpeciesInteraction` for niche-overlap competition and allometric predation) are isolated behind their own kernel port. This separation is designed explicitly as the integration boundary where future Multi-Agent Reinforcement Learning (MARL) controllers can replace hand-crafted behavioral rules without risking violations of physical mass conservation or abiotic thermodynamics.

In such decentralized MARL extensions, biological agents lack an externally specified global reward and can instead be guided by intrinsic motivation signals—such as prediction-error curiosity (exploring uncertain ecological states) and social-influence rewards (favoring actions that predictably shape the responses of co-occurring species, fostering emergent predator–prey or symbiotic roles). Crucially, the framework architecture decouples training from runtime execution: behavioral models can be trained offline and deployed behind the same port interface as fast, deterministic surrogates without modifying the simulation kernel.

=== Empirical Evaluation and Exclusion of Typed-Decision Neural Models (`laya-rs`) <laya-protocol>

To test RQ1 and RQ3 empirically before finalizing the evolutionary architecture, we evaluated small, non-autoregressive "System 1" typed-decision models—specifically JevK5 @src-jevk5 and Laya (`convaiinnovations/laya`) @src-laya executed natively in Rust via `laya-rs` @src-laya-rs—as a drop-in controller for non-evolutionary single-trait population growth. Custom RL training over the full planetary grid was skipped early on because ecological interactions lack a natural single-agent reward signal and training loops would dominate implementation effort over system dynamics.

To couple `laya-rs` @src-laya-rs to the baseline `PopulationBehavior` port in a compact, inspectable manner, each `(cell, species)` decision is encoded as a rounded JSON state object (`EcoStateFeatures`) containing ten domain fields: `species` (lineage name), `temp_k` (ambient temperature), `opt_temp_k` (species optimum), `temp_diff_k` ($T - T_"opt"$), `temp_z` ($|T - T_"opt"| slash T_"tol"$), `light` (normalized irradiance in $[0, 1]$), `pop` (local focal population), `total_pop` (sum of all species in the cell), `crowd_ratio` ($N slash C_"thresh"$), and `growth_trait` (intrinsic growth rate). This state is paired with a single five-level ordinal `QType::Score` question asking *"Given the local cell environment and species traits, what is the net per-capita population growth level this tick?"* over five ordered response anchors $r_0, dots, r_4$:

+ Level 0 (`-0.08`): *strong decline* (severe temperature mismatch, darkness, or extreme overcrowding)
+ Level 1 (`-0.02`): *mild decline* (suboptimal temperature or high crowding pressure)
+ Level 2 (`0.00`): *equilibrium* (births balance deaths near carrying capacity)
+ Level 3 (`+0.08`): *moderate growth* (favorable temperature, adequate light, moderate density)
+ Level 4 (`+0.20`): *strong growth* (optimal temperature, high light, low crowding)

Given the calibrated softmax probabilities $p_0, dots, p_4$ returned by Laya, the decoded per-capita net growth rate is the expectation $hat(r) = sum_(i=0)^4 p_i r_i$, yielding a deterministic population delta $Delta N = N dot hat(r)$. Because general-purpose checkpoints are not trained on ecological dynamics, three progressive stages are evaluated against a held-out reference surface:
(1) *zero-shot baseline* inference,
(2) *RLCD domain fine-tuning* via `laya::Trainer` (REINFORCE with Gaussian logit exploration and group-mean baselines maximizing a strictly proper scoring rule @src-laya-rs), measuring regression accuracy and Expected Calibration Error (ECE) @src-guo-calibration-2017, and
(3) *classical ML distillation* into a 64-tree Random Forest regressor @src-breiman-random-forests-2001 (`smartcore` @src-smartcore) over 13-dimensional `EcoStateFeatures` vectors (adding `tolerance_k`, `o2`, `co2`, and `crowding_thresh`) to replace multi-second transformer forward passes with microsecond tree evaluation.

As reported in the empirical benchmark, invoking a 421M-parameter transformer per `(cell, species, tick)` proved orders of magnitude too slow for spatial cellular automata (`~2.9 s` per uncached query on CPU) and exhibited near-zero zero-shot continuous fit ($R^2 approx -0.01$). Consequently, `crates/pbma-laya` is retained strictly as an empirical benchmark for RQ1/RQ3 and excluded from the refactored evolutionary workspace, concentrating the active simulation core on the physically grounded trait-distribution architecture described above.
