//! Species definitions, domain trait enums, extensible trait schema, and trait vectors.

use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Stable identifier for a species within one simulation run.
///
/// Issued by the species registry in `pbma-core`; generations make stale
/// ids detectable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SpeciesId {
    /// Underlying slotmap key raw representation.
    pub raw: u64,
}

impl SpeciesId {
    /// Wraps a slotmap key into a species id.
    #[must_use]
    pub fn from_key(key: slotmap::DefaultKey) -> Self {
        Self {
            raw: slotmap::Key::data(&key).as_ffi(),
        }
    }

    /// Rebuilds the slotmap key from the raw representation.
    #[must_use]
    pub fn to_key(self) -> slotmap::DefaultKey {
        slotmap::DefaultKey::from(slotmap::KeyData::from_ffi(self.raw))
    }
}

impl From<slotmap::DefaultKey> for SpeciesId {
    fn from(key: slotmap::DefaultKey) -> Self {
        Self::from_key(key)
    }
}

impl From<SpeciesId> for slotmap::DefaultKey {
    fn from(id: SpeciesId) -> Self {
        id.to_key()
    }
}

/// Universal continuous biophysical, metabolic, and biomechanical trait dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CoreTrait {
    /// Base-10 logarithm of individual body mass in kg (`"lbm"`, `-12.0` $\approx 1\ \mathrm{pg}$).
    LogBodyMass,
    /// Preferred temperature in kelvin (`"ot"`).
    OptimalTemperatureK,
    /// Temperature tolerance width in kelvin (`"tt"`).
    TemperatureToleranceK,
    /// Active metabolic thermoregulation / endothermy effort in `[0, 1]` (`"end"`).
    EndothermyEffort,
    /// Inorganic / lithotrophic chemotrophy effort in `[0, 1]` (`"chm"`).
    ChemotrophyEffort,
    /// Solar phototrophy effort in `[0, 1]` (`"pht"`).
    PhototrophyEffort,
    /// Organic detritus heterotrophy effort in `[0, 1]` (`"het"`).
    HeterotrophyEffort,
    /// Active predation effort in `[0, 1]` (`"prd"`).
    PredationEffort,
    /// Aerobic vs. anaerobic redox coupling in `[0, 1]` (`"oxr"`).
    AerobicRedox,
    /// Structural, pigment/UV, and ROS/armor defense investment in `[0, 1]` (`"def"`).
    DefenseInvestment,
    /// Relative surface exchange / appendage area investment in `[0, 1]` (`"srf"`).
    SurfaceExchange,
    /// Active locomotor power investment in `[0, 1]` (`"loc"`).
    LocomotorPower,
    /// Habitat medium affinity in `[-1, 1]` (`-1` = aquatic, `+1` = terrestrial/aerial) (`"med"`).
    MediumAffinity,
}

impl CoreTrait {
    /// All thirteen universal core traits in canonical deterministic order.
    pub const ALL: [Self; 13] = [
        Self::LogBodyMass,
        Self::OptimalTemperatureK,
        Self::TemperatureToleranceK,
        Self::EndothermyEffort,
        Self::ChemotrophyEffort,
        Self::PhototrophyEffort,
        Self::HeterotrophyEffort,
        Self::PredationEffort,
        Self::AerobicRedox,
        Self::DefenseInvestment,
        Self::SurfaceExchange,
        Self::LocomotorPower,
        Self::MediumAffinity,
    ];

