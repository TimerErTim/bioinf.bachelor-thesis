#!/usr/bin/env python3
"""Generate reproducible SVG visualizations for the bachelor thesis from
`experiments/evolution_eval/summary.json`.

Uses only Python's standard library so plots can be regenerated offline cleanly
and embedded natively into Typst PDF/A-3u builds.
"""

from __future__ import annotations

import json
import math
from pathlib import Path
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parent.parent
SUMMARY_PATH = ROOT / "experiments" / "evolution_eval" / "summary.json"
OUT_DIR = ROOT / "thesis" / "figures"

# Colorblind-safe Okabe-Ito palette
BLUE = "#0072B2"
VERMILION = "#D55E00"
GREEN = "#009E73"
ORANGE = "#E69F00"
PURPLE = "#CC79A7"
SKY = "#56B4E9"
DARK = "#1E293B"
MUTED = "#64748B"
GRID = "#E2E8F0"
BG = "#FFFFFF"
PANEL_BG = "#F8FAFC"


def svg_doc(width: int, height: int, body: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" '
        f'width="{width}" height="{height}" font-family="DejaVu Sans, Arial, sans-serif">\n'
        f'  <rect width="{width}" height="{height}" fill="{BG}"/>\n'
        f"{body}\n"
        f"</svg>\n"
    )


def text_el(
    x: float,
    y: float,
    txt: str,
    size: int = 11,
    anchor: str = "start",
    weight: str = "normal",
    fill: str = DARK,
    rotate: str | None = None,
) -> str:
    rot = f' transform="{rotate}"' if rotate else ""
    return (
        f'  <text x="{x:.1f}" y="{y:.1f}" font-size="{size}" text-anchor="{anchor}" '
        f'font-weight="{weight}" fill="{fill}"{rot}>{escape(txt)}</text>'
    )


