#import "libs/sanor/lib.typ" as sr
#import "libs/gh-template.typ" as gh
#import "@preview/cetz:0.5.2" as cetz

#let handout = eval(sys.inputs.at("x-handout", default: "false"))
#let title = sys.inputs.at(
  "title",
  default: "A population-based multi-agent framework for simulating large-scale system dynamics with decision models in discrete environments",
)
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
)

// ------------------------------------------------------------
// Local UI helpers aligned with gh-template light palette
// ------------------------------------------------------------
#let pal = gh.gh-light
#let acc = gh.gh-accents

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
    footer-right: "10 min talk · 5 min discussion",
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
// 02 — Problem & Motivation (~1:15)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Problem & motivation: why large-scale life is hard to simulate",
    )

    stack(
      spacing: 16pt,
      grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 16pt,
        big-stat(
          "10⁹+",
          "Individual-Based ABMs",
          [Tracking single organisms captures local behavior, but compute collapses at ecosystem or planetary scale.],
          color: acc.blue.light,
        ),
        big-stat(
          "0 cells",
          "Aggregate ODEs",
          [Differential equations scale effortlessly, yet erase spatial niches, gradients, and local emergence.],
          color: acc.orange.light,
        ),
        big-stat(
          "Reward?",
          "Custom Multi-Agent RL",
          [Hand-crafted rules turn brittle; training custom RL policies demands artificial rewards and dominates effort.],
          color: acc.purple.light,
        ),
      ),
      tag("loop")[
        #callout(
          "The Core Scientific Gap",
          acc.green.light,
        )[
          Real evolution unfolds over *millennia* and couples *two-way feedback* (life alters its environment, shifting future selection). We lack an *extensible, fast, reproducible* middle ground between tiny ABMs and placeless equations.
        ]
      ],
    )
  },
  controls: (
    (),
    sr.apply("loop"),
  ),
)

// ------------------------------------------------------------
// 03 — Applications of Our Solution (~1:15)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Applications: one framework, multiple scales of life",
    )

    stack(
      spacing: 16pt,
      grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 16pt,
        card(
          "Virus Evolution",
          [
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 28pt,
              weight: 700,
              fill: acc.purple.light,
              "Strains",
            )
            #v(6pt)
            Model mutation drift, immune escape, and competition across spatial host compartments without tracking individual virions.
          ],
          kicker: "Micro-Scale · Rapid",
          accent: acc.purple.light,
        ),
        card(
          "Historical Earth",
          [
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 28pt,
              weight: 700,
              fill: acc.green.light,
              "Deep Time",
            )
            #v(6pt)
            Replay macroevolutionary tipping points — e.g. the *Great Oxidation Event*, where O₂-producing life poisons anaerobic competitors.
          ],
          kicker: "Planetary · Geochemical",
          accent: acc.green.light,
        ),
        card(
          "Exoplanet Habitability",
          [
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 28pt,
              weight: 700,
              fill: acc.blue.light,
              "Zero Samples",
            )
            #v(6pt)
            Explore whether biospheres persist under alien gravity, tidal/axial tilt, stellar flux, and exotic atmospheres.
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
          All three domains share the same kernel problem: *interacting populations adapting to and reshaping a spatial grid*. In this thesis, *planetary biodiversity & GOE feedback* serve as the concrete evaluation testbed.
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
// 04 — The Approach: Framework & Hybrid Intelligence (~1:30)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Approach: a modular Rust framework, not a one-off script",
    )

    grid(
      columns: (1.05fr, 0.95fr),
      gutter: 24pt,
      stack(
        spacing: 12pt,
        card(
          "1. Population-Based Spatial Agents",
          [
            One agent = *one species population per grid cell* (inspired by macro-ABM / PBM equivalence at scale). Preserves spatial gradients while keeping millions of cells tractable.
          ],
          accent: acc.blue.light,
          inset: 12pt,
        ),
        card(
          "2. Rust for Speed, Safety & Flexibility",
          [
            Clean *framework/adapter boundary*: gases, species traits, world topology, and behavior models plug in via interfaces — zero core rewrites between domains.
          ],
          accent: acc.green.light,
          inset: 12pt,
        ),
        card(
          "3. Hybrid Decision Coupling (No Custom RL)",
          [
            - *Env → Species:* small pretrained/fine-tuned *typed decision models* (JevK5 / Laya) or distilled formulas answer structured queries.
            - *Species → Env:* *explicit rules* keep atmospheric feedback inspectable and bit-reproducible.
          ],
          accent: acc.purple.light,
          inset: 12pt,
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
  },
  controls: (
    (),
    sr.apply("diagram"),
  ),
)

// ------------------------------------------------------------
// 05 — Thesis Evaluation Testbed: Biodiversity Hypothesis (~1:00)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Evaluation scenario: testing the biodiversity homogenization hypothesis",
    )

    grid(
      columns: (1fr, 1fr),
      gutter: 22pt,
      card(
        "Regime A: Hyperoptimal World",
        [
          #text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 32pt,
            weight: 700,
            fill: acc.green.light,
            $alpha approx gamma quad (beta arrow 1)$,
          )
          #v(10pt)
          - Warm, resource-rich, zero harsh barriers.
          - Super-generalists outcompete specialists globally.
          - *Prediction:* every region converges to the same species set (low between-region diversity $beta$).
        ],
        kicker: "Uniform Benign Conditions",
        accent: acc.green.light,
      ),
      tag("harsh")[
        #card(
          "Regime B: Harsh World",
          [
            #text(
              font: ("JetBrains Mono", "DejaVu Sans Mono"),
              size: 32pt,
              weight: 700,
              fill: acc.orange.light,
              $alpha < gamma quad (beta > 1)$,
            )
            #v(10pt)
            - Strong thermal, UV, and chemical gradients.
            - Local niches isolate specialized lineages.
            - *Prediction:* high global differentiation ($beta = gamma slash alpha$), plus GOE-style atmospheric regime shifts.
          ],
          kicker: "Heterogeneous Gradients",
          accent: acc.orange.light,
        )
      ],
    )
  },
  controls: (
    (),
    sr.apply("harsh"),
  ),
)

