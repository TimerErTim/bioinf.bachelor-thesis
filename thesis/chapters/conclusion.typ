#let evo = json("../../experiments/evolution_eval/summary.json")
#let par-bench = evo.benchmarks.at(1)

= Conclusion

This thesis designed, implemented, and evaluated a Population-Based Multi-Agent (`PBMA`) simulation framework in Rust (`pbma-core` and `pbma-sim`) capable of modeling spatial ecosystems, atmospheric feedback, and open-ended trait evolution. Instead of tracking millions of individual organisms or hardcoding biological categories like `Cyanobacteria` or `can_fly`, the refactored kernel grounds evolutionary dynamics in physical conservation laws, continuous trait distributions, and explicit trade-offs.

Across five controlled experiments, the framework met its primary scientific goals:
- *Spatial diversity (Hypotheses H1--H3):* Uniform hyperoptimal environments led to global homogenization ($beta = 1.00$), whereas heterogeneous climates and rugged topography preserved higher regional differentiation during colonization and produced over seven times less total biomass.
- *Atmospheric self-organization (GOE):* Starting strictly from anaerobic methanogens with zero photosynthetic capacity, Lande–Fisher selection, structural jumps, and lineage splitting gave rise to oxygenic phototrophs (`25` lineages), raising global `O2` from `0.00` to `1159.90`, building a UV-blocking `O3` ozone layer (`22.91` down to $2.52 "W m"^(-2)$ surface UV), oxidizing `CH4`, and opening an aerobic heterotroph niche.
- *Eliminating Darwinian Demons:* Convex proteome maintenance costs ($gamma = 1.75$) and area-conserving thermal curves reliably caused bloated multi-pathway "god species" to collapse to zero while lean specialists persisted stably.
- *Deterministic parallelism:* Double-buffered `64 × 64` chunk scheduling kept sequential and `rayon` parallel traces byte-identical (#calc.round(par-bench.speedup, digits: 2)× parallel speedup on a `32,768`-cell multi-chunk world).

Meanwhile, our earlier evaluation of `laya-rs` answered RQ1 and RQ3 negatively for inner-loop cellular automata: a 421M-parameter general-purpose typed decision transformer achieved poor zero-shot numerical fit ($R^2 = -0.0104$) at `~2.9 s` per CPU query, confirming that direct neural inference belongs outside the per-cell tick loop.

== Limitations

1. *Local-only selection gradients:* As observed in the prehistoric exaptation experiment, small insulated consumers successfully lowered body mass, shed armor, increased `integument_area` up to `1.842`, and raised passive glide factors (`max = 1.000`). However, `locomotor_power` declined (`0.306 -> 0.007`) because core selection currently probes only local cell fitness (`EnvironmentInteraction`) rather than measuring how dispersal unlocks neighboring habitats.
2. *Rule-based inter-species interactions:* Competition and predation (`EcologicalSpeciesInteraction`) still rely on hand-crafted allometric formulas rather than adaptive behavioral policies.
3. *Single-layer grid resolution:* All organisms within a grid cell share one `EnvState` without explicit vertical water-column depth strata or canopy layers, which compresses aerial and benthic niches into a single cell abstraction.
4. *Deferred interactive GUI:* `pbma-gui` currently supports v2 CBOR trace playback and telemetry inspection, while live interactive phylogenetic tree rendering remains deferred.

== Future Work

- *MARL behind the `SpeciesInteraction` port:* Replace or augment `EcologicalSpeciesInteraction` with offline-trained Multi-Agent Reinforcement Learning or intrinsic curiosity policies to study emergent social and trophic roles without disturbing physical mass conservation.
- *Spatial fitness gradients and vertical strata:* Extend gradient sampling to include emigration payoff across `MigrationPolicy` and add vertical atmospheric/aquatic habitat layers so active powered flight can emerge alongside passive gliding.
- *Live phylogeny visualization:* Build the planned interactive phylogenetic tree and trait-space scatter inspector into `pbma-gui` on top of the version-2 CBOR lineage stream.
