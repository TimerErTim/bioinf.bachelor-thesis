#import "common.typ": *

#let architecture-pipeline() = {
  block(width: 100%)[
    #align(center)[#text(size: 9.2pt, weight: "bold", fill: pal-dark)[
      PBMA Hexagonal Architecture and Six-Phase Tick Pipeline
    ]]
    #v(4pt)
    #align(center)[
      #fl.diagram(
        spacing: (46pt, 10pt),
        node-shape: fl.shapes.rect,
        node-corner-radius: 5pt,
        node-inset: 5.5pt,
        edge-stroke: 0.9pt + pal-dark,
        fl.node(
          (0, 0),
          fl-node-card(
            [Core Kernel (`pbma-core`)],
            [
              Hardcoded abiotic CA physics (diffusion, pressure, wind, O#sub[3]/UV, greenhouse) \
              Population distributions ($overline(z)$, $sigma^2$, neutral drift), gene flow, Lande/SPSA & NJ phylogeny
            ],
            col: pal-blue,
            title-size: 8.0pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.15pt + pal-blue,
          width: 5.6cm,
          name: <kernel>,
        ),
        fl.node(
          (1, 0),
          fl-node-card(
            [Pluggable Adapters (`pbma-sim`)],
            [
              Biochemical env coupling (MTE + Tier-1 gates) & Biomechanical dispersal \
              Mechanistic ecology or rule-free non-DL RL (`Bilinear-NES`, `RFF-AC`, `Tile-Q`)
            ],
            col: pal-green,
            title-size: 8.0pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#ECFDF5"),
          stroke: 1.15pt + pal-green,
          width: 5.6cm,
          name: <adapters>,
        ),
        fl.edge(
          <adapters>,
          <kernel>,
          "->",
          label: text(size: 6.5pt, fill: pal-muted)[implements],
          label-side: center,
        ),
      )
    ]
    #v(6pt)
    #rect(
      width: 100%,
      radius: 5pt,
      fill: pal-panel,
      stroke: 0.8pt + pal-border,
      inset: (x: 6pt, y: 6pt),
    )[
      #align(center)[
        #fl.diagram(
          spacing: (6pt, 8pt),
          node-shape: fl.shapes.rect,
          node-corner-radius: 4pt,
          node-inset: 4pt,
          edge-stroke: 0.85pt + pal-dark,
          fl.node(
            (0, 0),
            fl-node-card(
              [Phase 1: Env],
              [CA diffusion, \ wind & O#sub[3]],
              col: pal-blue,
              title-size: 6.3pt,
              body-size: 5.8pt,
            ),
            fill: white,
            stroke: 1.0pt + pal-blue,
            width: 1.92cm,
            height: 1.38cm,
            name: <p1>,
          ),
          fl.node(
            (1, 0),
            fl-node-card(
              [Phase 2: Env#sym.times Bio],
              [Fitness $r$, share \ & microevo.],
              col: pal-green,
              title-size: 6.3pt,
              body-size: 5.8pt,
            ),
            fill: white,
            stroke: 1.0pt + pal-green,
            width: 1.92cm,
            height: 1.38cm,
            name: <p2>,
          ),
          fl.node(
            (2, 0),
            fl-node-card(
              [Phase 3: Bio#sym.times Bio],
              [Competition \ & predation],
              col: pal-orange,
              title-size: 6.3pt,
              body-size: 5.8pt,
            ),
            fill: white,
            stroke: 1.0pt + pal-orange,
            width: 1.92cm,
            height: 1.38cm,
            name: <p3>,
          ),
          fl.node(
            (3, 0),
            fl-node-card(
              [Phase 4: Move],
              [Dispersal flux \ & wind lift],
              col: pal-green,
              title-size: 6.3pt,
              body-size: 5.8pt,
            ),
            fill: white,
            stroke: 1.0pt + pal-green,
            width: 1.92cm,
            height: 1.38cm,
            name: <p4>,
          ),
          fl.node(
            (4, 0),
            fl-node-card(
              [Phase 5: Merge],
              [Gene flow, split \ & buffer swap],
              col: pal-blue,
              title-size: 6.3pt,
              body-size: 5.8pt,
            ),
            fill: white,
            stroke: 1.0pt + pal-blue,
            width: 1.92cm,
            height: 1.38cm,
            name: <p5>,
          ),
          fl.node(
            (5, 0),
            fl-node-card(
              [Phase 6: Log],
              [Strided CBOR v3 \ & CSV + RL step],
              col: pal-purple,
              title-size: 6.3pt,
              body-size: 5.8pt,
            ),
            fill: white,
            stroke: 1.0pt + pal-purple,
            width: 1.92cm,
            height: 1.38cm,
            name: <p6>,
          ),
          fl.edge(<p1>, <p2>, "->"),
          fl.edge(<p2>, <p3>, "->"),
          fl.edge(<p3>, <p4>, "->"),
          fl.edge(<p4>, <p5>, "->"),
          fl.edge(<p5>, <p6>, "->"),
        )
      ]
      #v(3pt)
      #align(center)[#text(size: 6.7pt, fill: pal-muted)[
        Phases 1--4 execute in $16 times 16$ spatial chunks reading only the frozen `front` grid; Phase 5 merges incoming demes and speciation in canonical row-major order for bit-identical sequential vs. parallel execution.
      ]]
    ]
  ]
}
