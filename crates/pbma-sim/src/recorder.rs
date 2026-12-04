//! In-memory and ecological insight metrics recorders.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufWriter, Write as _};
use std::sync::{Arc, Mutex};

use pbma_core::World;
use pbma_core::ports::Recorder;
use serde::{Deserialize, Serialize};

/// Recorder collecting `(tick, metric, value)` rows for later export.
#[derive(Debug, Default)]
pub struct VecRecorder {
    rows: Vec<(u64, String, f64)>,
}

impl VecRecorder {
    /// Appends one custom metric row.
    pub fn push(&mut self, tick: u64, metric: &str, value: f64) {
        self.rows.push((tick, metric.to_owned(), value));
    }

    /// Drains all recorded rows in insertion order.
    pub fn drain(&mut self) -> std::vec::Drain<'_, (u64, String, f64)> {
        self.rows.drain(..)
    }

    /// Borrowed view of all recorded rows in insertion order.
    #[must_use]
    pub fn snapshot(&self) -> &[(u64, String, f64)] {
        &self.rows
    }
}

impl Recorder for VecRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        let total_gas: f64 = world.cells().iter().map(|c| c.env.total_gas_mass()).sum();
        let total_population: f64 = world
            .cells()
            .iter()
            .flat_map(|c| c.populations.iter())
            .map(|(_, p)| p.amount.value())
            .sum();
        self.push(tick, "total_gas", total_gas);
        self.push(tick, "total_population", total_population);
    }
}

/// Comprehensive per-tick ecological, evolutionary, and atmospheric insight
/// metrics for thesis analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EcologicalTickMetrics {
    /// Simulation tick index.
    pub tick: u64,
    /// Total population summed across all species and cells.
    pub total_population: f64,
    /// Total atmospheric gas mass across all cells.
    pub total_gas_mass: f64,
    /// Total organic detritus pool across all cells.
    pub total_organic_matter: f64,
    /// Global species richness ($\gamma$-diversity: live species with total pop > 0).
    pub gamma_diversity: usize,
    /// Total phylogenetic lineages recorded so far (live + extinct).
    pub total_lineages: usize,
    /// Mean local species richness ($\alpha$-diversity) across occupied cells.
    pub alpha_diversity_occupied: f64,
    /// Mean local species richness across all cells (including empty cells).
    pub alpha_diversity_world: f64,
    /// Whittaker differentiation $\beta = \gamma / \alpha_{\text{occupied}}$.
    pub beta_diversity: f64,
    /// Global Shannon diversity index $H' = -\sum p_i \ln p_i$.
    pub shannon_diversity: f64,
    /// Global Gini-Simpson diversity index $1 - \sum p_i^2$.
    pub simpson_diversity: f64,
    /// Number of cells containing at least one living population.
    pub occupied_cells: usize,
    /// Total grid cell count (`width * height`).
    pub total_cells: usize,
    /// Fraction of cells occupied (`occupied_cells / total_cells`).
    pub occupancy_fraction: f64,
    /// Mean cell temperature in kelvin.
    pub mean_temperature_k: f64,
    /// Minimum cell temperature in kelvin.
    pub min_temperature_k: f64,
    /// Maximum cell temperature in kelvin.
    pub max_temperature_k: f64,
    /// Mean normalized light across cells.
    pub mean_light: f64,
    /// Mean surface UV irradiance ($\mathrm{W\,m^{-2}}$) across cells.
    pub mean_uv: f64,
    /// Mean atmospheric pressure ($\mathrm{Pa}$) across cells.
    pub mean_pressure_pa: f64,
    /// Mean wind speed ($\mathrm{m\,s^{-1}}$) across cells.
    pub mean_wind_speed_ms: f64,
    /// Per-species global population totals sorted deterministically by name.
    pub species_populations: Vec<(String, f64)>,
    /// Per-gas global totals in canonical [`GasKey`](pbma_core::GasKey) order.
    pub gas_totals: Vec<(String, f64)>,
}

const CSV_HEADER: &str = "tick,total_population,total_gas_mass,total_organic_matter,gamma_diversity,total_lineages,alpha_diversity_occupied,alpha_diversity_world,beta_diversity,shannon_diversity,simpson_diversity,occupied_cells,total_cells,occupancy_fraction,mean_temperature_k,min_temperature_k,max_temperature_k,mean_light,mean_uv,mean_pressure_pa,mean_wind_speed_ms\n";

fn write_csv_row(out: &mut impl std::fmt::Write, r: &EcologicalTickMetrics) {
    let _ = writeln!(
        out,
        "{},{:.6},{:.6},{:.6},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{:.6},{:.4},{:.4},{:.4},{:.6},{:.6},{:.2},{:.4}",
        r.tick,
        r.total_population,
        r.total_gas_mass,
        r.total_organic_matter,
        r.gamma_diversity,
        r.total_lineages,
        r.alpha_diversity_occupied,
        r.alpha_diversity_world,
        r.beta_diversity,
        r.shannon_diversity,
        r.simpson_diversity,
        r.occupied_cells,
        r.total_cells,
        r.occupancy_fraction,
        r.mean_temperature_k,
        r.min_temperature_k,
        r.max_temperature_k,
        r.mean_light,
        r.mean_uv,
        r.mean_pressure_pa,
        r.mean_wind_speed_ms,
    );
}

