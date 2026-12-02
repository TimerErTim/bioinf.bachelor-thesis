#import "common.typ": *

#let tradeoff-and-exaptation(
  data: json("/experiments/evolution_eval/summary.json"),
) = {
  let ad = data.anti_demon
  let ad-ticks = ad.map(r => float(r.tick))
  let ex = data.exaptation
  let ex-ticks = ex.map(r => float(r.tick))

  grid(
    columns: (1fr, 1fr),
    gutter: 12pt,
    line-plot(
      width: 215pt,
      height: 178pt,
      title: "Specialist vs. God Species",
      x-label: "Simulation tick",
      y-label: "Global biomass",
      x-vals: ad-ticks,
      series: (
        (
          label: "Lean specialist",
          vals: ad.map(r => float(r.specialist_pop)),
          color: pal-green,
          dash: none,
        ),
        (
          label: "Bloated generalist",
          vals: ad.map(r => float(r.god_pop)),
          color: pal-vermilion,
          dash: "dashed",
        ),
      ),
      y-min: 0.0,
      legend-pos: "top-right",
      legend-width: 102pt,
    ),
    line-plot(
      width: 215pt,
      height: 178pt,
      title: "Prehistoric Exaptation Traits",
      x-label: "Simulation tick",
      y-label: "Mean trait / mass",
      x-vals: ex-ticks,
      series: (
        (
          label: "Mean body mass",
          vals: ex.map(r => float(r.mean_body_mass)),
          color: pal-vermilion,
          dash: none,
        ),
        (
          label: "Max integument",
          vals: ex.map(r => float(r.max_integument)),
          color: pal-orange,
          dash: "dashed",
        ),
        (
          label: "Mean integument",
          vals: ex.map(r => float(r.mean_integument)),
          color: pal-orange,
          dash: none,
        ),
        (
          label: "Mean glide factor",
          vals: ex.map(r => float(r.mean_glide_factor)),
          color: pal-blue,
          dash: none,
        ),
        (
          label: "Mean armor",
          vals: ex.map(r => float(r.mean_armor)),
          color: pal-purple,
          dash: "dotted",
        ),
      ),
      y-min: 0.0,
      legend-pos: "mid-right",
      legend-width: 96pt,
    ),
  )
}
