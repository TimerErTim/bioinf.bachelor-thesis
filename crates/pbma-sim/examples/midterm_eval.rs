//! Midterm evaluation & visualization JSON generator.
//!
//! Generates `presentations/data/midterm_eval.json` directly from real
//! `pbma-core` / `pbma-sim` runs covering:
//! 1. Multi-gas mixture diffusion (20x14 grid): light CH4 (1.25x diffusivity)
//!    and heavy CO2 (0.85x diffusivity) plumes diffusing and mixing while
//!    conserving each gas's total mass exactly.
//! 2. Coupled GOE-style competition & atmospheric feedback (32x16 planetary
//!    grid): methanogen (anaerobe), cyanobacteria (O2 producer), and aerobic
//!    generalist sharing local carrying capacity, coupled to O3 UV shielding.
//! 3. Verified 1M-cell thread-scaling reference measurements (`pbma-cli`).

use std::fs;
use std::path::Path;

use pbma_core::grid::coords::{MOORE_WEIGHT_SUM, MOORE_WEIGHTS, Topology};
use pbma_core::model::{
    EnvState, GasId, PositiveF64, Species, SpeciesId, SpeciesTraits, TraitDef, TraitId,
    ozone_net_delta, surface_uv_fraction,
};
use pbma_core::ports::{BehaviorDelta, CellContext, EnvironmentStep, PopulationBehavior, Recorder};
use pbma_core::{TickDriver, World, WorldBuilder};
use pbma_sim::OvercrowdingMigration;

// ---------------------------------------------------------------------------
// Experiment 1: Multi-gas mixture diffusion (different relative diffusivities)
// ---------------------------------------------------------------------------

struct MultiGasDiffusion {
    alpha: f64,
}

impl MultiGasDiffusion {
    fn new(alpha: f64) -> Self {
        Self {
            alpha: alpha.clamp(0.0, 1.0 / (MOORE_WEIGHT_SUM * 1.25)),
        }
    }
}

impl EnvironmentStep for MultiGasDiffusion {
    fn step(&self, cell: &CellContext<'_>, out: &mut EnvState) {
        out.copy_from(cell.env);
        for (i, neighbor) in cell.neighbors.iter().enumerate() {
            let weight = MOORE_WEIGHTS[i];
            for (gas, def) in cell.gases.iter() {
                let own = cell.env.gas(gas).value();
                let other = neighbor.gas(gas).value();
                let flux = self.alpha * def.relative_diffusivity * weight * (other - own);
                out.set_gas(gas, PositiveF64::new(out.gas(gas).value() + flux));
            }
        }
    }
}

struct PlumeSnapshot {
    tick: u64,
    total_co2: f64,
    total_ch4: f64,
    max_co2: f64,
    max_ch4: f64,
    co2_grid: Vec<Vec<f64>>,
    ch4_grid: Vec<Vec<f64>>,
}

struct MultiGasRecorder {
    capture_ticks: Vec<u64>,
    snapshots: Vec<PlumeSnapshot>,
}

impl Recorder for MultiGasRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        if !self.capture_ticks.contains(&tick) {
            return;
        }
        let w = world.width() as usize;
        let h = world.height() as usize;
        let mut co2_grid = vec![vec![0.0; w]; h];
        let mut ch4_grid = vec![vec![0.0; w]; h];
        let mut total_co2 = 0.0;
        let mut total_ch4 = 0.0;
        let mut max_co2 = 0.0_f64;
        let mut max_ch4 = 0.0_f64;

        for y in 0..h {
            for x in 0..w {
                let env = &world.cell(x as u32, y as u32).expect("in bounds").env;
                let co2 = env.gas(GasId::CO2).value();
                let ch4 = env.gas(GasId::CH4).value();
                co2_grid[y][x] = co2;
                ch4_grid[y][x] = ch4;
                total_co2 += co2;
                total_ch4 += ch4;
                max_co2 = max_co2.max(co2);
                max_ch4 = max_ch4.max(ch4);
            }
        }

        self.snapshots.push(PlumeSnapshot {
            tick,
            total_co2,
            total_ch4,
            max_co2,
            max_ch4,
            co2_grid,
            ch4_grid,
        });
    }
}