    /// Short canonical key used in taxon descriptors and serialized traces.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::LogBodyMass => "lbm",
            Self::OptimalTemperatureK => "ot",
            Self::TemperatureToleranceK => "tt",
            Self::EndothermyEffort => "end",
            Self::ChemotrophyEffort => "chm",
            Self::PhototrophyEffort => "pht",
            Self::HeterotrophyEffort => "het",
            Self::PredationEffort => "prd",
            Self::AerobicRedox => "oxr",
            Self::DefenseInvestment => "def",
            Self::SurfaceExchange => "srf",
            Self::LocomotorPower => "loc",
            Self::MediumAffinity => "med",
        }
    }

    /// Human-readable description.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::LogBodyMass => "Log10 body mass (kg)",
            Self::OptimalTemperatureK => "Optimal temperature (K)",
            Self::TemperatureToleranceK => "Temperature tolerance width (K)",
            Self::EndothermyEffort => "Endothermy thermoregulation effort",
            Self::ChemotrophyEffort => "Chemotrophy effort",
            Self::PhototrophyEffort => "Phototrophy effort",
            Self::HeterotrophyEffort => "Heterotrophy effort",
            Self::PredationEffort => "Predation effort",
            Self::AerobicRedox => "Aerobic redox coupling",
            Self::DefenseInvestment => "Defense investment (armor/UV/ROS)",
            Self::SurfaceExchange => "Surface exchange & appendage area",
            Self::LocomotorPower => "Locomotor power",
            Self::MediumAffinity => "Medium affinity (-1 aquatic .. +1 terrestrial)",
        }
    }

    /// Default baseline value.
    #[must_use]
    pub const fn default_value(self) -> f64 {
        match self {
            Self::LogBodyMass => -12.0,
            Self::OptimalTemperatureK => 288.0,
            Self::TemperatureToleranceK => 12.0,
            Self::EndothermyEffort => 0.0,
            Self::ChemotrophyEffort => 0.0,
            Self::PhototrophyEffort => 0.0,
            Self::HeterotrophyEffort => 0.0,
            Self::PredationEffort => 0.0,
            Self::AerobicRedox => 0.05,
            Self::DefenseInvestment => 0.1,
            Self::SurfaceExchange => 0.05,
            Self::LocomotorPower => 0.05,
            Self::MediumAffinity => -0.8,
        }
    }

    /// Valid inclusive range `(min, max)` for clamping evolved traits.
    #[must_use]
    pub const fn bounds(self) -> (f64, f64) {
        match self {
            Self::LogBodyMass => (-15.0, 5.0),
            Self::OptimalTemperatureK => (180.0, 400.0),
            Self::TemperatureToleranceK => (1.5, 60.0),
            Self::MediumAffinity => (-1.0, 1.0),
            Self::EndothermyEffort
            | Self::ChemotrophyEffort
            | Self::PhototrophyEffort
            | Self::HeterotrophyEffort
            | Self::PredationEffort
            | Self::AerobicRedox
            | Self::DefenseInvestment
            | Self::SurfaceExchange
            | Self::LocomotorPower => (0.0, 1.0),
        }
    }

    /// Characteristic normalization scale for finite differences, variances, and
    /// trait-space distances.
    #[must_use]
    pub const fn distance_scale(self) -> f64 {
        match self {
            Self::LogBodyMass => 3.0,
            Self::OptimalTemperatureK => 30.0,
            Self::TemperatureToleranceK => 15.0,
            Self::EndothermyEffort
            | Self::ChemotrophyEffort
            | Self::PhototrophyEffort
            | Self::HeterotrophyEffort
            | Self::PredationEffort
            | Self::AerobicRedox
            | Self::DefenseInvestment
            | Self::SurfaceExchange
            | Self::LocomotorPower
            | Self::MediumAffinity => 1.0,
        }
    }

    /// Whether this trait represents a structural pathway/investment eligible for
    /// rare innovation jump mutations.
    #[must_use]
    pub const fn is_structural_pathway(self) -> bool {
        !matches!(
            self,
            Self::OptimalTemperatureK | Self::TemperatureToleranceK
        )
    }

    /// Builds default [`TraitDef`] metadata for this core trait.
    #[must_use]
    pub fn default_def(self) -> TraitDef {
        let (min_value, max_value) = self.bounds();
        TraitDef {
            key: self.key().into(),
            description: self.description().into(),
            default_value: self.default_value(),
            min_value,
            max_value,
            distance_scale: self.distance_scale(),
        }
    }
}

/// Identifier for a runtime-registered custom trait beyond [`CoreTrait`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CustomTraitId(pub u16);

impl CustomTraitId {
    /// Zero-based index inside custom trait storage.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Unified key addressing either a built-in [`CoreTrait`] or a runtime-registered
/// [`CustomTraitId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TraitKey {
    /// Built-in core trait.
    Core(CoreTrait),
    /// Downstream runtime-registered custom trait.
    Custom(CustomTraitId),
}

impl From<CoreTrait> for TraitKey {
    fn from(t: CoreTrait) -> Self {
        Self::Core(t)
    }
}

impl From<CustomTraitId> for TraitKey {
    fn from(id: CustomTraitId) -> Self {
        Self::Custom(id)
    }
}

/// Metadata describing one species trait dimension.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraitDef {
    /// Short deterministic key used in derived taxon identifiers (e.g. `"ot"`).
    pub key: String,
    /// Human-readable description of the trait.
    pub description: String,
    /// Default value assigned when creating baseline trait vectors.
    pub default_value: f64,
    /// Lower validity bound.
    pub min_value: f64,
    /// Upper validity bound.
    pub max_value: f64,
    /// Characteristic normalization scale for distances and mutations.
    pub distance_scale: f64,
}

