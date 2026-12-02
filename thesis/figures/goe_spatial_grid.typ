#import "common.typ": *

#let goe-spatial-grid(
  snap: json("/experiments/evolution_eval/single_pass_snapshots.json"),
) = {
  let gp = snap.goe_pass
  let cols = int(gp.width)
  let rows = int(gp.height)
  let terrain = gp.terrain

  let tick80 = gp.ticks.find(t => t.tick == 80)
  let tick199 = gp.ticks.find(t => t.tick == 199)

  let max-o2 = calc.max(0.1, ..tick199.cells.map(c => float(c.o2)))
  let max-p = calc.max(..tick199.cells.map(c => float(c.pressure_pa)))
  let min-p = calc.min(..tick199.cells.map(c => float(c.pressure_pa)))
  let span-p = calc.max(1.0, max-p - min-p)

  let o2-stops = (
    rgb("#F8FAFC"),
    rgb("#BAE6FD"),
    rgb("#38BDF8"),
    rgb("#0072B2"),
  )
  let press-stops = (
    rgb("#FFF7ED"),
    rgb("#FDBA74"),
    rgb("#EA580C"),
    rgb("#9A3412"),
  )

  let sw = 216pt
  let sh = 148pt

  grid(
    columns: (1fr, 1fr),
    gutter: 10pt,
    grid-heatmap(
      width: sw,
      height: sh,
      cols: cols,
      rows: rows,
      title: "(a) Terrain Depth & Hydrothermal Vents",
      cell-color: idx => {
        let t = terrain.at(idx)
        if t.mean_elevation_m > -100.0 {
          rgb("#7DD3FC")
        } else {
          rgb("#1E3A8A")
        }
      },
      marker-fn: (idx, x0, y0, cw, ch) => {
        let flux = float(terrain.at(idx).hydrothermal_h2_flux)
        if flux > 0.05 {
          place(
            top + left,
            dx: x0 + cw * 0.5 - 2.1pt,
            dy: y0 + ch * 0.5 - 2.1pt,
            circle(radius: 2.1pt, fill: pal-orange, stroke: 0.6pt + white),
          )
        }
      },
      legend-strip: align(center)[
        #box(baseline: 15%, rect(
          width: 7pt,
          height: 7pt,
          fill: rgb("#1E3A8A"),
        )) #text(size: 6.3pt)[Deep ocean]
        #h(6pt)
        #box(baseline: 15%, rect(
          width: 7pt,
          height: 7pt,
          fill: rgb("#7DD3FC"),
        )) #text(size: 6.3pt)[Shallow shelf]
        #h(6pt)
        #box(baseline: 15%, circle(radius: 2.3pt, fill: pal-orange)) #text(
          size: 6.3pt,
        )[H2 vent]
      ],
    ),
    grid-heatmap(
      width: sw,
      height: sh,
      cols: cols,
      rows: rows,
      title: "(b) Pressure (kPa) & Wind Field (t = 199)",
      cell-color: idx => {
        let u = (float(tick199.cells.at(idx).pressure_pa) - min-p) / span-p
        seq-color(u, press-stops)
      },
      wind-fn: idx => (
        e: float(tick199.cells.at(idx).wind_east_ms),
        n: float(tick199.cells.at(idx).wind_north_ms),
      ),
      legend-strip: colorbar(
        [#calc.round(min-p / 1000.0, digits: 0) kPa],
        [#calc.round(max-p / 1000.0, digits: 0) kPa],
        press-stops,
        mid-label: "Arrows show local WindVector",
      ),
    ),

    grid-heatmap(
      width: sw,
      height: sh,
      cols: cols,
      rows: rows,
      title: "(c) Atmospheric O2 Column (t = 199)",
      cell-color: idx => {
        let u = float(tick199.cells.at(idx).o2) / max-o2
        seq-color(u, o2-stops)
      },
      legend-strip: colorbar(
        "0.0",
        [#calc.round(max-o2, digits: 1) mol],
        o2-stops,
        mid-label: "Biogenic O2 plumes",
      ),
    ),
    grid-heatmap(
      width: sw,
      height: sh,
      cols: cols,
      rows: rows,
      title: "(d) Dominant Niche & Local Richness (t = 80)",
      cell-color: idx => {
        let dm = tick80.cells.at(idx).dominant_metabolism
        if dm == "Oxygenic" {
          rgb("#86EFAC")
        } else if dm == "Aerobic" {
          rgb("#93C5FD")
        } else {
          rgb("#FDE68A")
        }
      },
      cell-label: idx => str(tick80.cells.at(idx).local_richness),
      legend-strip: align(center)[
        #box(baseline: 15%, rect(
          width: 7pt,
          height: 7pt,
          fill: rgb("#FDE68A"),
        )) #text(size: 6.3pt)[Methanogen]
        #h(5pt)
        #box(baseline: 15%, rect(
          width: 7pt,
          height: 7pt,
          fill: rgb("#86EFAC"),
        )) #text(size: 6.3pt)[Oxygenic]
        #h(5pt)
        #box(baseline: 15%, rect(
          width: 7pt,
          height: 7pt,
          fill: rgb("#93C5FD"),
        )) #text(size: 6.3pt)[Aerobic (digits = #sym.alpha)]
      ],
    ),
  )
}
