//! Environment state of a grid cell, terrain profile, atmospheric physics state,
//! and extensible gas registry.

use serde::{Deserialize, Serialize};

use super::quantity::PositiveF64;
use crate::grid::coords::Direction;
use crate::{Error, Result};

/// Built-in core atmospheric gas species.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CoreGas {
    /// Molecular oxygen ($\mathrm{O_2}$).
    O2,
    /// Carbon dioxide ($\mathrm{CO_2}$).
    CO2,
    /// Methane ($\mathrm{CH_4}$).
    CH4,
    /// Water vapor ($\mathrm{H_2O}$).
    H2O,
    /// Ozone ($\mathrm{O_3}$).
    O3,
    /// Molecular nitrogen ($\mathrm{N_2}$).
    N2,
    /// Molecular hydrogen ($\mathrm{H_2}$).
    H2,
}

impl CoreGas {
    /// All seven built-in core gases in canonical deterministic order.
    pub const ALL: [Self; 7] = [
        Self::O2,
        Self::CO2,
        Self::CH4,
        Self::H2O,
        Self::O3,
        Self::N2,
        Self::H2,
    ];

    /// Chemical symbol for this core gas.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::O2 => "O2",
            Self::CO2 => "CO2",
            Self::CH4 => "CH4",
            Self::H2O => "H2O",
            Self::O3 => "O3",
            Self::N2 => "N2",
            Self::H2 => "H2",
        }
    }

    /// Human-readable name for this core gas.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::O2 => "Oxygen",
            Self::CO2 => "Carbon Dioxide",
            Self::CH4 => "Methane",
            Self::H2O => "Water Vapor",
            Self::O3 => "Ozone",
            Self::N2 => "Nitrogen",
            Self::H2 => "Hydrogen",
        }
    }

    /// Default physical and radiative properties of this core gas.
    #[must_use]
    pub fn default_def(self) -> GasDef {
        match self {
            Self::O2 => GasDef {
                symbol: self.symbol().into(),
                name: self.name().into(),
                molar_mass_kg: 0.031_998,
                greenhouse_factor: 0.0,
                uv_absorption: 0.02,
                relative_diffusivity: 1.0,
            },
            Self::CO2 => GasDef {
                symbol: self.symbol().into(),
                name: self.name().into(),
                molar_mass_kg: 0.044_01,
                greenhouse_factor: 0.35,
                uv_absorption: 0.0,
                relative_diffusivity: 0.85,
            },
            Self::CH4 => GasDef {
                symbol: self.symbol().into(),
                name: self.name().into(),
                molar_mass_kg: 0.016_04,
                greenhouse_factor: 0.85,
                uv_absorption: 0.0,
                relative_diffusivity: 1.25,
            },
            Self::H2O => GasDef {
                symbol: self.symbol().into(),
                name: self.name().into(),
                molar_mass_kg: 0.018_015,
                greenhouse_factor: 0.50,
                uv_absorption: 0.0,
                relative_diffusivity: 1.15,
            },
            Self::O3 => GasDef {
                symbol: self.symbol().into(),
                name: self.name().into(),
                molar_mass_kg: 0.047_998,
                greenhouse_factor: 0.15,
                uv_absorption: 4.5,
                relative_diffusivity: 0.80,
            },
            Self::N2 => GasDef {
                symbol: self.symbol().into(),
                name: self.name().into(),
                molar_mass_kg: 0.028_014,
                greenhouse_factor: 0.0,
                uv_absorption: 0.0,
                relative_diffusivity: 1.0,
            },
            Self::H2 => GasDef {
                symbol: self.symbol().into(),
                name: self.name().into(),
                molar_mass_kg: 0.002_016,
                greenhouse_factor: 0.02,
                uv_absorption: 0.0,
                relative_diffusivity: 1.60,
            },
        }
    }
}

/// Identifier for a runtime-registered custom gas beyond [`CoreGas`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CustomGasId(pub u16);