/// Runtime-extensible schema of species traits.
///
/// Pre-populates all thirteen [`CoreTrait`] dimensions and allows downstream
/// consumers to register additional [`CustomTraitId`] dimensions without
/// modifying `pbma-core`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraitSchema {
    core: [TraitDef; 13],
    custom: Vec<TraitDef>,
}

impl TraitSchema {
    /// Creates a schema pre-populated with all thirteen [`CoreTrait`]s.
    #[must_use]
    pub fn with_defaults() -> Self {
        Self {
            core: CoreTrait::ALL.map(CoreTrait::default_def),
            custom: Vec::new(),
        }
    }

    /// Registers a custom trait dimension and returns its [`TraitKey::Custom`].
    ///
    /// # Errors
    /// Returns [`Error::DuplicateTrait`] if `def.key` already exists, or
    /// [`Error::InvalidParams`] on capacity overflow.
    pub fn register(&mut self, def: TraitDef) -> Result<TraitKey> {
        if self.core.iter().any(|t| t.key == def.key)
            || self.custom.iter().any(|t| t.key == def.key)
        {
            return Err(Error::DuplicateTrait(def.key));
        }
        let id = u16::try_from(self.custom.len())
            .map_err(|_| Error::InvalidParams("custom trait schema capacity exceeded".into()))?;
        self.custom.push(def);
        Ok(TraitKey::Custom(CustomTraitId(id)))
    }

    /// Looks up trait metadata by [`TraitKey`].
    ///
    /// # Errors
    /// Returns [`Error::UnknownTrait`] if a custom trait id is out of bounds.
    pub fn get(&self, key: TraitKey) -> Result<&TraitDef> {
        match key {
            TraitKey::Core(core) => Ok(self.get_core(core)),
            TraitKey::Custom(id) => self.custom.get(id.index()).ok_or(Error::UnknownTrait(key)),
        }
    }

    /// Looks up core trait metadata infallibly.
    #[must_use]
    pub const fn get_core(&self, trait_id: CoreTrait) -> &TraitDef {
        match trait_id {
            CoreTrait::LogBodyMass => &self.core[0],
            CoreTrait::OptimalTemperatureK => &self.core[1],
            CoreTrait::TemperatureToleranceK => &self.core[2],
            CoreTrait::EndothermyEffort => &self.core[3],
            CoreTrait::ChemotrophyEffort => &self.core[4],
            CoreTrait::PhototrophyEffort => &self.core[5],
            CoreTrait::HeterotrophyEffort => &self.core[6],
            CoreTrait::PredationEffort => &self.core[7],
            CoreTrait::AerobicRedox => &self.core[8],
            CoreTrait::DefenseInvestment => &self.core[9],
            CoreTrait::SurfaceExchange => &self.core[10],
            CoreTrait::LocomotorPower => &self.core[11],
            CoreTrait::MediumAffinity => &self.core[12],
        }
    }

    /// Finds a trait key by its short key string.
    #[must_use]
    pub fn by_key(&self, key: &str) -> Option<TraitKey> {
        for t in CoreTrait::ALL {
            if self.get_core(t).key == key {
                return Some(TraitKey::Core(t));
            }
        }
        self.custom
            .iter()
            .position(|t| t.key == key)
            .map(|i| TraitKey::Custom(CustomTraitId(i as u16)))
    }

    /// Total number of registered traits (core + custom).
    #[must_use]
    pub fn len(&self) -> usize {
        CoreTrait::ALL.len() + self.custom.len()
    }

    /// Number of runtime-registered custom traits.
    #[must_use]
    pub fn custom_len(&self) -> usize {
        self.custom.len()
    }

    /// Always `false` since core traits are always present.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// Iterates `(TraitKey, &TraitDef)` in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = (TraitKey, &TraitDef)> {
        CoreTrait::ALL
            .into_iter()
            .map(|t| (TraitKey::Core(t), self.get_core(t)))
            .chain(
                self.custom
                    .iter()
                    .enumerate()
                    .map(|(i, def)| (TraitKey::Custom(CustomTraitId(i as u16)), def)),
            )
    }

    /// Iterates all [`TraitKey`] values in canonical order.
    pub fn keys(&self) -> impl Iterator<Item = TraitKey> {
        CoreTrait::ALL
            .into_iter()
            .map(TraitKey::Core)
            .chain((0..self.custom.len()).map(|i| TraitKey::Custom(CustomTraitId(i as u16))))
    }

    /// Builds a default [`TraitVector`] matching all entries in this schema.
    #[must_use]
    pub fn default_traits(&self) -> TraitVector {
        TraitVector {
            core: CoreTraits::default(),
            custom: self.custom.iter().map(|d| d.default_value).collect(),
        }
    }

    /// Builds a zeroed [`TraitVector`] sized for this schema (useful for offsets/variances).
    #[must_use]
    pub fn zeroed_traits(&self) -> TraitVector {
        TraitVector::zeroed(self.custom.len())
    }
}

