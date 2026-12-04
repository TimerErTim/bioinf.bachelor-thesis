#import "../deps.typ": *

= Discussion

The experimental findings across `E1`--`E10` connect physical kernel accuracy, macroevolutionary emergence, distance-based phylogenetics, and lightweight decision control into a unified picture of what PBMA currently achieves and where structural boundaries remain.

== Summary of Hypothesis Verdicts

@tbl:hypothesis-verdicts synthesizes how each hypothesis posed in the introduction fares against the empirical runs across short- and long-horizon worlds.

#{
  show: it => [#it <tbl:hypothesis-verdicts>]
  show: figure.with(
    caption: [Mapping between thesis hypotheses, primary experiments, quantitative evidence, and empirical verdicts.],
  )
  show: format-table(none, none, auto, none)

  table(
    columns: 4,
    align: (left, left, left, left),
    table.header(
      [*Hypothesis*], [*Experiments*], [*Key Empirical Evidence*], [*Verdict*]
    ),
    [@hyp:h1],
    [`E2a`, `E2b`],
    [Higher richness ($alpha = 25.60$ vs. $5.93$) and biomass (`11,482` vs. `1,413`), yet spatial turnover stabilizes at $beta = 5.00$ (`4.44 ± 0.12` on `12 × 8`) rather than collapsing toward $beta arrow 1.0$.],
    [*Refuted* (no homogenization)],

    [@hyp:h2],
    [`E2a`, `E2b`],
    [Harsh gradients preserve $#num(21.57 / 5.00, digits: 2)×$ higher spatial turnover ($beta = 21.57$ vs. $5.00$ on `16 × 10`; `21.56 ± 1.11` vs. `4.44 ± 0.12` on `12 × 8`).],
    [*Confirmed*],

    [@hyp:h3],
    [`E2a`, `E2b`],
    [With ceiling raised to `max_live_species = 128`, both worlds fill `gamma = 128`, while harsh fragmentation drives higher cumulative branching (`295` vs. `133` lineages on `16 × 10`).],
    [*Refuted*],

    [@hyp:h4],
    [`E8`, `E9`],
    [Stage 1 `laya-rs` fails zero-shot regression ($R^2 = -0.0104$), exposes `ECE = 0.24` and ca. `2.9 s` CPU latency, and binds prompts to typed schemas (`E8`); Stage 2 `Bilinear-NES` with homeostatic predictive-information rewards outperforms `RawPredictability` in Dark Room ablation (`1398.6` vs. `1210.2` biomass), sustains `"PI" = 5.434` and `0.981` homeostasis, and recovers `11/12` planted signs on unlabeled traits (`E9`).],
    [*Confirmed*],
  )
}

== Ecological and Macroevolutionary Mechanisms

Re-evaluating spatial biodiversity without an artificially tight `40`-species ceiling clarified the balance between dispersal and topographic fragmentation. Under hyperoptimal conditions (@hyp:h1), free movement raises local richness $alpha$ above `25` species per cell, yet proportional resource uptake prevents competitive exclusion across subtly separated stochastic lineages, keeping global turnover near $beta approx 4.4$--$5.0$. Conversely, harsh latitudinal and elevation gradients restrict local overlap ($alpha approx 5.9$), preserve strong spatial differentiation (@hyp:h2), and continuously split isolated marginal populations into new morphs (`295` cumulative lineages vs. `133`, refuting @hyp:h3).

Across the macroevolutionary studies, three interacting mechanisms proved decisive:
+ *Superlinear proteome cost prevents unphysical generalists:* As demonstrated in `E3`, simply shifting from linear (`gamma_alloc = 1.00`) to convex (`gamma_alloc = 1.75`) maintenance allocation reverses competitive dominance in favor of lean specialists without hard-coding trophic prohibitions.
+ *MTE allometry and closed carbon buffering stabilize multi-thousand-tick runs:* Grounding selection rates $Delta overline(z)$ directly in biomass-specific metabolic flux ($M^(-1/4)$ through `dt_evo`) while scaling mutation and drift per generation ($tau_"evo"$) prevents both macrofaunal mutational meltdown and runaway Archean greenhouse warming (`E6`). However, single-cell gradient probing places a structural ceiling on complex traits: in `E5`, cold highlands drive miniaturized morphs (`min LogBodyMass -> 0.000`) with dense insulating surface area (`max SurfaceExchange = 0.664`) and non-zero passive glide capability, yet mean `LocomotorPower` drops (`0.307 -> 0.255`); similarly, in `E6`, `AquaticMacrofauna` and `TerrestrialMacrofauna` appear only transiently and `EndothermicFlier` never establishes because single-cell fitness derivatives penalize energetic upkeep of large bodies and locomotion when inter-cell dispersal rewards are excluded.
+ *Phenetic clustering captures rate heterogeneity, not clonal topology:* Comparing exact genealogies against phenotypic trees (`E7`) confirms why non-ultrametric `NeighborJoining` outperforms `UPGMA` under allometric rates ($r = 0.928$--$0.991$ vs. $0.646$--$0.833$). At the same time, normalizing Robinson--Foulds splits against a `32`-replicate permutation null shows that high topological discrepancy (`0.978`--`1.000`) reflects rampant adaptive convergence (`archean_microbe` and `archean_s14` converging within `0.1274` Hellinger units across `9,988` patristic ticks) rather than clustering instability.

== From Pretrained Typed LLMs to Predictability-Reward RL

Stage 1 (`E8`) demonstrated a fundamental mismatch between pretrained text-prompted transformer backbones and continuous population simulation. Although a `smartcore` Random Forest successfully distills teacher policies to microsecond CPU inference, `laya-rs` required `F16 -> F32` checkpoint conversion (`1.68 GB`), incurred seconds of latency even over `12` cells with caching, and remained tied to semantic prompt schemas (`temp_k`, `growth_trait`).

Moving to Stage 2 (`E9`) resolved both bottlenecks by encoding species purely as normalized vectors $z_i in [-1, 1]^D$ and replacing human-authored domain rewards with homeostatically regularized Predictive Information:
- Splitting pairwise effects into symmetric and skew-antisymmetric bilinear forms allowed `Bilinear-NES` to learn mutualistic and predatory interactions (`11/12` planted signs recovered, unbiased mix of `14/30` positive off-diagonal entries) in `11.41 µs/cell` while remaining bit-identical between sequential and `rayon` execution.
- Equalizing the `3,150`-tick training budget cleanly separated controller stability: `Bilinear-NES` maintained `"PI" > 5.0` and homeostasis `> 0.986` from $D = 4$ to $D = 16$, whereas online `RFF-ActorCritic` suffered policy divergence across seeds (`0.266` mean homeostasis at $D = 8$) and discrete `TileCoded-Q` traded fine homeostasis (`0.858`) and predictability (`3.678`) for noisy high-biomass excursions.
- Unconstrained Dark Room experiments confirmed that maximizing Predictability alone (`RawPredictability`) lags behind `PredictiveInformation`, validating homeostatic viability gating against quiescent equilibria.

== Limitations and Threats to Validity

Five concrete limitations constrain the scope of these findings:
+ *Single-cell fitness blindness to dispersal payoffs:* Because `EnvironmentInteraction::evaluate_fitness` evaluates only single-cell growth derivatives during Lande--Fisher selection, active powered flight and cross-cell migration strategies do not receive positive direct selection pressure.
+ *Small spatial grids and finite species cap:* Running `5,000`-tick experiments on `12 × 8` grids limits spatial refugia and leaves late macrofaunal populations vulnerable to demographic stochasticity when `max_live_species = 128` fills with diverse microbes.
+ *CPU training budget asymmetry in Stage 1:* Evaluating `laya-rs` after only `3` CPU RLCD optimizer steps establishes practical workstation infeasibility rather than an asymptotic upper bound on GPU fine-tuned neural policies.
+ *Phenetic vs. cladistic phylogenetics:* Because phenotypic convergence overrides ancient branching history, distance matrices accurately estimate pairwise phenotypic proximity (`cophenetic r > 0.92`) but cannot reconstruct ancestor-descendant clades without true genealogy logs.
+ *Mechanistic self-consistency without paleontological calibration:* All geochemical and macroevolutionary fluxes are dimensionless model quantities verified against closed-form analytical equations (`E1`) and synthetic ground-truth recovery (`E9`) rather than tuned to real geological isotopic records.
