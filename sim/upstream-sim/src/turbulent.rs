//! Turbulent heat fluxes of a melting snow or ice surface: sensible heat from the air-surface
//! temperature difference and latent heat from the vapour-pressure difference, by the bulk
//! aerodynamic method with a correction for the stable stratification over melting glaciers.
//!
//! Used by the radiation glacier model ([`crate::glacier`], [`crate::snow`]) as an extra term of
//! the daily melt energy (`docs/modules/snow-glacier.md`, section "Turbulent heat flux of the
//! melting surface"):
//!
//! - Sensible heat `H = rho c_p C_H u (T_a - T_s)` and latent heat
//!   `LE = rho L_v (0.622 / p) C_E u (e_a - e_s)` (Hock and Holmgren 2005, J. Glaciol. 51(172),
//!   25-36, eqs. 13 and 14; Braithwaite 1995, J. Glaciol. 41(139), 562-571, eq. 6), with the
//!   neutral exchange coefficients `C_H = k^2 / (ln(z / z0m) ln(z / z0T))` and
//!   `C_E = k^2 / (ln(z / z0m) ln(z / z0q))` (Braithwaite 1995 eq. 7; Sauter et al. 2020, Geosci.
//!   Model Dev. 13, 5645-5662, eqs. 19 and 20), `z0q = z0T`.
//! - Stability ([`Stability`]): none; the bulk Richardson number `Ri = g T z / (T_K u^2)` of a
//!   melting surface (Braithwaite 1995 eq. 10) with the factor 1 below 0.01, `(1 - 5 Ri)^2` up to
//!   0.2 and 0 above (eq. 12; Sauter et al. 2020 eq. 21); or Monin-Obukhov similarity with the
//!   stable profile functions of Beljaars and Holtslag (1991) as in Hock and Holmgren (2005,
//!   eqs. 15 to 18), solved by iteration.
//! - The surface melts: `T_s = 0 C` and `e_s = 0.611 kPa`, so the flux is computed only on days
//!   with a daily mean air temperature above 0 C. On colder days the surface temperature is
//!   unknown in a temperature-index model without cold content, and the term is zero.
//! - The latent heat moves mass: `E = LE / L_v` (condensation positive, evaporation negative).
//!
//! Units: temperature degrees C, vapour pressure and pressure kPa, wind m s-1, fluxes W m-2,
//! vapour mm w.e. per day.

/// Von Karman constant.
pub const VON_KARMAN: f64 = 0.4;
/// Gravitational acceleration, m s-2.
pub const GRAVITY: f64 = 9.81;
/// Specific heat of air at constant pressure, J kg-1 K-1.
const CP_AIR: f64 = 1005.0;
/// Gas constant of dry air, J kg-1 K-1.
const R_DRY: f64 = 287.05;
/// Latent heat of vaporisation at 0 C, J kg-1.
pub const LATENT_VAPORISATION: f64 = 2.514e6;
/// Saturation vapour pressure over a melting surface (0 C), kPa (Alduchov and Eskridge 1996).
pub const E_SAT_MELTING: f64 = 0.61094;
/// Conversion from W m-2 to MJ m-2 day-1.
const W_TO_MJ_DAY: f64 = 0.0864;
/// Critical bulk Richardson number: no turbulent exchange above it (Braithwaite 1995, after Webb
/// 1970).
pub const RICHARDSON_CRITICAL: f64 = 0.2;
/// Bulk Richardson number below which the exchange is neutral (Braithwaite 1995, after Oke 1978).
pub const RICHARDSON_NEUTRAL: f64 = 0.01;
/// Lowest wind speed of the bulk formula, m s-1 (avoids a division by zero; with a stability
/// correction the exchange vanishes at low wind anyway).
const MIN_WIND: f64 = 0.1;

/// Correction of the neutral exchange coefficients for the stratification.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Stability {
    /// Neutral exchange coefficients.
    Neutral,
    /// Bulk Richardson number, factor `(1 - 5 Ri_b)^2` up to `Ri_b = 0.2`, zero above.
    Richardson,
    /// Monin-Obukhov similarity with the stable functions of Beljaars and Holtslag (1991).
    MoninObukhov,
}

impl Stability {
    /// Code of the parameter file: 0 neutral, 1 Richardson, 2 Monin-Obukhov.
    pub fn code(self) -> u8 {
        match self {
            Self::Neutral => 0,
            Self::Richardson => 1,
            Self::MoninObukhov => 2,
        }
    }