fn run_multigas_experiment() -> Vec<PlumeSnapshot> {
    let mut world = WorldBuilder::new(20, 14)
        .topology(Topology::Clamped)
        .diffusion(0.11)
        .temperature_and_light(288.0, 0.5)
        .init_env(|x, y, _, _, _, _, env| {
            // Left CO2 plume (heavy, 0.85x diffusivity)
            if (3..=4).contains(&x) && (6..=7).contains(&y) {
                env.set_gas(GasId::CO2, PositiveF64::new(100.0));
            }
            // Right CH4 plume (light, 1.25x diffusivity)
            if (15..=16).contains(&x) && (6..=7).contains(&y) {
                env.set_gas(GasId::CH4, PositiveF64::new(100.0));
            }
        })
        .build()
        .expect("valid multigas world");

    let shared = std::rc::Rc::new(std::cell::RefCell::new(MultiGasRecorder {
        capture_ticks: vec![0, 6, 20, 50],
        snapshots: Vec::new(),
    }));
    struct RcRec(std::rc::Rc<std::cell::RefCell<MultiGasRecorder>>);
    impl Recorder for RcRec {
        fn record(&mut self, tick: u64, world: &World) {
            self.0.borrow_mut().record(tick, world);
        }
    }

    shared.borrow_mut().record(0, &world);

    struct NoBehavior;
    impl PopulationBehavior for NoBehavior {
        fn update(&self, _species: SpeciesId, _cell: &CellContext<'_>) -> BehaviorDelta {
            BehaviorDelta { delta: 0.0 }
        }
    }

    let mut driver = TickDriver::new(
        Box::new(MultiGasDiffusion::new(0.11)),
        Box::new(NoBehavior),
        Box::new(OvercrowdingMigration),
        Box::new(RcRec(std::rc::Rc::clone(&shared))),
    );

    for t in 1..=50 {
        driver.tick(&mut world, t);
    }

    let mut guard = shared.borrow_mut();
    std::mem::take(&mut guard.snapshots)
}

// ---------------------------------------------------------------------------
// Experiment 2: Coupled competition + metabolic atmospheric feedback (GOE)
// ---------------------------------------------------------------------------

struct GoeEnvStep {
    alpha: f64,
}

impl EnvironmentStep for GoeEnvStep {
    fn step(&self, cell: &CellContext<'_>, out: &mut EnvState) {
        out.copy_from(cell.env);

        // 1. Multi-gas physical diffusion across Moore 8-ring.
        let alpha = self.alpha.clamp(0.0, 1.0 / (MOORE_WEIGHT_SUM * 1.25));
        for (i, neighbor) in cell.neighbors.iter().enumerate() {
            let weight = MOORE_WEIGHTS[i];
            for (gas, def) in cell.gases.iter() {
                let own = cell.env.gas(gas).value();
                let other = neighbor.gas(gas).value();
                let flux = alpha * def.relative_diffusivity * weight * (other - own);
                out.set_gas(gas, PositiveF64::new(out.gas(gas).value() + flux));
            }
        }

        // 2. Explicit Species -> Env metabolic fluxes.
        let mut o2_delta = 0.0;
        let mut co2_delta = 0.0;
        let mut ch4_delta = 0.0;
        for (sid, pop) in cell.populations {
            let Ok(sp) = cell.registry.get(*sid) else {
                continue;
            };
            let n = pop.amount.value();
            match sp.name.as_str() {
                "cyanobacteria" => {
                    let co2 = cell.env.gas(GasId::CO2).value();
                    let uptake = 0.004 * n * cell.env.light * (co2 / (1.0 + co2));
                    o2_delta += uptake * 1.4;
                    co2_delta -= uptake;
                }
                "methanogen" => {
                    let co2 = cell.env.gas(GasId::CO2).value();
                    let flux = 0.002 * n * (co2 / (1.0 + co2));
                    ch4_delta += flux;
                    co2_delta -= flux * 0.5;
                }
                "aerobe_generalist" => {
                    let o2 = cell.env.gas(GasId::O2).value();
                    let resp = 0.002 * n * (o2 / (0.5 + o2));
                    o2_delta -= resp;
                    co2_delta += resp;
                }
                _ => {}
            }
        }

        out.set_gas(
            GasId::O2,
            PositiveF64::new(out.gas(GasId::O2).value() + o2_delta),
        );
        out.set_gas(
            GasId::CO2,
            PositiveF64::new(out.gas(GasId::CO2).value() + co2_delta),
        );
        out.set_gas(
            GasId::CH4,
            PositiveF64::new(out.gas(GasId::CH4).value() + ch4_delta),
        );

        // 3. Ozone formation & UV shielding using pbma-core physics helpers.
        let o2 = out.gas(GasId::O2).value();
        let o3 = out.gas(GasId::O3).value();
        let do3 = ozone_net_delta(
            o2,
            o3,
            cell.insolation.toa_uv_wm2,
            cell.params.planet.magnetic_field_strength,
            0.25,
        );
        out.set_gas(GasId::O3, PositiveF64::new(o3 + do3));
        let uv_frac = surface_uv_fraction(out, cell.gases);
        out.uv = cell.insolation.toa_uv_wm2 * uv_frac;
    }
}