def line_plot_panel(
    x0: float,
    y0: float,
    pw: float,
    ph: float,
    title: str,
    x_label: str,
    y_label: str,
    x_vals: list[float],
    series: list[tuple[str, list[float], str, str | None]],
    y_min: float | None = None,
    y_max: float | None = None,
    legend_pos: str = "top-right",
) -> str:
    pad_l, pad_r, pad_t, pad_b = 58.0, 18.0, 32.0, 44.0
    gx0, gy0 = x0 + pad_l, y0 + pad_t
    gw, gh = pw - pad_l - pad_r, ph - pad_t - pad_b

    all_y = [v for _, ys, _, _ in series for v in ys if math.isfinite(v)]
    lo_y = min(all_y) if y_min is None else y_min
    hi_y = max(all_y) if y_max is None else y_max
    if hi_y <= lo_y:
        hi_y = lo_y + 1.0
    lo_x = min(x_vals)
    hi_x = max(x_vals) if max(x_vals) > min(x_vals) else min(x_vals) + 1.0

    def map_x(v: float) -> float:
        return gx0 + ((v - lo_x) / (hi_x - lo_x)) * gw

    def map_y(v: float) -> float:
        clamped = min(max(v, lo_y), hi_y)
        return gy0 + gh - ((clamped - lo_y) / (hi_y - lo_y)) * gh

    out: list[str] = []
    out.append(
        f'  <rect x="{gx0:.1f}" y="{gy0:.1f}" width="{gw:.1f}" height="{gh:.1f}" '
        f'fill="{PANEL_BG}" stroke="{GRID}" stroke-width="1"/>'
    )
    out.append(text_el(gx0 + gw * 0.5, y0 + 20, title, size=13, anchor="middle", weight="bold"))

    # Horizontal grid + y ticks
    n_yticks = 5
    for i in range(n_yticks):
        frac = i / (n_yticks - 1)
        val = lo_y + frac * (hi_y - lo_y)
        yy = gy0 + gh - frac * gh
        out.append(
            f'  <line x1="{gx0:.1f}" y1="{yy:.1f}" x2="{gx0 + gw:.1f}" y2="{yy:.1f}" '
            f'stroke="{GRID}" stroke-width="1"/>'
        )
        fmt = f"{val:.2f}" if abs(hi_y - lo_y) < 4.0 else (f"{val:.1f}" if abs(hi_y) < 50 else f"{val:.0f}")
        out.append(text_el(gx0 - 6, yy + 4, fmt, size=10, anchor="end", fill=MUTED))

    # Vertical grid + x ticks
    n_xticks = 5
    for i in range(n_xticks):
        frac = i / (n_xticks - 1)
        val = lo_x + frac * (hi_x - lo_x)
        xx = gx0 + frac * gw
        out.append(
            f'  <line x1="{xx:.1f}" y1="{gy0:.1f}" x2="{xx:.1f}" y2="{gy0 + gh:.1f}" '
            f'stroke="{GRID}" stroke-width="1"/>'
        )
        out.append(text_el(xx, gy0 + gh + 16, f"{val:.0f}", size=10, anchor="middle", fill=MUTED))

    # Axis borders & labels
    out.append(
        f'  <rect x="{gx0:.1f}" y="{gy0:.1f}" width="{gw:.1f}" height="{gh:.1f}" '
        f'fill="none" stroke="#94A3B8" stroke-width="1.2"/>'
    )
    out.append(text_el(gx0 + gw * 0.5, y0 + ph - 6, x_label, size=11, anchor="middle", fill=DARK))
    yc = gy0 + gh * 0.5
    out.append(
        text_el(
            x0 + 14,
            yc,
            y_label,
            size=11,
            anchor="middle",
            fill=DARK,
            rotate=f"rotate(-90 {x0 + 14:.1f} {yc:.1f})",
        )
    )

    # Polylines
    for _, ys, color, dash in series:
        pts = " ".join(f"{map_x(x):.1f},{map_y(y):.1f}" for x, y in zip(x_vals, ys))
        dash_attr = f' stroke-dasharray="{dash}"' if dash else ""
        out.append(
            f'  <polyline fill="none" stroke="{color}" stroke-width="2.2" '
            f'stroke-linejoin="round" stroke-linecap="round"{dash_attr} points="{pts}"/>'
        )

    # Legend box
    leg_w = max(130, max(len(lbl) for lbl, _, _, _ in series) * 6.5 + 34)
    leg_h = 12 + len(series) * 16
    if legend_pos == "top-right":
        lx, ly = gx0 + gw - leg_w - 8, gy0 + 8
    elif legend_pos == "mid-right":
        lx, ly = gx0 + gw - leg_w - 8, gy0 + gh * 0.36
    else:  # top-left
        lx, ly = gx0 + 8, gy0 + 8

    out.append(
        f'  <rect x="{lx:.1f}" y="{ly:.1f}" width="{leg_w:.1f}" height="{leg_h:.1f}" '
        f'rx="4" fill="#FFFFFF" fill-opacity="0.92" stroke="{GRID}" stroke-width="1"/>'
    )
    for idx, (lbl, _, color, dash) in enumerate(series):
        row_y = ly + 15 + idx * 16
        dash_attr = f' stroke-dasharray="{dash}"' if dash else ""
        out.append(
            f'  <line x1="{lx + 8:.1f}" y1="{row_y - 3:.1f}" x2="{lx + 26:.1f}" '
            f'y2="{row_y - 3:.1f}" stroke="{color}" stroke-width="2.4"{dash_attr}/>'
        )
        out.append(text_el(lx + 32, row_y, lbl, size=10, fill=DARK))

    return "\n".join(out)


