#import "../figures/analytic_tradeoffs.typ": analytic-tradeoffs
#import "../figures/cell_tick_walkthrough.typ": cell-tick-walkthrough
#import "../figures/speciation_flowchart.typ": speciation-flowchart
#import "../figures/analytic_hellinger_spsa.typ": analytic-hellinger-spsa
#import "../figures/rl_predictability_loop.typ": rl-predictability-loop

#let worked-box(title, body) = block(
  fill: luma(248),
  stroke: (left: 2.5pt + luma(110), rest: 0.5pt + luma(200)),
  inset: 9pt,
  radius: 3pt,
  width: 100%,
  breakable: false,
)[
  *#title* \
  #body
]

= Mathematical and Conceptual Model

To investigate large-scale ecosystem dynamics without sacrificing spatial realism, long-horizon physical stability, or reproducibility, the simulation combines a discrete planetary cellular automaton with continuous trait-distribution evolution and modular interaction ports. Rather than delegating physical laws to black-box predictors or hardcoding taxonomic labels, the model separates abiotic planetary physics, evolutionary bookkeeping, and interchangeable behavioral controllers into strictly typed layers.

== Spatial Domain, State Representation, and Physical Units

The simulated planet is discretized into a two-dimensional grid of cells with selectable boundary topology (`Planetary` wrapping longitude and mirroring poles, `Toroidal`, or `Clamped`). Each cell $(x, y)$ holds an abiotic atmospheric column, a local terrain profile, a detritus pool of organic matter, and a sorted collection of resident species demes. Each deme $(s, x, y)$ represents an aggregated local population of species $s$ parameterized by biomass $N$, a local trait-mean offset $Delta bold(mu)$ relative to the species centroid, a diagonal standing genetic variance vector $bold(sigma)^2$, and four neutral drift loci.

Because planetary simulations span microbial to vertebrate timescales and atmospheres from anoxic Archean states to modern oxygen-rich worlds, all state variables use standardized physical or normalized column units summarized in @tbl:notation-units.

#{
  show: it => [#it <tbl:notation-units>]
  show: figure.with(
    caption: [Core state variables, mathematical symbols, and physical or normalized units.],
  )
  table(
    columns: (auto, auto, 1fr),
    align: (left, left, left),
    fill: (x, y) => if y == 0 { gray.lighten(50%) } else if calc.rem(y, 2)
      == 0 { gray.lighten(85%) },
    table.header[*Quantity*][*Symbol*][*Unit / Range and Interpretation*],
    [Ecological / evolutionary step],
    [$Delta t_"eco", Delta t_"evo"$],
    [1 dimensionless tick (reference microbial generation timescale at $M_0 = 10^(-12)$ kg, $T_0 = 288$ K).],

    [Local deme biomass],
    [$N_(s,c)$],
    [Dimensionless biomass units; pruned below $N_"min" = 10^(-4)$.],

    [Atmospheric gas & detritus],
    [$[G], ["OM"]$],
    [Normalized molar column units per cell (arbitrary mass-conserving column units).],

    [Temperature], [$T$], [Kelvin (K); Earth-like reference $T_0 = 288.0$ K.],
    [Elevation & spatial scales],
    [$h, g, P, rho_"air"$],
    [Meters (m), $"m s"^(-2)$ (Earth $9.80665$), Pascals (Pa), and $"kg m"^(-3)$.],

    [Body mass],
    [$M = 10^(z_1)$],
    [Kilograms (kg), parameterized via $log_(10) M in [-15, 5]$.],

    [Net Malthusian growth rate],
    [$r$],
    [Per-capita growth rate per tick ($"tick"^(-1)$), approximating $ln W$.],
  )
}

== Universal Biophysical Trait Space and MTE Parameter Reduction

Open-ended evolutionary simulations cannot hardcode taxonomic outcomes such as discrete cyanobacterial labels or boolean flight flags. Instead, the framework models low-level physical, chemical, and biomechanical affordances across a single $RR^13$ continuous manifold so that macroscopic transitions emerge continuously along environmental gradients.

=== MTE Allometric Parameter Reduction

Rather than tuning over a hundred independent taxonomic constants across metabolic pathways and biomechanics, vital rates derive from eight fundamental physical and ecological master parameters (@tbl:model-allometric-params) grounded in the Metabolic Theory of Ecology (MTE) @src:brown-2004-mte, Dynamic Energy Budget (DEB) theory @src:kooijman-2010-deb, and the Madingley General Ecosystem Model @src:harfoot-2014-madingley. Building on @eq:mte-metabolic-rate from the previous chapter, dividing whole-organism metabolic rate $B(M, T)$ by body mass $M$ yields the normalized mass- and temperature-specific rate relative to reference microbe $M_0 = 10^(-12)$ kg and $T_0 = 288.0$ K:
$
  nu(M, T) = b_0 (frac(M, M_0))^(-1 slash 4) exp(-frac(E_a, k_B) (frac(1, T) - frac(1, T_0)))
$ <eq:mass-specific-rate>
Thermal inertia $I_"therm" (M) = (M slash M_0)^(1 slash 4)$, biomechanical dispersal speed $v_"disp" (M) = (M slash M_0)^(beta_"disp")$, and optimal predator--prey log-mass ratio $log_(10) M_"prey"^* = log_(10) M_"pred" - Delta_"pred"$ derive directly from $(M, T)$ and gravity $g$. While these eight master parameters govern allometric scaling, thermal kinetics, trophic efficiency, and allocation convexity, the ecological biochemistry adapter retains approximately 30 empirical proportionality pre-factors (for half-saturation constants, redox yield weights, and stress coefficients) so that abiotic fluxes remain calibrated to planetary column units rather than collapsing to arbitrary dimensionless ratios.

