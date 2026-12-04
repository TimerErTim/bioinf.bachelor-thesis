//! Post-hoc functional guild classification and biodiversity summaries.
//!
//! This module operates strictly on finalized [`World`] snapshots or [`TraitVector`]
//! centroids after simulation steps; it is never invoked inside simulation ticks.

use pbma_core::World;
use pbma_core::model::{CoreTraits, TraitVector};
use serde::{Deserialize, Serialize};

/// Emergent ecological functional guilds inferred purely from continuous
/// coordinates in the 13-axis universal trait manifold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FunctionalGuild {
    /// Anaerobic chemotrophic microbes (`log_body_mass < -6.0`, low `aerobic_redox`).
    AnaerobicChemotroph,
    /// Anoxygenic phototrophic microbes (`phototrophy_effort >= 0.15`, low `aerobic_redox`).
    AnoxygenicPhototroph,
    /// Oxygenic water-splitting phototrophs (`phototrophy_effort >= 0.15`, high `aerobic_redox`).
    OxygenicPhototroph,
    /// Microbial heterotrophs/decomposers (`log_body_mass < -6.0`, heterotrophy-dominated).
    MicrobialHeterotroph,
    /// Aquatic macrofauna (`log_body_mass >= -6.0`, `medium_affinity <= 0.0`).
    AquaticMacrofauna,
    /// Terrestrial macrofauna (`log_body_mass >= -6.0`, `medium_affinity > 0.0`).
    TerrestrialMacrofauna,
    /// Endothermic gliders/fliers (`log_body_mass >= -6.0`, `medium_affinity > 0.2`,
    /// active `endothermy_effort`, `surface_exchange`, and aerodynamic `glide_factor`).
    EndothermicFlier,
}

impl FunctionalGuild {
    /// All seven functional guilds in canonical order.
    pub const ALL: [Self; 7] = [
        Self::AnaerobicChemotroph,
        Self::AnoxygenicPhototroph,
        Self::OxygenicPhototroph,
        Self::MicrobialHeterotroph,
        Self::AquaticMacrofauna,
        Self::TerrestrialMacrofauna,
        Self::EndothermicFlier,
    ];

    /// Short canonical identifier string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AnaerobicChemotroph => "anaerobic_chemotroph",
            Self::AnoxygenicPhototroph => "anoxygenic_phototroph",
            Self::OxygenicPhototroph => "oxygenic_phototroph",
            Self::MicrobialHeterotroph => "microbial_heterotroph",
            Self::AquaticMacrofauna => "aquatic_macrofauna",
            Self::TerrestrialMacrofauna => "terrestrial_macrofauna",
            Self::EndothermicFlier => "endothermic_flier",
        }
    }
}

/// Pure post-hoc classifier mapping continuous traits to [`FunctionalGuild`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FunctionalGuildClassifier;

impl FunctionalGuildClassifier {
    /// Classifies a continuous [`TraitVector`] into a post-hoc [`FunctionalGuild`].
    #[must_use]
    pub fn classify(traits: &TraitVector) -> FunctionalGuild {
        Self::classify_core(&traits.core)
    }

    /// Classifies effective [`CoreTraits`] into a post-hoc [`FunctionalGuild`].
    #[must_use]
    pub fn classify_core(c: &CoreTraits) -> FunctionalGuild {
        if c.log_body_mass >= -6.0 {
            let glide = c.glide_factor(1.225, 9.80665);
            if c.medium_affinity > 0.2
                && c.endothermy_effort >= 0.22
                && c.surface_exchange >= 0.22
                && c.locomotor_power >= 0.22
                && glide >= 0.08
            {
                return FunctionalGuild::EndothermicFlier;
            }
            if c.medium_affinity > 0.0 {
                return FunctionalGuild::TerrestrialMacrofauna;
            }
            return FunctionalGuild::AquaticMacrofauna;
        }

        let oxr = c.aerobic_redox.clamp(0.0, 1.0);
        let chm = c.chemotrophy_effort.clamp(0.0, 1.0);
        let pht = c.phototrophy_effort.clamp(0.0, 1.0);
        let het = c.heterotrophy_effort.clamp(0.0, 1.0);
        let aph = pht * (1.0 - oxr);
        let oph = pht * oxr.powf(0.20);

        if pht >= 0.15 && pht >= chm && pht >= het {
            if oxr >= 0.35 && oph >= aph {
                FunctionalGuild::OxygenicPhototroph
            } else {
                FunctionalGuild::AnoxygenicPhototroph
            }
        } else if het > chm && het >= 0.15 {
            FunctionalGuild::MicrobialHeterotroph
        } else {
            FunctionalGuild::AnaerobicChemotroph
        }
    }