impl Default for TraitSchema {
    fn default() -> Self {
        Self::with_defaults()
    }
}

/// Concrete named struct holding all thirteen universal core biological traits.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoreTraits {
    /// Base-10 logarithm of individual body mass in kg (`-12.0` $\approx 1\ \mathrm{pg}$).
    pub log_body_mass: f64,
    /// Preferred temperature in kelvin.
    pub optimal_temperature_k: f64,
    /// Temperature tolerance width in kelvin.
    pub temperature_tolerance_k: f64,
    /// Metabolic thermoregulation / endothermy effort in `[0, 1]`.
    pub endothermy_effort: f64,
    /// Inorganic / lithotrophic chemotrophy effort in `[0, 1]`.
    pub chemotrophy_effort: f64,
    /// Solar phototrophy effort in `[0, 1]`.
    pub phototrophy_effort: f64,
    /// Organic detritus heterotrophy effort in `[0, 1]`.
    pub heterotrophy_effort: f64,
    /// Active predation effort in `[0, 1]`.
    pub predation_effort: f64,
    /// Aerobic vs. anaerobic redox coupling in `[0, 1]`.
    pub aerobic_redox: f64,
    /// Structural, pigment/UV, and ROS/armor defense investment in `[0, 1]`.
    pub defense_investment: f64,
    /// Relative surface exchange / appendage area investment in `[0, 1]`.
    pub surface_exchange: f64,
    /// Active locomotor power in `[0, 1]`.
    pub locomotor_power: f64,
    /// Habitat medium affinity in `[-1, 1]` (`-1` aquatic .. `+1` terrestrial/aerial).
    pub medium_affinity: f64,
}

impl CoreTraits {
    /// All-zero core trait struct (for offsets and variances).
    pub const ZERO: Self = Self {
        log_body_mass: 0.0,
        optimal_temperature_k: 0.0,
        temperature_tolerance_k: 0.0,
        endothermy_effort: 0.0,
        chemotrophy_effort: 0.0,
        phototrophy_effort: 0.0,
        heterotrophy_effort: 0.0,
        predation_effort: 0.0,
        aerobic_redox: 0.0,
        defense_investment: 0.0,
        surface_exchange: 0.0,
        locomotor_power: 0.0,
        medium_affinity: 0.0,
    };

    /// Reads one [`CoreTrait`] value.
    #[must_use]
    #[inline]
    pub const fn get(&self, key: CoreTrait) -> f64 {
        match key {
            CoreTrait::LogBodyMass => self.log_body_mass,
            CoreTrait::OptimalTemperatureK => self.optimal_temperature_k,
            CoreTrait::TemperatureToleranceK => self.temperature_tolerance_k,
            CoreTrait::EndothermyEffort => self.endothermy_effort,
            CoreTrait::ChemotrophyEffort => self.chemotrophy_effort,
            CoreTrait::PhototrophyEffort => self.phototrophy_effort,
            CoreTrait::HeterotrophyEffort => self.heterotrophy_effort,
            CoreTrait::PredationEffort => self.predation_effort,
            CoreTrait::AerobicRedox => self.aerobic_redox,
            CoreTrait::DefenseInvestment => self.defense_investment,
            CoreTrait::SurfaceExchange => self.surface_exchange,
            CoreTrait::LocomotorPower => self.locomotor_power,
            CoreTrait::MediumAffinity => self.medium_affinity,
        }
    }

    /// Sets one [`CoreTrait`] value.
    #[inline]
    pub fn set(&mut self, key: CoreTrait, value: f64) {
        match key {
            CoreTrait::LogBodyMass => self.log_body_mass = value,
            CoreTrait::OptimalTemperatureK => self.optimal_temperature_k = value,
            CoreTrait::TemperatureToleranceK => self.temperature_tolerance_k = value,
            CoreTrait::EndothermyEffort => self.endothermy_effort = value,
            CoreTrait::ChemotrophyEffort => self.chemotrophy_effort = value,
            CoreTrait::PhototrophyEffort => self.phototrophy_effort = value,
            CoreTrait::HeterotrophyEffort => self.heterotrophy_effort = value,
            CoreTrait::PredationEffort => self.predation_effort = value,
            CoreTrait::AerobicRedox => self.aerobic_redox = value,
            CoreTrait::DefenseInvestment => self.defense_investment = value,
            CoreTrait::SurfaceExchange => self.surface_exchange = value,
            CoreTrait::LocomotorPower => self.locomotor_power = value,
            CoreTrait::MediumAffinity => self.medium_affinity = value,
        }
    }

