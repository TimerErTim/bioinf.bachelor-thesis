#import "../figures/research_overview.typ": research-overview

= Experimental Design <chp:experimental-design>

To evaluate scalability, evolutionary emergence, distribution-aware phylogenetics, pretrained typed decision-model transfer, and rule-free reinforcement learning without confounding scenario parameters, this chapter specifies the ten controlled experiments (`E1`--`E10`) used throughout the evaluation. Each benchmark pairs deterministic kernel invariants with multi-seed stochastic ensembles or targeted ablations linked directly to the research questions (@chp:research-questions) and working hypotheses (@chp:hypothesis).

== Research Architecture and Master Experiment Matrix

@fig:research-overview summarizes how the two-stage methodology maps the three research questions onto both empirical tracks and tests Hypotheses `H1`--`H4` (@hyp:h1, @hyp:h2, @hyp:h3, @hyp:h4). The complete configuration matrix for Experiments `E1`--`E10` is consolidated in @tbl:experiment-matrix.

#figure(
  research-overview(),
  kind: image,
  caption: [Two-stage research architecture mapping Research Questions `RQ1`--`RQ3` through Stage 1 (`laya-rs`) and Stage 2 (MTE evolutionary kernel, distance phylogenetics, and predictability-reward RL) onto Hypotheses `H1`--`H4`.],
) <fig:research-overview>