def make_architecture_diagram() -> str:
    w, h = 860, 410
    parts: list[str] = []
    parts.append(text_el(w / 2, 26, "PBMA Hexagonal Architecture and Six-Phase Tick Pipeline", size=15, anchor="middle", weight="bold"))

    # Top: crates & dependencies
    def box(x: float, y: float, bw: float, bh: float, title: str, lines: list[str], fill: str, stroke: str) -> str:
        res = [
            f'  <rect x="{x}" y="{y}" width="{bw}" height="{bh}" rx="8" fill="{fill}" stroke="{stroke}" stroke-width="1.8"/>',
            text_el(x + bw / 2, y + 20, title, size=12, anchor="middle", weight="bold", fill=stroke),
        ]
        for i, ln in enumerate(lines):
            res.append(text_el(x + bw / 2, y + 38 + i * 15, ln, size=10, anchor="middle", fill=DARK))
        return "\n".join(res)

    parts.append(box(24, 46, 360, 122, "pbma-core (Kernel)", [
        "Hardcoded env <-> env physics (diffusion, pressure,",
        "wind advection, ozone/UV, greenhouse, CH4 ox.)",
        "Population trait distributions (mean, variance, neutral drift)",
        "Gaussian gene flow, Lande/Fisher selection & Phylogeny",
        "CBOR v2 Trace Snapshot & MultiRecorder",
    ], "#EFF6FF", BLUE))

    parts.append(box(450, 46, 386, 122, "pbma-sim (Pluggable Experimental Adapters)", [
        "BiochemicalEnvInteraction (env <-> species + trade-offs)",
        "EcologicalSpeciesInteraction (species <-> species, MARL port)",
        "BiomechanicsMigration (terrain + aerodynamic wind lift)",
        "EcologicalMetricsRecorder (alpha, beta, gamma, H', D_GS)",
        "Scenarios: GOE, Hyperoptimal/Harsh, Exaptation",
    ], "#ECFDF5", GREEN))

    # Dependency arrow sim -> core
    parts.append(f'  <line x1="450" y1="106" x2="390" y2="106" stroke="{DARK}" stroke-width="2" marker-end="url(#arrow)"/>')
    parts.append(text_el(420, 98, "depends on", size=9, anchor="middle", fill=MUTED))

    # Bottom: 6-phase pipeline box
    parts.append(f'  <rect x="24" y="196" width="812" height="194" rx="8" fill="{PANEL_BG}" stroke="#CBD5E1" stroke-width="1.4"/>')
    parts.append(text_el(430, 218, "TickDriver::tick Execution Order (Double-Buffered 64x64 Chunks, Bit-Identical Sequential / rayon Parallel)", size=12, anchor="middle", weight="bold"))

    phases = [
        ("1. Core Env", ["env <-> env", "CA physics"], BLUE),
        ("2. Env x Bio", ["EnvironmentInteraction", "+ microevolution"], GREEN),
        ("3. Bio x Bio", ["SpeciesInteraction", "(MARL hook)"], ORANGE),
        ("4. Migration", ["MigrationPolicy", "+ gene flow merge"], GREEN),
        ("5. Macroevo", ["Swap back->front", "Speciation & HGT"], BLUE),
        ("6. Telemetry", ["MultiRecorder", "CSV / CBOR v2"], PURPLE),
    ]
    bw, bh = 118, 86
    gap = 12
    sx = 42
    for idx, (ptitle, plines, pcol) in enumerate(phases):
        bx = sx + idx * (bw + gap)
        by = 238
        parts.append(f'  <rect x="{bx}" y="{by}" width="{bw}" height="{bh}" rx="6" fill="#FFFFFF" stroke="{pcol}" stroke-width="1.7"/>')
        parts.append(text_el(bx + bw / 2, by + 24, ptitle, size=11, anchor="middle", weight="bold", fill=pcol))
        for j, pl in enumerate(plines):
            parts.append(text_el(bx + bw / 2, by + 46 + j * 15, pl, size=9, anchor="middle", fill=DARK))
        if idx < len(phases) - 1:
            ax1, ax2, ay = bx + bw, bx + bw + gap - 2, by + bh / 2
            parts.append(f'  <line x1="{ax1}" y1="{ay}" x2="{ax2}" y2="{ay}" stroke="{DARK}" stroke-width="1.8" marker-end="url(#arrow)"/>')

    parts.append(text_el(430, 354, "Frozen snapshot invariant: Phases 1-4 read immutable front grid and write to private chunk buffers;", size=10, anchor="middle", fill=MUTED))
    parts.append(text_el(430, 370, "fluxes and speciation apply in canonical row-major order, guaranteeing deterministic runs across thread counts.", size=10, anchor="middle", fill=MUTED))

    defs = (
        '  <defs><marker id="arrow" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto">'
        f'<polygon points="0 0, 8 3, 0 6" fill="{DARK}"/></marker></defs>\n'
    )
    return svg_doc(w, h, defs + "\n".join(parts))


