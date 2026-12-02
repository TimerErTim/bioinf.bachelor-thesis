//! Grid cell management: coordinates, chunked dense storage, neighborhoods.
//!
//! The grid is static and dense for the foreseeable future, so storage is a
//! plain `Vec<T>` with chunk-aligned access. Slotmaps live in the registry
//! module where entity lifetimes are dynamic (species); this module stays
//! index-based.

/// Coordinates, domain direction enums, boundary topologies, and neighborhood views.
pub mod coords;

/// Chunk-aware dense grid storage with double buffering.
pub mod storage;

pub use coords::{CardinalDirection, Direction, MooreNeighbors, Topology};
pub use storage::{DoubleBuffer, Grid};
