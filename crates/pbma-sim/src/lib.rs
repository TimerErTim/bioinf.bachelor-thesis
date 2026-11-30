//! Default simulation adapters implementing the `pbma-core` ports.
//!
//! Everything here is replaceable: downstream consumers implement their own
//! `EnvironmentStep`, `PopulationBehavior`, or `MigrationPolicy` and the
//! kernel treats them identically.
// TODO(audit): the adapters in this crate have not been independently
// verified yet (reviewer audit pending). Tracked in ROADMAP.md (M3 design
// items).

#![deny(missing_docs)]

/// Mass-conserving gas diffusion cellular automaton.
pub mod diffusion;

/// Population growth/decline behavior.
pub mod behavior;

/// RL-surrogate closed-form behavior (stand-in for a learned policy).
pub mod formula;

/// Overcrowding-driven migration.
pub mod migration;

/// Metrics recorder.
pub mod recorder;

/// Deterministic seedable random number generator.
pub mod rng;

/// Deterministic evolution: variant spawning and extinction pruning.
pub mod evolution;

pub use behavior::LogisticBehavior;
pub use diffusion::DiffusionStep;
pub use evolution::VariationEngine;
pub use formula::FormulaBehavior;
pub use migration::OvercrowdingMigration;
pub use recorder::{EcologicalMetricsRecorder, EcologicalTickMetrics, VecRecorder};
pub use rng::SplitMixRng;
