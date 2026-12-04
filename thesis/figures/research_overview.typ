#import "common.typ": *

#let research-overview() = {
  block(width: 100%)[
    #align(center)[#text(size: 9.2pt, weight: "bold", fill: pal-dark)[
      Two-Stage Research Architecture Connecting Questions, Methods, and Hypotheses
    ]]
    #v(4pt)
    #align(center)[
      #fl.diagram(
        spacing: (10pt, 12pt),
        node-corner-radius: 5pt,
        node-inset: 6pt,
        edge-stroke: 0.9pt + pal-dark,
        // Column 0: Research Questions
        fl.node(
          (0, 0),
          fl-node-card(
            "RQ1: PBMA Scale & Determinism",
            [Chunked spatial CA \ + bit-reproducibility],
            col: pal-blue,
            title-size: 7.8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.1pt + pal-blue,
          name: <rq1>,
        ),
        fl.node(
          (0, 1),
          fl-node-card(
            "RQ2: Universal Evolution",
            [MTE parameter reduction, \ GOE, exaptation & phylogeny],
            col: pal-blue,
            title-size: 7.8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.1pt + pal-blue,
          name: <rq2>,
        ),
        fl.node(
          (0, 2),
          fl-node-card(
            "RQ3: Learned Interaction Ports",
            [Pretrained Laya vs. rule-free \ predictability RL],
            col: pal-blue,
            title-size: 7.8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.1pt + pal-blue,
          name: <rq3>,
        ),
        // Column 1: Stage 1 & Stage 2
        fl.node(
          (1.6, 0.35),
          fl-node-card(
            "Stage 1: Pretrained Decision Model",
            [Typed cell queries (`laya-rs`) \ Zero-shot, fine-tuning & RF distillation \ $arrow.r$ latency, calibration & label limits],
            col: pal-vermilion,
            title-size: 8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#FFF7ED"),
          stroke: 1.1pt + pal-vermilion,
          name: <s1>,
        ),
        fl.node(
          (1.6, 1.7),
          fl-node-card(
            "Stage 2: Universal Kernel + Unlabeled RL",
            [8 MTE base params, 13 universal traits, closed geochemistry \ NJ Hellinger phylogeny + `Bilinear-NES` / `RFF-AC` / `Tile-Q` \ driven by homeostatic + predictive-information rewards],
            col: pal-green,
            title-size: 8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#ECFDF5"),
          stroke: 1.1pt + pal-green,
          name: <s2>,
        ),
        fl.edge(
          <s1>,
          <s2>,
          "-->",
          label: text(size: 6.5pt, fill: pal-muted)[motivates],
          label-side: left,
        ),
        // Column 2: Hypotheses
        fl.node(
          (3.2, 0.2),
          fl-node-card(
            "H1 & H2: Spatial Sorting",
            [Hyperoptimal $beta -> 1$ \ Harsh $beta >> 1$],
            col: pal-purple,
            title-size: 7.8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#FDF2F8"),
          stroke: 1.0pt + pal-purple,
          name: <h12>,
        ),
        fl.node(
          (3.2, 1.1),
          fl-node-card(
            "H3: Global Richness",
            [Higher $gamma$ under \ hyperoptimal conditions],
            col: pal-purple,
            title-size: 7.8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#FDF2F8"),
          stroke: 1.0pt + pal-purple,
          name: <h3node>,
        ),
        fl.node(
          (3.2, 2.0),
          fl-node-card(
            "H4: Model Transfer vs. RL",
            [Stage 1 partial transfer \ vs. PI-RL coexistence],
            col: pal-purple,
            title-size: 7.8pt,
            body-size: 6.5pt,
          ),
          fill: rgb("#FDF2F8"),
          stroke: 1.0pt + pal-purple,
          name: <h4node>,
        ),
        fl.edge(<rq1>, <s2>, "->"),
        fl.edge(<rq2>, <s2>, "->"),
        fl.edge(<rq3>, <s1>, "->"),
        fl.edge(<rq3>, <s2>, "->"),
        fl.edge(<s2>, <h12>, "->"),
        fl.edge(<s2>, <h3node>, "->"),
        fl.edge(<s1>, <h4node>, "->"),
        fl.edge(<s2>, <h4node>, "->"),
      )
    ]
  ]
}
