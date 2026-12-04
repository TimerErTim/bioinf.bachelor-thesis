#import "common.typ": *

#let long-horizon-macroevolution(
  data: json("/experiments/evolution_eval/deep_time_summary.json"),
) = {
  let rows = data.rows
  let ticks = rows.map(r => float(r.tick) / 1000.0)
  let snaps = data.trait_snapshots

  let guild-col(g) = {
    if g == "AnaerobicChemotroph" { pal-orange } else if (
      g == "AnoxygenicPhototroph"
    ) { pal-sky } else if g == "OxygenicPhototroph" { pal-green } else if (
      g == "MicrobialHeterotroph"
    ) { pal-purple } else if g == "AquaticMacrofauna" { pal-blue } else {
      pal-vermilion
    }
  }

  let guild-pts(gname) = {
    let xs = ()
    let ys = ()
    for s in snaps {
      for p in s.points {
        if p.guild == gname {
          xs.push(float(p.log_body_mass))
          ys.push(float(p.medium_affinity))
        }
      }
    }
    (xs, ys)
  }

  pbma-lq-theme[
    #grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      lq.diagram(
        width: 6.45cm,
        height: 4.1cm,
        title: [(a) Silicate Weathering vs. Open-Loop Climate],
        xlabel: [Time (kticks)],
        ylabel: [$T$ (K) / CO#sub[2] ($slash 200$)],
        ylim: (0, auto),
        legend: (position: left + top),
        lq.plot(
          ticks,
          rows.map(r => float(r.mean_temp_k)),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [Closed $T$ (K)],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.open_loop_temp_k)),
          mark: none,
          stroke: (paint: pal-vermilion, thickness: 1.5pt),
          label: [Open $T$ (K)],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.open_loop_co2) / 200.0),
          mark: none,
          stroke: (paint: pal-orange, dash: "dashed", thickness: 1.3pt),
          label: [Open CO#sub[2] $slash 200$],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.co2) / 200.0),
          mark: none,
          stroke: (paint: pal-green, dash: "dashed", thickness: 1.3pt),
          label: [Closed CO#sub[2] $slash 200$],
        ),
      ),
      lq.diagram(
        width: 6.45cm,
        height: 4.1cm,
        title: [(b) Lineages-Through-Time (LTT) & Live Richness],
        xlabel: [Time (kticks)],
        ylabel: [Species / Lineage count],
        ylim: (0, auto),
        legend: (position: left + top),
        lq.plot(
          ticks,
          rows.map(r => float(r.lineages)),
          mark: none,
          stroke: (paint: pal-purple, thickness: 1.5pt),
          label: [Cumulative LTT],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.gamma)),
          mark: none,
          stroke: (paint: pal-green, thickness: 1.5pt),
          label: [Live richness $gamma$],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.o3) * 100.0),
          mark: none,
          stroke: (paint: pal-sky, dash: "dotted", thickness: 1.3pt),
          label: [O#sub[3] ($times 100$)],
        ),
      ),

      lq.diagram(
        width: 6.45cm,
        height: 4.1cm,
        title: [(c) Guild Biomass ($log_10(1 + B)$)],
        xlabel: [Time (kticks)],
        ylabel: [$log_10(1 + B)$],
        ylim: (0, auto),
        legend: (position: right + top),
        lq.plot(
          ticks,
          rows.map(r => calc.log(1.0 + float(r.guild_biomass.at(0)), base: 10)),
          mark: none,
          stroke: (paint: pal-orange, thickness: 1.4pt),
          label: [Anaer. Chemo],
        ),
        lq.plot(
          ticks,
          rows.map(r => calc.log(1.0 + float(r.guild_biomass.at(1)), base: 10)),
          mark: none,
          stroke: (paint: pal-sky, thickness: 1.4pt),
          label: [Anoxy. Photo],
        ),
        lq.plot(
          ticks,
          rows.map(r => calc.log(1.0 + float(r.guild_biomass.at(2)), base: 10)),
          mark: none,
          stroke: (paint: pal-green, thickness: 1.4pt),
          label: [Oxy. Photo],
        ),
        lq.plot(
          ticks,
          rows.map(r => calc.log(1.0 + float(r.guild_biomass.at(3)), base: 10)),
          mark: none,
          stroke: (paint: pal-purple, thickness: 1.4pt),
          label: [Micro. Hetero],
        ),
        lq.plot(
          ticks,
          rows.map(r => calc.log(
            1.0
              + 10.0
                * (float(r.guild_biomass.at(4)) + float(r.guild_biomass.at(5))),
            base: 10,
          )),
          mark: none,
          stroke: (paint: pal-blue, dash: "dashed", thickness: 1.4pt),
          label: [Macrofauna ($times 10$)],
        ),
      ),
      lq.diagram(
        width: 6.45cm,
        height: 4.1cm,
        title: [(d) Mean Trait Drift ($5,000$ Ticks)],
        xlabel: [Time (kticks)],
        ylabel: [Mean trait],
        legend: (position: left + top),
        lq.plot(
          ticks,
          rows.map(r => float(r.mean_log_mass)),
          mark: none,
          stroke: (paint: pal-blue, thickness: 1.5pt),
          label: [Mean $log_10 M$],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.mean_medium_affinity) * 5.0),
          mark: none,
          stroke: (paint: pal-vermilion, thickness: 1.4pt),
          label: [Med. affinity ($times 5$)],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.mean_endothermy) * 10.0),
          mark: none,
          stroke: (paint: pal-green, dash: "dashed", thickness: 1.4pt),
          label: [Endothermy ($times 10$)],
        ),
      ),

      lq.diagram(
        width: 6.45cm,
        height: 4.1cm,
        title: [(e) Guild Species Richness Over Time],
        xlabel: [Time (kticks)],
        ylabel: [Live species per guild],
        ylim: (0, auto),
        legend: (position: right + top),
        lq.plot(
          ticks,
          rows.map(r => float(r.guild_richness.at(0))),
          mark: none,
          stroke: (paint: pal-orange, thickness: 1.4pt),
          label: [Anaer. Chemo],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.guild_richness.at(1))),
          mark: none,
          stroke: (paint: pal-sky, thickness: 1.4pt),
          label: [Anoxy. Photo],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.guild_richness.at(2))),
          mark: none,
          stroke: (paint: pal-green, thickness: 1.4pt),
          label: [Oxy. Photo],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.guild_richness.at(3))),
          mark: none,
          stroke: (paint: pal-purple, thickness: 1.4pt),
          label: [Micro. Hetero],
        ),
        lq.plot(
          ticks,
          rows.map(r => float(r.guild_richness.at(4) + r.guild_richness.at(5))),
          mark: none,
          stroke: (paint: pal-blue, dash: "dashed", thickness: 1.4pt),
          label: [Transient macro.],
        ),
      ),
      lq.diagram(
        width: 6.45cm,
        height: 4.1cm,
        title: [(f) Sampled Trait-Space Radiation],
        xlabel: [$log_10 M$ (kg)],
        ylabel: [Medium affinity ($z_13$)],
        xlim: (-14.5, -5.0),
        ylim: (-1.10, 0.75),
        legend: (position: right + top),
        ..for (g, lbl, mk) in (
          ("AnaerobicChemotroph", "Anaer. Chemo", "o"),
          ("AnoxygenicPhototroph", "Anoxy. Photo", "s"),
          ("OxygenicPhototroph", "Oxy. Photo", "^"),
          ("MicrobialHeterotroph", "Micro. Hetero", "d"),
        ) {
          let (xs, ys) = guild-pts(g)
          if xs.len() > 0 {
            (
              lq.scatter(
                xs,
                ys,
                mark: mk,
                size: 4.2pt,
                color: guild-col(g),
                label: [#lbl],
              ),
            )
          }
        },
      ),
    )
  ]
}
