#let evo = json("../../experiments/evolution_eval/summary.json")
#let eval = json("../../experiments/laya_eval/summary_report.json")
#let dt = json("../../experiments/evolution_eval/deep_time_summary.json")
#let ana = json("../../experiments/methods_eval/analytical_validation.json")
#let rl = json("../../experiments/methods_eval/rl_study.json")
#let hyp = evo.hyperoptimal.last()
#let har = evo.harsh.last()
#let bench-fd = evo.benchmarks.at(4)
#let b-nes = rl.algorithm_head_to_head.at(0)

#let fmt-de(val, digits: 2) = str(calc.round(val, digits: digits)).replace(
  ".",
  ",",
)

Die Simulation planetarer Ökosysteme über evolutionäre Zeiträume hinweg steht vor einem grundlegenden Zielkonflikt: Individuenbasierte Modelle skalieren bei Millionen von Organismen kaum, während klassische Differentialgleichungen räumliche Heterogenität, lokale Anpassung und Rückkopplungen zwischen Arten und Umwelt vernachlässigen.

In dieser Bachelorarbeit wird das deterministische, chunk-parallele Population-Based-Multi-Agent-Simulationsframework (`PBMA`) in Rust (`pbma-core`, `pbma-sim`) entworfen, erweitert und evaluiert. Der Kern kapselt geschlossene abiotische Planetenphysik (massenerhaltende Moore-Diffusion mit $R^2 = 0","9999996$, normierte Druckgradienten-Winde samt Advektion, gravitationsskalierten `H2`-Verlust, Clausius-Clapeyron-`H2O`-Sättigung, Silikatverwitterung, Chapman-Ozonzyklus und UV-Abschirmung) sowie eine auf der Metabolischen Theorie der Ökologie (MTE) basierende universelle Evolutionsdynamik über 13 kontinuierliche biophysikalische Merkmale, `AllometricBaseParams`, `CentralFiniteDiff`- und `SpsaPerturbation`-Selektionsgradienten sowie verteilungsbasierte Distanzphylogenetik (`Hellinger` + `NeighborJoining`).

Eine Voruntersuchung des Entscheidungsmodells `laya-rs` ergab eine unkalibrierte Zero-Shot-Genauigkeit ($R^2 = -0","0104$) bei ca. `2,9 s` CPU-Latenz pro Abfrage und führte zu dessen Ausschluss aus der inneren Schleife. Zehn-Seed-Replikationen belegen unter anderem den erwarteten Biomassevorteil unter hyperoptimalen Bedingungen (#fmt-de(hyp.total_pop / har.total_pop, digits: 1)-fach) bei #fmt-de(har.beta / hyp.beta, digits: 2)-fach höherem räumlichen Artenwechsel ($beta$) in heterogenen Landschaften, das Aussterben überladener Generalisten bei konvexen Proteomkosten ($gamma = 1","75$), die verlässliche Emergenz eines Großen Sauerstoffereignisses (100 % über 10 Seeds) sowie Exaptation zu passivem Gleitvermögen. Über 5.000 Ticks hält Silikatverwitterung das Klima stabil, während alle sieben Funktionsgilden emergieren (16,6-fache CBOR-v3-Kompression; kophenetische Korrelation $r = 0","956$) und `rayon` auf größeren Gittern eine #fmt-de(bench-fd.speedup, digits: 2)-fache Beschleunigung bei bit-identischen Traces erreicht. Zudem zeigt reines Rust-RL (`Bilinear-NES`) mit prädiktiver Information über unbeschriftete Merkmale stabiles Rückkopplungslernen ($R^2 = 0","796$, `10,75 µs`/Aufruf) als Grundlage für künftiges Deep MARL.