def make_hyperoptimal_vs_harsh(data: dict) -> str:
    hyp = data["hyperoptimal"]
    har = data["harsh"]
    ticks = [float(r["tick"]) for r in hyp]

    p1 = line_plot_panel(
        10, 10, 415, 290,
        "Spatial Turnover (Whittaker beta = gamma / alpha)",
        "Simulation tick", "beta diversity",
        ticks,
        [
            ("Harsh heterogeneous", [r["beta"] for r in har], VERMILION, None),
            ("Hyperoptimal uniform", [r["beta"] for r in hyp], BLUE, "6,3"),
        ],
        y_min=0.9, y_max=4.6, legend_pos="top-right",
    )
    p2 = line_plot_panel(
        435, 10, 415, 290,
        "Local Richness (alpha) and Total Biomass",
        "Simulation tick", "alpha / Biomass (x10k)",
        ticks,
        [
            ("Hyperoptimal alpha", [r["alpha"] for r in hyp], BLUE, None),
            ("Harsh alpha", [r["alpha"] for r in har], VERMILION, None),
            ("Hyperoptimal bio (x10k)", [r["total_pop"] / 10000.0 for r in hyp], GREEN, "5,3"),
            ("Harsh bio (x10k)", [r["total_pop"] / 10000.0 for r in har], ORANGE, "5,3"),
        ],
        y_min=0.0, y_max=42.0, legend_pos="top-left",
    )
    return svg_doc(860, 310, p1 + "\n" + p2)


def make_goe_atmosphere_traits(data: dict) -> str:
    goe = data["goe"]
    ticks = [float(r["tick"]) for r in goe]

    # Normalize atmospheric quantities relative to intuitive scales so all dynamics fit cleanly
    o2_scaled = [r["o2"] / 100.0 for r in goe]       # x100 units (up to ~11.6)
    ch4_scaled = [r["ch4"] / 100.0 for r in goe]     # x100 units (~4.0 - 8.4)
    o3_scaled = [r["o3"] / 10.0 for r in goe]        # x10 units (up to ~7.2)
    uv_scaled = [r["mean_uv"] / 2.5 for r in goe]    # /2.5 W/m2 (~9.2 -> 1.0)

    p1 = line_plot_panel(
        10, 10, 415, 295,
        "Atmospheric Shift During Emergent GOE",
        "Simulation tick", "Normalized level",
        ticks,
        [
            ("O2 (x100 mol)", o2_scaled, BLUE, None),
            ("CH4 (x100 mol)", ch4_scaled, ORANGE, None),
            ("O3 (x10 mol)", o3_scaled, GREEN, None),
            ("Surface UV (/2.5 W/m2)", uv_scaled, VERMILION, "5,3"),
        ],
        y_min=0.0, y_max=12.5, legend_pos="top-left",
    )
    p2 = line_plot_panel(
        435, 10, 415, 295,
        "Evolving Metabolic Traits (From Methanogens)",
        "Simulation tick", "Trait value [0, 1]",
        ticks,
        [
            ("Methanogenesis (mean)", [r["mean_mth"] for r in goe], ORANGE, None),
            ("Oxygenic photo. (max)", [r["max_oph"] for r in goe], GREEN, "5,3"),
            ("Oxygenic photo. (mean)", [r["mean_oph"] for r in goe], GREEN, None),
            ("Oxidative defense (mean)", [r["mean_oxd"] for r in goe], PURPLE, None),
            ("Aerobic resp. (mean)", [r["mean_aer"] for r in goe], BLUE, None),
        ],
        y_min=0.0, y_max=0.85, legend_pos="top-right",
    )
    return svg_doc(860, 315, p1 + "\n" + p2)


