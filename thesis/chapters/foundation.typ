= Foundational Works and Theoretical Background

This chapter establishes the computational and biological foundations of the framework. First, it reviews open-ended Artificial Life platforms and contrasts individual-based models with population-based approximations. It then introduces the quantitative-genetic, physiological, and geochemical principles that govern evolution and planetary feedback in the simulation.

== Artificial Life and Open-Ended Evolution

Early Artificial Life research demonstrated that complex ecological dynamics can arise without hardcoding ecological roles such as predator, prey, or parasite.

=== Tierra <tierra-introduction>

Tierra, introduced by Thomas S. Ray @src-ray-1991-tierra, simulates self-replicating machine-code programs competing for processor time and memory inside a shared virtual computer. Because copying instructions is subject to random bit flips and occasional execution faults, mutant lineages arise spontaneously. Over long runs, Tierra exhibits classic ecological interactions—such as short "parasite" programs that hijack the replication loops of larger hosts, followed by host immunity and hyper-parasites—showing that open-ended diversification is possible when organisms compete for finite physical resources rather than fixed fitness scores.

=== Avida

Inspired by Tierra (@tierra-introduction), the Avida platform @src-ofria-wilke-2004-avida places digital organisms on a two-dimensional spatial grid where each organism executes inside its own isolated virtual CPU. Unlike Tierra's shared memory space, Avida links reproduction speed to an organism's ability to perform Boolean logic operations on numbers supplied by the environment, functioning as an analog of digital metabolism. Spatial localization prevents a single dominant mutant from instantly sweeping the entire world and allows distinct niches to coexist across the grid.

=== Tangled Nature and Multi-Level Macroevolution

While Tierra and Avida focus on self-replicating code, ecological models such as the Tangled Nature (TaNa) framework @src-christensen-2002-tana abstract organisms to bit-string genotypes whose reproduction probability depends on an interaction matrix with all currently co-occurring species. This feedback produces punctuated equilibria: long, stable ecological configurations interrupted by abrupt restructuring and extinction cascades. More recently, Latorre et al. @src-macroevolutionary-trends-2025 proposed a bottom-up multi-level framework connecting local organismal traits to macroevolutionary richness and turnover curves, reinforcing the value of mechanistic models that bridge microevolution and global patterns.

== Population-Based vs. Agent-Based Ecological Modeling

=== Classical Differential-Equation Models

Traditional mathematical ecology builds on coupled ordinary differential equations such as the Lotka–Volterra predator–prey equations @src-lotka-1925 @src-volterra-1926. By tracking only global species totals, these population-based models (PBMs) capture oscillations, carrying capacities, and equilibrium stability cleanly and cheaply. However, classical well-mixed equations ignore spatial structure, local resource depletion, and variation among subpopulations living in different climates.

=== Agent-Based Modeling and Reinforcement Learning

Agent-based modeling (ABM) resolves these limitations by representing discrete individuals on a spatial landscape, at the cost of tracking millions of entities when simulating large ecosystems. Recent ABM frameworks increasingly replace hand-crafted behavioral rules with Reinforcement Learning (RL):

- *Homeostatic RL* @src-homeostatic-rl formulates agent behavior around maintaining internal physiological setpoints, offering an intuitive bridge between metabolism and adaptive decision-making without external task scores.
- *EcoTwin* @src-ecotwin-strannegard-2025 replaces hand-written animal heuristics with multi-agent reinforcement learning across alpine predator–prey–vegetation landscapes, reproducing empirical population dynamics and tipping points under heat stress and habitat degradation.
- *PredPreyGrass* @src-predpreyggrass-madrl uses Multi-Agent Deep Reinforcement Learning (MADRL) with only sparse reproduction rewards, demonstrating that foraging, cooperation, and free-riding can emerge without explicit reward shaping.

=== Reconciling Scale and Fidelity: PBMA

Comparing population-based and agent-based simulations directly, Bosse et al. @src-agentbased-populationbased-2012 demonstrated that when populations are large and locally homogeneous, aggregate population models approximate the macroscopic trajectories of individual-based simulations closely while avoiding per-individual computational bottlenecks. Similarly, recent Multi-Agent Inverse Reinforcement Learning (MIRL) analyses show that aggregate dispersal and population shifts can recover the same macroscopic dynamics as individual policies. This insight motivates the *Population-Based Multi-Agent (PBMA)* representation used in this thesis: rather than simulating millions of individual organisms, each spatial cell tracks aggregated species cohorts that still interact locally with their neighbors and environment.

== Evolutionary Theory and Physical Constraints

Simulating sustained biological diversification requires more than random trait mutation; without physical and energetic constraints, evolution collapses toward unrealistic optima.

=== Quantitative Genetics and Trait Distributions

