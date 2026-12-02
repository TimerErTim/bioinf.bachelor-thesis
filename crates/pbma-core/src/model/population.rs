//! Population-as-distribution representation, neutral genetic drift loci, and
//! Gaussian-mixture gene flow.

use serde::{Deserialize, Serialize};

use super::quantity::PositiveF64;
use super::species::{CoreTrait, TraitVector};

/// Four selectively neutral genetic loci tracking lineage drift and isolation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct NeutralDrift {
    /// Neutral locus A.
    pub locus_a: f64,
    /// Neutral locus B.
    pub locus_b: f64,
    /// Neutral locus C.
    pub locus_c: f64,
    /// Neutral locus D.
    pub locus_d: f64,
}

impl NeutralDrift {
    /// Zeroed neutral drift state.
    pub const ZERO: Self = Self {
        locus_a: 0.0,
        locus_b: 0.0,
        locus_c: 0.0,
        locus_d: 0.0,
    };

    /// Root-mean-square Euclidean distance between two neutral locus states.
    #[must_use]
    pub fn distance(&self, other: &Self) -> f64 {
        let da = self.locus_a - other.locus_a;
        let db = self.locus_b - other.locus_b;
        let dc = self.locus_c - other.locus_c;
        let dd = self.locus_d - other.locus_d;
        ((da * da + db * db + dc * dc + dd * dd) * 0.25).sqrt()
    }

    /// Biomass-weighted linear mixture `w1 * self + w2 * other` (`w1 + w2 = 1`).
    #[must_use]
    pub fn mix(self, w1: f64, other: Self, w2: f64) -> Self {
        Self {
            locus_a: w1 * self.locus_a + w2 * other.locus_a,
            locus_b: w1 * self.locus_b + w2 * other.locus_b,
            locus_c: w1 * self.locus_c + w2 * other.locus_c,
            locus_d: w1 * self.locus_d + w2 * other.locus_d,
        }
    }
}

/// Local deme of one species inside a grid cell, modeled as a Gaussian trait
/// distribution around the species' global centroid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Population {
    /// Total biomass / individual units in this cell.
    pub amount: PositiveF64,
    /// Local mean shift relative to the species' global centroid traits.
    pub trait_mean_offset: TraitVector,
    /// Local standing phenotypic/genetic variance per trait dimension.
    pub trait_variance: TraitVector,
    /// Neutral genetic drift coordinates accumulated in this deme.
    pub neutral_drift: NeutralDrift,
}

impl Population {
    /// Creates a population with zero local mean offset and zero standing variance.
    #[must_use]
    pub fn new(amount: PositiveF64, custom_trait_count: usize) -> Self {
        Self {
            amount,
            trait_mean_offset: TraitVector::zeroed(custom_trait_count),
            trait_variance: TraitVector::zeroed(custom_trait_count),
            neutral_drift: NeutralDrift::ZERO,
        }
    }

    /// Creates a newly seeded population with baseline standing trait variance.
    #[must_use]
    pub fn seeded(amount: PositiveF64, custom_trait_count: usize) -> Self {
        Self {
            amount,
            trait_mean_offset: TraitVector::zeroed(custom_trait_count),
            trait_variance: TraitVector::default_standing_variance(custom_trait_count),
            neutral_drift: NeutralDrift::ZERO,
        }
    }

    /// Overwrites `self` from `src` without allocating when custom trait capacity matches.
    pub fn copy_from(&mut self, src: &Self) {
        self.amount = src.amount;
        self.trait_mean_offset.copy_from(&src.trait_mean_offset);
        self.trait_variance.copy_from(&src.trait_variance);
        self.neutral_drift = src.neutral_drift;
    }

    /// Mean standing variance across all core trait dimensions (summary metric).
    #[must_use]
    pub fn mean_core_variance(&self) -> f64 {
        let sum: f64 = CoreTrait::ALL
            .into_iter()
            .map(|t| self.trait_variance.core.get(t).max(0.0))
            .sum();
        sum / CoreTrait::ALL.len() as f64
    }