impl CustomGasId {
    /// Zero-based index inside custom gas storage.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Unified key addressing either a built-in [`CoreGas`] or a runtime-registered
/// [`CustomGasId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GasKey {
    /// Built-in core gas.
    Core(CoreGas),
    /// Downstream runtime-registered custom gas.
    Custom(CustomGasId),
}

impl GasKey {
    /// Molecular oxygen ($\mathrm{O_2}$).
    pub const O2: Self = Self::Core(CoreGas::O2);
    /// Carbon dioxide ($\mathrm{CO_2}$).
    pub const CO2: Self = Self::Core(CoreGas::CO2);
    /// Methane ($\mathrm{CH_4}$).
    pub const CH4: Self = Self::Core(CoreGas::CH4);
    /// Water vapor ($\mathrm{H_2O}$).
    pub const H2O: Self = Self::Core(CoreGas::H2O);
    /// Ozone ($\mathrm{O_3}$).
    pub const O3: Self = Self::Core(CoreGas::O3);
    /// Molecular nitrogen ($\mathrm{N_2}$).
    pub const N2: Self = Self::Core(CoreGas::N2);
    /// Molecular hydrogen ($\mathrm{H_2}$).
    pub const H2: Self = Self::Core(CoreGas::H2);
}

impl From<CoreGas> for GasKey {
    fn from(gas: CoreGas) -> Self {
        Self::Core(gas)
    }
}

impl From<CustomGasId> for GasKey {
    fn from(id: CustomGasId) -> Self {
        Self::Custom(id)
    }
}

/// Physical and optical properties of a tracked atmospheric gas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GasDef {
    /// Short chemical symbol (unique per registry), e.g. `"O2"`, `"O3"`.
    pub symbol: String,
    /// Human-readable gas name.
    pub name: String,
    /// Molar mass in kg/mol (e.g. `0.032` for $\mathrm{O_2}$).
    pub molar_mass_kg: f64,
    /// Dimensionless radiative greenhouse absorption weight per unit column.
    pub greenhouse_factor: f64,
    /// Dimensionless UV-B/C absorption cross-section weight (high for $\mathrm{O_3}$).
    pub uv_absorption: f64,
    /// Relative diffusivity multiplier (`1.0` baseline).
    pub relative_diffusivity: f64,
}

/// Registry of chemical species tracked in the atmosphere.
///
/// Pre-populates the seven canonical core gases (`O2`, `CO2`, `CH4`, `H2O`,
/// `O3`, `N2`, `H2`) and lets downstream consumers register additional
/// [`CustomGasId`] entries at world setup without patching `pbma-core`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasRegistry {
    core: [GasDef; 7],
    custom: Vec<GasDef>,
}

impl GasRegistry {
    /// Creates a registry populated with the seven built-in [`CoreGas`] variants.
    #[must_use]
    pub fn with_defaults() -> Self {
        Self {
            core: CoreGas::ALL.map(CoreGas::default_def),
            custom: Vec::new(),
        }
    }

    /// Registers a custom gas and returns its [`GasKey::Custom`].
    ///
    /// # Errors
    /// Returns [`Error::DuplicateGas`] if `def.symbol` is already registered, or
    /// [`Error::InvalidParams`] if the custom gas capacity is exceeded.
    pub fn register(&mut self, def: GasDef) -> Result<GasKey> {
        if self.core.iter().any(|g| g.symbol == def.symbol)
            || self.custom.iter().any(|g| g.symbol == def.symbol)
        {
            return Err(Error::DuplicateGas(def.symbol));
        }
        let id = u16::try_from(self.custom.len())
            .map_err(|_| Error::InvalidParams("custom gas registry capacity exceeded".into()))?;
        self.custom.push(def);
        Ok(GasKey::Custom(CustomGasId(id)))
    }

