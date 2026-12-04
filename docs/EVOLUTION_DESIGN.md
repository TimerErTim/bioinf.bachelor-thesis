# Evolutionary Simulation Architecture (`pbma` Rework)

Design specification and architectural decision record for evolving, open-ended population-based multi-agent simulations in `pbma`.

---

## 1. Why the First Baseline Stalled

The initial `pbma` prototype modeled population growth as an 8-parameter closed-form function (`FormulaBehavior`) coupled to passive gas diffusion (`DiffusionStep`) and random coin-flip species cloning (`VariationEngine`). That setup could not demonstrate genuine evolutionary dynamics for five structural reasons:

1. **No closed-loop biochemistry or matter conservation:** `PopulationBehavior::update` returned only a scalar population delta. Species could not consume substrates (`CO2`, `H2`, `organic_matter`) or emit metabolic waste (`CH4`, `O2`) into the environment, and `EnvState` helpers such as ozone shielding and radiative greenhouse warming were disconnected from the tick loop.
2. **No trade-offs ("Darwinian Demon"):** `VariationEngine` drifted `optimal_temperature` and `growth_rate` without energetic or physiological cost, allowing a single optimal generalist to dominate without constraint.
3. **No within-species variation or gene flow:** Traits were stored immutably on global `Species` definitions. Isolated subpopulations could not adapt gradually before crossing a speciation boundary.
4. **Lack of physical affordances:** Without terrain geometry, atmospheric pressure/wind, organic matter recycling, or multi-pathway biochemistry, novel strategies could not emerge.
5. **Misplaced ML granularity (`laya-rs`):** Invoking a transformer classifier per `(cell, species, tick)` (`~2.9 s/query`, `R^2 = -0.01`) was both orders of magnitude too slow for spatial cellular automata and mismatched for continuous numerical dynamics.

**Decision (`crates/pbma-laya`):** Exclude `crates/pbma-laya` indefinitely from the Cargo workspace so development focuses cleanly on a mechanistic, physically grounded evolutionary architecture.

---

## 2. Core Principle: Physics of Affordances Over Hardcoded Niches

Open-ended evolution cannot hardcode high-level outcomes such as `SpeciesType::Cyanobacteria` or `can_fly: bool`. Instead, the framework provides **low-level physical, chemical, and mechanical affordances** so macroscopic evolutionary transitions arise as combinations of continuous traits exploiting spatial and energetic gradients:

- **Methanogens $\to$ Cyanobacteria (Great Oxidation Event):** Oxygenic phototrophy is not a discrete label. It is a continuous enzymatic pathway investment (`PhototrophyEffort` + `AerobicRedox`) that splits abundant `H2O` using solar photons at high metabolic maintenance cost and intracellular oxidative stress (ROS). Only after lineages tap sunlight via cheaper anoxygenic pathways and build antioxidant repair (`DefenseInvestment`) does water-splitting become viable, flooding the atmosphere with `O2`, forming UV-shielding `O3`, oxidizing `CH4`, and creating niches for aerobic heterotrophs.
- **"Dinosaurs $\to$ Birds" (Exaptation & Unscripted Locomotion):** Dermal appendages (`SurfaceExchange`) initially reduce thermal heat loss in cooler climates (exaptation). Once ambient `O2` permits higher `LocomotorPower` and predation/terrain pressure selects smaller, lightly armored bodies (`LogBodyMass`, `DefenseInvestment`), increasing `(surface_exchange * 2 * air_density) / (body_mass * gravity)` smoothly crosses physical glide/lift thresholds — bypassing rugged terrain penalties and coupling dispersal to `WindVector` without any `can_fly` trait.

---

## 3. Preventing the "God Species" (Mandatory Evolutionary Trade-Offs)

To prevent a Darwinian Demon that performs every function at zero cost, the interaction physics enforce five universal constraints:

1. **Convex Proteome / Energy Budget ($\gamma_{\mathrm{alloc}} > 1$):** Every active pathway and defense trait contributes superlinearly ($C_{\mathrm{maint}} = 0.35 \sum_k w_k^{\gamma_{\mathrm{alloc}}} + 0.65 (\sum_k w_k)^{\gamma_{\mathrm{alloc}}}$, $\gamma_{\mathrm{alloc}} = 1.75$) to basal metabolic maintenance. The cross-pathway total-sum term penalizes multi-function generalists relative to lean niche specialists.
2. **Area-Conserving Thermal Curve (Huey–Slatkin / Levins):** Wider `TemperatureToleranceK` reduces peak metabolic efficiency proportionally (`peak = (10 / tol)^0.55`) so specialists dominate stable habitats while generalists tolerate variable regions.
3. **Stoichiometric Substrate & Mass Conservation:** Growth cannot exceed locally available gases (`CO2`, `H2`, `O2`, `H2O`), light, or `organic_matter`. Dead biomass (`net_rate < 0`) returns to `organic_matter` for recycling.
4. **Redox Activation & ROS Penalty:** Water-splitting phototrophy incurs intracellular oxidative damage until `DefenseInvestment` is sufficiently expressed, preventing single-tick jumps across adaptive valleys.
5. **Allometric Body-Mass Scaling:** Increasing `LogBodyMass` slows intrinsic turnover ($r \propto M^{-1/4}$) and increases resource demand, while conferring predation resistance and thermal inertia. Net growth rate $r$ carries the single $M^{-1/4}$ scaling factor; microevolution integrates $\Delta \mu_k \propto \sigma_k^2 (\partial r / \partial z_k)\,\Delta t_{\mathrm{evo}}$ without a second $M^{-1/4}$ multiplier.

---

## 4. Architectural Boundary: Core vs. Pluggable Experiments

To enforce clarity, idiomatic Rust typing, and strict modularity:

### 4.1 Hardcoded in `pbma-core`: Planetary `env <-> env` Physics
All purely abiotic environmental physics are built directly into `pbma-core` (configurable via `PlanetPhysicsConfig`, zero per-tick allocations, bit-identical across sequential and `rayon` parallel chunk execution):
- Orbital solar insolation (`light`, top-of-atmosphere `toa_uv_wm2`).
- Mass-conserving Moore-weighted gas diffusion over explicit `Direction` variants and `Atmosphere` fields (`O2`, `CO2`, `CH4`, `H2O`, `O3`, `N2`, `H2`, plus `CustomGasId`).
- Derived `AmbientPressure` (`total_pa`, `air_density_kg_m3`, `scale_height_m`) from gas concentrations, molar masses, temperature, and planetary gravity.
- Derived `WindVector` (`east_ms`, `north_ms`) from neighbor pressure gradients and latitude deflection, driving mass-conserving wind advection.
- Explicit `TerrainProfile` featuring normalized `SurfaceCover` (deep water, shallow water, lowland, highland, alpine) and `UnevennessHistogram` (flat, rolling, rugged, steep) plus `shelter_cover` and geological hydrothermal `H2`/`CO2` vent fluxes.
- Ozone photochemical balance (`3 O2 <-> 2 O3`), Beer–Lambert surface UV attenuation into `UvState` + `UvShieldingLevel`, methane oxidation (`CH4 + 2 O2 -> CO2 + 2 H2O`), radiative greenhouse equilibrium temperature + thermal diffusion, and abiotic detritus mineralization.

### 4.2 Owned by `pbma-core`: Population Trait Distributions, Gene Flow, Selection & Speciation
Evolutionary mechanics live in `pbma-core` so individual concrete experiments do not reimplement genetics or tree maintenance:
- **`Population` as a Distribution:** Each cell entry tracks `amount: PositiveF64`, local `trait_mean_offset: TraitVector`, local standing `trait_variance: TraitVector`, and `neutral_drift: NeutralDrift`.
- **Exact Gaussian-Mixture Gene Flow:** When migration moves biomass of a species into a neighboring cell, incoming and resident distributions combine via exact biomass-weighted mean and law-of-total-variance mixing (`mean`, `var + delta_mean^2`).
- **Lande/Fisher Selection & Drift:** Per-tick deterministic microevolution evaluates finite-difference or SPSA fitness gradients $\partial r / \partial z_k$ using the pluggable `EnvironmentInteraction` and `SpeciesInteraction` ports (already scaled by MTE $M^{-1/4}$ via `net_per_capita_growth`), scales by `trait_variance` and `dt_evo`, applies genetic drift $\propto 1/\sqrt{N}$, updates standing variance under stabilizing/directional selection plus mutational replenishment, and allows rare structural trait jumps.
- **Phylogenetic Tree & Compatibility Thresholds:** `World` maintains a `PhylogeneticTree` storing all historical and live `LineageNode` records (`id`, `name`, `parent`, `children`, `spawn_tick`, `extinct_tick`, `centroid_traits`, `centroid_neutral`, `SpeciationCause`). When local divergence (functional traits + neutral loci) exceeds `speciation_threshold`, or disruptive variance exceeds `disruptive_variance_threshold`, the core forks a new `SpeciesId`, transfers the diverged deme, and resets its local offset around the new centroid. Patristic and genetic distances expose explicit `CompatibilityRegime` levels (`SameSpecies`, `HorizontalGeneTransfer`, `Hybridizable`, `Isolated`).