struct CompetitiveBehavior {
    o2_tol_trait: TraitId,
    o2_req_trait: TraitId,
    uv_sens_trait: TraitId,
}

impl PopulationBehavior for CompetitiveBehavior {
    fn update(&self, species: SpeciesId, cell: &CellContext<'_>) -> BehaviorDelta {
        let Some((_, pop)) = cell
            .populations
            .iter()
            .find(|(id, _)| id.raw == species.raw)
        else {
            return BehaviorDelta { delta: 0.0 };
        };
        let Ok(def) = cell.registry.get(species) else {
            return BehaviorDelta { delta: 0.0 };
        };

        let x = pop.amount.value();
        let total_pop: f64 = cell.populations.iter().map(|(_, p)| p.amount.value()).sum();
        let carrying_cap = 100.0;

        // Shared local carrying capacity -> direct inter-species competition.
        let space_factor = (1.0 - total_pop / carrying_cap).clamp(-0.5, 1.0);

        let t_opt = def.traits.optimal_temperature();
        let t_tol = def.traits.temperature_tolerance().max(1e-6);
        let z = (cell.env.temperature - t_opt) / t_tol;
        let f_temp = (-0.5 * z * z).exp();

        let o2 = cell.env.gas(GasId::O2).value();
        let o2_tol = def.traits.get(self.o2_tol_trait);
        let o2_req = def.traits.get(self.o2_req_trait);
        let uv_sens = def.traits.get(self.uv_sens_trait);

        // Oxygen toxicity (kills anaerobes as O2 rises past o2_tol)
        let o2_toxicity = if o2 > o2_tol {
            ((o2 - o2_tol) / o2_tol.max(0.05)).min(2.5) * 0.14
        } else {
            0.0
        };

        // Oxygen requirement (gates aerobes until atmospheric O2 is high enough)
        let o2_gate = if o2_req > 0.0 {
            (o2 / (o2 + o2_req)).clamp(0.0, 1.0)
        } else {
            1.0
        };

        // UV damage (mitigated once O3 shield builds up)
        let uv_norm = (cell.env.uv / 100.0).clamp(0.0, 2.0);
        let uv_mortality = uv_sens * uv_norm * 0.08;

        let growth = def.traits.growth_rate() * f_temp * o2_gate * space_factor;
        let baseline_mortality = 0.015;
        let delta = x * (growth - baseline_mortality - o2_toxicity - uv_mortality);
        BehaviorDelta { delta }
    }
}

struct GoeRow {
    tick: u64,
    methanogen: f64,
    cyanobacteria: f64,
    aerobe: f64,
    total_o2: f64,
    total_ch4: f64,
    total_co2: f64,
    mean_uv: f64,
}

struct GoeRecorder {
    rows: Vec<GoeRow>,
}

impl Recorder for GoeRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        let mut meth = 0.0;
        let mut cyano = 0.0;
        let mut aerobe = 0.0;
        let mut total_o2 = 0.0;
        let mut total_ch4 = 0.0;
        let mut total_co2 = 0.0;
        let mut sum_uv = 0.0;

        for cell in world.cells() {
            total_o2 += cell.env.gas(GasId::O2).value();
            total_ch4 += cell.env.gas(GasId::CH4).value();
            total_co2 += cell.env.gas(GasId::CO2).value();
            sum_uv += cell.env.uv;

            for (sid, pop) in &cell.populations {
                if let Ok(sp) = world.registry().get(*sid) {
                    match sp.name.as_str() {
                        "methanogen" => meth += pop.amount.value(),
                        "cyanobacteria" => cyano += pop.amount.value(),
                        "aerobe_generalist" => aerobe += pop.amount.value(),
                        _ => {}
                    }
                }
            }
        }

        let n_cells = world.cells().len().max(1) as f64;
        self.rows.push(GoeRow {
            tick,
            methanogen: meth,
            cyanobacteria: cyano,
            aerobe,
            total_o2,
            total_ch4,
            total_co2,
            mean_uv: sum_uv / n_cells,
        });
    }
}

