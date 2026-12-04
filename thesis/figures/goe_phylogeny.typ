#import "common.typ": *

#let goe-phylogeny(
  data: json("/experiments/evolution_eval/summary.json"),
  width: 445pt,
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
  let pw = 7.8cm
  let ph = calc.min(12.2cm, calc.max(6.4cm, n-leaves * 0.25cm))
  let lbl-size = if n-leaves > 34 { 5.0pt } else { 6.0pt }

  let mx(t) = (float(t) / max-tick) * 7.8
  let my(v) = if n-leaves <= 1 {
    0.5 * (ph / 1cm)
  } else {
    (1.0 - v / float(n-leaves - 1)) * (ph / 1cm)
  }

  let pathway-color(n) = {
    if n.centroid_pht >= 0.25 or n.dominant_metabolism == "Oxygenic" {
      pal-green
    } else if n.centroid_oxr >= 0.18 or n.dominant_metabolism == "Aerobic" {
      pal-blue
    } else {
      pal-orange
    }
  }

  let placed-ext-lbls = ()
  block(width: 100%)[
    #align(center)[#text(size: 8.8pt, weight: "bold", fill: pal-dark)[
      Emergent GOE Phylogenetic Tree (Root: Anaerobic Methanogen)
    ]]
    #v(3pt)
    #align(center)[
      #cetz.canvas(length: 1cm, {
        import cetz.draw: *

        // Vertical time guides
        for i in range(6) {
          let tm = calc.round((i / 5.0) * max-tick, digits: 0)
          let tx = mx(tm)
          line((tx, -0.2), (tx, (ph / 1cm) + 0.15), stroke: 0.45pt + pal-grid)
          content(
            (tx, -0.45),
            text(size: 6.4pt, fill: pal-muted)[t=#tm],
            anchor: "north",
          )
        }

        for n in nodes {
          let key = str(n.id_raw)
          let ny = my(y-map.at(key))
          let xs = mx(n.spawn_tick)
          let xe = mx(if n.extinct_tick != none { n.extinct_tick } else {
            max-tick
          })
          let col = pathway-color(n)

          if n.parent_raw != none and (str(n.parent_raw) in y-map) {
            let py = my(y-map.at(str(n.parent_raw)))
            line((xs, py), (xs, ny), stroke: 0.9pt + col)
          }
          line((xs, ny), (xe, ny), stroke: 1.25pt + col)

          let ch = children-map.at(key)
          if n.extinct_tick != none {
            content((xe, ny), text(
              size: 5.8pt,
              weight: "bold",
              fill: pal-vermilion,
            )[×])
            let collides = (
              float(n.extinct_tick) > max-tick - 15.0
                or placed-ext-lbls.any(p => (
                  calc.abs(xe - p.at(0)) < 1.15
                    and calc.abs(ny - p.at(1)) < 0.25
                ))
            )
            if not collides {
              placed-ext-lbls.push((xe, ny))
              content(
                (xe + 0.12, ny),
                box(
                  fill: rgb(255, 255, 255, 232),
                  inset: (x: 1.2pt, y: 0.2pt),
                  text(
                    size: 5.0pt,
                    weight: "bold",
                    fill: pal-vermilion,
                  )[t=#n.extinct_tick],
                ),
                anchor: "west",
              )
            }
          } else if ch.len() == 0 or n.parent_raw == none {
            circle((xe, ny), radius: 0.055, fill: col, stroke: none)
            content(
              (xe + 0.14, ny),
              text(size: lbl-size, fill: pal-dark)[
                #n.name (pht=#calc.round(n.centroid_pht, digits: 2), oxr=#calc.round(n.centroid_oxr, digits: 2))
              ],
              anchor: "west",
            )
          }
        }
      })
    ]
    #v(2pt)
    #align(center)[
      #box(fill: pal-panel, stroke: 0.6pt + pal-grid, radius: 3pt, inset: (
        x: 8pt,
        y: 3.5pt,
      ))[
        #for (lbl, col) in (
          ("Methanogen", pal-orange),
          ("Oxygenic >= 0.25", pal-green),
          ("Aerobic redox", pal-blue),
        ) [
          #box(baseline: 20%, line(length: 10pt, stroke: 1.8pt + col)) #h(
            3pt,
          ) #text(size: 6.3pt, fill: pal-dark)[#lbl] #h(8pt)
        ]
      ]
    ]
  ]
}
