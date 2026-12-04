#import "common.typ": *

#let rl-predictability-loop() = {
  block(width: 100%)[
    #align(center)[#text(size: 9.2pt, weight: "bold", fill: pal-dark)[
      Online RLS Predictive-Information Loop Over Arbitrary Unlabeled Species Traits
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
            [Step 1: Unlabeled Encoder],
            [9 env scalars + bounded \ traits $bold(z)_i, bold(z)_j in [-1, 1]^D$],
            col: pal-blue,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#EFF6FF"),
          stroke: 1.1pt + pal-blue,
          width: 4.1cm,
          name: <enc>,
        ),
        fl.node(
          (1, 0),
          fl-node-card(
            [Step 2: RL Interaction Policy],
            [`Bilinear-NES`, `RFF-AC` or `Tile-Q` \ outputs $a_"uptake", a_"sym", a_"skew"$],
            col: pal-green,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#ECFDF5"),
          stroke: 1.1pt + pal-green,
          width: 4.5cm,
          name: <pol>,
        ),
        fl.node(
          (2, 0),
          fl-node-card(
            [Step 3: Thermodynamic Floor],
            [Clamps uptake $eta <= 0.35$, \ enforces basal cost \ & trophic mass balance],
            col: pal-vermilion,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#FFF7ED"),
          stroke: 1.1pt + pal-vermilion,
          width: 4.1cm,
          name: <floor>,
        ),
        fl.node(
          (2, 1),
          fl-node-card(
            [Step 4: World Tick Rollout],
            [Observe next log-biomass \ targets $(Delta_"peer", Delta_"self")$ \ & persistence $u_"homeo"(N_i)$],
            col: pal-dark,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: pal-panel,
          stroke: 1.0pt + pal-border,
          width: 4.1cm,
          name: <world>,
        ),
        fl.node(
          (0.6, 1),
          fl-node-card(
            [Step 5: SPD Sherman--Morrison RLS Predictor],
            [Updates covariance $P$ (scalar contraction + isotropic leak), \ computes Predictive Information $I_"pred"$ & $R^2$ $arrow.r$ reward $R_t$],
            col: pal-purple,
            title-size: 7.6pt,
            body-size: 6.3pt,
          ),
          fill: rgb("#FDF2F8"),
          stroke: 1.1pt + pal-purple,
          width: 7.0cm,
          name: <rls>,
        ),
        fl.edge(<enc>, <pol>, "->"),
        fl.edge(<pol>, <floor>, "->"),
        fl.edge(<floor>, <world>, "->"),
        fl.edge(<world>, <rls>, "->"),
        fl.edge(
          <rls>,
          <pol>,
          "-->",
          label: text(size: 6.4pt, fill: pal-purple)[NES / AC / TD update],
          label-side: left,
        ),
      )
    ]
  ]
}