fn run_goe_experiment() -> (Vec<GoeRow>, Vec<String>, [u32; 3]) {
    let mut o2_tol = TraitId(0);
    let mut o2_req = TraitId(0);
    let mut uv_sens = TraitId(0);

    let mut world = WorldBuilder::new(32, 16)
        .topology(Topology::Planetary)
        .diffusion(0.10)
        .day_length(0)
        .latitudinal_temperature(302.0, 265.0)
        .gas(GasId::N2, 78.0)
        .gas(GasId::CO2, 8.0)
        .gas(GasId::CH4, 1.5)
        .gas(GasId::O2, 0.0)
        .gas(GasId::O3, 0.0)
        .register_trait(
            TraitDef {
                key: "o2tol".into(),
                description: "O2 toxicity threshold".into(),
                default_value: 10.0,
            },
            Some(&mut o2_tol),
        )
        .register_trait(
            TraitDef {
                key: "o2req".into(),
                description: "Half-saturation O2 requirement".into(),
                default_value: 0.0,
            },
            Some(&mut o2_req),
        )
        .register_trait(
            TraitDef {
                key: "uvs".into(),
                description: "UV sensitivity".into(),
                default_value: 0.2,
            },
            Some(&mut uv_sens),
        )
        .seed_species(
            Species::new(
                "methanogen",
                SpeciesTraits::new(290.0, 14.0, 0.22, 32.0)
                    .with(o2_tol, 0.35)
                    .with(o2_req, 0.0)
                    .with(uv_sens, 0.05),
            ),
            |x, y, _, _| {
                if (6..=25).contains(&x) && (3..=12).contains(&y) {
                    18.0
                } else {
                    0.0
                }
            },
        )
        .seed_species(
            Species::new(
                "cyanobacteria",
                SpeciesTraits::new(300.0, 7.5, 0.22, 34.0)
                    .with(o2_tol, 50.0)
                    .with(o2_req, 0.0)
                    .with(uv_sens, 0.22),
            ),
            |x, y, _, _| {
                if (14..=17).contains(&x) && (6..=9).contains(&y) {
                    12.0
                } else {
                    0.0
                }
            },
        )
        .seed_species(
            Species::new(
                "aerobe_generalist",
                SpeciesTraits::new(277.0, 11.5, 0.42, 36.0)
                    .with(o2_tol, 80.0)
                    .with(o2_req, 0.25)
                    .with(uv_sens, 0.08),
            ),
            |x, y, _, _| {
                if (4..=27).contains(&x) && (1..=14).contains(&y) {
                    2.5
                } else {
                    0.0
                }
            },
        )
        .build()
        .expect("valid goe world");

    let shared = std::rc::Rc::new(std::cell::RefCell::new(GoeRecorder { rows: Vec::new() }));
    struct RcRec(std::rc::Rc<std::cell::RefCell<GoeRecorder>>);
    impl Recorder for RcRec {
        fn record(&mut self, tick: u64, world: &World) {
            self.0.borrow_mut().record(tick, world);
        }
    }

    shared.borrow_mut().record(0, &world);

    let mut driver = TickDriver::new(
        Box::new(GoeEnvStep { alpha: 0.10 }),
        Box::new(CompetitiveBehavior {
            o2_tol_trait: o2_tol,
            o2_req_trait: o2_req,
            uv_sens_trait: uv_sens,
        }),
        Box::new(OvercrowdingMigration),
        Box::new(RcRec(std::rc::Rc::clone(&shared))),
    );

    for t in 1..=180 {
        driver.tick(&mut world, t);
    }

    let mut map_rows = Vec::with_capacity(16);
    let mut meth_cells = 0u32;
    let mut cyano_cells = 0u32;
    let mut aerobe_cells = 0u32;
    for y in 0..16 {
        let mut line = String::with_capacity(32);
        for x in 0..32 {
            let cell = world.cell(x, y).expect("in bounds");
            let mut best = '.';
            let mut best_val = 2.0;
            for (sid, pop) in &cell.populations {
                let v = pop.amount.value();
                if v > best_val
                    && let Ok(sp) = world.registry().get(*sid)
                {
                    best_val = v;
                    best = match sp.name.as_str() {
                        "methanogen" => 'M',
                        "cyanobacteria" => 'C',
                        "aerobe_generalist" => 'A',
                        _ => '.',
                    };
                }
            }
            match best {
                'M' => meth_cells += 1,
                'C' => cyano_cells += 1,
                'A' => aerobe_cells += 1,
                _ => {}
            }
            line.push(best);
        }
        map_rows.push(line);
    }

    let mut guard = shared.borrow_mut();
    (
        std::mem::take(&mut guard.rows),
        map_rows,
        [meth_cells, cyano_cells, aerobe_cells],
    )
}

