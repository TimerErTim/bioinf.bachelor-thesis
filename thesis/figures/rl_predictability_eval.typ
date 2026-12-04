#import "common.typ": *

#let rl-predictability-eval(
  data: json("/experiments/methods_eval/rl_study.json"),
) = {
  let sweep = data.dimension_sweep
  let mat-rep = data.learned_interaction_matrix
  let mat = mat-rep.matrix
  let labels = mat-rep.labels
  let n-sp = labels.len()
  let dims = (4, 8, 16)

  let bilinear-pts = dims.map(d => {
    let row = sweep.find(r => r.algorithm == "Bilinear-NES" and r.dim == d)
    float(row.predictive_info)
  })
  let rff-pts = dims.map(d => {
    let row = sweep.find(r => r.algorithm == "RFF-ActorCritic" and r.dim == d)
    float(row.predictive_info)
  })
  let tile-pts = dims.map(d => {
    let row = sweep.find(r => r.algorithm == "TileCoded-Q" and r.dim == d)
    float(row.predictive_info)
  })

  let flat-m = mat.flatten().map(v => float(v))
  let max-abs = calc.max(0.005, calc.max(..flat-m.map(v => calc.abs(v))))
  let div-stops = (pal-vermilion, white, pal-blue)

  let matrix-panel(width: 215pt, height: 175pt) = {
    let pad-l = 30pt
    let pad-r = 8pt
    let pad-t = 22pt
    let pad-b = 24pt
    let gw = width - pad-l - pad-r
    let gh = height - pad-t - pad-b
    let cw = gw / n-sp
    let ch = gh / n-sp

    box(width: width, height: height)[
      #place(
        top + left,
        dx: 0pt,
        dy: 2pt,
        box(width: width)[#align(center)[#text(
          size: 8.3pt,
          weight: "bold",
          fill: pal-dark,
        )[(b) Learned Pairwise Matrix I(z_i, z_j) (D=8)]]],
      )
      #for r in range(n-sp) {
        place(
          top + left,
          dx: 2pt,
          dy: pad-t + (r + 0.5) * ch - 4pt,
          box(width: pad-l - 5pt)[#align(right)[#text(
            size: 6.2pt,
            fill: pal-dark,
          )[#labels.at(r)]]],
        )
        for c in range(n-sp) {
          let val = float(mat.at(r).at(c))
          let u = clamp01(0.5 + 0.5 * (val / max-abs))
          let bg = seq-color(u, div-stops)
          let x0 = pad-l + c * cw
          let y0 = pad-t + r * ch
          place(
            top + left,
            dx: x0,
            dy: y0,
            rect(width: cw, height: ch, fill: bg, stroke: 0.4pt + pal-grid),
          )
          place(
            top + left,
            dx: x0,
            dy: y0 + (ch - 5.5pt) * 0.5,
            box(width: cw)[#align(center)[#text(size: 5.1pt, fill: pal-dark)[
              #if r == c [0] else [#calc.round(val * 1000.0, digits: 1)]
            ]]],
          )
        }
      }
      #for c in range(n-sp) {
        place(
          top + left,
          dx: pad-l + c * cw,
          dy: pad-t + gh + 3pt,
          box(width: cw)[#align(center)[#text(
            size: 6.2pt,
            fill: pal-dark,
          )[#labels.at(c)]]],
        )
      }
      #place(
        top + left,
        dx: pad-l,
        dy: pad-t + gh + 13pt,
        box(width: gw)[#align(center)[#text(size: 6.2pt, fill: pal-muted)[
          Entries scaled x1000 (per-capita delta; unlabeled traits only)
        ]]],
      )
      #place(
        top + left,
        dx: pad-l,
        dy: pad-t,
        rect(width: gw, height: gh, fill: none, stroke: 0.8pt + pal-border),
      )
    ]
  }

  grid(
    columns: (1fr, 1fr),
    gutter: 10pt,
    line-plot(
      width: 215pt,
      height: 175pt,
      title: "(a) Predictive Info Across Unlabeled Dim D",
      x-label: "Unlabeled custom trait dim D",
      y-label: "Predictive Info (nats)",
      x-vals: dims.map(d => float(d)),
      series: (
        (
          label: "Bilinear-NES (10.8 us/cell)",
          vals: bilinear-pts,
          color: pal-blue,
          dash: none,
        ),
        (
          label: "RFF-ActorCritic (99.0 us)",
          vals: rff-pts,
          color: pal-green,
          dash: "dashed",
        ),
        (
          label: "TileCoded-Q (14.8 us)",
          vals: tile-pts,
          color: pal-orange,
          dash: "dotted",
        ),
      ),
      y-min: 0.0,
      y-max: 6.2,
      legend-pos: "top-right",
      legend-width: 118pt,
    ),
    matrix-panel(),
  )
}