    /// Individual body mass in kilograms ($10^{\text{log\_body\_mass}}$).
    #[must_use]
    #[inline]
    pub fn body_mass_kg(&self) -> f64 {
        10_f64.powf(self.log_body_mass.clamp(-15.0, 5.0))
    }

    /// MTE normalized generation/turnover rate $(M / M_0)^{-0.25}$ with
    /// $M_0 = 10^{-12}\ \mathrm{kg}$ (`log_mass = -12.0`).
    #[must_use]
    #[inline]
    pub fn allometric_generation_rate(log_mass: f64) -> f64 {
        10_f64.powf(-0.25 * (log_mass.clamp(-15.0, 5.0) + 12.0))
    }

    /// Continuous aerodynamic lift/glide factor in `[0, 1)` derived from
    /// `10^log_body_mass`, `surface_exchange`, `locomotor_power`, `air_density`,
    /// `gravity`, and terrestrial/aerial gating `((medium_affinity + 0.2) / 1.2).clamp(0.0, 1.0)`.
    #[must_use]
    pub fn glide_factor(&self, air_density_kg_m3: f64, gravity_ms2: f64) -> f64 {
        let aerial_gate = ((self.medium_affinity + 0.2) / 1.2).clamp(0.0, 1.0);
        let srf = self.surface_exchange.clamp(0.0, 1.0);
        if aerial_gate <= 0.0 || srf <= 0.0 {
            return 0.0;
        }
        let mass_kg = 10_f64.powf(self.log_body_mass.clamp(-15.0, 5.0)).max(1e-15);
        let wing_loading_inv =
            (srf * 2.0 * air_density_kg_m3.max(0.0)) / (mass_kg * gravity_ms2.max(0.1));
        let active_power = 0.2 + 0.8 * self.locomotor_power.clamp(0.0, 1.0);
        let x = wing_loading_inv * active_power * aerial_gate;
        let x2 = x * x;
        x2 / (x2 + 1.0)
    }
}

impl Default for CoreTraits {
    fn default() -> Self {
        Self {
            log_body_mass: CoreTrait::LogBodyMass.default_value(),
            optimal_temperature_k: CoreTrait::OptimalTemperatureK.default_value(),
            temperature_tolerance_k: CoreTrait::TemperatureToleranceK.default_value(),
            endothermy_effort: CoreTrait::EndothermyEffort.default_value(),
            chemotrophy_effort: CoreTrait::ChemotrophyEffort.default_value(),
            phototrophy_effort: CoreTrait::PhototrophyEffort.default_value(),
            heterotrophy_effort: CoreTrait::HeterotrophyEffort.default_value(),
            predation_effort: CoreTrait::PredationEffort.default_value(),
            aerobic_redox: CoreTrait::AerobicRedox.default_value(),
            defense_investment: CoreTrait::DefenseInvestment.default_value(),
            surface_exchange: CoreTrait::SurfaceExchange.default_value(),
            locomotor_power: CoreTrait::LocomotorPower.default_value(),
            medium_affinity: CoreTrait::MediumAffinity.default_value(),
        }
    }
}

/// Complete extensible trait vector: named [`CoreTraits`] plus optional custom slots.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TraitVector {
    /// Built-in core biological traits.
    pub core: CoreTraits,
    /// Runtime-registered custom trait dimensions.
    pub custom: Vec<f64>,
}

impl TraitVector {
    /// Creates an all-zero trait vector (for mean offsets and variances).
    #[must_use]
    pub fn zeroed(custom_count: usize) -> Self {
        Self {
            core: CoreTraits::ZERO,
            custom: if custom_count > 0 {
                vec![0.0; custom_count]
            } else {
                Vec::new()
            },
        }
    }

    /// Creates a baseline standing trait variance vector for newly seeded populations.
    #[must_use]
    pub fn default_standing_variance(custom_count: usize) -> Self {
        let mut out = Self::zeroed(custom_count);
        for t in CoreTrait::ALL {
            let s = t.distance_scale();
            let v = match t {
                CoreTrait::OptimalTemperatureK => 4.0,
                CoreTrait::TemperatureToleranceK => 1.0,
                _ => 0.006 * s * s,
            };
            out.core.set(t, v);
        }
        out.custom.fill(0.005);
        out
    }

    /// Overwrites `self` from `src` without heap allocation when capacities match.
    pub fn copy_from(&mut self, src: &Self) {
        self.core = src.core;
        self.custom.clear();
        self.custom.extend_from_slice(&src.custom);
    }