    /// Summarizes guild biomass totals and deme counts across a [`World`] snapshot.
    #[must_use]
    pub fn summarize_world(world: &World) -> GuildSummary {
        let mut summary = GuildSummary::default();
        for cell in world.cells() {
            for (sid, pop) in &cell.populations {
                let amt = pop.amount.value();
                if amt <= 0.0 {
                    continue;
                }
                let Ok(sp) = world.registry().get(*sid) else {
                    continue;
                };
                let eff_core = sp
                    .traits
                    .effective_core(&pop.trait_mean_offset, world.trait_schema());
                let guild = Self::classify_core(&eff_core);
                let idx = guild as usize;
                summary.biomass[idx] += amt;
                summary.deme_counts[idx] += 1;
                summary.total_biomass += amt;
            }
        }
        summary
    }
}

/// Aggregated biomass and deme distribution across [`FunctionalGuild::ALL`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GuildSummary {
    /// Total biomass per guild indexed by `guild as usize`.
    pub biomass: [f64; 7],
    /// Occupied cell-deme counts per guild indexed by `guild as usize`.
    pub deme_counts: [usize; 7],
    /// Total living biomass summed across all guilds.
    pub total_biomass: f64,
}

impl GuildSummary {
    /// Returns biomass in `guild`.
    #[must_use]
    pub const fn biomass_of(&self, guild: FunctionalGuild) -> f64 {
        self.biomass[guild as usize]
    }

    /// Returns fraction of total biomass in `guild` (`0.0` if world is empty).
    #[must_use]
    pub fn fraction_of(&self, guild: FunctionalGuild) -> f64 {
        if self.total_biomass > 0.0 {
            self.biomass[guild as usize] / self.total_biomass
        } else {
            0.0
        }
    }

    /// Returns occupied deme count in `guild`.
    #[must_use]
    pub const fn deme_count_of(&self, guild: FunctionalGuild) -> usize {
        self.deme_counts[guild as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbma_core::model::CoreTrait;

    #[test]
    fn classifies_all_seven_guilds_cleanly() {
        let chemo = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -12.5)
            .with(CoreTrait::ChemotrophyEffort.into(), 0.75)
            .with(CoreTrait::AerobicRedox.into(), 0.05);
        assert_eq!(
            FunctionalGuildClassifier::classify(&chemo),
            FunctionalGuild::AnaerobicChemotroph
        );

        let anoxy = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -12.0)
            .with(CoreTrait::PhototrophyEffort.into(), 0.75)
            .with(CoreTrait::AerobicRedox.into(), 0.05);
        assert_eq!(
            FunctionalGuildClassifier::classify(&anoxy),
            FunctionalGuild::AnoxygenicPhototroph
        );

        let cyano = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -11.5)
            .with(CoreTrait::PhototrophyEffort.into(), 0.80)
            .with(CoreTrait::AerobicRedox.into(), 0.85);
        assert_eq!(
            FunctionalGuildClassifier::classify(&cyano),
            FunctionalGuild::OxygenicPhototroph
        );

        let hetero = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -11.5)
            .with(CoreTrait::HeterotrophyEffort.into(), 0.80)
            .with(CoreTrait::AerobicRedox.into(), 0.85);
        assert_eq!(
            FunctionalGuildClassifier::classify(&hetero),
            FunctionalGuild::MicrobialHeterotroph
        );

        let fish = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -0.5)
            .with(CoreTrait::MediumAffinity.into(), -0.8);
        assert_eq!(
            FunctionalGuildClassifier::classify(&fish),
            FunctionalGuild::AquaticMacrofauna
        );

        let saurian = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), 0.5)
            .with(CoreTrait::MediumAffinity.into(), 0.8);
        assert_eq!(
            FunctionalGuildClassifier::classify(&saurian),
            FunctionalGuild::TerrestrialMacrofauna
        );

        let flier = TraitVector::default()
            .with(CoreTrait::LogBodyMass.into(), -1.2)
            .with(CoreTrait::MediumAffinity.into(), 0.85)
            .with(CoreTrait::EndothermyEffort.into(), 0.65)
            .with(CoreTrait::SurfaceExchange.into(), 0.85)
            .with(CoreTrait::LocomotorPower.into(), 0.85);
        assert_eq!(
            FunctionalGuildClassifier::classify(&flier),
            FunctionalGuild::EndothermicFlier
        );
    }
}