    /// Looks up gas metadata by [`GasKey`].
    ///
    /// # Errors
    /// Returns [`Error::UnknownGas`] if a custom gas id is out of bounds.
    pub fn get(&self, key: GasKey) -> Result<&GasDef> {
        match key {
            GasKey::Core(core) => Ok(self.get_core(core)),
            GasKey::Custom(id) => self.custom.get(id.index()).ok_or(Error::UnknownGas(key)),
        }
    }

    /// Looks up metadata for a built-in [`CoreGas`] infallibly.
    #[must_use]
    pub const fn get_core(&self, gas: CoreGas) -> &GasDef {
        match gas {
            CoreGas::O2 => &self.core[0],
            CoreGas::CO2 => &self.core[1],
            CoreGas::CH4 => &self.core[2],
            CoreGas::H2O => &self.core[3],
            CoreGas::O3 => &self.core[4],
            CoreGas::N2 => &self.core[5],
            CoreGas::H2 => &self.core[6],
        }
    }

    /// Finds a gas key by chemical symbol.
    #[must_use]
    pub fn by_symbol(&self, symbol: &str) -> Option<GasKey> {
        for gas in CoreGas::ALL {
            if self.get_core(gas).symbol == symbol {
                return Some(GasKey::Core(gas));
            }
        }
        self.custom
            .iter()
            .position(|g| g.symbol == symbol)
            .map(|i| GasKey::Custom(CustomGasId(i as u16)))
    }

    /// Total number of registered gases (core + custom).
    #[must_use]
    pub fn len(&self) -> usize {
        CoreGas::ALL.len() + self.custom.len()
    }

    /// Number of runtime-registered custom gases.
    #[must_use]
    pub fn custom_len(&self) -> usize {
        self.custom.len()
    }

    /// Always `false` since core gases are always present.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// Iterates all registered `(GasKey, &GasDef)` pairs in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = (GasKey, &GasDef)> {
        CoreGas::ALL
            .into_iter()
            .map(|g| (GasKey::Core(g), self.get_core(g)))
            .chain(
                self.custom
                    .iter()
                    .enumerate()
                    .map(|(i, def)| (GasKey::Custom(CustomGasId(i as u16)), def)),
            )
    }

    /// Iterates all registered [`GasKey`] values in canonical order.
    pub fn keys(&self) -> impl Iterator<Item = GasKey> {
        CoreGas::ALL
            .into_iter()
            .map(GasKey::Core)
            .chain((0..self.custom.len()).map(|i| GasKey::Custom(CustomGasId(i as u16))))
    }
}

impl Default for GasRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

/// Concrete atmospheric gas composition of a single grid cell.
///
/// Core atmospheric gases are stored directly as named struct fields for
/// cache-friendly AoS access and zero-allocation updates; optional
/// runtime-registered custom gases spill to `custom`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Atmosphere {
    /// Molecular oxygen ($\mathrm{O_2}$).
    pub o2: PositiveF64,
    /// Carbon dioxide ($\mathrm{CO_2}$).
    pub co2: PositiveF64,
    /// Methane ($\mathrm{CH_4}$).
    pub ch4: PositiveF64,
    /// Water vapor ($\mathrm{H_2O}$).
    pub h2o: PositiveF64,
    /// Ozone ($\mathrm{O_3}$).
    pub o3: PositiveF64,
    /// Molecular nitrogen ($\mathrm{N_2}$).
    pub n2: PositiveF64,
    /// Molecular hydrogen ($\mathrm{H_2}$).
    pub h2: PositiveF64,
    /// Concentrations of custom gases indexed by [`CustomGasId`].
    pub custom: Vec<PositiveF64>,
}

impl Atmosphere {
    /// Creates a zeroed atmosphere with `custom_count` custom gas slots.
    #[must_use]
    pub fn zeroed(custom_count: usize) -> Self {
        Self {
            o2: PositiveF64::ZERO,
            co2: PositiveF64::ZERO,
            ch4: PositiveF64::ZERO,
            h2o: PositiveF64::ZERO,
            o3: PositiveF64::ZERO,
            n2: PositiveF64::ZERO,
            h2: PositiveF64::ZERO,
            custom: if custom_count > 0 {
                vec![PositiveF64::ZERO; custom_count]
            } else {
                Vec::new()
            },
        }
    }

