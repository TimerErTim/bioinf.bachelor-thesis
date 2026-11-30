//! Normalized, compact CBOR snapshot trace format and streaming recorder/reader.
//!
//! Defines a versioned binary trace format (`TraceFrame` sequence encoded as
//! CBOR) containing a single [`TraceHeader`] followed by one [`TickSnapshot`]
//! per recorded tick. Quantities are stored as `f32` and per-cell species
//! entries reference a per-tick dense [`SpeciesSnapshot`] table, keeping traces
//! compact for replay in downstream tools such as `pbma-gui`.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::grid::coords::Topology;
use crate::model::{OrbitParams, PlanetParams};
use crate::ports::Recorder;
use crate::{Error, Result, World};

/// Current normalized CBOR trace schema version.
pub const TRACE_FORMAT_VERSION: u16 = 1;

/// Static world metadata written once at the beginning of a CBOR trace stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceHeader {
    /// Format schema version ([`TRACE_FORMAT_VERSION`]).
    pub format_version: u16,
    /// World grid width in cells.
    pub width: u32,
    /// World grid height in cells.
    pub height: u32,
    /// Grid boundary topology.
    pub topology: Topology,
    /// Registered atmospheric gas symbols in canonical [`GasId`](crate::GasId) order.
    pub gas_symbols: Vec<String>,
    /// Registered species trait keys in canonical [`TraitId`](crate::TraitId) order.
    pub trait_keys: Vec<String>,
    /// Bulk planetary parameters.
    pub planet: PlanetParams,
    /// Orbital and rotational parameters.
    pub orbit: OrbitParams,
}

impl TraceHeader {
    /// Extracts normalized header metadata from a [`World`].
    #[must_use]
    pub fn from_world(world: &World) -> Self {
        Self {
            format_version: TRACE_FORMAT_VERSION,
            width: world.width(),
            height: world.height(),
            topology: world.params().topology,
            gas_symbols: world
                .gases()
                .iter()
                .map(|(_, def)| def.symbol.clone())
                .collect(),
            trait_keys: world
                .trait_schema()
                .iter()
                .map(|(_, def)| def.key.clone())
                .collect(),
            planet: world.params().planet,
            orbit: world.params().orbit,
        }
    }
}

/// Compact per-tick snapshot of one live species in the registry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeciesSnapshot {
    /// Raw slotmap identifier (`SpeciesId::raw`).
    pub id: u64,
    /// Human-readable species name.
    pub name: String,
    /// Optional parent raw species identifier.
    pub parent: Option<u64>,
    /// Tick on which this species originated.
    pub spawn_tick: u64,
    /// Trait values in canonical [`TraceHeader::trait_keys`] order.
    pub traits: Vec<f32>,
}

/// Compact per-tick snapshot of one grid cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellSnapshot {
    /// Gas amounts in canonical [`TraceHeader::gas_symbols`] order.
    pub gases: Vec<f32>,
    /// Temperature in kelvin.
    pub temperature: f32,
    /// Normalized light intensity in `[0, 1]`.
    pub light: f32,
    /// Surface UV flux.
    pub uv: f32,
    /// Populations as `(species_index, amount)` referencing [`TickSnapshot::species`].
    pub populations: Vec<(u32, f32)>,
}

/// Simplified whole-world snapshot at a single simulation tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TickSnapshot {
    /// Simulation tick index.
    pub tick: u64,
    /// Live species table for this tick, sorted by [`SpeciesSnapshot::id`].
    pub species: Vec<SpeciesSnapshot>,
    /// All grid cells in row-major order (`y * width + x`).
    pub cells: Vec<CellSnapshot>,
}

