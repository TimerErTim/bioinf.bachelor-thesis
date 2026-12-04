#import "common.typ": *

#let hyperoptimal-vs-harsh(
  data: json("/experiments/evolution_eval/summary.json"),
) = {
  let hyp = data.hyperoptimal
  let har = data.harsh
  let ticks = hyp.map(r => float(r.tick))

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      lq.diagram(
        width: 6.5cm,
        height: 4.8cm,
        title: [Spatial Turnover ($beta = gamma slash overline(alpha)$, cap $128$)],
        xlabel: [Simulation tick],
        ylabel: [Whittaker turnover $beta$],
        ylim: (0, auto),
        legend: (position: left + top),
        lq.plot(
          ticks,
          har.map(r => float(r.beta)),
          mark: none,
          stroke: (paint: pal-vermilion, thickness: 1.6pt),
          label: [Harsh heterogeneous],
        ),
        lq.plot(
          ticks,
          hyp.map(r => float(r.beta)),
          mark: none,
          stroke: (paint: pal-blue, dash: "dashed", thickness: 1.5pt),
          label: [Hyperoptimal uniform],
        ),
      ),
      lq.diagram(
        width: 6.5cm,
        height: 4.8cm,
        title: [Local Richness ($overline(alpha)$) & Biomass ($times 10^3$)],
        xlabel: [Simulation tick],
        ylabel: [$overline(alpha)$ / Biomass ($times 10^3$)],
        ylim: (0, auto),
        legend: (position: left + top),
        lq.plot(
          ticks,
          hyp.map(r => float(r.alpha)),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [Hyperoptimal $overline(alpha)$],
        ),
        lq.plot(
          ticks,
          har.map(r => float(r.alpha)),
          mark: none,
          stroke: (paint: pal-vermilion, thickness: 1.5pt),
          label: [Harsh $overline(alpha)$],
        ),
        lq.plot(
          ticks,
          hyp.map(r => float(r.total_pop) / 1000.0),
          mark: none,
          stroke: (paint: pal-green, dash: "dashed", thickness: 1.4pt),
          label: [Hyperoptimal bio ($times 10^3$)],
        ),
        lq.plot(
          ticks,
          har.map(r => float(r.total_pop) / 1000.0),
          mark: none,
          stroke: (paint: pal-orange, dash: "dashed", thickness: 1.4pt),
          label: [Harsh bio ($times 10^3$)],
        ),
      ),
    )
  ]
}
