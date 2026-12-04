#import "common.typ": *

#let guild-color(guild) = {
  if guild == "OxygenicPhototroph" {
    pal-green
  } else if guild == "AnoxygenicPhototroph" {
    pal-sky
  } else if guild == "AnaerobicChemotroph" {
    pal-orange
  } else if guild == "MicrobialHeterotroph" {
    pal-purple
  } else if guild == "AquaticMacrofauna" {
    pal-blue
  } else if guild == "TerrestrialMacrofauna" {
    pal-vermilion
  } else if guild == "EndothermicFlier" {
    rgb("#0F766E")
  } else {
    pal-muted
  }
}

#let render-phylogram-panel(
  nodes,
  title: "",
  unit-label: "Distance",
  width: 222pt,
  height: 295pt,
) = {
  let pad-t = 22pt
  let pad-b = 26pt
  let pad-l = 10pt
  let pad-r = 96pt
  let pw = width - pad-l - pad-r
  let ph = height - pad-t - pad-b

  let max-x = calc.max(1e-6, ..nodes.map(n => float(n.x)))
  let ys = nodes.filter(n => n.label != none).map(n => float(n.y))
  let max-y = if ys.len() > 1 { calc.max(..ys) } else { 1.0 }

  let mx(v) = pad-l + (float(v) / max-x) * pw
  let my(v) = if max-y <= 0.0 {
    pad-t + ph * 0.5
  } else {
    pad-t + (float(v) / max-y) * ph
  }

  let scale-len = {
    let raw = max-x * 0.25
    if raw >= 1.0 {
      calc.round(raw, digits: 1)
    } else if raw >= 0.05 {
      calc.round(raw, digits: 2)
    } else {
      calc.round(raw, digits: 3)
    }
  }
  let scale-px = (scale-len / max-x) * pw

  box(width: width, height: height)[
    #place(
      top + left,
      dx: 0pt,
      dy: 2pt,
      box(width: width)[#align(center)[#text(
        size: 8.2pt,
        weight: "bold",
        fill: pal-dark,
      )[#title]]],
    )
    #place(
      top + left,
      dx: pad-l,
      dy: pad-t,
      rect(width: pw, height: ph, fill: pal-panel, stroke: 0.6pt + pal-grid),
    )

    #for n in nodes {
      let nx = mx(n.x)
      let ny = my(n.y)
      let col = if n.guild != none { guild-color(n.guild) } else { pal-dark }
      if n.parent != none {
        let p = nodes.at(int(n.parent))
        let px = mx(p.x)
        let py = my(p.y)
        place(top + left, line(
          start: (px, py),
          end: (px, ny),
          stroke: 0.9pt + pal-border,
        ))
        place(top + left, line(
          start: (px, ny),
          end: (nx, ny),
          stroke: 1.15pt + col,
        ))
      }
      if n.label != none {
        place(
          top + left,
          dx: nx - 1.6pt,
          dy: ny - 1.6pt,
          circle(radius: 1.6pt, fill: col),
        )
        place(
          top + left,
          dx: nx + 3.5pt,
          dy: ny - 3.2pt,
          text(size: 5.3pt, fill: pal-dark)[#n.label],
        )
      }
    }

    // Scale bar at bottom left
    #place(
      top + left,
      dx: pad-l,
      dy: pad-t + ph + 10pt,
      line(start: (0pt, 0pt), end: (scale-px, 0pt), stroke: 1.4pt + pal-dark),
    )
    #place(
      top + left,
      dx: pad-l,
      dy: pad-t + ph + 4pt,
      line(start: (0pt, 3pt), end: (0pt, 9pt), stroke: 1.0pt + pal-dark),
    )
    #place(
      top + left,
      dx: pad-l + scale-px,
      dy: pad-t + ph + 4pt,
      line(start: (0pt, 3pt), end: (0pt, 9pt), stroke: 1.0pt + pal-dark),
    )
    #place(
      top + left,
      dx: pad-l + scale-px + 5pt,
      dy: pad-t + ph + 6.5pt,
      text(size: 6.4pt, fill: pal-muted)[#scale-len #unit-label],
    )
  ]
}

#let distance-phylogeny(
  data: json("/experiments/methods_eval/phylogeny_study.json"),
) = {
  let nj-row = data.rows.find(r => (
    r.scenario == "DeepTime (5000 ticks)"
      and r.metric == "Hellinger"
      and r.clustering == "NeighborJoining"
  ))
  let coph = calc.round(float(nj-row.cophenetic_r), digits: 3)

  block(width: 100%)[
    #grid(
      columns: (1fr, 1fr),
      gutter: 8pt,
      render-phylogram-panel(
        data.deep_time_true_pheno_layout,
        title: "(a) True Genealogy (Phenotypic Path)",
        unit-label: "trait path",
      ),
      render-phylogram-panel(
        data.deep_time_nj_hellinger_layout,
        title: [(b) Hellinger NJ Tree (r = #coph)],
        unit-label: "Hellinger D_H",
      ),
    )
    #v(2pt)
    #align(center)[
      #box(
        fill: pal-panel,
        stroke: 0.6pt + pal-grid,
        radius: 3pt,
        inset: (x: 8pt, y: 4pt),
      )[
        #for (lbl, g) in (
          ("Anaer. Chemotroph", "AnaerobicChemotroph"),
          ("Anoxy. Photo", "AnoxygenicPhototroph"),
          ("Oxy. Photo", "OxygenicPhototroph"),
          ("Micro. Heterotroph", "MicrobialHeterotroph"),
          ("Aquatic Macro", "AquaticMacrofauna"),
        ) [
          #box(baseline: 18%, circle(radius: 2.3pt, fill: guild-color(g)))
          #h(2pt)
          #text(size: 6.4pt, fill: pal-dark)[#lbl]
          #h(7pt)
        ]
      ]
    ]
  ]
}
