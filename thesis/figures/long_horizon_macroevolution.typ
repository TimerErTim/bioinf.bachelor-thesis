#import "common.typ": *

#let long-horizon-macroevolution(
  data: json("/experiments/evolution_eval/deep_time_summary.json"),
) = {
  let rows = data.rows
  let ticks = rows.map(r => float(r.tick))

  grid(
    columns: (1fr, 1fr),
    gutter: 12pt,
    line-plot(
      width: 215pt,
      height: 172pt,
      title: "(a) Closed Weathering vs. Open-Loop Climate",
      x-label: "Simulation tick",
      y-label: "Mean T (K) / CO2 (x10k)",
      x-vals: ticks,
      series: (
        (
          label: "Closed T (K)",
          vals: rows.map(r => float(r.mean_temp_k)),
          color: pal-blue,
          dash: none,
        ),
        (
          label: "Open-loop T (K)",
          vals: rows.map(r => float(r.open_loop_temp_k)),
          color: pal-vermilion,
          dash: none,
        ),
        (
          label: "Open CO2 / 2k",
          vals: rows.map(r => float(r.open_loop_co2) / 2000.0),
          color: pal-orange,
          dash: "dashed",
        ),
        (
          label: "Closed CO2 / 2k",
          vals: rows.map(r => float(r.co2) / 2000.0),
          color: pal-green,
          dash: "dashed",
        ),
      ),
      y-min: 0.0,
      y-max: 420.0,
      legend-pos: "top-left",
      legend-width: 104pt,
    ),
    line-plot(
      width: 215pt,
      height: 172pt,
      title: "(b) Oxygenation & Lineage Diversity (5k Ticks)",
      x-label: "Simulation tick",
      y-label: "O2 (/200) / Richness",
      x-vals: ticks,
      series: (
        (
          label: "Cumulative lineages",
          vals: rows.map(r => float(r.lineages)),
          color: pal-purple,
          dash: none,
        ),
        (
          label: "Live gamma richness",
          vals: rows.map(r => float(r.gamma)),
          color: pal-green,
          dash: none,
        ),
        (
          label: "Atmospheric O2 (/200)",
          vals: rows.map(r => float(r.o2) / 200.0),
          color: pal-blue,
          dash: "dashed",
        ),
        (
          label: "Ozone O3",
          vals: rows.map(r => float(r.o3)),
          color: pal-sky,
          dash: "dotted",
        ),
      ),
      y-min: 0.0,
      y-max: auto,
      legend-pos: "top-left",
      legend-width: 110pt,
    ),

    line-plot(
      width: 215pt,
      height: 172pt,
      title: "(c) Emergent Functional Guild Biomass",
      x-label: "Simulation tick",
      y-label: "Biomass (log10(1+B))",
      x-vals: ticks,
      series: (
        (
          label: "Anaer. Chemotroph",
          vals: rows.map(r => calc.log(
            1.0 + float(r.guild_biomass.at(0)),
            base: 10,
          )),
          color: pal-orange,
          dash: none,
        ),
        (
          label: "Oxygenic Photo",
          vals: rows.map(r => calc.log(
            1.0 + float(r.guild_biomass.at(2)),
            base: 10,
          )),
          color: pal-green,
          dash: none,
        ),
        (
          label: "Micro. Heterotroph",
          vals: rows.map(r => calc.log(
            1.0 + float(r.guild_biomass.at(3)),
            base: 10,
          )),
          color: pal-purple,
          dash: none,
        ),
        (
          label: "Aquatic Macrofauna",
          vals: rows.map(r => calc.log(
            1.0 + float(r.guild_biomass.at(4)),
            base: 10,
          )),
          color: pal-blue,
          dash: none,
        ),
        (
          label: "Terr. + Flier (x10)",
          vals: rows.map(r => calc.log(
            1.0
              + 10.0
                * (float(r.guild_biomass.at(5)) + float(r.guild_biomass.at(6))),
            base: 10,
          )),
          color: pal-vermilion,
          dash: "dashed",
        ),
      ),
      y-min: 0.0,
      y-max: 3.4,
      legend-pos: "top-right",
      legend-width: 108pt,
    ),
    line-plot(
      width: 215pt,
      height: 172pt,
      title: "(d) Mean Biophysical Trait Drift (5k Ticks)",
      x-label: "Simulation tick",
      y-label: "Mean trait value",
      x-vals: ticks,
      series: (
        (
          label: "Log10 Body Mass + 13",
          vals: rows.map(r => float(r.mean_log_mass) + 13.0),
          color: pal-blue,
          dash: none,
        ),
        (
          label: "Medium Affinity + 1",
          vals: rows.map(r => float(r.mean_medium_affinity) + 1.0),
          color: pal-vermilion,
          dash: none,
        ),
        (
          label: "Endothermy (x10)",
          vals: rows.map(r => 10.0 * float(r.mean_endothermy)),
          color: pal-green,
          dash: "dashed",
        ),
      ),
      y-min: 0.0,
      y-max: auto,
      legend-pos: "top-right",
      legend-width: 112pt,
    ),
  )
}