    /// Ensures custom storage holds `custom_count` slots, zero-filling additions.
    pub fn resize_custom(&mut self, custom_count: usize) {
        self.custom.resize(custom_count, PositiveF64::ZERO);
    }

    /// Overwrites `self` from `src` without allocating when custom capacity already suffices.
    pub fn copy_from(&mut self, src: &Self) {
        self.o2 = src.o2;
        self.co2 = src.co2;
        self.ch4 = src.ch4;
        self.h2o = src.h2o;
        self.o3 = src.o3;
        self.n2 = src.n2;
        self.h2 = src.h2;
        self.custom.clear();
        self.custom.extend_from_slice(&src.custom);
    }

    /// Reads a built-in [`CoreGas`] concentration.
    #[must_use]
    #[inline]
    pub const fn get_core(&self, gas: CoreGas) -> PositiveF64 {
        match gas {
            CoreGas::O2 => self.o2,
            CoreGas::CO2 => self.co2,
            CoreGas::CH4 => self.ch4,
            CoreGas::H2O => self.h2o,
            CoreGas::O3 => self.o3,
            CoreGas::N2 => self.n2,
            CoreGas::H2 => self.h2,
        }
    }

    /// Sets a built-in [`CoreGas`] concentration.
    #[inline]
    pub fn set_core(&mut self, gas: CoreGas, amount: PositiveF64) {
        match gas {
            CoreGas::O2 => self.o2 = amount,
            CoreGas::CO2 => self.co2 = amount,
            CoreGas::CH4 => self.ch4 = amount,
            CoreGas::H2O => self.h2o = amount,
            CoreGas::O3 => self.o3 = amount,
            CoreGas::N2 => self.n2 = amount,
            CoreGas::H2 => self.h2 = amount,
        }
    }

    /// Reads the amount of `key`, returning [`PositiveF64::ZERO`] if out of range.
    #[must_use]
    #[inline]
    pub fn get(&self, key: GasKey) -> PositiveF64 {
        match key {
            GasKey::Core(core) => self.get_core(core),
            GasKey::Custom(id) => self
                .custom
                .get(id.index())
                .copied()
                .unwrap_or(PositiveF64::ZERO),
        }
    }

    /// Sets the amount of `key`, resizing custom storage if needed.
    #[inline]
    pub fn set(&mut self, key: GasKey, amount: PositiveF64) {
        match key {
            GasKey::Core(core) => self.set_core(core, amount),
            GasKey::Custom(id) => {
                let idx = id.index();
                if idx >= self.custom.len() {
                    self.custom.resize(idx + 1, PositiveF64::ZERO);
                }
                self.custom[idx] = amount;
            }
        }
    }

    /// Applies a signed concentration delta to `key`, saturating at zero.
    #[inline]
    pub fn add_delta(&mut self, key: GasKey, delta: f64) {
        let cur = self.get(key).value();
        self.set(key, PositiveF64::new(cur + delta));
    }

    /// Total gas mass summed in canonical [`GasKey`] order.
    #[must_use]
    pub fn total_mass(&self) -> f64 {
        let core_sum = self.o2.value()
            + self.co2.value()
            + self.ch4.value()
            + self.h2o.value()
            + self.o3.value()
            + self.n2.value()
            + self.h2.value();
        let custom_sum: f64 = self.custom.iter().map(|g| g.value()).sum();
        core_sum + custom_sum
    }

    /// Iterates `(GasKey, PositiveF64)` in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = (GasKey, PositiveF64)> + '_ {
        CoreGas::ALL
            .into_iter()
            .map(|g| (GasKey::Core(g), self.get_core(g)))
            .chain(
                self.custom
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (GasKey::Custom(CustomGasId(i as u16)), *v)),
            )
    }
}

