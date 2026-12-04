//! Hardcoded planetary `env <-> env` physics step inside `pbma-core`.
//!
//! Computes orbital insolation, Moore-weighted mass-conserving gas diffusion,
//! derived ambient pressure and air density, derived pressure-gradient + Coriolis
//! wind vectors, mass-conserving face-centered wind advection, Chapman ozone
//! photochemistry and Beer-Lambert UV shielding, atmospheric methane oxidation,
//! radiative greenhouse equilibrium + thermal diffusion, hydrothermal vents, and
//! abiotic detritus mineralization — with zero heap allocations per tick.

use serde::{Deserialize, Serialize};

use crate::grid::coords::{Direction, MOORE_WEIGHT_SUM};
use crate::model::{
    AmbientPressure, EnvState, GasKey, PositiveF64, UvShieldingLevel, UvState, WindVector,
    compute_ambient_pressure, ozone_net_delta, radiative_equilibrium_temperature,
    surface_uv_fraction,
};
use crate::ports::CellContext;

/// Configuration for the core planetary `env <-> env` physics step.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanetPhysicsConfig {
    /// Master toggle for core abiotic physics (`true` in normal planetary runs).
    pub enabled: bool,
    /// Baseline Moore gas diffusion rate per unit neighbor weight.
    pub diffusion_rate: f64,
    /// Mass-conserving wind advection coupling strength.
    pub advection_strength: f64,
    /// Pressure gradient to wind velocity conversion scale ($\mathrm{m\,s^{-1}}$ per $\mathrm{kPa}$).
    pub pressure_wind_coupling: f64,
    /// Wind velocity scale applied to normalized relative pressure gradient $\Delta P / P_{\mathrm{center}}$.
    pub wind_pressure_scale: f64,
    /// Latitude-dependent Coriolis deflection strength.
    pub coriolis_strength: f64,
    /// Wind inertia retention factor in `[0, 1]`.
    pub wind_damping: f64,
    /// Chapman ozone photochemical cycle rate scale.
    pub ozone_rate_scale: f64,
    /// Atmospheric methane oxidation rate ($\mathrm{CH_4 + 2 O_2 \to CO_2 + 2 H_2O}$).
    pub methane_oxidation_rate: f64,
    /// Whether temperature-sensitive silicate weathering draws down excess $\mathrm{CO_2}$.
    pub weathering_enabled: bool,
    /// Baseline silicate weathering $\mathrm{CO_2}$ sink rate at `288 K`.
    pub silicate_weathering_rate: f64,
    /// Hydrodynamic / Jeans $\mathrm{H_2}$ escape rate scaled by $g_\oplus / g$.
    pub h2_escape_rate: f64,
    /// Clausius-Clapeyron $\mathrm{H_2O}$ saturation ceiling at `288 K` (`<= 0` disables rainout).
    pub h2o_saturation_cap: f64,
    /// Thermal relaxation rate toward local radiative greenhouse equilibrium.
    pub thermal_relaxation_rate: f64,
    /// Moore-weighted neighbor thermal diffusion rate.
    pub thermal_diffusion_rate: f64,
    /// Abiotic detritus mineralization fraction per tick.
    pub mineralization_rate: f64,
    /// Whether geological hydrothermal $\mathrm{H_2}/\mathrm{CO_2}$ vents inject flux.
    pub hydrothermal_flux_enabled: bool,
    /// Conversion factor from dimensionless gas column units to pascals.
    pub gas_mass_to_pa: f64,
}

impl PlanetPhysicsConfig {
    /// Default Earth-like planetary physics configuration.
    #[must_use]
    pub const fn earth_like() -> Self {
        Self {
            enabled: true,
            diffusion_rate: 0.11,
            advection_strength: 0.025,
            pressure_wind_coupling: 0.004,
            wind_pressure_scale: 80.0,
            coriolis_strength: 0.25,
            wind_damping: 0.60,
            ozone_rate_scale: 0.15,
            methane_oxidation_rate: 0.025,
            weathering_enabled: true,
            silicate_weathering_rate: 0.0025,
            h2_escape_rate: 0.004,
            h2o_saturation_cap: 8.0,
            thermal_relaxation_rate: 0.15,
            thermal_diffusion_rate: 0.05,
            mineralization_rate: 0.008,
            hydrothermal_flux_enabled: true,
            gas_mass_to_pa: 1_000.0,
        }
    }
}

impl Default for PlanetPhysicsConfig {
    fn default() -> Self {
        Self::earth_like()
    }
}

