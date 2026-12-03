#import "libs/sanor/lib.typ" as sr
#import "libs/gh-template.typ" as gh
#import "@preview/cetz:0.5.2" as cetz

#let handout = eval(sys.inputs.at("x-handout", default: "false"))
#let title = sys.inputs.at(
  "title",
  default: "A population-based multi-agent framework for simulating large-scale evolution dynamics with decision models in discrete environments",
)
#let bib = bibliography("../bib.yaml", title: none, style: "apa")
#let (slide, scene) = sr.set-option(handout: handout)

#let presentation-date = datetime(year: 2026, month: 12, day: 03)
#set document(
  title: title + ": Midterm Presentation",
  author: "Tim Peko",
  date: presentation-date,
  keywords: (
    "midterm",
    "presentation",
    "simulation framework",
    "decision models",
    "bioinformatics",
    "fhooe",
    "hagenberg",
    "bachelor-thesis",
  ),
)

#show: gh.register.with(
  accent: "green",
  density: "compact",
  title: [
    #set text(size: 16pt)
    #title
  ],
  bib: bib,
)

// ------------------------------------------------------------
// Local UI helpers aligned with gh-template light palette
// ------------------------------------------------------------
#let pal = gh.gh-light
#let acc = gh.gh-accents
#let eval-data = json("data/midterm_eval.json")
#let ai-label = image("../assets/ai_label.png", height: 24pt)

#let card(
  heading,
  body,
  kicker: none,
  accent: acc.green.light,
  dashed: false,
  fill: pal.bg-canvas-subtle,
  inset: 14pt,
) = block(
  width: 100%,
  fill: fill,
  stroke: (
    paint: if dashed { pal.border-default } else { pal.border-muted },
    thickness: 1pt,
    dash: if dashed { "dashed" } else { "solid" },
  ),
  radius: 8pt,
  inset: inset,
)[
  #if kicker != none {
    text(
      font: ("JetBrains Mono", "DejaVu Sans Mono"),
      size: 13pt,
      weight: 700,
      fill: accent,
      tracking: 0.6pt,
      upper(kicker),
    )
    v(4pt)
  }
  #if heading != none {
    text(size: 20pt, weight: 700, fill: pal.fg-default, heading)
    v(6pt)
  }
  #set text(size: 17pt, fill: pal.fg-muted)
  #set par(leading: 0.48em)
  #body
]

#let callout(kind, color, body) = block(
  width: 100%,
  fill: pal.bg-canvas-subtle,
  stroke: (left: 4pt + color),
  radius: (right: 6pt),
  inset: (left: 16pt, right: 16pt, top: 10pt, bottom: 10pt),
)[
  #text(
    font: ("JetBrains Mono", "DejaVu Sans Mono"),
    size: 13pt,
    weight: 700,
    fill: color,
    tracking: 1pt,
    "▲ " + upper(kind),
  )
  #v(4pt)
  #set text(size: 17pt, fill: pal.fg-default)
  #set par(leading: 0.45em)
  #body
]

#let big-stat(number, label, sub, color: acc.green.light) = block(
  width: 100%,
  fill: pal.bg-canvas-subtle,
  stroke: 1pt + pal.border-muted,
  radius: 8pt,
  inset: (x: 16pt, y: 14pt),
)[
  #text(
    font: ("JetBrains Mono", "DejaVu Sans Mono"),
    size: 36pt,
    weight: 700,
    fill: color,
    number,
  )
  #v(4pt)
  #text(size: 17pt, weight: 700, fill: pal.fg-default, label)
  #v(3pt)
  #set text(size: 14.5pt, fill: pal.fg-muted)
  #set par(leading: 0.42em)
  #sub
]


// ------------------------------------------------------------
// 01 — Cover (~0:25)
// ------------------------------------------------------------
#scene(s => context {
  show: gh.cover-slide.with(
    badges: (
      [Campus Hagenberg],
      [#set text(fill: acc.purple.light); Bachelor of Science],
      [#set text(fill: acc.green.light); Medical & Bioinformatics],
      [#set text(fill: acc.blue.light); FH-Prof. PD DI Dr. Stephan Winkler],
    ),
    kicker: image("../assets/fhooe.png", height: 2em),
    footer-left: [
      #set text(fill: gh.gh-accents.green.light)
      \# #document.author.join(", ") · #document.date.display()
    ],
    footer-right: "15 min talk · 5 min discussion",
  )
  set text(size: 38pt)
  title
  v(14pt)
  block(width: 100%)[
    #set text(size: 20pt, weight: 400, fill: pal.fg-muted, tracking: 0pt)
    #set par(leading: 0.45em)
    A modular, high-performance Rust framework coupling spatial environments with population-level decision models.
  ]
})


// ------------------------------------------------------------
// 02 — Motivation (~1:15)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: [Motivation: simulating evolution at scale],
    )

    stack(
      spacing: 16pt,
      grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 16pt,
        card(
          "Virus Evolution",
          [
            #set align(center)
            #image("assets/Corona_virus_icon.svg", height: 35%)
            #cite(<src:coronavirus-pictogram>, form: none)
          ],
          kicker: "Micro-Scale · Rapid",
          accent: acc.purple.light,
        ),
        card(
          "Historical Earth",
          [
            #place(right + bottom, ai-label)
            #set align(center)
            #image("assets/globe_picto.png", height: 35%)
          ],
          kicker: "Planetary · Geochemical",
          accent: acc.green.light,
        ),
        card(
          "Exoplanet Habitability",
          [
            #place(right + bottom, ai-label)
            #set align(center)
            #image("assets/exoplanet_picto.png", height: 35%)
          ],
          kicker: "Astrobiology · Exploratory",
          accent: acc.blue.light,
        ),
      ),
      tag("thesis-testbed")[
        #callout(
          "Shared Denominator → Framework Design",
          acc.green.light,
        )[
          #set text(size: 22pt)
          All domains share same core problem: *interacting populations adapting to and influencing a spatial structure*.
        ]
      ],
    )
  },
  controls: (
    (),
    sr.apply("thesis-testbed"),
  ),
)