impl TickSnapshot {
    /// Captures a normalized [`TickSnapshot`] from `world` at `tick`.
    #[must_use]
    pub fn from_world(tick: u64, world: &World) -> Self {
        let mut live: Vec<_> = world
            .registry()
            .iter()
            .map(|(id, sp)| {
                let traits = world
                    .trait_schema()
                    .iter()
                    .map(|(tid, _)| sp.traits.get(tid) as f32)
                    .collect();
                SpeciesSnapshot {
                    id: id.raw,
                    name: sp.name.clone(),
                    parent: sp.parent.map(|p| p.raw),
                    spawn_tick: sp.spawn_tick,
                    traits,
                }
            })
            .collect();
        live.sort_by_key(|s| s.id);

        let id_to_idx: BTreeMap<u64, u32> = live
            .iter()
            .enumerate()
            .map(|(idx, sp)| (sp.id, idx as u32))
            .collect();

        let width = world.width();
        let height = world.height();
        let gas_count = world.gases().len();
        let mut cells = Vec::with_capacity((width as usize) * (height as usize));

        for (_, _, cell) in world.grid().iter_row_major() {
            let mut gases = Vec::with_capacity(gas_count);
            for gid in world.gases().ids() {
                gases.push(cell.env.gas(gid).value() as f32);
            }
            let mut populations = Vec::with_capacity(cell.populations.len());
            for (sid, pop) in &cell.populations {
                let amt = pop.amount.value() as f32;
                if amt > 0.0
                    && let Some(&sidx) = id_to_idx.get(&sid.raw)
                {
                    populations.push((sidx, amt));
                }
            }
            cells.push(CellSnapshot {
                gases,
                temperature: cell.env.temperature as f32,
                light: cell.env.light as f32,
                uv: cell.env.uv as f32,
                populations,
            });
        }

        Self {
            tick,
            species: live,
            cells,
        }
    }

    /// Looks up a cell at `(x, y)` given world `width`.
    #[must_use]
    pub fn cell(&self, width: u32, x: u32, y: u32) -> Option<&CellSnapshot> {
        let idx = (y as usize)
            .checked_mul(width as usize)?
            .checked_add(x as usize)?;
        self.cells.get(idx)
    }

    /// Total population summed across all cells and species in this tick.
    #[must_use]
    pub fn total_population(&self) -> f64 {
        self.cells
            .iter()
            .flat_map(|c| c.populations.iter())
            .map(|(_, amt)| f64::from(*amt))
            .sum()
    }

    /// Total mass of gas `gas_idx` summed across all cells.
    #[must_use]
    pub fn total_gas(&self, gas_idx: usize) -> f64 {
        self.cells
            .iter()
            .filter_map(|c| c.gases.get(gas_idx))
            .map(|v| f64::from(*v))
            .sum()
    }

    /// Per-species total population aligned with [`TickSnapshot::species`].
    #[must_use]
    pub fn species_totals(&self) -> Vec<f64> {
        let mut totals = vec![0.0_f64; self.species.len()];
        for cell in &self.cells {
            for &(sidx, amt) in &cell.populations {
                if let Some(slot) = totals.get_mut(sidx as usize) {
                    *slot += f64::from(amt);
                }
            }
        }
        totals
    }

    /// Mean, min, and max cell temperature in kelvin.
    #[must_use]
    pub fn temperature_stats(&self) -> (f64, f64, f64) {
        if self.cells.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut sum = 0.0_f64;
        let mut min_t = f64::INFINITY;
        let mut max_t = f64::NEG_INFINITY;
        for cell in &self.cells {
            let t = f64::from(cell.temperature);
            sum += t;
            min_t = min_t.min(t);
            max_t = max_t.max(t);
        }
        (sum / self.cells.len() as f64, min_t, max_t)
    }

    /// Computes Whittaker `(alpha_occupied, gamma, beta)` diversity metrics.
    ///
    /// - `alpha_occupied`: mean species richness across cells with at least one
    ///   living species (`0.0` if the world is uninhabited).
    /// - `gamma`: number of globally living species (total population > 0).
    /// - `beta`: `gamma / alpha_occupied` (`0.0` when `alpha_occupied == 0`).
    #[must_use]
    pub fn diversity_metrics(&self) -> (f64, usize, f64) {
        let mut present_globally = vec![false; self.species.len()];
        let mut occupied_cells = 0usize;
        let mut local_richness_sum = 0usize;

        for cell in &self.cells {
            let mut local_count = 0usize;
            for &(sidx, amt) in &cell.populations {
                if amt > 0.0 {
                    local_count += 1;
                    if let Some(flag) = present_globally.get_mut(sidx as usize) {
                        *flag = true;
                    }
                }
            }
            if local_count > 0 {
                occupied_cells += 1;
                local_richness_sum += local_count;
            }
        }

        let gamma = present_globally.into_iter().filter(|&p| p).count();
        if occupied_cells == 0 {
            return (0.0, gamma, 0.0);
        }
        let alpha = local_richness_sum as f64 / occupied_cells as f64;
        let beta = if alpha > 0.0 {
            gamma as f64 / alpha
        } else {
            0.0
        };
        (alpha, gamma, beta)
    }
}

