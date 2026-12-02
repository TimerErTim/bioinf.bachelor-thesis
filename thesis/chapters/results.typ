#import "../figures/hyperoptimal_vs_harsh.typ": hyperoptimal-vs-harsh
#import "../figures/goe_atmosphere_traits.typ": goe-atmosphere-traits
#import "../figures/goe_phylogeny.typ": goe-phylogeny
#import "../figures/goe_spatial_grid.typ": goe-spatial-grid
#import "../figures/tradeoff_and_exaptation.typ": tradeoff-and-exaptation
#import "../figures/exaptation_spatial_grid.typ": exaptation-spatial-grid

= Results

#let eval = json("../../experiments/laya_eval/summary_report.json")
#let evo = json("../../experiments/evolution_eval/summary.json")
#let snap = json("../../experiments/evolution_eval/single_pass_snapshots.json")
#let round-n(v, digits: 4) = calc.round(v, digits: digits)

== Evolutionary Framework Evaluation

To test whether the refactored simulation produces realistic ecological patterns, atmospheric feedbacks, and adaptive divergence without hardcoding species labels, we ran five repeatable scenarios through `crates/pbma-sim/examples/eval_evolution.rs` (`experiments/evolution_eval/summary.json`).

=== Biodiversity Under Hyperoptimal vs. Harsh Conditions (Hypotheses H1--H3)

In a `16 × 10` grid (`150` ticks), four identical starting lineages were placed in either a uniform, gentle *hyperoptimal* world (`292 K`, flat lowland, uniform light, abundant carbon and hydrogen) or a *harsh heterogeneous* world (`308 K` equator to `250 K` poles, alpine ridges, deep oceans, and regional starting quadrants).

#let hyp_end = evo.hyperoptimal.last()
#let har_end = evo.harsh.last()

