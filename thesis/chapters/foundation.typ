= Foundational Works and Theoretical Background

This chapter establishes the computational and biological foundations of the framework. First, it reviews open-ended Artificial Life platforms and contrasts individual-based models with population-based approximations. It then introduces the quantitative-genetic, physiological, and geochemical principles that govern evolution and planetary feedback in the simulation.

== Artificial Life and Open-Ended Evolution

Early Artificial Life research demonstrated that complex ecological dynamics can arise without hardcoding ecological roles such as predator, prey, or parasite.

=== Tierra <tierra-introduction>

Tierra, introduced by Thomas S. Ray @src:ray-1991-tierra, simulates self-replicating machine-code programs competing for processor time and memory inside a shared virtual computer. Because copying instructions is subject to random bit flips and occasional execution faults, mutant lineages arise spontaneously. Over long runs, Tierra exhibits classic ecological interactions—such as short "parasite" programs that hijack the replication loops of larger hosts, followed by host immunity and hyper-parasites—showing that open-ended diversification is possible when organisms compete for finite physical resources rather than fixed fitness scores.

=== Avida

Inspired by Tierra (@tierra-introduction), the Avida platform @src:ofria-wilke-2004-avida places digital organisms on a two-dimensional spatial grid where each organism executes inside its own isolated virtual CPU. Unlike Tierra's shared memory space, Avida links reproduction speed to an organism's ability to perform Boolean logic operations on numbers supplied by the environment, functioning as an analog of digital metabolism. Spatial localization prevents a single dominant mutant from instantly sweeping the entire world and allows distinct niches to coexist across the grid.

=== Tangled Nature and Open-Ended Evolution

While Tierra and Avida focus on self-replicating code, ecological models such as the Tangled Nature (TaNa) framework @src:christensen-2002-tana abstract organisms to bit-string genotypes whose reproduction probability depends on an interaction matrix with all currently co-occurring species. This feedback produces punctuated equilibria: long, stable ecological configurations interrupted by abrupt restructuring and extinction cascades. More recently, Latorre et al. @src:macroevolutionary-trends-2025 proposed a bottom-up multi-level framework connecting local organismal traits to macroevolutionary richness and turnover curves, reinforcing the value of mechanistic models that bridge microevolution and global patterns.

A central challenge across all such systems is *open-ended evolution* (OEE)—the ability of a simulation to keep generating novel, adaptive forms over long horizons without converging to a static equilibrium @src:bedau-2000-oee. Bedau et al. @src:bedau-2000-oee distinguish bounded microevolutionary optimization from genuine evolutionary novelty and highlight the need for quantitative lineage-activity metrics and physical environmental coupling rather than fixed fitness functions.

== Population-Based vs. Agent-Based Ecological Modeling

=== Classical Differential-Equation Models

Traditional mathematical ecology builds on coupled ordinary differential equations such as the Lotka–Volterra predator–prey equations @src:lotka-1925 @src:volterra-1926. By tracking only global species totals, these population-based models (PBMs) capture oscillations, carrying capacities, and equilibrium stability cleanly and cheaply. However, classical well-mixed equations ignore spatial structure, local resource depletion, and variation among subpopulations living in different climates.

=== Agent-Based Modeling, Reinforcement Learning, and Distillation

Agent-based modeling (ABM) resolves these limitations by representing discrete individuals on a spatial landscape, at the cost of tracking millions of entities when simulating large ecosystems. Recent ABM frameworks increasingly replace hand-crafted behavioral rules with Reinforcement Learning (RL) @src:sutton-barto-2018:

- *Homeostatic RL* @src:homeostatic-rl formulates agent behavior around maintaining internal physiological setpoints, offering an intuitive bridge between metabolism and adaptive decision-making without external task scores.
- *EcoTwin* @src:ecotwin-strannegard-2025 replaces hand-written animal heuristics with multi-agent reinforcement learning across alpine predator–prey–vegetation landscapes, reproducing empirical population dynamics and tipping points under heat stress and habitat degradation.
- *PredPreyGrass* @src:predpreyggrass-madrl uses Multi-Agent Deep Reinforcement Learning (MADRL) with only sparse reproduction rewards, demonstrating that foraging, cooperation, and free-riding can emerge without explicit reward shaping.