/// [`Recorder`] capturing [`EcologicalTickMetrics`] every tick for thesis evaluation.
///
/// Supports either in-memory collection ([`Self::new`]) or $O(1)$-RAM streaming
/// CSV emission ([`Self::with_csv_writer`]).
#[derive(Debug, Clone)]
pub struct EcologicalMetricsRecorder {
    rows: Vec<EcologicalTickMetrics>,
    csv_writer: Option<Arc<Mutex<BufWriter<File>>>>,
    store_rows: bool,
    scratch_line: String,
    last_io_error: Option<String>,
}

impl Default for EcologicalMetricsRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl EcologicalMetricsRecorder {
    /// Creates an empty in-memory insight metrics recorder.
    #[must_use]
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            csv_writer: None,
            store_rows: true,
            scratch_line: String::new(),
            last_io_error: None,
        }
    }

    /// Creates a streaming CSV recorder operating in $O(1)$ memory over long
    /// horizons (`5,000`--`100,000` ticks) without retaining per-tick rows in RAM.
    ///
    /// # Errors
    /// Returns [`io::Error`] if writing the CSV header fails.
    pub fn with_csv_writer(file: File) -> io::Result<Self> {
        let mut writer = BufWriter::new(file);
        writer.write_all(CSV_HEADER.as_bytes())?;
        Ok(Self {
            rows: Vec::new(),
            csv_writer: Some(Arc::new(Mutex::new(writer))),
            store_rows: false,
            scratch_line: String::with_capacity(256),
            last_io_error: None,
        })
    }

    /// Flushes any buffered streaming CSV output and reports any write error.
    ///
    /// # Errors
    /// Returns [`io::Error`] if writing or flushing the CSV stream failed.
    pub fn flush_csv(&mut self) -> io::Result<()> {
        if let Some(err) = &self.last_io_error {
            return Err(io::Error::other(err.clone()));
        }
        if let Some(writer) = &self.csv_writer {
            let mut guard = writer
                .lock()
                .map_err(|_| io::Error::other("csv writer mutex poisoned"))?;
            guard.flush()?;
        }
        Ok(())
    }

    /// Returns all recorded per-tick metrics (empty in streaming-only mode).
    #[must_use]
    pub fn rows(&self) -> &[EcologicalTickMetrics] {
        &self.rows
    }

    /// Consumes the recorder and returns the collected rows.
    #[must_use]
    pub fn into_rows(self) -> Vec<EcologicalTickMetrics> {
        self.rows
    }

    /// Formats scalar summary columns as CSV.
    #[must_use]
    pub fn to_csv(&self) -> String {
        let mut out = String::from(CSV_HEADER);
        for r in &self.rows {
            write_csv_row(&mut out, r);
        }
        out
    }

    /// Serializes all recorded rows as pretty JSON.
    ///
    /// # Errors
    /// Returns [`serde_json::Error`] if serialization fails.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.rows)
    }
}