#{
  show: it => [#it <tbl:model-allometric-params>]
  show: figure.with(
    caption: [Eight fundamental MTE and allocation master parameters and their derived ecological rates.],
  )
  table(
    columns: (auto, auto, 1fr, 1fr),
    align: (left, right, left, left),
    fill: (x, y) => if y == 0 { gray.lighten(50%) } else if calc.rem(y, 2)
      == 0 { gray.lighten(85%) },
    table.header[*Symbol*][*Default*][*Biophysical Role*][*Derived Model Quantities*],
    [$b_0$],
    [$1.00$],
    [Baseline mass-specific metabolic normalization at $M_0 = 10^(-12)$ kg, $T_0$],
    [Scales $nu(M, T)$ in @eq:mass-specific-rate],

    [$E_a$],
    [$0.65$ eV],
    [Arrhenius activation energy governing metabolic kinetics],
    [Thermal Boltzmann factor in @eq:mass-specific-rate],

    [$T_0$],
    [$288.00$ K],
    [Reference normalization temperature],
    [Baseline for thermal kinetics and silicate weathering],

    [$gamma_"alloc"$],
    [$1.75$],
    [Convex proteome allocation exponent ($> 1$)],
    [Superlinear maintenance penalty $C_"maint"$ (@eq:proteome-cost)],

    [$eta_"max"$],
    [$0.35$],
    [Maximum trophic biomass assimilation efficiency],
    [Predator biomass gain per unit prey loss],

    [$Delta_"pred"$],
    [$1.00$],
    [Optimal predator-to-prey $log_(10)(M_"pred" slash M_"prey")$ ratio],
    [Target prey size $log_(10) M_"pred" - Delta_"pred"$],

    [$beta_"disp"$],
    [$0.25$],
    [Biomechanical dispersal speed allometric exponent],
    [Dispersal speed $(M slash M_0)^(beta_"disp")$],

    [$K_E$],
    [$120.00$],
    [Local cell carrying-capacity energy baseline],
    [Density-dependent crowding stress $d_"crowd"$],
  )
}

=== The 13 Universal Biophysical Traits and Cross-Scale Archetypes

Each species occupies a shared $RR^13$ continuous manifold spanning 20 orders of magnitude in body mass (@tbl:core-traits). Each axis $k$ carries a valid interval $[z_k^min, z_k^max]$ and a characteristic normalization scale $s_k$ used for finite-difference steps, variance bounds, and trait-space distances. To illustrate how diverse organisms inhabit this single coordinate system without taxon-specific flags, @tbl:archetype-vectors expresses five canonical biological archetypes—from an anaerobic bacterium to an endothermic bird—within the same 13-trait space.

#{
  show: it => [#it <tbl:core-traits>]
  show: figure.with(
    caption: [The 13 universal biophysical traits, ranges, normalization scales $s_k$, and governing trade-offs.],
  )
  table(
    columns: (auto, auto, auto, auto, 1fr),
    align: (left, left, center, right, left),
    fill: (x, y) => if y == 0 { gray.lighten(50%) } else if calc.rem(y, 2)
      == 0 { gray.lighten(85%) },
    table.header[*Symbol*][*Trait Name*][*Range*][*$s_k$*][*Biophysical Role & Trade-Offs*],
    [$z_1$],
    [LogBodyMass],
    [$[-15, 5]$],
    [$3.0$],
    [$log_(10) M$ (kg); governs $M^(-1 slash 4)$ turnover, thermal inertia, predation size, macro-gating],

    [$z_2$],
    [OptimalTemperatureK],
    [$[180, 400]$],
    [$30.0$],
    [Preferred kinetic temperature (K); sets Gaussian thermal peak],

    [$z_3$],
    [TemperatureToleranceK],
    [$[1.5, 60]$],
    [$15.0$],
    [Thermal niche width $tau$ (K); trades breadth for peak efficiency],

    [$z_4$],
    [EndothermyEffort],
    [$[0, 1]$],
    [$1.0$],
    [Metabolic thermoregulation; buffers cold at continuous upkeep cost],

    [$z_5$],
    [ChemotrophyEffort],
    [$[0, 1]$],
    [$1.0$],
    [Inorganic redox ($"CO"_2 + 4"H"_2 -> "CH"_4$); $"O"_2$-inhibited, convex proteome cost],

    [$z_6$],
    [PhototrophyEffort],
    [$[0, 1]$],
    [$1.0$],
    [Solar harvesting (anoxygenic or oxygenic); ROS cost when coupled with $z_9$],

    [$z_7$],
    [HeterotrophyEffort],
    [$[0, 1]$],
    [$1.0$],
    [Detrital uptake (fermentation to aerobic respiration); stoichiometric cap],

    [$z_8$],
    [PredationEffort],
    [$[0, 1]$],
    [$1.0$],
    [Active heterotrophic capture; size-matched via $Delta_"pred"$],

    [$z_9$],
    [AerobicRedox],
    [$[0, 1]$],
    [$1.0$],
    [Anaerobic ($0$) to obligate aerobic ($1$); gates macrofauna and $"H"_2"O"$-splitting],

    [$z_10$],
    [DefenseInvestment],
    [$[0, 1]$],
    [$1.0$],
    [ROS/UV detox, cell walls, armor; reduces predation and oxidative damage],

    [$z_11$],
    [SurfaceExchange],
    [$[0, 1]$],
    [$1.0$],
    [Membrane, gills, plumage, wings; aids insulation and aerodynamic lift],

    [$z_12$],
    [LocomotorPower],
    [$[0, 1]$],
    [$1.0$],
    [Flagella, limbs, flight power; offsets gravity cost and drives migration],

    [$z_13$],
    [MediumAffinity],
    [$[-1, 1]$],
    [$1.0$],
    [Aquatic ($-1$) to terrestrial/aerial ($+1$); incurs habitat mismatch],
  )
}

