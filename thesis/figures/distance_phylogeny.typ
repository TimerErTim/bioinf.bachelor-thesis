#import "common.typ": *

#let guild-color(guild) = {
  if guild == "OxygenicPhototroph" { pal-green } else if (
    guild == "AnoxygenicPhototroph"
  ) { pal-sky } else if guild == "AnaerobicChemotroph" { pal-orange } else if (
    guild == "MicrobialHeterotroph"
  ) { pal-purple } else if guild == "AquaticMacrofauna" { pal-blue } else if (
    guild == "TerrestrialMacrofauna"
  ) { pal-vermilion } else { pal-muted }
}

#let render-phylogram-panel(
  nodes,
  title: "",
  unit-label: "Distance",
  w-cm: 5.0,
  h-cm: 7.4,
) = {
  let max-x = calc.max(1e-6, ..nodes.map(n => float(n.x)))
  let ys = nodes.filter(n => n.label != none).map(n => float(n.y))
  let max-y = if ys.len() > 1 { calc.max(..ys) } else { 1.0 }

  let mx(v) = (float(v) / max-x) * w-cm
  let my(v) = if max-y <= 0.0 { 0.5 * h-cm } else {
    (1.0 - float(v) / max-y) * h-cm
  }

  let scale-len = {
    let raw = max-x * 0.25
    if raw >= 1.0 { calc.round(raw, digits: 1) } else if raw >= 0.05 {
      calc.round(raw, digits: 2)
    } else { calc.round(raw, digits: 3) }
  }
  let scale-cm = (scale-len / max-x) * w-cm
  let placed-labels = ()

  block(width: 100%)[
    #align(center)[#text(size: 8.2pt, weight: "bold", fill: pal-dark)[#title]]
    #v(2pt)
    #align(center)[
      #cetz.canvas(length: 1cm, {
        import cetz.draw: *
        rect(
          (0, -0.15),
          (w-cm, h-cm + 0.15),
          fill: pal-panel,
          stroke: 0.6pt + pal-grid,
        )

        for n in nodes {
          let nx = mx(n.x)
          let ny = my(n.y)
          let col = if n.guild != none { guild-color(n.guild) } else {
            pal-dark
          }
          if n.parent != none {
            let p = nodes.at(int(n.parent))
            let px = mx(p.x)
            let py = my(p.y)
            line((px, py), (px, ny), stroke: 0.85pt + pal-border)
            line((px, ny), (nx, ny), stroke: 1.1pt + col)
          }
          if n.label != none {
            circle((nx, ny), radius: 0.055, fill: col, stroke: none)
            let lbl-y = ny
            let too-close = placed-labels.any(py => calc.abs(py - lbl-y) < 0.20)
            if not too-close or nodes.filter(k => k.label != none).len() <= 12 {
              placed-labels.push(lbl-y)
              content(
                (nx + 0.12, lbl-y),
                text(
                  size: if nodes.len() > 30 { 4.8pt } else { 5.8pt },
                  fill: pal-dark,
                )[#n.label],
                anchor: "west",
              )
            }
          }
        }

        // Scale bar
        let sy = -0.45
        line((0, sy), (scale-cm, sy), stroke: 1.3pt + pal-dark)
        line((0, sy - 0.09), (0, sy + 0.09), stroke: 0.9pt + pal-dark)
        line(
          (scale-cm, sy - 0.09),
          (scale-cm, sy + 0.09),
          stroke: 0.9pt + pal-dark,
        )
        content(
          (scale-cm + 0.15, sy),
          text(size: 6.2pt, fill: pal-muted)[#scale-len #unit-label],
          anchor: "west",
        )
      })
    ]
  ]
}

