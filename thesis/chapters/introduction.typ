= Introduction

== Motivation

Complex adaptive systems---from urban traffic and epidemiology to planetary ecosystems---share a fundamental computational challenge: macroscopic behavior emerges from millions of local interactions between agents and a spatially heterogeneous environment over long time horizons. Designing a simulation framework for such systems requires reconciling three competing demands:

+ *Computational scale and reproducibility:* Individual-based simulations become prohibitively expensive once millions of entities must be tracked across large spatial domains, while purely aggregate differential equations discard spatial structure and local feedback. At the same time, scientific experiments demand bit-reproducible execution across parallel hardware.
+ *Expressive agent decision-making without heavy neural training overhead:* Hand-crafted heuristic rules quickly become brittle as state spaces grow, whereas training a custom deep multi-agent reinforcement learning (MARL) policy requires designing a defensible reward signal and investing heavily in GPU training infrastructure rather than system-dynamics modeling.
+ *Architectural modularity for hybrid feedback:* Agents do not merely react to their surroundings; they actively reshape the environment, which in turn alters future selection pressures. Separating the simulation kernel from concrete physical rules, behavior models, and telemetry allows individual components to evolve and be compared fairly.

This thesis addresses that engineering and modeling problem by designing a *population-based multi-agent (PBMA) simulation framework* in Rust. Instead of simulating every individual entity, the framework represents aggregated *populations per cell* on a discrete cellular-automaton grid. A small, deterministic, chunk-parallel kernel (`pbma-core`) owns the spatial storage, double-buffered tick orchestration, planetary physics, trait-distribution evolution, and extensible domain registries, while domain coupling---organism--environment metabolism, inter-species interaction, migration, and telemetry---is injected through strictly typed ports.

The thesis is organized as a *two-stage design investigation* into how adaptive agent behavior can be coupled with large-scale spatial evolution:

+ *Stage 1 (Typed Decision-Model Feasibility and Distillation):* We first test whether off-the-shelf, non-autoregressive "System 1" typed decision models (specifically `laya-rs` @src:laya-rs running Laya @src:laya, chosen from open-weight candidates alongside earlier prototypes such as JevK5 @src:jevk5) can drive ecological growth ticks from structured cell-context queries---either directly, after domain fine-tuning, or after offline distillation into a fast Random Forest @src:breiman-random-forests-2001 @src:hinton-2015-distillation. Measuring CPU latency, probability calibration @src:guo-calibration-2017, and regression fit reveals hard scaling, calibration, and semantic label-coupling limits when calling transformer models inside dense cellular-automaton loops.
+ *Stage 2 (Universal Evolutionary Kernel, Distance Phylogenetics, and Unlabeled Predictability-Reward RL):* Informed by Stage 1, we design a physically grounded, universal-trait evolutionary kernel parameterized via the Metabolic Theory of Ecology (MTE) @src:brown-2004-mte and closed biogeochemical loops capable of deep-time runs over 5,000+ ticks. Rather than tracking only birth centroids, the framework reconstructs phylogenies directly from live continuous trait distributions using distance metrics and Neighbor-Joining @src:saitou-nei-1987-nj. Finally, to remove brittle hand-coded interaction rules without requiring semantic trait labels or heavy neural training, we replace fixed ecological rules with lightweight, pure-Rust non-deep-learning reinforcement learning (`Bilinear-NES`, `RFF-AC`, and `Tile-Q`) driven by homeostatic survival and online predictive-information rewards, while preparing clean kernel ports so full Deep RL can be plugged in as future work.

