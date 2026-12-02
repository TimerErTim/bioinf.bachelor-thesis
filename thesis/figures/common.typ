// Shared colors, formatting, and native Typst drawing primitives for thesis
// and presentation figures. Every component accepts custom sizes/data and uses
// root-relative JSON paths (requires `TYPST_ROOT=.`).

#let pal-blue = rgb("#0072B2")
#let pal-vermilion = rgb("#D55E00")
#let pal-green = rgb("#009E73")
#let pal-orange = rgb("#E69F00")
#let pal-purple = rgb("#CC79A7")
#let pal-sky = rgb("#56B4E9")
#let pal-dark = rgb("#1E293B")
#let pal-muted = rgb("#64748B")
#let pal-grid = rgb("#E2E8F0")
#let pal-border = rgb("#94A3B8")
#let pal-panel = rgb("#F8FAFC")

#let fmt-tick(val, span) = {
  if span < 0.05 {
    str(calc.round(val, digits: 3))
  } else if span < 4.0 {
    str(calc.round(val, digits: 2))
  } else if calc.abs(val) < 50 {
    str(calc.round(val, digits: 1))
  } else {
    str(calc.round(val, digits: 0))
  }
}

#let clamp01(t) = calc.min(1.0, calc.max(0.0, t))

#let seq-color(t, stops) = {
  let u = clamp01(t)
  let n = stops.len()
  if n == 1 { return stops.at(0) }
  let scaled = u * (n - 1)
  let idx = calc.min(n - 2, calc.floor(scaled))
  let frac = (scaled - idx) * 100%
  color.mix((stops.at(idx), 100% - frac), (stops.at(idx + 1), frac))
}

#let arrow-head(tip-x, tip-y, ux, uy, size: 4.5pt, col: pal-dark) = {
  let back-x = tip-x - ux * size
  let back-y = tip-y - uy * size
  let px = -uy * (size * 0.48)
  let py = ux * (size * 0.48)
  place(
    top + left,
    polygon(
      fill: col,
      (tip-x, tip-y),
      (back-x + px, back-y + py),
      (back-x - px, back-y - py),
    ),
  )
}