#{
  show: it => [#it <tbl:archetype-vectors>]
  show: figure.with(
    caption: [Cross-scale archetype vectors across five biological grades expressed in the 13-trait manifold.],
  )
  table(
    columns: (auto,) + (1fr,) * 5,
    align: (left, right, right, right, right, right),
    fill: (x, y) => if y == 0 { gray.lighten(50%) } else if calc.rem(y, 2)
      == 0 { gray.lighten(85%) },
    table.header[*Trait*][*Methanogen*][*Cyanobacterium*][*Fish*][*Dinosaur*][*Bird*],
    [LogBodyMass ($z_1$)], [$-13.0$], [$-12.0$], [$-1.0$], [$2.0$], [$-0.35$],
    [OptimalTemperatureK ($z_2$)],
    [$294.0$],
    [$292.0$],
    [$286.0$],
    [$292.0$],
    [$288.0$],

    [TemperatureToleranceK ($z_3$)],
    [$12.0$],
    [$14.0$],
    [$10.0$],
    [$12.0$],
    [$12.0$],

    [EndothermyEffort ($z_4$)],
    [$0.00$],
    [$0.00$],
    [$0.00$],
    [$0.10$],
    [$0.65$],

    [ChemotrophyEffort ($z_5$)],
    [$0.72$],
    [$0.00$],
    [$0.00$],
    [$0.00$],
    [$0.00$],

    [PhototrophyEffort ($z_6$)],
    [$0.00$],
    [$0.75$],
    [$0.00$],
    [$0.00$],
    [$0.00$],

    [HeterotrophyEffort ($z_7$)],
    [$0.00$],
    [$0.00$],
    [$0.70$],
    [$0.65$],
    [$0.70$],

    [PredationEffort ($z_8$)], [$0.00$], [$0.00$], [$0.45$], [$0.70$], [$0.35$],
    [AerobicRedox ($z_9$)], [$0.05$], [$0.65$], [$0.90$], [$0.90$], [$0.95$],
    [DefenseInvestment ($z_10$)],
    [$0.15$],
    [$0.45$],
    [$0.35$],
    [$0.55$],
    [$0.40$],

    [SurfaceExchange ($z_11$)],
    [$0.05$],
    [$0.05$],
    [$0.15$],
    [$0.10$],
    [$0.55$],

    [LocomotorPower ($z_12$)], [$0.05$], [$0.05$], [$0.55$], [$0.45$], [$0.75$],
    [MediumAffinity ($z_13$)],
    [$-0.95$],
    [$-0.85$],
    [$-0.90$],
    [$0.80$],
    [$0.85$],
  )
}

=== Tier-1 Biophysical Gates and Post-Hoc Functional Guilds

Macroscopic capabilities unlock smoothly when physical prerequisites are met rather than through discrete taxonomic switches (@tbl:tier1-gates-guilds). Specifically, macroscopic size ($z_1 > -6$) activates the smooth sigmoid gate $g_"macro" = (1 + exp(-(z_1 + 6) slash 0.8))^(-1)$ alongside ambient oxygen availability $g_(O_2) = (1 + exp(-(["O"_2] - 0.05) slash 0.02))^(-1)$, penalizing large anaerobic or hypoxic organisms. Terrestrial life ($z_13 > 0$) loses water UV attenuation and incurs gravitational support costs offset by locomotion $z_12$ and aerobic redox $z_9$. Gliding and powered flight emerge continuously from aerodynamic loading:
$
  phi_"glide" = frac(chi^2, chi^2 + 1), quad chi = frac(z_11 dot 2 rho_"air", 10^(z_1) dot g) (0.2 + 0.8 z_12) "clamp"(frac(z_13 + 0.2, 1.2), 0, 1)
$ <eq:glide-factor>

Dynamically spawning new unlabeled trait dimensions (Tier-2 axes) is intentionally excluded from these hand-written biophysical rules because mechanistic physics cannot assign chemical or biomechanical meaning to arbitrary unlabeled dimensions; instead, arbitrary-$D$ unlabeled trait vectors are evaluated directly in the rule-free RL track (@approaches-agent-control). For post-hoc telemetry only (never invoked inside simulation ticks), snapshots classify each deme into one of seven functional guilds using the exact thresholds in @tbl:tier1-gates-guilds.

#{
  show: it => [#it <tbl:tier1-gates-guilds>]
  show: figure.with(
    caption: [Tier-1 biophysical gating functions and post-hoc functional guild classification thresholds.],
  )
  table(
    columns: (auto, 1fr, 1fr),
    align: (left, left, left),
    fill: (x, y) => if y == 0 { gray.lighten(50%) } else if calc.rem(y, 2)
      == 0 { gray.lighten(85%) },
    table.header[*Gate / Guild*][*Mathematical Trigger / Threshold*][*Physical Rationale*],
    [Macrofauna & $"O"_2$ gate],
    [$g_"macro" = sigma((z_1 + 6) slash 0.8)$, $g_(O_2) = sigma((["O"_2] - 0.05) slash 0.02)$],
    [Large bodies require diffusive/circulatory oxygen transport],

    [Gravity & habitat mismatch],
    [$d_"grav" prop z_13^+ (0.2 + 0.8 g_"macro") (1 - 0.7 z_12)$, $d_"hab" prop g_"macro" (z_13^- (1 - f_w)^(1.2) + z_13^+ f_w^(1.2))$],
    [Uncompensated terrestrial weight and water--land mismatch penalty],

    [UV exposure],
    [$u_"exp" = u_"water" + z_13^+ (1 - u_"water")$],
    [Water column attenuates UV; terrestrial exposure requires $"O"_3$ or $z_10$],

    [Aerodynamic glide],
    [$phi_"glide" = chi^2 slash (chi^2 + 1)$ (@eq:glide-factor)],
    [Bypasses rugged terrain and couples dispersal to local wind],

    [Anaerobic Chemotroph],
    [$z_1 < -6$, fallback when phototrophy/heterotrophy inactive],
    [Lithotrophic methanogenesis in anoxic hydrothermal/sediment niches],

    [Anoxygenic Phototroph],
    [$z_1 < -6$, $z_6 >= max(0.15, z_5, z_7)$, ($z_9 < 0.35$ or $z_6 (1 - z_9) > z_6 z_9^(0.2)$)],
    [Light harvesting with $"H"_2$ electron donor without splitting $"H"_2"O"$],

    [Oxygenic Phototroph],
    [$z_1 < -6$, $z_6 >= max(0.15, z_5, z_7)$, $z_9 >= 0.35$, $z_6 z_9^(0.2) >= z_6 (1 - z_9)$],
    [Water-splitting photosynthesis releasing free $"O"_2$],

    [Microbial Heterotroph],
    [$z_1 < -6$, $z_7 > z_5$, $z_7 >= 0.15$, $z_6 < z_7$],
    [Detrital decomposition via fermentation or aerobic respiration],

    [Aquatic Macrofauna],
    [$z_1 >= -6$, $z_13 <= 0.0$],
    [Multicellular aquatic consumers and predators],

    [Terrestrial Macrofauna],
    [$z_1 >= -6$, $z_13 > 0.0$ (below flight threshold)],
    [Land-adapted multicellular walkers and browsers],

    [Endothermic Flier],
    [$z_1 >= -6$, $z_13 > 0.2$, $z_4, z_11, z_12 >= 0.22$, $phi_"glide" >= 0.08$],
    [Warm-blooded aerodynamic gliders and fliers],
  )
}