To evaluate the framework under demanding spatial and evolutionary conditions, this thesis uses *planetary macroevolution and biodiversity* as its concrete testbed. Ecological systems exhibit strong spatial coupling, deep-time feedbacks such as the Great Oxidation Event (GOE) @src:holland-2006-goe @src:lyons-2014-oxygen, and macroevolutionary radiations across aquatic, terrestrial, and aerial niches. Within this testbed, we also examine a classic macroecological question: what happens to regional versus global biodiversity when living conditions become "hyperoptimal" everywhere? Under benign, spatially uniform conditions, generalist species may outcompete local specialists and homogenize communities across regions---a hypothesis that requires both large spatial grids and rich local interaction dynamics to test. Crucially, the framework is designed as an *exploratory experimental platform*, not a calibrated digital twin of Earth's history; the scenarios serve to stress-test kernel scaling, long-horizon physical stability, phylogenetic reconstruction, and rule-free RL transferability.

== Ecosystem Diversities <chp:ecosystem-diversities>

To quantify biodiversity outcomes in the concrete evaluation scenario across geographical regions, three established measures are used:

- *#math.alpha\-Diversity* describes the amount of species diversity within a particular area or ecosystem. It is usually expressed as the number of species. @src:whittaker-alpha-beta-diversity

- *#math.beta\-Diversity* describes the amount of species diversity between ecosystems. It is usually expressed as the number of species that are unique to each area. @src:whittaker-alpha-beta-diversity

- *#math.gamma\-Diversity* describes the amount of species diversity across all ecosystems of a large region. This number is typically derived by counting the total number of species, similar to the #math.alpha\-Diversity. @src:whittaker-alpha-beta-diversity

