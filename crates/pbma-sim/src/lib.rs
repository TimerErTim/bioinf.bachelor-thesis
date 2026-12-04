//! Pluggable experimental adapters and scenario builders implementing the
//! `pbma-core` ports (`EnvironmentInteraction`, `SpeciesInteraction`,
//! `MigrationPolicy`, `Recorder`, `Rng`).

#![deny(missing_docs)]

/// Post-hoc functional guild classification and biomass summaries.
pub mod analysis;

/// Mechanistic `env <-> species` biochemistry and physiological trade-offs.
pub mod biochemistry;

/// Biomechanical and wind-coupled dispersal adapter.
pub mod biomechanics;

/// Ecological `species <-> species` competition and allometric predation.
pub mod ecology;

/// Preconfigured planetary evolutionary experiments.
pub mod experiments;

/// Metrics and ecological insight recorders.
pub mod recorder;

/// Non-deep-learning Predictability-Reward RL controllers over unlabeled traits.
pub mod rl;

/// Deterministic seedable random number generator.
pub mod rng;

pub use analysis::{FunctionalGuild, FunctionalGuildClassifier, GuildSummary};
pub use biochemistry::BiochemicalEnvInteraction;
pub use biomechanics::BiomechanicsMigration;
pub use ecology::EcologicalSpeciesInteraction;
pub use experiments::{
    BiodiversityContrastWorlds, deep_time_biosphere_world, early_earth_goe_world,
    hyperoptimal_vs_harsh_worlds, prehistoric_exaptation_world, rugged_radiation_world,
};
pub use recorder::{EcologicalMetricsRecorder, EcologicalTickMetrics, VecRecorder};
pub use rng::SplitMixRng;
