#import "common.typ": *

#let exaptation-spatial-grid(
  snap: json("/experiments/evolution_eval/single_pass_snapshots.json"),
) = {
  let ep = snap.exaptation_pass
  let cols = int(ep.width)
  let rows = int(ep.height)
  let terrain = ep.terrain
  let t199 = ep.ticks.find(t => t.tick == 199)

  let elev-stops = (
    rgb("#93C5FD"),
    rgb("#BBF7D0"),
    rgb("#FDE047"),
    rgb("#B45309"),
  )
  let glide-stops = (
    rgb("#F8FAFC"),
    rgb("#CBD5E1"),
    rgb("#60A5FA"),
    rgb("#0072B2"),
  )

  let min-el = calc.min(..terrain.map(t => float(t.mean_elevation_m)))
  let max-el = calc.max(..terrain.map(t => float(t.mean_elevation_m)))
  let span-el = calc.max(1.0, max-el - min-el)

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
      title: "(a) Elevation & Wind Field (t = 199)",
      cell-color: idx => {
        let u = (float(terrain.at(idx).mean_elevation_m) - min-el) / span-el
        seq-color(u, elev-stops)
      },
      wind-fn: idx => (
        e: float(t199.cells.at(idx).wind_east_ms),
        n: float(t199.cells.at(idx).wind_north_ms),
      ),
      legend-strip: colorbar(
        [#calc.round(min-el, digits: 0) m],
        [#calc.round(max-el, digits: 0) m],
        elev-stops,
        mid-label: "Highland ridges vs. seas",
      ),
    ),
    grid-heatmap(
      width: sw,
      height: sh,
      cols: cols,
      rows: rows,
      title: "(b) Consumer Glide Factor & Richness (t = 199)",
      cell-color: idx => {
        let g = float(t199.cells.at(idx).mean_glide_factor)
        seq-color(g, glide-stops)
      },
      cell-label: idx => {
        let c = t199.cells.at(idx)
        if float(c.hetero_pop) >= 1.0 {
          str(c.local_richness)
        } else {
          "-"
        }
      },
      legend-strip: colorbar(
        "0.00",
        "1.00",
        glide-stops,
        mid-label: "Mean glide factor; digits = richness",
      ),
    ),
  )
}
