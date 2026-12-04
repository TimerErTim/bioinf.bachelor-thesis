#import "common.typ": *

#let speciation-flowchart() = {
  block(width: 100%)[
    #align(center)[#text(size: 9.2pt, weight: "bold", fill: pal-dark)[
      Speciation, Sibling Deduplication, and Genetic Compatibility Decision Flow
    ]]
    #v(4pt)
    #align(center)[
      #fl.diagram(
        spacing: (18pt, 20pt),
        node-shape: fl.shapes.rect,
        node-corner-radius: 5pt,
        node-inset: 6pt,
        edge-stroke: 0.9pt + pal-dark,
        fl.node(
          (0, 0),
          fl-node-card(
            [Deme Biomass Check],
            [$N_i >= N_("split")$ and \ live count $< gamma_("cap")$?],
            col: pal-dark,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: pal-panel,
          stroke: 1.0pt + pal-border,
          width: 3.9cm,
          name: <chk>,
        ),
        fl.node(
          (1, 0),
          fl-node-card(
            [Allopatric Drift],
            [$d_("func") + w_"n" d_("neut") >= theta_"spec"$?],
            col: pal-blue,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.1pt + pal-blue,
          width: 4.2cm,
          name: <allo>,
        ),
        fl.node(
          (2, 0),
          fl-node-card(
            [Disruptive Selection],
            [$sigma_k^2 slash s_k^2 >= theta_"var"$ \ along core or custom axis $k$?],
            col: pal-vermilion,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#FFF7ED"),
          stroke: 1.1pt + pal-vermilion,
          width: 4.2cm,
          name: <disr>,
        ),
        fl.node(
          (1.5, 1),
          fl-node-card(
            [Merge Sibling or Fork Daughter],
            [Match existing tick sibling or spawn new node \ in `PhylogeneticTree`; transfer split biomass & variance],
            col: pal-green,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#ECFDF5"),
          stroke: 1.1pt + pal-green,
          width: 6.8cm,
          name: <fork>,
        ),
        fl.node(
          (0, 1),
          fl-node-card(
            [Compatibility Regime],
            [$d_"patristic" + d_"gene"$ \ $arrow.r$ Same / HGT / Hybrid / Isolated],
            col: pal-purple,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#FDF2F8"),
          stroke: 1.1pt + pal-purple,
          width: 4.2cm,
          name: <compat>,
        ),
        fl.edge(<chk>, <allo>, "->", label: text(size: 6.4pt)[yes]),
        fl.edge(<allo>, <disr>, "->", label: text(size: 6.4pt)[no]),
        fl.edge(
          <allo>,
          <fork>,
          "->",
          label: text(size: 6.4pt)[yes],
          label-side: right,
        ),
        fl.edge(
          <disr>,
          <fork>,
          "->",
          label: text(size: 6.4pt)[yes],
          label-side: left,
        ),
        fl.edge(
          <chk>,
          <compat>,
          "->",
          label: text(size: 6.4pt)[else],
          label-side: right,
        ),
        fl.edge(<fork>, <compat>, "->"),
      )
    ]
  ]
}