// ------------------------------------------------------------
// 06 — Current Results: Verified Kernel & Measured Graphs (~1:35)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Current results: verified framework & measured baselines",
    )

    stack(
      spacing: 14pt,
      grid(
        columns: (1fr, 1fr, 1fr),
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
              fill: acc.green.light,
              "81/81",
            ),
            text(
              size: 14.5pt,
              fill: pal.fg-muted,
            )[*Tests passing*\ Conservation, evolution & invariants],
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
              fill: acc.blue.light,
              "75 ms",
            ),
            text(
              size: 14.5pt,
              fill: pal.fg-muted,
            )[*1M-cell tick (12T)*\ 3.8× faster than 1-thread (286 ms)],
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
        // Graph 1: Measured 1M-cell thread scaling
        block(
          width: 100%,
          fill: pal.bg-canvas-subtle,
          stroke: 1pt + pal.border-muted,
          radius: 8pt,
          inset: 12pt,
        )[
          #text(
            font: ("JetBrains Mono", "DejaVu Sans Mono"),
            size: 13pt,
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

              // Bars: (label, ms, speedup)
              let bars = (
                ("1T", 285.5, "1.0×"),
                ("2T", 156.5, "1.8×"),
                ("4T", 108.9, "2.6×"),
                ("8T", 94.0, "3.0×"),
                ("12T", 75.3, "3.8×"),
              )
              for (i, (lbl, ms, spd)) in bars.enumerate() {
                let bx = x0 + 0.8 + i * 2.5
                let bw = 1.4
                let bh = (ms / 300.0) * h
                let col = if i == 4 { acc.green.light } else { acc.blue.light }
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
                  [#calc.round(ms) ms],
                ))
                content((bx + bw / 2, y0 - 0.28), text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 11.5pt,
                  weight: 700,
                  fill: pal.fg-default,
                  lbl,
                ))
                content((bx + bw / 2, y0 - 0.65), text(
                  font: ("JetBrains Mono", "DejaVu Sans Mono"),
                  size: 10.5pt,
                  fill: pal.fg-muted,
                  [(#spd)],
                ))
              }
            })
          ]
        ],
        // Graph 2: Measured 100-tick population & gas conservation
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
              size: 13pt,
              weight: 700,
              fill: acc.green.light,
              "100-TICK BASELINE RUN (100×100 WORLD, pbma-cli)",
            )
            #v(6pt)
            #align(center)[
              #cetz.canvas(length: 1cm, {
                import cetz.draw: *

                let x0 = 1.2
                let y0 = 0.9
                let w = 13.0
                let h = 4.1

                // Horizontal grid (0k..500k)
                for (k, lbl) in ((0, "0"), (220.4, "220k"), (500, "500k")) {
                  let yy = y0 + (k / 520.0) * h
                  line((x0, yy), (x0 + w, yy), stroke: 0.5pt + pal.border-muted)
                  content((x0 - 0.2, yy), anchor: "east", text(
                    font: ("JetBrains Mono", "DejaVu Sans Mono"),
                    size: 11pt,
                    fill: pal.fg-subtle,
                    lbl,
                  ))
                }
                content((x0 - 0.2, y0 + h + 0.38), anchor: "east", text(
                  size: 11pt,
                  fill: pal.fg-subtle,
                )[Units])

                // Axes
                line((x0, y0), (x0 + w, y0), stroke: 1pt + pal.fg-default)
                line((x0, y0), (x0, y0 + h), stroke: 1pt + pal.fg-default)

                // X ticks
                for tk in (0, 25, 50, 75, 100) {
                  let xx = x0 + (tk / 100.0) * w
                  content((xx, y0 - 0.28), text(
                    font: ("JetBrains Mono", "DejaVu Sans Mono"),
                    size: 11pt,
                    fill: pal.fg-default,
                    [#tk],
                  ))
                }
                content((x0 + w / 2, y0 - 0.65), text(
                  size: 11pt,
                  fill: pal.fg-subtle,
                )[Simulation Ticks])

                // Flat gas conservation line (220.4k)
                let gy = y0 + (220.4 / 520.0) * h
                line(
                  (x0, gy),
                  (x0 + w, gy),
                  stroke: (
                    paint: acc.blue.light,
                    thickness: 2.2pt,
                    dash: "dashed",
                  ),
                )
                content((x0 + 0.98 * w, gy - 0.32), anchor: "east", text(
                  size: 12pt,
                  weight: 700,
                  fill: acc.blue.light,
                )[Total gas: 220.4k (conserved)])

                // Measured population S-curve (in thousands)
                let pts = (
                  (0, 108.0),
                  (10, 211.8),
                  (20, 333.7),
                  (30, 424.3),
                  (40, 470.4),
                  (50, 489.2),
                  (60, 496.2),
                  (70, 498.7),
                  (80, 499.5),
                  (90, 499.8),
                  (99, 499.9),
                ).map(((t, p)) => (x0 + (t / 100.0) * w, y0 + (p / 520.0) * h))

                line(..pts, stroke: 2.6pt + acc.green.light)
                for pt in pts {
                  circle(pt, radius: 0.08, fill: acc.green.light, stroke: none)
                }
                content((x0 + 0.98 * w, y0 + 0.67 * h), anchor: "east", text(
                  size: 12pt,
                  weight: 700,
                  fill: acc.green.light,
                )[Population (logistic baseline → 500k)])
              })
            ]
          ]
        ],
      ),
      text(size: 14.5pt, style: "italic", fill: pal.fg-muted)[
        Note: Graphs prove deterministic kernel scaling and baseline dynamics — neural decision models and biodiversity experiments are not integrated yet.
      ],
    )
  },
  controls: (
    (),
    sr.apply("popgraph"),
  ),
)