== Planetary Environment Physics

All abiotic processes update deterministically from the previous tick's frozen snapshot and each cell's eight Moore neighbors:

- *Orbital insolation and UV:* Latitude, day length, and axial tilt determine incident photosynthetically active light $L in [0, 1]$ and top-of-atmosphere UV flux $F_"TOA"$.
- *Conservative diffusion and normalized wind advection:* Atmospheric gases ($"O"_2, "CO"_2, "CH"_4, "H"_2"O", "O"_3, "N"_2, "H"_2$, plus optional custom gases) diffuse conservatively across the eight Moore neighbors weighted by $1$ on cardinal edges and $1 slash sqrt(2)$ on diagonals. Local surface pressure $P$ (Pa), air density $rho_"air"$, and scale height derive from column mass, molar mass, temperature $T$, and gravity $g$. Wind acceleration is driven by *normalized relative pressure gradients* $nabla P slash max(P_"center", 1.0)$ combined with latitude Coriolis deflection, keeping wind speed scale-invariant across planetary atmospheres of differing total pressure.
- *Closed biogeochemical and thermodynamic loops:* Deep-time simulations require bounded atmospheric mass and temperature without artificial hard clamps that erase climate--biosphere feedbacks:
  + *Temperature-dependent silicate weathering sink:* Hydrothermal $"CO"_2$ injection is balanced by a carbonate--silicate thermostat weighted by land fraction $f_"land"$,
    $
      Delta["CO"_2]_"weath" = -gamma_w ["CO"_2] exp("clamp"(frac(T - 288.0, 15.0), -4, 4)) (0.15 + 0.85 f_"land")
    $ <eq:silicate-weathering>
    producing a self-regulating habitable steady state (and toggleable off for closed-transport verification).
  + *Gravity-scaled $"H"_2$ escape:* Light molecular hydrogen escapes proportionally to $9.80665 slash max(g, 0.5)$ (clamped to $[0.1, 10]$), preventing unbounded $"H"_2$ buildup.
  + *Clausius--Clapeyron $"H"_2"O"$ condensation cap:* Atmospheric water vapor relaxes toward a temperature-dependent saturation ceiling $C_("H"_2"O") (T) = C_0 exp((17.625 T_C) / (243.04 + T_C) - (17.625 dot 14.85) / (243.04 + 14.85))$ where $T_C = "clamp"(T - 273.15, -60, 80)$, raining out $0.25(["H"_2"O"] - C_("H"_2"O"))$ whenever exceeded.
  + *Ozone, UV shielding, and radiative greenhouse balance:* Oxygen drives the Chapman ozone cycle ($3"O"_2 <-> 2"O"_3$) @src:chapman-1930-ozone, attenuating surface UV exponentially via Beer--Lambert absorption. Free $"O"_2$ oxidizes methane ($"CH"_4 + 2"O"_2 -> "CO"_2 + 2"H"_2"O"$), coupling biological gas release to greenhouse warming and thermal diffusion.
- *Proportional substrate conservation:* When multiple demes draw from the same limiting abiotic pool in a cell, total demand is prorated proportionally whenever demand exceeds available supply, enforcing strict stoichiometric conservation independent of species iteration order.

== Net Per-Capita Growth Rate and Mandatory Trade-Offs

Each deme's net per-capita Malthusian growth rate $r$ sums contributions from the environment-interaction and species-interaction ports:
$
  r = nu(M, T_"body") [ r_"assim" - r_"maint" (M, T) - C_"maint" - d_"UV/ROS" - d_"mort" ] + r_"int"
$ <eq:net-growth-rate>
where $nu(M, T_"body")$ is the MTE mass-specific rate (@eq:mass-specific-rate) evaluated at active body temperature $T_"body"$ (warmed toward $z_2$ by active endothermy $e_"act" = z_4 g_"macro" g_(O_2)$), $r_"assim"$ is gross stoichiometric energy uptake across methanogenesis, anoxygenic/oxygenic phototrophy, fermentation, and aerobic respiration (diluted by ribosome crowding when total pathway effort exceeds $1$), $r_"maint"$ covers basal, armor, locomotion, endothermy, giant-body, and gravitational upkeep, $d_"UV/ROS"$ combines intracellular photosynthetic ROS and ambient UV/$"O"_2$ damage mitigated by $z_10$, $d_"mort"$ sums chill, hypoxia, habitat mismatch, and density-dependent crowding relative to $K_E$, and $r_"int"$ is the net per-capita rate from inter-species predation and facilitation. Dead biomass recycles strictly on mortality ($r < 0$) into the local organic-matter pool.

Five built-in trade-offs prevent unrealistic "Darwinian Demons" @src:law-1979-demon:

