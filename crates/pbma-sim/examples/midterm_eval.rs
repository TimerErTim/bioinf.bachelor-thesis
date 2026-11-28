//! Midterm evaluation & visualization data generator.
//!
//! Runs two deterministic experiments using the existing `pbma-core` and
//! `pbma-sim` building blocks and prints Typst-ready summary arrays:
//! 1. 16x16 localized O2 plume under `DiffusionStep` (ticks 0, 4, 15, 40)
//!    to visualize cellular-automaton gas exchange and mass conservation.
//! 2. 32x16 planetary grid with latitudinal temperature gradient (260K..305K),
//!    `FormulaBehavior`, and `OvercrowdingMigration` for warm- vs. cold-adapted
//!    species, recording total population and occupied cell counts over 80 ticks.

use pbma_core::grid::coords::Topology;
use pbma_core::model::{GasId, PositiveF64, Species, SpeciesTraits};
use pbma_core::ports::Recorder;
use pbma_core::{TickDriver, World, WorldBuilder};
use pbma_sim::{DiffusionStep, FormulaBehavior, OvercrowdingMigration};

struct PlumeRecorder {
    capture_ticks: Vec<u64>,
    snapshots: Vec<(u64, f64, Vec<Vec<f64>>)>,
}

impl Recorder for PlumeRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        if !self.capture_ticks.contains(&tick) {
            return;
        }
        let w = world.width();
        let h = world.height();
        let mut grid = vec![vec![0.0; w as usize]; h as usize];
        let mut total_o2 = 0.0;
        for y in 0..h {
            for x in 0..w {
                let o2 = world
                    .cell(x, y)
                    .expect("in bounds")
                    .env
                    .gas(GasId::O2)
                    .value();
                grid[y as usize][x as usize] = o2;
                total_o2 += o2;
            }
        }
        self.snapshots.push((tick, total_o2, grid));
    }
}

struct NicheRecorder {
    rows: Vec<(u64, f64, f64, usize, usize)>,
}

impl Recorder for NicheRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        let mut warm_pop = 0.0;
        let mut cold_pop = 0.0;
        let mut warm_cells = 0usize;
        let mut cold_cells = 0usize;

        let mut warm_id = None;
        let mut cold_id = None;
        for (id, sp) in world.registry().iter() {
            if sp.name == "warm_specialist" {
                warm_id = Some(id.raw);
            } else if sp.name == "cold_specialist" {
                cold_id = Some(id.raw);
            }
        }

        for cell in world.cells() {
            for (sid, pop) in &cell.populations {
                let v = pop.amount.value();
                if Some(sid.raw) == warm_id {
                    warm_pop += v;
                    if v >= 1.0 {
                        warm_cells += 1;
                    }
                } else if Some(sid.raw) == cold_id {
                    cold_pop += v;
                    if v >= 1.0 {
                        cold_cells += 1;
                    }
                }
            }
        }
        self.rows
            .push((tick, warm_pop, cold_pop, warm_cells, cold_cells));
    }
}

fn run_gas_plume_experiment() {
    let mut world = WorldBuilder::new(16, 16)
        .topology(Topology::Clamped)
        .diffusion(0.14)
        .temperature_and_light(288.0, 0.5)
        .init_env(|x, y, _, _, _, _, env| {
            if (7..=8).contains(&x) && (7..=8).contains(&y) {
                env.set_gas(GasId::O2, PositiveF64::new(100.0));
            }
        })
        .build()
        .expect("valid plume world");

    let shared = std::rc::Rc::new(std::cell::RefCell::new(PlumeRecorder {
        capture_ticks: vec![0, 4, 15, 40],
        snapshots: Vec::new(),
    }));
    struct RcRec(std::rc::Rc<std::cell::RefCell<PlumeRecorder>>);
    impl Recorder for RcRec {
        fn record(&mut self, tick: u64, world: &World) {
            self.0.borrow_mut().record(tick, world);
        }
    }

    // Record tick 0 initial state before stepping.
    shared.borrow_mut().record(0, &world);

    let mut driver = TickDriver::new(
        Box::new(DiffusionStep::new(0.14)),
        Box::new(FormulaBehavior),
        Box::new(OvercrowdingMigration),
        Box::new(RcRec(std::rc::Rc::clone(&shared))),
    );

    for t in 1..=40 {
        driver.tick(&mut world, t);
    }

    println!("=== EXPERIMENT 1: 16x16 O2 DIFFUSION PLUME ===");
    for (tick, total, grid) in &shared.borrow().snapshots {
        let max_val = grid
            .iter()
            .flat_map(|r| r.iter())
            .copied()
            .fold(0.0_f64, f64::max);
        println!("tick={tick} total_o2={total:.6} max_cell={max_val:.2}");
        for row in grid {
            let line: Vec<String> = row.iter().map(|v| format!("{v:5.2}")).collect();
            println!("  ({})", line.join(", "));
        }
    }
}

