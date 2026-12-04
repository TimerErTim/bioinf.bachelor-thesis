#import "common.typ": *

#let exaptation-spatial-grid(
  snap: json("/experiments/evolution_eval/single_pass_snapshots.json"),
) = {
  let ep = snap.exaptation_pass
  let cols = int(ep.width)
  let rows = int(ep.height)
  let terrain = ep.terrain
  let t199 = ep.ticks.find(t => t.tick == 199)

  let xs = range(cols + 1).map(float)
  let ys = range(rows + 1).map(float)
  let xc = range(cols).map(c => c + 0.5)
  let yc = range(rows).map(r => r + 0.5)

  let row-grid(flat-vals) = range(rows).map(r => range(cols).map(
    c => flat-vals.at(r * cols + c),
  ))
  let z-elev = row-grid(terrain.map(t => float(t.mean_elevation_m) / 1000.0))
  let z-srf = row-grid(t199.cells.map(c => float(c.hetero_pop)))

  let max-wind = calc.max(
    1.0,
    ..t199.cells.map(c => {
      let e = float(c.wind_east_ms)
      let n = float(c.wind_north_ms)
      calc.sqrt(e * e + n * n)
    }),
  )
  let wind-dirs = range(rows).map(r => range(cols).map(c => {
    let cell = t199.cells.at(r * cols + c)
    (float(cell.wind_east_ms) / max-wind, -float(cell.wind_north_ms) / max-wind)
  }))

  let elev-map = (
    rgb("#93C5FD"),
    rgb("#BBF7D0"),
    rgb("#FDE047"),
    rgb("#B45309"),
  )
  let pop-map = (rgb("#F8FAFC"), rgb("#CBD5E1"), rgb("#60A5FA"), rgb("#0072B2"))

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      {
        let e-mesh = lq.colormesh(xs, ys, z-elev, map: elev-map)
        grid(
          columns: (1fr, auto),
          gutter: 3pt,
          lq.diagram(
            width: 5.75cm,
            height: 3.9cm,
            margin: 0%,
            title: [(a) Elevation (km) & Wind Field (`t=199`)],
            xaxis: (ticks: none, subticks: none),
            yaxis: (inverted: true, ticks: none, subticks: none),
            grid: none,
            e-mesh,
            lq.quiver(
              xc,
              yc,
              wind-dirs,
              scale: 0.72,
              color: pal-dark,
              stroke: 0.7pt,
            ),
          ),
          lq.colorbar(e-mesh, height: 3.9cm, thickness: 2.2mm, label: text(
            size: 6.2pt,
          )[km]),
        )
      },
      {
        let p-mesh = lq.colormesh(xs, ys, z-srf, map: pop-map)
        grid(
          columns: (1fr, auto),
          gutter: 3pt,
          lq.diagram(
            width: 5.75cm,
            height: 3.9cm,
            margin: 0%,
            title: [(b) Consumer Biomass & Richness (`t=199`)],
            xaxis: (ticks: none, subticks: none),
            yaxis: (inverted: true, ticks: none, subticks: none),
            grid: none,
            p-mesh,
            ..for r in range(rows) {
              for c in range(cols) {
                let cell = t199.cells.at(r * cols + c)
                let txt = if float(cell.hetero_pop) >= 1.0 {
                  str(cell.local_richness)
                } else { "-" }
                (
                  lq.place(c + 0.5, r + 0.5, text(
                    size: 5.5pt,
                    weight: "semibold",
                    fill: pal-dark,
                  )[#txt]),
                )
              }
            },
          ),
          lq.colorbar(p-mesh, height: 3.9cm, thickness: 2.2mm, label: text(
            size: 6.2pt,
          )[Biomass]),
        )
      },
    )
  ]
}
