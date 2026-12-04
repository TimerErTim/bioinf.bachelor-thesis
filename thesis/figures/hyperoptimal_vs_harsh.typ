#import "common.typ": *

#let hyperoptimal-vs-harsh(
  data: json("/experiments/evolution_eval/summary.json"),
) = {
  let hyp = data.hyperoptimal
  let har = data.harsh
  let ticks = hyp.map(r => float(r.tick))

  grid(
    columns: (1fr, 1fr),
    gutter: 12pt,
    line-plot(
      width: 215pt,
      height: 175pt,
      title: "Spatial Turnover (beta = gamma / alpha)",
      x-label: "Simulation tick",
      y-label: "beta diversity",
      x-vals: ticks,
      series: (
        (
          label: "Harsh heterogeneous",
          vals: har.map(r => float(r.beta)),
          color: pal-vermilion,
          dash: none,
        ),
        (
          label: "Hyperoptimal uniform",
          vals: hyp.map(r => float(r.beta)),
          color: pal-blue,
          dash: "dashed",
        ),
      ),
      y-min: 0.9,
      y-max: auto,
      legend-pos: "top-right",
      legend-width: 112pt,
    ),
    line-plot(
      width: 215pt,
      height: 175pt,
      title: "Local Richness (alpha) & Biomass",
      x-label: "Simulation tick",
      y-label: "alpha / Biomass (x10k)",
      x-vals: ticks,
      series: (
        (
          label: "Hyperoptimal alpha",
          vals: hyp.map(r => float(r.alpha)),
          color: pal-blue,
          dash: none,
        ),
        (
          label: "Harsh alpha",
          vals: har.map(r => float(r.alpha)),
          color: pal-vermilion,
          dash: none,
        ),
        (
          label: "Hyperoptimal bio (x10k)",
          vals: hyp.map(r => float(r.total_pop) / 10000.0),
          color: pal-green,
          dash: "dashed",
        ),
        (
          label: "Harsh bio (x10k)",
          vals: har.map(r => float(r.total_pop) / 10000.0),
          color: pal-orange,
          dash: "dashed",
        ),
      ),
      y-min: 0.0,
      y-max: auto,
      legend-pos: "top-left",
      legend-width: 112pt,
    ),
  )
}