/// Normalized fractions of surface cover classes within a cell (sum = `1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCover {
    /// Deep pelagic ocean fraction.
    pub deep_water: f64,
    /// Shallow coastal/shelf water fraction.
    pub shallow_water: f64,
    /// Flat or low-elevation terrestrial fraction.
    pub lowland: f64,
    /// Elevated upland/plateau fraction.
    pub highland: f64,
    /// High-altitude alpine/montane fraction.
    pub alpine: f64,
}

impl SurfaceCover {
    /// Pure lowland terrain.
    #[must_use]
    pub const fn flat_lowland() -> Self {
        Self {
            deep_water: 0.0,
            shallow_water: 0.0,
            lowland: 1.0,
            highland: 0.0,
            alpine: 0.0,
        }
    }

    /// Pure deep ocean cell.
    #[must_use]
    pub const fn deep_ocean() -> Self {
        Self {
            deep_water: 1.0,
            shallow_water: 0.0,
            lowland: 0.0,
            highland: 0.0,
            alpine: 0.0,
        }
    }

    /// Pure shallow marine shelf cell.
    #[must_use]
    pub const fn shallow_sea() -> Self {
        Self {
            deep_water: 0.0,
            shallow_water: 1.0,
            lowland: 0.0,
            highland: 0.0,
            alpine: 0.0,
        }
    }

    /// Clamps negative components and normalizes weights so they sum to `1.0`.
    #[must_use]
    pub fn normalized(self) -> Self {
        let dw = self.deep_water.max(0.0);
        let sw = self.shallow_water.max(0.0);
        let lo = self.lowland.max(0.0);
        let hi = self.highland.max(0.0);
        let al = self.alpine.max(0.0);
        let sum = dw + sw + lo + hi + al;
        if sum <= 1e-12 {
            return Self::flat_lowland();
        }
        Self {
            deep_water: dw / sum,
            shallow_water: sw / sum,
            lowland: lo / sum,
            highland: hi / sum,
            alpine: al / sum,
        }
    }

    /// Combined water cover fraction (`deep_water + shallow_water`).
    #[must_use]
    pub fn water_fraction(&self) -> f64 {
        (self.deep_water + self.shallow_water).clamp(0.0, 1.0)
    }

    /// Combined terrestrial cover fraction (`lowland + highland + alpine`).
    #[must_use]
    pub fn land_fraction(&self) -> f64 {
        (self.lowland + self.highland + self.alpine).clamp(0.0, 1.0)
    }

    /// Local albedo offset relative to the planetary baseline Bond albedo.
    #[must_use]
    pub fn albedo_offset(&self) -> f64 {
        // Oceans absorb more sunlight (negative offset); alpine ice/rock reflects more.
        -0.10 * self.deep_water - 0.05 * self.shallow_water
            + 0.05 * self.highland
            + 0.18 * self.alpine
    }
}

impl Default for SurfaceCover {
    fn default() -> Self {
        Self::flat_lowland()
    }
}

/// Normalized sub-cell terrain ruggedness histogram (sum = `1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UnevennessHistogram {
    /// Gentle/flat slope fraction.
    pub flat: f64,
    /// Undulating/rolling slope fraction.
    pub rolling: f64,
    /// Broken/rugged terrain fraction.
    pub rugged: f64,
    /// Cliffs/steep escarpment fraction.
    pub steep: f64,
}

impl UnevennessHistogram {
    /// Uniformly flat terrain.
    #[must_use]
    pub const fn uniformly_flat() -> Self {
        Self {
            flat: 1.0,
            rolling: 0.0,
            rugged: 0.0,
            steep: 0.0,
        }
    }

    /// Clamps negative components and normalizes weights to `1.0`.
    #[must_use]
    pub fn normalized(self) -> Self {
        let f = self.flat.max(0.0);
        let ro = self.rolling.max(0.0);
        let ru = self.rugged.max(0.0);
        let s = self.steep.max(0.0);
        let sum = f + ro + ru + s;
        if sum <= 1e-12 {
            return Self::uniformly_flat();
        }
        Self {
            flat: f / sum,
            rolling: ro / sum,
            rugged: ru / sum,
            steep: s / sum,
        }
    }