// ------------------------------------------------------------
// 03 — State of the Art (~1:30)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: [
        State of the art: simulating at scale is hard
      ],
    )

    stack(
      spacing: 8pt,
      grid(
        columns: (0.94fr, 1.06fr),
        gutter: 16pt,
        stack(
          spacing: 6pt,
          card(
            none,
            [
              #grid(
                columns: (1fr, auto),
                align: horizon,
                text(
                  size: 15.5pt,
                  weight: 700,
                  fill: acc.orange.light,
                )[Individual-Based Models],
                text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 13pt,
                  weight: 700,
                  fill: acc.orange.light,
                )[10⁹+ Agents],
              )
              #v(2pt)
              #set text(size: 13.5pt)
              #set par(leading: 0.35em)
              #emoji.thumb Local behavior (Tierra, Avida, classic ABMs)\
              #emoji.thumb.down Compute explosion
            ],
            accent: acc.orange.light,
            inset: 7pt,
          ),
          card(
            none,
            [
              #grid(
                columns: (1fr, auto),
                align: horizon,
                text(
                  size: 15.5pt,
                  weight: 700,
                  fill: acc.blue.light,
                )[Aggregate ODEs & PBM],
                text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 13pt,
                  weight: 700,
                  fill: acc.blue.light,
                )[0 Space],
              )
              #v(2pt)
              #set text(size: 13.5pt)
              #set par(leading: 0.35em)
              #emoji.thumb Effortless scaling @src:macroevolutionary-trends-2025 @src:agentbased-populationbased-2012\
              #emoji.thumb.down Spatial erasure or fixed rules
            ],
            accent: acc.blue.light,
            inset: 7pt,
          ),
          card(
            none,
            [
              #grid(
                columns: (1fr, auto),
                align: horizon,
                text(
                  size: 15.5pt,
                  weight: 700,
                  fill: acc.purple.light,
                )[Custom Multi-Agent RL],
                text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 13pt,
                  weight: 700,
                  fill: acc.purple.light,
                )[Reward?],
              )
              #v(2pt)
              #set text(size: 13.5pt)
              #set par(leading: 0.35em)
              #emoji.thumb Circumvents brittle rules (EcoTwin, PredPreyGrass, HRL)\
              #emoji.thumb.down Requires artificial rewards & costly RL
            ],
            accent: acc.purple.light,
            inset: 7pt,
          ),
        ),
        tag("landscape")[
          #block(
            width: 100%,
            fill: pal.bg-canvas-subtle,
            stroke: 1pt + pal.border-muted,
            radius: 8pt,
            inset: 9pt,
          )[
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 12pt,
              weight: 700,
              fill: acc.blue.light,
              "SIMULATION LANDSCAPE (SCALE VS. AUTONOMY)",
            )
            #v(4pt)
            #align(center)[
              #cetz.canvas(length: 1.2cm, {
                import cetz.draw: *

                let x0 = 1.0
                let y0 = 0.65
                let w = 11.4
                let h = 4.2
                let mx = x0 + w / 2
                let my = y0 + h / 2

                // Quadrant dividers
                line(
                  (mx, y0),
                  (mx, y0 + h),
                  stroke: (
                    paint: pal.border-default,
                    thickness: 0.9pt,
                    dash: "dashed",
                  ),
                )
                line(
                  (x0, my),
                  (x0 + w, my),
                  stroke: (
                    paint: pal.border-default,
                    thickness: 0.9pt,
                    dash: "dashed",
                  ),
                )

                // Axes
                line(
                  (x0, y0),
                  (x0 + w + 0.25, y0),
                  stroke: 1.3pt + pal.fg-default,
                  mark: (end: ">", size: 0.2),
                )
                line(
                  (x0, y0),
                  (x0, y0 + h + 0.25),
                  stroke: 1.3pt + pal.fg-default,
                  mark: (end: ">", size: 0.2),
                )

                content((x0 + w / 2, y0 - 0.42), text(
                  size: 10.5pt,
                  weight: 700,
                  fill: pal.fg-muted,
                )[
                  Spatial Scale & Throughput
                ])
                content((x0 - 0.48, y0 + h / 2), angle: 90deg, text(
                  size: 10.5pt,
                  weight: 700,
                  fill: pal.fg-muted,
                )[
                  Decision Autonomy
                ])

                // Bottom-left: Classic ABMs / ALife
                rect(
                  (x0 + 0.22, y0 + 0.22),
                  (mx - 0.22, my - 0.22),
                  fill: pal.bg-canvas,
                  stroke: 1.2pt + acc.orange.light,
                  radius: 0.16,
                )
                content((x0 + w / 4, y0 + h / 4 + 0.3), text(
                  size: 11pt,
                  weight: 700,
                  fill: acc.orange.light,
                )[
                  Tierra · Avida · ABMs
                ])
                content((x0 + w / 4, y0 + h / 4 - 0.26), text(
                  size: 9.5pt,
                  fill: pal.fg-muted,
                )[
                  Local rules · 10⁹+ agents explode
                ])

                // Bottom-right: Multi-Level & PBM / ODEs
                rect(
                  (mx + 0.22, y0 + 0.22),
                  (x0 + w - 0.18, my - 0.22),
                  fill: rgb("#ddf4ff"),
                  stroke: 1.2pt + acc.blue.light,
                  radius: 0.16,
                )
                content((mx + w / 4, y0 + h / 4 + 0.3), text(
                  size: 11pt,
                  weight: 700,
                  fill: acc.blue.light,
                )[
                  ODEs · PBM & Multi-Level
                ])
                content((mx + w / 4, y0 + h / 4 - 0.26), text(
                  size: 9.5pt,
                  fill: pal.fg-muted,
                )[
                  Latorre et al. · Bosse et al.\ Scales well · fixed rules / 0 space
                ])

                // Top-left: MARL Ecosystems
                rect(
                  (x0 + 0.22, my + 0.22),
                  (mx - 0.22, y0 + h - 0.18),
                  fill: rgb("#fbefff"),
                  stroke: 1.2pt + acc.purple.light,
                  radius: 0.16,
                )
                content((x0 + w / 4, my + h / 4 + 0.3), text(
                  size: 11pt,
                  weight: 700,
                  fill: acc.purple.light,
                )[
                  MARL Ecosystems
                ])
                content((x0 + w / 4, my + h / 4 - 0.26), text(
                  size: 9.5pt,
                  fill: pal.fg-muted,
                )[
                  EcoTwin · PredPreyGrass · HRL\ Adaptive · artificial rewards
                ])

                // Top-right: Target synthesis
                rect(
                  (mx + 0.22, my + 0.22),
                  (x0 + w - 0.18, y0 + h - 0.18),
                  fill: rgb("#dafbe1"),
                  stroke: (
                    paint: acc.green.light,
                    thickness: 1.8pt,
                    dash: "dashed",
                  ),
                  radius: 0.16,
                )
                content((mx + w / 4, my + h / 4 + 0.3), text(
                  size: 11pt,
                  weight: 700,
                  fill: acc.green.light,
                )[
                  #show: place.with(center + bottom, dy: 1.5mm)
                  #show: box.with(width: 6cm)
                  #set par(justify: true)
                  #title.slice(0, count: 58)
                  ...
                ])
                content((mx + w / 4, my + h / 4 - 0.26), text(
                  size: 9.5pt,
                  fill: pal.fg-default,
                )[
                  Cellular Automaton + Decision Models\ No Runtime RL Loops
                ])
              })
            ]
          ]
        ],
      ),
      tag("gap")[
        #callout(
          "The Core Scientific Gap",
          acc.green.light,
        )[
          #set text(size: 22pt)
          #set par(leading: 0.38em)
          Real evolution unfolds over *millennia* with *two-way feedback* between environment and population.
          We lack a *fast, extensible, reproducible* middle ground coupling *cell-population grids* with *autonomous decision models*.
        ]
      ],
    )

    cite(<src:agentbased-populationbased-2012>, form: none)
    cite(<src:macroevolutionary-trends-2025>, form: none)
    cite(<src:ecotwin-strannegard-2025>, form: none)
    cite(<src:predpreyggrass-madrl>, form: none)
    cite(<src:homeostatic-rl>, form: none)
  },
  controls: (
    (),
    sr.apply("landscape"),
    sr.apply("gap"),
  ),
)


