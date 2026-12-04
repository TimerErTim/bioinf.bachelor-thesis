#import "../deps.typ": *

#let evo = json("../../experiments/evolution_eval/summary.json")
#let eval = json("../../experiments/laya_eval/summary_report.json")
#let dt = json("../../experiments/evolution_eval/deep_time_summary.json")
#let ana = json("../../experiments/methods_eval/analytical_validation.json")
#let rl = json("../../experiments/methods_eval/rl_study.json")

#let hyp = evo.hyperoptimal.last()
#let har = evo.harsh.last()
#let goe0 = evo.goe.first()
#let goe-end = evo.goe.last()
#let ex0 = evo.exaptation.first()
#let ex-end = evo.exaptation.last()
#let ms = evo.multiseed
#let bench-fd = evo.benchmarks.at(4)
#let bench-spsa = evo.benchmarks.at(6)
#let b-nes = rl.algorithm_head_to_head.at(0)
#let dt-temps = dt.rows.map(r => float(r.mean_temp_k))
#let dt-cbor-saved = (
  float(dt.cbor_projected_5000_unstrided_bytes)
    / float(dt.cbor_v3_strided_bytes)
)

= Conclusion

This thesis designed, implemented, and empirically evaluated a deterministic, chunk-parallel Population-Based Multi-Agent (`PBMA`) framework in Rust capable of simulating coupled planetary biogeochemistry, macroevolutionary diversification, distance-based phylogenetics, and lightweight predictability-reward reinforcement learning without hardcoded taxonomic rules.

== Main Findings and Contributions

+ *Kernel decoupling, scaling, and bounded deep-time dynamics (`RQ1`, `RQ2`):* Strictly typed hexagonal ports cleanly isolate physical transport and conservation laws from biological trade-offs and learning adapters. Analytical benchmarks confirmed machine-precision mass conservation ($#num(ana.max_mass_rel_err * 1e15, digits: 2) times 10^(-15)$), exact Moore diffusion ($R^2 = #num(ana.diffusion_r2, digits: 7)$), and $< 0.7\%$ convergence to silicate-weathering and Chapman photochemistry fixed points. Across multi-grid benchmarks, chunk-parallel `rayon` execution achieved #num(bench-fd.speedup, digits: 2)× speedup on `128 × 64` finite-difference evolution and #num(bench-spsa.speedup, digits: 2)× on `256 × 128` SPSA evolution while maintaining bit-identical CBOR traces.
+ *Universal trait evolution, macroevolution, and distance phylogenetics (`RQ2`, `RQ3`):* Grounding adaptation in 13 biophysical traits, metabolic allometry ($M^(-1/4)$), and superlinear proteome upkeep (`gamma_alloc = 1.75`) suppressed bloated generalists and drove emergent macroevolutionary transitions: anaerobic methanogens triggered Great Oxidation Events in `100%` of replicated seeds, cold rugged highlands selected for insulation-to-glide exaptation (`max SurfaceExchange =` #num(ex-end.max_srf, digits: 3), `max glide =` #num(ex-end.max_glide_factor, digits: 6)), and unclipped (`max_live_species = 128`) comparisons refuted uniform homogenization ($beta = 5.00$ vs. $21.57$ on `16 × 10`). Over `5,000` ticks, closed carbon buffering stabilized temperature (#num(calc.min(..dt-temps), digits: 1)--#num(calc.max(..dt-temps), digits: 1) K), strided trace serialization compressed storage by #num(dt-cbor-saved, digits: 1)×, and `NeighborJoining` outperformed ultrametric `UPGMA` under variable rates (cophenetic $r = #num(dt.nj_cophenetic, digits: 3)$ on Deep Time), while single-cell selection gradients left `LocomotorPower` declining (#num(ex0.mean_locomotor, digits: 3) #sym.arrow #num(ex-end.mean_locomotor, digits: 3)) and limited macrofauna to transient mid-run appearances without enduring endothermic fliers.
+ *From typed neural decisions to unlabeled predictability RL (`RQ1`, `RQ3`):* Stage 1 benchmarking showed pretrained `laya-rs` inference to be uncalibrated zero-shot ($R^2 = #num(eval.baseline_dataset.r2_vs_reference, digits: 4)$) and too slow per CPU query for inner simulation loops, even though a `smartcore` Random Forest cleanly distills trained teachers (#num(eval.distilled_rf_dataset.predict_us_mean, digits: 2) µs). Stage 2 replaced typed text prompts with unlabeled normalized trait vectors and predictive-information rewards: `Bilinear-NES` outperformed `RFF-ActorCritic` and `TileCoded-Q` under equal `3,150`-tick budgets ($"PI" = #num(b-nes.predictive_info.mean, digits: 2)$, $R^2 = #num(b-nes.predictor_r2.mean, digits: 3)$, homeostasis #num(b-nes.homeostatic_survival.mean, digits: 3), #num(b-nes.us_per_cell_call, digits: 2) µs/cell), recovered `11/12` planted interaction signs ($r = #num(rl.planted_recovery.pearson_r, digits: 3)$), and mitigated Dark Room passivity relative to raw error minimization.

== Future Work

Four focused extensions follow directly from the measured boundaries of this work:
- *Cross-cell dispersal gradients and vertical stratification:* Incorporating expected inter-cell emigration payoffs into Lande--Fisher derivatives and separating aquatic, canopy, and aerial strata so active powered flight and durable macrofauna can radiate beyond passive gliding.
- *Permutation-invariant deep MARL behind prepared ports:* Scaling predictability-reward learning to dozens of co-evolving lineages using Deep Sets or pairwise Graph Neural Networks coupled to learned forward world models under centralized training with decentralized execution.
- *Combined clonal + phenetic phylogeny diagnostics:* Pairing exact lineage divergence records with non-ultrametric `NeighborJoining` distances and `32+`-replicate null baselines to quantify convergence directly in paleobiological scenarios.
- *Interactive phylogenetic and coupling views in GUI replays:* Extending interactive replay tooling to inspect bifurcating phylogenetic trees alongside live spatial gas fields and learned pairwise interaction matrices.
