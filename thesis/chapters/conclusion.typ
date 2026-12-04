#let evo = json("../../experiments/evolution_eval/summary.json")
#let eval = json("../../experiments/laya_eval/summary_report.json")
#let dt = json("../../experiments/evolution_eval/deep_time_summary.json")
#let ana = json("../../experiments/methods_eval/analytical_validation.json")
#let phylo = json("../../experiments/methods_eval/phylogeny_study.json")
#let rl = json("../../experiments/methods_eval/rl_study.json")

#let hyp = evo.hyperoptimal.last()
#let har = evo.harsh.last()
#let goe0 = evo.goe.first()
#let goe-end = evo.goe.last()
#let ex0 = evo.exaptation.first()
#let ex-end = evo.exaptation.last()
#let ad-end = evo.anti_demon.last()
#let ms = evo.multiseed
#let bench-fd = evo.benchmarks.at(4)
#let bench-spsa = evo.benchmarks.at(6)
#let b-nes = rl.algorithm_head_to_head.at(0)

= Conclusion

This thesis designed, implemented, and empirically validated a deterministic, chunk-parallel Population-Based Multi-Agent (`PBMA`) simulation framework in Rust (`pbma-core` and `pbma-sim`) capable of simulating coupled planetary biogeochemistry, microevolutionary adaptation, deep-time functional radiations, distance-based phylogenetics, and rule-free non-deep-learning RL interactions. Instead of tracking individual organisms or hardcoding biological taxa, the kernel grounds open-ended adaptation in conservation laws, 13 universal biophysical traits, and eight `AllometricBaseParams` scaling relations.

== Synthesis of Research Questions and Hypotheses

- *RQ1 (Kernel decoupling & adaptive policies from Stage 1 to Stage 2):* Strictly typed hexagonal ports (`EnvironmentInteraction`, `SpeciesInteraction`, `MigrationPolicy`, `Recorder`) completely decouple abiotic planetary physics from adaptive biology. Stage 1 proved `laya-rs` unviable inside per-cell inner loops due to zero-shot regression failure ($R^2 = #calc.round(eval.baseline_dataset.r2_vs_reference, digits: 4)$) and about `2.9 s` CPU inference latency, whereas Random Forest distillation cut latency to #calc.round(eval.distilled_rf_dataset.predict_us_mean, digits: 2) µs. Stage 2 resolved rule-free adaptability natively in Rust: `Bilinear-NES` with predictive-information and homeostatic rewards achieves $"PI" = #calc.round(b-nes.predictive_info.mean, digits: 3)$ ($R^2 = #calc.round(b-nes.predictor_r2.mean, digits: 3)$) over arbitrary unlabeled `CustomTraitId` traits at #calc.round(b-nes.us_per_cell_call, digits: 2) µs per call (`> 250,000×` faster than `laya-rs`) with bit-identical parallel traces.
- *RQ2 (Bounded deep-time stability & determinism):* Analytical verification confirmed machine-precision mass conservation ($#calc.round(ana.max_mass_rel_err * 1e15, digits: 2) times 10^(-15)$), exact diffusion slope agreement ($R^2 = #calc.round(ana.diffusion_r2, digits: 7)$), and `< 0.7%` convergence to weathering and Chapman steady states. Over `5,000` ticks, closed silicate weathering kept climate temperate (`268.7–297.5 K`, ending #calc.round(dt.rows.last().mean_temp_k, digits: 1) K) where open-loop chemistry escalated to #calc.round(dt.rows.last().open_loop_temp_k, digits: 1) K, `TRACE_FORMAT_VERSION = 3` striding compressed storage `16.6×`, and `CHUNK_SIZE = 16` yielded #calc.round(bench-fd.speedup, digits: 2)× (`128 × 64` FD) and #calc.round(bench-spsa.speedup, digits: 2)× (`256 × 128` SPSA) byte-identical `rayon` speedups.
- *RQ3 & Hypotheses H1--H3:* Across `10` random seeds, hyperoptimal habitats yielded #calc.round(hyp.total_pop / har.total_pop, digits: 1)× greater final biomass while heterogeneous harsh terrains sustained #calc.round(har.beta / hyp.beta, digits: 2)× higher spatial turnover ($beta = #calc.round(har.beta, digits: 2)$ vs. $#calc.round(hyp.beta, digits: 2)$) and more speciation events (#har.lineages vs. #hyp.lineages). Convex proteome costs ($gamma = 1.75$) consistently suppressed bloated generalists (#calc.round(ms.anti_demon_gamma175_demon.mean, digits: 1) vs. #calc.round(ms.anti_demon_gamma175_specialist.mean, digits: 1)), while removing convexity ($gamma = 1.00$) allowed generalists to dominate (`963.5` vs. `816.6`). Methanogens radiated into GOE phototrophy in `100%` of seeds (`O2` #calc.round(goe0.o2, digits: 1) #sym.arrow #calc.round(goe-end.o2, digits: 2), `O3` #calc.round(goe0.o3, digits: 1) #sym.arrow #calc.round(goe-end.o3, digits: 2)), rugged terrain evolved passive insulation-to-glide exaptation (`max glide = 1.000`, highland share `21.9% -> 47.7%`), and all 7 functional guilds emerged over 5,000 ticks with Hellinger `NeighborJoining` recovering phylogenetic distance at cophenetic $r = #calc.round(dt.nj_cophenetic, digits: 3)$.

== Threats to Validity and Limitations

1. *Local-only selection gradients:* As shown by the decline of `locomotor_power` (#calc.round(ex0.mean_locomotor, digits: 3) #sym.arrow #calc.round(ex-end.mean_locomotor, digits: 3)), `pbma-core` differentiates fitness only within a single cell (`EnvironmentInteraction` and focal `SpeciesInteraction`), so active powered flight requiring cross-cell dispersal benefit lacks direct gradient incentive.
2. *Single-layer vertical cell resolution:* Atmospheric gases, soil organics, marine habitat, and highland air share one `EnvState` per cell rather than explicit depth/canopy strata.
3. *Short-horizon baseline floor in RL ablation:* Because `ThermodynamicFloor` enforces logistic carrying capacity ($N^* = 25$), 45-tick RL episodes did not expose full extinction collapse under `RawPredictability` (showing a smaller $R^2$ gap: `0.788` vs. `0.826`) as strongly as floorless multi-thousand-tick rollouts would.
4. *Spatial resolution trade-offs:* The 5,000-tick deep-time and 10-seed studies used `12 × 8` grids for tractable iteration; larger `256 × 128` benchmarks measured per-tick scaling rather than full multi-thousand-tick biogeography.
5. *Deferred Deep RL and GUI phylogeny views:* Full neural MARL (ADR-14) and interactive distance-phylogeny rendering in `pbma-gui` remain unimplemented outside the API/trace stream.

== Future Work

- *Deep MARL over Prepared Kernel Ports (ADR-14):* Train permutation-invariant Deep Sets / pairwise GNN controllers coupled with a forward world model and CTDE PPO via `TickDriver`'s mutable policy hooks and `CellContext::neighbor_biomass` to scale predictive-information learning to dozens of co-evolving lineages.
- *Cross-cell dispersal gradients and vertical strata:* Incorporate expected `MigrationPolicy` emigration payoff into Lande--Fisher gradients and stratify aquatic/canopy/aerial columns so active flapping flight can radiate after passive gliding.
- *Live Distance Phylogeny & RL Inspector in `pbma-gui`:* Visualize trailing `TraceFrame::Phylogeny` Hellinger/NJ cladograms and learned species-interaction graphs interactively alongside spatial replays.
