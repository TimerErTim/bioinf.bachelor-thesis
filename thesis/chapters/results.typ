#import "../deps.typ": *

#import "../figures/hyperoptimal_vs_harsh.typ": hyperoptimal-vs-harsh
#import "../figures/goe_atmosphere_traits.typ": goe-atmosphere-traits
#import "../figures/goe_phylogeny.typ": goe-phylogeny
#import "../figures/goe_spatial_grid.typ": goe-spatial-grid
#import "../figures/tradeoff_and_exaptation.typ": tradeoff-and-exaptation
#import "../figures/exaptation_spatial_grid.typ": exaptation-spatial-grid
#import "../figures/scaling_and_gradients.typ": scaling-and-gradients
#import "../figures/long_horizon_macroevolution.typ": (
  long-horizon-macroevolution,
)
#import "../figures/distance_phylogeny.typ": distance-phylogeny
#import "../figures/rl_predictability_eval.typ": rl-predictability-eval

= Results

#let eval = json("../../experiments/laya_eval/summary_report.json")
#let evo = json("../../experiments/evolution_eval/summary.json")
#let snap = json("../../experiments/evolution_eval/single_pass_snapshots.json")
#let dt = json("../../experiments/evolution_eval/deep_time_summary.json")
#let ana = json("../../experiments/methods_eval/analytical_validation.json")
#let phylo = json("../../experiments/methods_eval/phylogeny_study.json")
#let rl = json("../../experiments/methods_eval/rl_study.json")

#let cell-wind(c) = {
  let e = float(c.wind_east_ms)
  let n = float(c.wind_north_ms)
  calc.sqrt(e * e + n * n)
}
#let snap-wind-range(t) = {
  let ws = t.cells.map(cell-wind)
  (min: calc.min(..ws), max: calc.max(..ws))
}
#let count-met(t, name) = (
  t.cells.filter(c => c.dominant_metabolism == name).len()
)

== Evolutionary Framework Evaluation

To evaluate whether the MTE-grounded kernel reproduces closed planetary biogeochemistry, ecological sorting, long-horizon macroevolution, distance-based phylogenetics, and rule-free predictability RL without semantic species tags, we executed deterministic experiments via `eval_evolution.rs` (`experiments/evolution_eval/`) and `eval_rl_and_methods.rs` (`experiments/methods_eval/`).

=== Analytical Kernel Baselines

#let ss-weath = ana.steady_states.at(0)
#let ss-chap = ana.steady_states.at(1)
#let lande13 = ana.lande_d13
#let lande29 = ana.lande_d29