    /// Scalar ruggedness index in `[0, 1]`.
    #[must_use]
    pub fn unevenness_index(&self) -> f64 {
        (0.33 * self.rolling + 0.67 * self.rugged + self.steep).clamp(0.0, 1.0)
    }
}

impl Default for UnevennessHistogram {
    fn default() -> Self {
        Self::uniformly_flat()
    }
}

/// Static geological and topographic profile of a grid cell.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainProfile {
    /// Normalized cover fractions (deep/shallow water, lowland, highland, alpine).
    pub surface_cover: SurfaceCover,
    /// Normalized ruggedness histogram (flat, rolling, rugged, steep).
    pub unevenness: UnevennessHistogram,
    /// Mean cell elevation in meters relative to sea level.
    pub mean_elevation_m: f64,
    /// Microhabitat shelter/refuge availability in `[0, 1]` (reduces predation exposure).
    pub shelter_cover: f64,
    /// Geological hydrothermal $\mathrm{H_2}$ vent flux per tick.
    pub hydrothermal_h2_flux: f64,
    /// Geological hydrothermal $\mathrm{CO_2}$ vent flux per tick.
    pub hydrothermal_co2_flux: f64,
}

impl TerrainProfile {
    /// Flat lowland terrain at sea level with no hydrothermal vents.
    #[must_use]
    pub const fn flat_lowland() -> Self {
        Self {
            surface_cover: SurfaceCover::flat_lowland(),
            unevenness: UnevennessHistogram::uniformly_flat(),
            mean_elevation_m: 50.0,
            shelter_cover: 0.15,
            hydrothermal_h2_flux: 0.0,
            hydrothermal_co2_flux: 0.0,
        }
    }

    /// Combined water cover fraction in `[0, 1]`.
    #[must_use]
    pub fn water_fraction(&self) -> f64 {
        self.surface_cover.water_fraction()
    }

    /// Combined terrestrial cover fraction in `[0, 1]`.
    #[must_use]
    pub fn land_fraction(&self) -> f64 {
        self.surface_cover.land_fraction()
    }

    /// Scalar terrain ruggedness index in `[0, 1]`.
    #[must_use]
    pub fn unevenness_index(&self) -> f64 {
        self.unevenness.unevenness_index()
    }

    /// Ground traversability in `(0.05, 1.0]`, penalized by steep/rugged terrain,
    /// alpine exposure, and deep pelagic water.
    #[must_use]
    pub fn traversability(&self) -> f64 {
        let penalty = 0.70 * self.unevenness_index()
            + 0.20 * self.surface_cover.alpine
            + 0.15 * self.surface_cover.deep_water;
        (1.0 - penalty).clamp(0.05, 1.0)
    }
}

impl Default for TerrainProfile {
    fn default() -> Self {
        Self::flat_lowland()
    }
}

/// Horizontal atmospheric wind vector in meters per second.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct WindVector {
    /// Eastward velocity component ($\mathrm{m\,s^{-1}}$).
    pub east_ms: f64,
    /// Northward velocity component ($\mathrm{m\,s^{-1}}$).
    pub north_ms: f64,
}

impl WindVector {
    /// Calm air (`0, 0`).
    pub const ZERO: Self = Self {
        east_ms: 0.0,
        north_ms: 0.0,
    };

    /// Wind speed magnitude in $\mathrm{m\,s^{-1}}$.
    #[must_use]
    pub fn speed_ms(&self) -> f64 {
        self.east_ms.hypot(self.north_ms)
    }

    /// Dot product with a unit Moore [`Direction`] vector (`east, north`).
    #[must_use]
    pub fn projection_along(&self, direction: Direction) -> f64 {
        let (ux, uy) = direction.unit_east_north();
        self.east_ms * ux + self.north_ms * uy
    }
}