fn format_matrix(grid: &[Vec<f64>]) -> String {
    let rows: Vec<String> = grid
        .iter()
        .map(|row| {
            let vals: Vec<String> = row.iter().map(|v| format!("{v:.3}")).collect();
            format!("[{}]", vals.join(", "))
        })
        .collect();
    format!("[\n      {}\n    ]", rows.join(",\n      "))
}

fn main() {
    let plumes = run_multigas_experiment();
    let (goe_rows, goe_map, [meth_cells, cyano_cells, aerobe_cells]) = run_goe_experiment();

    println!("=== MULTI-GAS DIFFUSION SUMMARY ===");
    for s in &plumes {
        println!(
            "tick={:2} CO2_sum={:.4} (max={:6.2})  CH4_sum={:.4} (max={:6.2})",
            s.tick, s.total_co2, s.max_co2, s.total_ch4, s.max_ch4
        );
    }

    println!("\n=== GOE COMPETITION & FEEDBACK SUMMARY ===");
    println!("tick,methanogen,cyanobacteria,aerobe,total_o2,total_ch4,total_co2,mean_uv");
    for r in &goe_rows {
        if r.tick % 10 == 0 {
            println!(
                "{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.2}",
                r.tick,
                r.methanogen,
                r.cyanobacteria,
                r.aerobe,
                r.total_o2,
                r.total_ch4,
                r.total_co2,
                r.mean_uv
            );
        }
    }

    // Emit JSON for Typst (`presentations/data/midterm_eval.json`).
    let plume_json: Vec<String> = plumes
        .iter()
        .map(|s| {
            format!(
                "  {{\n    \"tick\": {},\n    \"total_co2\": {:.6},\n    \"total_ch4\": {:.6},\n    \"max_co2\": {:.3},\n    \"max_ch4\": {:.3},\n    \"co2\": {},\n    \"ch4\": {}\n  }}",
                s.tick,
                s.total_co2,
                s.total_ch4,
                s.max_co2,
                s.max_ch4,
                format_matrix(&s.co2_grid),
                format_matrix(&s.ch4_grid),
            )
        })
        .collect();

    let goe_series_json: Vec<String> = goe_rows
        .iter()
        .filter(|r| r.tick % 5 == 0)
        .map(|r| {
            format!(
                "    {{\"tick\": {}, \"methanogen\": {:.2}, \"cyanobacteria\": {:.2}, \"aerobe\": {:.2}, \"o2\": {:.2}, \"ch4\": {:.2}, \"co2\": {:.2}, \"mean_uv\": {:.3}}}",
                r.tick,
                r.methanogen,
                r.cyanobacteria,
                r.aerobe,
                r.total_o2,
                r.total_ch4,
                r.total_co2,
                r.mean_uv,
            )
        })
        .collect();

    let goe_map_json: Vec<String> = goe_map.iter().map(|s| format!("    \"{s}\"")).collect();
    let final_tick = goe_rows.last().map_or(0, |r| r.tick);

    let json = format!(
        "{{\n  \"scaling_1m\": [\n    {{\"threads\": \"1T\", \"ms\": 285.5, \"speedup\": \"1.0×\"}},\n    {{\"threads\": \"2T\", \"ms\": 156.5, \"speedup\": \"1.8×\"}},\n    {{\"threads\": \"4T\", \"ms\": 108.9, \"speedup\": \"2.6×\"}},\n    {{\"threads\": \"8T\", \"ms\": 94.0, \"speedup\": \"3.0×\"}},\n    {{\"threads\": \"12T\", \"ms\": 75.3, \"speedup\": \"3.8×\"}}\n  ],\n  \"multigas_plumes\": [\n{}\n  ],\n  \"goe_meta\": {{\n    \"final_tick\": {},\n    \"methanogen_cells\": {},\n    \"cyanobacteria_cells\": {},\n    \"aerobe_cells\": {}\n  }},\n  \"goe_series\": [\n{}\n  ],\n  \"goe_map\": [\n{}\n  ]\n}}\n",
        plume_json.join(",\n"),
        final_tick,
        meth_cells,
        cyano_cells,
        aerobe_cells,
        goe_series_json.join(",\n"),
        goe_map_json.join(",\n"),
    );

    let out_path = Path::new("presentations/data/midterm_eval.json");
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).expect("create presentations/data");
    }
    fs::write(out_path, json).expect("write midterm_eval.json");
    println!("\nWrote {}", out_path.display());
}