    /// Reads trait `key`, returning `0.0` if a custom trait is absent.
    #[must_use]
    #[inline]
    pub fn get(&self, key: TraitKey) -> f64 {
        match key {
            TraitKey::Core(core) => self.core.get(core),
            TraitKey::Custom(id) => self.custom.get(id.index()).copied().unwrap_or(0.0),
        }
    }

    /// Sets trait `key`, extending custom storage if needed.
    #[inline]
    pub fn set(&mut self, key: TraitKey, value: f64) {
        match key {
            TraitKey::Core(core) => self.core.set(core, value),
            TraitKey::Custom(id) => {
                let idx = id.index();
                if idx >= self.custom.len() {
                    self.custom.resize(idx + 1, 0.0);
                }
                self.custom[idx] = value;
            }
        }
    }

    /// Fluent helper setting trait `key` and returning `self`.
    #[must_use]
    pub fn with(mut self, key: TraitKey, value: f64) -> Self {
        self.set(key, value);
        self
    }

    /// Computes `self + offset` into `out` without allocating when capacities match,
    /// clamping to `schema` bounds.
    pub fn add_offset_into(&self, offset: &Self, schema: &TraitSchema, out: &mut Self) {
        for t in CoreTrait::ALL {
            let def = schema.get_core(t);
            let sum = (self.core.get(t) + offset.core.get(t)).clamp(def.min_value, def.max_value);
            out.core.set(t, sum);
        }
        let custom_len = self.custom.len().max(offset.custom.len());
        out.custom.resize(custom_len, 0.0);
        for (i, slot) in out.custom.iter_mut().enumerate() {
            let base = self.custom.get(i).copied().unwrap_or(0.0);
            let off = offset.custom.get(i).copied().unwrap_or(0.0);
            let key = TraitKey::Custom(CustomTraitId(i as u16));
            if let Ok(def) = schema.get(key) {
                *slot = (base + off).clamp(def.min_value, def.max_value);
            } else {
                *slot = base + off;
            }
        }
    }

    /// Computes effective [`CoreTraits`] (`self.core + offset.core`) clamped to
    /// `schema` bounds completely on the stack (zero heap allocation).
    #[must_use]
    pub fn effective_core(&self, offset: &Self, schema: &TraitSchema) -> CoreTraits {
        let mut out = CoreTraits::ZERO;
        for t in CoreTrait::ALL {
            let def = schema.get_core(t);
            let sum = (self.core.get(t) + offset.core.get(t)).clamp(def.min_value, def.max_value);
            out.set(t, sum);
        }
        out
    }

    /// Computes one effective trait value `self.get(key) + offset.get(key)`
    /// clamped to `schema` bounds without allocating.
    #[must_use]
    #[inline]
    pub fn effective_trait(&self, offset: &Self, key: TraitKey, schema: &TraitSchema) -> f64 {
        let sum = self.get(key) + offset.get(key);
        match schema.get(key) {
            Ok(def) => sum.clamp(def.min_value, def.max_value),
            Err(_) => sum,
        }
    }

    /// Scale-normalized RMS trait distance directly between two `(base, offset)`
    /// pairs without allocating intermediate [`TraitVector`]s.
    #[must_use]
    pub fn effective_weighted_distance(
        base_a: &Self,
        off_a: &Self,
        base_b: &Self,
        off_b: &Self,
        schema: &TraitSchema,
    ) -> f64 {
        let mut sq_sum = 0.0;
        let mut count = 0usize;
        for t in CoreTrait::ALL {
            let def = schema.get_core(t);
            let va = (base_a.core.get(t) + off_a.core.get(t)).clamp(def.min_value, def.max_value);
            let vb = (base_b.core.get(t) + off_b.core.get(t)).clamp(def.min_value, def.max_value);
            let d = (va - vb) / def.distance_scale.max(1e-6);
            sq_sum += d * d;
            count += 1;
        }
        let custom_len = schema.custom_len();
        for i in 0..custom_len {
            let key = TraitKey::Custom(CustomTraitId(i as u16));
            let va = base_a.effective_trait(off_a, key, schema);
            let vb = base_b.effective_trait(off_b, key, schema);
            let scale = schema
                .get(key)
                .map_or(1.0, |def| def.distance_scale.max(1e-6));
            let d = (va - vb) / scale;
            sq_sum += d * d;
            count += 1;
        }
        (sq_sum / count.max(1) as f64).sqrt() * (count as f64).sqrt() * 0.5
    }