In parallel, modern machine learning explores both *knowledge distillation*—compressing slow, high-capacity teacher models into compact, fast student predictors @src:hinton-2015-distillation—and *intrinsic motivation* for multi-agent control when external rewards are missing or ill-defined. In unstable environments, Surprise Minimizing RL (SMiRL) @src:berseth-2021-smirl and its multi-agent extension EMIX @src:suri-2022-emix reward agents for keeping observations predictable relative to an online density model. Similarly, Jaques et al. @src:jaques-2019-social-influence measure *social influence* as the mutual information between one agent's action and another agent's future behavior, encouraging coordinated interactions without handcrafted rules. From dynamical-systems robotics, homeokinesis and *predictive information* @src:ay-2008-predictive-info @src:der-martius-2012-playful formalize how agents that maximize the predictability of future states while resisting trivial constant equilibria self-organize into responsive sensorimotor loops. Quantified over target channels $j$ via the log-ratio of marginal variance $sigma_("marg", j)^2$ to conditional prediction-error variance $sigma_("cond", j)^2$ (with small stabilizer $epsilon > 0$),
$
  I_"PI" = frac(1, 2) sum_j ln frac(sigma_("marg", j)^2 + epsilon, sigma_("cond", j)^2 + epsilon)
$ <eq:predictive-info>
vanishes whenever an agent freezes the environment or eliminates neighbors ($sigma_("marg", j)^2 -> 0$), preventing the degenerate "Dark Room" trap.

=== Reconciling Scale and Fidelity: PBMA

Comparing population-based and agent-based simulations directly, Bosse et al. @src:agentbased-populationbased-2012 demonstrated that when populations are large and locally homogeneous, aggregate population models approximate the macroscopic trajectories of individual-based simulations closely while avoiding per-individual computational bottlenecks. Likewise, Choi and Ahn @src:choi-ahn-2025-dispersal recently showed that Multi-Agent Deep RL dispersal policies trained on local starvation signals converge to the same macroscopic spatial distributions as classical population-diffusion equations. This equivalence motivates the *Population-Based Multi-Agent (PBMA)* representation used in this thesis: rather than simulating millions of individual organisms, each spatial cell tracks aggregated species cohorts that interact locally with their neighbors and environment.

== Evolutionary Theory, Metabolic Scaling, and Physical Constraints

Simulating sustained biological diversification requires more than random trait mutation; without physical and energetic constraints, evolution collapses toward unrealistic optima.

=== Quantitative Genetics and Trait Distributions

Instead of treating a species as a single static trait vector, quantitative genetics describes a local population by a trait mean and standing additive genetic variance. Grounded in Fisher's fundamental theorem and quantitative genetic theory @src:fisher-1930, Price's covariance theorem @src:price-1970, and Lande's multivariate selection equation @src:lande-1979, the shift in a population's mean trait vector $overline(bold(z))$ over one generation is proportional to its additive genetic covariance matrix $bold(G)$ and the selection gradient of log-fitness:
$
  Delta overline(bold(z)) = bold(G) nabla_(overline(bold(z))) ln W
$ <eq:lande-equation>
Under a diagonal variance approximation $bold(G) -> "diag"(sigma_k^2)$ and continuous-time Malthusian growth rate $ln W -> r$, each trait axis $k$ shifts proportionally to $sigma_k^2 dot (partial r slash partial z_k)$. Intuitively, a population can only adapt as fast as its existing variation allows, and directional selection gradually narrows that variation unless mutation or migration from neighboring habitats replenishes it.

=== Trade-Offs and Preventing the Darwinian Demon

If traits can improve without cost, selection quickly creates a *Darwinian Demon* @src:law-1979-demon—a hypothetical super-organism that reproduces maximally, survives every hazard, and thrives across all temperatures simultaneously. Real organisms are bounded by the *principle of allocation* @src:levins-1968 @src:stearns-1989-tradeoffs: finite energy and proteome capacity invested in one capability (such as stress defense or multiple metabolic pathways) cannot be spent on growth or reproduction.

Two concrete physical trade-offs are especially important in spatial ecosystems:
- *Thermal specialist–generalist trade-off:* Huey and Slatkin @src:huey-slatkin-1976 formalized the energetic costs and benefits of thermoregulation along environmental gradients, and Huey and Kingsolver @src:huey-kingsolver-1989 showed that ectotherm thermal performance curves preserve an approximately constant area under the curve. Widening the tolerable temperature range reduces peak performance at the optimum, allowing narrow specialists to outcompete broad generalists in stable climates while generalists prevail in fluctuating habitats.
- *Stoichiometric limitation:* Per Liebig's law of the minimum @src:liebig-1840, biomass synthesis cannot exceed the scarcest essential substrate (such as carbon, hydrogen, electron donors, or light), enforcing strict conservation of mass between organisms and their environment.