#{
  show: it => [#it <tbl:example-beta-gamma-alpha-calculation>]
  show: figure.with(
    caption: [Illustration of the calculation of $alpha$-, $beta$-, and $gamma$-Diversity],
  )

  let ec1_species = ("A", "B", "C", "D", "E", "F")
  let ec2_species = ("F", "G", "H", "I")
  let ec3_species = ("H", "I", "J")
  let all_ecosystems = (ec1_species, ec2_species, ec3_species)
  table(
    columns: (auto,) + (1fr,) * 3,
    fill: (x, y) => {
      if y == 0 {
        return gray.lighten(50%)
      }

      if calc.rem(y, 2) == 0 {
        return gray.lighten(80%)
      }
    },
    table.header[*Hypothetical Species*][*Ecosystem 1*][*Ecosystem 2*][*Ecosystem 3*],
    ..for species in all_ecosystems.join().dedup().sorted() {
      (
        [#species],
        ..all_ecosystems.map(ec => if ec.contains(
          species,
        ) [#sym.crossmark] else []),
      )
    },
    [$alpha$-Diversity], ..all_ecosystems.map(ec => [#ec.dedup().len()]),
    table.cell(rowspan: 2, align: horizon)[$beta$-Diversity],
    ..(
      ..for i in range(all_ecosystems.len() - 1) {
        for j in range(all_ecosystems.len()) {
          ((j, range(all_ecosystems.len()).filter(k => k != j).at(i)),)
        }
      },
    ).map(((i, j)) => [
      #let this_ecosystem = all_ecosystems.at(i)
      #let target_ecosystem = all_ecosystems.at(j)
      #[#set text(size: 0.8em)
        vs. Ecosystem #(j + 1):]
      #(
        (this_ecosystem + target_ecosystem).dedup().len()
          - this_ecosystem
            .filter(species => target_ecosystem.contains(species))
            .len()
      )
    ]),
    [$gamma$-Diversity],
    table.cell(colspan: all_ecosystems.len())[#(
      all_ecosystems.join().dedup().len()
    )],
  )
}

An illustrative example of their calculation is given in @tbl:example-beta-gamma-alpha-calculation.


== Research Questions <chp:research-questions>

#grid(
  columns: (auto, 1fr),
  inset: (y: 0.65em),
  gutter: 0.5em,
  align: (left, left),
  [*RQ1*],
  [*How can a large-scale discrete simulation framework couple a deterministic, chunk-parallel kernel with interchangeable adaptive decision models---moving from off-the-shelf typed decision models and distilled surrogates to rule-free reinforcement learning over unlabeled traits?*

    Rather than hard-coding every ecological rule or committing upfront to heavy GPU training pipelines, the kernel exposes strictly typed interaction ports (`EnvironmentInteraction`, `SpeciesInteraction`, `MigrationPolicy`). In Stage 1, we test whether a fine-tuned non-autoregressive "System 1" typed decision model (`laya-rs`) and its Random Forest distillation can drive population ticks directly. In Stage 2, we investigate whether lightweight, pure-Rust non-deep-learning RL controllers (`Bilinear-NES`, `RFF-AC`, `Tile-Q`) can learn non-trivial ecological interactions over arbitrary unlabeled traits using intrinsic predictive-information rewards.],

  [*RQ2*],
  [*How can adaptive or learned agent behavior be combined with closed-loop planetary physics and universal allometric trade-offs so that deep-time coupled dynamics remain bounded, extensible, and bit-reproducible?*

    In coupled spatial systems, organisms continuously alter atmospheric gases and detritus (for example, oxygenic photosynthesis driving a Great Oxidation Event). Grounding abiotic chemistry in closed weathering, escape, and condensation loops---while enforcing MTE metabolic scaling, double-buffered cell snapshots, canonical iteration order, and deterministic per-cell random streams---prevents runaway thermal collapse over thousands of ticks and guarantees bit-identical parallel runs.],

  [*RQ3*],
  [*How far do general-purpose typed decision models transfer to ecological control, and how do mechanistic MTE trait distributions, distance-based phylogenetics, and predictability-reward RL compare over long evolutionary horizons?*

    Measuring zero-shot accuracy, probability calibration, and CPU latency of `laya-rs` exposes where semantic label-coupled models break down. Comparing Stage 1 against Stage 2 tests whether universal 13-trait evolutionary mechanics, live Gaussian-distribution phylogenies (Hellinger distance and Neighbor-Joining), and homeostatic predictive-information RL recover sustained diversification without hardcoded species labels.],
)

== Goals

- Design and implement a modular, bit-reproducible, chunk-parallel PBMA simulation kernel in Rust (`pbma-core`, `pbma-sim`) with hexagonal ports, double-buffered grids, and extensible gas/trait registries.
- Evaluate Stage 1 feasibility of off-the-shelf typed decision models (`laya-rs`, selected alongside prior candidate prototypes such as JevK5 @src:jevk5) via zero-shot inference, RLCD fine-tuning, and Random Forest distillation.
- Engineer the Stage 2 universal evolutionary engine with closed planetary biogeochemistry, MTE-grounded allometric parameter reduction (`AllometricBaseParams`), 13 universal biophysical traits capable of 5,000+ tick deep-time runs, and distribution-aware distance phylogenetics.
- Replace brittle hardcoded inter-species rules with pure-Rust non-DL predictability-reward RL (`Bilinear-NES`, `RFF-AC`, `Tile-Q`) over arbitrary unlabeled traits, while keeping `pbma-core` ports ready for future Deep RL integration.


== Evaluation Scenario Hypotheses <chp:hypothesis>

To instantiate the framework on a concrete scientific testbed and address the research questions in @chp:research-questions, the evaluation scenarios test the following working expectations:

+ Under hyperoptimal living conditions, the #math.alpha\-Diversity is close to equal to the #math.gamma\-Diversity ($beta = gamma slash alpha -> 1$).
+ Under harsh, heterogeneous living conditions, the #math.alpha\-Diversity is significantly lower than the #math.gamma\-Diversity, exhibiting strong regional specialization ($beta >> 1$).
+ Hyperoptimal living conditions result in a higher #math.gamma\-Diversity than harsh living conditions.
+ General-purpose typed decision models transfer only partially out of the box---exposing latency, calibration, and label-coupling limits---whereas pairing homeostatic survival with online predictive-information rewards prevents Dark Room collapse and sustains non-trivial, law-like multi-agent coexistence over unlabeled traits.

