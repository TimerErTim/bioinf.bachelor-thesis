= Methodology

To investigate large-scale ecosystem dynamics without sacrificing spatial realism or reproducibility, the simulation combines a discrete planetary cellular automaton with population-level evolutionary mechanics. Rather than treating evolution as random parameter perturbation or delegating physical laws to black-box predictors, the methodology separates abiotic planetary physics, evolutionary bookkeeping, and ecological interaction ports into distinct architectural layers.

== Design Principle: Physics of Affordances Over Hardcoded Niches

Open-ended evolutionary simulations cannot hardcode high-level outcomes such as discrete `Cyanobacteria` labels or boolean `can_fly` flags. Instead, the framework models *low-level physical, chemical, and biomechanical affordances* so that macroscopic transitions emerge continuously as lineages combine traits along environmental gradients:

- *Anaerobic methanogenesis to oxygenic photosynthesis (Great Oxidation Event):* Oxygenic phototrophy is represented as a continuous enzymatic pathway investment (`oxygenic_phototrophy`) that splits abundant water (`H2O`) using solar photons at high metabolic maintenance cost and intracellular oxidative stress (ROS). Only after lineages first harvest light via simpler anoxygenic pathways and invest in antioxidant repair (`oxidative_defense`) does water-splitting become net beneficial—gradually flooding the atmosphere with `O2`, forming UV-shielding ozone (`O3`), oxidizing methane (`CH4`), and opening aerobic heterotrophic niches @src-holland-2006-goe @src-lyons-2014-oxygen.
- *Thermal insulation to aerodynamic dispersal (exaptation):* Skin coverings (`integument_area`, like proto-feathers) initially evolve to reduce heat loss in cold regions @src-gould-vrba-1982-exaptation. Once higher atmospheric `O2` enables stronger movement (`locomotor_power`) and rugged terrain or ground predators favor lighter, less armored bodies, a rising surface-area-to-weight ratio $("integument_area" dot rho_"air") slash (M dot g)$ crosses a physical gliding threshold—helping light lineages cross steep cliffs and ride local winds without any hardcoded `can_fly` rule.

== Planetary Environment Simulation (`env <-> env`)

The physical environment runs on a two-dimensional cell grid (`World`) with configurable edges (wrapping around longitude like a globe and clamping at the poles). All environment-to-environment rules are built directly into `pbma-core` under `PlanetPhysicsConfig`, reuse pre-allocated buffers with zero heap allocations during ticks, and stay bit-identical across single-threaded and `rayon` parallel runs. Each cell updates from the previous tick's frozen snapshot and its eight surrounding neighbors:

- *Orbital solar insolation:* Each cell receives latitude- and day/night-dependent sunlight (`light`) and top-of-atmosphere ultraviolet radiation (`toa_uv_wm2`), governed by day length and axial tilt.
- *Atmospheric composition and Moore diffusion:* Each cell tracks explicit `Atmosphere` amounts for `O2`, `CO2`, `CH4`, `H2O`, `O3`, `N2`, and `H2`, plus optional custom gases via `CustomGasId`. Gases equalize pressure through mass-conserving 8-neighbor diffusion across `Direction` offsets, weighted by $1$ on straight edges and $1 slash sqrt(2)$ on diagonals.
- *Derived ambient pressure and wind advection:* Local `AmbientPressure` (pressure in Pascals, air density, and scale height) derives directly from column gas amounts, molar masses, temperature, and planetary gravity. Pressure differences between neighbors, combined with latitude Coriolis deflection, produce a `WindVector` (`east_ms`, `north_ms`) that moves gases across cells while conserving total mass.
- *Terrain geometry and geological vents:* Each cell stores an explicit `TerrainProfile` with normalized `SurfaceCover` shares (deep ocean, shallow water, lowland, highland, alpine), an `UnevennessHistogram` (flat, rolling, rugged, steep slopes), structural `shelter_cover`, and steady hydrothermal `H2`/`CO2` vent inflows that nourish early life.
- *Ozone, UV shielding, and greenhouse balance:* Oxygen feeds into the Chapman ozone cycle (`3 O2 <-> 2 O3`) @src-chapman-1930-ozone, and the ozone column filters incoming UV exponentially via Beer–Lambert absorption into `UvState` and a readable `UvShieldingLevel`. Free `O2` also oxidizes atmospheric methane (`CH4 + 2 O2 -> CO2 + 2 H2O`), tying biological gas release directly to greenhouse warming, heat diffusion across neighbors, and breakdown of dead organic matter.

== Population Distributions and Evolutionary Mechanics

To let populations adapt gradually, exchange genes during migration, and split into new species over time, the core evolutionary mechanics live directly in `pbma-core`.

=== Population State and Trait Distributions

Each cell holds a sorted list of `(SpeciesId, Population)` entries. Rather than forcing every member of a species across the whole planet to share identical traits, each local `Population` acts like a small regional group (a local distribution) storing:
- `amount`: local biomass (`PositiveF64`),
- `trait_mean_offset`: how far the local average shifts from the species' main traits (`TraitVector`),
- `trait_variance`: how much trait spread exists locally to fuel natural selection (`TraitVector`), and
- `neutral_drift`: four neutral genetic markers that drift randomly over time to track reproductive isolation (`NeutralDrift`).