// ------------------------------------------------------------
// 07 — Next Steps & Coarse Timeplan (~1:10)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Next steps & coarse timeplan",
    )

    stack(
      spacing: 16pt,
      grid(
        columns: (1fr, 1fr, 1fr, 1fr),
        gutter: 14pt,
        card(
          "1. Feedback & Metrics",
          [
            - Add explicit `Species → Env` rules (O₂ / CO₂ flux).
            - Implement $alpha slash beta slash gamma$ diversity recorder.
          ],
          kicker: "Dec 2026",
          accent: acc.green.light,
          inset: 12pt,
        ),
        card(
          "2. Decision Model Eval",
          [
            - Define ecological query benchmark.
            - Test & fine-tune JevK5 / Laya on held-out cases.
          ],
          kicker: "Jan 2027",
          accent: acc.purple.light,
          inset: 12pt,
        ),
        card(
          "3. Distill & Run",
          [
            - Distill decision behavior into fast runtime formulas.
            - Run replicated hyperoptimal vs. harsh worlds.
          ],
          kicker: "Feb 2027",
          accent: acc.blue.light,
          inset: 12pt,
        ),
        card(
          "4. Thesis Completion",
          [
            - Analyze macro-trends, calibration & scaling limits.
            - Finalize thesis write-up & defense.
          ],
          kicker: "Spring 2027",
          accent: acc.orange.light,
          inset: 12pt,
        ),
      ),
      tag("scope")[
        #callout(
          "Strict Scope Discipline",
          acc.blue.light,
        )[
          Priority is *scientific measurability over extra planetary features*: validate one end-to-end ecological feedback scenario and the AI-distillation loop before adding GUI polish or deeper physics.
        ]
      ],
    )
  },
  controls: (
    (),
    sr.apply("scope"),
  ),
)

