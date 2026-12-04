#import "common.typ": *

#let cell-tick-walkthrough() = {
  block(width: 100%)[
    #align(center)[#text(size: 9.2pt, weight: "bold", fill: pal-dark)[
      Single-Cell Dataflow Across One Tick (Reads Frozen Front Grid, Writes Back Buffer)
    ]]
    #v(4pt)
    #align(center)[
      #fl.diagram(
        spacing: (16pt, 16pt),
        node-shape: fl.shapes.rect,
        node-corner-radius: 5pt,
        node-inset: 6pt,
        edge-stroke: 0.9pt + pal-dark,
        fl.node(
          (0, 0),
          fl-node-card(
            [Frozen Cell Input],
            [Gases, $T$, UV, organic matter \ & species demes ($N_i, overline(z)_i, sigma^2_i$)],
            col: pal-muted,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: pal-panel,
          stroke: 1.0pt + pal-border,
          width: 4.1cm,
          name: <in>,
        ),
        fl.node(
          (1, 0),
          fl-node-card(
            [Phase 1: Abiotic Step],
            [Moore diffusion, wind, \ O#sub[3]/UV, CH#sub[4] oxidation, \ silicate weathering],
            col: pal-blue,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.1pt + pal-blue,
          width: 4.1cm,
          name: <abio>,
        ),
        fl.node(
          (2, 0),
          fl-node-card(
            [Phase 2: Env #sym.times Bio + Microevo],
            [Evaluate $r_("env")$ & fluxes, \ SPSA/FD Lande gradients \ $Delta mu_k prop sigma_k^2 partial r slash partial z_k$],
            col: pal-green,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#ECFDF5"),
          stroke: 1.1pt + pal-green,
          width: 4.1cm,
          name: <envbio>,
        ),
        fl.node(
          (2, 1),
          fl-node-card(
            [Phase 3: Prorate & Bio #sym.times Bio],
            [Proportional substrate cap, \ pairwise $r_("int")$ coupling, \ exponential clamp $[-2.5, 1.5]$],
            col: pal-orange,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#FFF7ED"),
          stroke: 1.1pt + pal-orange,
          width: 4.1cm,
          name: <biobio>,
        ),
        fl.node(
          (1, 1),
          fl-node-card(
            [Phase 4: Migration Flux],
            [Pressure gradient, habitat \ quality & aerodynamic lift \ emit directional flux],
            col: pal-green,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#ECFDF5"),
          stroke: 1.1pt + pal-green,
          width: 4.1cm,
          name: <mig>,
        ),
        fl.node(
          (0, 1),
          fl-node-card(
            [Phase 5: Merge, Prune & Split],
            [Gaussian gene flow \ $mu, sigma^2$, extinction floor, \ speciation & HGT],
            col: pal-blue,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.1pt + pal-blue,
          width: 4.1cm,
          name: <merge>,
        ),
        fl.edge(<in>, <abio>, "->"),
        fl.edge(<abio>, <envbio>, "->"),
        fl.edge(<envbio>, <biobio>, "->"),
        fl.edge(<biobio>, <mig>, "->"),
        fl.edge(<mig>, <merge>, "->"),
      )
    ]
  ]
}
