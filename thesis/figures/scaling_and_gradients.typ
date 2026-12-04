#import "common.typ": *

#let scaling-and-gradients(
  evo-data: json("/experiments/evolution_eval/summary.json"),
  ana-data: json("/experiments/methods_eval/analytical_validation.json"),
) = {
  let benches = evo-data.benchmarks
  let traj = ana-data.lande_d29.trajectory
  let ticks = traj.map(r => float(r.tick))

  // Left panel: bar chart of parallel speedup across grid sizes & modes
  let bar-panel(width: 222pt, height: 175pt) = {
    let pad-l = 104pt
    let pad-r = 36pt
    let pad-t = 22pt
    let pad-b = 24pt
    let gw = width - pad-l - pad-r
    let gh = height - pad-t - pad-b
    let n = benches.len()
    let row-h = gh / n
    let max-sp = calc.max(5.5, ..benches.map(b => float(b.speedup)))

    box(width: width, height: height)[
      #place(
        top + left,
        dx: 0pt,
        dy: 2pt,
        box(width: width)[#align(center)[#text(
          size: 8.3pt,
          weight: "bold",
          fill: pal-dark,
        )[(a) Sequential vs. rayon Speedup]]],
      )
      #place(
        top + left,
        dx: pad-l,
        dy: pad-t,
        rect(
          width: gw,
          height: gh,
          fill: pal-panel,
          stroke: 0.7pt + pal-border,
        ),
      )
      // 1.0x reference line
      #let x1 = pad-l + (1.0 / max-sp) * gw
      #place(
        top + left,
        line(start: (x1, pad-t), end: (x1, pad-t + gh), stroke: (
          paint: pal-muted,
          thickness: 0.8pt,
          dash: "dashed",
        )),
      )

      #for (i, b) in benches.enumerate() {
        let cy = pad-t + (i + 0.5) * row-h
        let sp = float(b.speedup)
        let bw = (sp / max-sp) * gw
        let col = if not b.evolution_enabled {
          pal-sky
        } else if b.label.contains("SPSA") {
          pal-green
        } else {
          pal-blue
        }
        let short-lbl = b
          .label
          .replace("abiotic + ecology", "abiotic")
          .replace("full evolution", "evo")
        place(
          top + left,
          dx: 2pt,
          dy: cy - 4.5pt,
          box(width: pad-l - 6pt)[#align(right)[#text(
            size: 6.1pt,
            fill: pal-dark,
          )[#short-lbl]]],
        )
        place(
          top + left,
          dx: pad-l,
          dy: cy - row-h * 0.30,
          rect(
            width: bw,
            height: row-h * 0.60,
            fill: col,
            stroke: 0.4pt + pal-dark,
            radius: 1.5pt,
          ),
        )
        place(
          top + left,
          dx: pad-l + bw + 3pt,
          dy: cy - 4.2pt,
          text(
            size: 6.1pt,
            weight: "bold",
            fill: pal-dark,
          )[#calc.round(sp, digits: 2)x],
        )
      }
      #place(
        top + left,
        dx: pad-l,
        dy: pad-t + gh + 5pt,
        box(width: gw)[#align(center)[#text(
          size: 7.0pt,
          fill: pal-dark,
        )[Speedup (seq / par, 16x16 chunks)]]],
      )
    ]
  }

  grid(
    columns: (1fr, 1fr),
    gutter: 10pt,
    bar-panel(),
    line-plot(
      width: 215pt,
      height: 175pt,
      title: "(b) Lande Convergence (D = 29): FD vs. SPSA",
      x-label: "Simulation tick",
      y-label: "Optimal temp (K)",
      x-vals: ticks,
      series: (
        (
          label: "Target optimum (298 K)",
          vals: traj.map(r => float(r.target_temp_k)),
          color: pal-muted,
          dash: "dashed",
        ),
        (
          label: "Central FD (2D=58 evals)",
          vals: traj.map(r => float(r.fd_temp_k)),
          color: pal-blue,
          dash: none,
        ),
        (
          label: "SPSA (2 evals, 1.32x)",
          vals: traj.map(r => float(r.spsa_temp_k)),
          color: pal-green,
          dash: "dotted",
        ),
      ),
      y-min: 274.0,
      y-max: 300.0,
      legend-pos: "bottom-right",
      legend-width: 118pt,
    ),
  )
}