def make_goe_phylogeny(data: dict) -> str:
    nodes = data["goe_phylogeny"]
    by_id = {n["id_raw"]: n for n in nodes}
    children: dict[int, list[int]] = {n["id_raw"]: [] for n in nodes}
    roots: list[int] = []
    for n in nodes:
        pid = n["parent_raw"]
        if pid is None or pid not in by_id:
            roots.append(n["id_raw"])
        else:
            children[pid].append(n["id_raw"])

    # Assign leaf Y positions deterministically in pre-order / tree DFS
    leaf_order: list[int] = []

    def dfs_collect(nid: int) -> list[float]:
        ch = children[nid]
        if not ch:
            idx = len(leaf_order)
            leaf_order.append(nid)
            return [float(idx)]
        ys: list[float] = []
        # Include parent as its own continuation branch if it stays alive
        for cid in ch:
            ys.extend(dfs_collect(cid))
        return ys

    y_pos: dict[int, float] = {}
    cursor = [0]

    def assign_y(nid: int) -> float:
        ch = children[nid]
        if not ch:
            y_pos[nid] = float(cursor[0])
            cursor[0] += 1
            return y_pos[nid]
        child_ys = [assign_y(cid) for cid in ch]
        # Give parent a small deterministic slot midpoint
        mid = 0.5 * (min(child_ys) + max(child_ys))
        y_pos[nid] = mid
        return mid

    for r in roots:
        assign_y(r)

    max_tick = max(r["tick"] for r in data["goe"])
    n_leaves = max(1, cursor[0])

    w = 880
    top_pad, bot_pad, left_pad, right_pad = 44.0, 50.0, 126.0, 200.0
    row_h = 18.0
    h = int(top_pad + bot_pad + max(n_leaves, 8) * row_h)
    pw = w - left_pad - right_pad
    ph = h - top_pad - bot_pad

    def mx(t: float) -> float:
        return left_pad + (t / max_tick) * pw

    def my(idx_val: float) -> float:
        if n_leaves <= 1:
            return top_pad + ph / 2
        return top_pad + (idx_val / (n_leaves - 1)) * ph

    def pathway_color(n: dict) -> str:
        dom = n["dominant_metabolism"]
        if n["centroid_oph"] >= 0.25 or dom == "Oxygenic":
            return GREEN
        if n["centroid_aer"] >= 0.18 or dom == "Aerobic":
            return BLUE
        return ORANGE

    parts: list[str] = []
    parts.append(text_el(w / 2, 24, "Emergent GOE Phylogenetic Tree (Root: Anaerobic Methanogen)", size=14, anchor="middle", weight="bold"))

    # Background time ticks
    for tick_mark in [0, 40, 80, 120, 160, 199]:
        tx = mx(float(tick_mark))
        parts.append(f'  <line x1="{tx:.1f}" y1="{top_pad - 8:.1f}" x2="{tx:.1f}" y2="{top_pad + ph + 8:.1f}" stroke="{GRID}" stroke-width="1"/>')
        parts.append(text_el(tx, top_pad + ph + 24, f"t={tick_mark}", size=10, anchor="middle", fill=MUTED))

    # Draw tree edges & horizontal lineage lifespans
    for n in nodes:
        nid = n["id_raw"]
        ny = my(y_pos[nid])
        x_start = mx(float(n["spawn_tick"]))
        x_end = mx(float(n["extinct_tick"] if n["extinct_tick"] is not None else max_tick))
        col = pathway_color(n)

        if n["parent_raw"] is not None and n["parent_raw"] in y_pos:
            py = my(y_pos[n["parent_raw"]])
            parts.append(f'  <line x1="{x_start:.1f}" y1="{py:.1f}" x2="{x_start:.1f}" y2="{ny:.1f}" stroke="{col}" stroke-width="1.5"/>')

        parts.append(f'  <line x1="{x_start:.1f}" y1="{ny:.1f}" x2="{x_end:.1f}" y2="{ny:.1f}" stroke="{col}" stroke-width="2.0"/>')

        if n["extinct_tick"] is not None:
            parts.append(f'  <text x="{x_end + 4:.1f}" y="{ny + 3.5:.1f}" font-size="10" font-weight="bold" fill="{VERMILION}">x (extinct t={n["extinct_tick"]})</text>')
        elif not children[nid] or n["parent_raw"] is None:
            tag = f'{n["name"]} (oph={n["centroid_oph"]:.2f}, aer={n["centroid_aer"]:.2f})'
            parts.append(f'  <circle cx="{x_end:.1f}" cy="{ny:.1f}" r="3.2" fill="{col}"/>')
            parts.append(text_el(x_end + 6, ny + 3.5, tag, size=9, fill=DARK))

    # Legend at top-left
    lx, ly = 14, 48
    parts.append(f'  <rect x="{lx}" y="{ly}" width="102" height="62" rx="4" fill="#FFFFFF" stroke="{GRID}"/>')
    for i, (lbl, col) in enumerate([("Methanogen", ORANGE), ("Oxygenic >=0.25", GREEN), ("Aerobic boost", BLUE)]):
        ry = ly + 16 + i * 17
        parts.append(f'  <line x1="{lx + 6}" y1="{ry - 3}" x2="{lx + 20}" y2="{ry - 3}" stroke="{col}" stroke-width="2.4"/>')
        parts.append(text_el(lx + 25, ry, lbl, size=9, fill=DARK))

    return svg_doc(w, h, "\n".join(parts))


