// Shared colors, Lilaq theme, Fletcher node helpers, and CetZ imports for thesis
// and presentation figures. Every component accepts custom sizes/data and uses
// root-relative JSON paths (requires `TYPST_ROOT=.`).
#import "@preview/lilaq:0.6.0" as lq
#import "@preview/fletcher:0.5.8" as fl
#import "@preview/cetz:0.5.2" as cetz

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

#let pbma-cycle = (
  pal-blue,
  pal-vermilion,
  pal-green,
  pal-orange,
  pal-purple,
  pal-sky,
)

#let pbma-lq-theme(body) = {
  show: lq.set-diagram(
    cycle: pbma-cycle,
    grid: (stroke: 0.5pt + pal-grid),
    xaxis: (tick-args: (stroke: 0.6pt + pal-border)),
    yaxis: (tick-args: (stroke: 0.6pt + pal-border)),
  )
  show: lq.set-spine(stroke: 0.75pt + pal-border)
  show: lq.set-title(pad: 0.45em)
  show: lq.set-legend(
    fill: rgb(255, 255, 255, 232),
    stroke: 0.6pt + pal-grid,
    radius: 3pt,
    pad: 4pt,
    dx: 0.4em,
    dy: 0.4em,
  )
  show lq.selector(lq.title): set text(
    size: 8.6pt,
    weight: "bold",
    fill: pal-dark,
  )
  show lq.selector(lq.label): set text(size: 7.5pt, fill: pal-dark)
  show lq.selector(lq.tick-label): set text(size: 6.8pt, fill: pal-muted)
  show lq.selector(lq.legend): set text(size: 6.8pt, fill: pal-dark)
  body
}

#let fl-node-card(
  title-txt,
  body-txt,
  col: pal-blue,
  fill-col: rgb("#EFF6FF"),
  title-size: 8.2pt,
  body-size: 6.8pt,
) = align(center)[
  #text(size: title-size, weight: "bold", fill: col)[#title-txt]
  #if body-txt != none {
    linebreak()
    v(-4pt)
    text(size: body-size, fill: pal-dark)[#body-txt]
  }
]