Instead of treating a species as a single static trait vector, quantitative genetics describes a local population by a trait mean and standing additive genetic variance. Following Price's covariance theorem @src-price-1970 and Lande's multivariate selection equation @src-lande-1979, the shift in a population's mean trait $overline(z)$ over one generation is proportional to its standing variance $G$ and the local fitness gradient:
$
  Delta overline(z) = G dot frac(partial ln W, partial overline(z))
$
Intuitively, a population can only adapt as fast as its existing variation allows, and directional selection gradually narrows that variation unless mutation or migration from neighboring habitats replenishes it.

=== Trade-Offs and Preventing the Darwinian Demon

If traits can improve without cost, selection quickly creates a *Darwinian Demon* @src-law-1979-demon—a hypothetical super-organism that reproduces maximally, survives every hazard, and thrives across all temperatures simultaneously. Real organisms are bounded by the *principle of allocation* @src-levins-1968 @src-stearns-1989-tradeoffs: finite energy and proteome capacity invested in one capability (such as stress defense or multiple metabolic pathways) cannot be spent on growth or reproduction.

Two concrete physical trade-offs are especially important in spatial ecosystems:
- *Thermal specialist–generalist trade-off:* Huey and Kingsolver @src-huey-kingsolver-1989 showed that ectotherm thermal performance curves preserve an approximately constant area under the curve. Widening the tolerable temperature range reduces peak performance at the optimum, allowing narrow specialists to outcompete broad generalists in stable climates while generalists prevail in fluctuating habitats.
- *Stoichiometric limitation:* Per Liebig's law of the minimum @src-liebig-1840, biomass synthesis cannot exceed the scarcest essential substrate (such as carbon, hydrogen, electron donors, or light), enforcing strict conservation of mass between organisms and their environment.

=== Speciation and Genetic Incompatibilities

In sexually or recombining populations, species boundaries emerge when isolated subpopulations diverge enough that gene flow between them fails. Under the Dobzhansky–Muller incompatibility model formalized by Orr @src-orr-1995-incompatibilities and reviewed by Coyne and Orr @src-coyne-orr-2004-speciation, independent mutations fixed in separate demes interact negatively when brought back together, causing reproductive isolation to rise with genetic distance. Modeling divergence explicitly allows new species to branch naturally from parent lineages once local functional and neutral differences cross a compatibility threshold.

=== Exaptation and Allometric Scaling

Major evolutionary innovations rarely appear from scratch. Gould and Vrba @src-gould-vrba-1982-exaptation introduced the term *exaptation* for traits originally shaped by one selective pressure that are later co-opted for an entirely different role—for example, dermal feathers or filaments initially serving thermal insulation before enabling aerodynamic lift and gliding.

Body size imposes another universal constraint. Since Kleiber's empirical observation that basal metabolic rate scales sublinearly with body mass ($B prop M^(3 slash 4)$) @src-kleiber-1932, West, Brown, and Enquist @src-west-1997-allometry derived how internal resource-distribution networks yield quarter-power scaling across biology. In particular, mass-specific metabolic and intrinsic reproductive rates scale as $M^(-1 slash 4)$: small organisms proliferate rapidly and track environmental shifts quickly, whereas larger organisms reproduce more slowly but gain thermal inertia and resistance to predation.

== Planetary Biogeochemistry and the Great Oxidation Event

To test whether a PBMA simulation can capture genuine organism–environment feedback, Earth's *Great Oxidation Event (GOE)* provides a compelling biological benchmark @src-holland-2006-goe @src-lyons-2014-oxygen. On the early anoxic Earth, life was dominated by anaerobic metabolisms such as methanogenesis (`CH4` production) and anoxygenic phototrophy. Once oxygenic phototrophs evolved enzymatic machinery to split abundant water (`H2O`) using sunlight, molecular oxygen (`O2`) accumulated as a reactive byproduct.

This biological innovation reshaped the entire planet: free `O2` oxidized atmospheric methane (`CH4`), weakened methane greenhouse warming, caused widespread oxidative toxicity for unprotected anaerobes, and enabled the Chapman photochemical cycle (`3 O2 <-> 2 O3`) @src-chapman-1930-ozone. The resulting stratospheric ozone (`O3`) layer absorbed damaging solar ultraviolet radiation via Beer–Lambert attenuation, opening surface habitats to new aerobic lineages.

== Measuring Spatial and Abundance-Weighted Biodiversity

Evaluating whether benign or harsh planetary conditions homogenize or fragment ecosystems requires complementary diversity measures. Whittaker @src:whittaker-vegetation-1960 @src:whittaker-alpha-beta-diversity separated regional species richness into local richness ($alpha$), global richness ($gamma$), and spatial turnover ($beta = gamma slash alpha$). Because richness counts treat rare and dominant species equally, ecological studies pair Whittaker turnover with abundance-weighted indices: Shannon entropy @src-shannon-1948, which measures uncertainty in species identity, and the Gini–Simpson index @src-simpson-1949, which measures the probability that two randomly sampled individuals belong to different species. Both families of metrics are formalized for our evaluation scenarios in the next chapter.