#let line-plot(
  width: 225pt,
  height: 175pt,
  title: "",
  x-label: "Tick",
  y-label: "",
  x-vals: (),
  series: (),
  y-min: auto,
  y-max: auto,
  legend-pos: "top-right",
  legend-width: 112pt,
) = {
  let pad-l = 42pt
  let pad-r = 8pt
  let pad-t = 20pt
  let pad-b = 28pt
  let gw = width - pad-l - pad-r
  let gh = height - pad-t - pad-b

  let flat-y = series.map(s => s.vals).flatten()
  let lo-y = if y-min == auto { calc.min(..flat-y) } else { y-min }
  let hi-y = if y-max == auto { calc.max(..flat-y) } else { y-max }
  let span-y = if hi-y > lo-y { hi-y - lo-y } else { 1.0 }
  let hi-y = lo-y + span-y

  let lo-x = calc.min(..x-vals)
  let hi-x-raw = calc.max(..x-vals)
  let span-x = if hi-x-raw > lo-x { hi-x-raw - lo-x } else { 1.0 }

  let mx(v) = pad-l + ((v - lo-x) / span-x) * gw
  let my(v) = {
    let cl = calc.min(calc.max(v, lo-y), hi-y)
    pad-t + gh - ((cl - lo-y) / span-y) * gh
  }

  box(width: width, height: height)[
    // Plot backdrop
    #place(
      top + left,
      dx: pad-l,
      dy: pad-t,
      rect(width: gw, height: gh, fill: pal-panel, stroke: 0.7pt + pal-border),
    )

    // Title
    #place(
      top + left,
      dx: pad-l,
      dy: 3pt,
      box(width: gw)[#align(center)[#text(
        size: 8.5pt,
        weight: "bold",
        fill: pal-dark,
      )[#title]]],
    )

    // Horizontal grid & Y tick labels
    #for i in range(5) {
      let frac = i / 4.0
      let val = lo-y + frac * span-y
      let yy = pad-t + gh - frac * gh
      place(
        top + left,
        line(
          start: (pad-l, yy),
          end: (pad-l + gw, yy),
          stroke: 0.5pt + pal-grid,
        ),
      )
      place(
        top + left,
        dx: 0pt,
        dy: yy - 4pt,
        box(width: pad-l - 4pt)[#align(right)[#text(
          size: 6.8pt,
          fill: pal-muted,
        )[#fmt-tick(val, span-y)]]],
      )
    }

    // Vertical grid & X tick labels
    #for i in range(5) {
      let frac = i / 4.0
      let val = lo-x + frac * span-x
      let xx = pad-l + frac * gw
      place(
        top + left,
        line(
          start: (xx, pad-t),
          end: (xx, pad-t + gh),
          stroke: 0.5pt + pal-grid,
        ),
      )
      place(
        top + left,
        dx: xx - 16pt,
        dy: pad-t + gh + 3pt,
        box(width: 32pt)[#align(center)[#text(
          size: 6.8pt,
          fill: pal-muted,
        )[#calc.round(val, digits: 0)]]],
      )
    }

    // Axis labels
    #place(
      top + left,
      dx: pad-l,
      dy: height - 10pt,
      box(width: gw)[#align(center)[#text(
        size: 7.5pt,
        fill: pal-dark,
      )[#x-label]]],
    )
    #if y-label != "" {
      place(
        top + left,
        dx: 2pt,
        dy: pad-t,
        box(width: 11pt, height: gh)[
          #align(center + horizon)[
            #rotate(-90deg, reflow: true)[#text(
              size: 7.4pt,
              fill: pal-dark,
            )[#y-label]]
          ]
        ],
      )
    }

    // Series curves
    #for s in series {
      let st = (paint: s.color, thickness: 1.4pt, cap: "round")
      if "dash" in s and s.dash != none {
        st = (paint: s.color, thickness: 1.4pt, dash: s.dash, cap: "round")
      }
      for idx in range(x-vals.len() - 1) {
        let p1 = (mx(x-vals.at(idx)), my(s.vals.at(idx)))
        let p2 = (mx(x-vals.at(idx + 1)), my(s.vals.at(idx + 1)))
        place(top + left, line(start: p1, end: p2, stroke: st))
      }
    }

    // Frame outline on top of grid lines
    #place(
      top + left,
      dx: pad-l,
      dy: pad-t,
      rect(width: gw, height: gh, fill: none, stroke: 0.8pt + pal-border),
    )

    // Legend
    #if series.len() > 0 {
      let leg-h = 8pt + series.len() * 11pt
      let lx = if legend-pos.contains("left") {
        pad-l + 5pt
      } else {
        pad-l + gw - legend-width - 5pt
      }
      let ly = if legend-pos.contains("mid") {
        pad-t + gh * 0.34
      } else if legend-pos.contains("bottom") {
        pad-t + gh - leg-h - 5pt
      } else {
        pad-t + 5pt
      }
      place(
        top + left,
        dx: lx,
        dy: ly,
        box(
          width: legend-width,
          height: leg-h,
          fill: rgb(255, 255, 255, 232),
          stroke: 0.6pt + pal-grid,
          radius: 3pt,
          inset: 4pt,
        )[
          #for (i, s) in series.enumerate() {
            let st = (paint: s.color, thickness: 1.5pt)
            if "dash" in s and s.dash != none {
              st = (paint: s.color, thickness: 1.5pt, dash: s.dash)
            }
            place(
              top + left,
              dx: 2pt,
              dy: 4pt + i * 11pt,
              line(start: (0pt, 0pt), end: (12pt, 0pt), stroke: st),
            )
            place(
              top + left,
              dx: 17pt,
              dy: 0.5pt + i * 11pt,
              text(size: 6.8pt, fill: pal-dark)[#s.label],
            )
          }
        ],
      )
    }
  ]
}