    /// Merges an incoming migrating deme into `self` via exact biomass-weighted
    /// Gaussian-mixture mean and law-of-total-variance:
    ///
    /// - $\mu_{\mathrm{mix}} = w_1 \mu_1 + w_2 \mu_2$
    /// - $\sigma_{\mathrm{mix}}^2 = w_1 (\sigma_1^2 + (\mu_1 - \mu_{\mathrm{mix}})^2) + w_2 (\sigma_2^2 + (\mu_2 - \mu_{\mathrm{mix}})^2)$
    pub fn merge_gene_flow(
        &mut self,
        incoming_amount: PositiveF64,
        incoming_offset: &TraitVector,
        incoming_variance: &TraitVector,
        incoming_drift: &NeutralDrift,
    ) {
        let n2 = incoming_amount.value();
        if n2 <= 0.0 {
            return;
        }
        let n1 = self.amount.value();
        if n1 <= 0.0 {
            self.amount = incoming_amount;
            self.trait_mean_offset.copy_from(incoming_offset);
            self.trait_variance.copy_from(incoming_variance);
            self.neutral_drift = *incoming_drift;
            return;
        }

        let total = n1 + n2;
        let w1 = n1 / total;
        let w2 = n2 / total;

        for t in CoreTrait::ALL {
            let m1 = self.trait_mean_offset.core.get(t);
            let m2 = incoming_offset.core.get(t);
            let v1 = self.trait_variance.core.get(t).max(0.0);
            let v2 = incoming_variance.core.get(t).max(0.0);
            let m_mix = w1 * m1 + w2 * m2;
            let d1 = m1 - m_mix;
            let d2 = m2 - m_mix;
            let v_mix = (w1 * (v1 + d1 * d1) + w2 * (v2 + d2 * d2)).max(0.0);
            self.trait_mean_offset.core.set(t, m_mix);
            self.trait_variance.core.set(t, v_mix);
        }

        let custom_len = self
            .trait_mean_offset
            .custom
            .len()
            .max(incoming_offset.custom.len())
            .max(self.trait_variance.custom.len())
            .max(incoming_variance.custom.len());
        if custom_len > 0 {
            self.trait_mean_offset.custom.resize(custom_len, 0.0);
            self.trait_variance.custom.resize(custom_len, 0.0);
            for i in 0..custom_len {
                let m1 = self.trait_mean_offset.custom[i];
                let m2 = incoming_offset.custom.get(i).copied().unwrap_or(0.0);
                let v1 = self.trait_variance.custom[i].max(0.0);
                let v2 = incoming_variance
                    .custom
                    .get(i)
                    .copied()
                    .unwrap_or(0.0)
                    .max(0.0);
                let m_mix = w1 * m1 + w2 * m2;
                let d1 = m1 - m_mix;
                let d2 = m2 - m_mix;
                self.trait_mean_offset.custom[i] = m_mix;
                self.trait_variance.custom[i] =
                    (w1 * (v1 + d1 * d1) + w2 * (v2 + d2 * d2)).max(0.0);
            }
        }

        self.neutral_drift = self.neutral_drift.mix(w1, *incoming_drift, w2);
        self.amount = PositiveF64::new(total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gene_flow_follows_exact_law_of_total_variance() {
        let mut resident = Population::new(PositiveF64::new(30.0), 0);
        resident
            .trait_mean_offset
            .core
            .set(CoreTrait::OptimalTemperatureK, -2.0);
        resident
            .trait_variance
            .core
            .set(CoreTrait::OptimalTemperatureK, 4.0);

        let mut migrant_offset = TraitVector::zeroed(0);
        migrant_offset.core.set(CoreTrait::OptimalTemperatureK, 6.0);
        let mut migrant_var = TraitVector::zeroed(0);
        migrant_var.core.set(CoreTrait::OptimalTemperatureK, 8.0);
        let migrant_drift = NeutralDrift {
            locus_a: 1.0,
            locus_b: 0.0,
            locus_c: 0.0,
            locus_d: 0.0,
        };

        resident.merge_gene_flow(
            PositiveF64::new(10.0),
            &migrant_offset,
            &migrant_var,
            &migrant_drift,
        );

        assert!((resident.amount.value() - 40.0).abs() < 1e-12);
        // w1 = 0.75, w2 = 0.25 => mean = 0.75*(-2) + 0.25*(6) = 0.0
        assert!(
            resident
                .trait_mean_offset
                .core
                .get(CoreTrait::OptimalTemperatureK)
                .abs()
                < 1e-12
        );
        // var = 0.75*(4 + 4) + 0.25*(8 + 36) = 6 + 11 = 17.0
        assert!(
            (resident
                .trait_variance
                .core
                .get(CoreTrait::OptimalTemperatureK)
                - 17.0)
                .abs()
                < 1e-12
        );
        assert!((resident.neutral_drift.locus_a - 0.25).abs() < 1e-12);
    }
}