/// Executes one pure `env <-> env` cellular automaton step for a cell,
/// reading from the frozen `cell` snapshot and writing into `out` without
/// allocating memory.
pub fn step_environment(cell: &CellContext<'_>, config: &PlanetPhysicsConfig, out: &mut EnvState) {
    out.copy_from(cell.env);

    if !config.enabled {
        return;
    }

    // 1. Orbital solar insolation.
    out.light = cell.insolation.normalized_light;

    // 2. Mass-conserving Moore-weighted gas diffusion + face-centered wind advection.
    let base_alpha = config
        .diffusion_rate
        .max(0.0)
        .min(cell.params.diffusion_coefficient.max(0.0));
    let adv_cap = config.advection_strength.clamp(0.0, 0.04);
    let max_transport = 1.0 / MOORE_WEIGHT_SUM;

    for (gas_key, def) in cell.gases.iter() {
        let own = cell.env.gas(gas_key).value();
        let eff_diff = (base_alpha * def.relative_diffusivity).min(max_transport * 0.75);
        let mut net_flux = 0.0;

        for (dir, weight, neighbor) in cell.neighbors.iter_weighted() {
            // If neighbor points back to the cell itself (Clamped boundary wall),
            // there is zero flux across the impermeable domain edge.
            if std::ptr::eq(neighbor, cell.env) {
                continue;
            }
            let other = neighbor.gas(gas_key).value();

            // Symmetric pairwise diffusion.
            net_flux += eff_diff * weight * (other - own);

            // Symmetric face-centered upwind wind advection.
            if adv_cap > 0.0 {
                let (ux, uy) = dir.unit_east_north();
                let face_east = 0.5 * (cell.env.wind.east_ms + neighbor.wind.east_ms);
                let face_north = 0.5 * (cell.env.wind.north_ms + neighbor.wind.north_ms);
                let face_vel = ((face_east * ux + face_north * uy) / 25.0).clamp(-1.0, 1.0);
                let adv_rate = adv_cap * weight * face_vel;
                if adv_rate > 0.0 {
                    net_flux -= adv_rate * own;
                } else if adv_rate < 0.0 {
                    net_flux += (-adv_rate) * other;
                }
            }
        }

        out.set_gas(gas_key, PositiveF64::new(own + net_flux));
    }

    // 3. Hydrothermal geological H2 / CO2 venting.
    if config.hydrothermal_flux_enabled {
        let h2_vent = cell.env.terrain.hydrothermal_h2_flux.max(0.0);
        let co2_vent = cell.env.terrain.hydrothermal_co2_flux.max(0.0);
        if h2_vent > 0.0 {
            out.atmosphere.add_delta(GasKey::H2, h2_vent);
        }
        if co2_vent > 0.0 {
            out.atmosphere.add_delta(GasKey::CO2, co2_vent);
        }
    }

    // 4. Abiotic detritus mineralization (organic_matter -> CO2 / CH4).
    let om = out.organic_matter.value();
    if om > 0.0 && config.mineralization_rate > 0.0 {
        let mineralized = om * config.mineralization_rate.clamp(0.0, 1.0);
        out.organic_matter = PositiveF64::new(om - mineralized);
        let o2_avail = out.atmosphere.o2.value();
        let oxic_frac = o2_avail / (o2_avail + 0.5);
        out.atmosphere
            .add_delta(GasKey::CO2, mineralized * (0.65 + 0.35 * oxic_frac));
        out.atmosphere
            .add_delta(GasKey::CH4, mineralized * 0.15 * (1.0 - oxic_frac));
    }

    // 5. Atmospheric methane oxidation: CH4 + 2 O2 -> CO2 + 2 H2O.
    if config.methane_oxidation_rate > 0.0 {
        let ch4 = out.atmosphere.ch4.value();
        let o2 = out.atmosphere.o2.value();
        if ch4 > 0.0 && o2 > 0.0 {
            let rate = config.methane_oxidation_rate.clamp(0.0, 0.5);
            let reacted = (rate * ch4 * (o2 / (o2 + 1.0)))
                .min(ch4 * 0.5)
                .min(o2 * 0.25);
            if reacted > 0.0 {
                out.atmosphere.add_delta(GasKey::CH4, -reacted);
                out.atmosphere.add_delta(GasKey::O2, -2.0 * reacted);
                out.atmosphere.add_delta(GasKey::CO2, reacted);
                out.atmosphere.add_delta(GasKey::H2O, 2.0 * reacted);
            }
        }
    }

    // 5b. Temperature-sensitive silicate weathering CO2 sink (carbonate-silicate thermostat).
    if config.weathering_enabled && config.silicate_weathering_rate > 0.0 {
        let co2 = out.atmosphere.co2.value();
        if co2 > 0.0 {
            let temp_factor = ((cell.env.temperature_k - 288.0) / 15.0)
                .clamp(-4.0, 4.0)
                .exp();
            let land_factor = 0.15 + 0.85 * cell.env.terrain.land_fraction();
            let sink =
                (config.silicate_weathering_rate * co2 * temp_factor * land_factor).min(co2 * 0.5);
            if sink > 0.0 {
                out.atmosphere.add_delta(GasKey::CO2, -sink);
            }
        }
    }

    // 5c. Gravity-scaled atmospheric H2 escape.
    if config.h2_escape_rate > 0.0 {
        let h2 = out.atmosphere.h2.value();
        if h2 > 0.0 {
            let gravity = cell.params.gravity();
            let grav_scale = (9.806_65 / gravity.max(0.5)).clamp(0.1, 10.0);
            let escaped = (config.h2_escape_rate * grav_scale * h2).min(h2 * 0.5);
            if escaped > 0.0 {
                out.atmosphere.add_delta(GasKey::H2, -escaped);
            }
        }
    }

    // 5d. Clausius-Clapeyron temperature-dependent H2O condensation ceiling with rainout relaxation.
    if config.h2o_saturation_cap > 0.0 {
        let h2o = out.atmosphere.h2o.value();
        let temp_c = (cell.env.temperature_k - 273.15).clamp(-60.0, 80.0);
        let cc_scale = ((17.625 * temp_c) / (243.04 + temp_c)
            - (17.625 * 14.85) / (243.04 + 14.85))
            .exp()
            .clamp(0.05, 8.0);
        let ceiling = config.h2o_saturation_cap * cc_scale;
        if h2o > ceiling {
            let rainout = 0.25 * (h2o - ceiling);
            out.atmosphere.add_delta(GasKey::H2O, -rainout);
        }
    }

    // 6. Chapman ozone cycle & Beer-Lambert UV shielding.
    let o2_cur = out.atmosphere.o2.value();
    let o3_cur = out.atmosphere.o3.value();
    let do3 = ozone_net_delta(
        o2_cur,
        o3_cur,
        cell.insolation.toa_uv_wm2,
        cell.params.planet.magnetic_field_strength,
        config.ozone_rate_scale,
    );
    out.atmosphere.o3 = PositiveF64::new(o3_cur + do3);

    let transmission = surface_uv_fraction(out, cell.gases);
    out.uv = UvState {
        toa_uv_wm2: cell.insolation.toa_uv_wm2,
        surface_uv_wm2: cell.insolation.toa_uv_wm2 * transmission,
        transmission_fraction: transmission,
        shielding_level: UvShieldingLevel::from_transmission(transmission),
    };

    // 7. Radiative greenhouse equilibrium + Moore thermal diffusion.
    let thermal_alpha = config
        .thermal_diffusion_rate
        .clamp(0.0, 1.0 / MOORE_WEIGHT_SUM);
    let mut temp_flux = 0.0;
    for (_, weight, neighbor) in cell.neighbors.iter_weighted() {
        if !std::ptr::eq(neighbor, cell.env) {
            temp_flux += thermal_alpha * weight * (neighbor.temperature_k - cell.env.temperature_k);
        }
    }
    let t_diffused = cell.env.temperature_k + temp_flux;
    let t_eq = radiative_equilibrium_temperature(
        cell.insolation.toa_flux_wm2,
        out,
        cell.gases,
        cell.params,
    );
    let relax = config.thermal_relaxation_rate.clamp(0.0, 1.0);
    out.temperature_k = (t_diffused + relax * (t_eq - t_diffused)).clamp(50.0, 1500.0);

    // 8. Derived AmbientPressure (total_pa, air_density_kg_m3, scale_height_m).
    let gravity = cell.params.gravity();
    out.pressure = compute_ambient_pressure(out, cell.gases, gravity, config.gas_mass_to_pa);

    // 9. Derived WindVector from neighbor pressure gradients & Coriolis deflection.
    out.wind = derive_wind(cell, config, &out.pressure);
}

