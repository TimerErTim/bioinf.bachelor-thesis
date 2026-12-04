#import "common.typ": *

#let tradeoff-and-exaptation(
  data: json("/experiments/evolution_eval/summary.json"),
) = {
  let ad = data.anti_demon
  let ad-ticks = ad.map(r => float(r.tick))
  let ex = data.exaptation
  let ex-ticks = ex.map(r => float(r.tick))

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      lq.diagram(
        width: 6.5cm,
        height: 4.8cm,
        title: [Specialist vs. God Species ($gamma_"alloc" = 1.75$)],
        xlabel: [Simulation tick],
        ylabel: [Global biomass ($times 10^3$)],
        ylim: (0, auto),
        legend: (position: right + horizon),
        lq.plot(
          ad-ticks,
          ad.map(r => float(r.specialist_pop) / 1000.0),
          mark: none,
          stroke: (paint: pal-green, thickness: 1.6pt),
          label: [Lean specialist],
        ),
        lq.plot(
          ad-ticks,
          ad.map(r => float(r.god_pop) / 1000.0),
          mark: none,
          stroke: (paint: pal-vermilion, dash: "dashed", thickness: 1.5pt),
          label: [Bloated "Demon"],
        ),
      ),
      lq.diagram(
        width: 6.5cm,
        height: 4.8cm,
        title: [Exaptation: Surface Exchange & Highland Shift],
        xlabel: [Simulation tick],
        ylabel: [Trait / Highland share],
        ylim: (0, 1.05),
        legend: (position: left + top),
        lq.plot(
          ex-ticks,
          ex.map(r => float(r.max_srf)),
          mark: none,
          stroke: (paint: pal-orange, dash: "dashed", thickness: 1.5pt),
          label: [Max `SurfaceExchange`],
        ),
        lq.plot(
          ex-ticks,
          ex.map(r => float(r.mean_srf)),
          mark: none,
          stroke: (paint: pal-orange, thickness: 1.4pt),
          label: [Mean `SurfaceExchange`],
        ),
        lq.plot(
          ex-ticks,
          ex.map(r => float(r.highland_hetero_share)),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [Highland consumer share],
        ),
        lq.plot(
          ex-ticks,
          ex.map(r => float(r.mean_def)),
          mark: none,
          stroke: (paint: pal-purple, dash: "dotted", thickness: 1.4pt),
          label: [Mean `DefenseInvestment`],
        ),
      ),
    )
  ]
}
