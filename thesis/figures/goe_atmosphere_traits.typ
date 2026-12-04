#import "common.typ": *

#let goe-atmosphere-traits(
  data: json("/experiments/evolution_eval/summary.json"),
) = {
  let goe = data.goe
  let ticks = goe.map(r => float(r.tick))
  let met-val(r, key) = float(r.metabolism_biomass.at(key, default: 0.0))

  // Cumulative stacked biomass layers across metabolic guilds
  let y-meth = goe.map(r => met-val(r, "Methanogen"))
  let y-anox = range(goe.len()).map(i => (
    y-meth.at(i) + met-val(goe.at(i), "Anoxygenic")
  ))
  let y-oxy = range(goe.len()).map(i => (
    y-anox.at(i) + met-val(goe.at(i), "Oxygenic")
  ))
  let y-ferm = range(goe.len()).map(i => (
    y-oxy.at(i) + met-val(goe.at(i), "Fermenter")
  ))
  let y-aer = range(goe.len()).map(i => (
    y-ferm.at(i) + met-val(goe.at(i), "Aerobic")
  ))
  let zeros = (0.0,) * goe.len()

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      lq.diagram(
        width: 6.5cm,
        height: 4.5cm,
        title: [(a) Atmosphere & UV During GOE],
        xlabel: [Simulation tick],
        ylabel: [Scaled level],
        ylim: (0, auto),
        legend: (position: left + top),
        lq.plot(
          ticks,
          goe.map(r => float(r.o2) / 10.0),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [O#sub[2] ($slash 10$)],
        ),
        lq.plot(
          ticks,
          goe.map(r => float(r.ch4) / 100.0),
          mark: none,
          stroke: (paint: pal-orange, thickness: 1.5pt),
          label: [CH#sub[4] ($slash 100$)],
        ),
        lq.plot(
          ticks,
          goe.map(r => float(r.o3)),
          mark: none,
          stroke: (paint: pal-green, thickness: 1.5pt),
          label: [O#sub[3]],
        ),
        lq.plot(
          ticks,
          goe.map(r => float(r.mean_uv) / 2.5),
          mark: none,
          stroke: (paint: pal-vermilion, dash: "dashed", thickness: 1.4pt),
          label: [Surface UV ($slash 2.5$)],
        ),
      ),
      lq.diagram(
        width: 6.5cm,
        height: 4.5cm,
        title: [(b) Universal Biophysical Trait Evolution],
        xlabel: [Simulation tick],
        ylabel: [Trait investment $[0, 1]$],
        ylim: (0, 0.85),
        legend: (position: right + top),
        lq.plot(
          ticks,
          goe.map(r => float(r.mean_chm)),
          mark: none,
          stroke: (paint: pal-orange, thickness: 1.5pt),
          label: [Chemotrophy (`chm`)],
        ),
        lq.plot(
          ticks,
          goe.map(r => float(r.max_pht)),
          mark: none,
          stroke: (paint: pal-green, dash: "dashed", thickness: 1.4pt),
          label: [Max phototrophy (`pht`)],
        ),
        lq.plot(
          ticks,
          goe.map(r => float(r.mean_pht)),
          mark: none,
          stroke: (paint: pal-green, thickness: 1.5pt),
          label: [Mean phototrophy (`pht`)],
        ),
        lq.plot(
          ticks,
          goe.map(r => float(r.mean_def)),
          mark: none,
          stroke: (paint: pal-purple, thickness: 1.5pt),
          label: [Defense (`def`)],
        ),
        lq.plot(
          ticks,
          goe.map(r => float(r.mean_oxr)),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [Aerobic redox (`oxr`)],
        ),
      ),
    )
    #v(6pt)
    #align(center)[
      #lq.diagram(
        width: 13.6cm,
        height: 4.3cm,
        title: [(c) Stacked Biomass Across Emerging Metabolic Guilds (GOE Trajectory)],
        xlabel: [Simulation tick],
        ylabel: [Cumulative biomass ($times 10^3$)],
        ylim: (0, auto),
        legend: (position: right + top),
        lq.fill-between(
          ticks,
          zeros,
          y2: y-meth.map(v => v / 1000.0),
          fill: pal-orange.lighten(45%),
          stroke: 0.8pt + pal-orange,
          label: [Methanogen],
        ),
        lq.fill-between(
          ticks,
          y-meth.map(v => v / 1000.0),
          y2: y-anox.map(v => v / 1000.0),
          fill: pal-sky.lighten(45%),
          stroke: 0.8pt + pal-sky,
          label: [Anoxygenic],
        ),
        lq.fill-between(
          ticks,
          y-anox.map(v => v / 1000.0),
          y2: y-oxy.map(v => v / 1000.0),
          fill: pal-green.lighten(45%),
          stroke: 0.8pt + pal-green,
          label: [Oxygenic],
        ),
        lq.fill-between(
          ticks,
          y-oxy.map(v => v / 1000.0),
          y2: y-ferm.map(v => v / 1000.0),
          fill: pal-purple.lighten(45%),
          stroke: 0.8pt + pal-purple,
          label: [Fermenter],
        ),
        lq.fill-between(
          ticks,
          y-ferm.map(v => v / 1000.0),
          y2: y-aer.map(v => v / 1000.0),
          fill: pal-blue.lighten(45%),
          stroke: 0.8pt + pal-blue,
          label: [Aerobic],
        ),
      )
    ]
  ]
}