    /// Inverse of [`Stability::code`] (rounded; unknown codes are Richardson).
    pub fn from_code(code: f64) -> Self {
        match code.round() as i64 {
            0 => Self::Neutral,
            2 => Self::MoninObukhov,
            _ => Self::Richardson,
        }
    }
}

/// Parameters of the turbulent flux of one surface type.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TurbulentParams {
    /// Aerodynamic roughness length for momentum `z0m`, m.
    pub roughness_m: f64,
    /// Roughness lengths of temperature and humidity over that of momentum,
    /// `z0T / z0m = z0q / z0m`.
    pub scalar_ratio: f64,
    /// Height of the temperature, humidity and wind input over the surface, m.
    pub height_m: f64,
    pub stability: Stability,
    /// Factor from the wind of the forcing to the wind over the glacier surface (the forcing is
    /// a reanalysis over smoothed terrain; see the module documentation), dimensionless.
    pub wind_factor: f64,
}

impl TurbulentParams {
    /// Neutral exchange coefficient of heat (and vapour), dimensionless.
    pub fn neutral_coefficient(&self) -> f64 {
        let z0 = self.roughness_m.max(1e-7);
        let z0t = (z0 * self.scalar_ratio).max(1e-9);
        VON_KARMAN * VON_KARMAN / ((self.height_m / z0).ln() * (self.height_m / z0t).ln())
    }
}

/// Turbulent fluxes of one day, positive towards the surface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurbulentFluxes {
    /// Sensible heat, W m-2.
    pub sensible_w: f64,
    /// Latent heat, W m-2.
    pub latent_w: f64,
    /// Condensation (positive) or evaporation (negative), mm w.e. per day: `LE / L_v`.
    pub vapour_mm: f64,
    /// Ratio of the stable to the neutral exchange coefficient, 0 to 1.
    pub stability_factor: f64,
    /// Bulk Richardson number.
    pub richardson: f64,
}

impl TurbulentFluxes {
    /// Energy of the day, MJ m-2.
    pub fn energy_mj(&self) -> f64 {
        (self.sensible_w + self.latent_w) * W_TO_MJ_DAY
    }
}

/// Stability factor of the bulk Richardson number, Braithwaite (1995) eq. 12: 1 below
/// `Ri = 0.01` (forced convection), `(1 - 5 Ri)^2` from 0.01 to the critical 0.2, zero above.
pub fn richardson_factor(richardson: f64) -> f64 {
    if richardson < RICHARDSON_NEUTRAL {
        1.0
    } else if richardson <= RICHARDSON_CRITICAL {
        (1.0 - 5.0 * richardson).powi(2)
    } else {
        0.0
    }
}

/// Stable profile function of Beljaars and Holtslag (1991) for momentum, `psi_m(zeta)` for
/// `zeta = z / L >= 0` (`-psi_m = a zeta + b (zeta - c/d) exp(-d zeta) + b c / d`).
pub fn psi_m_stable(zeta: f64) -> f64 {
    let (a, b, c, d) = (1.0, 2.0 / 3.0, 5.0, 0.35);
    -(a * zeta + b * (zeta - c / d) * (-d * zeta).exp() + b * c / d)
}

/// Stable profile function of Beljaars and Holtslag (1991) for heat (and vapour),
/// `-psi_h = (1 + 2 a zeta / 3)^1.5 + b (zeta - c/d) exp(-d zeta) + b c / d - 1`.
pub fn psi_h_stable(zeta: f64) -> f64 {
    let (a, b, c, d) = (1.0, 2.0 / 3.0, 5.0, 0.35);
    -((1.0 + 2.0 * a * zeta / 3.0).powf(1.5) + b * (zeta - c / d) * (-d * zeta).exp() + b * c / d
        - 1.0)
}