#{
  show: it => [#it <tbl:experiment-matrix>]
  show: figure.with(
    caption: [Master experiment overview (`E1`--`E10`) mapping each benchmark to research questions, hypotheses, grid dimensions, simulation horizons, replication seeds, varied factors, and primary observables.],
  )
  show table: set text(size: 8.2pt)
  show raw: set text(size: 7.4pt)
  table(
    columns: (2.6em, 5.2em, 5.4em, 4.4em, 4.8em, 2.5em, 1.35fr, 1.65fr),
    align: (left, center, center, center, center, right, left, left),
    fill: (x, y) => if y == 0 { gray.lighten(50%) } else if calc.rem(y, 2)
      == 0 { gray.lighten(85%) },
    table.header[*ID*][*RQ / H*][*Grid*][*Ticks*][*Seeds*][*Cap*][*Varied Factor*][*Primary Metrics*],
    [E1],
    [RQ1],
    [`24×24`, `16×10`],
    [$40$--$60$],
    [Det.],
    [--],
    [Closed diffusion, silicate thermostat, $D=29$ Lande estimator (FD vs. SPSA)],
    [Diffusion slope $R^2$, mass error, $"CO"_2$ & $"O"_3$ equilibrium, estimator convergence],

    [E2a],
    [RQ1, H1--H3],
    [`16×10`],
    [$150$],
    [$1$],
    [$128$],
    [Hyperoptimal uniform vs. harsh heterogeneous climate/terrain],
    [$alpha$, $beta = gamma / overline(alpha)$, unclipped $gamma$, total biomass, speciations],

    [E2b],
    [RQ1, H1--H3],
    [`12×8`],
    [$150$],
    [$10$ (`42..51`)],
    [$128$],
    [Multi-seed stochastic replication of Hyperoptimal vs. Harsh worlds],
    [Mean $plus.minus$ SD of biomass, $alpha$, $beta$, unclipped $gamma$, Shannon $H'$, Simpson $D_"GS"$],

    [E3],
    [RQ2],
    [`16×10` / `12×8`],
    [$80$ / $150$],
    [Det.],
    [$40$],
    [Convex proteome exponent $gamma_"alloc" = 1.75$ vs. linear $gamma_"alloc" = 1.00$],
    [Specialist vs. multi-pathway "Darwinian Demon" biomass trajectory],

    [E4],
    [RQ2],
    [`16×10` ($1$ seed), `12×8` ($10$)],
    [$200$],
    [$1$ / $10$],
    [$128$],
    [Anoxic hydrothermal world seeded with anaerobic methanogens],
    [Atmospheric $"O"_2, "O"_3, "CH"_4$, shielded cells, lineage biomass, phylogenetic emergence],

    [E5],
    [RQ2],
    [`16×10`],
    [$200$],
    [$1$],
    [$128$],
    [Oxygenated highland ridges paired with predators and steep terrain],
    [Body mass $z_1$, surface exchange $z_11$, defense $z_10$, glide factor $phi_"glide"$, range expansion],

    [E6],
    [RQ2],
    [`12×8`],
    [$5,000$],
    [$1$],
    [$128$],
    [Closed silicate weathering vs. open-loop climate; trace stride $1$ vs. $25$],
    [Climate bounds ($T$, $"CO"_2$), extant vs. transient guild persistence, CBOR v3 file size],

    [E7],
    [RQ2],
    [`12×8`],
    [$200$--$5,000$],
    [$1$ + $32$ null],
    [$128$],
    [Neighbor-Joining vs. UPGMA across Hellinger, VarScaled, $W_2$, and random-tree null],
    [Cophenetic $r$, normalized Robinson--Foulds vs. random null, Faith's PD, convergent pairs],

    [E8],
    [RQ1, RQ3, H4],
    [Queries + `4×3`],
    [$12$],
    [Fixed split],
    [--],
    [Zero-shot Laya, RLCD fine-tuning, and 64-tree Random Forest distillation],
    [CPU query latency, $R^2$, Pearson $r$, MAE, Expected Calibration Error (ECE)],

    [E9],
    [RQ3, H4],
    [`4×4`],
    [$3,150$ train / $45$ eval],
    [$5$ (`42..46`)],
    [--],
    [`Bilinear-NES`, `RFF-AC`, `Tile-Q` over unlabeled $D in \{4,8,16\}$; PI vs. Raw ablation; planted recovery],
    [Held-out $I_"PI"$, RLS $R^2$, homeostasis $u_"homeo"$, Dark Room biomass contrast, matrix sign recovery],

    [E10],
    [RQ1],
    [`32×16`--`256×128`],
    [$15$--$100$],
    [Det.],
    [$40$],
    [Sequential vs. chunk-parallel (`16×16`), FD vs. SPSA at $D = 29$],
    [Wall-clock speedup, seq-vs-par bit identity, SPSA convergence],
  )
}

== Simulation Protocols and Statistical Conventions

Four methodological safeguards govern data collection across `E1`--`E10`:

1. *Unclipped species richness (`E2a`, `E2b`, `E4`, `E5`, `E6`, `E7`):* Earlier prototypes capped live species at $28$--$40$, artificially truncating global richness $gamma_("div")$ near saturation across treatments and leaving Hypothesis `H3` untestable. Raising the live species ceiling to $128$ in the ecological sorting, macroevolutionary, and deep-time runs ensures that global richness differences reflect genuine ecological carrying capacities and niche partitioning rather than an arbitrary array limit.
2. *Strict separation of single-pass spatial snapshots and multi-seed ensembles:* Dense 2D grids (`16×10`) export tick-by-tick spatial atmosphere, wind, and lineage phylogenies (`E2a`, `E4` single-pass, `E5`), whereas stochastic generalization across initial seed states (`42..51`) runs on compact `12×8` domains (`E2b`, `E4` 10-seed ensemble). Both datasets are reported strictly separately rather than conflating `16×10` single-pass totals with `12×8` ensemble averages. Deterministic mechanics such as the convex-proteome anti-demon ablation (`E3`) are evaluated cleanly over single deterministic rollouts (`gamma_alloc = 1.75` vs. `1.00`) without fabricating stochastic variance across dummy random seeds.
3. *Calibration against null models in distance phylogenetics (`E7`):* Because normalized Robinson--Foulds distances are sensitive to tree balance and high species counts, empirical NJ and UPGMA reconstructions are evaluated alongside a 32-replicate random-tree permutation null baseline over the same leaf set, allowing statistical calibration of both cophenetic correlation and topological similarity.
4. *Symmetric fixed-trait proof-of-concept protocol for predictability-reward RL (`E9`):* To isolate rule-free interaction learning over unlabeled traits cleanly before future neural MARL integration, all three RL controllers (`Bilinear-NES`, `RFF-AC`, `Tile-Q`) are evaluated on a fixed-trait `4×4` toroidal world with six sinusoidal species (`custom_only`, microevolution and speciation disabled) over dimensions $D in \{4, 8, 16\}$. Each controller receives an identical `3,150`-tick training budget across five random seeds before undergoing a held-out evaluation rollout (`seed + 100`) where `PredictiveInformation`, RLS $R^2$, homeostatic survival, and total biomass are measured out-of-sample. Where pairwise coupling matrices are inspected, diagonal self-limitation is separated from off-diagonal inter-species terms so mutualistic ($> 0$) and competitive/predatory ($< 0$) couplings remain unmasked.
