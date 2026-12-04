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

This chapter reports the empirical results across the ten experiments defined in the experimental design (`E1`--`E10`), progressing from analytical kernel verification and ecological sorting to emergent macroevolution, distance-based phylogenetics, pretrained typed decision models, predictability-reward reinforcement learning, and parallel runtime scaling.

== Kernel Verification (`E1`)

Before running coupled evolutionary experiments, the abiotic physics, biogeochemical steady states, and Lande--Fisher gradient estimators were verified against closed-form analytical targets.

#let ss-weath = ana.steady_states.at(0)
#let ss-chap = ana.steady_states.at(1)
#let lande13 = ana.lande_d13
#let lande29 = ana.lande_d29

#{
  show: it => [#it <tbl:analytical-baselines>]
  show: figure.with(
    caption: [Verification against closed-form analytical targets (`E1`): Moore gas diffusion variance growth ($R^2 = #num(ana.diffusion_r2, digits: 6)$), silicate-weathering and Chapman $"O"_3$ steady states, and Lande--Fisher Gaussian tracking under `CentralFiniteDiff` vs. `SpsaPerturbation`.],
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

@tbl:analytical-baselines establishes numerical correctness across all isolated solver components: discrete 8-neighbor diffusion matches the exact second-moment analytical slope ($R^2 = #num(ana.diffusion_r2, digits: 6)$) while conserving column mass to machine precision ($#num(ana.max_mass_rel_err * 1e15, digits: 2) times 10^(-15)$), weathering and Chapman photochemistry converge from both above and below within $< 0.7\%$ of the analytical fixed points, and single-pair `SpsaPerturbation` tracks `CentralFiniteDiff` thermal optima (`298.0 K` target, reaching #num(lande29.spsa_final_temp_k, digits: 2) K vs. #num(lande29.fd_final_temp_k, digits: 2) K) while becoming faster at higher trait dimensionality ($D = 29$, #num(lande29.speedup, digits: 2)×).

== Ecological Sorting and Proteome Trade-Offs (`E2a`, `E2b`, `E3`)

To test hypotheses @hyp:h1#[--]@hyp:h3, four identical starting lineages were evaluated for `150` ticks under uniform, mild *hyperoptimal* conditions vs. a latitudinally stratified, rugged *harsh heterogeneous* world, both in high-resolution `16 × 10` runs (`E2a`) and across 10 independent `12 × 8` seeds (`E2b`), alongside the convex proteome trade-off ablation (`E3`).

#let hyp_end = evo.hyperoptimal.last()
#let har_end = evo.harsh.last()

#{
  show: it => [#it <tbl:hyper-vs-harsh>]
  show: figure.with(
    caption: [Single-seed `16 × 10` comparison (`E2a`, `t = 149`) of final biomass, Whittaker diversity components ($alpha$, $beta$, $gamma$), Shannon evenness $H'$, and cumulative lineage splits under the `max_live_species = 128` niche ceiling.],
  )
  show: format-table(
    none,
    (digits: 0),
    (digits: 2),
    (digits: 0),
    (digits: 2),
    (digits: 2),
    (digits: 0),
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
  caption: [Spatial turnover ($beta$), local richness ($alpha$), and total biomass across `150` ticks in the `16 × 10` hyperoptimal and harsh scenarios (`E2a`).],
) <fig:hyper-vs-harsh>

#let ms = evo.multiseed
#let fmt-ms(s, digits: 2) = [#num(s.mean, digits: digits) #sym.plus.minus #num(
    s.sd,
    digits: digits,
  )]

#{
  show: it => [#it <tbl:multiseed>]
  show: figure.with(
    caption: [Ten-seed `12 × 8` replication (`seeds 42..51`, `E2b`) reported as `mean ± SD`, together with the deterministic linear vs. convex proteome-cost ablation (`gamma_alloc = 1.75` vs. `1.00`, `E3`).],
  )
  show: format-table(none, auto, auto)

  table(
    columns: 3,
    align: (left, left, right),
    table.header(
      [*Scenario / Condition (`12 × 8`)*], [*Primary Readout*], [*Summary*]
    ),
    [Hyperoptimal (`N = 10`, `t = 149`)],
    [Local $alpha$ / Turnover $beta$ / Biomass],
    [#fmt-ms(ms.hyperoptimal_alpha) / #fmt-ms(ms.hyperoptimal_beta) / #fmt-ms(ms.hyperoptimal_biomass, digits: 0)],

    [Harsh (`N = 10`, `t = 149`)],
    [Local $alpha$ / Turnover $beta$ / Biomass],
    [#fmt-ms(ms.harsh_alpha) / #fmt-ms(ms.harsh_beta) / #fmt-ms(ms.harsh_biomass, digits: 0)],

    [GOE (`N = 10`, `100%` emergence)],
    [Final $"O"_2$ / $"O"_3$ / max `pht` / Lineages],
    [#fmt-ms(ms.goe_o2, digits: 1) / #fmt-ms(ms.goe_o3, digits: 1) / #fmt-ms(ms.goe_max_pht) / #fmt-ms(ms.goe_lineages, digits: 1)],

    [Exaptation (`N = 10`, `t = 199`)],
    [`srf` / Max glide / Highland / Lineages],
    [#fmt-ms(ms.exaptation_srf, digits: 3) / #fmt-ms(ms.exaptation_max_glide, digits: 6) / #fmt-ms(ms.exaptation_highland_share) / #fmt-ms(ms.exaptation_lineages, digits: 1)],

    [Anti-Demon (`E3`, deterministic)],
    [Specialist vs. Demon (`gamma_alloc = 1.75` vs. `1.00`)],
    [#num(ms.anti_demon_gamma175_specialist.mean, digits: 1) vs. #num(ms.anti_demon_gamma175_demon.mean, digits: 1) (`1.00`: #num(ms.anti_demon_gamma100_specialist.mean, digits: 1) vs. #num(ms.anti_demon_gamma100_demon.mean, digits: 1))],
  )
}

Comparing @tbl:hyper-vs-harsh, @fig:hyper-vs-harsh, and @tbl:multiseed yields clear, nuanced evidence across the first three hypotheses:
- *High richness without homogenization:* Under hyperoptimal conditions, local richness reaches $alpha = #num(hyp_end.alpha, digits: 2)$ on `16 × 10` (#fmt-ms(ms.hyperoptimal_alpha) across `12 × 8` seeds) with $#num(hyp_end.total_pop / har_end.total_pop, digits: 1)×$ greater biomass than the harsh regime (#num(hyp_end.total_pop, digits: 0) vs. #num(har_end.total_pop, digits: 0)). Crucially, hyperoptimal dispersal does *not* collapse turnover to $beta arrow 1.0$: equilibrium turnover stabilizes at $beta = #num(hyp_end.beta, digits: 2)$ on `16 × 10` (#fmt-ms(ms.hyperoptimal_beta) on `12 × 8`) because proportional resource partitioning allows diverging stochastic variants to maintain distinct spatial niches rather than homogenizing into one clone.
- *Heterogeneous turnover confirmed:* The harsh regime maintains $#num(har_end.beta / hyp_end.beta, digits: 2)×$ higher spatial turnover ($beta = #num(har_end.beta, digits: 2)$ on `16 × 10`; #fmt-ms(ms.harsh_beta) on `12 × 8`), confirming @hyp:h2 as strong thermal and topographic gradients restrict local coexistence ($alpha = #num(har_end.alpha, digits: 2)$) to regionally adapted specialists.
- *Harsh conditions drive higher cumulative lineage turnover:* Raising `max_live_species` to `128` removes the artificial niche cap (`gamma = 128` in both `16 × 10` worlds; #fmt-ms(ms.hyperoptimal_gamma, digits: 1) vs. #fmt-ms(ms.harsh_gamma, digits: 1) on `12 × 8`). Under these unclipped conditions, the harsh regime generates more than twice as many cumulative branching events (#har_end.lineages vs. #hyp_end.lineages total lineages on `16 × 10`), refuting @hyp:h3's expectation of slower harsh-environment cladogenesis because cold fragmentation repeatedly forces peripheral isolates across divergent local optima.
- *Superlinear proteome cost eliminates generalists (`E3`):* In the deterministic anti-demon ablation (@tbl:multiseed and @fig:tradeoff-exaptation left), linear upkeep (`gamma_alloc = 1.00`) lets the bloated generalist outcompete the lean specialist (`963.5` vs. `816.6` biomass on `12 × 8`), whereas convex upkeep (`gamma_alloc = 1.75`) reverses competitive dominance (e.g. `1169.7` vs. `55.2` on `12 × 8`, and complete elimination #num(evo.anti_demon.last().god_pop, digits: 2) vs. #num(evo.anti_demon.last().specialist_pop, digits: 2) on `16 × 10`).

== Emergent Macroevolution: Great Oxidation Event and Exaptation (`E4`, `E5`)

To test whether major geochemical transitions and multi-purpose morphological co-optation emerge without scripted events (`RQ2`), we inspected the `200`-tick Archean oxygenation cascade (`E4`) and rugged highland morphology (`E5`) in detail.

#let goe_0 = evo.goe.first()
#let goe_80 = evo.goe.at(80)
#let goe_end = evo.goe.last()

#{
  show: it => [#it <tbl:goe-summary>]
  show: figure.with(
    caption: [Transition from an anoxic methane world (`t = 0`) through metabolic branching (`t = 80`) to an oxygenated, partially UV-shielded biosphere (`t = 199`, `E4`, `16 × 10`).],
  )
  show: format-table(
    none,
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 2),
    (digits: 3),
    (digits: 3),
    (digits: 0),
  )

  table(
    columns: 8,
    align: (right, right, right, right, right, right, right, right),
    table.header(
      [*Tick*],
      [*Total $"O"_2$*],
      [*Total $"CH"_4$*],
      [*Total $"O"_3$*],
      [*Mean UV*],
      [*`chm`*],
      [*Mean / Max `pht`*],
      [*Lineages*],
    ),
    [#goe_0.tick],
    [#goe_0.o2],
    [#goe_0.ch4],
    [#goe_0.o3],
    [#goe_0.mean_uv],
    [#goe_0.mean_chm],
    [#num(goe_0.mean_pht, digits: 3) / #num(goe_0.max_pht, digits: 3)],
    [#goe_0.lineages],

    [#goe_80.tick],
    [#goe_80.o2],
    [#goe_80.ch4],
    [#goe_80.o3],
    [#goe_80.mean_uv],
    [#goe_80.mean_chm],
    [#num(goe_80.mean_pht, digits: 3) / #num(goe_80.max_pht, digits: 3)],
    [#goe_80.lineages],

    [#goe_end.tick],
    [#goe_end.o2],
    [#goe_end.ch4],
    [#goe_end.o3],
    [#goe_end.mean_uv],
    [#goe_end.mean_chm],
    [#num(goe_end.mean_pht, digits: 3) / #num(goe_end.max_pht, digits: 3)],
    [#goe_end.lineages],
  )
}

#figure(
  goe-atmosphere-traits(data: evo),
  kind: image,
  caption: [Great Oxidation Event emergence (`E4`): atmospheric $"O"_2$, $"CH"_4$, $"O"_3$, and mean surface UV irradiance (a), mean `Chemotrophy` (`chm`), `AnoxygenicPhototrophy` (`aph`), `OxygenicPhototrophy` (`pht`), and `OxidativeDefense` (`def`) expression (b), and stacked guild biomass across the transition (c).],
) <fig:goe-atmosphere>

#figure(
  goe-phylogeny(data: evo),
  kind: image,
  caption: [Recorded #evo.goe_phylogeny.len()-node genealogical tree rooted at the single anaerobic `methanogen` ancestor across `200` ticks (`E4`).],
) <fig:goe-phylogeny>

#let goe_pass = snap.goe_pass
#let goe_snap80 = goe_pass.ticks.at(1)
#let goe_snap199 = goe_pass.ticks.at(2)
#let goe_wind = snap-wind-range(goe_snap199)
#let uv_drop_pct = (1.0 - float(goe_end.mean_uv) / float(goe_0.mean_uv)) * 100.0

As shown in @tbl:goe-summary, @fig:goe-atmosphere, and @fig:goe-phylogeny, oxygenic phototrophy emerges consistently across `100%` of `12 × 8` replicates (@tbl:multiseed) and unfolds in three mechanistic phases on `16 × 10`:
+ *Anoxic methanogenesis (`t = 0..60`):* Seeded solely with anaerobic methanogens (`Chemotrophy = 0.712`, `OxygenicPhototrophy = 0.0`, `AnoxygenicPhototrophy = 0.0`), populations draw hydrothermal $"H"_2$ and emit $"CH"_4$, raising atmospheric methane from #num(goe_0.ch4, digits: 1) to #num(goe_80.ch4, digits: 1) by `t = 80`.
+ *Phototrophic diversification (`t = 60..80`):* Disruptive splitting diversifies the root into #goe_80.lineages lineages by `t = 80` (#goe_end.lineages cumulative, `48` extant at `t = 199`), with `AnoxygenicPhototrophy` rising to #num(goe_80.mean_aph, digits: 3) and `OxygenicPhototrophy` pioneers initiating $"O"_2$ release (#num(goe_80.o2, digits: 2) total).
+ *Oxygenation, ozone formation, and UV drawdown (`t = 80..199`):* Net $"O"_2$ reaches #num(goe_end.o2, digits: 2), driving $"O"_3$ buildup to #num(goe_end.o3, digits: 2) and reducing mean surface UV irradiance by #num(uv_drop_pct, digits: 1)% (#num(goe_0.mean_uv, digits: 2) down to #num(goe_end.mean_uv, digits: 2) $"W m"^(-2)$). Concurrently, mean `Chemotrophy` drops to #num(goe_end.mean_chm, digits: 3), `OxidativeDefense` climbs to #num(goe_end.mean_def, digits: 3), and extant biomass partitions across `Oxygenic` (#num(goe_end.metabolism_biomass.Oxygenic, digits: 1)), `Anoxygenic` (#num(goe_end.metabolism_biomass.Anoxygenic, digits: 1)), `Methanogen` (#num(goe_end.metabolism_biomass.Methanogen, digits: 1)), and emergent `Aerobic` consumers (#num(goe_end.metabolism_biomass.Aerobic, digits: 1)).

#figure(
  goe-spatial-grid(snap: snap),
  kind: image,
  caption: [Single-pass 2D snapshots from the `16 × 10` GOE world (`E4`): (a) ocean depth and hydrothermal $"H"_2$ vents, (b) derived pressure and `WindVector` field at `t = 199`, (c) $"O"_2$ accumulation at `t = 199`, and (d) dominant metabolic niches and local richness $alpha$ at `t = 80`.],
) <fig:goe-spatial>

Spatially (@fig:goe-spatial), wind vectors (#num(goe_wind.min, digits: 2)--#num(goe_wind.max, digits: 2) $"m s"^(-1)$) advect biogenic gases away from shallow coastal vents so that by `t = 199`, extant niches segregate into #count-met(goe_snap199, "Oxygenic") oxygenic, #count-met(goe_snap199, "Anoxygenic") anoxygenic, #count-met(goe_snap199, "Aerobic") aerobic, and #count-met(goe_snap199, "Methanogen") hydrothermal refugia cells (peak $alpha = 8$).

#let ad_end = evo.anti_demon.last()
#let ex_0 = evo.exaptation.first()
#let ex_end = evo.exaptation.last()
#let ad-collapse-tick = evo.anti_demon.find(r => float(r.god_pop) < 0.01).tick
#let ex-snap199 = snap.exaptation_pass.ticks.last()
#let ex-wind = snap-wind-range(ex-snap199)

#{
  show: it => [#it <tbl:tradeoff-exaptation>]
  show: figure.with(
    caption: [Empirical results for the `16 × 10` anti-demon ablation (`E3`, `80` ticks) and rugged highland exaptation scenario (`E5`, `200` ticks).],
  )
  show: format-table(none, (digits: 2), (digits: 2), none, none, auto)

  table(
    columns: (12.5em, 1fr, 1.15fr, 1.15fr, 1.05fr, 0.9fr),
    align: (left, right, right, right, right, right),
    table.header(
      [*Experiment Metric*],
      [*Start (`t = 0`)*],
      [*End (`t = 79 / 199`)*],
      [*Extremum Observed*],
      [*Highland Share*],
      [*Lineages (Live)*],
    ),
    [Anti-Demon: lean specialist],
    [#evo.anti_demon.first().specialist_pop],
    [#ad_end.specialist_pop],
    [---],
    [---],
    [2 (2)],

    [Anti-Demon: bloated demon],
    [#evo.anti_demon.first().god_pop],
    [#ad_end.god_pop],
    [Extinct `< 0.01` (`t =` #ad-collapse-tick)],
    [---],
    [2 (1)],

    [Exaptation: Surface Exch.],
    [#ex_0.mean_srf],
    [#ex_end.mean_srf],
    [Max #num(ex_end.max_srf, digits: 3)],
    [#zi.percent(
        ex_0.highland_hetero_share * 100.0,
        digits: 1,
      ) #sym.arrow #zi.percent(
        ex_end.highland_hetero_share * 100.0,
        digits: 1,
      )],
    [#evo.exaptation_phylogeny_total (#evo.exaptation_phylogeny_live)],

    [Exaptation: Body Mass],
    [#ex_0.mean_body_mass],
    [#ex_end.mean_body_mass],
    [Min #num(ex_end.min_body_mass, digits: 3)],
    [---],
    [#evo.exaptation_phylogeny_total (#evo.exaptation_phylogeny_live)],

    [Exaptation: Defense / Glide],
    [#num(ex_0.mean_def, digits: 3) / #num(ex_0.mean_glide_factor, digits: 4)],
    [#num(ex_end.mean_def, digits: 3) / #num(ex_end.mean_glide_factor, digits: 4)],
    [Max glide #num(ex_end.max_glide_factor, digits: 6)],
    [---],
    [#evo.exaptation_phylogeny_total (#evo.exaptation_phylogeny_live)],
  )
}

#figure(
  tradeoff-and-exaptation(data: evo),
  kind: image,
  caption: [Left: convex proteome upkeep eliminates the unconstrained demon while the specialist stabilizes at #num(ad_end.specialist_pop, digits: 1) biomass (`E3`). Right: highland consumer evolution reduces minimum body mass and `StructuralDefense` while raising `SurfaceExchange` (`srf`) and passive aerodynamic glide capacity (`E5`).],
) <fig:tradeoff-exaptation>

#figure(
  exaptation-spatial-grid(snap: snap),
  kind: image,
  caption: [Spatial state of the rugged exaptation world at `t = 199` (`E5`): (a) topography and wind circulation (#num(ex-wind.min, digits: 2)--#num(ex-wind.max, digits: 2) $"m s"^(-1)$) alongside (b) consumer biomass and local richness $alpha$.],
) <fig:exaptation-spatial>

@tbl:tradeoff-exaptation, @fig:tradeoff-exaptation, and @fig:exaptation-spatial demonstrate both the power and the mechanical boundary of local selection gradients in `E5`:
- *Cold-highland insulation-to-glide exaptation:* Highland heterotroph occupancy expands from #num(ex_0.highland_hetero_share * 100.0, digits: 1)% to #num(ex_end.highland_hetero_share * 100.0, digits: 1)% (#num(ms.exaptation_highland_share.mean * 100.0, digits: 1)% #sym.plus.minus #num(ms.exaptation_highland_share.sd * 100.0, digits: 1)% across `12 × 8` seeds). Driven by highland cooling, specialized consumers elevate `SurfaceExchange` up to #num(ex_end.max_srf, digits: 3) (mean #num(ex_0.mean_srf, digits: 3) #sym.arrow #num(ex_end.mean_srf, digits: 3)), shed costly `StructuralDefense` (#num(ex_0.mean_def, digits: 3) #sym.arrow #num(ex_end.mean_def, digits: 3)), and radiate small-bodied morphs (min `LogBodyMass` dropping from #num(ex_0.min_body_mass, digits: 3) to #num(ex_end.min_body_mass, digits: 3), even while heavy lowland consumers keep the global mean near #num(ex_end.mean_body_mass, digits: 3)). The combined elevation of `SurfaceExchange` and small mass raises `max_glide_factor` to #num(ex_end.max_glide_factor, digits: 6).
- *Honest boundary to powered flight:* Meanwhile, mean `LocomotorPower` declines from #num(ex_0.mean_locomotor, digits: 3) to #num(ex_end.mean_locomotor, digits: 3). Because Lande--Fisher gradients differentiate single-cell growth rates only, traits whose payoff lies in inter-cell dispersal velocity are penalized for local maintenance overhead unless paired with foraging efficiency, yielding passive gliding rather than active flapping flight.

== Long-Horizon Deep Time and Distance-Based Phylogenetics (`E6`, `E7`)

To verify closed biogeochemistry over `5,000` ticks (`E6`) and evaluate distance-based tree reconstruction under allometric molecular-clock violation (`E7`), we ran the closed-carbon long-horizon simulation on `12 × 8` using `SpsaPerturbation` and benchmarked Neighbor-Joining (`NeighborJoining`) vs. `UPGMA` against a `32`-replicate permutation null model.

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
  caption: [Five-thousand-tick closed-biosphere run (`12 × 8`, SPSA evolution, `E6`): (a) silicate weathering regulates $T$ and $"CO"_2$ relative to open-loop heating (#num(dt-end.open_loop_temp_k, digits: 1) K), (b) $"O"_3$ and cumulative vs. extant lineage counts, (c) functional guild biomass over time, (d) mean `LogBodyMass`, `MediumAffinity`, and `EndothermyEffort` trajectories, (e) extant species richness per guild, and (f) sampled 13-trait projection showing mass vs. habitat affinity radiation.],
) <fig:deep-time>

Starting from anaerobic chemotrophs (`LogBodyMass = -13.0`), the `5,000`-tick `12 × 8` run finishes in #num(dt.elapsed_seconds, digits: 1) s (@fig:deep-time). Closed silicate weathering stabilizes planetary temperature between #num(calc.min(..dt-temps), digits: 1) K and #num(calc.max(..dt-temps), digits: 1) K (ending at #num(dt-end.mean_temp_k, digits: 1) K and $"CO"_2 =$ #num(dt-end.co2, digits: 0)), whereas an unbuffered open-loop carbonate flux reaches #num(dt-end.open_loop_co2, digits: 0) $"CO"_2$ and #num(dt-end.open_loop_temp_k, digits: 1) K. Over `5,000` ticks, #dt.total_lineages lineages arise and `6` persist to `t = 4999`. Microbial guilds (`AnaerobicChemotroph`, `AnoxygenicPhototroph`, `OxygenicPhototroph`, `MicrobialHeterotroph`) sustain occupancy across `98`--`101` of the `101` strided samples, while `AquaticMacrofauna` (`10/101`, peak biomass `0.0031`) and `TerrestrialMacrofauna` (`1/101`, peak `0.0001`) appear transiently during warm mid-run windows without long-term dominance, and `EndothermicFlier` (`0/101`) never establishes because high maintenance at large body mass favors lean microbial competitors under single-cell gradients. Using version 3 strided serialization (`stride = 20` plus one `TraceFrame::Phylogeny`) reduces trace storage from #num(dt.cbor_projected_5000_unstrided_bytes / 1048576.0, digits: 1) MB projected unstrided to #num(dt.cbor_v3_strided_bytes / 1048576.0, digits: 1) MB (#num(dt-cbor-saved, digits: 1)× reduction).

#{
  show: it => [#it <tbl:phylogeny-study>]
  show: figure.with(
    caption: [Distance-based phylogeny accuracy (`E7`) across Hellinger, VSE, and $W_2$ metrics in GOE (`48` extant tips) and Deep Time (`6` extant tips), calibrated against `32`-replicate leaf-permutation null models.],
  )
  show: format-table(
    none,
    none,
    none,
    (digits: 3),
    (digits: 3),
    (digits: 3),
    (digits: 3),
  )

  table(
    columns: 7,
    align: (left, left, left, right, right, right, right),
    table.header(
      [*Scenario (Tips)*],
      [*Metric*],
      [*Method*],
      [*Coph. $r$*],
      [*Null $r$*],
      [*Norm. RF*],
      [*Null RF*],
    ),
    ..for r in phylo.rows {
      (
        [#r.scenario],
        [#r.metric],
        [#r.clustering],
        [#r.cophenetic_r],
        [#r.null_cophenetic_r_mean],
        [#r.rf_norm_vs_genealogy],
        [#r.null_rf_norm_mean],
      )
    },
  )
}

#figure(
  distance-phylogeny(data: phylo),
  kind: image,
  caption: [True phenotypic genealogy vs. distance-inferred Hellinger Neighbor-Joining dendrogram on the `5,000`-tick biosphere (`E7`, `6` extant tips colored by guild, cophenetic $r = 0.991$).],
) <fig:distance-phylogeny>

@tbl:phylogeny-study and @fig:distance-phylogeny highlight two methodological findings:
+ *Superiority of Neighbor-Joining under variable rates:* Because allometric $M^(-1/4)$ dynamics produce unequal evolutionary rates across lineages, `NeighborJoining` achieves substantially higher cophenetic correlation against the true phenotypic cladogram than ultrametric `UPGMA` across every metric (`0.926`--`0.937` vs. `0.824`--`0.833` on GOE; `0.979`--`0.991` vs. `0.646`--`0.782` on Deep Time), far above the `32`-replicate permutation null expectation ($r approx 0$).
+ *Convergent evolution elevates Robinson--Foulds splits:* Normalized Robinson--Foulds distance between phenotypic reconstructions and true ancestor-descendant branching remains high (`0.978` on GOE vs. `0.997` null; `1.000` on Deep Time vs. `0.875`--`0.906` null). `detect_convergent_pairs` explains this discrepancy quantitatively: distantly separated lineages (for example `archean_microbe` and `archean_s14`, separated by #num(phylo.convergent_pairs_deep_time.first().patristic_ticks, digits: 0) patristic ticks) converge within Hellinger distance #num(phylo.convergent_pairs_deep_time.first().hellinger_distance, digits: 4), so distance clustering groups convergent phenotypes together even when branch lengths match accurately.

== Stage 1: Pretrained Typed Decision Models (`laya-rs`, `E8`)

Before turning to rule-free predictability RL, we evaluated whether the pretrained neural model `laya-rs` (`laya-rs2` v0.4.1, ModernBERT-large 421M encoder + decision head, `convaiinnovations/laya-typed-decisions` @src:laya-rs @src:laya) could drive ecological growth decisions natively in Rust, either directly or after RLCD fine-tuning and Random Forest distillation.

All `(cell, species)` prompts encode the compact JSON state (`species`, `temp_k`, `opt_temp_k`, `temp_diff_k`, `temp_z`, `light`, `pop`, `total_pop`, `crowd_ratio`, `growth_trait`) paired with the five-bin `QType::Score` action space (`-0.08`, `-0.02`, `0.00`, `+0.08`, `+0.20`). Offline evaluation spans `24` held-out samples, RLCD fine-tuning uses `32` samples for `3` epochs (`lr = 3e-5`, `group_size = 4`, `noise_sigma = 0.5`), distillation trains a 64-tree `smartcore` Random Forest @src:smartcore @src:breiman-random-forests-2001 on `48` teacher-labeled queries (alongside a `240`-sample oracle RF), and small-world replay tests `12` ticks (`288` decisions) on `4 × 3` with the polar `cryophile` and equatorial `thermophile` specialists in @tbl:laya-eval-species.

#{
  show: it => [#it <tbl:laya-eval-species>]
  show: figure.with(
    caption: [Specialist traits in the `4 × 3` small-world `laya-rs` benchmark (`E8`, `12` cells, initial seed `12.0` per cell per species).],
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
    [Optimal at poles (`278.75 K`, $|z|=0.16$); stressed at equator (`305 K`, $|z|=3.13$)],

    [`thermophile`],
    [303.0],
    [8.0],
    [0.30],
    [45.0],
    [Optimal at equator (`305 K`, $|z|=0.25$); stressed at poles (`278.75 K`, $|z|=3.03$)],
  )
}

Engineering integration confirmed zero Python runtime overhead via `RLAgent::load`, while fine-tuning exposed two CPU constraints: published `F16` weights (`842 MB`) required conversion to `F32` (`1.68 GB`) for `laya::Trainer`, and `3` CPU epochs over `32` records required `344.04 s` (about `3.0 GB` RSS), needing `act_loss_weight = 0.01` to tame initial auxiliary loss spikes (`5249.6` down to `43.5 -> 36.0 -> 32.4`).

#{
  show: it => [#it <tbl:laya-eval-dataset>]
  show: figure.with(
    caption: [Held-out accuracy, Expected Calibration Error (ECE) @src:guo-calibration-2017, and per-query CPU latency (`E8`, distilled RF $"MAE"_"teacher" =$ #num(eval.distilled_rf_dataset.mae_vs_teacher, digits: 2)).],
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

    [Distilled RF (48 teacher queries)],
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

#{
  show: it => [#it <tbl:laya-eval-world>]
  show: figure.with(
    caption: [Macroscopic behavior and runtime across `12` ticks (`288` decisions) on the `4 × 3` replay grid (`E8`, normalized CBOR trace `16.2 KB`).],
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

@tbl:laya-eval-dataset and @tbl:laya-eval-world corroborate the first clause of @hyp:h4 and explain why Stage 1 motivated our architectural pivot to Stage 2:
+ *Zero-shot transfer vs. CPU training cost:* Zero-shot `laya-rs` produces near-uniform ordinal probabilities (mean confidence #num(eval.baseline_dataset.mean_confidence, digits: 3)), low continuous fit ($R^2 = #num(eval.baseline_dataset.r2_vs_reference, digits: 4)$), and `ECE` $= #num(eval.baseline_dataset.ece, digits: 2)$. Three CPU RLCD steps lowered `ECE` by `24.5%` to #num(eval.finetuned_dataset.ece, digits: 2), yet even with exact-state memoization (`48` forwards, `240` hits), `12` ticks on `4 × 3` still required #num(eval.world_finetuned.wall_ms / 1000.0, digits: 1) s.
+ *Distillation works once a teacher exists, but prompts remain typed:* The distilled Random Forest matched its teacher ($"MAE"_"teacher" =$ #num(eval.distilled_rf_dataset.mae_vs_teacher, digits: 2)) in #num(eval.world_distilled_rf.wall_ms, digits: 2) ms total, while the `240`-sample oracle RF reached $R^2 = #num(eval.oracle_rf_dataset.r2_vs_reference, digits: 4)$ at #num(eval.oracle_rf_dataset.predict_us_mean, digits: 2) µs per query. However, only the reference formula recovered thermal niche separation (`516.37` `cryophile` vs. `312.27` `thermophile`), and string-formatted JSON prompts still hard-coded domain vocabulary (`temp_k`, `growth_trait`), motivating an unlabeled Stage 2 formulation.

== Stage 2: Lightweight Predictability-Reward RL on Unlabeled Traits (`E9`)

Stage 2 evaluates three pure-Rust controllers (@tbl:rl-controllers) that observe only unlabeled trait vectors $z_i in [-1, 1]^D$ and normalized abiotic features $e in bb(R)^9$ under equalized `3,150`-tick training budgets (`5` seeds, evaluated on held-out seeds `seed + 100`).

#{
  show: it => [#it <tbl:rl-controllers>]
  show: figure.with(
    caption: [Architectural comparison of the three Stage 2 non-deep-learning RL controllers evaluated in `E9` over $D$ unlabeled traits and $E = 9$ normalized abiotic features.],
  )
  show: format-table(none, auto, auto, auto)

  table(
    columns: (1.05fr, 1.55fr, 1.65fr, 1.35fr),
    align: (left, left, left, left),
    table.header(
      [*Controller*],
      [*Policy Structure*],
      [*Action / Update Rule*],
      [*Trainable Parameters*],
    ),
    [`Bilinear-NES`],
    [Linear env $e^top W_e z_i$ + symmetric/skew pair $z_i^top (W_"sym" + A - A^top) z_j$],
    [Continuous env + pair modifiers; antithetic NES over both ports],
    [$9 D + 1 + 2 D^2$ (`177` at $D = 8$; `585` at $D = 16$)],

    [`RFF-ActorCritic`],
    [$M = 64$ random cosine Fourier bases ($Omega, b$) on env and pair vectors],
    [Continuous Linear-Gaussian TD($0$) actor-critic over both ports],
    [`256` actor/critic weights (plus fixed $Omega, b$ and RLS)],

    [`TileCoded-Q`],
    [$8$ overlapping $6$-bin CMAC tilings over $4$ geometric pair invariants],
    [$5$ discrete modes (`Mutualism`, ..., `Neutral`); TD($0$) $Q$-learning on pair port],
    [$2048 times 5 = 10,240$ fixed table entries ($D$-independent)],
  )
}

#{
  show: it => [#it <tbl:rl-study>]
  show: figure.with(
    caption: [Held-out evaluation of Stage 2 RL (`E9`, `5` seeds, `mean ± SD`, equal `3,150`-tick training budget): (top) closed-loop reward ablation; (middle) unconstrained Dark Room ablation; (bottom) controller head-to-head at $D = 8$ unlabeled traits.],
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
        [Reward (`E9a`)],
        short-mode,
        [#num(r.biomass.mean, digits: 0) ± #num(r.biomass.sd, digits: 0)],
        [#r.homeostatic_survival.mean],
        [#r.predictive_info.mean],
        [#r.predictor_r2.mean],
        [---],
      )
    },
    ..for r in rl.dark_room_ablation {
      let short-mode = if r.mode == "PredictiveInformation" {
        [PredInfo + Homeo.]
      } else if r.mode == "RawPredictability" {
        [Raw Pred.]
      } else {
        [#r.mode]
      }
      (
        [Dark Room (`E9b`)],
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
  caption: [Predictability-reward RL evaluation (`E9`): (a) online episode learning curves across `3,150` ticks, (b) Dark Room ablation under the harsh regime, (c) unbiased `6 × 6` pairwise interaction matrix learned by `Bilinear-NES` without semantic labels, and (d) planted ground-truth sign and coupling recovery ($r = #num(rl.planted_recovery.pearson_r, digits: 3)$, `11/12` signs).],
) <fig:rl-predictability>

@tbl:rl-study and @fig:rl-predictability validate the Stage 2 predictions of @hyp:h4 across four held-out findings under unbiased pairwise probing:
+ *`Bilinear-NES` balances predictability, homeostasis, and speed:* At $D = 8$, `Bilinear-NES` attains the highest predictive information ($"PI" = #num(rl.algorithm_head_to_head.at(0).predictive_info.mean, digits: 3) plus.minus #num(rl.algorithm_head_to_head.at(0).predictive_info.sd, digits: 3)$), near-unity homeostatic survival (`0.981 ± 0.003`), $R^2 = 0.821$, exact sequential/parallel determinism, and #num(rl.algorithm_head_to_head.at(0).us_per_cell_call, digits: 2) µs/cell inference—maintaining `"PI" = 5.01`--`5.12` and homeostasis `0.986`--`0.989` uniformly across $D in {4, 8, 16\}$.
+ *Failure modes of on-policy RFF vs. CMAC tiling:* `RFF-ActorCritic` reaches higher RLS variance explained on its surviving trajectories ($R^2 = 0.857$), yet suffers extreme seed variance (`1756 ± 2143` biomass, `0.266` homeostasis at $D = 8$, and `62`--`133` biomass across the $D$ sweep) alongside `7.5×` slower inference (`85.65 µs/cell`) because uncoupled actor-critic steps destabilize early generations. `TileCoded-Q` (`11.99 µs/cell`, all-pairs TD update with `NeutralRlEnvAdapter`) stabilizes higher biomass (`6400 ± 2090`) and comparable Shannon evenness (`1.790` vs. `1.783`), but with lower predictive information (`3.678`) and homeostasis (`0.858`) than `Bilinear-NES` because discrete action bins coarsen continuous feedback.
+ *Dark Room ablation separates predictive information from quiescent error minimization:* Without homeostatic floors (`Dark Room`), `PredictiveInformation` sustains #num(rl.dark_room_ablation.at(2).biomass.mean, digits: 1) biomass, `0.897` homeostasis, and `"PI" = 6.410`, outperforming both `SurvivalOnly` (`1283.2` biomass, `0.878` homeostasis, `"PI" = 6.264`) and `RawPredictability` (`1210.2` biomass, `0.863` homeostasis, `"PI" = 5.894`).
+ *Structure discovery on planted and unbiased problems:* On an embedded ground-truth interaction problem (`E9`), `Bilinear-NES` recovers the true signed pairwise matrix with Pearson correlation $r = #num(rl.planted_recovery.pearson_r, digits: 3)$ and #num(rl.planted_recovery.sign_accuracy * 100.0, digits: 1)% sign accuracy (`11/12` off-diagonal pairs). In the full closed-loop ecosystem (@fig:rl-predictability (d)), probing all `30` directed off-diagonal species pairs yields a genuinely mixed mutualistic/competitive coupling matrix spanning `[-0.00619, +0.00166]` (`14/30` positive entries) rather than an all-negative artifact.

== Parallel Scaling and Gradient Estimators (`E10`)

Finally, we benchmarked sequential vs. `rayon` chunk-parallel latency (`CHUNK_SIZE = 16`) across `64 × 32`, `128 × 64`, and `256 × 128` worlds alongside CBOR trace determinism.

#{
  show: it => [#it <tbl:evo-bench>]
  show: figure.with(
    caption: [Sequential vs. `rayon` parallel release tick latency (`E10`, `CHUNK_SIZE = 16`) across grid sizes and FD vs. SPSA estimators (all runs verified byte-identical CBOR).],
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
  caption: [Parallel speedup (`CHUNK_SIZE = 16`) across grid scales and microevolution modes (`E10`, a), alongside Gaussian fitness tracking under 26-evaluation `CentralFiniteDiff` vs. 2-evaluation `SpsaPerturbation` at $D = 29$ (`E1`, b).],
) <fig:scaling-gradients>

#let bench-abi-64 = evo.benchmarks.at(0)
#let bench-fd-64 = evo.benchmarks.at(1)
#let bench-spsa-64 = evo.benchmarks.at(2)
#let bench-fd-128 = evo.benchmarks.at(4)
#let bench-abi-256 = evo.benchmarks.at(5)
#let bench-spsa-256 = evo.benchmarks.at(6)

@tbl:evo-bench and @fig:scaling-gradients confirm that chunk-parallel decomposition scales smoothly with `rayon` (#num(bench-abi-64.speedup, digits: 2)× abiotic and #num(bench-fd-64.speedup, digits: 2)× FD on `64 × 32`; #num(bench-fd-128.speedup, digits: 2)× FD on `128 × 64`; #num(bench-spsa-256.speedup, digits: 2)× SPSA on `256 × 128` with `32,768` cells) while preserving byte-identical CBOR output between sequential and parallel runs. Replacing 26-probe `CentralFiniteDiff` with single-pair `SpsaPerturbation` cuts sequential `64 × 32` tick latency by #num(bench-fd-64.seq_ms_per_tick / bench-spsa-64.seq_ms_per_tick, digits: 2)× (#num(bench-fd-64.seq_ms_per_tick, digits: 2) ms to #num(bench-spsa-64.seq_ms_per_tick, digits: 2) ms per tick), making multi-thousand-tick macroevolution practical on commodity CPU hardware.