+ *Convex proteome allocation budget:* Following the principle of allocation @src:levins-1968 @src:stearns-1989-tradeoffs, carrying multiple active pathways imposes both an additive power cost and a dominant cross-pathway coupling penalty:
  $
    C_"maint" = 0.35 sum_k w_k^(gamma_"alloc") + 0.65 (sum_k w_k)^(gamma_"alloc"), quad gamma_"alloc" = 1.75
  $ <eq:proteome-cost>
  over the weighted investment vector $bold(w) = ($ $z_5$, $z_6$, $z_7$, $z_8$, $0.85 z_4$, $0.25 z_9$, $0.50 z_10$, $0.40 z_11$, $0.65 z_12)$. Because $(sum w_k)^(1.75)$ penalizes simultaneous investments superlinearly, lean specialists outcompete bloated generalists in any stable niche.
+ *Area-conserving thermal performance:* Following Huey and Slatkin @src:huey-slatkin-1976 and Huey and Kingsolver @src:huey-kingsolver-1989, widening temperature tolerance $tau = max(z_3, 1.5)$ lowers peak efficiency $E_"peak" = min((10 / tau)^(0.55), 1.55)$ at optimal temperature $z_2$:
  $
    eta_"therm" & = E_"peak" exp(-frac(1, 2) (frac(Delta T_"eff", tau_"eff"))^2) \
      tau_"eff" & = tau (1 + 0.625 z_11 + 0.65 e_"act") (1 + 0.06 ln^+ I_"therm")
  $ <eq:thermal-performance>
  forcing an explicit specialist--generalist trade-off.
+ *Stoichiometric limitation:* Per Liebig's law of the minimum @src:liebig-1840, pathway uptake is capped by the scarcest local substrate and proportional cell demand.
+ *Oxidative stress barrier:* Oxygenic phototrophy generates intracellular ROS proportional to $(z_6 z_9^(0.2))^2$, requiring co-evolved $z_10$ defense before net oxygenic growth turns positive.
+ *Allometric scaling:* Larger body mass slows turnover ($M^(-1/4)$) while increasing thermal inertia and predation reach.

@fig:analytic-tradeoffs illustrates these two core stabilizing allocation constraints graphically: widening thermal tolerance compresses peak metabolic efficiency along an area-conserving trade-off surface (@eq:thermal-performance), while adding secondary pathways increases proteome upkeep superlinearly via the cross-pathway term in @eq:proteome-cost.

#figure(
  analytic-tradeoffs(),
  kind: image,
  caption: [Intuition plots for the convex proteome maintenance penalty ($gamma_"alloc" = 1.75$) and the area-conserving thermal performance curve.],
) <fig:analytic-tradeoffs>

== Population Integration, Microevolution, Speciation, and Phylogenetics

@fig:cell-tick-walkthrough traces the deterministic sequence inside each grid cell across one tick: abiotic updates read only the frozen previous tick state, while resource proration, Lande microevolution, directional migration flux, Gaussian gene flow, and speciation commit atomically before the buffer swap.

=== Exponential Integration and Gaussian-Mixture Gene Flow

To preserve strict positivity without Euler overshoot or subnormal numerical artifacts, local biomass integrates in log-space over ecological step $Delta t_"eco"$:
$
  N_(t+1) = N_t exp("clamp"(r dot Delta t_"eco", -2.5, 1.5))
$ <eq:exp-biomass-update>
Any deme falling below the extinction threshold $N_"min" = 10^(-4)$ is pruned cleanly. When migrating individuals of biomass $N_2$ join a resident deme of biomass $N_1$ of the same species, gene flow merges their Gaussian trait distributions via exact mixture statistics (law of total mean and variance):
$
  mu_"new" = frac(N_1 mu_1 + N_2 mu_2, N_1 + N_2)
$ <eq:gene-flow-mean>
$
  sigma_"new"^2 = frac(N_1 (sigma_1^2 + (mu_1 - mu_"new")^2) + N_2 (sigma_2^2 + (mu_2 - mu_"new")^2), N_1 + N_2)
$ <eq:gene-flow-var>
Mixing differently adapted subpopulations naturally widens local standing variance without artificial noise.

#worked-box("Worked Example 1: One Cell, Two Species, One Tick")[
  Consider one cell containing an anoxic phototroph ($N_1 = 40.0$, $r_1 = +0.12 "tick"^(-1)$) and a methanogen ($N_2 = 10.0$, $r_2 = -0.05 "tick"^(-1)$) competing for a shared $"CO"_2$ pool of $0.50$ units with $Delta t_"eco" = 1.0$. Suppose raw $"CO"_2$ demands are $0.45$ and $0.15$ (total $0.60 > 0.50$); proportional sharing scales both uptakes by $0.50 / 0.60 = 5/6$, enforcing exact mass conservation. Integrating biomass via @eq:exp-biomass-update gives $N_1' = 40.0 exp("clamp"(0.12, -2.5, 1.5)) = 45.10$ and $N_2' = 10.0 exp(-0.05) = 9.51$, while $0.35 times 0.05 times 10.0 = 0.175$ units of dead methanogen biomass return to organic matter. Any deme dropping below $N_"min" = 10^(-4)$ is removed.
]

#worked-box("Worked Example 2: Gaussian-Mixture Gene Flow")[
  Suppose a resident deme ($N_1 = 30.0$, $mu_1 = 290.0$ K, $sigma_1^2 = 2.0 "K"^2$) receives warm-adapted migrants ($N_2 = 10.0$, $mu_2 = 294.0$ K, $sigma_2^2 = 2.0 "K"^2$). Applying @eq:gene-flow-mean gives $mu_"new" = (30 dot 290 + 10 dot 294)/40 = 291.0$ K, and @eq:gene-flow-var widens the standing variance:
  $
    sigma_"new"^2 = frac(30(2.0 + (-1.0)^2) + 10(2.0 + 3.0^2), 40) = frac(90 + 110, 40) = 5.0 "K"^2,
  $
  demonstrating how migration between distinct habitats inflates standing variance.
]

