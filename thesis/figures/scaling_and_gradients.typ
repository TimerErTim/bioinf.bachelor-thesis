#import "common.typ": *

#let scaling-and-gradients(
  evo-data: json("/experiments/evolution_eval/summary.json"),
  ana-data: json("/experiments/methods_eval/analytical_validation.json"),
) = {
  let benches = evo-data.benchmarks
  let n-b = benches.len()
  let y-pos = range(n-b).map(i => float(n-b - 1 - i))
  let short-labels = benches.map(b => b
    .label
    .replace("abiotic + ecology", "abiotic")
    .replace("full evolution", "evo"))
  let speedups = benches.map(b => float(b.speedup))
  let bar-colors = benches.map(b => if not b.evolution_enabled {
    pal-sky
  } else if b.label.contains("SPSA") { pal-green } else { pal-blue })

  let traj = ana-data.lande_d29.trajectory
  let ticks = traj.map(r => float(r.tick))
  let sp29 = calc.round(float(ana-data.lande_d29.speedup), digits: 2)

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      lq.diagram(
        width: 5.7cm,
        height: 4.8cm,
        title: [(a) Sequential vs. `rayon` Speedup],
        xlabel: [Speedup (seq / par)],
        xlim: (0, 5.8),
        yaxis: (
          ticks: y-pos.zip(short-labels.map(s => text(size: 6.0pt)[#s])),
          subticks: none,
        ),
        lq.hbar(
          speedups,
          y-pos,
          width: 0.58,
          fill: bar-colors,
          stroke: 0.4pt + pal-dark,
        ),
        lq.vlines(1.0, stroke: (
          paint: pal-muted,
          dash: "dashed",
          thickness: 0.8pt,
        )),
        ..for i in range(n-b) {
          let sp = speedups.at(i)
          (
            lq.place(sp + 0.14, y-pos.at(i), align: left, text(
              size: 6.0pt,
              weight: "bold",
              fill: pal-dark,
            )[#calc.round(sp, digits: 2)x]),
          )
        },
      ),
      lq.diagram(
        width: 6.5cm,
        height: 4.8cm,
        title: [(b) Lande Convergence ($D = 29$): FD vs. SPSA],
        xlabel: [Simulation tick],
        ylabel: [Optimal temp $T_"opt"$ (K)],
        ylim: (274, 300),
        legend: (position: right + bottom),
        lq.plot(
          ticks,
          traj.map(r => float(r.target_temp_k)),
          mark: none,
          stroke: (paint: pal-muted, dash: "dashed", thickness: 1.2pt),
          label: [Target (298 K)],
        ),
        lq.plot(
          ticks,
          traj.map(r => float(r.fd_temp_k)),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [Central FD ($2D=58$)],
        ),
        lq.plot(
          ticks,
          traj.map(r => float(r.spsa_temp_k)),
          mark: none,
          stroke: (paint: pal-green, dash: "dotted", thickness: 1.6pt),
          label: [SPSA ($2$ evals, #sp29#[x])],
        ),
      ),
    )
  ]
}