#figure(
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
    [#round-n(hyp_end.total_pop, digits: 1)],
    [#round-n(hyp_end.alpha, digits: 2)],
    [#hyp_end.gamma],
    [#round-n(hyp_end.beta, digits: 2)],
    [#round-n(hyp_end.shannon, digits: 3)],
    [#hyp_end.lineages],

    [Harsh heterogeneous],
    [#round-n(har_end.total_pop, digits: 1)],
    [#round-n(har_end.alpha, digits: 2)],
    [#har_end.gamma],
    [#round-n(har_end.beta, digits: 2)],
    [#round-n(har_end.shannon, digits: 3)],
    [#har_end.lineages],
  ),
  caption: [Comparison of final biomass, Whittaker diversity components ($alpha$, $beta$, $gamma$) @src:whittaker-alpha-beta-diversity, Shannon evenness $H'$ @src-shannon-1948, and cumulative lineage splits after 149 ticks.],
) <tbl:hyper-vs-harsh>

#figure(
  hyperoptimal-vs-harsh(data: evo),
  kind: image,
  caption: [Spatial turnover ($beta$) and local richness ($alpha$) alongside total biomass across `150` ticks in the hyperoptimal and harsh scenarios.],
) <fig:hyper-vs-harsh>

@tbl:hyper-vs-harsh and @fig:hyper-vs-harsh partially confirm the biodiversity expectations while revealing an informative boundary:
- *H1 confirmed:* Under uniform hyperoptimal conditions, dispersal blends communities until nearly every live species inhabits every cell ($alpha = #round-n(hyp_end.alpha, digits: 2)$, $beta = #round-n(hyp_end.beta, digits: 2)$), alongside about 7× higher total biomass (#round-n(hyp_end.total_pop / 1000.0, digits: 1)k vs. #round-n(har_end.total_pop / 1000.0, digits: 1)k).
- *H2 partially supported:* The harsh world preserves clear regional differentiation through early and mid stages ($beta = 4.38$ at tick 30, $2.12$ at tick 60) and ends with higher turnover ($beta = #round-n(har_end.beta, digits: 2)$ vs. #round-n(hyp_end.beta, digits: 2)). However, continuous migration across a relatively small `16 × 10` grid allows trace populations to reach neighboring habitats, keeping late-stage $beta$ modest (#round-n(har_end.beta, digits: 2)).
- *H3 bounded by niche packing:* Both worlds saturate at `gamma = 40` (the raised `max_live_species` limit for this test), with the harsh world actually producing slightly more branching attempts (`42` vs. `40` lineages) because climate gradients trigger repeated local splits.

=== Emergent Great Oxidation Event (Methanogens to Cyanobacteria)

To test whether oxygenic photosynthesis and planetary oxygenation emerge without pre-seeding phototrophs, a `16 × 10` anoxic Archean grid (`O2 = 0.0`, `O3 = 0.0`, `CH4 = 496.8` total, hydrothermal `H2`/`CO2` vents, and solar insolation) was seeded *exclusively* with anaerobic methanogens (`methanogenesis_effort = 0.75`, `oxygenic_phototrophy = 0.0`, `anoxygenic_phototrophy = 0.0`, `oxidative_defense = 0.05`) and run for `200` ticks.

#let goe_0 = evo.goe.first()
#let goe_80 = evo.goe.at(80)
#let goe_end = evo.goe.last()

#figure(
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
    [#round-n(goe_0.o2, digits: 2)],
    [#round-n(goe_0.ch4, digits: 1)],
    [#round-n(goe_0.o3, digits: 2)],
    [#round-n(goe_0.mean_uv, digits: 2)],
    [#round-n(goe_0.mean_mth, digits: 3)],
    [#round-n(goe_0.mean_oph, digits: 3) / #round-n(goe_0.max_oph, digits: 3)],
    [#goe_0.lineages],

    [#goe_80.tick],
    [#round-n(goe_80.o2, digits: 2)],
    [#round-n(goe_80.ch4, digits: 1)],
    [#round-n(goe_80.o3, digits: 2)],
    [#round-n(goe_80.mean_uv, digits: 2)],
    [#round-n(goe_80.mean_mth, digits: 3)],
    [#round-n(goe_80.mean_oph, digits: 3) / #round-n(goe_80.max_oph, digits: 3)],
    [#goe_80.lineages],

    [#goe_end.tick],
    [#round-n(goe_end.o2, digits: 2)],
    [#round-n(goe_end.ch4, digits: 1)],
    [#round-n(goe_end.o3, digits: 2)],
    [#round-n(goe_end.mean_uv, digits: 2)],
    [#round-n(goe_end.mean_mth, digits: 3)],
    [#round-n(goe_end.mean_oph, digits: 3) / #round-n(goe_end.max_oph, digits: 3)],
    [#goe_end.lineages],
  ),
  caption: [Transition from an anoxic methane world (`t = 0`) through evolutionary branching (`t = 80`) to an oxygenated, UV-shielded world (`t = 199`).],
) <tbl:goe-summary>

#figure(
  goe-atmosphere-traits(data: evo),
  kind: image,
  caption: [Great Oxidation Event emergence: atmospheric composition (`O2`, `CH4`, `O3`, and surface UV on the left) coupled to evolving metabolic traits (right).],
) <fig:goe-atmosphere>

#figure(
  goe-phylogeny(data: evo),
  kind: image,
  caption: [Complete 25-node `PhylogeneticTree` generated from the single anaerobic `methanogen` root across 200 ticks.],
) <fig:goe-phylogeny>

As shown in @tbl:goe-summary, @fig:goe-atmosphere, and @fig:goe-phylogeny, the simulation reproduces a clear evolutionary transition in three phases:
+ *Anoxic buildup (`t = 0..60`):* Methanogens consume hydrothermal `H2`, driving total `CH4` from #round-n(goe_0.ch4, digits: 1) up to #round-n(goe_80.ch4, digits: 1) by tick 80 while surface UV remains harsh ($~22.9 "W m"^(-2)$).
+ *Divergence and water-splitting discovery (`t = 62..80`):* Trait jumps and selection along sunlit shallow shelves split `methanogen` into `25` phylogenetic branches. Lineages reaching `oxygenic_phototrophy` up to #round-n(goe_end.max_oph, digits: 3) (mean = #round-n(goe_end.mean_oph, digits: 3)) co-evolve `oxidative_defense` (#round-n(goe_end.mean_oxd, digits: 3)) to survive self-produced ROS.
+ *Oxygenation, ozone shielding, and aerobic radiation (`t = 80..199`):* Free `O2` climbs from `0.00` to #round-n(goe_end.o2, digits: 2), triggering ozone accumulation (`O3 =` #round-n(goe_end.o3, digits: 2)), cutting surface UV roughly ninefold (#round-n(goe_0.mean_uv, digits: 2) down to #round-n(goe_end.mean_uv, digits: 2)), oxidizing excess `CH4` down to #round-n(goe_end.ch4, digits: 1), collapsing obligate methanogenesis (mean = #round-n(goe_end.mean_mth, digits: 3)), and opening an aerobic heterotroph niche (`mean_aer =` #round-n(goe_end.mean_aer, digits: 3)).

==== Single-Pass 2D Spatial Analysis (Terrain, Wind, Gases, and Niches)

Global totals show when the oxygen transition happens, while inspecting a single `16 × 10` simulation pass in space reveals *where* pressure gradients, wind vectors, gas plumes, and diverging lineages interact across cells (@fig:goe-spatial).

#figure(
  goe-spatial-grid(snap: snap),
  kind: image,
  caption: [Single-pass 2D spatial snapshots from the GOE simulation (`16 × 10` grid): (a) ocean depth and hydrothermal `H2` vents, (b) derived ambient pressure and `WindVector` circulation at `t = 199`, (c) biogenic `O2` distribution at `t = 199`, and (d) coexisting metabolic niches and per-cell species richness $alpha$ during the `t = 80` transition.],
) <fig:goe-spatial>

During the `t = 80` transition (@fig:goe-spatial (d)), anaerobic methanogens still dominate `140` ocean cells (`alpha = 1..3`), whereas shallow sunlit cells host `17` oxygenic pioneer patches (`alpha` up to `7`) and the first `3` aerobic heterotroph pockets. Once `O2` spreads by diffusion and Coriolis-curved `WindVector` circulation ($7.6$ to $49.5 "m s"^(-1)$, @fig:goe-spatial (b)--(c)), methanogens are pushed out as dominant species (`0` cells by `t = 199`), leaving `86` oxygenic and `74` aerobic-dominated cells across the world.

=== Preventing the "God Species" and Prehistoric Exaptation ("Dinosaur to Bird" Test)

Next, we tested both constraints against unconstrained generalists and whether morphological exaptation (insulation co-opted toward gliding) appears on rugged terrain (`prehistoric_exaptation_world`, `16 × 10`, `200` ticks).

#let ad_end = evo.anti_demon.last()
#let ex_0 = evo.exaptation.first()
#let ex_end = evo.exaptation.last()

#figure(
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
    [#round-n(evo.anti_demon.first().specialist_pop, digits: 1)],
    [#round-n(ad_end.specialist_pop, digits: 2)],
    [---],
    [---],
    [2 (no split)],

    [Anti-Demon: bloated god species],
    [#round-n(evo.anti_demon.first().god_pop, digits: 1)],
    [#round-n(ad_end.god_pop, digits: 2)],
    [Collapsed (`< 0.01` at `t = 3`)],
    [---],
    [2 (no split)],

    [Exaptation: integument area],
    [#round-n(ex_0.mean_integument, digits: 3)],
    [#round-n(ex_end.mean_integument, digits: 3)],
    [Max #round-n(ex_end.max_integument, digits: 3)],
    [#round-n(ex_0.highland_hetero_share * 100.0, digits: 1)% $arrow.r$ #round-n(ex_end.highland_hetero_share * 100.0, digits: 1)%],
    [#evo.exaptation_phylogeny_total],

    [Exaptation: body mass],
    [#round-n(ex_0.mean_body_mass, digits: 3)],
    [#round-n(ex_end.mean_body_mass, digits: 3)],
    [Min #round-n(ex_end.min_body_mass, digits: 3)],
    [---],
    [#evo.exaptation_phylogeny_total],

    [Exaptation: armor / glide],
    [#round-n(ex_0.mean_armor, digits: 3) / #round-n(ex_0.mean_glide_factor, digits: 3)],
    [#round-n(ex_end.mean_armor, digits: 3) / #round-n(ex_end.mean_glide_factor, digits: 3)],
    [Max glide #round-n(ex_end.max_glide_factor, digits: 3)],
    [---],
    [#evo.exaptation_phylogeny_total],
  ),
  caption: [Empirical results for the Darwinian Demon elimination test (`80` ticks) and the prehistoric rugged-terrain exaptation run (`200` ticks).],
) <tbl:tradeoff-exaptation>

#figure(
  tradeoff-and-exaptation(data: evo),
  kind: image,
  caption: [Left: convex proteome upkeep eliminates the bloated generalist while the lean specialist stabilizes around #round-n(ad_end.specialist_pop, digits: 1). Right: prehistoric consumer evolution shows body shrinkage, armor loss, rising integument cover, and higher glide factors.],
) <fig:tradeoff-exaptation>

#figure(
  exaptation-spatial-grid(snap: snap),
  kind: image,
  caption: [Single-pass 2D spatial layout of the prehistoric rugged world at `t = 199`: (a) elevation ridges and wind circulation field ($17.1$--$49.5 "m s"^(-1)$) alongside (b) mean consumer aerodynamic glide factor and local richness $alpha$.],
) <fig:exaptation-spatial>

@tbl:tradeoff-exaptation and @fig:tradeoff-exaptation show an important distinction between what the current setup *can* and *cannot* evolve spontaneously:
- *God species eliminated:* Because proteome upkeep grows faster than linearly ($gamma = 1.75$), the bloated god species goes extinct almost immediately (#round-n(ad_end.god_pop, digits: 2)), while the lean specialist reaches a stable equilibrium (#round-n(ad_end.specialist_pop, digits: 2)) supported by recycled carbon.
- *Passive insulation-to-glide exaptation observed:* Starting from unfeathered, medium-to-heavy consumers (mean mass = #round-n(ex_0.mean_body_mass, digits: 3), `integument_area =` #round-n(ex_0.mean_integument, digits: 3), `armor =` #round-n(ex_0.mean_armor, digits: 3)), cold highlands and allometric generation scaling ($M^(-0.25)$) drive body miniaturization (mean = #round-n(ex_end.mean_body_mass, digits: 3)), complete armor shedding (#round-n(ex_end.mean_armor, digits: 3)), and higher `integument_area` (mean = #round-n(ex_end.mean_integument, digits: 3), max = #round-n(ex_end.max_integument, digits: 3)), raising the mean aerodynamic glide factor from `0.000` to #round-n(ex_end.mean_glide_factor, digits: 3) (max = #round-n(ex_end.max_glide_factor, digits: 3)) alongside a highland occupancy rise (#round-n(ex_0.highland_hetero_share * 100.0, digits: 1)% to #round-n(ex_end.highland_hetero_share * 100.0, digits: 1)%).
- *Honest gap to powered flight:* Mean `locomotor_power` actually declined from #round-n(ex_0.mean_locomotor, digits: 3) to #round-n(ex_end.mean_locomotor, digits: 3). In `pbma-core`, local selection gradients only probe `EnvironmentInteraction::evaluate_fitness` within a single cell, so traits whose main benefit lies in spatial dispersal across cells (`MigrationPolicy`) do not receive direct upward gradient pressure unless they also increase local foraging or thermal survival. Passive gliding emerged through exaptation, whereas truly active powered flight still requires cross-cell fitness feedback.

=== Runtime Performance and Bit-Identical Parallelism

#figure(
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
        [#round-n(b.seq_ms_per_tick, digits: 2)],
        [#round-n(b.par_ms_per_tick, digits: 2)],
        [#round-n(b.speedup, digits: 2)×],
        if b.bit_identical_cbor [Yes] else [No],
      )
    },
  ),
  caption: [Sequential versus `rayon` parallel tick latency in release mode and verified byte-identical CBOR output.],
) <tbl:evo-bench>

@tbl:evo-bench highlights the role of chunk tiling (`64 × 64` chunks): on a single-chunk `64 × 32` world (`2,048` cells) with full finite-difference evolution enabled, thread-pool overhead slightly outweighs parallelism (#round-n(evo.benchmarks.at(0).speedup, digits: 2)×). On a multi-chunk `256 × 128` grid (`32,768` cells across eight chunks), `rayon` delivers a #round-n(evo.benchmarks.at(1).speedup, digits: 2)× speedup while generating bit-identical CBOR trace files.

== Prior Benchmark: Feasibility of `laya-rs` Integration (RQ1 & RQ3)

Before committing to the purely mechanistic evolutionary core above, we tested whether the open-source typed decision model `laya-rs` @src-laya-rs (`laya-rs2` v0.4.1, ModernBERT-large 421M encoder + 2-layer decision head, `convaiinnovations/laya-typed-decisions` @src-laya) could drive per-cell `PopulationBehavior` decisions directly on an 8-core CPU host (Ryzen 7 2700X, no discrete GPU):

+ *Zero-shot baseline:* direct inference of the pretrained general-purpose
  checkpoint on a 24-sample held-out ecological evaluation set and in a minimal
  `4 × 3` planetary world (`12` ticks).
+ *RLCD fine-tuning:* on-host reinforcement learning for calibrated decisions
  (`laya::Trainer`) over `32` domain samples for `3` epochs (`lr = 3e-5`,
  `group_size = 4`, `noise_sigma = 0.5`).
+ *Post-finetuning re-evaluation:* repeating both held-out and `4 × 3` world
  evaluations with the fine-tuned checkpoint.
+ *Classical ML distillation:* training a 64-tree `smartcore` @src-smartcore
  `RandomForestRegressor` @src-breiman-random-forests-2001 (max depth `10`,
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
equator). Every run streams a normalized CBOR trace @src-cbor-rfc8949 alongside
`EcologicalMetricsRecorder` telemetry via `MultiRecorder`.

#figure(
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
  ),
  caption: [Traits and spatial thermal-niche alignment of the two specialist lineages evaluated in the `4 × 3` small-world scenario (`12` cells, initial seed `12.0` per cell per species).],
) <tbl:laya-eval-species>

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

== Predictive Accuracy, Calibration, and Latency

#figure(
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
    [#round-n(eval.baseline_dataset.mae_vs_reference)],
    [#round-n(eval.baseline_dataset.r2_vs_reference)],
    [#round-n(eval.baseline_dataset.class_accuracy, digits: 3)],
    [#round-n(eval.baseline_dataset.ece)],
    [#round-n(eval.baseline_dataset.forward_ms_mean, digits: 1) ms],

    [Fine-tuned Laya (RLCD, 3 steps)],
    [#round-n(eval.finetuned_dataset.mae_vs_reference)],
    [#round-n(eval.finetuned_dataset.r2_vs_reference)],
    [#round-n(eval.finetuned_dataset.class_accuracy, digits: 3)],
    [#round-n(eval.finetuned_dataset.ece)],
    [#round-n(eval.finetuned_dataset.forward_ms_mean, digits: 1) ms],

    [Distilled RF (from Laya teacher)],
    [#round-n(eval.distilled_rf_dataset.mae_vs_reference)],
    [#round-n(eval.distilled_rf_dataset.r2_vs_reference)],
    [---],
    [---],
    [#round-n(eval.distilled_rf_dataset.predict_us_mean, digits: 2) µs],

    [Oracle RF (240 eco samples)],
    [#round-n(eval.oracle_rf_dataset.mae_vs_reference)],
    [#round-n(eval.oracle_rf_dataset.r2_vs_reference)],
    [---],
    [---],
    [#round-n(eval.oracle_rf_dataset.predict_us_mean, digits: 2) µs],
  ),
  caption: [Held-out ecological decision accuracy, Expected Calibration Error (ECE) @src-guo-calibration-2017, and per-query CPU latency across the baseline Laya model, RLCD-finetuned Laya model, teacher-distilled Random Forest (`MAE_teacher =` #round-n(eval.distilled_rf_dataset.mae_vs_teacher)), and oracle Random Forest.],
) <tbl:laya-eval-dataset>

@tbl:laya-eval-dataset demonstrates two complementary results for RQ1 and RQ3:

+ *Zero-shot transfer vs calibration:* Out-of-the-box `laya-typed-decisions`
  exhibits near-zero continuous variance explanation ($R^2 = #round-n(eval.baseline_dataset.r2_vs_reference)$)
  and miscalibrated confidence (`ECE =` #round-n(eval.baseline_dataset.ece) @src-guo-calibration-2017).
  Three CPU RLCD steps noticeably improved probability calibration (`ECE` dropped
  by `24.5%` to #round-n(eval.finetuned_dataset.ece)), but full convergence of
  a 421M-parameter ModernBERT backbone on continuous ecological fitness curves
  requires GPU-scale training budgets rather than a handful of CPU steps.
+ *Distillation fidelity and runtime feasibility:* Even with only 48 teacher
  samples, the `smartcore` Random Forest @src-breiman-random-forests-2001 @src-smartcore
  reproduced the fine-tuned Laya teacher with
  `MAE_teacher =` #round-n(eval.distilled_rf_dataset.mae_vs_teacher) while
  reducing per-query CPU latency by over six orders of magnitude—from
  #round-n(eval.finetuned_dataset.forward_ms_mean, digits: 1) ms down to
  #round-n(eval.distilled_rf_dataset.predict_us_mean, digits: 2) µs. Furthermore,
  the `240`-sample oracle Random Forest achieved
  $R^2 = #round-n(eval.oracle_rf_dataset.r2_vs_reference)$ at
  #round-n(eval.oracle_rf_dataset.predict_us_mean, digits: 2) µs per decision,
  confirming that tree ensembles possess ample capacity to serve as the
  runtime execution layer once an upstream neural teacher is adequately trained.

== Small-World Replay Comparison (`4 × 3`, 12 Ticks)

#figure(
  table(
    columns: 6,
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
    [#round-n(eval.world_baseline.wall_ms / 1000.0, digits: 2) s],
    [#round-n(eval.world_baseline.final_total_pop, digits: 2)],
    [#round-n(eval.world_baseline.final_species.at(0).at(1), digits: 2)],
    [#round-n(eval.world_baseline.final_species.at(1).at(1), digits: 2)],
    [#round-n(eval.world_baseline.final_shannon)],

    [Fine-tuned Laya (48 fwd, 240 cached)],
    [#round-n(eval.world_finetuned.wall_ms / 1000.0, digits: 2) s],
    [#round-n(eval.world_finetuned.final_total_pop, digits: 2)],
    [#round-n(eval.world_finetuned.final_species.at(0).at(1), digits: 2)],
    [#round-n(eval.world_finetuned.final_species.at(1).at(1), digits: 2)],
    [#round-n(eval.world_finetuned.final_shannon)],

    [Distilled Random Forest],
    [#round-n(eval.world_distilled_rf.wall_ms, digits: 2) ms],
    [#round-n(eval.world_distilled_rf.final_total_pop, digits: 2)],
    [#round-n(eval.world_distilled_rf.final_species.at(0).at(1), digits: 2)],
    [#round-n(eval.world_distilled_rf.final_species.at(1).at(1), digits: 2)],
    [#round-n(eval.world_distilled_rf.final_shannon)],

    [Reference formula policy],
    [#round-n(eval.world_reference_formula.wall_ms, digits: 2) ms],
    [#round-n(eval.world_reference_formula.final_total_pop, digits: 2)],
    [#round-n(
      eval.world_reference_formula.final_species.at(0).at(1),
      digits: 2,
    )],
    [#round-n(
      eval.world_reference_formula.final_species.at(1).at(1),
      digits: 2,
    )],
    [#round-n(eval.world_reference_formula.final_shannon)],
  ),
  caption: [Macroscopic dynamics and wall-clock runtimes in the `4 × 3` small-world replay (`12` ticks, `288` total cell-species decisions). Each run streamed a `16.2 KB` normalized CBOR trace @src-cbor-rfc8949 for inspection in `pbma-gui` alongside Shannon diversity $H'$ @src-shannon-1948.],
) <tbl:laya-eval-world>

As summarized in @tbl:laya-eval-world, direct `laya-rs` execution—even on a
`12`-cell grid with exact-state memoization (`48` uncached forwards, `240` cache
hits)—required `~139 s` for `12` ticks, confirming that direct neural inference
in the tick loop is unsuitable for large grids (where $10^6$ cells would take
weeks per tick on CPU). By contrast, distilling the policy into a Random Forest
cut the entire `12`-tick run to #round-n(eval.world_distilled_rf.wall_ms, digits: 2) ms
(`~39,800×` faster) while faithfully preserving the teacher's global population
and species balance (#round-n(eval.world_distilled_rf.final_total_pop, digits: 2) vs
#round-n(eval.world_finetuned.final_total_pop, digits: 2)). In contrast to the
analytic `FormulaBehavior`—which expanded `cryophile` across the eight cooler
polar cells (`516.37`) relative to equatorial `thermophile` (`312.27`), shifting
Shannon diversity @src-shannon-1948 from $ln 2 approx 0.6931$ down to `0.6625`
(and Gini--Simpson diversity @src-simpson-1949 from `0.5000` to `0.4697`)—the
under-trained Laya policies left both species nearly symmetric ($H' approx 0.693$,
$D_"GS" approx 0.500$), underscoring the necessity of GPU-scale domain
fine-tuning before distillation.