impl Recorder for EcologicalMetricsRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        let total_cells = world.cells().len();
        let gas_count = world.gases().len();
        let mut gas_sums = vec![0.0_f64; gas_count];
        let mut total_gas_mass = 0.0_f64;
        let mut total_organic_matter = 0.0_f64;

        let mut temp_sum = 0.0_f64;
        let mut min_t = f64::INFINITY;
        let mut max_t = f64::NEG_INFINITY;
        let mut light_sum = 0.0_f64;
        let mut uv_sum = 0.0_f64;
        let mut pressure_sum = 0.0_f64;
        let mut wind_sum = 0.0_f64;

        let mut species_totals: BTreeMap<String, f64> = BTreeMap::new();
        let mut occupied_cells = 0usize;
        let mut richness_sum = 0usize;
        let mut total_population = 0.0_f64;

        for cell in world.cells() {
            total_gas_mass += cell.env.total_gas_mass();
            total_organic_matter += cell.env.organic_matter.value();
            for (idx, gkey) in world.gases().keys().enumerate() {
                gas_sums[idx] += cell.env.gas(gkey).value();
            }

            let t = cell.env.temperature_k;
            temp_sum += t;
            min_t = min_t.min(t);
            max_t = max_t.max(t);
            light_sum += cell.env.light;
            uv_sum += cell.env.uv.surface_uv_wm2;
            pressure_sum += cell.env.pressure.total_pa;
            wind_sum += cell.env.wind.speed_ms();

            let mut local_species = 0usize;
            for (sid, pop) in &cell.populations {
                let amt = pop.amount.value();
                if amt > 0.0
                    && let Ok(sp) = world.registry().get(*sid)
                {
                    local_species += 1;
                    total_population += amt;
                    *species_totals.entry(sp.name.clone()).or_insert(0.0) += amt;
                }
            }
            if local_species > 0 {
                occupied_cells += 1;
                richness_sum += local_species;
            }
        }

        let gamma_diversity = species_totals.values().filter(|&&v| v > 0.0).count();
        let alpha_diversity_occupied = if occupied_cells > 0 {
            richness_sum as f64 / occupied_cells as f64
        } else {
            0.0
        };
        let alpha_diversity_world = if total_cells > 0 {
            richness_sum as f64 / total_cells as f64
        } else {
            0.0
        };
        let beta_diversity = if alpha_diversity_occupied > 0.0 {
            gamma_diversity as f64 / alpha_diversity_occupied
        } else {
            0.0
        };

        let mut shannon_diversity = 0.0_f64;
        let mut simpson_sum_sq = 0.0_f64;
        if total_population > 0.0 {
            for &amt in species_totals.values() {
                if amt > 0.0 {
                    let p = amt / total_population;
                    shannon_diversity -= p * p.ln();
                    simpson_sum_sq += p * p;
                }
            }
        }
        let simpson_diversity = if total_population > 0.0 {
            1.0 - simpson_sum_sq
        } else {
            0.0
        };

        let denom = total_cells.max(1) as f64;
        let gas_totals = world
            .gases()
            .iter()
            .enumerate()
            .map(|(i, (_, def))| (def.symbol.clone(), gas_sums[i]))
            .collect();

        let row = EcologicalTickMetrics {
            tick,
            total_population,
            total_gas_mass,
            total_organic_matter,
            gamma_diversity,
            total_lineages: world.phylogeny().len(),
            alpha_diversity_occupied,
            alpha_diversity_world,
            beta_diversity,
            shannon_diversity,
            simpson_diversity,
            occupied_cells,
            total_cells,
            occupancy_fraction: if total_cells > 0 {
                occupied_cells as f64 / total_cells as f64
            } else {
                0.0
            },
            mean_temperature_k: temp_sum / denom,
            min_temperature_k: if total_cells > 0 { min_t } else { 0.0 },
            max_temperature_k: if total_cells > 0 { max_t } else { 0.0 },
            mean_light: light_sum / denom,
            mean_uv: uv_sum / denom,
            mean_pressure_pa: pressure_sum / denom,
            mean_wind_speed_ms: wind_sum / denom,
            species_populations: species_totals.into_iter().collect(),
            gas_totals,
        };

        if let Some(writer) = &self.csv_writer
            && self.last_io_error.is_none()
        {
            self.scratch_line.clear();
            write_csv_row(&mut self.scratch_line, &row);
            match writer.lock() {
                Ok(mut guard) => {
                    if let Err(err) = guard.write_all(self.scratch_line.as_bytes()) {
                        self.last_io_error = Some(err.to_string());
                    }
                }
                Err(_) => {
                    self.last_io_error = Some("csv writer mutex poisoned".to_owned());
                }
            }
        }
        if self.store_rows {
            self.rows.push(row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbma_core::WorldBuilder;
    use pbma_core::model::{GasKey, Species, TraitVector};

    #[test]
    fn records_and_drains() {
        let mut r = VecRecorder::default();
        r.push(0, "total_gas", 10.0);
        r.push(1, "total_gas", 9.0);
        let drained: Vec<_> = r.drain().collect();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].0, 0);
        assert!(r.drain().next().is_none());
    }

    #[test]
    fn ecological_metrics_computes_alpha_beta_gamma_and_evenness() {
        let world = WorldBuilder::new(2, 2)
            .gas(GasKey::O2, 10.0)
            .seed_species_at(Species::new("sp_a", TraitVector::default()), 0, 0, 20.0)
            .seed_species_at(Species::new("sp_b", TraitVector::default()), 1, 0, 20.0)
            .build()
            .unwrap();

        let mut rec = EcologicalMetricsRecorder::new();
        rec.record(0, &world);
        assert_eq!(rec.rows().len(), 1);
        let row = &rec.rows()[0];
        assert_eq!(row.gamma_diversity, 2);
        assert_eq!(row.total_lineages, 2);
        assert!((row.alpha_diversity_occupied - 1.0).abs() < 1e-12);
        assert!((row.beta_diversity - 2.0).abs() < 1e-12);
        assert_eq!(row.occupied_cells, 2);
        assert!((row.occupancy_fraction - 0.5).abs() < 1e-12);
        assert!((row.shannon_diversity - 2.0_f64.ln()).abs() < 1e-12);
        assert!((row.simpson_diversity - 0.5).abs() < 1e-12);
        assert!((row.total_population - 40.0).abs() < 1e-12);
        assert!(rec.to_csv().contains("gamma_diversity"));
    }
}
