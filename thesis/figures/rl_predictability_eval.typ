#import "common.typ": *

#let rl-predictability-eval(
  data: json("/experiments/methods_eval/rl_study.json"),
) = {
  let curves = data.learning_curves
  let abl = data.dark_room_ablation
  let mat-rep = data.learned_interaction_matrix
  let mat = mat-rep.matrix
  let labels = mat-rep.labels
  let n-sp = labels.len()
  let pr = data.planted_recovery

  let pr-xs = ()
  let pr-ys = ()
  for i in range(pr.ground_truth_matrix.len()) {
    for j in range(pr.ground_truth_matrix.len()) {
      if i != j {
        pr-xs.push(float(pr.ground_truth_matrix.at(i).at(j)) * 1000.0)
        pr-ys.push(float(pr.recovered_matrix.at(i).at(j)) * 1000.0)
      }
    }
  }
  let pr-r = calc.round(float(pr.pearson_r), digits: 3)
  let pr-sign = calc.round(float(pr.sign_accuracy) * 100.0, digits: 1)

  let algo-col(a) = {
    if a == "Bilinear-NES" { pal-blue } else if a.contains("RFF") {
      pal-green
    } else { pal-orange }
  }

  // Row-major matrix entries scaled by 1000 for signed diverging colormesh
  let z-mat = range(n-sp).map(r => range(n-sp).map(c => if r == c { 0.0 } else {
    float(mat.at(r).at(c)) * 1000.0
  }))
  let lim = calc.max(2.0, ..z-mat.flatten().map(calc.abs))
  let div-map = (pal-vermilion, white, pal-blue)
  let short-sp = labels.map(l => l.replace("unlabeled_s", "s"))
  let y-ticks = range(n-sp).map(r => (
    float(n-sp - 1 - r) + 0.5,
    [#short-sp.at(r)],
  ))

  let abl-xs = range(abl.len()).map(float)
  let abl-labels = ([Raw\ Pred.], [Survival\ Only], [Pred.\ Info])

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      // (a) Per-epoch learning curves (mean +/- SD)
      lq.diagram(
        width: 6.45cm,
        height: 4.35cm,
        title: [(a) Online Training Curves ($3.15$ kticks, 5 Seeds)],
        xlabel: [Training time (kticks)],
        ylabel: [Mean episode reward],
        ylim: (0.85, 3.15),
        legend: (position: left + horizon),
        ..for c in curves {
          let tx = c.points.map(p => float(p.training_ticks) / 1000.0)
          let ym = c.points.map(p => float(p.reward.mean))
          let ylo = c.points.map(p => float(p.reward.mean) - float(p.reward.sd))
          let yhi = c.points.map(p => float(p.reward.mean) + float(p.reward.sd))
          let col = algo-col(c.algorithm)
          (
            lq.fill-between(
              tx,
              ylo,
              y2: yhi,
              fill: col.transparentize(82%),
              stroke: none,
            ),
            lq.plot(
              tx,
              ym,
              mark: "o",
              mark-size: 2.5pt,
              stroke: (paint: col, thickness: 1.5pt),
              color: col,
              label: [#c.algorithm],
            ),
          )
        },
      ),
      // (b) Dark Room harshness ablation
      lq.diagram(
        width: 6.45cm,
        height: 4.35cm,
        title: [(b) Dark Room Ablation (Harsh Regime)],
        ylabel: [Metric value (BI / 250 or PI)],
        ylim: (0, 8.8),
        xaxis: (ticks: abl-xs.zip(abl-labels), subticks: none),
        legend: (position: left + top),
        lq.bar(
          abl-xs,
          abl.map(r => float(r.predictive_info.mean)),
          offset: -0.18,
          width: 0.34,
          fill: pal-blue,
          label: [Predictive Info (nats)],
        ),
        lq.bar(
          abl-xs,
          abl.map(r => float(r.biomass.mean) / 250.0),
          offset: 0.18,
          width: 0.34,
          fill: pal-green,
          label: [Biomass ($slash 250$)],
        ),
      ),
      // (c) Unbiased 6x6 net pairwise coupling matrix (self-limitation excluded)
      {
        let m-plot = lq.colormesh(
          range(n-sp + 1).map(float),
          range(n-sp + 1).map(float),
          z-mat.rev(),
          min: -lim,
          max: lim,
          map: div-map,
        )
        let x-ticks = range(n-sp).map(i => (float(i) + 0.5, [#short-sp.at(i)]))
        grid(
          columns: (1fr, auto),
          gutter: 3pt,
          lq.diagram(
            width: 5.45cm,
            height: 4.35cm,
            margin: 0%,
            title: [(c) Pairwise Coupling ($times 10^3$)],
            xaxis: (ticks: x-ticks, subticks: none),
            yaxis: (ticks: y-ticks, subticks: none),
            grid: none,
            m-plot,
            ..for r in range(n-sp) {
              for c in range(n-sp) {
                let v = z-mat.at(r).at(c)
                let txt = if r == c { "0" } else {
                  str(calc.round(v, digits: 1))
                }
                (
                  lq.place(float(c) + 0.5, float(n-sp - 1 - r) + 0.5, text(
                    size: 5.0pt,
                    fill: pal-dark,
                  )[#txt]),
                )
              }
            },
          ),
          lq.colorbar(m-plot, height: 4.35cm, thickness: 2.2mm, label: text(
            size: 6.0pt,
          )[$r_"int" times 10^3$]),
        )
      },
      // (d) Planted ground-truth recovery
      lq.diagram(
        width: 6.45cm,
        height: 4.35cm,
        title: [(d) Planted Recovery ($r = #pr-r$, Sign $#pr-sign\%$)],
        xlabel: [Planted target ($times 10^3$)],
        ylabel: [Recovered probe ($times 10^3$)],
        xlim: (-32, 26),
        ylim: (-32, 26),
        legend: (position: left + top),
        lq.plot(
          (-32, 26),
          (-32, 26),
          mark: none,
          stroke: (paint: pal-muted, dash: "dashed", thickness: 1.1pt),
          label: [Identity $y = x$],
        ),
        lq.hlines(0.0, stroke: 0.5pt + pal-grid),
        lq.vlines(0.0, stroke: 0.5pt + pal-grid),
        lq.scatter(
          pr-xs,
          pr-ys,
          mark: "o",
          size: 5.5pt,
          color: pal-blue,
          label: [Recovered pairs],
        ),
      ),
    )
  ]
}