// ------------------------------------------------------------
// 04 — The Approach: Framework & Hybrid Intelligence (~1:30)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: [Approach: a modular and extensible framework],
    )

    grid(
      columns: (1.05fr, 0.95fr),
      gutter: 24pt,
      stack(
        spacing: 9pt,
        card(
          "1. Population-Based Spatial Agents",
          [
            One agent = *one species population per grid cell*\ Preserves spatial gradients while keeping millions of cells computationally feasable.
          ],
          accent: acc.blue.light,
          inset: 10pt,
        ),
        card(
          "2. Speed, Safety & Flexibility",
          [
            Clean *framework/adapter boundary*: gases, species traits, world topology, and behavior models plug in via interfaces.
          ],
          accent: acc.green.light,
          inset: 10pt,
        ),
        card(
          "3. Hybrid Decision Coupling",
          [
            - *Env #sym.arrow Species #sym.arrow.l.r Species:* small *typed decision models* (Laya) or distilled formulas.
            - *Species #sym.arrow Env:* *explicit rules* keep environmental feedback inspectable.
          ],
          accent: acc.purple.light,
          inset: 10pt,
        ),
      ),
      tag("diagram")[
        #block(
          width: 100%,
          fill: pal.bg-canvas-subtle,
          stroke: 1pt + pal.border-muted,
          radius: 8pt,
          inset: 14pt,
        )[
          #text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 13pt,
            weight: 700,
            fill: acc.green.light,
            "FRAMEWORK CONCEPT (PLUGGABLE PORTS)",
          )
          #v(8pt)
          #align(center)[
            #cetz.canvas(length: 1cm, {
              import cetz.draw: *

              // Environment box
              rect(
                (0, 4.9),
                (13.5, 6.6),
                fill: rgb("#ddf4ff"),
                stroke: 1.5pt + acc.blue.light,
                radius: 0.2,
                name: "env",
              )
              content((6.75, 6.05), text(
                size: 15pt,
                weight: 700,
                fill: acc.blue.light,
              )[
                Spatial Grid (Cellular Automaton)
              ])
              content((6.75, 5.4), text(size: 12.5pt, fill: pal.fg-muted)[
                Pluggable gases · temperature · light · UV
              ])

              // Populations box
              rect(
                (0, 1.4),
                (13.5, 3.1),
                fill: rgb("#dafbe1"),
                stroke: 1.5pt + acc.green.light,
                radius: 0.2,
                name: "pop",
              )
              content((6.75, 2.55), text(
                size: 15pt,
                weight: 700,
                fill: acc.green.light,
              )[
                Population Agents (per Cell)
              ])
              content((6.75, 1.9), text(size: 12.5pt, fill: pal.fg-muted)[
                Pluggable traits · growth · migration · speciation
              ])

              // Left arrow: Env -> Species
              line(
                (1.5, 4.9),
                (1.5, 3.1),
                stroke: 2.2pt + acc.purple.light,
                mark: (end: ">", size: 0.24),
              )
              content((1.85, 4.0), anchor: "west", text(
                size: 12.5pt,
                weight: 700,
                fill: acc.purple.light,
              )[
                Decision Model / Formula #linebreak() (Env → Species)
              ])

              // Right arrow: Species -> Env
              line(
                (12.0, 3.1),
                (12.0, 4.9),
                stroke: 2.2pt + acc.orange.light,
                mark: (end: ">", size: 0.24),
              )
              content((11.65, 4.0), anchor: "east", align(right, text(
                size: 12.5pt,
                weight: 700,
                fill: acc.orange.light,
              )[
                Explicit Rules #linebreak() (Species → Env)
              ]))

              // Bottom bar: Rust kernel
              rect(
                (0, 0.0),
                (13.5, 0.95),
                fill: pal.bg-neutral-muted,
                stroke: 1.2pt + pal.fg-default,
                radius: 0.15,
              )
              content((6.75, 0.475), text(
                font: ("JetBrains Mono", "DejaVu Sans Mono"),
                size: 13pt,
                weight: 700,
                fill: pal.fg-default,
              )[
                Rust Kernel · Deterministic · Parallel
              ])
            })
          ]
        ]
      ],
    )

    cite(<src:laya>, form: none)
    cite(<src:laya-rs>, form: none)
  },
  controls: (
    (),
    sr.apply("diagram"),
  ),
)

