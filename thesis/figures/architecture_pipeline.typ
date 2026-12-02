#import "common.typ": *

#let architecture-pipeline() = {
  let card(title, subtitle-lines, fill-col, stroke-col) = rect(
    width: 100%,
    radius: 5pt,
    fill: fill-col,
    stroke: 1.2pt + stroke-col,
    inset: (x: 8pt, y: 7pt),
  )[
    #align(center)[
      #text(size: 9.2pt, weight: "bold", fill: stroke-col)[#title]
      #v(2pt)
      #set text(size: 7.4pt, fill: pal-dark)
      #for ln in subtitle-lines [
        #ln \
      ]
    ]
  ]

  block(width: 100%)[
    #align(center)[#text(size: 9.5pt, weight: "bold", fill: pal-dark)[
      PBMA Hexagonal Architecture and Six-Phase Tick Pipeline
    ]]
    #v(4pt)
    #grid(
      columns: (1fr, 34pt, 1fr),
      align: horizon,
      card(
        "pbma-core (Kernel)",
        (
          "Hardcoded env <-> env physics (diffusion, pressure,",
          "wind advection, ozone/UV, greenhouse, CH4 oxidation)",
          "Population distributions (mean, variance, neutral drift)",
          "Gaussian gene flow, Lande selection & PhylogeneticTree",
        ),
        rgb("#EFF6FF"),
        pal-blue,
      ),
      align(center)[
        #text(size: 6.5pt, fill: pal-muted)[uses] \
        #text(size: 11pt, weight: "bold", fill: pal-dark)[#sym.arrow.l]
      ],
      card(
        "pbma-sim (Pluggable Adapters)",
        (
          "BiochemicalEnvInteraction (env <-> species + trade-offs)",
          "EcologicalSpeciesInteraction (species <-> species, MARL hook)",
          "BiomechanicsMigration (terrain + aerodynamic wind lift)",
          "EcologicalMetricsRecorder & evaluation scenarios",
        ),
        rgb("#ECFDF5"),
        pal-green,
      ),
    )
    #v(6pt)
    #rect(
      width: 100%,
      radius: 5pt,
      fill: pal-panel,
      stroke: 0.9pt + pal-border,
      inset: 7pt,
    )[
      #align(center)[
        #text(size: 8.2pt, weight: "bold", fill: pal-dark)[
          TickDriver::tick Execution Order (Double-Buffered 64x64 Chunks, Bit-Identical Sequential / rayon)
        ]
      ]
      #v(5pt)
      #let step-box(num, name, desc, col) = rect(
        width: 100%,
        radius: 4pt,
        fill: white,
        stroke: 1.1pt + col,
        inset: (x: 3pt, y: 5pt),
      )[
        #align(center)[
          #text(size: 7.4pt, weight: "bold", fill: col)[#num. #name] \
          #v(1pt)
          #text(size: 6.4pt, fill: pal-dark)[#desc]
        ]
      ]
      #grid(
        columns: (1fr, 8pt, 1fr, 8pt, 1fr, 8pt, 1fr, 8pt, 1fr, 8pt, 1fr),
        align: horizon,
        step-box("1", "Core Env", [Abiotic CA \ physics], pal-blue),
        align(center)[#text(size: 8pt, fill: pal-dark)[#sym.arrow.r]],
        step-box("2", "Env x Bio", [Fitness + \ microevo.], pal-green),
        align(center)[#text(size: 8pt, fill: pal-dark)[#sym.arrow.r]],
        step-box("3", "Bio x Bio", [Competition \ & predation], pal-orange),
        align(center)[#text(size: 8pt, fill: pal-dark)[#sym.arrow.r]],
        step-box("4", "Migration", [Dispersal + \ gene flow], pal-green),
        align(center)[#text(size: 8pt, fill: pal-dark)[#sym.arrow.r]],
        step-box("5", "Macroevo", [Swap + splits \ & HGT], pal-blue),
        align(center)[#text(size: 8pt, fill: pal-dark)[#sym.arrow.r]],
        step-box("6", "Telemetry", [CSV + \ CBOR v2], pal-purple),
      )
      #v(4pt)
      #align(center)[
        #text(size: 6.8pt, fill: pal-muted)[
          Phases 1--4 read only the frozen `front` grid and write to private chunk buffers; migration merges and speciation run in canonical row-major order.
        ]
      ]
    ]
  ]
}