/// Turbulent fluxes over a melting surface (`T_s` = 0 C) for air temperature `t_air_c`, vapour
/// pressure `e_air_kpa`, wind of the forcing `wind_ms` (times [`TurbulentParams::wind_factor`])
/// and pressure `pressure_kpa`. Zero when the air is not above 0 C.
pub fn melting_surface(
    p: &TurbulentParams,
    t_air_c: f64,
    e_air_kpa: f64,
    wind_ms: f64,
    pressure_kpa: f64,
) -> TurbulentFluxes {
    if t_air_c <= 0.0 {
        return TurbulentFluxes::default();
    }
    let tk = t_air_c + 273.15;
    let rho = pressure_kpa * 1000.0 / (R_DRY * tk);
    let u = (wind_ms * p.wind_factor).max(MIN_WIND);
    let dt = t_air_c; // T_a - T_s with T_s = 0
    let de = e_air_kpa.max(0.0) - E_SAT_MELTING;
    let z = p.height_m;
    let z0 = p.roughness_m.max(1e-7);
    let z0t = (z0 * p.scalar_ratio).max(1e-9);
    // Braithwaite (1995) eq. 10 for a melting surface: `Ri = g T z / (T_K u^2)`.
    let richardson = GRAVITY * dt * z / (tk * u * u);
    let neutral = p.neutral_coefficient();
    let coefficient = match p.stability {
        Stability::Neutral => neutral,
        Stability::Richardson => neutral * richardson_factor(richardson),
        Stability::MoninObukhov => monin_obukhov_coefficient(z, z0, z0t, u, dt, tk),
    };
    let sensible_w = rho * CP_AIR * coefficient * u * dt;
    let latent_w = rho * LATENT_VAPORISATION * 0.622 / pressure_kpa * coefficient * u * de;
    TurbulentFluxes {
        sensible_w,
        latent_w,
        vapour_mm: latent_w * W_TO_MJ_DAY * 1e6 / LATENT_VAPORISATION,
        stability_factor: if neutral > 0.0 {
            coefficient / neutral
        } else {
            0.0
        },
        richardson,
    }
}