=== Gene Flow via Exact Gaussian-Mixture Mixing

When individuals migrate into a cell that already holds the same species, the framework merges the incoming and resident groups using exact mixture statistics. For resident biomass $N_1$ (mean $mu_1$, variance $sigma_1^2$) and incoming biomass $N_2$ (mean $mu_2$, variance $sigma_2^2$, total $N = N_1 + N_2$), the combined mean and variance follow the law of total variance:
$
  mu_"new" = frac(N_1 mu_1 + N_2 mu_2, N)
$
$
  sigma_"new"^2 = frac(N_1 (sigma_1^2 + (mu_1 - mu_"new")^2) + N_2 (sigma_2^2 + (mu_2 - mu_"new")^2), N)
$
As a result, mixing two differently adapted groups naturally widens local trait spread, giving evolution fresh material without artificial randomness.

=== Lande–Fisher Selection and Genetic Drift

In every tick, `pbma-core` measures how small trait changes ($plus.minus epsilon$) affect growth through the `EnvironmentInteraction` port to estimate fitness slopes $partial W slash partial z_k$. Following Lande's and Price's equations @src-lande-1979 @src-price-1970, the local mean trait moves in the direction of higher fitness, scaled by current trait variance $sigma_k^2$ and the species' body-size reproduction factor $M^(-1 slash 4)$:
$
  Delta mu_k prop M^(-1 slash 4) dot sigma_k^2 dot frac(partial W, partial z_k)
$
Small populations experience stronger random genetic drift scaling as $1 slash sqrt(N)$ on both active traits and neutral markers. Natural selection trims excess spread toward an optimum, mutations slowly refill variance, and rare random trait jumps allow lineages to cross into newly viable metabolic pathways.

=== Family Tree (Phylogeny) and Speciation Thresholds

In this framework, a species is a branch of populations that remain genetically close enough to mix. `World` keeps a complete `PhylogeneticTree` holding every living and extinct `LineageNode` (`id`, `name`, `parent`, `children`, `spawn_tick`, `extinct_tick`, centroid traits and drift markers, and `SpeciationCause`).

Inspired by Dobzhansky–Muller genetic incompatibilities @src-orr-1995-incompatibilities @src-coyne-orr-2004-speciation, when a local group drifts far enough from its species center (`speciation_threshold`)—or when competing pressures split local trait variance past `disruptive_variance_threshold`—the kernel creates a new child `SpeciesId`, moves or splits the diverged group cleanly, and resets its local offset around the new centroid. Distance along the family tree branches (patristic distance) and trait differences sort any pair of species into four clear compatibility levels (`CompatibilityRegime`): `SameSpecies`, `Hybridizable`, `HorizontalGeneTransfer`, and `Isolated`.

== Mandatory Evolutionary Trade-Offs (Preventing a "God Species")

Without limits, evolution would quickly favor an unrealistic "Darwinian Demon" @src-law-1979-demon that runs every metabolism, shrugs off UV and oxygen, and survives every climate at zero cost. Five rules in the interaction adapters prevent this:

+ *Convex proteome maintenance cost:* Following the principle of allocation @src-levins-1968 @src-stearns-1989-tradeoffs, carrying multiple metabolic enzymes and heavy defenses $w_k$ increases baseline upkeep faster than linearly:
  $
    C_"maint" = sum_k alpha_k w_k^gamma, quad gamma approx 1.75 > 1
  $
  A bloated generalist carrying idle machinery is therefore beaten by lean specialists inside any steady niche.
+ *Area-conserving temperature curve:* Following Huey and Kingsolver @src-huey-kingsolver-1989, widening `temperature_tolerance_k` reduces peak efficiency at the optimum so the total area under the thermal curve stays bounded. Specialists dominate steady climates, while generalists survive fluctuating regions.
+ *Limited nutrients and mass balance:* Following Liebig's law of the minimum @src-liebig-1840, growth stops when the scarcest local input (`CO2`, `H2`, `O2`, `H2O`, light, or organic matter) runs out, and dying biomass recycles back into `organic_matter`.
+ *Oxidative stress barrier:* Water-splitting photosynthesis generates harmful intracellular reactive oxygen species (ROS), hurting growth until `oxidative_defense` is raised alongside it.
+ *Body-mass scaling:* Following Kleiber @src-kleiber-1932 and West et al. @src-west-1997-allometry, larger `body_mass` ($M$) slows reproduction ($M^(-1 slash 4)$) and increases upkeep, while helping organisms resist cold and outmatch smaller prey.

== Measuring Species Diversity

As illustrated in @tbl:example-beta-gamma-alpha-calculation of @chp:ecosystem-diversities, counting pairwise differences between $n$ ecosystems grows as $vec(n, 2)$. Instead, @eq:beta-gamma-alpha-relation defines Whittaker's multiplicative turnover between mean local richness ($alpha$) and global richness ($gamma$) @src:whittaker-alpha-beta-diversity @src-whittaker-vegetation-1960, giving a single planet-wide differentiation score to test @chp:hypothesis:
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