// ------------------------------------------------------------
// Live Simulation Output: Multi-Gas Mixture & Competitive Biogeography (~0:55)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "In action: multi-gas diffusion & competitive biogeography",
    )

    let render-multigas-plume(snap) = {
      let co2-grid = snap.co2
      let ch4-grid = snap.ch4
      let h = co2-grid.len()
      let max-co2 = calc.round(snap.max_co2, digits: 1)
      let max-ch4 = calc.round(snap.max_ch4, digits: 1)
      block(
        width: 100%,
        fill: pal.bg-canvas,
        stroke: 1pt + pal.border-muted,
        radius: 6pt,
        inset: 7pt,
      )[
        #grid(
          columns: (1fr, auto),
          text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 11pt,
            weight: 700,
            fill: acc.blue.light,
            [Tick #snap.tick],
          ),
          text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 10pt,
            fill: pal.fg-muted,
            [CO₂ #max-co2 · CH₄ #max-ch4],
          ),
        )
        #v(4pt)
        #align(center)[
          #cetz.canvas(length: 0.22cm, {
            import cetz.draw: *
            for y in range(h) {
              let co2-row = co2-grid.at(y)
              let ch4-row = ch4-grid.at(y)
              for x in range(co2-row.len()) {
                let b = calc.min(1.0, calc.sqrt(co2-row.at(x) / 22.0))
                let o = calc.min(1.0, calc.sqrt(ch4-row.at(x) / 22.0))
                let fill-col = if b + o <= 0.025 {
                  rgb("#f6f8fa")
                } else {
                  let base-w = calc.max(0.0, 1.0 - calc.min(1.0, b + o))
                  color.mix(
                    (acc.blue.light, b * 100%),
                    (acc.orange.light, o * 100%),
                    (rgb("#f6f8fa"), base-w * 100%),
                  )
                }
                rect(
                  (x, h - 1 - y),
                  (x + 1, h - y),
                  fill: fill-col,
                  stroke: 0.18pt + rgb("#eaeef2"),
                )
              }
            }
          })
        ]
      ]
    }

    let goe-meta = eval-data.goe_meta
    let goe-rows = eval-data.goe_map

    grid(
      columns: (1.04fr, 0.96fr),
      gutter: 20pt,
      block(
        width: 100%,
        fill: pal.bg-canvas-subtle,
        stroke: 1pt + pal.border-muted,
        radius: 8pt,
        inset: 12pt,
      )[
        #text(
          font: ("JetBrains Mono", "DejaVu Sans Mono"),
          size: 12pt,
          weight: 700,
          fill: acc.blue.light,
          [MULTI-GAS MIXTURE (20#sym.times\14 | #sym.Sigma CO₂ = #sym.Sigma CH₄ = 400.00)],
        )
        #v(6pt)
        #grid(
          columns: (1fr, 1fr),
          gutter: 8pt,
          ..eval-data.multigas_plumes.map(render-multigas-plume),
        )
        #v(6pt)
        #text(size: 13pt, fill: pal.fg-muted)[
          #text(weight: 700, fill: acc.blue.light)[CO₂] ($0.85 times$ diffusivity) vs. #text(weight: 700, fill: acc.orange.light)[CH₄] ($1.25 times$ diffusivity)\ Lighter CH₄ spreads faster and mixes across center.
        ]
      ],
      tag("nichemap")[
        #block(
          width: 100%,
          fill: pal.bg-canvas-subtle,
          stroke: 1pt + pal.border-muted,
          radius: 8pt,
          inset: 12pt,
        )[
          #text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 12pt,
            weight: 700,
            fill: acc.green.light,
            [COMPETITIVE BIOGEOGRAPHY (32#sym.times\16 | TICK #goe-meta.final_tick)],
          )
          #v(6pt)
          #align(center)[
            #cetz.canvas(length: 0.45cm, {
              import cetz.draw: *
              for (y, row) in goe-rows.enumerate() {
                for (x, ch) in row.clusters().enumerate() {
                  let fill-col = if ch == "C" {
                    acc.green.light
                  } else if ch == "A" {
                    acc.blue.light
                  } else if ch == "M" {
                    acc.orange.light
                  } else {
                    rgb("#eaeef2")
                  }
                  rect(
                    (x, 15 - y),
                    (x + 1, 16 - y),
                    fill: fill-col,
                    stroke: 0.3pt + pal.bg-canvas,
                  )
                }
              }
              content((-0.4, 15.5), anchor: "east", text(
                font: ("JetBrains Mono", "DejaVu Sans Mono"),
                size: 10pt,
                fill: acc.blue.light,
                "265 K",
              ))
              content((-0.4, 8.0), anchor: "east", text(
                font: ("JetBrains Mono", "DejaVu Sans Mono"),
                size: 10pt,
                fill: acc.orange.light,
                "302 K",
              ))
              content((-0.4, 0.5), anchor: "east", text(
                font: ("JetBrains Mono", "DejaVu Sans Mono"),
                size: 10pt,
                fill: acc.blue.light,
                "265 K",
              ))
            })
          ]
          #v(8pt)
          #text(size: 13.5pt, fill: pal.fg-muted)[
            - #text(weight: 700, fill: acc.green.light)[Cyanobacteria] (#goe-meta.cyanobacteria_cells cells): tropics; emits O₂, builds UV-shielding O₃.
            - #text(weight: 700, fill: acc.blue.light)[Aerobe generalist] (#goe-meta.aerobe_cells cells): temperate belts; gated by O₂ threshold.
            - #text(weight: 700, fill: acc.orange.light)[Methanogen] (#goe-meta.methanogen_cells cells): O₂-poisoned anaerobe pushed to polar edges.
          ]
        ]
      ],
    )
  },
  controls: (
    (),
    sr.apply("nichemap"),
  ),
)