    /// Clamps all trait dimensions to valid bounds defined in `schema`.
    pub fn clamp_valid(&mut self, schema: &TraitSchema) {
        for t in CoreTrait::ALL {
            let def = schema.get_core(t);
            let v = self.core.get(t).clamp(def.min_value, def.max_value);
            self.core.set(t, v);
        }
        for (i, v) in self.custom.iter_mut().enumerate() {
            if let Ok(def) = schema.get(TraitKey::Custom(CustomTraitId(i as u16))) {
                *v = v.clamp(def.min_value, def.max_value);
            }
        }
    }

    /// Convex proteome/enzymatic maintenance cost combining per-pathway
    /// specialization ($\sum w_k^\gamma$) and total cellular enzyme budget
    /// ($(\sum w_k)^\gamma$) with $\gamma > 1$.
    ///
    /// Superlinear exponent `gamma` penalizes carrying multiple simultaneous
    /// active investment traits, preventing a zero-cost generalist "Darwinian Demon".
    #[must_use]
    pub fn proteome_cost(&self, gamma: f64) -> f64 {
        let g = gamma.max(1.0);
        let pathways = [
            self.core.chemotrophy_effort.clamp(0.0, 1.0),
            self.core.phototrophy_effort.clamp(0.0, 1.0),
            self.core.heterotrophy_effort.clamp(0.0, 1.0),
            self.core.predation_effort.clamp(0.0, 1.0),
            0.85 * self.core.endothermy_effort.clamp(0.0, 1.0),
            0.25 * self.core.aerobic_redox.clamp(0.0, 1.0),
            0.50 * self.core.defense_investment.clamp(0.0, 1.0),
            0.40 * self.core.surface_exchange.clamp(0.0, 1.0),
            0.65 * self.core.locomotor_power.clamp(0.0, 1.0),
        ];
        let sum_pow: f64 = pathways.iter().map(|w| w.powf(g)).sum();
        let total_sum: f64 = pathways.iter().sum();
        0.35 * sum_pow + 0.65 * total_sum.powf(g)
    }

    /// MTE normalized generation/turnover rate $(M / M_0)^{-0.25}$ scaled from
    /// [`CoreTraits::log_body_mass`].
    #[must_use]
    pub fn allometric_generation_rate(&self) -> f64 {
        CoreTraits::allometric_generation_rate(self.core.log_body_mass)
    }

    /// Continuous aerodynamic lift/glide factor in `[0, 1)` derived from
    /// `10^log_body_mass`, `surface_exchange`, `locomotor_power`, and
    /// `medium_affinity` (no hardcoded `can_fly` flag).
    #[must_use]
    pub fn glide_factor(&self, air_density_kg_m3: f64, gravity_ms2: f64) -> f64 {
        self.core.glide_factor(air_density_kg_m3, gravity_ms2)
    }

    /// Dimensionless scale-normalized RMS trait distance between `self` and `other`.
    #[must_use]
    pub fn weighted_distance(&self, other: &Self, schema: &TraitSchema) -> f64 {
        let mut sq_sum = 0.0;
        let mut count = 0usize;
        for t in CoreTrait::ALL {
            let scale = schema.get_core(t).distance_scale.max(1e-6);
            let d = (self.core.get(t) - other.core.get(t)) / scale;
            sq_sum += d * d;
            count += 1;
        }
        let custom_len = self.custom.len().max(other.custom.len());
        for i in 0..custom_len {
            let a = self.custom.get(i).copied().unwrap_or(0.0);
            let b = other.custom.get(i).copied().unwrap_or(0.0);
            let scale = schema
                .get(TraitKey::Custom(CustomTraitId(i as u16)))
                .map_or(1.0, |def| def.distance_scale.max(1e-6));
            let d = (a - b) / scale;
            sq_sum += d * d;
            count += 1;
        }
        (sq_sum / count.max(1) as f64).sqrt() * (count as f64).sqrt() * 0.5
    }

    /// Derives a canonical taxon descriptor string from trait values.
    #[must_use]
    pub fn taxon(&self, schema: &TraitSchema) -> String {
        let mut out = String::new();
        for (idx, (key, def)) in schema.iter().enumerate() {
            if idx > 0 {
                out.push(';');
            }
            let val = self.get(key);
            let _ = write!(out, "{}:{val:.2}", def.key);
        }
        out
    }

    /// Serializes traits into an `f32` vector in canonical [`TraitSchema`] order.
    #[must_use]
    pub fn to_f32_vec(&self, schema: &TraitSchema) -> Vec<f32> {
        schema.keys().map(|k| self.get(k) as f32).collect()
    }
}