def make_tradeoff_and_exaptation(data: dict) -> str:
    ad = data["anti_demon"]
    ad_ticks = [float(r["tick"]) for r in ad]
    p1 = line_plot_panel(
        10, 10, 415, 295,
        "Trade-Off Enforcement: Specialist vs. God Species",
        "Simulation tick", "Global biomass",
        ad_ticks,
        [
            ("Lean specialist", [r["specialist_pop"] for r in ad], GREEN, None),
            ("Bloated generalist", [r["god_pop"] for r in ad], VERMILION, "6,3"),
        ],
        y_min=0.0, legend_pos="top-right",
    )

    ex = data["exaptation"]
    ex_ticks = [float(r["tick"]) for r in ex]
    p2 = line_plot_panel(
        435, 10, 415, 295,
        "Prehistoric Rugged World: Morphology & Exaptation",
        "Simulation tick", "Mean trait / mass",
        ex_ticks,
        [
            ("Mean body mass", [r["mean_body_mass"] for r in ex], VERMILION, None),
            ("Max integument area", [r["max_integument"] for r in ex], ORANGE, "5,3"),
            ("Mean integument area", [r["mean_integument"] for r in ex], ORANGE, None),
            ("Mean glide factor", [r["mean_glide_factor"] for r in ex], BLUE, None),
            ("Mean armor", [r["mean_armor"] for r in ex], PURPLE, "2,3"),
        ],
        y_min=0.0, legend_pos="mid-right",
    )
    return svg_doc(860, 315, p1 + "\n" + p2)


def main() -> None:
    data = json.loads(SUMMARY_PATH.read_text(encoding="utf-8"))
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    outputs = {
        "architecture_pipeline.svg": make_architecture_diagram(),
        "hyperoptimal_vs_harsh.svg": make_hyperoptimal_vs_harsh(data),
        "goe_atmosphere_traits.svg": make_goe_atmosphere_traits(data),
        "goe_phylogeny.svg": make_goe_phylogeny(data),
        "tradeoff_and_exaptation.svg": make_tradeoff_and_exaptation(data),
    }

    for name, content in outputs.items():
        path = OUT_DIR / name
        path.write_text(content, encoding="utf-8")
        print(f"Wrote {path.relative_to(ROOT)} ({len(content)} bytes)")


if __name__ == "__main__":
    main()
