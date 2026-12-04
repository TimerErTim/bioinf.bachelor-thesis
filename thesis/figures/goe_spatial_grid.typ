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

  let xs = range(cols + 1).map(float)
  let ys = range(rows + 1).map(float)
  let xc = range(cols).map(c => c + 0.5)
  let yc = range(rows).map(r => r + 0.5)

  let row-grid(flat-vals) = range(rows).map(r => range(cols).map(
    c => flat-vals.at(r * cols + c),
  ))

  let z-terrain = row-grid(terrain.map(t => if t.mean_elevation_m > -100.0 {
    1.0
  } else { 0.0 }))
  let z-press = row-grid(tick199.cells.map(c => float(c.pressure_pa) / 1000.0))
  let z-o2 = row-grid(tick199.cells.map(c => float(c.o2)))
  let z-niche = row-grid(tick80.cells.map(c => {
    let dm = c.dominant_metabolism
    if dm == "Oxygenic" { 1.0 } else if dm == "Aerobic" { 2.0 } else { 0.0 }
  }))

  let max-wind = calc.max(
    1.0,
    ..tick199.cells.map(c => {
      let e = float(c.wind_east_ms)
      let n = float(c.wind_north_ms)
      calc.sqrt(e * e + n * n)
    }),
  )
  let wind-dirs = range(rows).map(r => range(cols).map(c => {
    let cell = tick199.cells.at(r * cols + c)
    // `yaxis: (inverted: true)` puts y=0 at top, so northward (+n) points toward -y.
    (float(cell.wind_east_ms) / max-wind, -float(cell.wind_north_ms) / max-wind)
  }))

  let terr-map = (rgb("#1E3A8A"), rgb("#7DD3FC"))
  let press-map = (
    rgb("#FFF7ED"),
    rgb("#FDBA74"),
    rgb("#EA580C"),
    rgb("#9A3412"),
  )
  let o2-map = (rgb("#F8FAFC"), rgb("#BAE6FD"), rgb("#38BDF8"), rgb("#0072B2"))
  let niche-map = (rgb("#FDE68A"), rgb("#86EFAC"), rgb("#93C5FD"))

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      // (a) Terrain & hydrothermal vents
      stack(
        dir: ttb,
        spacing: 3pt,
        lq.diagram(
          width: 6.3cm,
          height: 3.9cm,
          margin: 0%,
          title: [(a) Terrain Depth & Hydrothermal Vents],
          xaxis: (ticks: none, subticks: none),
          yaxis: (inverted: true, ticks: none, subticks: none),
          grid: none,
          lq.colormesh(xs, ys, z-terrain, min: 0.0, max: 1.0, map: terr-map),
          ..for r in range(rows) {
            for c in range(cols) {
              let flux = float(terrain.at(r * cols + c).hydrothermal_h2_flux)
              if flux > 0.05 {
                (
                  lq.place(c + 0.5, r + 0.5, circle(
                    radius: 2.0pt,
                    fill: pal-orange,
                    stroke: 0.5pt + white,
                  )),
                )
              }
            }
          },
        ),
        align(center)[
          #box(baseline: 15%, rect(
            width: 7pt,
            height: 7pt,
            fill: rgb("#1E3A8A"),
          )) #text(size: 6.2pt)[Deep ocean] #h(5pt)
          #box(baseline: 15%, rect(
            width: 7pt,
            height: 7pt,
            fill: rgb("#7DD3FC"),
          )) #text(size: 6.2pt)[Shallow shelf] #h(5pt)
          #box(baseline: 15%, circle(radius: 2.2pt, fill: pal-orange)) #text(
            size: 6.2pt,
          )[H#sub[2] vent]
        ],
      ),
      // (b) Pressure & wind field
      {
        let p-mesh = lq.colormesh(xs, ys, z-press, map: press-map)
        grid(
          columns: (1fr, auto),
          gutter: 3pt,
          lq.diagram(
            width: 5.75cm,
            height: 3.9cm,
            margin: 0%,
            title: [(b) Pressure (kPa) & Wind (`t=199`)],
            xaxis: (ticks: none),
            yaxis: (inverted: true, ticks: none),
            grid: none,
            p-mesh,
            lq.quiver(
              xc,
              yc,
              wind-dirs,
              scale: 0.72,
              color: pal-dark,
              stroke: 0.7pt,
            ),
          ),
          lq.colorbar(p-mesh, height: 3.9cm, thickness: 2.2mm, label: text(
            size: 6.2pt,
          )[kPa]),
        )
      },
      // (c) Atmospheric O2 column
      {
        let o-mesh = lq.colormesh(xs, ys, z-o2, map: o2-map)
        grid(
          columns: (1fr, auto),
          gutter: 3pt,
          lq.diagram(
            width: 5.75cm,
            height: 3.9cm,
            margin: 0%,
            title: [(c) Atmospheric O#sub[2] Plumes (`t=199`)],
            xaxis: (ticks: none),
            yaxis: (inverted: true, ticks: none),
            grid: none,
            o-mesh,
          ),
          lq.colorbar(o-mesh, height: 3.9cm, thickness: 2.2mm, label: text(
            size: 6.2pt,
          )[O#sub[2] mol]),
        )
      },
      // (d) Dominant niche & local richness at t=80
      stack(
        dir: ttb,
        spacing: 3pt,
        lq.diagram(
          width: 6.3cm,
          height: 3.9cm,
          margin: 0%,
          title: [(d) Dominant Niche & Richness $alpha_c$ (`t=80`)],
          xaxis: (ticks: none, subticks: none),
          yaxis: (inverted: true, ticks: none, subticks: none),
          grid: none,
          lq.colormesh(xs, ys, z-niche, min: 0.0, max: 2.0, map: niche-map),
          ..for r in range(rows) {
            for c in range(cols) {
              let rich = tick80.cells.at(r * cols + c).local_richness
              (
                lq.place(c + 0.5, r + 0.5, text(
                  size: 5.5pt,
                  weight: "semibold",
                  fill: pal-dark,
                )[#rich]),
              )
            }
          },
        ),
        align(center)[
          #box(baseline: 15%, rect(
            width: 7pt,
            height: 7pt,
            fill: rgb("#FDE68A"),
          )) #text(size: 6.2pt)[Methanogen] #h(5pt)
          #box(baseline: 15%, rect(
            width: 7pt,
            height: 7pt,
            fill: rgb("#86EFAC"),
          )) #text(size: 6.2pt)[Oxygenic] #h(5pt)
          #box(baseline: 15%, rect(
            width: 7pt,
            height: 7pt,
            fill: rgb("#93C5FD"),
          )) #text(size: 6.2pt)[Aerobic]
        ],
      ),
    )
  ]
}