// ------------------------------------------------------------
// 08 — Challenges & Projected Hurdles (~1:20)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Projected hurdles: runtime explosion & accuracy metrics",
    )

    grid(
      columns: (1fr, 1fr),
      gutter: 22pt,
      card(
        "Hurdle 1: Neural Inference at Planetary Scale",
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
              "10⁷ queries × 100 ms ≈ 11.5 DAYS / tick",
            )
            #v(2pt)
            #text(size: 13.5pt, fill: pal.fg-muted)[
              (e.g. 1,000,000 cells × 10 species per single simulation step)
            ]
          ]
          #v(10pt)
          - Direct per-cell neural inference is computationally impossible for evolutionary timescales.
          - *Path forward:* *distillation* — query JevK5 / Laya offline on state space, extract fast closed-form Rust formulas (sub-μs/cell).
        ],
        kicker: "Performance Bottleneck",
        accent: acc.purple.light,
      ),
      tag("accuracy")[
        #card(
          "Hurdle 2: How Do We Measure Accuracy?",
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
                "No Earth-twin ground-truth metric",
              )
              #v(2pt)
              #text(size: 13.5pt, fill: pal.fg-muted)[
                (especially for deep-time history or exoplanets)
              ]
            ]
            #v(10pt)
            - Full-ecosystem trajectories lack a single objective accuracy score.
            - *Path forward:* split evaluation — score *AI transfer* on held-out ecological tasks, and validate *system dynamics* via narrow anchors (GOE O₂ curve, $alpha slash beta slash gamma$ trends).
          ],
          kicker: "Validation Gap",
          accent: acc.orange.light,
        )
      ],
    )
  },
  controls: (
    (),
    sr.apply("accuracy"),
  ),
)

// ------------------------------------------------------------
// 09 — Summary & Discussion Prompts (~0:40 -> 5 min Q&A)
// ------------------------------------------------------------
#scene(
  tag => {
    show: gh.content-slide.with(
      title: "Take-home & questions for discussion",
    )

    stack(
      spacing: 16pt,
      callout(
        "Midterm Status in One Sentence",
        acc.green.light,
      )[
        We have a *verified, extensible, parallel Rust simulation kernel* (`75 ms` / 1M cells, `81/81` tests) — ready to host biological feedback, AI-model evaluation, and distillation experiments.
      ],
      grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 16pt,
        card(
          "1. Accuracy Metrics",
          [What proxy metrics or historical anchors best judge plausibility when exact ground truth does not exist?],
          kicker: "Discussion Prompt",
          accent: acc.orange.light,
          inset: 12pt,
        ),
        card(
          "2. Distillation Trade-Off",
          [How much ecological nuance can we afford to lose when distilling decision models into fast formulas?],
          kicker: "Discussion Prompt",
          accent: acc.purple.light,
          inset: 12pt,
        ),
        card(
          "3. Scenario Scope",
          [Is focusing deeply on one feedback loop (GOE + biodiversity) the sharpest proof of the framework?],
          kicker: "Discussion Prompt",
          accent: acc.blue.light,
          inset: 12pt,
        ),
      ),
      align(
        right,
        text(
          font: ("JetBrains Mono", "DejaVu Sans Mono"),
          size: 18pt,
          weight: 700,
          fill: acc.green.light,
          "→ Open for 5-minute committee discussion",
        ),
      ),
    )
  },
  controls: (),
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
  },
  controls: (),
)