fn run_niche_experiment() {
    let mut world = WorldBuilder::new(32, 16)
        .topology(Topology::Planetary)
        .diffusion(0.14)
        .latitudinal_temperature(305.0, 260.0)
        .seed_species_at(
            Species::new(
                "warm_specialist",
                SpeciesTraits::new(302.0, 7.0, 0.35, 30.0),
            ),
            16,
            8,
            25.0,
        )
        .seed_species_at(
            Species::new(
                "cold_specialist",
                SpeciesTraits::new(264.0, 7.0, 0.35, 30.0),
            ),
            16,
            1,
            25.0,
        )
        .build()
        .expect("valid niche world");

    let shared = std::rc::Rc::new(std::cell::RefCell::new(NicheRecorder { rows: Vec::new() }));
    struct RcRec(std::rc::Rc<std::cell::RefCell<NicheRecorder>>);
    impl Recorder for RcRec {
        fn record(&mut self, tick: u64, world: &World) {
            self.0.borrow_mut().record(tick, world);
        }
    }

    shared.borrow_mut().record(0, &world);

    let mut driver = TickDriver::new(
        Box::new(DiffusionStep::new(0.14)),
        Box::new(FormulaBehavior),
        Box::new(OvercrowdingMigration),
        Box::new(RcRec(std::rc::Rc::clone(&shared))),
    );

    for t in 1..=80 {
        driver.tick(&mut world, t);
    }

    println!("=== EXPERIMENT 2: 32x16 PLANETARY THERMAL NICHES (FormulaBehavior + Migration) ===");
    println!("tick,warm_pop,cold_pop,warm_cells,cold_cells");
    for (t, wp, cp, wc, cc) in &shared.borrow().rows {
        if t % 5 == 0 || *t == 80 {
            println!("{t},{wp:.1},{cp:.1},{wc},{cc}");
        }
    }

    // Print final spatial occupancy string matrix for Typst heatmap rendering:
    // 0 = empty, 1 = warm_specialist, 2 = cold_specialist (with actual counts)
    println!("=== FINAL 32x16 SPATIAL NICHE OCCUPANCY AT TICK 80 ===");
    for y in 0..16 {
        let mut row = String::new();
        for x in 0..32 {
            let cell = world.cell(x, y).expect("in bounds");
            let mut w = 0.0;
            let mut c = 0.0;
            for (sid, pop) in &cell.populations {
                let name = &world.registry().get(*sid).expect("live").name;
                if name == "warm_specialist" {
                    w = pop.amount.value();
                } else if name == "cold_specialist" {
                    c = pop.amount.value();
                }
            }
            let ch = if w > 5.0 && w >= c {
                'W'
            } else if c > 5.0 && c > w {
                'C'
            } else {
                '.'
            };
            row.push(ch);
        }
        let temp = world.cell(0, y).expect("in bounds").env.temperature;
        println!("y={y:02} ({temp:5.1}K): \"{row}\"");
    }
}

fn main() {
    run_gas_plume_experiment();
    println!();
    run_niche_experiment();
}