/// One framed CBOR record in a trace stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TraceFrame {
    /// Stream header; must appear as the first frame.
    Header(TraceHeader),
    /// Per-tick world snapshot.
    Tick(TickSnapshot),
}

/// Complete in-memory trace parsed from a CBOR stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    /// Static world metadata.
    pub header: TraceHeader,
    /// Ordered per-tick snapshots.
    pub ticks: Vec<TickSnapshot>,
}

/// Streaming [`Recorder`] that writes normalized CBOR [`TraceFrame`]s to any [`Write`] sink.
///
/// Writes the [`TraceHeader`] lazily on the first recorded tick (unless
/// [`CborTraceRecorder::write_header`] was called earlier) followed by one
/// [`TickSnapshot`] per tick. Because [`Recorder::record`] returns `()`, any
/// I/O or CBOR encoding error is captured and inspectable via
/// [`CborTraceRecorder::last_error`].
pub struct CborTraceRecorder<W: Write> {
    writer: W,
    header_written: bool,
    last_error: Option<Error>,
}

impl<W: Write> CborTraceRecorder<W> {
    /// Creates a new CBOR trace recorder writing to `writer`.
    #[must_use]
    pub fn new(writer: W) -> Self {
        Self {
            writer,
            header_written: false,
            last_error: None,
        }
    }

    /// Explicitly writes the [`TraceHeader`] for `world`.
    ///
    /// # Errors
    /// Returns [`Error::TraceCodec`] if CBOR encoding fails.
    pub fn write_header(&mut self, world: &World) -> Result<()> {
        if self.header_written {
            return Ok(());
        }
        let frame = TraceFrame::Header(TraceHeader::from_world(world));
        ciborium::into_writer(&frame, &mut self.writer)
            .map_err(|e| Error::TraceCodec(e.to_string()))?;
        self.header_written = true;
        Ok(())
    }

    /// Flushes the underlying writer.
    ///
    /// # Errors
    /// Returns [`Error::Io`] on underlying flush failure.
    pub fn flush(&mut self) -> Result<()> {
        self.writer.flush()?;
        Ok(())
    }

    /// Consumes the recorder and returns the inner writer after flushing.
    ///
    /// # Errors
    /// Returns [`Error::Io`] if flushing fails, or the first recorded error if
    /// an earlier tick failed to write.
    pub fn finish(mut self) -> Result<W> {
        if let Some(err) = self.last_error.take() {
            return Err(err);
        }
        self.writer.flush()?;
        Ok(self.writer)
    }

    /// Returns the first encoding or I/O error encountered during [`Recorder::record`], if any.
    #[must_use]
    pub const fn last_error(&self) -> Option<&Error> {
        self.last_error.as_ref()
    }
}

impl<W: Write> Recorder for CborTraceRecorder<W> {
    fn record(&mut self, tick: u64, world: &World) {
        if self.last_error.is_some() {
            return;
        }
        if !self.header_written
            && let Err(e) = self.write_header(world)
        {
            self.last_error = Some(e);
            return;
        }
        let frame = TraceFrame::Tick(TickSnapshot::from_world(tick, world));
        if let Err(e) = ciborium::into_writer(&frame, &mut self.writer) {
            self.last_error = Some(Error::TraceCodec(e.to_string()));
        }
    }
}

/// Writes an entire [`Trace`] as a sequence of CBOR [`TraceFrame`]s.
///
/// # Errors
/// Returns [`Error::TraceCodec`] or [`Error::Io`] on write failure.
pub fn write_trace_cbor<W: Write>(mut writer: W, trace: &Trace) -> Result<()> {
    ciborium::into_writer(&TraceFrame::Header(trace.header.clone()), &mut writer)
        .map_err(|e| Error::TraceCodec(e.to_string()))?;
    for tick in &trace.ticks {
        ciborium::into_writer(&TraceFrame::Tick(tick.clone()), &mut writer)
            .map_err(|e| Error::TraceCodec(e.to_string()))?;
    }
    writer.flush()?;
    Ok(())
}

