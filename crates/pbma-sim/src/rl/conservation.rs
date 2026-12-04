//! Rule-agnostic physical safeguards for reinforcement-learning ecological
//! controllers.
//!
//! Ensures emergent learned interactions cannot create unbounded free energy or
//! violate mass conservation in trophic biomass transfers.

/// Minimal thermodynamic and stoichiometric conservation floor applied to all
/// RL-generated `env <-> species` and `species <-> species` rates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermodynamicFloor {
    /// Maximum positive per-capita growth rate (energy intake ceiling `E_max`).
    pub max_energy_uptake: f64,
    /// Maximum trophic biomass assimilation efficiency $\eta \le 0.35$.
    pub max_trophic_eta: f64,
    /// Maximum L2 norm budget for policy action vectors.
    pub action_effort_budget: f64,
    /// Basal maintenance floor subtracted from gross uptake.
    pub basal_maintenance: f64,
}

impl ThermodynamicFloor {
    /// Creates a validated thermodynamic floor (`max_trophic_eta` clamped to `<= 0.35`).
    #[must_use]
    pub const fn new(max_energy_uptake: f64, max_trophic_eta: f64) -> Self {
        let eta = if max_trophic_eta > 0.35 {
            0.35
        } else if max_trophic_eta < 0.0 {
            0.0
        } else {
            max_trophic_eta
        };
        let uptake = if max_energy_uptake < 0.01 {
            0.01
        } else {
            max_energy_uptake
        };
        Self {
            max_energy_uptake: uptake,
            max_trophic_eta: eta,
            action_effort_budget: 2.0,
            basal_maintenance: 0.025,
        }
    }

    /// Standard thermodynamic safeguard (`E_max = 0.25`, `eta = 0.35`).
    #[must_use]
    pub const fn standard() -> Self {
        Self::new(0.25, 0.35)
    }

    /// Caps per-capita environmental growth against `max_energy_uptake` and local
    /// available substrate energy, returning `(net_rate, organic_matter_delta)`.
    #[must_use]
    pub fn cap_env_growth(
        &self,
        raw_uptake: f64,
        population_amount: f64,
        available_energy: f64,
    ) -> (f64, f64) {
        let pop = population_amount.max(0.0);
        let eff_pop = pop.max(1e-6);
        let capped_by_substrate = (0.45 * available_energy.max(0.0)) / eff_pop;
        let gross = raw_uptake
            .clamp(0.0, self.max_energy_uptake)
            .min(capped_by_substrate);
        let net_rate = (gross - self.basal_maintenance).clamp(-0.6, self.max_energy_uptake);
        let om_delta = if pop > 0.0 {
            let uptake_loss = -gross * pop * 0.25;
            let death_return = if net_rate < 0.0 {
                (-net_rate).min(1.0) * pop * 0.45
            } else {
                0.0
            };
            uptake_loss + death_return
        } else {
            0.0
        };
        (net_rate, om_delta)
    }

    /// Normalizes an action slice in place so its L2 norm stays within `action_effort_budget`.
    pub fn normalize_action(&self, action: &mut [f64]) {
        let norm_sq: f64 = action.iter().map(|v| v * v).sum();
        let budget = self.action_effort_budget.max(1e-6);
        if norm_sq > budget * budget {
            let scale = budget / norm_sq.sqrt();
            for v in action {
                *v *= scale;
            }
        }
    }

    /// Enforces mass-conserving trophic transfer between predator and prey.
    ///
    /// `raw_capture` is clamped to `<= 0.35 * prey_amount` and returns
    /// `(predator_gain, prey_loss, detritus_return)` where
    /// `predator_gain == eta * prey_loss` with `eta <= 0.35` and
    /// `predator_gain + detritus_return == prey_loss`.
    #[must_use]
    pub fn cap_trophic_transfer(
        &self,
        predator_amount: f64,
        prey_amount: f64,
        raw_capture: f64,
    ) -> (f64, f64, f64) {
        if predator_amount <= 0.0 || prey_amount <= 0.0 || raw_capture <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let prey_loss = raw_capture.clamp(0.0, 0.35 * prey_amount);
        let eta = self.max_trophic_eta.clamp(0.0, 0.35);
        let predator_gain = prey_loss * eta;
        let detritus_return = prey_loss - predator_gain;
        (predator_gain, prey_loss, detritus_return)
    }
}

impl Default for ThermodynamicFloor {
    fn default() -> Self {
        Self::standard()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trophic_transfer_strictly_conserves_mass_and_caps_eta() {
        let floor = ThermodynamicFloor::new(0.3, 0.90);
        assert!(floor.max_trophic_eta <= 0.35);
        let (gain, loss, det) = floor.cap_trophic_transfer(10.0, 20.0, 50.0);
        assert!(loss <= 0.35 * 20.0 + 1e-12);
        assert!(gain <= 0.35 * loss + 1e-12);
        assert!((gain + det - loss).abs() < 1e-12);
    }
}