/// Exchange coefficient of heat under stable stratification by Monin-Obukhov similarity:
/// `u* = k u / (ln(z/z0m) - psi_m(z/L))`, `theta* = k dT / (ln(z/z0T) - psi_h(z/L))`,
/// `L = u*^2 T / (k g theta*)` (Hock and Holmgren 2005, eqs. 13, 17 and 18),
/// iterated from the neutral state; returns `u* theta* / (u dT)`.
fn monin_obukhov_coefficient(z: f64, z0: f64, z0t: f64, u: f64, dt: f64, tk: f64) -> f64 {
    let k = VON_KARMAN;
    let lm = (z / z0).ln();
    let lh = (z / z0t).ln();
    let mut inv_l = 0.0; // 1 / L
    let mut coefficient = k * k / (lm * lh);
    for i in 0..30 {
        // Hock and Holmgren (2005) eqs. 13 and 18: the profile functions at the measurement
        // height only (those at the roughness heights are negligible).
        let zeta = (z * inv_l).max(0.0);
        let dm = lm - psi_m_stable(zeta);
        let dh = lh - psi_h_stable(zeta);
        let ustar = k * u / dm;
        let thetastar = k * dt / dh;
        let next = k * GRAVITY * thetastar / (ustar * ustar * tk);
        let previous = coefficient;
        coefficient = k * k / (dm * dh);
        if i > 0 && (coefficient - previous).abs() < 1e-5 * coefficient {
            break;
        }
        inv_l = 0.5 * (inv_l + next); // damped fixed-point iteration
    }
    coefficient
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(stability: Stability) -> TurbulentParams {
        TurbulentParams {
            roughness_m: 0.001,
            scalar_ratio: 0.01,
            height_m: 2.0,
            stability,
            wind_factor: 1.0,
        }
    }

    #[test]
    fn warm_air_heats_the_surface_and_dry_air_evaporates() {
        for s in [
            Stability::Neutral,
            Stability::Richardson,
            Stability::MoninObukhov,
        ] {
            let f = melting_surface(&params(s), 5.0, 0.5, 4.0, 70.0);
            assert!(f.sensible_w > 0.0, "{s:?}");
            assert!(f.latent_w < 0.0 && f.vapour_mm < 0.0, "{s:?}");
            let wet = melting_surface(&params(s), 5.0, 0.8, 4.0, 70.0);
            assert!(wet.latent_w > 0.0 && wet.vapour_mm > 0.0, "{s:?}");
            // Latent energy equals the vapour mass times the latent heat.
            let e = f.vapour_mm * LATENT_VAPORISATION / 1e6;
            assert!((e - f.latent_w * W_TO_MJ_DAY).abs() < 1e-12);
            // No flux when the air is not above the melting point.
            assert_eq!(
                melting_surface(&params(s), -1.0, 0.3, 4.0, 70.0),
                TurbulentFluxes::default()
            );
        }
    }

    #[test]
    fn stability_damps_the_exchange_and_neutral_is_the_limit() {
        let n = melting_surface(&params(Stability::Neutral), 6.0, 0.6, 3.0, 70.0);
        let r = melting_surface(&params(Stability::Richardson), 6.0, 0.6, 3.0, 70.0);
        let m = melting_surface(&params(Stability::MoninObukhov), 6.0, 0.6, 3.0, 70.0);
        assert!(r.sensible_w < n.sensible_w && m.sensible_w < n.sensible_w);
        assert!(r.stability_factor > 0.0 && m.stability_factor > 0.0);
        // Strong wind, small difference: close to neutral.
        let n = melting_surface(&params(Stability::Neutral), 0.5, 0.6, 15.0, 70.0);
        for s in [Stability::Richardson, Stability::MoninObukhov] {
            let f = melting_surface(&params(s), 0.5, 0.6, 15.0, 70.0);
            assert!((f.sensible_w / n.sensible_w - 1.0).abs() < 0.02, "{s:?}");
        }
        // Above the critical Richardson number the bulk method stops the exchange.
        let calm = melting_surface(&params(Stability::Richardson), 8.0, 0.6, 1.0, 70.0);
        assert!(calm.richardson > RICHARDSON_CRITICAL && calm.sensible_w == 0.0);
    }

    /// Published reference: Braithwaite (1995, J. Glaciol. 41(139), 562-571), melting surface,
    /// z = 2 m, z0 = z0T = 1.7e-4 m, p = 90 kPa. Neutral (eqs. 6 to 9): his fig. 1 gives about
    /// 190 W m-2 at u = 9 m s-1 and 10 K (eq. 6 with his density 1.29 x 90 / 101.3 gives 189;
    /// the density of the ideal gas at 10 C here is 3 % lower). Stable (eqs. 10 and 12): at the mean
    /// conditions of his table 3 the factor is close to the ratio of his log-linear to log-profile
    /// means, 25.9 / 34.9 (Nordbogletscher, 4.1 C, 3.3 m s-1) and 54.4 / 65.0 (Qamanarssuaq,
    /// 5.4 C, 5.0 m s-1); the table averages daily products, so the match is approximate.
    #[test]
    fn sensible_heat_matches_braithwaite_1995() {
        let p = |stability| TurbulentParams {
            roughness_m: 1.7e-4,
            scalar_ratio: 1.0,
            height_m: 2.0,
            stability,
            wind_factor: 1.0,
        };
        let neutral = p(Stability::Neutral);
        assert!((neutral.neutral_coefficient() - 0.001_821).abs() < 2e-6);
        let h = melting_surface(&neutral, 10.0, 0.611, 9.0, 90.0).sensible_w;
        assert!(h > 0.0 && (h / 189.0 - 1.0).abs() < 0.05, "{h}");
        for (t, u, ratio) in [(4.1, 3.3, 25.9 / 34.9), (5.4, 5.0, 54.4 / 65.0)] {
            let n = melting_surface(&neutral, t, 0.611, u, 90.0).sensible_w;
            let s = melting_surface(&p(Stability::Richardson), t, 0.611, u, 90.0);
            // Eq. 10 written out: Ri = g T z / (T_K u^2).
            let ri = 9.81 * t * 2.0 / ((t + 273.15) * u * u);
            assert!((s.richardson - ri).abs() < 1e-12);
            assert!((s.sensible_w / n - (1.0 - 5.0 * ri).powi(2)).abs() < 1e-12);
            assert!(
                (s.sensible_w / n - ratio).abs() < 0.03,
                "{} vs {ratio}",
                s.sensible_w / n
            );
        }
    }

    #[test]
    fn beljaars_holtslag_functions_vanish_at_neutral() {
        assert!(psi_m_stable(0.0).abs() < 1e-12);
        assert!(psi_h_stable(0.0).abs() < 1e-12);
        // Small zeta: psi -> -5 zeta for momentum (a + b - b c ... = slope -(a + b d c/d - b) ).
        let z = 1e-4;
        assert!((psi_m_stable(z) / z + (1.0 + 2.0 / 3.0 * (1.0 + 5.0))).abs() < 1e-2);
    }
}