/// Derived surface atmospheric pressure, air density, and barometric scale height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AmbientPressure {
    /// Total surface pressure in pascals ($\mathrm{Pa}$).
    pub total_pa: f64,
    /// Near-surface air density in $\mathrm{kg\,m^{-3}}$.
    pub air_density_kg_m3: f64,
    /// Barometric scale height $H = R T / (M g)$ in meters.
    pub scale_height_m: f64,
}

impl AmbientPressure {
    /// Earth-like sea-level reference baseline (`101325 Pa`, `1.225 kg/m3`, `8500 m`).
    pub const EARTH_SEA_LEVEL: Self = Self {
        total_pa: 101_325.0,
        air_density_kg_m3: 1.225,
        scale_height_m: 8_500.0,
    };
}

impl Default for AmbientPressure {
    fn default() -> Self {
        Self {
            total_pa: 0.0,
            air_density_kg_m3: 0.0,
            scale_height_m: 0.0,
        }
    }
}

/// Qualitative ultraviolet shielding regime derived from atmospheric transmission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UvShieldingLevel {
    /// High surface UV transmission (`>= 70%`): pre-GOE unshielded surface.
    Exposed,
    /// Partial attenuation (`30%..70%`).
    Weak,
    /// Substantial ozone attenuation (`5%..30%`).
    Moderate,
    /// Strong ozone shield (`< 5%` surface transmission).
    Strong,
}

impl UvShieldingLevel {
    /// Classifies a Beer-Lambert transmission fraction in `[0, 1]`.
    #[must_use]
    pub fn from_transmission(fraction: f64) -> Self {
        if fraction >= 0.70 {
            Self::Exposed
        } else if fraction >= 0.30 {
            Self::Weak
        } else if fraction >= 0.05 {
            Self::Moderate
        } else {
            Self::Strong
        }
    }
}

/// Ultraviolet radiative state at a cell.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UvState {
    /// Top-of-atmosphere UV irradiance ($\mathrm{W\,m^{-2}}$).
    pub toa_uv_wm2: f64,
    /// Surface UV irradiance after atmospheric absorption ($\mathrm{W\,m^{-2}}$).
    pub surface_uv_wm2: f64,
    /// Beer-Lambert transmission fraction in `(0, 1]`.
    pub transmission_fraction: f64,
    /// Qualitative shielding classification.
    pub shielding_level: UvShieldingLevel,
}

impl Default for UvState {
    fn default() -> Self {
        Self {
            toa_uv_wm2: 0.0,
            surface_uv_wm2: 0.0,
            transmission_fraction: 1.0,
            shielding_level: UvShieldingLevel::Exposed,
        }
    }
}

/// Complete physical and chemical environment state of one grid cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnvState {
    /// Atmospheric gas composition.
    pub atmosphere: Atmosphere,
    /// Labile organic detritus / biomass pool available to heterotrophs and mineralization.
    pub organic_matter: PositiveF64,
    /// Cell temperature in kelvin.
    pub temperature_k: f64,
    /// Normalized photosynthetically active light in `[0, 1]`.
    pub light: f64,
    /// Surface ultraviolet state modulated by ozone.
    pub uv: UvState,
    /// Derived surface pressure, air density, and scale height.
    pub pressure: AmbientPressure,
    /// Derived horizontal wind vector.
    pub wind: WindVector,
    /// Static surface cover, ruggedness, shelter, and hydrothermal vent fluxes.
    pub terrain: TerrainProfile,
}

impl EnvState {
    /// Creates a cell environment sized for `custom_gas_count` custom gases.
    #[must_use]
    pub fn with_custom_gas_count(custom_gas_count: usize, temperature_k: f64, light: f64) -> Self {
        Self {
            atmosphere: Atmosphere::zeroed(custom_gas_count),
            organic_matter: PositiveF64::ZERO,
            temperature_k,
            light,
            uv: UvState::default(),
            pressure: AmbientPressure::default(),
            wind: WindVector::ZERO,
            terrain: TerrainProfile::default(),
        }
    }