// ------------------------------------------------------------
// Current Results: Verified Kernel & Coupled Dynamics (~1:35)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Current results: verified framework & coupled dynamics",
    )

    let scaling = eval-data.scaling_1m
    let t1-ms = calc.round(scaling.at(0).ms)
    let t12 = scaling.at(4)
    let t12-ms = calc.round(t12.ms)
    let goe-series = eval-data.goe_series
    let max-tick = eval-data.goe_meta.final_tick
    let last-row = goe-series.last()

    stack(
      spacing: 14pt,
      grid(
        columns: (2fr, 2fr),
        gutter: 14pt,
        block(
          width: 100%,
          fill: pal.bg-canvas-subtle,
          stroke: 1pt + pal.border-muted,
          radius: 8pt,
          inset: (x: 14pt, y: 10pt),
        )[
          #grid(
            columns: (auto, 1fr),
            gutter: 10pt,
            align: horizon,
            text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 30pt,
              weight: 700,
              fill: acc.blue.light,
              [#t12-ms ms],
            ),
            text(
              size: 14pt,
              fill: pal.fg-muted,
            )[*1M-cell tick (#t12.threads)*\ #t12.speedup vs. 1-thread (#t1-ms ms)],
          )
        ],
        block(
          width: 100%,
          fill: pal.bg-canvas-subtle,
          stroke: 1pt + pal.border-muted,
          radius: 8pt,
          inset: (x: 14pt, y: 10pt),
        )[
          #grid(
            columns: (auto, 1fr),
            gutter: 10pt,
            align: horizon,
            text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 30pt,
              weight: 700,
              fill: acc.purple.light,
              "0 diff",
            ),
            text(
              size: 14.5pt,
              fill: pal.fg-muted,
            )[*Bit-exact parallel*\ Identical hashes across threads],
          )
        ],
      ),
      grid(
        columns: (1fr, 1fr),
        gutter: 18pt,
        // Graph 1: Measured 1M-cell thread scaling from JSON
        block(
          width: 100%,
          fill: pal.bg-canvas-subtle,
          stroke: 1pt + pal.border-muted,
          radius: 8pt,
          inset: 12pt,
        )[
          #text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 12.5pt,
            weight: 700,
            fill: acc.blue.light,
            "1M-CELL TICK LATENCY VS. THREADS (i5-1335U)",
          )
          #v(6pt)
          #align(center)[
            #cetz.canvas(length: 1cm, {
              import cetz.draw: *

              let x0 = 1.2
              let y0 = 0.9
              let w = 13.0
              let h = 4.1

              // Gridlines
              for ms in (0, 100, 200, 300) {
                let yy = y0 + (ms / 300.0) * h
                line((x0, yy), (x0 + w, yy), stroke: 0.5pt + pal.border-muted)
                content((x0 - 0.2, yy), anchor: "east", text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 11pt,
                  fill: pal.fg-subtle,
                  [#ms],
                ))
              }
              content((x0 - 0.2, y0 + h + 0.38), anchor: "east", text(
                size: 11pt,
                fill: pal.fg-subtle,
              )[ms])

              // Axes
              line((x0, y0), (x0 + w, y0), stroke: 1pt + pal.fg-default)
              line((x0, y0), (x0, y0 + h), stroke: 1pt + pal.fg-default)

              for (i, item) in scaling.enumerate() {
                let bx = x0 + 0.8 + i * 2.5
                let bw = 1.4
                let bh = (item.ms / 300.0) * h
                let col = if i == scaling.len() - 1 { acc.green.light } else {
                  acc.blue.light
                }
                rect(
                  (bx, y0),
                  (bx + bw, y0 + bh),
                  fill: col.lighten(30%),
                  stroke: 1.2pt + col,
                  radius: (north: 0.08),
                )
                content((bx + bw / 2, y0 + bh + 0.26), text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 11.5pt,
                  weight: 700,
                  fill: col,
                  [#calc.round(item.ms) ms],
                ))
                content((bx + bw / 2, y0 - 0.28), text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 11.5pt,
                  weight: 700,
                  fill: pal.fg-default,
                  item.threads,
                ))
                content((bx + bw / 2, y0 - 0.65), text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 10.5pt,
                  fill: pal.fg-muted,
                  [(#item.speedup)],
                ))
              }
            })
          ]
        ],
        // Graph 2: Coupled 3-species GOE competition & O3/UV feedback from JSON
        tag("popgraph")[
          #block(
            width: 100%,
            fill: pal.bg-canvas-subtle,
            stroke: 1pt + pal.border-muted,
            radius: 8pt,
            inset: 12pt,
          )[
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 12.5pt,
              weight: 700,
              fill: acc.green.light,
              [COMPETITION & UV/O₃ FEEDBACK (32#sym.times\16 GRID)],
            )
            #v(6pt)
            #align(center)[
              #cetz.canvas(length: 1cm, {
                import cetz.draw: *

                let x0 = 1.3
                let y0 = 0.85
                let w = 11.8
                let h = 3.35
                let max-pop = 40000.0
                let max-uv = 25.0

                // Horizontal grid (0..40k)
                for (k, lbl) in ((0, "0"), (20000, "20k"), (40000, "40k")) {
                  let yy = y0 + (k / max-pop) * h
                  line((x0, yy), (x0 + w, yy), stroke: 0.5pt + pal.border-muted)
                  content((x0 - 0.2, yy), anchor: "east", text(
                    font: ("JetBrains Mono", "DejaVu Sans Mono"),
                    size: 11pt,
                    fill: pal.fg-subtle,
                    lbl,
                  ))
                }
                content((x0 - 0.2, y0 + h + 0.35), anchor: "east", text(
                  size: 11pt,
                  fill: pal.fg-subtle,
                )[Pop])

                // Right Y-axis for UV (0..25 W/m^2)
                for (uv, lbl) in ((0, "0"), (12.5, "12.5"), (25, "25")) {
                  let yy = y0 + (uv / max-uv) * h
                  content((x0 + w + 0.2, yy), anchor: "west", text(
                    font: ("JetBrains Mono", "DejaVu Sans Mono"),
                    size: 10.5pt,
                    fill: acc.purple.light,
                    lbl,
                  ))
                }
                content((x0 + w + 0.2, y0 + h + 0.35), anchor: "west", text(
                  size: 10.5pt,
                  fill: acc.purple.light,
                )[UV])

                // Axes
                line((x0, y0), (x0 + w, y0), stroke: 1pt + pal.fg-default)
                line((x0, y0), (x0, y0 + h), stroke: 1pt + pal.fg-default)
                line(
                  (x0 + w, y0),
                  (x0 + w, y0 + h),
                  stroke: 0.8pt + acc.purple.light,
                )

                // X ticks
                for tk in (0, 45, 90, 135, 180) {
                  let xx = x0 + (tk / max-tick) * w
                  content((xx, y0 - 0.28), text(
                    font: ("JetBrains Mono", "DejaVu Sans Mono"),
                    size: 11pt,
                    fill: pal.fg-default,
                    [#tk],
                  ))
                }
                content((x0 + w / 2, y0 - 0.62), text(
                  size: 10.5pt,
                  fill: pal.fg-subtle,
                )[Simulation Ticks])

                let pt-pop(t, v) = (
                  x0 + (t / max-tick) * w,
                  y0 + (v / max-pop) * h,
                )
                let pt-uv(t, uv) = (
                  x0 + (t / max-tick) * w,
                  y0 + (uv / max-uv) * h,
                )

                let meth-pts = goe-series.map(r => pt-pop(r.tick, r.methanogen))
                let cyano-pts = goe-series.map(r => pt-pop(
                  r.tick,
                  r.cyanobacteria,
                ))
                let aerobe-pts = goe-series.map(r => pt-pop(r.tick, r.aerobe))
                let uv-pts = goe-series
                  .filter(r => r.tick > 0)
                  .map(r => pt-uv(r.tick, r.mean_uv))

                line(..uv-pts, stroke: (
                  paint: acc.purple.light,
                  thickness: 2pt,
                  dash: "dashed",
                ))
                line(..meth-pts, stroke: 2.4pt + acc.orange.light)
                line(..cyano-pts, stroke: 2.4pt + acc.green.light)
                line(..aerobe-pts, stroke: 2.4pt + acc.blue.light)
              })
            ]
            #v(4pt)
            #grid(
              columns: (1fr, 1fr),
              gutter: 6pt,
              text(
                size: 10.5pt,
                weight: 700,
                fill: acc.orange.light,
              )[-- Methanogen (O₂-poisoned → #calc.round(last-row.methanogen / 1000.0, digits: 1)k)],
              text(
                size: 10.5pt,
                weight: 700,
                fill: acc.green.light,
              )[-- Cyanobacteria (O₂ ↑ → #calc.round(last-row.cyanobacteria / 1000.0, digits: 1)k)],

              text(
                size: 10.5pt,
                weight: 700,
                fill: acc.blue.light,
              )[-- Aerobe (O₂-gated → #calc.round(last-row.aerobe / 1000.0, digits: 1)k)],
              text(
                size: 10.5pt,
                weight: 700,
                fill: acc.purple.light,
              )[-- Mean UV (22.8 → #calc.round(last-row.mean_uv, digits: 1) W/m²)],
            )
          ]
        ],
      ),
      text(size: 14.5pt, style: "italic", fill: pal.fg-muted)[
        Note: Coupled multi-gas competition uses fast hand-written rules. Neural decision models and replicated diversity sweeps follow next.
      ],
    )
  },
  controls: (
    (),
    sr.apply("popgraph"),
  ),
)

// ------------------------------------------------------------
// Target Hypothesis: Hyperoptimal vs. Harsh Biodiversity (~0:50)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Evaluation scenario: testing the homogenization hypothesis",
    )

    grid(
      columns: (1fr, 1fr),
      gutter: 22pt,
      card(
        "Uniform Ideal Conditions",
        [
          #text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 32pt,
            weight: 700,
            fill: acc.green.light,
            $"Local" approx "Global"$,
          )
          #v(10pt)
          - Warm, resource-rich, zero harsh barriers.
          - Super-generalists outcompete specialists globally.
          - *Prediction:* every region converges to same species set.
        ],
        kicker: "Regime A: Hyperoptimal World",
        accent: acc.green.light,
      ),
      tag("harsh")[
        #card(
          "Heterogeneous Barriers",
          [
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 32pt,
              weight: 700,
              fill: acc.orange.light,
              $"Local" < "Global"$,
            )
            #v(10pt)
            - Strong thermal, UV, and chemical gradients.
            - Local niches isolate specialized populations.
            - *Prediction:* high global differentiation.
          ],
          kicker: "Regime B: Harsh World",
          accent: acc.orange.light,
        )
      ],
    )

    cite(<src:whittaker-alpha-beta-diversity>, form: none)
  },
  controls: (
    (),
    sr.apply("harsh"),
  ),
)