fn derive_wind(
    cell: &CellContext<'_>,
    config: &PlanetPhysicsConfig,
    _new_pressure: &AmbientPressure,
) -> WindVector {
    let east_p = cell.neighbors.get(Direction::East).pressure.total_pa;
    let west_p = cell.neighbors.get(Direction::West).pressure.total_pa;
    let north_p = cell.neighbors.get(Direction::North).pressure.total_pa;
    let south_p = cell.neighbors.get(Direction::South).pressure.total_pa;

    let p_center = cell.env.pressure.total_pa.max(1.0);
    let rel_dp_dx = (0.5 * (east_p - west_p)) / p_center;
    let rel_dp_dy = (0.5 * (north_p - south_p)) / p_center;

    let coupling_ratio = (config.pressure_wind_coupling / 0.004).max(0.0);
    let scale = config.wind_pressure_scale.max(0.0) * coupling_ratio;
    let ax = -rel_dp_dx * scale;
    let ay = -rel_dp_dy * scale;

    let damping = config.wind_damping.clamp(0.0, 0.95);
    let mut east_ms = cell.env.wind.east_ms * damping + ax;
    let mut north_ms = cell.env.wind.north_ms * damping + ay;

    // Coriolis deflection proportional to sin(latitude).
    let f_cor = config.coriolis_strength * cell.latitude_rad.sin();
    let deflected_east = east_ms + f_cor * north_ms;
    let deflected_north = north_ms - f_cor * east_ms;
    east_ms = deflected_east.clamp(-35.0, 35.0);
    north_ms = deflected_north.clamp(-35.0, 35.0);

    WindVector { east_ms, north_ms }
}
