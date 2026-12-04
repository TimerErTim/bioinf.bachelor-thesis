#import "common.typ": *

#let analytic-tradeoffs() = {
  let ws = lq.linspace(0.0, 1.0, num: 60)
  let cost-lin = ws.map(w => w)
  let cost-spec = ws.map(w => (
    0.35 * calc.pow(w, 1.75) + 0.65 * calc.pow(w, 1.75)
  ))
  let cost-gen2 = ws.map(w => (
    0.35 * 2 * calc.pow(0.65 * w, 1.75) + 0.65 * calc.pow(1.3 * w, 1.75)
  ))
  let cost-gen3 = ws.map(w => (
    0.35 * 3 * calc.pow(0.55 * w, 1.75) + 0.65 * calc.pow(1.65 * w, 1.75)
  ))

  let temps = lq.linspace(260.0, 325.0, num: 80)
  let t-opt = 290.0
  let perf(t, tol) = {
    let peak = calc.pow(10.0 / tol, 0.55)
    let z = (t - t-opt) / tol
    peak * calc.exp(-0.5 * z * z)
  }

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      lq.diagram(
        width: 6.5cm,
        height: 4.5cm,
        title: [Convex Proteome Maintenance ($gamma_"alloc" = 1.75$)],
        xlabel: [Focal Pathway Investment $w$],
        ylabel: [Maintenance Cost $C_"maint"$],
        xlim: (0, 1.02),
        ylim: (0, 2.7),
        legend: (position: left + top),
        lq.plot(
          ws,
          cost-lin,
          mark: none,
          stroke: (paint: pal-muted, dash: "dashed", thickness: 1.1pt),
          label: [Linear ($w^1$)],
        ),
        lq.plot(
          ws,
          cost-spec,
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [1-pathway specialist],
        ),
        lq.plot(
          ws,
          cost-gen2,
          mark: none,
          stroke: (paint: pal-orange, thickness: 1.5pt),
          label: [2-pathway generalist],
        ),
        lq.plot(
          ws,
          cost-gen3,
          mark: none,
          stroke: (paint: pal-vermilion, thickness: 1.5pt),
          label: [3-pathway "Demon"],
        ),
      ),
      lq.diagram(
        width: 6.5cm,
        height: 4.5cm,
        title: [Thermal Performance ($T_"opt" = 290$ K)],
        xlabel: [Ambient Temperature $T$ [K]],
        ylabel: [Thermal Factor $f_"therm"(T)$],
        xlim: (260, 325),
        ylim: (0, 1.7),
        legend: (position: right + top),
        lq.plot(
          temps,
          temps.map(t => perf(t, 5.0)),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [Specialist ($sigma_T = 5$ K)],
        ),
        lq.plot(
          temps,
          temps.map(t => perf(t, 10.0)),
          mark: none,
          stroke: (paint: pal-green, thickness: 1.5pt),
          label: [Mid ($sigma_T = 10$ K)],
        ),
        lq.plot(
          temps,
          temps.map(t => perf(t, 20.0)),
          mark: none,
          stroke: (paint: pal-vermilion, thickness: 1.5pt),
          label: [Generalist ($sigma_T = 20$ K)],
        ),
      ),
    )
  ]
}