// ------------------------------------------------------------
// 08 — Next Steps & Coarse Timeplan (~1:10)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Next steps & coarse timeplan",
    )

    stack(
      spacing: 16pt,
      grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 14pt,
        card(
          "1. Decision Model Eval",
          [
            - Test & fine-tune JevK5 / Laya on held-out cases.
            - Distill into performant runtime formulas.
          ],
          kicker: "Early Dec 2026",
          accent: acc.orange.light,
          inset: 12pt,
        ),
        card(
          "2. Replication Experiment",
          [
            - Define and implement comparison metrics.
            - Run replicatable hyperoptimal vs. harsh worlds.
          ],
          kicker: "Dec 2026 - Jan 2027",
          accent: acc.purple.light,
          inset: 12pt,
        ),
        card(
          "3. Thesis Completion",
          [
            - Analyze macro-trends, limits & compare to literature.
            - Finalize thesis write-up & defense.
          ],
          kicker: "Late Jan 2027",
          accent: acc.green.light,
          inset: 12pt,
        ),
      ),
      tag("scope")[
        #callout(
          "Strict Scope Discipline",
          acc.blue.light,
        )[
          #set text(size: 22pt)
          #grid(
            columns: (1fr, 1fr),
            align: center,
            gutter: 10pt,
            align(horizon, stack(
              dir: ltr,
              spacing: 0.5em,
              text(fill: pal.success, sym.arrow.t, size: 1.5em),
              [Scientific measurability],
            )),
            align(horizon, stack(
              dir: ltr,
              spacing: 0.5em,
              text(fill: pal.danger, sym.arrow.b, size: 1.5em),
              [Extra simulation features],
            )),
          )
        ]
      ],
    )

    cite(<src:jevk5>, form: none)
    cite(<src:laya>, form: none)
    cite(<src:laya-rs>, form: none)
  },
  controls: (
    (),
    sr.apply("scope"),
  ),
)