=== Metabolic Scaling, Energy Budgets, and Parameter Reduction

A major risk in large mechanistic ecosystem models is parameter explosion—tuning dozens of independent constants for every taxonomic group. Two foundational metabolic theories avoid this trap by deriving vital rates from body size and temperature:
- *Metabolic Theory of Ecology (MTE):* Building on Kleiber's $3 slash 4$-power law @src:kleiber-1932 and fractal vascular supply networks @src:west-1997-allometry, Brown et al. @src:brown-2004-mte unified individual metabolic rate across bacteria, plants, and vertebrates through a single scaling law combining body mass $M$ and absolute temperature $T$:
  $
    B(M, T) = b_0 M^(3 slash 4) exp(-frac(E_a, k_B T))
  $ <eq:mte-metabolic-rate>
  where $b_0$ is a normalization constant, $E_a$ is the average activation energy of respiration, and $k_B$ is Boltzmann's constant. Dividing by $M$ yields mass-specific metabolic, mortality, and population-turnover rates proportional to $M^(-1 slash 4) exp(-E_a slash (k_B T))$: small microbes divide and evolve rapidly, whereas large organisms turn over slowly, retain heat better, and outmatch smaller prey.
- *Dynamic Energy Budget (DEB) and General Ecosystem Models (GEM):* Kooijman's DEB theory @src:kooijman-2010-deb formalizes how organisms acquire substrates and partition assimilated energy among maintenance, growth, and reproduction under strict stoichiometric balance. Applying these universal allometric principles globally, the Madingley Model @src:harfoot-2014-madingley demonstrated that realistic trophic pyramids and biomass distributions across 14 orders of magnitude in body mass emerge from a small set of body-mass-indexed mechanistic rules rather than species-specific lookup tables.

=== Speciation and Genetic Incompatibilities

In biological populations, new species emerge when separated groups diverge far enough that they can no longer interbreed. Under the Dobzhansky–Muller incompatibility model formalized by Orr @src:orr-1995-incompatibilities and reviewed by Coyne and Orr @src:coyne-orr-2004-speciation, mutations that work well on their own in isolated subpopulations can clash negatively when mixed back together, creating a genetic barrier as divergence grows. In a simulation, a compatibility threshold lets new species split cleanly from their parent lineage once local trait and genetic differences grow large enough.

=== Exaptation and Macroevolutionary Transitions

Major evolutionary inventions rarely appear all at once from scratch. Gould and Vrba @src:gould-vrba-1982-exaptation coined the term *exaptation* for traits that evolve for one purpose and are later repurposed for something new—such as insulating integument (proto-feathers) evolving for thermal regulation in small endotherms before becoming useful for aerodynamic gliding and flight.

== Continuous-Trait Phylogenetics and Comparative Methods

Tracking macroevolution requires not only recording when lineages split, but also comparing evolutionary trees reconstructed from living traits against the true historical genealogy:

- *Chronograms vs. Additive Phylograms:* A *chronogram* scales branch lengths by elapsed time (ticks), so all extant tips sit at the same distance from the root (an ultrametric tree). An *additive phylogram*, by contrast, scales branch lengths by accumulated phenotypic or genetic change. Because mass-specific evolutionary rates scale as $M^(-1 slash 4)$ @src:brown-2004-mte, lineages of different body sizes violate a strict molecular clock, making additive trees essential.
- *Distribution-Aware Trait Distances:* Let two species occupy $D$-dimensional diagonal Gaussian trait distributions $P_a = cal(N)(bold(mu)_a, "diag"(bold(sigma)_a^2))$ and $P_b = cal(N)(bold(mu)_b, "diag"(bold(sigma)_b^2))$, standardized per axis $k$ by trait scale $s_k > 0$ so that $tilde(Delta)_k = (mu_(a,k) - mu_(b,k)) slash s_k$, $tilde(sigma)_(a,k)^2 = sigma_(a,k)^2 slash s_k^2$, $tilde(sigma)_(b,k)^2 = sigma_(b,k)^2 slash s_k^2$, and $overline(v)_k = (tilde(sigma)_(a,k)^2 + tilde(sigma)_(b,k)^2) slash 2$. Pairwise distances must capture both centroid separation and niche-breadth overlap:
  + *Variance-Scaled Euclidean:*
    $
      D_"VSE" (P_a, P_b) = sqrt(frac(1, D) sum_(k=1)^D frac(tilde(Delta)_k^2, overline(v)_k))
    $ <eq:dist-var-scaled>
  + *Dimension-Normalized Bhattacharyya and Hellinger Distance:* Averaging the diagonal Gaussian Bhattacharyya divergence @src:bhattacharyya-1943 across all $D$ axes prevents exponential saturation ($D_H -> 1$) in high-dimensional trait spaces:
    $
      overline(D)_B (P_a, P_b) = frac(1, D) sum_(k=1)^D [ frac(tilde(Delta)_k^2, 8 overline(v)_k) + frac(1, 2) ln frac(overline(v)_k, sqrt(tilde(sigma)_(a,k)^2 tilde(sigma)_(b,k)^2)) ]
    $ <eq:dist-bhattacharyya>
    $
      D_H (P_a, P_b) = sqrt(1 - exp(-overline(D)_B (P_a, P_b))) in [0, 1]
    $ <eq:dist-hellinger>
    which satisfies all metric axioms while remaining sensitive to both mean divergence and variance overlap.
  + *Normalized 2-Wasserstein Distance:*
    $
      W_2 (P_a, P_b) = sqrt(frac(1, D) sum_(k=1)^D [ tilde(Delta)_k^2 + (tilde(sigma)_(a,k) - tilde(sigma)_(b,k))^2 ])
    $ <eq:dist-wasserstein2>
