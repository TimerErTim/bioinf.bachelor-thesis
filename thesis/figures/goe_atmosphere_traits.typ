#import "common.typ": *

#let goe-atmosphere-traits(
  data: json("/experiments/evolution_eval/summary.json"),
) = {
  let goe = data.goe
  let ticks = goe.map(r => float(r.tick))

  grid(
    columns: (1fr, 1fr),
    gutter: 12pt,
    line-plot(
      width: 215pt,
      height: 178pt,
      title: "Atmosphere & UV During GOE",
      x-label: "Simulation tick",
      y-label: "Scaled level",
      x-vals: ticks,
      series: (
        (
          label: "O2 (x100)",
          vals: goe.map(r => float(r.o2) / 100.0),
          color: pal-blue,
          dash: none,
        ),
        (
          label: "CH4 (x100)",
          vals: goe.map(r => float(r.ch4) / 100.0),
          color: pal-orange,
          dash: none,
        ),
        (
          label: "O3 (x10)",
          vals: goe.map(r => float(r.o3) / 10.0),
          color: pal-green,
          dash: none,
        ),
        (
          label: "Surface UV (/2.5)",
          vals: goe.map(r => float(r.mean_uv) / 2.5),
          color: pal-vermilion,
          dash: "dashed",
        ),
      ),
      y-min: 0.0,
      y-max: 12.5,
      legend-pos: "top-left",
      legend-width: 95pt,
    ),
    line-plot(
      width: 215pt,
      height: 178pt,
      title: "Metabolic Traits (From Methanogens)",
      x-label: "Simulation tick",
      y-label: "Trait value [0, 1]",
      x-vals: ticks,
      series: (
        (
          label: "Methanogen (mean)",
          vals: goe.map(r => float(r.mean_mth)),
          color: pal-orange,
          dash: none,
        ),
        (
          label: "Oxygenic (max)",
          vals: goe.map(r => float(r.max_oph)),
          color: pal-green,
          dash: "dashed",
        ),
        (
          label: "Oxygenic (mean)",
          vals: goe.map(r => float(r.mean_oph)),
          color: pal-green,
          dash: none,
        ),
        (
          label: "Oxidative def. (mean)",
          vals: goe.map(r => float(r.mean_oxd)),
          color: pal-purple,
          dash: none,
        ),
        (
          label: "Aerobic resp. (mean)",
          vals: goe.map(r => float(r.mean_aer)),
          color: pal-blue,
          dash: none,
        ),
      ),
      y-min: 0.0,
      y-max: 0.85,
      legend-pos: "top-right",
      legend-width: 108pt,
    ),
  )
}