#let distance-phylogeny(
  data: json("/experiments/methods_eval/phylogeny_study.json"),
) = {
  let dt-nj = data.rows.find(r => (
    r.scenario == "DeepTime (5000 ticks)"
      and r.metric == "Hellinger"
      and r.clustering == "NeighborJoining"
  ))
  let coph-dt = calc.round(float(dt-nj.cophenetic_r), digits: 3)

  // Bottom comparison: NJ vs UPGMA vs Random Null across GOE (200) and DeepTime (5000)
  let metrics = ("Hellinger", "VarianceScaledEuclidean", "Wasserstein2")
  let short-names = (
    [GOE\ $D_H$],
    [GOE\ $D_"VSE"$],
    [GOE\ $W_2$],
    [Deep\ $D_H$],
    [Deep\ $D_"VSE"$],
    [Deep\ $W_2$],
  )
  let combos = (
    ("GOE (200 ticks)", "Hellinger"),
    ("GOE (200 ticks)", "VarianceScaledEuclidean"),
    ("GOE (200 ticks)", "Wasserstein2"),
    ("DeepTime (5000 ticks)", "Hellinger"),
    ("DeepTime (5000 ticks)", "VarianceScaledEuclidean"),
    ("DeepTime (5000 ticks)", "Wasserstein2"),
  )
  let xs = range(combos.len()).map(float)
  let nj-vals = combos.map(((sc, m)) => float(
    data
      .rows
      .find(r => (
        r.scenario == sc and r.metric == m and r.clustering == "NeighborJoining"
      ))
      .cophenetic_r,
  ))
  let upgma-vals = combos.map(((sc, m)) => float(
    data
      .rows
      .find(r => r.scenario == sc and r.metric == m and r.clustering == "UPGMA")
      .cophenetic_r,
  ))
  let null-vals = combos.map(((sc, m)) => float(
    data
      .rows
      .find(r => (
        r.scenario == sc and r.metric == m and r.clustering == "NeighborJoining"
      ))
      .null_cophenetic_r_mean,
  ))

  pbma-lq-theme[
    #block(width: 100%)[
      #grid(
        columns: (1fr, 1fr),
        gutter: 8pt,
        render-phylogram-panel(
          data.deep_time_true_pheno_layout,
          title: [(a) Deep-Time True Tree (Phenotypic Path)],
          unit-label: "path",
          w-cm: 4.5,
          h-cm: 4.8,
        ),
        render-phylogram-panel(
          data.deep_time_nj_hellinger_layout,
          title: [(b) Deep-Time Hellinger NJ (r = #coph-dt)],
          unit-label: "D_H",
          w-cm: 4.5,
          h-cm: 4.8,
        ),
      )
      #v(4pt)
      #align(center)[
        #box(fill: pal-panel, stroke: 0.6pt + pal-grid, radius: 3pt, inset: (
          x: 8pt,
          y: 3.5pt,
        ))[
          #for (lbl, g) in (
            ("Anaer. Chemotroph", "AnaerobicChemotroph"),
            ("Anoxy. Phototroph", "AnoxygenicPhototroph"),
            ("Micro. Heterotroph", "MicrobialHeterotroph"),
          ) [
            #box(baseline: 18%, circle(radius: 2.3pt, fill: guild-color(g))) #h(
              2pt,
            ) #text(size: 6.3pt, fill: pal-dark)[#lbl] #h(7pt)
          ]
        ]
      ]
      #v(6pt)
      #align(center)[
        #lq.diagram(
          width: 13.4cm,
          height: 4.2cm,
          title: [(c) Cophenetic Correlation: Neighbor-Joining vs. UPGMA vs. 32-Permutation Null],
          ylabel: [Cophenetic $r$],
          ylim: (-0.16, 1.52),
          xaxis: (ticks: xs.zip(short-names), subticks: none),
          legend: (position: left + top),
          lq.bar(
            xs,
            nj-vals,
            offset: -0.24,
            width: 0.22,
            fill: pal-blue,
            label: [Neighbor-Joining],
          ),
          lq.bar(
            xs,
            upgma-vals,
            offset: 0.0,
            width: 0.22,
            fill: pal-orange,
            label: [UPGMA],
          ),
          lq.bar(
            xs,
            null-vals,
            offset: 0.24,
            width: 0.22,
            fill: pal-muted.lighten(30%),
            label: [Random-tree null],
          ),
        )
      ]
    ]
  ]
}