- *Tree Reconstruction and Phylogenetic Diversity:* Given pairwise distances, UPGMA enforces a constant-rate ultrametric clock, whereas Saitou and Nei's *Neighbor-Joining (NJ)* algorithm @src:saitou-nei-1987-nj reconstructs unrooted additive trees accurately even when evolutionary rates vary across clades. Branching topology quality can then be audited against the true genealogy via cophenetic correlation and Robinson–Foulds distance @src:robinson-foulds-1981, while macroevolutionary breadth is summarized by *Faith's Phylogenetic Diversity (PD)*—the total branch length spanning all extant taxa @src:faith-1992-pd. As Felsenstein @src:felsenstein-1985-pcm emphasized in the comparative method, species share traits through common ancestry as well as independent adaptation; comparing trait-inferred trees directly against true genealogical patristic distances makes it possible to detect true *convergent evolution* quantitatively.

== Planetary Chemistry and the Great Oxidation Event

Earth's *Great Oxidation Event (GOE)* is a classic test case for organism–environment feedback @src:holland-2006-goe @src:lyons-2014-oxygen. On early oxygen-free Earth, microbes relied on anaerobic pathways such as making methane (`CH4`) or harvesting light without splitting water. Once early cyanobacteria evolved enzymes capable of splitting abundant water (`H2O`) with sunlight, free oxygen (`O2`) began piling up as reactive waste.

That biological shift transformed the planet: oxygen reacted with atmospheric methane (`CH4`), weakened methane greenhouse warming, poisoned unprotected anaerobic microbes, and started the Chapman ozone cycle (`3 O2 <-> 2 O3`) @src:chapman-1930-ozone. The growing ozone (`O3`) layer blocked harmful solar ultraviolet (UV) rays—roughly following exponential light filtering (the Beer–Lambert law)—which opened surface habitats for oxygen-breathing life.

== Measuring Spatial and Abundance-Weighted Biodiversity

To test whether benign or harsh planetary conditions spread species evenly or isolate communities, we pair richness turnover with abundance-weighted indices. Following Whittaker @src:whittaker-vegetation-1960 @src:whittaker-alpha-beta-diversity, let $alpha_c$ denote local species richness in cell $c$, $overline(alpha)$ the mean richness across inhabited cells, and $gamma$ the global richness. Multiplicative spatial turnover is then
$
  beta = gamma slash overline(alpha)
$ <eq:beta-gamma-alpha-relation>
spanning global homogenization ($beta -> 1$) and complete regional specialization ($beta -> N$ across $N$ disjoint communities). Because presence-only counts weight rare and dominant species equally, let $p_i = N_i slash sum_(j=1)^S N_j$ denote species $i$'s share of total biomass across $S$ extant species. Two classical abundance-weighted indices quantify dominance and evenness:
- *Shannon Diversity Index ($H'$)* @src:shannon-1948, measuring the entropy of a randomly sampled unit of biomass:
  $
    H' = -sum_(i=1)^S p_i ln p_i
  $ <eq:shannon-diversity>
- *Gini–Simpson Diversity Index ($D_"GS"$)* @src:simpson-1949, giving the probability that two independently sampled units of biomass belong to different species:
  $
    D_"GS" = 1 - sum_(i=1)^S p_i^2
  $ <eq:simpson-diversity>
