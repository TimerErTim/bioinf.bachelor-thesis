//! Pure domain types for the PBMA simulation.
//!
//! These types define the vocabulary of the simulation (environment state of a
//! cell, terrain profiles, atmospheric pressure/wind/UV, extensible gas and
//! trait registries, species definitions, population distributions, planetary
//! parameters, and physics helpers).

/// Non-negative amounts with saturating arithmetic.
pub mod quantity;

/// Environment state held by a single grid cell, terrain profiles, and extensible gas registry.
pub mod env;

/// Species definition, domain trait enums, extensible trait schema, and trait vectors.
pub mod species;

/// Population-as-distribution representation, neutral drift, and gene flow.
pub mod population;

/// Global, planetary, and orbital simulation parameters.
pub mod params;

/// Pure planetary physics helpers (orbital insolation, ozone UV shielding,
/// radiative greenhouse balance, ambient pressure, barometric scale height).
pub mod physics;

pub use env::{
    AmbientPressure, Atmosphere, CoreGas, CustomGasId, EnvState, GasDef, GasKey, GasRegistry,
    SurfaceCover, TerrainProfile, UnevennessHistogram, UvShieldingLevel, UvState, WindVector,
};
pub use params::{
    AllometricBaseParams, BOLTZMANN_EV_PER_K, GRAVITATIONAL_CONSTANT, GlobalParams,
    IDEAL_GAS_CONSTANT, OrbitParams, PlanetParams, REFERENCE_LOG_BODY_MASS, SOLAR_CONSTANT_WM2,
    STEFAN_BOLTZMANN,
};
pub use physics::{
    Insolation, OrbitalState, barometric_scale_height_m, cell_insolation, compute_ambient_pressure,
    mean_molar_mass_kg, orbital_state, ozone_amount, ozone_net_delta,
    radiative_equilibrium_temperature, surface_uv_fraction,
};
pub use population::{NeutralDrift, Population};
pub use quantity::PositiveF64;
pub use species::{
    CoreTrait, CoreTraits, CustomTraitId, Species, SpeciesId, SpeciesLike, TraitDef, TraitKey,
    TraitSchema, TraitVector,
};