#figure(
  cell-tick-walkthrough(),
  kind: image,
  caption: [Single-cell execution pipeline showing how frozen front-grid state flows through abiotic updates, resource proration, microevolution, migration, and Gaussian gene flow into the back buffer.],
) <fig:cell-tick-walkthrough>

=== Single-$M^(-1/4)$ Lande--Fisher Selection and SPSA Gradients

Connecting Lande's multivariate equation (@eq:lande-equation) from the previous chapter to continuous-time Malthusian fitness ($bold(G) -> "diag"(sigma_k^2)$, $ln W -> r$), local trait means shift proportionally to standing variance and the net fitness gradient:
$
  Delta mu_k = eta_"sel" dot sigma_k^2 dot frac(partial r, partial z_k) dot Delta t_"evo"
$ <eq:lande-selection>
Because $r$ in @eq:net-growth-rate already carries the MTE mass-specific rate factor $nu(M, T_"body") prop M^(-1/4)$, @eq:lande-selection yields single-power $M^(-1/4)$ microevolutionary selection and stabilizing/disruptive curvature erosion without double-counting $M^(-1/4)$ in the directional update, while mutational variance input, stochastic drift, neutral divergence, and rare structural jumps scale with allometric generation rate $(M / M_0)^(-1/4)$ so mutation--selection variance balance remains invariant across body sizes. Selection gradients evaluate over *both* environment interaction and focal species interaction ($r = r_"env" + r_"int"$), ensuring that predation, defense, and body mass experience genuine coevolutionary selection.

To keep all interaction ports black-box and pluggable without hand-written Jacobians, two derivative estimators are supported:
- *Central Finite Differences:* Perturbs each active trait axis $plus.minus epsilon$, requiring $1 + 2D$ fitness evaluations per deme for exact axis-aligned partial derivatives.
- *Simultaneous Perturbation Stochastic Approximation (SPSA):* Following Spall @src:spall-1992-spsa, perturbs all $D$ dimensions simultaneously along a random Rademacher vector $bold(Delta) in {-1, +1}^D$ with only *two* evaluations independent of dimension $D$:
  $
    hat(g)_k = frac(r(bold(z) + c bold(Delta)) - r(bold(z) - c bold(Delta)), 2 c Delta_k)
  $ <eq:spsa-gradient>

@fig:analytic-hellinger-spsa contrasts this diagonal simultaneous perturbation against $2D$ axis-aligned finite differences alongside the variance sensitivity of 1-D Hellinger separation.

#figure(
  analytic-hellinger-spsa(),
  kind: image,
  caption: [Left: 1-D Hellinger separation decreases as standing variance widens at fixed centroid gap. Right: Axis-aligned finite differences ($2D$ evaluations) vs. SPSA simultaneous Rademacher probes ($2$ evaluations).],
) <fig:analytic-hellinger-spsa>

=== Speciation, Compatibility Tiers, and Distribution-Aware Phylogenetics

Inspired by Dobzhansky--Muller incompatibilities @src:orr-1995-incompatibilities @src:coyne-orr-2004-speciation, a deme with biomass $N >= 2.0$ buds a daughter species when either total divergence $d_"tot" = d_"pheno" + 0.5 d_"neutral" >= tau_"spec" = 0.85$ (*allopatric drift*) or maximum normalized standing variance $max_k (sigma_k^2 / s_k^2) >= tau_"disrupt" = 0.35$ (*disruptive selection*, splitting the daughter centroid by $+0.65 sigma_k$ and reducing variance by $0.45$). Living species centroids slowly recenter toward their global biomass-weighted mean so long-horizon turnover continues without freezing. Pairwise compatibility classifies lineages by $d_"tot"$ into `SameSpecies`, `Hybridizable` ($d_"tot" < 0.50$), `HorizontalGeneTransfer` ($d_"tot" < 1.35$), and `Isolated` ($d_"tot" >= 1.35$), where compatible microbial lineages exchange beneficial trait offsets via horizontal gene transfer (@fig:speciation-flowchart).

#figure(
  speciation-flowchart(),
  kind: image,
  caption: [Speciation triggers (allopatric drift vs. disruptive variance), parallel sibling deduplication, and genetic compatibility classification.],
) <fig:speciation-flowchart>

Rather than recording only static birth-time centroids, each lineage tracks live biomass-weighted $(bold(mu)_s(t), bold(sigma)_s^2(t))$ via the law of total variance, neutral drift markers, and cumulative phenotypic path length $ell_s$, exporting bifurcating Newick trees. Pairwise distribution distances (@tbl:phylo-metrics) are computed using @eq:dist-var-scaled, @eq:dist-bhattacharyya, @eq:dist-hellinger, and @eq:dist-wasserstein2. Because $M^(-1/4)$ scaling violates a strict molecular clock, trees are reconstructed with *Neighbor-Joining (NJ)* @src:saitou-nei-1987-nj alongside *UPGMA* as an ultrametric baseline, and audited against the true genealogy via cophenetic correlation, normalized Robinson--Foulds distance @src:robinson-foulds-1981, *Faith's Phylogenetic Diversity (PD)* @src:faith-1992-pd, and *convergent-evolution detection* @src:felsenstein-1985-pcm.

#{
  show: it => [#it <tbl:phylo-metrics>]
  show: figure.with(
    caption: [Comparison of continuous-distribution phylogenetic distance metrics for Gaussian species distributions.],
  )
  table(
    columns: (auto, 1fr, auto, auto, auto),
    align: (left, left, center, center, center),
    fill: (x, y) => if y == 0 { gray.lighten(50%) } else if calc.rem(y, 2)
      == 0 { gray.lighten(85%) },
    table.header[*Metric*][*Normalized Formula*][*Variance-Sensitive*][*Metric Axioms*][*Range*],
    [Variance-Scaled Euclidean],
    [$sqrt(frac(1, D) sum_k tilde(Delta)_k^2 slash overline(v)_k)$ (@eq:dist-var-scaled)],
    [Pooled mean only],
    [Violates triangle ineq.],
    [$[0, infinity)$],

    [Normalized Hellinger],
    [$sqrt(1 - exp(-overline(D)_B))$ (@eq:dist-bhattacharyya, @eq:dist-hellinger)],
    [Mean + overlap],
    [Full metric],
    [$[0, 1]$],

    [Normalized 2-Wasserstein],
    [$sqrt(frac(1, D) sum_k [tilde(Delta)_k^2 + (tilde(sigma)_(a,k) - tilde(sigma)_(b,k))^2])$ (@eq:dist-wasserstein2)],
    [Mean + SD diff.],
    [Full metric],
    [$[0, infinity)$],
  )
}

