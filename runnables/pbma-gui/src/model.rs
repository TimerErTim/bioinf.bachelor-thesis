//! Pure replay state, layer extraction, color mapping, and telemetry series
//! derived solely from `pbma-core` CBOR traces.

use std::collections::BTreeMap;

use eframe::egui::Color32;
use pbma_core::{CellSnapshot, TickSnapshot, Trace};

/// Selectable visualization layer for the 2D grid canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridLayer {
    /// Dominant species colored categorically, shaded by local population.
    DominantSpecies,
    /// Sum of all species populations in each cell.
    TotalPopulation,
    /// Population of one named species.
    Species(String),
    /// Cell temperature in kelvin.
    Temperature,
    /// Normalized light intensity in `[0, 1]`.
    Light,
    /// Surface UV flux.
    Uv,
    /// Concentration of one gas by index into `TraceHeader::gas_symbols`.
    Gas(usize),
}

/// Precomputed per-tick scalar series for timeline telemetry charts.
#[derive(Debug, Clone, Default)]
pub struct TraceTelemetry {
    /// Simulation tick numbers.
    pub ticks: Vec<f64>,
    /// Global total population per tick.
    pub total_population: Vec<f64>,
    /// Mean local species richness ($\alpha$) across occupied cells.
    pub alpha_diversity: Vec<f64>,
    /// Global species richness ($\gamma$).
    pub gamma_diversity: Vec<f64>,
    /// Whittaker differentiation ($\beta = \gamma / \alpha$).
    pub beta_diversity: Vec<f64>,
    /// Mean world temperature in kelvin.
    pub mean_temperature: Vec<f64>,
    /// Per-species population series keyed by species name.
    pub species_series: BTreeMap<String, Vec<f64>>,
    /// Per-gas total mass series keyed by gas symbol.
    pub gas_series: BTreeMap<String, Vec<f64>>,
}

impl TraceTelemetry {
    /// Precomputes timeline series across all ticks in `trace`.
    #[must_use]
    pub fn from_trace(trace: &Trace) -> Self {
        let n = trace.ticks.len();
        let mut out = Self {
            ticks: Vec::with_capacity(n),
            total_population: Vec::with_capacity(n),
            alpha_diversity: Vec::with_capacity(n),
            gamma_diversity: Vec::with_capacity(n),
            beta_diversity: Vec::with_capacity(n),
            mean_temperature: Vec::with_capacity(n),
            species_series: BTreeMap::new(),
            gas_series: BTreeMap::new(),
        };

        for sym in &trace.header.gas_symbols {
            out.gas_series.insert(sym.clone(), vec![0.0; n]);
        }

        // Collect all species names that appear anywhere in the trace so series align cleanly.
        for snap in &trace.ticks {
            for sp in &snap.species {
                out.species_series
                    .entry(sp.name.clone())
                    .or_insert_with(|| vec![0.0; n]);
            }
        }

        for (ti, snap) in trace.ticks.iter().enumerate() {
            out.ticks.push(snap.tick as f64);
            out.total_population.push(snap.total_population());
            let (alpha, gamma, beta) = snap.diversity_metrics();
            out.alpha_diversity.push(alpha);
            out.gamma_diversity.push(gamma as f64);
            out.beta_diversity.push(beta);
            let (mean_t, _, _) = snap.temperature_stats();
            out.mean_temperature.push(mean_t);

            let sp_totals = snap.species_totals();
            for (si, sp) in snap.species.iter().enumerate() {
                if let Some(series) = out.species_series.get_mut(&sp.name) {
                    series[ti] += sp_totals[si];
                }
            }

            for (gi, sym) in trace.header.gas_symbols.iter().enumerate() {
                if let Some(series) = out.gas_series.get_mut(sym) {
                    series[ti] = snap.total_gas(gi);
                }
            }
        }

        out
    }
}

/// Deterministic palette color for a species index or id.
#[must_use]
pub fn species_color(seed: u64) -> Color32 {
    const PALETTE: &[(u8, u8, u8)] = &[
        (46, 204, 113),  // emerald
        (52, 152, 219),  // sky blue
        (231, 76, 60),   // coral red
        (241, 196, 15),  // amber
        (155, 89, 182),  // violet
        (26, 188, 156),  // teal
        (230, 126, 34),  // orange
        (236, 112, 162), // rose
    ];
    let (r, g, b) = PALETTE[(seed as usize) % PALETTE.len()];
    Color32::from_rgb(r, g, b)
}

/// Computes `(min, max)` scalar bounds across `snap` for a scalar `layer`.
#[must_use]
pub fn layer_bounds(snap: &TickSnapshot, layer: &GridLayer) -> (f64, f64) {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for cell in &snap.cells {
        let v = cell_scalar(snap, cell, layer);
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        return (0.0, 1.0);
    }
    if (max_v - min_v).abs() < 1e-12 {
        (min_v, min_v + 1.0)
    } else {
        (min_v, max_v)
    }
}

