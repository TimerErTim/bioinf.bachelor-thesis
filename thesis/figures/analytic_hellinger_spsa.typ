#import "common.typ": *

#let analytic-hellinger-spsa() = {
  let xs = lq.linspace(-3.5, 5.5, num: 90)
  let gauss(x, mu, sd) = (
    calc.exp(-0.5 * calc.pow((x - mu) / sd, 2)) / (sd * calc.sqrt(2 * calc.pi))
  )

  let p1 = xs.map(x => gauss(x, 0.0, 0.55))
  let q1 = xs.map(x => gauss(x, 2.0, 0.55))
  let p2 = xs.map(x => gauss(x, 0.0, 1.50))
  let q2 = xs.map(x => gauss(x, 2.0, 1.50))

  pbma-lq-theme[
    #grid(
      columns: (1.05fr, 0.95fr),
      gutter: 10pt,
      lq.diagram(
        width: 6.7cm,
        height: 4.5cm,
        title: [1-D Hellinger Separation ($|mu_2 - mu_1| = 2.0$)],
        xlabel: [Trait Value $z$],
        ylabel: [Probability Density],
        xlim: (-3.5, 5.5),
        ylim: (0, 0.95),
        legend: (position: right + top),
        lq.plot(
          xs,
          p1,
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [$sigma = 0.55$ ($D_H = 0.822$)],
        ),
        lq.plot(
          xs,
          q1,
          mark: none,
          stroke: (paint: pal-blue, dash: "dashed", thickness: 1.3pt),
          label: none,
        ),
        lq.plot(
          xs,
          p2,
          mark: none,
          stroke: (paint: pal-vermilion, thickness: 1.5pt),
          label: [$sigma = 1.50$ ($D_H = 0.391$)],
        ),
        lq.plot(
          xs,
          q2,
          mark: none,
          stroke: (paint: pal-vermilion, dash: "dashed", thickness: 1.3pt),
          label: none,
        ),
      ),
      lq.diagram(
        width: 5.9cm,
        height: 4.5cm,
        title: [2-D Probe Geometry: FD ($2D$) vs. SPSA ($2$)],
        xlabel: [$Delta z_1$ (Normalized)],
        ylabel: [$Delta z_2$ (Normalized)],
        xlim: (-1.55, 1.55),
        ylim: (-1.35, 2.35),
        legend: (position: left + top),
        lq.scatter(
          (0.0,),
          (0.0,),
          mark: "*",
          size: 7pt,
          color: pal-dark,
          label: [Base $bold(z)$],
        ),
        lq.scatter(
          (-1.0, 1.0, 0.0, 0.0),
          (0.0, 0.0, -1.0, 1.0),
          mark: "o",
          size: 5pt,
          color: pal-blue,
          label: [FD axis probes ($2D = 58$)],
        ),
        lq.scatter(
          (-1.0, 1.0),
          (-1.0, 1.0),
          mark: "s",
          size: 5pt,
          color: pal-vermilion,
          label: [SPSA Rademacher ($2$ calls)],
        ),
        lq.plot(
          (-1.0, 1.0),
          (0.0, 0.0),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.1pt),
          label: none,
        ),
        lq.plot(
          (0.0, 0.0),
          (-1.0, 1.0),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.1pt),
          label: none,
        ),
        lq.plot(
          (-1.0, 1.0),
          (-1.0, 1.0),
          mark: none,
          stroke: (paint: pal-vermilion, dash: "dashed", thickness: 1.3pt),
          label: none,
        ),
      ),
    )
  ]
}
