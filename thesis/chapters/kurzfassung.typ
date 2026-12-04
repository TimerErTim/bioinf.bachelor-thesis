#let evo = json("../../experiments/evolution_eval/summary.json")
#let eval = json("../../experiments/laya_eval/summary_report.json")
#let dt = json("../../experiments/evolution_eval/deep_time_summary.json")
#let ana = json("../../experiments/methods_eval/analytical_validation.json")
#let rl = json("../../experiments/methods_eval/rl_study.json")

#let ms = evo.multiseed
#let bench-fd = evo.benchmarks.at(4)
#let b-nes = rl.algorithm_head_to_head.at(0)
#let dt-cbor-saved = (
  float(dt.cbor_projected_5000_unstrided_bytes)
    / float(dt.cbor_v3_strided_bytes)
)

#let fmt-de(val, digits: 2) = str(calc.round(val, digits: digits)).replace(
  ".",
  ",",
)

Die Simulation planetarer Ökosysteme über evolutionäre Zeiträume hinweg steht vor einem grundlegenden Zielkonflikt: Individuenbasierte Modelle skalieren bei Millionen von Organismen kaum, während klassische Differentialgleichungen räumliche Heterogenität, lokale Anpassung und Rückkopplungen zwischen Arten und Umwelt vernachlässigen.

In dieser Bachelorarbeit wird das deterministische, chunk-parallele Population-Based-Multi-Agent-Simulationsframework (`PBMA`) in Rust entworfen, erweitert und evaluiert. Der Kern kapselt geschlossene abiotische Planetenphysik (massenerhaltende Moore-Diffusion mit $R^2 = #fmt-de(ana.diffusion_r2, digits: 7)$, normierte Druckgradienten-Winde samt Advektion, gravitationsskalierten `H2`-Verlust, Clausius-Clapeyron-`H2O`-Sättigung, Silikatverwitterung, Chapman-Ozonzyklus und UV-Abschirmung) sowie eine auf der Metabolischen Theorie der Ökologie (MTE) basierende universelle Evolutionsdynamik über 13 biophysikalische Merkmale, `CentralFiniteDiff`- und `SpsaPerturbation`-Selektionsgradienten sowie verteilungsbasierte Distanzphylogenetik (`Hellinger` + `NeighborJoining`).

Eine Voruntersuchung des vortrainierten Entscheidungsmodells `laya-rs` ergab unkalibrierte Zero-Shot-Vorhersagen ($R^2 = #fmt-de(eval.baseline_dataset.r2_vs_reference, digits: 4)$) bei ca. #fmt-de(eval.baseline_dataset.forward_ms_mean / 1000.0, digits: 1) s CPU-Latenz pro Abfrage und motivierte den Wechsel zu mechanistischer MTE-Evolution und leichtgewichtigem RL ohne Deep Learning. Über zehn zufällige `12 × 8`-Seeds belegen die Experimente einen #fmt-de(ms.hyperoptimal_biomass.mean / ms.harsh_biomass.mean, digits: 1)-fachen Biomassevorteil in hyperoptimalen Welten bei #fmt-de(ms.harsh_beta.mean / ms.hyperoptimal_beta.mean, digits: 2)-fach höherem räumlichem Artenwechsel ($beta$) in heterogenen Landschaften, die Verdrängung überladener Generalisten durch konvexe Proteomkosten (`gamma_alloc = 1,75`), die verlässliche Emergenz eines Großen Sauerstoffereignisses (100 % über 10 Seeds) sowie passive Exaptation zu Gleitfähigkeit (`max_glide = 0,000105`, während sinkende `LocomotorPower` die Grenze rein lokaler Gradienten aufzeigt). Über 5.000 Ticks hält Silikatverwitterung das Klima stabil, während vier mikrobielle Gilden dauerhaft persistieren und Makrofauna transient auftritt (#fmt-de(dt-cbor-saved, digits: 1)-fache CBOR-Kompression; kophenetische Korrelation $r = #fmt-de(dt.nj_cophenetic, digits: 3)$), und `rayon` erreicht auf `128 × 64` eine #fmt-de(bench-fd.speedup, digits: 2)-fache Beschleunigung bei bit-identischen Traces. Schließlich erzielt `Bilinear-NES` mit prädiktiver Information und homöostatischer Regularisierung über unbeschriftete Merkmale stabiles Rückkopplungslernen ($R^2 = #fmt-de(b-nes.predictor_r2.mean, digits: 3)$, #fmt-de(b-nes.us_per_cell_call, digits: 2) µs/Aufruf) als Grundlage für künftiges Deep MARL.