// ------------------------------------------------------------
// 09 — Challenges & Projected Hurdles (~1:20)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Upcoming challenges: runtime & metrics",
    )

    grid(
      columns: (1fr, 1fr),
      gutter: 22pt,
      card(
        "Neural Inference at Planetary Scale",
        [
          #block(
            width: 100%,
            fill: pal.bg-canvas,
            stroke: 1pt + acc.purple.light,
            radius: 6pt,
            inset: 10pt,
          )[
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 18pt,
              weight: 700,
              fill: acc.purple.light,
              [10#super[6] queries #sym.times 100 ms ≈ #calc.round(calc.pow(10, 6) * 100 / 1000 / 60 / 60 / 24, digits: 2) DAYS / tick],
            )
            #v(2pt)
            #text(size: 13.5pt, fill: pal.fg-muted)[
              (1,000,000 cells evaluated independently)
            ]
          ]
          #v(10pt)
          Path forward: *distillation*\
          Query Jev or similar on state space, extract fast formulas.
        ],
        kicker: "Performance Bottleneck",
        accent: acc.purple.light,
      ),
      tag("accuracy")[
        #card(
          "How Do We Measure Accuracy?",
          [
            #block(
              width: 100%,
              fill: pal.bg-canvas,
              stroke: 1pt + acc.orange.light,
              radius: 6pt,
              inset: 10pt,
            )[
              #text(
                font: ("JetBrains Mono", "DejaVu Sans Mono"),
                size: 18pt,
                weight: 700,
                fill: acc.orange.light,
                [No Earth-twin ground-truth metric],
              )
              #v(2pt)
              #text(size: 13.5pt, fill: pal.fg-muted)[
                (especially for deep-time history or exoplanets)
              ]
            ]
            #v(10pt)
            Path forward: *split evaluation*
            + Score *AI transfer* on hand-picked ecological queries.
            + Validate *system dynamics* via well-documented behaviors.
          ],
          kicker: "Validation Gap",
          accent: acc.orange.light,
        )
      ],
    )

    cite(<src:laya>, form: none)
  },
  controls: (
    (),
    sr.apply("accuracy"),
  ),
)