/// Interface implemented by species definitions so downstream consumers can
/// inspect lineages polymorphically.
pub trait SpeciesLike {
    /// Human-readable unique lineage name.
    fn name(&self) -> &str;
    /// Derived canonical taxon descriptor from trait values.
    fn taxon(&self, schema: &TraitSchema) -> String;
    /// Centroid trait vector.
    fn traits(&self) -> &TraitVector;
    /// Mutable centroid trait vector.
    fn traits_mut(&mut self) -> &mut TraitVector;
    /// Parent species id if spawned via evolution.
    fn parent(&self) -> Option<SpeciesId>;
    /// Simulation tick on which this species originated.
    fn spawn_tick(&self) -> u64;
}

/// A species: an evolutionary lineage whose centroid traits anchor local
/// population distributions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Species {
    /// Human-readable name, unique per run.
    pub name: String,
    /// Global centroid trait vector.
    pub traits: TraitVector,
    /// Parent lineage if spawned by speciation.
    pub parent: Option<SpeciesId>,
    /// Tick on which this lineage appeared (`0` for initial species).
    pub spawn_tick: u64,
}

impl Species {
    /// Creates a root species originating at tick `0`.
    #[must_use]
    pub fn new(name: impl Into<String>, traits: TraitVector) -> Self {
        Self {
            name: name.into(),
            traits,
            parent: None,
            spawn_tick: 0,
        }
    }

    /// Creates a variant species descended from `parent` at `spawn_tick`.
    #[must_use]
    pub fn variant(
        name: impl Into<String>,
        traits: TraitVector,
        parent: SpeciesId,
        spawn_tick: u64,
    ) -> Self {
        Self {
            name: name.into(),
            traits,
            parent: Some(parent),
            spawn_tick,
        }
    }
}

impl SpeciesLike for Species {
    fn name(&self) -> &str {
        &self.name
    }

    fn taxon(&self, schema: &TraitSchema) -> String {
        self.traits.taxon(schema)
    }

    fn traits(&self) -> &TraitVector {
        &self.traits
    }

    fn traits_mut(&mut self) -> &mut TraitVector {
        &mut self.traits
    }

    fn parent(&self) -> Option<SpeciesId> {
        self.parent
    }

    fn spawn_tick(&self) -> u64 {
        self.spawn_tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proteome_cost_is_convex_for_generalists() {
        let specialist = TraitVector::default().with(CoreTrait::PhototrophyEffort.into(), 0.8);
        let generalist = TraitVector::default()
            .with(CoreTrait::PhototrophyEffort.into(), 0.4)
            .with(CoreTrait::ChemotrophyEffort.into(), 0.4);
        assert!(specialist.proteome_cost(1.75) > generalist.proteome_cost(1.75));
        let double_generalist = TraitVector::default()
            .with(CoreTrait::PhototrophyEffort.into(), 0.8)
            .with(CoreTrait::ChemotrophyEffort.into(), 0.8);
        assert!(double_generalist.proteome_cost(1.75) > 1.8 * specialist.proteome_cost(1.75));
    }

    #[test]
    fn glide_factor_scales_smoothly_from_aquatic_and_walker_to_flight() {
        let aquatic_microbe = TraitVector::default();
        assert!((aquatic_microbe.glide_factor(1.225, 9.81) - 0.0).abs() < 1e-12);

        let heavy_walker = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), 1.0) // 10 kg
            .with(CoreTrait::SurfaceExchange.into(), 0.25)
            .with(CoreTrait::LocomotorPower.into(), 0.4)
            .with(CoreTrait::MediumAffinity.into(), 0.8);
        let small_glider = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -1.3) // ~50 g
            .with(CoreTrait::SurfaceExchange.into(), 0.9)
            .with(CoreTrait::LocomotorPower.into(), 0.9)
            .with(CoreTrait::MediumAffinity.into(), 0.9);
        assert!(heavy_walker.glide_factor(1.225, 9.81) < 0.01);
        assert!(small_glider.glide_factor(1.225, 9.81) > 0.75);
    }

    #[test]
    fn custom_trait_extends_schema_and_taxon() {
        let mut schema = TraitSchema::with_defaults();
        let salinity = schema
            .register(TraitDef {
                key: "sal".into(),
                description: "Salinity tolerance".into(),
                default_value: 0.5,
                min_value: 0.0,
                max_value: 1.0,
                distance_scale: 1.0,
            })
            .unwrap();
        let mut traits = schema.default_traits();
        traits.set(salinity, 0.95);
        assert!((traits.get(salinity) - 0.95).abs() < 1e-12);
        let taxon = traits.taxon(&schema);
        assert!(taxon.contains("ot:288.00"));
        assert!(taxon.contains("sal:0.95"));
    }
}