/// Evaluates the scalar value of a single cell under `layer`.
#[must_use]
pub fn cell_scalar(snap: &TickSnapshot, cell: &CellSnapshot, layer: &GridLayer) -> f64 {
    match layer {
        GridLayer::DominantSpecies | GridLayer::TotalPopulation => cell
            .populations
            .iter()
            .map(|(_, amt)| f64::from(*amt))
            .sum(),
        GridLayer::Species(name) => cell
            .populations
            .iter()
            .filter_map(|(idx, amt)| {
                snap.species
                    .get(*idx as usize)
                    .filter(|sp| sp.name == *name)
                    .map(|_| f64::from(*amt))
            })
            .sum(),
        GridLayer::Temperature => f64::from(cell.temperature),
        GridLayer::Light => f64::from(cell.light),
        GridLayer::Uv => f64::from(cell.uv),
        GridLayer::Gas(idx) => cell.gases.get(*idx).copied().map_or(0.0, f64::from),
    }
}

/// Maps a cell to an RGBA fill color for `layer` given precomputed `(min_v, max_v)`.
#[must_use]
pub fn cell_color(
    snap: &TickSnapshot,
    cell: &CellSnapshot,
    layer: &GridLayer,
    min_v: f64,
    max_v: f64,
) -> Color32 {
    match layer {
        GridLayer::DominantSpecies => {
            let mut best: Option<(u32, f32)> = None;
            let mut sum = 0.0_f64;
            for &(idx, amt) in &cell.populations {
                sum += f64::from(amt);
                if best.is_none_or(|(_, b_amt)| amt > b_amt) {
                    best = Some((idx, amt));
                }
            }
            let Some((idx, _)) = best else {
                return Color32::from_rgb(24, 27, 34);
            };
            let base = species_color(u64::from(idx));
            let t = ((sum - min_v) / (max_v - min_v)).clamp(0.15, 1.0) as f32;
            Color32::from_rgb(
                (f32::from(base.r()) * t) as u8,
                (f32::from(base.g()) * t) as u8,
                (f32::from(base.b()) * t) as u8,
            )
        }
        GridLayer::Temperature => {
            let v = cell_scalar(snap, cell, layer);
            let t = ((v - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
            thermal_ramp(t)
        }
        _ => {
            let v = cell_scalar(snap, cell, layer);
            let t = ((v - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
            viridis_like(t)
        }
    }
}

fn thermal_ramp(t: f64) -> Color32 {
    let t = t.clamp(0.0, 1.0) as f32;
    let r = (35.0 + 215.0 * t.powf(0.85)) as u8;
    let g = (90.0 + 130.0 * (1.0 - (2.0 * t - 1.0).abs())) as u8;
    let b = (230.0 - 190.0 * t) as u8;
    Color32::from_rgb(r, g, b)
}

fn viridis_like(t: f64) -> Color32 {
    let t = t.clamp(0.0, 1.0) as f32;
    let r = (24.0 + 220.0 * t.powf(1.6)) as u8;
    let g = (28.0 + 200.0 * t.powf(0.85)) as u8;
    let b = (68.0 + 120.0 * (1.0 - t) * t.sqrt() * 2.0) as u8;
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbma_core::model::{GasId, Species, SpeciesTraits};
    use pbma_core::ports::Recorder;
    use pbma_core::{CborTraceRecorder, WorldBuilder, read_trace_cbor};

    #[test]
    fn telemetry_extracts_aligned_series_from_cbor_trace() {
        let world = WorldBuilder::new(2, 2)
            .gas(GasId::O2, 12.0)
            .seed_species_at(Species::new("alpha", SpeciesTraits::default()), 0, 0, 10.0)
            .seed_species_at(Species::new("beta", SpeciesTraits::default()), 1, 1, 20.0)
            .build()
            .unwrap();

        let mut rec = CborTraceRecorder::new(Vec::new());
        rec.record(0, &world);
        rec.record(1, &world);
        let bytes = rec.finish().unwrap();

        let trace = read_trace_cbor(bytes.as_slice()).unwrap();
        let telemetry = TraceTelemetry::from_trace(&trace);
        assert_eq!(telemetry.ticks, vec![0.0, 1.0]);
        assert_eq!(telemetry.gamma_diversity, vec![2.0, 2.0]);
        assert!((telemetry.alpha_diversity[0] - 1.0).abs() < 1e-12);
        assert!((telemetry.beta_diversity[0] - 2.0).abs() < 1e-12);
        assert!((telemetry.species_series["alpha"][0] - 10.0).abs() < 1e-5);
        assert!((telemetry.species_series["beta"][1] - 20.0).abs() < 1e-5);
        assert!((telemetry.gas_series["O2"][0] - 48.0).abs() < 1e-4);

        let snap = &trace.ticks[0];
        let (min_v, max_v) = layer_bounds(snap, &GridLayer::TotalPopulation);
        assert_eq!(min_v, 0.0);
        assert!((max_v - 20.0).abs() < 1e-5);
    }
}
