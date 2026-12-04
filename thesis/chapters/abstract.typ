#let evo = json("../../experiments/evolution_eval/summary.json")
#let eval = json("../../experiments/laya_eval/summary_report.json")
#let dt = json("../../experiments/evolution_eval/deep_time_summary.json")
#let ana = json("../../experiments/methods_eval/analytical_validation.json")
#let rl = json("../../experiments/methods_eval/rl_study.json")

#let hyp = evo.hyperoptimal.last()
#let har = evo.harsh.last()
#let ms = evo.multiseed
#let bench-fd = evo.benchmarks.at(4)
#let b-nes = rl.algorithm_head_to_head.at(0)
#let dt-cbor-saved = (
  float(dt.cbor_projected_5000_unstrided_bytes)
    / float(dt.cbor_v3_strided_bytes)
)

Simulating planetary ecosystems over evolutionary timescales faces a fundamental scaling conflict: individual-based models break down at millions of organisms, whereas simple differential equations ignore spatial structure, local adaptation, and organism--environment feedback loops.

This thesis designs, implements, and evaluates a deterministic, chunk-parallel Population-Based Multi-Agent (`PBMA`) simulation framework in Rust. The kernel enforces closed-loop planetary physics (mass-conserving 8-neighbor diffusion verified at $R^2 = #calc.round(ana.diffusion_r2, digits: 7)$, normalized pressure-gradient wind advection, gravity-scaled `H2` escape, Clausius--Clapeyron `H2O` caps, silicate-weathering $"CO"_2$ balance, Chapman ozone photochemistry, and Beer--Lambert UV shielding) alongside universal trait evolution over 13 biophysical traits, MTE allometric scaling, Gaussian-mixture gene flow, `CentralFiniteDiff` and `SpsaPerturbation` Lande--Fisher gradients, and bifurcating distance-based phylogenetics.

A Stage 1 evaluation of the pretrained typed decision model `laya-rs` revealed uncalibrated zero-shot predictions ($R^2 = #calc.round(eval.baseline_dataset.r2_vs_reference, digits: 4)$) and #calc.round(eval.baseline_dataset.forward_ms_mean / 1000.0, digits: 1) s CPU latency per query, motivating Stage 2 mechanistic MTE evolution and lightweight non-deep-learning predictability RL. Across ten `12 × 8` random seeds, hyperoptimal worlds drive #calc.round(ms.hyperoptimal_biomass.mean / ms.harsh_biomass.mean, digits: 1)× higher biomass while harsh landscapes maintain #calc.round(ms.harsh_beta.mean / ms.hyperoptimal_beta.mean, digits: 2)× higher spatial turnover ($beta$), convex proteome costs (`gamma_alloc = 1.75`) suppress bloated generalists, anaerobic methanogens trigger a Great Oxidation Event in 100% of runs, and cold rugged highlands select for passive insulation-to-glide exaptation (`max_glide = 0.000105`, while declining `LocomotorPower` marks the boundary of single-cell gradients). Over 5,000 ticks, silicate weathering bounds climate cleanly (#calc.round(dt-cbor-saved, digits: 1)× trace compression; Neighbor-Joining cophenetic $r = #calc.round(dt.nj_cophenetic, digits: 3)$), while `rayon` delivers #calc.round(bench-fd.speedup, digits: 2)× byte-identical speedup on `128 × 64`. Finally, `Bilinear-NES` trained with homeostatically regularized predictive-information rewards over unlabeled traits reaches $"PI" = #calc.round(b-nes.predictive_info.mean, digits: 2)$ ($R^2 = #calc.round(b-nes.predictor_r2.mean, digits: 3)$) at #calc.round(b-nes.us_per_cell_call, digits: 2) µs per call, establishing a scalable foundation for rule-free multi-agent evolution.
