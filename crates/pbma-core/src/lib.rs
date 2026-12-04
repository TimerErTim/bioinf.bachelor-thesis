//! PBMA kernel: domain types, planetary physics, population distributions,
//! phylogeny, micro/macro-evolution, world state, tick orchestration, and ports.
//!
//! The kernel owns abiotic planetary `env <-> env` physics, population trait
//! distributions, Gaussian-mixture gene flow, Lande/Fisher selection, and
//! phylogenetic branching, while `env <-> species` (`EnvironmentInteraction`),
//! `species <-> species` (`SpeciesInteraction`), and `MigrationPolicy` remain
//! clean pluggable ports.

#![deny(missing_docs)]

/// Domain types: cells, terrain, pressure/wind/UV, species, populations, params, physics.
pub mod model;

/// Grid storage, boundary topologies, and neighborhood coordinates/enums.
pub mod grid;

/// Error types shared across the kernel.
pub mod error;

/// Core planetary `env <-> env` physics step.
pub mod environment;

/// Core microevolution (Lande/Fisher selection, drift) and macroevolution (speciation, HGT, pruning).
pub mod evolution;

/// Historical and active phylogenetic tree, patristic distances, and compatibility.
pub mod phylogeny;

/// Port traits: the pluggable hexagonal boundary of the kernel.
pub mod ports;

/// Composite and thread-safe recorder combinators.
pub mod recorder;

/// Normalized CBOR snapshot trace format, streaming recorder, and reader.
pub mod snapshot;

/// Species registry backed by a slotmap with generational keys.
pub mod registry;

/// World state and double-buffered, chunk-parallel tick orchestration.
pub mod world;

/// Fluent scenario builder for tests and experiments.
pub mod builder;

pub use builder::WorldBuilder;
pub use environment::{PlanetPhysicsConfig, step_environment};
pub use error::{Error, Result};
pub use evolution::{EvolutionConfig, GradientEstimator};
pub use grid::{CardinalDirection, Direction, MooreNeighbors, Topology};
pub use model::{
    AllometricBaseParams, AmbientPressure, Atmosphere, CoreGas, CoreTrait, CoreTraits, CustomGasId,
    CustomTraitId, EnvState, GasDef, GasKey, GasRegistry, GlobalParams, Insolation, NeutralDrift,
    OrbitParams, OrbitalState, PlanetParams, Population, PositiveF64, Species, SpeciesId,
    SpeciesLike, SurfaceCover, TerrainProfile, TraitDef, TraitKey, TraitSchema, TraitVector,
    UnevennessHistogram, UvShieldingLevel, UvState, WindVector,
};
pub use phylogeny::{
    BranchLengthMode, ClusterNode, ClusterTree, CompatibilityRegime, ConvergentPair,
    DistanceMatrix, DistanceMetric, LineageNode, PhylogeneticTree, SpeciationCause,
    build_neighbor_joining, build_upgma, cophenetic_correlation, detect_convergent_pairs, faith_pd,
    mean_pairwise_distance, robinson_foulds_distance,
};
pub use recorder::{MultiRecorder, SharedRecorder};
pub use registry::{SpeciesRegistry, SpeciesRegistryIter};
pub use snapshot::{
    CborTraceRecorder, CellSnapshot, LineageSnapshot, PopulationSnapshot, SpeciesSnapshot,
    TRACE_FORMAT_VERSION, TickSnapshot, Trace, TraceFrame, TraceHeader, read_trace_cbor,
    read_trace_cbor_file, write_trace_cbor,
};
pub use world::{TickDriver, World};