### 4.3 Pluggable Experiment Ports
- **`EnvironmentInteraction` (`env <-> species`):** Hand-written mechanistic rule adapter per experiment (in `pbma-sim`: `BiochemicalEnvInteraction`), returning net growth rate, energy balance, and stoichiometric `MetabolicFlux` (`gas_deltas`, `organic_matter_delta`) coupled cleanly back into the cell's back-buffer environment.
- **`SpeciesInteraction` (`species <-> species`):** Hand-written rule adapter in `pbma-sim` (`EcologicalSpeciesInteraction`: niche-overlap competition and allometric predation) behind a port designed so future Multi-Agent Reinforcement Learning (MARL) controllers can plug directly into species-to-species interactions.
- **`MigrationPolicy`:** Emits `Flux` values over `Direction` variants (`BiomechanicsMigration` combines overcrowding/habitat-gradient incentives, terrain traversability, and continuous aerodynamic lift/wind coupling).

---

## 5. Idiomatic Rust & Downstream Extensibility Standards

- Prefer explicit domain enums (`CoreGas`, `GasKey`, `CoreTrait`, `TraitKey`, `Direction`, `CardinalDirection`, `UvShieldingLevel`, `CompatibilityRegime`, `SpeciationCause`) over `const usize` index aliases.
- Prefer named structs (`Atmosphere`, `CoreTraits`, `TraitVector`, `SurfaceCover`, `UnevennessHistogram`, `MooreNeighbors<'a, T>`, `NeutralDrift`) over magic fixed-size primitive arrays, while supporting runtime-registered `CustomGasId` and `CustomTraitId` slots for downstream experiment consumers.
- Zero `unsafe`, `#![deny(missing_docs)]`, no allocations inside hot tick loops, strict bit-identical determinism between sequential and `rayon` chunk-parallel runs.

---

## 6. Long-Horizon Scaling, Universal Traits, Distance Phylogeny & Predictability RL (ADR-7–ADR-14)

The full decision rationale and mutually exclusive trade-offs extending this design to 5,000+ tick horizons, MTE parameter reduction, universal 13-axis biophysical traits (microbes $\to$ aquatic macrofauna $\to$ terrestrial fauna $\to$ endothermic fliers), distribution-aware distance phylogenetics (`Hellinger` / `NeighborJoining`), CBOR v3 traces, and non-DL Predictive-Information RL are recorded in [ADRS.md](./ADRS.md) and archived in [BRAINSTORM_ARCHIVE.md](./BRAINSTORM_ARCHIVE.md).

## 7. Deferred GUI Requirements (Stored for Later)

`runnables/pbma-gui` is synced to compile against the strided v3 trace schema (`TRACE_FORMAT_VERSION = 3`). When GUI feature work resumes, its **highest priority** is:
1. **Live / Interactive Phylogenetic Tree View** (rendering parent-child speciation splits, extinction endpoints, patristic and Hellinger/NJ branch lengths, and compatibility clusters directly from `TraceFrame::Phylogeny` / lineage tables).
2. **2D Trait-Space & Niche Plots** (e.g., `PhototrophyEffort` vs. `DefenseInvestment`, `LogBodyMass` vs. `SurfaceExchange`).
3. **Atmosphere & Metabolism Grid Layers** (`O2`, `CH4`, `O3`, `UvShieldingLevel`, wind vectors, terrain cover/unevenness).