#let grid-heatmap(
  width: 225pt,
  height: 162pt,
  cols: 16,
  rows: 10,
  title: "",
  cell-color: idx => pal-panel,
  cell-label: none,
  wind-fn: none,
  marker-fn: none,
  legend-strip: none,
) = {
  let pad-t = 18pt
  let pad-b = if legend-strip == none { 6pt } else { 24pt }
  let pad-x = 6pt
  let cw = (width - pad-x * 2) / cols
  let ch = (height - pad-t - pad-b) / rows

  box(width: width, height: height)[
    #place(
      top + left,
      dx: pad-x,
      dy: 2pt,
      box(width: width - pad-x * 2)[#align(center)[#text(
        size: 8.2pt,
        weight: "bold",
        fill: pal-dark,
      )[#title]]],
    )
    #for r in range(rows) {
      for c in range(cols) {
        let idx = r * cols + c
        let x0 = pad-x + c * cw
        let y0 = pad-t + r * ch
        let bg = cell-color(idx)
        place(
          top + left,
          dx: x0,
          dy: y0,
          rect(
            width: cw,
            height: ch,
            fill: bg,
            stroke: 0.35pt + rgb(255, 255, 255, 110),
          ),
        )
        if cell-label != none {
          let txt = cell-label(idx)
          if txt != none {
            place(
              top + left,
              dx: x0,
              dy: y0 + (ch - 6.5pt) * 0.5,
              box(width: cw)[#align(center)[#text(
                size: 5.8pt,
                weight: "semibold",
                fill: pal-dark,
              )[#txt]]],
            )
          }
        }
        if marker-fn != none {
          marker-fn(idx, x0, y0, cw, ch)
        }
        if wind-fn != none {
          let wv = wind-fn(idx)
          let mag = calc.sqrt(wv.e * wv.e + wv.n * wv.n)
          if mag > 0.25 {
            let ux = wv.e / mag
            // Typst y grows downward, so northward wind (> 0) points upward (-uy).
            let uy = -wv.n / mag
            let scale = clamp01(mag / 40.0)
            let half-len = (calc.min(cw, ch) * 0.36) * (0.45 + 0.55 * scale)
            let cx = x0 + cw * 0.5
            let cy = y0 + ch * 0.5
            let sx = cx - ux * half-len
            let sy = cy - uy * half-len
            let ex = cx + ux * half-len
            let ey = cy + uy * half-len
            place(
              top + left,
              line(start: (sx, sy), end: (ex, ey), stroke: 0.85pt + pal-dark),
            )
            arrow-head(ex, ey, ux, uy, size: 2.7pt, col: pal-dark)
          }
        }
      }
    }
    #place(
      top + left,
      dx: pad-x,
      dy: pad-t,
      rect(
        width: cw * cols,
        height: ch * rows,
        fill: none,
        stroke: 0.8pt + pal-border,
      ),
    )
    #if legend-strip != none {
      place(
        top + left,
        dx: pad-x,
        dy: pad-t + ch * rows + 4pt,
        box(width: cw * cols, height: pad-b - 4pt)[#legend-strip],
      )
    }
  ]
}

#let colorbar(low-label, high-label, stops, mid-label: none) = {
  let steps = 16
  box(width: 100%, height: 18pt)[
    #place(
      top + left,
      dx: 36pt,
      dy: 0pt,
      box(width: 100% - 72pt, height: 6pt, stroke: 0.5pt + pal-border)[
        #for i in range(steps) {
          let frac = i / (steps - 1)
          place(
            top + left,
            dx: (i / steps) * 100%,
            dy: 0pt,
            rect(
              width: 100% / steps + 0.5pt,
              height: 6pt,
              fill: seq-color(frac, stops),
              stroke: none,
            ),
          )
        }
      ],
    )
    #place(top + left, dx: 0pt, dy: -1pt, text(
      size: 6.4pt,
      fill: pal-muted,
    )[#low-label])
    #place(top + right, dx: 0pt, dy: -1pt, text(
      size: 6.4pt,
      fill: pal-muted,
    )[#high-label])
    #if mid-label != none {
      place(
        top + left,
        dx: 30pt,
        dy: 7.5pt,
        box(width: 100% - 60pt)[#align(center)[#text(
          size: 6.2pt,
          fill: pal-muted,
        )[#mid-label]]],
      )
    }
  ]
}