// ------------------------------------------------------------
// 10 — Summary & Discussion Prompts (~0:40 -> 5 min Q&A)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Summary",
    )

    stack(
      spacing: 32pt,
      callout(
        "Current Status in One Sentence",
        acc.green.light,
      )[
        #set text(size: 22pt)
        We have a *unit verified, extensible, parallel Rust simulation kernel* (75 ms / 1M cells) ready to host biological feedback, AI-model evaluation, and distillation experiments.
      ],
      tag("discussion", align(
        right,
        text(
          font: ("JetBrains Mono", "DejaVu Sans Mono"),
          size: 18pt,
          weight: 700,
          fill: acc.green.light,
          "→ Open for 5-minute discussion",
        ),
      )),
      tag("prompts", grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 16pt,
        card(
          "1. Accuracy Metrics",
          [How to solve the absence of exact ground truth?],
          kicker: "Discussion Prompt",
          accent: acc.orange.light,
          inset: 12pt,
        ),
        card(
          "2. Distillation Trade-Off",
          [How much ecological detail can be preserved?],
          kicker: "Discussion Prompt",
          accent: acc.purple.light,
          inset: 12pt,
        ),
        card(
          "3. Scenario Scope",
          [Is focusing deeply on OOE & biodiversity the sharpest proof?],
          kicker: "Discussion Prompt",
          accent: acc.blue.light,
          inset: 12pt,
        ),
      )),
    )
  },
  controls: (
    (),
    sr.apply("discussion"),
    sr.apply("prompts"),
  ),
)

// ============================================================
// BACKUP SLIDES (outside 10-min talk; for 5-min discussion)
// ============================================================
#scene(s => {
  gh.section-slide(
    number: "A",
    kicker: "Backup Slides",
    title: [Framework Ports & Evaluation Protocol],
  )
})

// ------------------------------------------------------------
// Backup A1 — Extensibility Architecture & Determinism
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Backup: framework extensibility & determinism",
    )

    grid(
      columns: (1fr, 1fr),
      gutter: 20pt,
      card(
        "Pluggable Rust Architecture",
        [
          - `pbma-core`: double-buffered grid, registries (`GasRegistry`, `TraitSchema`, `SpeciesRegistry`), planetary physics, and 6 trait ports.
          - `pbma-sim`: swappable adapters (`DiffusionStep`, `LogisticBehavior`, `FormulaBehavior`, `OvercrowdingMigration`, `VariationEngine`).
          - Domain models swap without touching the kernel.
        ],
        kicker: "Dependency Inversion",
        accent: acc.green.light,
      ),
      card(
        "4 Hard Determinism Rules",
        [
          + *Snapshot isolation:* read `front`, write disjoint `back` chunks.
          + *Canonical order:* fixed Moore ring (`1/√2` diag) & chunk merge order.
          + *Sorted vectors:* zero `HashMap` iteration inside ticks.
          + *Explicit RNG:* seeded `SplitMixRng` port, zero global state.
        ],
        kicker: "Bit-Exact Parallelism",
        accent: acc.blue.light,
      ),
    )
  },
  controls: (),
)

// ------------------------------------------------------------
// Backup A2 — Decision-Model Evaluation & Distillation Protocol
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Backup: Laya / Jev evaluation & distillation protocol",
    )

    grid(
      columns: (1fr, 1fr),
      gutter: 20pt,
      card(
        "Typed Ecological Task Suite (RQ3)",
        [
          - *Structured queries:* survival, growth modifier, predation/competition, migration pressure, directional trait shift.
          - *Leakage-free splits:* held-out ecological scenarios never seen during fine-tuning.
          - *Calibration:* evaluate Brier/ECE scores and categorize failure modes vs. biological expectations.
        ],
        kicker: "Transfer Evaluation",
        accent: acc.purple.light,
      ),
      card(
        "Distillation & Latency Gate (RQ1)",
        [
          - *Direct inference cost:* `10⁷` queries/tick × `100 ms` is unviable; even `1 ms` batched = `10⁴ s`/tick.
          - *Distillation target:* fit surrogate expressions or lookup tables to model outputs over sampled `(Env, Traits)` states.
          - *Runtime verification:* compare distilled formula fidelity against raw model decisions on held-out states.
        ],
        kicker: "Engineering Trade-Off",
        accent: acc.blue.light,
      ),
    )

    cite(<src:jevk5>, form: none)
    cite(<src:laya>, form: none)
    cite(<src:laya-rs>, form: none)
    cite(<src:guo-calibration-2017>, form: none)
  },
  controls: (),
)