#{
  show: it => [#it <tbl:analytical-baselines>]
  show: figure.with(
    caption: [Verification against closed-form analytical targets: Moore gas diffusion variance growth ($R^2 = #num(ana.diffusion_r2, digits: 6)$), silicate-weathering and Chapman $"O"_3$ steady states, and Lande--Fisher Gaussian tracking under `CentralFiniteDiff` vs. `SpsaPerturbation`.],
  )
  show: format-table(none, auto, auto, auto)

  table(
    columns: 4,
    align: (left, right, right, right),
    table.header(
      [*Verification Check*],
      [*Empirical Result*],
      [*Analytical Target*],
      [*Error / Metric*],
    ),
    [Moore diffusion variance slope],
    [#num(ana.diffusion_slope_empirical, digits: 5)],
    [#num(ana.diffusion_slope_analytical, digits: 5)],
    [$R^2 = #num(ana.diffusion_r2, digits: 6)$, err $#num(ana.max_mass_rel_err * 1e15, digits: 2) times 10^(-15)$],

    [Silicate weathering $"CO"_2$ steady state],
    [#num(ss-weath.final_from_low, digits: 3) / #num(ss-weath.final_from_high, digits: 3)],
    [#num(ss-weath.analytical_root, digits: 3)],
    [Rel. err #num(ss-weath.rel_err_low * 100.0, digits: 2)% / #num(ss-weath.rel_err_high * 100.0, digits: 2)%],

    [Chapman $"O"_3$ steady state],
    [#num(ss-chap.final_from_low, digits: 3) / #num(ss-chap.final_from_high, digits: 3)],
    [#num(ss-chap.analytical_root, digits: 3)],
    [Rel. err #num(ss-chap.rel_err_low * 100.0, digits: 2)% / #num(ss-chap.rel_err_high * 100.0, digits: 2)%],

    [Lande--Fisher tracking ($D = 13$)],
    [FD #num(lande13.fd_final_temp_k, digits: 2) K / SPSA #num(lande13.spsa_final_temp_k, digits: 2) K],
    [298.00 K],
    [SPSA speedup #num(lande13.speedup, digits: 2)×],

    [Lande--Fisher tracking ($D = 29$)],
    [FD #num(lande29.fd_final_temp_k, digits: 2) K / SPSA #num(lande29.spsa_final_temp_k, digits: 2) K],
    [298.00 K],
    [SPSA speedup #num(lande29.speedup, digits: 2)×],
  )
}

@tbl:analytical-baselines establishes quantitative baseline correctness prior to macroevolutionary coupling: discrete 8-neighbor diffusion matches the exact analytical second-moment slope ($R^2 = #num(ana.diffusion_r2, digits: 6)$) while conserving column mass to floating-point precision ($#num(ana.max_mass_rel_err * 1e15, digits: 2) times 10^(-15)$), weathering and Chapman photochemistry converge from both below and above within $< 0.7\%$ of analytical fixed points, and single-evaluation `SpsaPerturbation` tracks exact `CentralFiniteDiff` thermal trajectories (`295.1 K`) while gaining #num(lande29.speedup, digits: 2)× at $D = 29$.

=== Biodiversity Under Hyperoptimal vs. Harsh Conditions (Hypotheses H1--H3)

In a `16 × 10` grid (`150` ticks), four identical starting lineages were placed in either a uniform, gentle *hyperoptimal* world (`292 K`, flat lowland, uniform light, abundant carbon and hydrogen) or a *harsh heterogeneous* world (`308 K` equator to `250 K` poles, alpine ridges, deep oceans, and regional starting quadrants).

#let hyp_end = evo.hyperoptimal.last()
#let har_end = evo.harsh.last()

#{
  show: it => [#it <tbl:hyper-vs-harsh>]
  show: figure.with(
    caption: [Comparison of final biomass, Whittaker diversity components ($alpha$, $beta$, $gamma$) @src:whittaker-alpha-beta-diversity, Shannon evenness $H'$ @src:shannon-1948, and cumulative lineage splits after 149 ticks.],
  )
  show: format-table(
    none,
    (digits: 0),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
  )

  table(
    columns: 7,
    align: (left, right, right, right, right, right, right),
    table.header(
      [*Scenario (`t = 149`)*],
      [*Total Biomass*],
      [*Local Richness $alpha$*],
      [*Global Richness $gamma$*],
      [*Turnover $beta = gamma slash alpha$*],
      [*Shannon $H'$*],
      [*Total Lineages*],
    ),
    [Hyperoptimal uniform],
    [#hyp_end.total_pop],
    [#hyp_end.alpha],
    [#hyp_end.gamma],
    [#hyp_end.beta],
    [#hyp_end.shannon],
    [#hyp_end.lineages],

    [Harsh heterogeneous],
    [#har_end.total_pop],
    [#har_end.alpha],
    [#har_end.gamma],
    [#har_end.beta],
    [#har_end.shannon],
    [#har_end.lineages],
  )
}


#figure(
  hyperoptimal-vs-harsh(data: evo),
  kind: image,
  caption: [Spatial turnover ($beta$) and local richness ($alpha$) alongside total biomass across `150` ticks in the hyperoptimal and harsh scenarios.],
) <fig:hyper-vs-harsh>

@tbl:hyper-vs-harsh and @fig:hyper-vs-harsh evaluate hypotheses H1--H3 under universal allometric scaling:
- *H1 confirmed:* Under uniform hyperoptimal conditions, dispersal yields higher local occupancy ($alpha = #num(hyp_end.alpha, digits: 2)$ vs. $#num(har_end.alpha, digits: 2)$) and $#num(hyp_end.total_pop / har_end.total_pop, digits: 1)×$ greater total biomass (#num(hyp_end.total_pop / 1000.0, digits: 2)k vs. #num(har_end.total_pop / 1000.0, digits: 2)k), with moderate turnover ($beta = #num(hyp_end.beta, digits: 2)$) sustained by proportional resource draw across evolving niches.
- *H2 confirmed:* Harsh climate and terrain heterogeneity preserve strong spatial differentiation across all `150` ticks, ending at $#num(har_end.beta / hyp_end.beta, digits: 2)×$ higher turnover ($beta = #num(har_end.beta, digits: 2)$ vs. $#num(hyp_end.beta, digits: 2)$) and steeper early regional isolation.
- *H3 confirmed for divergence rate:* Hyperoptimal environments reach the `gamma = 40` niche ceiling earlier (`47` lineages total), whereas cold, fragmented topography in the harsh scenario triggers repeated localized splits (#har_end.lineages total lineages, $gamma = #har_end.gamma$).

=== Multi-Seed Statistical Replication and Constraint Ablation

To confirm that emergence does not depend on a cherry-picked seed, all five short-horizon scenarios were replicated across `10` independent RNG seeds (`42..51` on `12 × 8` worlds), alongside an anti-demon ablation disabling convex proteome costs ($gamma = 1.00$ vs. $gamma = 1.75$).

#let ms = evo.multiseed
#let fmt-ms(s, digits: 2) = [#num(s.mean, digits: digits) #sym.plus.minus #num(
    s.sd,
    digits: digits,
  )]

#{
  show: it => [#it <tbl:multiseed>]
  show: figure.with(
    caption: [Ten-seed reproducibility (`seeds 42..51`, `12 × 8`) reported as `mean ± SD`, and convex vs. linear proteome-cost ablation in the Darwinian Demon test.],
  )
  show: format-table(none, auto, auto)

  table(
    columns: 3,
    align: (left, left, right),
    table.header(
      [*Scenario / Condition (`N = 10`)*],
      [*Primary Readout*],
      [*Summary (`mean ± SD`)*],
    ),
    [Hyperoptimal (`t = 149`)],
    [Local $alpha$ / Turnover $beta$ / Biomass],
    [#fmt-ms(ms.hyperoptimal_alpha) / #fmt-ms(ms.hyperoptimal_beta) / #fmt-ms(ms.hyperoptimal_biomass, digits: 0)],

    [Harsh heterogeneous (`t = 149`)],
    [Local $alpha$ / Turnover $beta$ / Biomass],
    [#fmt-ms(ms.harsh_alpha) / #fmt-ms(ms.harsh_beta) / #fmt-ms(ms.harsh_biomass, digits: 0)],

    [GOE emergence (`100%` rate)],
    [Final `O2` / `O3` / `max oph` / Lineages],
    [#fmt-ms(ms.goe_o2, digits: 1) / #fmt-ms(ms.goe_o3, digits: 1) / #fmt-ms(ms.goe_max_oph) / #fmt-ms(ms.goe_lineages, digits: 1)],

    [Prehistoric exaptation (`t = 199`)],
    [Integument / Max glide / Highland / Lineages],
    [#fmt-ms(ms.exaptation_integument, digits: 3) / #fmt-ms(ms.exaptation_max_glide) / #fmt-ms(ms.exaptation_highland_share) / #fmt-ms(ms.exaptation_lineages, digits: 1)],

    [Anti-Demon ($gamma = 1.75$ vs. $1.00$)],
    [Specialist vs. Demon biomass],
    [#num(ms.anti_demon_gamma175_specialist.mean, digits: 1) vs. #num(ms.anti_demon_gamma175_demon.mean, digits: 1) (at $1.00$: #num(ms.anti_demon_gamma100_specialist.mean, digits: 1) vs. #num(ms.anti_demon_gamma100_demon.mean, digits: 1))],
  )
}

Across all ten seeds, GOE oxygenic phototrophy emerges cleanly (`100%` emergence rate, `47.98 ± 4.27` $"O"_2$, #num(ms.goe_lineages.mean, digits: 1) ± #num(ms.goe_lineages.sd, digits: 1) lineages). Crucially, the anti-demon ablation isolates ADR-9's mechanism: when proteome overhead is linear ($gamma = 1.00$), the bloated generalist outcompetes the specialist (`963.5` vs. `816.6` biomass), whereas convex overhead ($gamma = 1.75$) restores competitive dominance to the lean specialist (`1169.7` vs. `55.2`).

=== Emergent Great Oxidation Event (Methanogens to Cyanobacteria)

To test whether oxygenic photosynthesis and planetary oxygenation emerge without pre-seeding phototrophs, a `16 × 10` anoxic Archean grid (`O2 = 0.0`, `O3 = 0.0`, `CH4 = 496.8` total, hydrothermal `H2`/`CO2` vents, and solar insolation) was seeded *exclusively* with anaerobic methanogens (`methanogenesis_effort = 0.75`, `oxygenic_phototrophy = 0.0`, `anoxygenic_phototrophy = 0.0`, `oxidative_defense = 0.05`) and run for `200` ticks.

#let goe_0 = evo.goe.first()
#let goe_80 = evo.goe.at(80)
#let goe_end = evo.goe.last()

#{
  show: it => [#it <tbl:goe-summary>]
  show: figure.with(
    caption: [Transition from an anoxic methane world (`t = 0`) through evolutionary branching (`t = 80`) to an oxygenated, UV-shielded world (`t = 199`).],
  )
  show: format-table(
    none,
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 0),
  )
  let num = num.with(digits: 2)

  table(
    columns: 8,
    align: (right, right, right, right, right, right, right, right),
    table.header(
      [*Tick*],
      [*Total `O2`*],
      [*Total `CH4`*],
      [*Total `O3`*],
      [*Mean UV*],
      [*Mean Meth.*],
      [*Mean / Max Oxy.*],
      [*Lineages*],
    ),
    [#goe_0.tick],
    [#goe_0.o2],
    [#goe_0.ch4],
    [#goe_0.o3],
    [#goe_0.mean_uv],
    [#goe_0.mean_mth],
    [#num(goe_0.mean_oph) / #num(goe_0.max_oph)],
    [#goe_0.lineages],

    [#goe_80.tick],
    [#goe_80.o2],
    [#goe_80.ch4],
    [#goe_80.o3],
    [#goe_80.mean_uv],
    [#goe_80.mean_mth],
    [#num(goe_80.mean_oph) / #num(goe_80.max_oph)],
    [#goe_80.lineages],

    [#goe_end.tick],
    [#goe_end.o2],
    [#goe_end.ch4],
    [#goe_end.o3],
    [#goe_end.mean_uv],
    [#goe_end.mean_mth],
    [#num(goe_end.mean_oph) / #num(goe_end.max_oph)],
    [#goe_end.lineages],
  )
}

#figure(
  goe-atmosphere-traits(data: evo),
  kind: image,
  caption: [Great Oxidation Event emergence: atmospheric composition (`O2`, `CH4`, `O3`, and surface UV on the left) coupled to evolving metabolic traits (right).],
) <fig:goe-atmosphere>

#figure(
  goe-phylogeny(data: evo),
  kind: image,
  caption: [Complete #evo.goe_phylogeny.len()-node `PhylogeneticTree` generated from the single anaerobic `methanogen` root across 200 ticks.],
) <fig:goe-phylogeny>

#let goe_pass = snap.goe_pass
#let goe_snap80 = goe_pass.ticks.at(1)
#let goe_snap199 = goe_pass.ticks.at(2)
#let goe_wind = snap-wind-range(goe_snap199)
#let uv_drop_pct = (1.0 - float(goe_end.mean_uv) / float(goe_0.mean_uv)) * 100.0

As shown in @tbl:goe-summary, @fig:goe-atmosphere, and @fig:goe-phylogeny, the simulation reproduces an emergent planetary oxidation cascade in three phases:
+ *Anoxic buildup (`t = 0..60`):* Methanogens draw hydrothermal `H2`, raising total `CH4` from #num(goe_0.ch4, digits: 1) to #num(goe_80.ch4, digits: 1) by `t = 80` under high UV (#num(goe_0.mean_uv, digits: 1) to #num(goe_80.mean_uv, digits: 1) $"W m"^(-2)$).
+ *Divergence and oxygenic transition (`t = 62..80`):* Disruptive splits along sunlit coastal shelves diversify `methanogen` into #goe_80.lineages lineages by `t = 80` (#goe_end.lineages total by `t = 199`). Oxygenic trait expression climbs up to `max =` #num(goe_end.max_oph, digits: 3) (mean = #num(goe_end.mean_oph, digits: 3)) alongside rising oxidative defense (`mean_oxd =` #num(goe_end.mean_oxd, digits: 3)).
+ *Oxygenation, ozone formation, and UV drawdown (`t = 80..199`):* Free `O2` accumulates from `0.00` to #num(goe_end.o2, digits: 2), driving ozone formation (`O3 =` #num(goe_end.o3, digits: 2)), attenuating surface UV by #num(uv_drop_pct, digits: 1)% (#num(goe_0.mean_uv, digits: 2) down to #num(goe_end.mean_uv, digits: 2) $"W m"^(-2)$), restraining obligate methanogens (`mean_mth =` #num(goe_end.mean_mth, digits: 3)), and opening an aerobic heterotroph niche (`mean_aer =` #num(goe_end.mean_aer, digits: 3)).

==== Single-Pass 2D Spatial Analysis (Terrain, Wind, Gases, and Niches)

Global totals show when the oxygen transition happens, while inspecting a single `16 × 10` simulation pass in space reveals *where* normalized pressure gradients, wind vectors, gas plumes, and diverging lineages interact across cells (@fig:goe-spatial).

#figure(
  goe-spatial-grid(snap: snap),
  kind: image,
  caption: [Single-pass 2D spatial snapshots from the GOE simulation (`16 × 10` grid): (a) ocean depth and hydrothermal `H2` vents, (b) derived ambient pressure and `WindVector` circulation at `t = 199`, (c) biogenic `O2` distribution at `t = 199`, and (d) coexisting metabolic niches and per-cell species richness $alpha$ during the `t = 80` transition.],
) <fig:goe-spatial>

During the `t = 80` transition (@fig:goe-spatial (d)), methanogens dominate #count-met(goe_snap80, "Methanogen") cells alongside #count-met(goe_snap80, "Anoxygenic") anoxygenic phototroph, #count-met(goe_snap80, "Fermenter") fermenter, #count-met(goe_snap80, "Aerobic") aerobic, and #count-met(goe_snap80, "Oxygenic") early oxygenic pioneer cells (`alpha` up to `5`, #count-met(goe_snap80, "None") oligotrophic/vacant cells). As normalized pressure-gradient `WindVector` circulation (#num(goe_wind.min, digits: 2)--#num(goe_wind.max, digits: 2) $"m s"^(-1)$, @fig:goe-spatial (b)--(c)) advects gases across `t = 199`, dominant niches shift toward #count-met(goe_snap199, "Anoxygenic") anoxygenic, #count-met(goe_snap199, "Oxygenic") oxygenic, #count-met(goe_snap199, "Aerobic") aerobic, and #count-met(goe_snap199, "Methanogen") vent-refugia methanogen cells (`alpha` up to `8`).

=== Preventing the "God Species" and Prehistoric Exaptation ("Dinosaur to Bird" Test)

Next, we tested both constraints against unconstrained generalists and whether morphological exaptation (insulation co-opted toward gliding) appears on rugged terrain (`prehistoric_exaptation_world`, `16 × 10`, `200` ticks).

#let ad_end = evo.anti_demon.last()
#let ex_0 = evo.exaptation.first()
#let ex_end = evo.exaptation.last()
#let ad-collapse-tick = evo.anti_demon.find(r => float(r.god_pop) < 0.01).tick
#let ex-snap199 = snap.exaptation_pass.ticks.last()
#let ex-wind = snap-wind-range(ex-snap199)

#{
  show: it => [#it <tbl:tradeoff-exaptation>]
  show: figure.with(
    caption: [Empirical results for the Darwinian Demon elimination test (`80` ticks) and the prehistoric rugged-terrain exaptation run (`200` ticks).],
  )
  show: format-table(
    none,
    (digits: 2),
    (digits: 2),
    (digits: 2),
    none,
    auto,
  )

  table(
    columns: 6,
    align: (left, right, right, right, right, right),
    table.header(
      [*Experiment Metric*],
      [*Start (`t = 0`)*],
      [*End (`t = 79 / 199`)*],
      [*Extremum Observed*],
      [*Highland Share*],
      [*Lineages*],
    ),
    [Anti-Demon: lean specialist],
    [#evo.anti_demon.first().specialist_pop],
    [#ad_end.specialist_pop],
    [---],
    [---],
    [2 (no split)],

    [Anti-Demon: bloated god species],
    [#evo.anti_demon.first().god_pop],
    [#ad_end.god_pop],
    [#nonum[Collapsed (< 0.01 at `t =` #ad-collapse-tick)]],
    [---],
    [2 (no split)],

    [Exaptation: integument area],
    [#ex_0.mean_integument],
    [#ex_end.mean_integument],
    [#nonum[Max ]#ex_end.max_integument],
    [#zi.percent(
        ex_0.highland_hetero_share * 100.0,
        digits: 1,
      ) #sym.arrow #zi.percent(
        ex_end.highland_hetero_share * 100.0,
        digits: 1,
      )],
    [#evo.exaptation_phylogeny_total],

    [Exaptation: body mass],
    [#ex_0.mean_body_mass],
    [#ex_end.mean_body_mass],
    [#nonum[Min ]#ex_end.min_body_mass],
    [---],
    [#evo.exaptation_phylogeny_total],

    [Exaptation: armor / glide],
    [#num(ex_0.mean_armor, digits: 3) / #num(ex_0.mean_glide_factor, digits: 4)],
    [#num(ex_end.mean_armor, digits: 3) / #num(ex_end.mean_glide_factor, digits: 3)],
    [#nonum[Max glide ]#ex_end.max_glide_factor],
    [---],
    [#evo.exaptation_phylogeny_total],
  )
}

#figure(
  tradeoff-and-exaptation(data: evo),
  kind: image,
  caption: [Left: convex proteome upkeep eliminates the bloated generalist while the lean specialist stabilizes around #num(ad_end.specialist_pop, digits: 1). Right: prehistoric consumer evolution shows body shrinkage, armor loss, rising integument cover, and higher glide factors.],
) <fig:tradeoff-exaptation>

#figure(
  exaptation-spatial-grid(snap: snap),
  kind: image,
  caption: [Single-pass 2D spatial layout of the prehistoric rugged world at `t = 199`: (a) elevation ridges and wind circulation field (#num(ex-wind.min, digits: 2)--#num(ex-wind.max, digits: 2) $"m s"^(-1)$) alongside (b) mean consumer aerodynamic glide factor and local richness $alpha$.],
) <fig:exaptation-spatial>

@tbl:tradeoff-exaptation and @fig:tradeoff-exaptation show an important distinction between what the current setup *can* and *cannot* evolve spontaneously:
- *God species eliminated:* Because proteome upkeep grows faster than linearly ($gamma = 1.75$), the bloated god species goes extinct almost immediately (#num(ad_end.god_pop, digits: 2)), while the lean specialist reaches a stable equilibrium (#num(ad_end.specialist_pop, digits: 2)) supported by recycled carbon.
- *Passive insulation-to-glide exaptation observed:* Starting from unfeathered, medium-to-heavy consumers (mean mass = #num(ex_0.mean_body_mass, digits: 3), `integument_area =` #num(ex_0.mean_integument, digits: 3), `armor =` #num(ex_0.mean_armor, digits: 3)), cold highlands and allometric generation scaling ($M^(-0.25)$) drive body miniaturization (mean = #num(ex_end.mean_body_mass, digits: 3)), complete armor shedding (#num(ex_end.mean_armor, digits: 3)), and higher `integument_area` (mean = #num(ex_end.mean_integument, digits: 3), max = #num(ex_end.max_integument, digits: 3)), raising the mean aerodynamic glide factor from `0.000` to #num(ex_end.mean_glide_factor, digits: 3) (max = #num(ex_end.max_glide_factor, digits: 3)) alongside a highland occupancy rise (#num(ex_0.highland_hetero_share * 100.0, digits: 1)% to #num(ex_end.highland_hetero_share * 100.0, digits: 1)%).
- *Honest gap to powered flight:* Mean `locomotor_power` actually declined from #num(ex_0.mean_locomotor, digits: 3) to #num(ex_end.mean_locomotor, digits: 3). In `pbma-core`, local selection gradients only probe `EnvironmentInteraction::evaluate_fitness` within a single cell, so traits whose main benefit lies in spatial dispersal across cells (`MigrationPolicy`) do not receive direct upward gradient pressure unless they also increase local foraging or thermal survival. Passive gliding emerged through exaptation, whereas truly active powered flight still requires cross-cell fitness feedback.

=== Runtime Performance, Adaptive Chunking, and Gradient Estimators

#{
  show: it => [#it <tbl:evo-bench>]
  show: figure.with(
    caption: [Sequential versus `rayon` parallel tick latency in release mode across grid sizes and FD vs. SPSA gradient estimators (all runs verified byte-identical CBOR).],
  )
  show: format-table(
    none,
    (digits: 0),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    none,
  )

  table(
    columns: 6,
    align: (left, right, right, right, right, center),
    table.header(
      [*Benchmark*],
      [*Grid Cells*],
      [*Sequential (`ms/tick`)*],
      [*Parallel `rayon` (`ms/tick`)*],
      [*Speedup*],
      [*Bit-Identical CBOR*],
    ),
    ..for b in evo.benchmarks {
      (
        [#b.label],
        [#b.cells],
        [#b.seq_ms_per_tick#nonum[ ms]],
        [#b.par_ms_per_tick#nonum[ ms]],
        [#b.speedup#nonum[ ×]],
        if b.bit_identical_cbor [Yes] else [No],
      )
    },
  )
}

#figure(
  scaling-and-gradients(evo-data: evo, ana-data: ana),
  kind: image,
  caption: [Parallel speedup with `CHUNK_SIZE = 16` across world sizes and microevolution modes (a), alongside Gaussian fitness-tracking trajectories comparing 26-call `CentralFiniteDiff` and 2-call `SpsaPerturbation` at $D = 29$ (b).],
) <fig:scaling-gradients>

#let bench-abi-64 = evo.benchmarks.at(0)
#let bench-fd-64 = evo.benchmarks.at(1)
#let bench-spsa-64 = evo.benchmarks.at(2)
#let bench-fd-128 = evo.benchmarks.at(4)
#let bench-abi-256 = evo.benchmarks.at(5)
#let bench-spsa-256 = evo.benchmarks.at(6)

Lowering `DEFAULT_CHUNK_SIZE` from `64` to `16` (ADR-7) exposes 8 chunks already on `64 × 32` (#num(bench-abi-64.speedup, digits: 2)× abiotic, #num(bench-fd-64.speedup, digits: 2)× FD evolution) and scales up to #num(bench-fd-128.speedup, digits: 2)× on `128 × 64` full-evolution FD (#num(bench-fd-128.seq_ms_per_tick, digits: 2) ms down to #num(bench-fd-128.par_ms_per_tick, digits: 2) ms) and #num(bench-spsa-256.speedup, digits: 2)× on `256 × 128` (`32,768` cells) SPSA evolution while keeping sequential and parallel CBOR traces byte-identical (@tbl:evo-bench, @fig:scaling-gradients). On `64 × 32` full evolution, single-pair `SpsaPerturbation` cuts sequential tick latency #num(bench-fd-64.seq_ms_per_tick / bench-spsa-64.seq_ms_per_tick, digits: 2)× (#num(bench-fd-64.seq_ms_per_tick, digits: 2) #sym.arrow #num(bench-spsa-64.seq_ms_per_tick, digits: 2) ms/tick), enabling multi-thousand-tick runs.

=== Deep-Time Biosphere Simulation (5,000 Ticks) and Strided Serialization

#let dt-start = dt.rows.first()
#let dt-end = dt.rows.last()
#let dt-temps = dt.rows.map(r => float(r.mean_temp_k))
#let dt-co2s = dt.rows.map(r => float(r.co2))
#let dt-cbor-saved = (
  float(dt.cbor_projected_5000_unstrided_bytes)
    / float(dt.cbor_v3_strided_bytes)
)

#figure(
  long-horizon-macroevolution(data: dt),
  kind: image,
  caption: [Five-thousand-tick closed-biosphere run (`12 × 8`, SPSA evolution): (a) silicate weathering bounds $T$ and $"CO"_2$ where open-loop chemistry runs away to `358.5 K`, (b) oxygenation alongside cumulative vs. live lineage diversity, (c) post-hoc biomass radiation across all 7 functional guilds, and (d) shifts toward larger body mass (`LogBodyMass`), terrestrial colonization (`MediumAffinity`), and endothermy.],
) <fig:deep-time>

Starting purely from microscopic anaerobic chemotrophs (`LogBodyMass = -13.0`, aquatic affinity) on a `12 × 8` world over `5,000` ticks (#num(dt.elapsed_seconds, digits: 1) s wall time, @fig:deep-time), closed silicate weathering maintains temperate habitability (#num(calc.min(..dt-temps), digits: 1)--#num(calc.max(..dt-temps), digits: 1) K, ending #num(dt-end.mean_temp_k, digits: 1) K; `CO2` #num(calc.min(..dt-co2s), digits: 0)--#num(calc.max(..dt-co2s), digits: 0)), whereas open-loop emission on the same flux escalates to #num(dt-end.open_loop_co2, digits: 0) `CO2` and #num(dt-end.open_loop_temp_k, digits: 1) K. Across the horizon, all `7` functional guilds in `FunctionalGuildClassifier` emerge (#dt.total_lineages total lineages, #dt.live_lineages surviving tips), shifting mean `LogBodyMass` upward (#num(dt-start.mean_log_mass, digits: 2) to #num(dt-end.mean_log_mass, digits: 2)), expanding terrestrial/aerial occupancy (`MediumAffinity` #num(dt-start.mean_medium_affinity, digits: 2) to #num(dt-end.mean_medium_affinity, digits: 2)), and elevating `EndothermyEffort`. Storing `TRACE_FORMAT_VERSION = 3` strided frames (`stride = 20`) plus a single trailing `TraceFrame::Phylogeny` occupies #num(dt.cbor_v3_strided_bytes / 1048576.0, digits: 1) MB vs. #num(dt.cbor_projected_5000_unstrided_bytes / 1048576.0, digits: 1) MB projected unstrided (#num(dt-cbor-saved, digits: 1)× savings).

=== Distance-Based Phylogenetics and Convergent Evolution

#{
  show: it => [#it <tbl:phylogeny-study>]
  show: figure.with(
    caption: [Comparison of distribution distances and clustering methods against exact recorded genealogies in the 200-tick GOE (`48` live tips) and 5,000-tick deep-time (`28` live tips) worlds.],
  )
  show: format-table(none, none, none, (digits: 3), (digits: 2), (digits: 2))

  table(
    columns: 6,
    align: (left, left, left, right, right, right),
    table.header(
      [*Scenario*],
      [*Distance Metric*],
      [*Clustering*],
      [*Cophenetic $r$*],
      [*Norm. RF*],
      [*Faith's PD*],
    ),
    ..for r in phylo.rows {
      (
        [#r.scenario],
        [#r.metric],
        [#r.clustering],
        [#r.cophenetic_r],
        [#r.rf_norm_vs_genealogy],
        [#r.faith_pd],
      )
    },
  )
}

#figure(
  distance-phylogeny(data: phylo),
  kind: image,
  caption: [True phenotypic genealogy vs. distance-inferred Hellinger Neighbor-Joining phylogeny on the 5,000-tick deep-time biosphere (`28` extant tips colored by functional guild, cophenetic $r = 0.956$).],
) <fig:distance-phylogeny>

@tbl:phylogeny-study and @fig:distance-phylogeny confirm ADR-11: on the `5,000`-tick biosphere where allometric evolution ($M^(-0.25)$) violates equal molecular clocks, `NeighborJoining` achieves markedly higher cophenetic correlation ($r = 0.949$--$0.958$) and lower topological discrepancy (`RF = 0.96`) against the exact cladogram than ultrametric `UPGMA` ($0.834$--$0.839$, `RF = 1.00`). Moreover, high normalized Robinson--Foulds distance (`0.89–0.96`) reflects rampant adaptive convergence rather than algorithmic failure: `detect_convergent_pairs` directly isolates distantly separated lineages (e.g., `archean_s8` and `archean_s47`, separated by #num(phylo.convergent_pairs_deep_time.first().patristic_ticks, digits: 0) patristic ticks yet converging within Hellinger distance #num(phylo.convergent_pairs_deep_time.first().hellinger_distance, digits: 4)).

=== Non-Deep-Learning Predictability-Reward RL on Unlabeled Traits

#{
  show: it => [#it <tbl:rl-study>]
  show: figure.with(
    caption: [Pure-Rust non-DL RL over arbitrary unlabeled `CustomTraitId` vectors (`5` seeds, `mean ± SD`): (top) reward-formulation ablation on `Bilinear-NES`; (bottom) head-to-head comparison at $D = 8$ unlabeled traits.],
  )
  show: format-table(
    none,
    none,
    auto,
    (digits: 3),
    (digits: 2),
    (digits: 2),
    none,
  )

  table(
    columns: 7,
    align: (left, left, right, right, right, right, right),
    table.header(
      [*Study*],
      [*Condition / Algo*],
      [*Biomass*],
      [*Homeostasis*],
      [*Pred. Info.*],
      [*RLS $R^2$*],
      [*Latency / Det.*],
    ),
    ..for r in rl.reward_ablation {
      let short-mode = if r.mode == "PredictiveInformation" {
        [PredInfo + Homeo.]
      } else if r.mode == "RawPredictability" {
        [Raw Pred.]
      } else {
        [#r.mode]
      }
      (
        [Reward Ablation],
        short-mode,
        [#num(r.biomass.mean, digits: 0) ± #num(r.biomass.sd, digits: 0)],
        [#r.homeostatic_survival.mean],
        [#r.predictive_info.mean],
        [#r.predictor_r2.mean],
        [---],
      )
    },
    ..for a in rl.algorithm_head_to_head {
      (
        [Algo (`D = 8`)],
        [#a.algorithm],
        [#num(a.biomass.mean, digits: 0) ± #num(a.biomass.sd, digits: 0)],
        [#a.homeostatic_survival.mean],
        [#a.predictive_info.mean],
        [#a.predictor_r2.mean],
        [#num(a.us_per_cell_call, digits: 2) µs / #if a.seq_par_identical [Det.] else [Diff]],
      )
    },
  )
}

#figure(
  rl-predictability-eval(data: rl),
  kind: image,
  caption: [Unlabeled-trait predictability RL evaluation: (a) generalization of predictive information across $D in {4, 8, 16\}$ unlabeled dimensions, and (b) emergent biomass-coupled `6 × 6` ecological interaction matrix discovered purely by `Bilinear-NES` without hardcoded trophic roles.],
) <fig:rl-predictability>

@tbl:rl-study and @fig:rl-predictability answer RQ1 and ADR-13 in two respects:
+ *Reward formulation and Dark Room mitigation:* `PredictiveInformation` + Homeostatic Survival reaches the highest peer-predictability variance explained ($R^2 = #num(rl.reward_ablation.at(2).predictor_r2.mean, digits: 3)$, $"PI" = #num(rl.reward_ablation.at(2).predictive_info.mean, digits: 3)$) across `5` seeds. Note that over `45`-tick episodes where `ThermodynamicFloor` maintains baseline logistic carrying capacity ($N^* = 25$), `RawPredictability` does not undergo instantaneous total extinction (1822.0 ± 39.8 biomass), yet still exhibits systematically lower predictability ($R^2 = 0.788$) than `PredictiveInformation` ($R^2 = 0.826$) because penalizing raw error rewards passive quiescence rather than structured inter-agent feedback.
+ *Controller comparison across unlabeled dimensions:* `Bilinear-NES` achieves the strongest predictive information ($"PI" = #num(rl.algorithm_head_to_head.at(0).predictive_info.mean, digits: 3) plus.minus #num(rl.algorithm_head_to_head.at(0).predictive_info.sd, digits: 3)$), near-unity homeostasis (0.985), #num(rl.algorithm_head_to_head.at(0).us_per_cell_call, digits: 2) µs per cell call (over `250,000×` faster than `laya-rs` neural queries), exact sequential/parallel bit-reproducibility, and stable scaling across $D in {4, 8, 16\}$ (PI = 5.19 / 5.12 / 5.10), whereas `RFF-ActorCritic` incurs `9×` higher latency (`99.02 µs`) and collapses at $D = 16$ (PI = 0.443, $R^2 = 0.246$) due to sparse random feature coverage, and `TileCoded-Q` (`14.75 µs`) over-amplifies standing biomass (5363.1) at the cost of lower homeostasis (0.746) and `2.9×` lower predictive information (1.843). Without a single semantic species label, `Bilinear-NES` recovers asymmetric mutualistic/competitive biomass couplings (@fig:rl-predictability (b)).

== Prior Benchmark: Feasibility of `laya-rs` Integration (RQ1 & RQ3)

Before committing to the purely mechanistic evolutionary core above, we tested whether the open-source typed decision model `laya-rs` @src:laya-rs (`laya-rs2` v0.4.1, ModernBERT-large 421M encoder + 2-layer decision head, `convaiinnovations/laya-typed-decisions` @src:laya) could drive per-cell `PopulationBehavior` decisions directly on an 8-core CPU host (Ryzen 7 2700X, no discrete GPU):

+ *Zero-shot baseline:* direct inference of the pretrained general-purpose
  checkpoint on a 24-sample held-out ecological evaluation set and in a minimal
  `4 × 3` planetary world (`12` ticks).
+ *RLCD fine-tuning:* on-host reinforcement learning for calibrated decisions
  (`laya::Trainer`) over `32` domain samples for `3` epochs (`lr = 3e-5`,
  `group_size = 4`, `noise_sigma = 0.5`).
+ *Post-finetuning re-evaluation:* repeating both held-out and `4 × 3` world
  evaluations with the fine-tuned checkpoint.
+ *Classical ML distillation:* training a 64-tree `smartcore` @src:smartcore
  `RandomForestRegressor` @src:breiman-random-forests-2001 (max depth `10`,
  `min_samples_leaf = 2`) on `48` queries labeled by the fine-tuned Laya
  teacher, plus a `240`-sample oracle Random Forest upper bound and the analytic
  `FormulaBehavior` baseline.

=== Experimental Setup, Prompt Schema, and Evaluated Species

Following the protocol in @laya-protocol, each `(cell, species)` interaction is
formatted as a compact JSON `state` (`species`, `temp_k`, `opt_temp_k`,
`temp_diff_k`, `temp_z`, `light`, `pop`, `total_pop`, `crowd_ratio`,
`growth_trait`) paired with the five-level `QType::Score` question (`-0.08`,
`-0.02`, `0.00`, `+0.08`, `+0.20`). The offline training, validation, and
distillation datasets (`generate_ecological_samples`, deterministic `StdRng`
seeds `101`, `202`, `303`, and `404`) span four species archetypes
(`cryophile` $T_"opt" = 280 "K"$, `thermophile` $T_"opt" = 303 "K"$,
`mesophile` $T_"opt" = 290 "K"$, and `cyanobacteria` $T_"opt" = 298 "K"$),
thermal tolerance widths $T_"tol" in [6, 14] "K"$, thermal offsets ranging
from near-optimal ($|z| < 0.4$) to strongly mismatched ($|z| in [1.5, 3.5]$),
darkness versus high irradiance ($L in [0.05, 1.0]$), and crowding ratios
$N slash C_"thresh" in [0.05, 3.5]$. For RLCD training, continuous reference
rates from `FormulaBehavior` are mapped to soft Gaussian target distributions
($sigma = 0.035$) over the five ordinal bins.

For spatial replay evaluation, all four controllers (`baseline_laya`,
`finetuned_laya`, `distilled_rf`, and `reference_formula`) are executed for
`12` ticks (`288` total cell-species decisions) on an identical `4 × 3`
`Topology::Planetary` world (`diffusion = 0.10`, `day_length = 0`, uniform
normalized `light = 0.85`, initial atmosphere `N2 = 78.0`, `O2 = 21.0`,
`CO2 = 1.0`) with a symmetric latitudinal temperature profile yielding
`278.75 K` on the northern and southern polar rows ($y in {0, 2}$) and
`305.00 K` on the equatorial row ($y = 1$). Both contrasting specialist
lineages listed in @tbl:laya-eval-species are seeded uniformly at `12.0`
individuals per cell across all `12` cells, creating clear complementary
thermal niches (`cryophile` favored at the poles, `thermophile` favored at the
equator). Every run streams a normalized CBOR trace @src:cbor-rfc8949 alongside
`EcologicalMetricsRecorder` telemetry via `MultiRecorder`.

#{
  show: it => [#it <tbl:laya-eval-species>]
  show: figure.with(
    caption: [Traits and spatial thermal-niche alignment of the two specialist lineages evaluated in the `4 × 3` small-world scenario (`12` cells, initial seed `12.0` per cell per species).],
  )
  show: format-table(
    none,
    (digits: 0),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    none,
  )
  table(
    columns: 6,
    align: (left, right, right, right, right, left),
    table.header(
      [*Species*],
      [*$T_"opt"$ (K)*],
      [*$T_"tol"$ (K)*],
      [*Growth $r$*],
      [*Crowding $C$*],
      [*Thermal Niche Fit*],
    ),
    [`cryophile`],
    [280.0],
    [8.0],
    [0.30],
    [45.0],
    [Optimal at poles ($278.75 "K"$, $|z|=0.16$); stressed at equator ($305 "K"$, $|z|=3.13$)],

    [`thermophile`],
    [303.0],
    [8.0],
    [0.30],
    [45.0],
    [Optimal at equator ($305 "K"$, $|z|=0.25$); stressed at poles ($278.75 "K"$, $|z|=3.03$)],
  )
}

=== Technical Interoperability Findings

Integrating `laya-rs` natively in Rust proved straightforward for inference
(`RLAgent::load`, `system_one`), avoiding any Python runtime or HTTP serialization
overhead. However, fine-tuning exposed two concrete engineering constraints:

- *F16-to-F32 checkpoint dtype mismatch:* the published
  `laya-typed-decisions` weights (`842 MB`) are stored in `F16`, whereas
  `laya::Trainer::load` initializes its trainable `VarMap` in `F32` and fails
  with a dtype mismatch unless weights are converted to `F32` (`1.68 GB`)
  before loading.
- *CPU RLCD optimization throughput:* `Trainer::train_jsonl` groups up to 32
  records per optimizer step; on CPU in `F32`, `3` epochs over `32` records
  executed `3` optimizer steps in `344.04 s` (`~3.0 GB` RSS), with reconstructed
  auxiliary `act_loss` initially dominating gradients (`loss = 5249.6` at default
  weight `1.0`, stabilized to `43.5 -> 36.0 -> 32.4` by setting
  `act_loss_weight = 0.01`).

=== Predictive Accuracy, Calibration, and Latency

#{
  show: it => [#it <tbl:laya-eval-dataset>]
  show: figure.with(
    caption: [Held-out ecological decision accuracy, Expected Calibration Error (ECE) @src:guo-calibration-2017, and per-query CPU latency across the baseline Laya model, RLCD-finetuned Laya model, teacher-distilled Random Forest (`MAE_teacher =` #num(eval.distilled_rf_dataset.mae_vs_teacher, digits: 2)), and oracle Random Forest.],
  )
  show: format-table(
    none,
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
  )

  table(
    columns: 6,
    align: (left, right, right, right, right, right),
    table.header(
      [*Policy / Model*],
      [*MAE (ref)*],
      [*$R^2$ (ref)*],
      [*5-Class Acc.*],
      [*ECE*],
      [*Mean Latency*],
    ),
    [Baseline Laya (zero-shot)],
    [#eval.baseline_dataset.mae_vs_reference],
    [#eval.baseline_dataset.r2_vs_reference],
    [#eval.baseline_dataset.class_accuracy],
    [#eval.baseline_dataset.ece],
    [#eval.baseline_dataset.forward_ms_mean#nonum[ ms]],

    [Fine-tuned Laya (RLCD, 3 steps)],
    [#eval.finetuned_dataset.mae_vs_reference],
    [#eval.finetuned_dataset.r2_vs_reference],
    [#eval.finetuned_dataset.class_accuracy],
    [#eval.finetuned_dataset.ece],
    [#eval.finetuned_dataset.forward_ms_mean#nonum[ ms]],

    [Distilled RF (from Laya teacher)],
    [#eval.distilled_rf_dataset.mae_vs_reference],
    [#eval.distilled_rf_dataset.r2_vs_reference],
    [---],
    [---],
    [#eval.distilled_rf_dataset.predict_us_mean#nonum[ µs]],

    [Oracle RF (240 eco samples)],
    [#eval.oracle_rf_dataset.mae_vs_reference],
    [#eval.oracle_rf_dataset.r2_vs_reference],
    [---],
    [---],
    [#eval.oracle_rf_dataset.predict_us_mean#nonum[ µs]],
  )
}

@tbl:laya-eval-dataset demonstrates two complementary results for RQ1 and RQ3:

+ *Zero-shot transfer vs calibration:* Out-of-the-box `laya-typed-decisions`
  exhibits near-uniform ordinal softmax collapse (`mean_confidence = `#num(eval.baseline_dataset.mean_confidence, digits: 3) across five bins), yielding near-zero continuous variance explanation ($R^2 = #num(eval.baseline_dataset.r2_vs_reference)$)
  and miscalibrated confidence (`ECE = `#num(eval.baseline_dataset.ece, digits: 2) @src:guo-calibration-2017).
  Three CPU RLCD steps noticeably improved probability calibration (`ECE` dropped
  by `24.5%` to #num(eval.finetuned_dataset.ece, digits: 2)), but full convergence of
  a 421M-parameter ModernBERT backbone on continuous ecological fitness curves
  requires GPU-scale training budgets rather than a handful of CPU steps.
+ *Distillation fidelity and runtime feasibility:* Even with only 48 teacher
  samples, the `smartcore` Random Forest @src:breiman-random-forests-2001 @src:smartcore
  reproduced the fine-tuned Laya teacher with
  `MAE_teacher =` #num(eval.distilled_rf_dataset.mae_vs_teacher, digits: 2) while
  reducing per-query CPU latency by over six orders of magnitude—from
  #num(eval.finetuned_dataset.forward_ms_mean, digits: 1) ms down to
  #num(eval.distilled_rf_dataset.predict_us_mean, digits: 2) µs. Furthermore,
  the `240`-sample oracle Random Forest achieved
  $R^2 = #num(eval.oracle_rf_dataset.r2_vs_reference, digits: 4)$ at
  #num(eval.oracle_rf_dataset.predict_us_mean, digits: 2) µs per decision,
  confirming that tree ensembles possess ample capacity to serve as the
  runtime execution layer once an upstream neural teacher is adequately trained.

=== Small-World Replay Comparison (`4 × 3`, 12 Ticks)

#{
  show: it => [#it <tbl:laya-eval-world>]
  show: figure.with(
    caption: [Macroscopic dynamics and wall-clock runtimes in the `4 × 3` small-world replay (`12` ticks, `288` total cell-species decisions). Each run streamed a `16.2 KB` normalized CBOR trace @src:cbor-rfc8949 for inspection in `pbma-gui` alongside Shannon diversity $H'$ @src:shannon-1948.],
  )
  show: format-table(
    none,
    (digits: 2),
    (digits: 0),
    (digits: 2),
    (digits: 0),
    (digits: 2),
  )

  table(
    columns: (2fr, 1fr, 1fr, 1fr, 1fr, 1fr),
    align: (left, right, right, right, right, right),
    table.header(
      [*Simulation Driver*],
      [*Wall Time*],
      [*Final Pop.*],
      [*Cryophile*],
      [*Thermophile*],
      [*Shannon $H'$*],
    ),
    [Baseline Laya (48 fwd, 240 cached)],
    [#(eval.world_baseline.wall_ms / 1000.0)#nonum[ s]],
    [#eval.world_baseline.final_total_pop],
    [#eval.world_baseline.final_species.at(0).at(1)],
    [#eval.world_baseline.final_species.at(1).at(1)],
    [#eval.world_baseline.final_shannon],

    [Fine-tuned Laya (48 fwd, 240 cached)],
    [#(eval.world_finetuned.wall_ms / 1000.0)#nonum[ s]],
    [#eval.world_finetuned.final_total_pop],
    [#eval.world_finetuned.final_species.at(0).at(1)],
    [#eval.world_finetuned.final_species.at(1).at(1)],
    [#eval.world_finetuned.final_shannon],

    [Distilled Random Forest],
    [#eval.world_distilled_rf.wall_ms#nonum[ ms]],
    [#eval.world_distilled_rf.final_total_pop],
    [#eval.world_distilled_rf.final_species.at(0).at(1)],
    [#eval.world_distilled_rf.final_species.at(1).at(1)],
    [#eval.world_distilled_rf.final_shannon],

    [Reference formula policy],
    [#eval.world_reference_formula.wall_ms#nonum[ ms]],
    [#eval.world_reference_formula.final_total_pop],
    [#eval.world_reference_formula.final_species.at(0).at(1)],
    [#eval.world_reference_formula.final_species.at(1).at(1)],
    [#eval.world_reference_formula.final_shannon],
  )
}


As summarized in @tbl:laya-eval-world, direct `laya-rs` execution—even on a
`12`-cell grid with exact-state memoization (`48` uncached forwards, `240` cache
hits)—required `~139 s` for `12` ticks, confirming that direct neural inference
in the tick loop is unsuitable for large grids (where $10^6$ cells would take
weeks per tick on CPU). By contrast, distilling the policy into a Random Forest
cut the entire `12`-tick run to #num(eval.world_distilled_rf.wall_ms, digits: 2) ms
(`~39,800×` faster) while faithfully preserving the teacher's global population
and species balance (#num(eval.world_distilled_rf.final_total_pop, digits: 2) vs
#num(eval.world_finetuned.final_total_pop, digits: 2)). In contrast to the
analytic `FormulaBehavior`—which expanded `cryophile` across the eight cooler
polar cells (`516.37`) relative to equatorial `thermophile` (`312.27`), shifting
Shannon diversity @src:shannon-1948 from $ln 2 approx 0.6931$ down to `0.6625`
(and Gini--Simpson diversity @src:simpson-1949 from `0.5000` to `0.4697`)—the
under-trained Laya policies left both species nearly symmetric ($H' approx 0.693$,
$D_"GS" approx 0.500$), underscoring the necessity of GPU-scale domain
fine-tuning before distillation.
