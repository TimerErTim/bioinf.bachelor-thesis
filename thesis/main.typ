// Thanks for using this thesis template!
// Please submit any issues or feature requests to https://github.com/TimerErTim/hagenberg-thesis-typst/issues
// Refer to the documentation at https://github.com/TimerErTim/hagenberg-thesis-typst/tree/main/easy-hgb-thesis-manual.pdf for more information.

#import "@preview/easy-hgb-thesis:0.2.4": (
  THESIS_STYLE, WORK_TYPES, full-thesis, generative-ai-documentation, titlepage,
)
#import "style.typ": style-document

#let title = sys.inputs.at("title", default: "TITLE MISSING")
#let printing = eval(sys.inputs.at("printing", default: "false"))

#set document(
  title: title,
  author: "Tim Peko",
  description: ```
  This bachelor thesis designs, implements, and evaluates a deterministic, chunk-parallel Population-Based Multi-Agent (PBMA) simulation framework in Rust for large-scale planetary ecology and macroevolution.

  Core components include:
  1. Hardcoded abiotic cellular-automaton physics (gas diffusion, hydrostatic pressure, wind advection, terrain cover/unevenness, ozone UV shielding, and greenhouse balance).
  2. Framework-owned Gaussian trait-distribution dynamics (mean offset, standing variance, gene flow, Lande-Fisher selection, metabolic allometry, and branching phylogenetic speciation).
  3. Pluggable mechanistic proteome trade-offs, distance-based phylogenetic reconstruction, pretrained decision adapters, and lightweight predictability-reward RL on unlabeled traits.
  ```,
  keywords: (
    "simulation framework",
    "cellular automata",
    "multi-agent systems",
    "open-ended evolution",
    "population genetics",
  ),
)
#set text(lang: "en")
#import "abbrev.typ": abbr

#let apply-link-style(it) = {
  show link: it => if type(it.dest) == location {
    it
  } else {
    underline(it)
  }
  it
}

#let apply-abbreviation-highlighting(it) = (
  abbr
    .keys()
    .fold(it, (it, key) => {
      show key: emph
      it
    })
)

#let apply-autoplaced-figures(it) = {
  set figure(placement: auto)
  it
}

#show: full-thesis.with(
  titlepage: titlepage(
    "Medical and Bioinformatics",
    "FH-Prof. PD DI Dr. Stephan Winkler",
    work-type: WORK_TYPES.bachelor-thesis,
  ),
  acknowledgement: include "chapters/acknowledgement.typ", // Can be deleted if not required
  kurzfassung: include "chapters/kurzfassung.typ",
  abstract: include "chapters/abstract.typ",
  appendix: [
    #include "chapters/appendix.typ"

    = Generative AI Disclaimer
    #generative-ai-documentation(
      verification-confirmed: true,
      responsibility-confirmed: true,
    )
  ],
  bibl: bibliography("../bib.yaml"), // Can be replaced with a BibLaTex file,
  abbreviations: abbr,
  include-print-size-control: printing,

  thesis-style: THESIS_STYLE.classic,
  document-style: it => {
    set text(font: "Libertinus Serif")
    let sans-fonts = state("_eht-sans-fonts")
    sans-fonts.update(("Libertinus Sans",))
    show raw: set text(font: "JetBrains Mono")
    show math.equation: set text(font: "Libertinus Math")

    show: style-document

    it
  },
  content-style: it => {
    show table.cell.where(y: 0): strong
    show: apply-link-style
    show: apply-abbreviation-highlighting
    show: apply-autoplaced-figures
    it
  },
  appendix-style: it => {
    show: apply-link-style
    show: apply-abbreviation-highlighting
    show: apply-autoplaced-figures
    set figure(placement: none)
    it
  },
  acknowledgement-style: it => {
    show: apply-link-style
    it
  },
  abstract-style: it => {
    show: apply-link-style
    show: apply-abbreviation-highlighting
    it
  },
)

#include "chapters/introduction.typ"
#include "chapters/foundation.typ"
#include "chapters/methodology.typ"
#include "chapters/implementation.typ"
#include "chapters/experimental_design.typ"
#include "chapters/results.typ"
#include "chapters/discussion.typ"
#include "chapters/conclusion.typ"
