#import "common.typ": *

#let goe-phylogeny(
  data: json("/experiments/evolution_eval/summary.json"),
  width: 455pt,
) = {
  let nodes = data.goe_phylogeny
  let max-tick = float(data.goe.last().tick)

  let by-id = (:)
  let children-map = (:)
  for n in nodes {
    let key = str(n.id_raw)
    by-id.insert(key, n)
    children-map.insert(key, ())
  }
  let roots = ()
  for n in nodes {
    let key = str(n.id_raw)
    if n.parent_raw == none or not (str(n.parent_raw) in by-id) {
      roots.push(key)
    } else {
      let pkey = str(n.parent_raw)
      let ch = children-map.at(pkey)
      ch.push(key)
      children-map.insert(pkey, ch)
    }
  }

  let layout-subtree(key, cursor, children-map) = {
    let ch = children-map.at(key)
    if ch.len() == 0 {
      return (y: float(cursor), next: cursor + 1, map: ((key): float(cursor)))
    }
    let cur = cursor
    let child-ys = ()
    let merged = (:)
    for ckey in ch {
      let res = layout-subtree(ckey, cur, children-map)
      cur = res.next
      child-ys.push(res.y)
      for (k, v) in res.map {
        merged.insert(k, v)
      }
    }
    let mid = 0.5 * (calc.min(..child-ys) + calc.max(..child-ys))
    merged.insert(key, mid)
    (y: mid, next: cur, map: merged)
  }

  let y-map = (:)
  let cursor = 0
  for rk in roots {
    let res = layout-subtree(rk, cursor, children-map)
    cursor = res.next
    for (k, v) in res.map {
      y-map.insert(k, v)
    }
  }

  let n-leaves = calc.max(1, cursor)
  let top-pad = 28pt
  let bot-pad = 24pt
  let left-pad = 86pt
  let right-pad = 132pt
  let row-h = calc.min(12.5pt, calc.max(6.8pt, 360pt / calc.max(n-leaves, 8)))
  let lbl-size = if row-h < 9pt { 5.4pt } else { 6.4pt }
  let height = top-pad + bot-pad + calc.max(n-leaves, 8) * row-h
  let pw = width - left-pad - right-pad
  let ph = height - top-pad - bot-pad

  let mx(t) = left-pad + (float(t) / max-tick) * pw
  let my(v) = if n-leaves <= 1 {
    top-pad + ph * 0.5
  } else {
    top-pad + (v / float(n-leaves - 1)) * ph
  }

  let pathway-color(n) = {
    if n.centroid_oph >= 0.25 or n.dominant_metabolism == "Oxygenic" {
      pal-green
    } else if n.centroid_aer >= 0.18 or n.dominant_metabolism == "Aerobic" {
      pal-blue
    } else {
      pal-orange
    }
  }

  box(width: width, height: height)[
    #place(
      top + left,
      dx: 0pt,
      dy: 2pt,
      box(width: width)[#align(center)[#text(
        size: 8.8pt,
        weight: "bold",
        fill: pal-dark,
      )[
        Emergent GOE Phylogenetic Tree (Root: Anaerobic Methanogen)
      ]]],
    )

    // Vertical time ticks (computed dynamically from max_tick)
    #for i in range(6) {
      let tm = calc.round((i / 5.0) * max-tick, digits: 0)
      let tx = mx(tm)
      place(
        top + left,
        line(
          start: (tx, top-pad - 4pt),
          end: (tx, top-pad + ph + 4pt),
          stroke: 0.5pt + pal-grid,
        ),
      )
      place(
        top + left,
        dx: tx - 14pt,
        dy: top-pad + ph + 6pt,
        box(width: 28pt)[#align(center)[#text(
          size: 6.8pt,
          fill: pal-muted,
        )[t=#tm]]],
      )
    }

    // Branch edges & tips (track placed extinction labels to avoid overlaps on dense bursts)
    #let placed-ext-lbls = ()
    #for n in nodes {
      let key = str(n.id_raw)
      let ny = my(y-map.at(key))
      let xs = mx(n.spawn_tick)
      let xe = mx(if n.extinct_tick != none { n.extinct_tick } else {
        max-tick
      })
      let col = pathway-color(n)

      if n.parent_raw != none and (str(n.parent_raw) in y-map) {
        let py = my(y-map.at(str(n.parent_raw)))
        place(top + left, line(
          start: (xs, py),
          end: (xs, ny),
          stroke: 1.0pt + col,
        ))
      }
      place(top + left, line(
        start: (xs, ny),
        end: (xe, ny),
        stroke: 1.35pt + col,
      ))

      let ch = children-map.at(key)
      if n.extinct_tick != none {
        place(
          top + left,
          dx: xe - 2.2pt,
          dy: ny - 4.0pt,
          text(size: 6.2pt, weight: "bold", fill: pal-vermilion)[×],
        )
        let collides = placed-ext-lbls.any(p => (
          calc.abs(xe - p.at(0)) < 36pt and calc.abs(ny - p.at(1)) < 7.5pt
        ))
        if not collides {
          placed-ext-lbls.push((xe, ny))
          place(
            top + left,
            dx: xe + 3.0pt,
            dy: ny - 3.8pt,
            box(
              fill: rgb(255, 255, 255, 232),
              inset: (x: 1.5pt, y: 0.2pt),
              radius: 1.5pt,
              text(
                size: 5.5pt,
                weight: "bold",
                fill: pal-vermilion,
              )[t=#n.extinct_tick],
            ),
          )
        }
      } else if ch.len() == 0 or n.parent_raw == none {
        place(
          top + left,
          dx: xe - 1.8pt,
          dy: ny - 1.8pt,
          circle(radius: 1.8pt, fill: col),
        )
        place(
          top + left,
          dx: xe + 4pt,
          dy: ny - 3.5pt,
          text(size: lbl-size, fill: pal-dark)[
            #n.name (oph=#calc.round(n.centroid_oph, digits: 2), aer=#calc.round(n.centroid_aer, digits: 2))
          ],
        )
      }
    }

    // Legend box on left margin
    #place(
      top + left,
      dx: 4pt,
      dy: top-pad,
      box(
        width: 74pt,
        fill: white,
        stroke: 0.6pt + pal-grid,
        radius: 3pt,
        inset: 4pt,
      )[
        #for (lbl, col) in (
          ("Methanogen", pal-orange),
          ("Oxygenic >=0.25", pal-green),
          ("Aerobic boost", pal-blue),
        ) [
          #box(baseline: 20%, line(length: 10pt, stroke: 1.8pt + col))
          #h(3pt)
          #text(size: 6.2pt, fill: pal-dark)[#lbl] \
        ]
      ],
    )
  ]
}