/// Reads a CBOR [`TraceFrame`] stream into a [`Trace`].
///
/// # Errors
/// Returns [`Error::TraceCodec`] on malformed CBOR, missing header, duplicate
/// headers, or unsupported format versions.
pub fn read_trace_cbor<R: Read>(mut reader: R) -> Result<Trace> {
    let mut header: Option<TraceHeader> = None;
    let mut ticks = Vec::new();

    loop {
        match ciborium::from_reader::<TraceFrame, _>(&mut reader) {
            Ok(TraceFrame::Header(h)) => {
                if h.format_version != TRACE_FORMAT_VERSION {
                    return Err(Error::TraceCodec(format!(
                        "unsupported trace format version {} (expected {TRACE_FORMAT_VERSION})",
                        h.format_version
                    )));
                }
                if header.is_some() {
                    return Err(Error::TraceCodec("duplicate trace header frame".into()));
                }
                header = Some(h);
            }
            Ok(TraceFrame::Tick(t)) => {
                if header.is_none() {
                    return Err(Error::TraceCodec(
                        "tick frame appeared before header frame".into(),
                    ));
                }
                ticks.push(t);
            }
            Err(ciborium::de::Error::Io(io_err))
                if io_err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(e) => return Err(Error::TraceCodec(e.to_string())),
        }
    }

    let header =
        header.ok_or_else(|| Error::TraceCodec("empty trace stream (no header)".into()))?;
    Ok(Trace { header, ticks })
}

/// Reads a CBOR trace from a file on disk.
///
/// # Errors
/// Returns [`Error::Io`] if opening fails or [`Error::TraceCodec`] on malformed content.
pub fn read_trace_cbor_file(path: impl AsRef<Path>) -> Result<Trace> {
    let file = File::open(path)?;
    read_trace_cbor(BufReader::new(file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldBuilder;
    use crate::model::{GasId, PositiveF64, Species, SpeciesTraits};

    #[test]
    fn cbor_trace_roundtrips_via_recorder_and_reader() {
        let mut world = WorldBuilder::new(3, 2)
            .topology(Topology::Planetary)
            .gas(GasId::O2, 20.5)
            .gas(GasId::CO2, 1.25)
            .seed_species_at(
                Species::new("cyano", SpeciesTraits::new(300.0, 10.0, 0.2, 50.0)),
                1,
                0,
                12.5,
            )
            .seed_species_at(
                Species::new("methano", SpeciesTraits::new(290.0, 12.0, 0.15, 40.0)),
                2,
                1,
                8.0,
            )
            .build()
            .unwrap();

        let mut rec = CborTraceRecorder::new(Vec::new());
        rec.record(0, &world);

        // Mutate cell for tick 1 to verify distinct snapshots.
        world
            .cell_mut(1, 0)
            .unwrap()
            .env
            .set_gas(GasId::O2, PositiveF64::new(25.0));
        rec.record(1, &world);

        let bytes = rec.finish().unwrap();
        assert!(!bytes.is_empty());

        let trace = read_trace_cbor(bytes.as_slice()).unwrap();
        assert_eq!(trace.header.format_version, TRACE_FORMAT_VERSION);
        assert_eq!(trace.header.width, 3);
        assert_eq!(trace.header.height, 2);
        assert_eq!(trace.ticks.len(), 2);
        assert_eq!(trace.ticks[0].tick, 0);
        assert_eq!(trace.ticks[1].tick, 1);

        let o2_idx = trace
            .header
            .gas_symbols
            .iter()
            .position(|s| s == "O2")
            .unwrap();
        let cell_t0 = trace.ticks[0].cell(3, 1, 0).unwrap();
        let cell_t1 = trace.ticks[1].cell(3, 1, 0).unwrap();
        assert!((cell_t0.gases[o2_idx] - 20.5).abs() < 1e-5);
        assert!((cell_t1.gases[o2_idx] - 25.0).abs() < 1e-5);

        let (alpha, gamma, beta) = trace.ticks[0].diversity_metrics();
        assert_eq!(gamma, 2);
        assert!((alpha - 1.0).abs() < 1e-12);
        assert!((beta - 2.0).abs() < 1e-12);
    }

    #[test]
    fn empty_stream_returns_trace_codec_error() {
        let err = read_trace_cbor(&[][..]).unwrap_err();
        assert!(matches!(err, Error::TraceCodec(_)));
    }
}