#worked-box(
  "Worked Example 3: 1-D Hellinger Distance Under Varying Niche Breadth",
)[
  Consider two 1-D species ($D = 1$, $s = 1$) separated by $tilde(Delta) = 1.0$. Case A (narrow specialists, $tilde(sigma)_a^2 = tilde(sigma)_b^2 = 0.04$): $overline(v) = 0.04$, so @eq:dist-bhattacharyya gives $overline(D)_B = 1.0^2 / (8 dot 0.04) + 0 = 3.125$, and @eq:dist-hellinger gives $D_H = sqrt(1 - e^(-3.125)) = 0.978$ (nearly disjoint). Case B (broad generalists, $tilde(sigma)_a^2 = tilde(sigma)_b^2 = 1.0$): $overline(v) = 1.0$, so $overline(D)_B = 1.0^2 / 8 = 0.125$ and $D_H = sqrt(1 - e^(-0.125)) = 0.343$ (substantially overlapping).
]

== Measuring Spatial and Abundance-Weighted Biodiversity

Global and regional biodiversity are quantified using Whittaker's multiplicative turnover $beta = gamma_("div") / overline(alpha)$ (@eq:beta-gamma-alpha-relation), where a species contributes to local cell richness $alpha_c$ whenever $N_(s,c) > N_("min") = 10^(-4)$, $overline(alpha)$ is the mean over inhabited cells, and $gamma_("div")$ counts species exceeding $N_("min")$ globally. Abundance-weighted evenness is tracked via Shannon entropy $H'$ (@eq:shannon-diversity) and the Gini--Simpson index $D_("GS")$ (@eq:simpson-diversity) over global biomass shares $p_i$.

#worked-box(
  "Worked Example 4: Unified Multiplicative Turnover on the Introduction Ecosystems",
)[
  Applying @eq:beta-gamma-alpha-relation to @tbl:example-beta-gamma-alpha-calculation in @chp:ecosystem-diversities, the three ecosystems hold $alpha_1 = 6$, $alpha_2 = 4$, and $alpha_3 = 3$ species, giving $overline(alpha) = (6 + 4 + 3)/3 approx 4.33$. Across all three sites there are $gamma_("div") = 10$ unique species (A--J), yielding $beta = 10 / 4.33 approx 2.31$ effective community equivalents.
]

== Interaction Ports and Adaptive Control <approaches-agent-control>

The simulation kernel isolates planetary physics, evolution, and phylogeny from pluggable environment-interaction, species-interaction, and migration ports.

=== Stage 1: Typed Decision Models (`laya-rs`) <laya-protocol>

To test RQ1 and RQ3 before designing Stage 2, we evaluated off-the-shelf, non-autoregressive "System 1" typed decision models via `laya-rs` @src:laya-rs running Laya @src:laya (with JevK5 @src:jevk5 noted as an alternative open-weight candidate) as a drop-in controller for non-evolutionary single-trait growth. Each `(cell, species)` state is serialized as a rounded JSON object (`species`, `temp_k`, `opt_temp_k`, `temp_diff_k`, `temp_z`, `light`, `pop`, `total_pop`, `crowd_ratio`, `growth_trait`) paired with a five-level ordinal score prompt spanning `r_0 = -0.08` (*strong decline*), `r_1 = -0.02` (*mild decline*), `r_2 = 0.00` (*equilibrium*), `r_3 = +0.08` (*moderate growth*), and `r_4 = +0.20` (*strong growth*), decoded via expectation $hat(r) = sum_(i=0)^4 p_i r_i$ and $Delta N = N dot hat(r)$.

We benchmarked three progressive stages against a held-out reference surface: (1) *zero-shot baseline* inference, (2) *RLCD fine-tuning* measuring regression $R^2$ and Expected Calibration Error (ECE) @src:guo-calibration-2017, and (3) *knowledge distillation* @src:hinton-2015-distillation into a 64-tree Random Forest regressor @src:breiman-random-forests-2001 over 13-dimensional feature vectors. Executing a 421M-parameter transformer per `(cell, species, tick)` incurs prohibitive CPU latency, exhibits poor zero-shot fit and calibration, and couples decisions to fixed English JSON field names, motivating the Stage 2 rule-free RL formulation below.

=== Stage 2: Rule-Free Predictability-Reward RL on Unlabeled Traits

To eliminate hand-coded interaction rules without inheriting transformer latency or semantic trait-label coupling, Stage 2 formulates adaptive ecological control over *arbitrary unlabeled trait vectors* $bold(z)_i in [-1, 1]^D$ paired with a fixed 9-dimensional normalized abiotic observation vector $bold(e) in [-1, 1]^9$:
$
  bold(e) = [ frac(T - 288, 50), 2L - 1, tanh frac(["O"_2], 30), tanh frac(["CO"_2], 30), tanh frac(["CH"_4], 15), tanh frac(["H"_2], 15), tanh frac(["OM"], 30), frac(P, 101325) - 1, 2 f_w - 1 ]^top
$ <eq:rl-env-features>
All policy outputs are bounded via $tanh$, and a *thermodynamic safeguard* enforces physical feasibility regardless of learned weights: gross environmental uptake is capped at $E_("max") = 0.25$ minus basal maintenance $0.06$, action norms are bounded by $2.0$, and trophic transfer efficiency cannot exceed $eta_("max") = 0.35$ with exact mass balance ($m_("pred") + m_("det") = m_("prey")$).

