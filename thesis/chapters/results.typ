= Results

#let eval = json("../../experiments/laya_eval/summary_report.json")
#let round-n(v, digits: 4) = calc.round(v, digits: digits)

== Feasibility of `laya-rs` Integration (RQ1 & RQ3)

To evaluate the practical feasibility of coupling `laya-rs` @src-laya-rs
(`laya-rs2` v0.4.1, ModernBERT-large 421M encoder + 2-layer decision head)
directly to the `pbma-core` kernel, we implemented a four-stage experimental
pipeline (`pbma-laya::eval_pipeline`) against the `convaiinnovations/laya-typed-decisions`
checkpoint @src-laya on an 8-core CPU host (Ryzen 7 2700X, no discrete GPU):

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
  caption: [Held-out ecological decision accuracy, Expected Calibration Error (ECE) @src-guo-calibration-2017, and per-query CPU latency across the baseline Laya model, RLCD-finetuned Laya model, teacher-distilled Random Forest (`MAE_teacher = #round-n(eval.distilled_rf_dataset.mae_vs_teacher)`), and oracle Random Forest.],
) <tbl:laya-eval-dataset>

@tbl:laya-eval-dataset demonstrates two complementary results for RQ1 and RQ3:

+ *Zero-shot transfer vs calibration:* Out-of-the-box `laya-typed-decisions`
  exhibits near-zero continuous variance explanation ($R^2 = #round-n(eval.baseline_dataset.r2_vs_reference)$)
  and miscalibrated confidence (`ECE = #round-n(eval.baseline_dataset.ece)` @src-guo-calibration-2017).
  Three CPU RLCD steps noticeably improved probability calibration (`ECE` dropped
  by `24.5%` to `#round-n(eval.finetuned_dataset.ece)`), but full convergence of
  a 421M-parameter ModernBERT backbone on continuous ecological fitness curves
  requires GPU-scale training budgets rather than a handful of CPU steps.
+ *Distillation fidelity and runtime feasibility:* Even with only 48 teacher
  samples, the `smartcore` Random Forest @src-breiman-random-forests-2001 @src-smartcore
  reproduced the fine-tuned Laya teacher with
  `MAE_teacher = #round-n(eval.distilled_rf_dataset.mae_vs_teacher)` while
  reducing per-query CPU latency by over six orders of magnitude—from
  `#round-n(eval.finetuned_dataset.forward_ms_mean, digits: 1) ms` down to
  `#round-n(eval.distilled_rf_dataset.predict_us_mean, digits: 2) µs`. Furthermore,
  the `240`-sample oracle Random Forest achieved
  $R^2 = #round-n(eval.oracle_rf_dataset.r2_vs_reference)$ at
  `#round-n(eval.oracle_rf_dataset.predict_us_mean, digits: 2) µs` per decision,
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

    [Reference `FormulaBehavior`],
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
in the tick loop is unsuitable for large grids (where `10^6` cells would take
weeks per tick on CPU). By contrast, distilling the policy into a Random Forest
cut the entire `12`-tick run to `#round-n(eval.world_distilled_rf.wall_ms, digits: 2) ms`
(`~39,800×` faster) while faithfully preserving the teacher's global population
and species balance (`#round-n(eval.world_distilled_rf.final_total_pop, digits: 2)` vs
`#round-n(eval.world_finetuned.final_total_pop, digits: 2)`). In contrast to the
analytic `FormulaBehavior`—which expanded `cryophile` across the eight cooler
polar cells (`516.37`) relative to equatorial `thermophile` (`312.27`), shifting
Shannon diversity @src-shannon-1948 from $ln 2 approx 0.6931$ down to `0.6625`
(and Gini--Simpson diversity @src-simpson-1949 from `0.5000` to `0.4697`)—the
under-trained Laya policies left both species nearly symmetric ($H' approx 0.693$,
$D_"GS" approx 0.500$), underscoring the necessity of GPU-scale domain
fine-tuning before distillation.