    /// Creates a cell environment sized for the seven built-in core gases.
    #[must_use]
    pub fn new(temperature_k: f64, light: f64) -> Self {
        Self::with_custom_gas_count(0, temperature_k, light)
    }

    /// Overwrites `self` from `src` without allocating when capacities match.
    pub fn copy_from(&mut self, src: &Self) {
        self.atmosphere.copy_from(&src.atmosphere);
        self.organic_matter = src.organic_matter;
        self.temperature_k = src.temperature_k;
        self.light = src.light;
        self.uv = src.uv;
        self.pressure = src.pressure;
        self.wind = src.wind;
        self.terrain = src.terrain;
    }

    /// Reads the concentration of `gas`.
    #[must_use]
    #[inline]
    pub fn gas(&self, gas: GasKey) -> PositiveF64 {
        self.atmosphere.get(gas)
    }

    /// Sets the concentration of `gas`.
    #[inline]
    pub fn set_gas(&mut self, gas: GasKey, amount: PositiveF64) {
        self.atmosphere.set(gas, amount);
    }

    /// Total atmospheric gas mass summed in canonical [`GasKey`] order.
    #[must_use]
    pub fn total_gas_mass(&self) -> f64 {
        self.atmosphere.total_mass()
    }
}

impl Default for EnvState {
    fn default() -> Self {
        Self::new(288.0, 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_mass_sums_builtin_and_custom_gases() {
        let mut reg = GasRegistry::with_defaults();
        let ar = reg
            .register(GasDef {
                symbol: "Ar".into(),
                name: "Argon".into(),
                molar_mass_kg: 0.039_948,
                greenhouse_factor: 0.0,
                uv_absorption: 0.0,
                relative_diffusivity: 0.9,
            })
            .unwrap();
        let he = reg
            .register(GasDef {
                symbol: "He".into(),
                name: "Helium".into(),
                molar_mass_kg: 0.004_002_6,
                greenhouse_factor: 0.0,
                uv_absorption: 0.0,
                relative_diffusivity: 2.5,
            })
            .unwrap();

        let mut env = EnvState::with_custom_gas_count(reg.custom_len(), 288.0, 0.5);
        env.set_gas(GasKey::O2, PositiveF64::new(2.0));
        env.set_gas(GasKey::H2, PositiveF64::new(0.5));
        env.set_gas(ar, PositiveF64::new(1.0));
        env.set_gas(he, PositiveF64::new(0.25));
        assert!((env.total_gas_mass() - 3.75).abs() < 1e-12);
    }

    #[test]
    fn duplicate_gas_symbol_is_rejected() {
        let mut reg = GasRegistry::with_defaults();
        let err = reg.register(GasDef {
            symbol: "O2".into(),
            name: "Duplicate".into(),
            molar_mass_kg: 0.032,
            greenhouse_factor: 0.0,
            uv_absorption: 0.0,
            relative_diffusivity: 1.0,
        });
        assert!(err.is_err());
    }

    #[test]
    fn terrain_cover_and_traversability_normalize_cleanly() {
        let cover = SurfaceCover {
            deep_water: 1.0,
            shallow_water: 1.0,
            lowland: 2.0,
            highland: 0.0,
            alpine: 0.0,
        }
        .normalized();
        assert!((cover.water_fraction() - 0.5).abs() < 1e-12);
        assert!((cover.land_fraction() - 0.5).abs() < 1e-12);

        let steep = TerrainProfile {
            surface_cover: SurfaceCover {
                alpine: 1.0,
                ..SurfaceCover::flat_lowland()
            },
            unevenness: UnevennessHistogram {
                flat: 0.0,
                rolling: 0.0,
                rugged: 0.0,
                steep: 1.0,
            },
            ..TerrainProfile::flat_lowland()
        };
        assert!(steep.traversability() < 0.2);
    }
}