To prevent the degenerate "Dark Room" collapse—where maximizing raw predictability $-||hat(bold(y))_t - bold(y)_t||^2$ drives neighbors to extinction ($0 -> 0$)—each agent combines *homeostatic survival* @src:homeostatic-rl ($N^* = 25$),
$
  u_"homeo"(N_i) = 1 - frac((N_i - N^*)^2, (N^*)^2 + N_i^2)
$ <eq:homeo-survival>
with the *Predictive Information* $I_("PI")$ (@eq:predictive-info) from an online Recursive Least Squares (RLS) forward predictor @src:berseth-2021-smirl @src:suri-2022-emix @src:ay-2008-predictive-info:
$
  R_i(t) = w_"surv" u_"homeo"(N_i) + w_"PI" I_"PI"(t) - w_"cost" ||bold(a)_i||^2
$ <eq:predictive-info-reward>
with default weights $w_("surv") = 1.0$, $w_("PI") = 0.35$, and $w_("cost") = 0.02$. The RLS forward model predicts the two-dimensional log-biomass delta vector $bold(y)_t = [Delta ln(overline(N)_("peer") + 1), Delta ln(N_i + 1)]^top$ via rank-1 Sherman--Morrison updates with forgetting factor $lambda = 0.985$, diagonal trace cap $20.0$, and isotropic prior leak $10^(-4)$ to guarantee strict positive-definiteness of $P^(-1)$ for all $t >= 0$.

Three pure-CPU controllers @src:sutton-barto-2018 are evaluated under this formulation:
+ *`Bilinear-NES`:* Parameterizes environment coupling as $b_e + bold(e)^top W_e bold(z)_i$ (with initial bias $b_e = 0.2$) and species coupling as $bold(z)_i^top W_("sym") bold(z)_j + bold(z)_i^top (A - A^top) bold(z)_j$, trained via antithetic Natural Evolution Strategies @src:wierstra-2014-nes. The skew-symmetric term $A - A^top$ enforces exact antisymmetric trophic conservation by construction (note that focal fitness queries also include a $-0.03 N_i min(N_i / 100, 2)$ self-limitation term).
+ *`RFF-AC`:* Maps $(bold(z)_i, bold(z)_j, bold(e))$ inputs through deterministic Random Fourier Features @src:rahimi-recht-2007-rff $bold(phi)(bold(x)) = sqrt(2 / M) cos(Omega bold(x) + bold(b))$ ($M = 64$) feeding a linear-Gaussian Actor-Critic updated online.
+ *`Tile-Q`:* Applies CMAC tile-coded tabular Q-learning ($8$ tilings) over four permutation- and label-invariant pairwise geometric invariants—normalized trait distance $||bold(z)_i - bold(z)_j||/sqrt(D)$, signed dot alignment $(bold(z)_i dot bold(z)_j)/D$, log biomass ratio $ln((N_i + 1)/(N_j + 1))/4$, and normalized local crowding—to select among five discrete interaction modes (`Mutualism`, `Predate`, `Compete`, `Avoid`, `Neutral`).

@fig:rl-predictability-loop summarizes the closed online feedback loop coupling the unlabeled encoder (@eq:rl-env-features), controller, thermodynamic floor, world rollout, and SPD Sherman--Morrison predictor optimizing @eq:homeo-survival and @eq:predictive-info-reward.

#figure(
  rl-predictability-loop(),
  kind: image,
  caption: [Closed online learning loop coupling unlabeled state encoding, constrained policy outputs, world rollout dynamics, and SPD Sherman--Morrison RLS predictive-information estimation.],
) <fig:rl-predictability-loop>

== Design Alternatives and Trade-Offs

Each major modeling choice reflects a deliberate scientific trade-off between physical fidelity, computational tractability, and generality:

- *Closed biogeochemical loops vs. artificial clamps:* Clamping gases or temperatures directly would guarantee stability over 5,000+ ticks but would sever organism--climate feedbacks such as the GOE methane collapse. Implementing silicate weathering (@eq:silicate-weathering), gravity-scaled $"H"_2$ escape, and Clausius--Clapeyron condensation keeps planetary trajectories bounded while preserving genuine climate--biosphere coupling.
- *Coevolutionary selection gradients and SPSA vs. environment-only FD:* Excluding species interactions from Lande gradients prevents defensive traits from evolving under predation, while exact finite differences scale as $O(D)$ per deme. Coupling both ports into fitness evaluation and offering two-evaluation SPSA (@eq:spsa-gradient) unlocks $O(1)$ per-deme scaling for high-dimensional trait spaces.
- *MTE parameter reduction and universal 13-trait manifold vs. taxon tables:* Per-guild lookup tables require manual retuning whenever new niches are added and preclude macroevolutionary transitions across body-size regimes. Anchoring rates on eight MTE master parameters (@tbl:model-allometric-params) and 13 universal axes (@tbl:core-traits) lets microbes, macrofauna, and fliers coexist in one continuous state space, while reserving unlabeled dimensions for rule-free RL.
- *Neighbor-Joining over live Gaussian distributions vs. ultrametric UPGMA:* Because $M^(-1/4)$ scaling violates equal molecular clocks across clades, ultrametric UPGMA systematically distorts deep-time branch lengths. Pairing dimension-normalized Hellinger distance (@eq:dist-hellinger) over live $(bold(mu)_s, bold(sigma)_s^2)$ distributions with additive Neighbor-Joining recovers variable-rate topologies without clock assumptions.
- *Lightweight non-DL predictability RL vs. deferred Deep RL:* Training permutation-invariant Deep Sets or Graph Neural Networks with CTDE PPO requires GPU infrastructure and obscures whether intrinsic predictability rewards alone prevent Dark Room collapse. Validating the formulation first with fast CPU-reproducible controllers (`Bilinear-NES`, `RFF-AC`, `Tile-Q`) isolates the reward mechanics while keeping the kernel's sequential between-tick policy hooks ready for future Deep RL integration.
