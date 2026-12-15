//! Soil-loss factors of the Revised Universal Soil Loss Equation at a daily step.
//!
//! `A = R K LS C P` (Renard et al. 1997, USDA Agriculture Handbook 703, eq. 1-1): soil loss `A`
//! in t/ha over the period of the erosivity `R`. Units are the SI units of the European
//! applications: `R` in MJ mm ha-1 h-1 (per day here), `K` in t ha h ha-1 MJ-1 mm-1, `LS`, `C`
//! and `P` dimensionless. Every function cites its equation; the region table
//! `regions/common/sediment.toml` holds the constants with their status.

/// Factor from the US customary unit of K, 0.01 (t acre h)/(acre ft-tonf in), to the SI unit
/// t ha h ha-1 MJ-1 mm-1 (Foster et al. 1981, Journal of Soil and Water Conservation 36,
/// 355-359: 1 US unit = 0.1317 SI unit).
pub const K_US_TO_SI: f64 = 0.1317;

/// Parameters of the daily erosivity `EI = a P^b` (Richardson, Foster and Wright 1983).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ErosivityParams {
    /// Scale `a` in the warm season and in the cool season, MJ mm ha-1 h-1 per mm^b.
    pub alpha_warm: f64,
    pub alpha_cool: f64,
    /// First and last day of year of the warm season (May to September: 121 to 273).
    pub warm_start_doy: u32,
    pub warm_end_doy: u32,
    /// Exponent `b` on the daily rain.
    pub beta: f64,
    /// Daily rain below which a day is not erosive, mm (the 12.7 mm (0.5 inch) event criterion
    /// of Wischmeier and Smith 1978 and Renard et al. 1997).
    pub threshold_mm: f64,
}

impl Default for ErosivityParams {
    fn default() -> Self {
        Self {
            alpha_warm: 0.41,
            alpha_cool: 0.18,
            warm_start_doy: 121,
            warm_end_doy: 273,
            beta: 1.81,
            threshold_mm: 12.7,
        }
    }
}

/// Daily rainfall erosivity EI30, MJ mm ha-1 h-1, of a day with `rain_mm` of rain (liquid) on
/// day of year `doy`: the power law of Richardson, Foster and Wright (1983, Transactions of the
/// ASAE 26, 153-157), `EI = a P^b` with b = 1.81 and a = 0.41 in the warm season (May to
/// September) and 0.18 in the cool season (11 US stations; values as restated by Xie et al. 2016,
/// Journal of Hydrology 535, 547-558, eq. 11), zero below the erosive threshold.
pub fn daily_erosivity(rain_mm: f64, doy: u32, p: &ErosivityParams) -> f64 {
    if rain_mm < p.threshold_mm || rain_mm <= 0.0 {
        return 0.0;
    }
    let warm = (p.warm_start_doy..=p.warm_end_doy).contains(&doy);
    let a = if warm { p.alpha_warm } else { p.alpha_cool };
    a.max(0.0) * rain_mm.powf(p.beta)
}

/// Soil erodibility K in SI units from the EPIC equation (Williams 1995, in Singh (ed.),
/// Computer Models of Watershed Hydrology, 909-1000; Sharpley and Williams 1990, EPIC
/// documentation; as printed in Neitsch et al. 2011, SWAT Theoretical Documentation 2009,
/// eqs. 4:1.1.5 to 4:1.1.9): `K = f_csand f_cl-si f_orgc f_hisand` in US units, times
/// [`K_US_TO_SI`]. Sand, silt and clay in percent of the fine earth, organic carbon in
/// percent by mass.
pub fn epic_k(sand_pct: f64, silt_pct: f64, clay_pct: f64, org_c_pct: f64) -> f64 {
    let s = sand_pct.clamp(0.0, 100.0);
    let si = silt_pct.clamp(0.0, 100.0);
    let c = clay_pct.clamp(0.0, 100.0);
    let oc = org_c_pct.max(0.0);
    let f_csand = 0.2 + 0.3 * (-0.256 * s * (1.0 - si / 100.0)).exp();
    let f_clsi = if c + si > 0.0 {
        (si / (c + si)).powf(0.3)
    } else {
        0.0
    };
    let f_orgc = 1.0 - 0.25 * oc / (oc + (3.72 - 2.95 * oc).exp());
    let sn = 1.0 - s / 100.0;
    let f_hisand = 1.0 - 0.7 * sn / (sn + (-5.51 + 22.9 * sn).exp());
    f_csand * f_clsi * f_orgc * f_hisand * K_US_TO_SI
}

/// Reduction of K by stones at the surface (Poesen et al. 1994, Catena 23, 141-166, as used
/// for the European K map by Panagos et al. 2014, Science of the Total Environment 479-480,
/// 189-200, eq. 5): `exp(-0.04 (R_c - 10))` for a stone cover `R_c` above 10 percent, 1 below.
pub fn stone_factor(cover_pct: f64) -> f64 {
    if cover_pct > 10.0 {
        (-0.04 * (cover_pct - 10.0)).exp()
    } else {
        1.0
    }
}

/// Change of K (SI) for a change of the profile permeability by `classes` classes of the
/// soil-erodibility nomograph (Wischmeier, Johnson and Cross 1971, Journal of Soil and Water
/// Conservation 26, 189-193; Wischmeier and Smith 1978, USDA Agriculture Handbook 537, eq. 3:
/// the term `2.5 (c - 3)` of `100 K`, US units). Slower permeability (a higher class) raises K.
pub fn permeability_k_shift(classes: f64) -> f64 {
    0.025 * classes * K_US_TO_SI
}

/// Slope steepness factor S of RUSLE (McCool et al. 1987, Transactions of the ASAE 30,
/// 1387-1396): `10.8 sin(theta) + 0.03` below 9 percent slope, `16.8 sin(theta) - 0.50` above.
pub fn slope_factor(tan_theta: f64) -> f64 {
    let t = tan_theta.max(0.0);
    let sin = t / (1.0 + t * t).sqrt();
    if t < 0.09 {
        10.8 * sin + 0.03
    } else {
        16.8 * sin - 0.50
    }
}

/// Slope-length exponent `m = b / (1 + b)` with the ratio of rill to interrill erosion
/// `b = (sin(theta) / 0.0896) / (3 sin(theta)^0.8 + 0.56)` (McCool et al. 1989, Transactions of
/// the ASAE 32, 1571-1576; moderate rill susceptibility).
pub fn length_exponent(tan_theta: f64) -> f64 {
    let t = tan_theta.max(0.0);
    let sin = t / (1.0 + t * t).sqrt();
    if sin <= 0.0 {
        return 0.0;
    }
    let b = (sin / 0.0896) / (3.0 * sin.powf(0.8) + 0.56);
    b / (1.0 + b)
}

/// Slope-length factor L of a grid cell by the unit contributing area (Desmet and Govers 1996,
/// Journal of Soil and Water Conservation 51, 427-433, eq. 6):
/// `L = ((A_in + D^2)^(m+1) - A_in^(m+1)) / (D^(m+2) x^m 22.13^m)` with `A_in` the area draining
/// into the cell (m2), `D` the cell size (m) and `x` the flow width factor (1 for a cardinal, sqrt 2
/// for a diagonal flow direction).
pub fn desmet_govers_l(a_in_m2: f64, cell_m: f64, x: f64, m: f64) -> f64 {
    let a = a_in_m2.max(0.0);
    let d2 = cell_m * cell_m;
    ((a + d2).powf(m + 1.0) - a.powf(m + 1.0))
        / (cell_m.powf(m + 2.0) * x.powf(m) * 22.13f64.powf(m))
}

/// Sediment delivery ratio of a cell from its connectivity index (Vigiak et al. 2012,
/// Geomorphology 138, 74-88, eq. 7, as in the InVEST sediment delivery model):
/// `SDR = SDR_max / (1 + exp((IC_0 - IC) / k))`.
pub fn sdr_from_ic(ic: f64, sdr_max: f64, ic0: f64, k: f64) -> f64 {
    sdr_max / (1.0 + ((ic0 - ic) / k.max(1e-9)).exp())
}

/// Trap efficiency of a lake or reservoir (share of the inflowing sediment it keeps) from its
/// residence time in years: `TE = 1 - 0.05 / sqrt(tau)` (Voeroesmarty et al. 1997, Ambio 26,
/// 210-219, after the curve of Brune 1953; used for the global reservoir budget of
/// Voeroesmarty et al. 2003, Global and Planetary Change 39, 169-190), 0 for `tau` below
/// 0.0025 years.
pub fn trap_efficiency(residence_years: f64) -> f64 {
    if residence_years <= 0.0025 {
        return 0.0;
    }
    (1.0 - 0.05 / residence_years.sqrt()).clamp(0.0, 1.0)
}

/// Trap efficiency of an impoundment through which `flow_m3s` passes on a day (share of the
/// inflowing sediment it keeps), by the sedimentation index of Churchill (1948, local sediment) in
/// the continuous form of Espinosa-Villegas and Schnoor (2009) as written by Lewis et al. (2013,
/// Water Resources Research 49, 1017-1029, eqs. 2 and 3, read): `TE = 1.12 - 8.00 SI^-0.2` with
/// `SI = tau / u` in s2/ft, the residence time `tau = V / Q` (s) over the mean velocity
/// `u = Q L / V` (ft/s, the flow over the mean cross-section `V / L`). With the day's flow instead
/// of the annual mean it is the daily form of Lewis et al. (eq. 6), which lets floods through.
/// 0 for an empty impoundment or no flow.
pub fn churchill_trap_efficiency(volume_m3: f64, length_m: f64, flow_m3s: f64) -> f64 {
    if volume_m3 <= 0.0 || length_m <= 0.0 || flow_m3s <= 0.0 {
        return 0.0;
    }
    const FT_PER_M: f64 = 1.0 / 0.3048;
    let tau_s = volume_m3 / flow_m3s;
    let u_ft_s = flow_m3s * length_m / volume_m3 * FT_PER_M;
    let si = tau_s / u_ft_s;
    (1.12 - 8.0 * si.powf(-0.2)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Churchill's index against the form of Lewis et al. (2013, eqs. 2-3, constants 9.61e6 and
    /// 3.17e-8 for years and feet): the same value for a 9 Mm3, 10 km impoundment at 300 m3/s, and
    /// trapping that falls with the flow.
    #[test]
    fn churchill_trap_efficiency_follows_the_published_form() {
        let (v, l, q): (f64, f64, f64) = (9.0e6, 10_000.0, 300.0);
        let tau_yr = v / (q * 365.25 * 86_400.0);
        let u = 3.17e-8 * (q * 365.25 * 86_400.0) / (v / l);
        let te = (112.0 - 800.0 * (9.61e6 * tau_yr / u).powf(-0.2)) / 100.0;
        let ours = churchill_trap_efficiency(v, l, q);
        assert!((ours - te).abs() < 2e-3, "{ours} {te}");
        assert!(ours > 0.05 && ours < 0.15, "{ours}");
        assert!(churchill_trap_efficiency(v, l, 3000.0) < ours);
        assert!(churchill_trap_efficiency(v, l, 30.0) > ours);
        assert_eq!(churchill_trap_efficiency(0.0, l, q), 0.0);
    }

    #[test]
    fn erosivity_is_zero_below_the_threshold_and_follows_the_power_law() {
        let p = ErosivityParams::default();
        assert_eq!(daily_erosivity(12.0, 200, &p), 0.0);
        let e20 = daily_erosivity(20.0, 200, &p);
        let e40 = daily_erosivity(40.0, 200, &p);
        assert!((e40 / e20 - 2f64.powf(1.81)).abs() < 1e-9);
        // Richardson et al. 1983: 0.41 P^1.81 in summer, 0.18 P^1.81 in winter.
        assert!((e20 - 0.41 * 20f64.powf(1.81)).abs() < 1e-9);
        assert!((daily_erosivity(20.0, 15, &p) - 0.18 * 20f64.powf(1.81)).abs() < 1e-9);
        // A 30 mm summer day: about 193 MJ mm ha-1 h-1.
        assert!((daily_erosivity(30.0, 180, &p) - 193.0).abs() < 2.0);
    }

    #[test]
    fn epic_k_matches_hand_calculations() {
        // Silt loam: sand 20, silt 60, clay 20, organic carbon 1.5 percent.
        let (s, si, c, oc) = (20.0f64, 60.0f64, 20.0f64, 1.5f64);
        let f1 = 0.2 + 0.3 * (-0.256 * s * (1.0 - si / 100.0)).exp();
        let f2 = (si / (c + si)).powf(0.3);
        let f3 = 1.0 - 0.25 * oc / (oc + (3.72 - 2.95 * oc).exp());
        let sn = 1.0 - s / 100.0;
        let f4 = 1.0 - 0.7 * sn / (sn + (-5.51 + 22.9 * sn).exp());
        let k = epic_k(s, si, c, oc);
        assert!((k - f1 * f2 * f3 * f4 * 0.1317).abs() < 1e-12);
        // Silt soils are the most erodible, sands and clays less (order of the nomograph).
        assert!(k > epic_k(85.0, 10.0, 5.0, 1.5));
        assert!(k > epic_k(10.0, 30.0, 60.0, 1.5));
        // More organic carbon lowers K.
        assert!(epic_k(s, si, c, 4.0) < k);
        // Range of European topsoils (about 0.01 to 0.075, Panagos et al. 2014).
        assert!((0.02..0.07).contains(&k), "{k}");
    }

    #[test]
    fn slope_factors_match_the_published_forms() {
        // 5 percent: 10.8 sin + 0.03.
        let sin5 = 0.05 / (1.0f64 + 0.0025).sqrt();
        assert!((slope_factor(0.05) - (10.8 * sin5 + 0.03)).abs() < 1e-12);
        // 20 percent: 16.8 sin - 0.5 (about 2.79).
        assert!((slope_factor(0.2) - 2.794).abs() < 0.001);
        // The two branches meet closely at 9 percent.
        assert!((slope_factor(0.0899) - slope_factor(0.0901)).abs() < 0.02);
        // m: about 0.5 at 9 percent, rising towards 1 on steep slopes, 0 when flat.
        assert!(length_exponent(0.0) == 0.0);
        assert!(length_exponent(0.09) > 0.4 && length_exponent(0.09) < 0.6);
        assert!(length_exponent(1.0) > 0.7);
    }

    #[test]
    fn desmet_govers_reduces_to_the_plot_formula_on_a_uniform_slope() {
        // A uniform slope of n cells (cardinal flow) has A_in = (n-1) D^2 at the n-th cell; the
        // mean L over the slope is (lambda / 22.13)^m (Wischmeier and Smith), lambda = n D.
        let (d, m) = (25.0, 0.5);
        let n = 8;
        let mean: f64 = (0..n)
            .map(|k| desmet_govers_l(k as f64 * d * d, d, 1.0, m))
            .sum::<f64>()
            / n as f64;
        let lambda = n as f64 * d;
        assert!((mean - (lambda / 22.13).powf(m)).abs() < 1e-9);
    }

    #[test]
    fn delivery_ratio_and_trap_efficiency_have_their_published_shape() {
        assert!((sdr_from_ic(0.5, 0.8, 0.5, 2.0) - 0.4).abs() < 1e-12);
        assert!(sdr_from_ic(5.0, 0.8, 0.5, 2.0) > 0.7);
        assert!(sdr_from_ic(-5.0, 0.8, 0.5, 2.0) < 0.1);
        // A reservoir holding one year of inflow keeps 95 percent, a run-of-river pond little.
        assert!((trap_efficiency(1.0) - 0.95).abs() < 1e-12);
        assert!((trap_efficiency(0.01) - 0.5).abs() < 1e-12);
        assert_eq!(trap_efficiency(0.001), 0.0);
    }

    #[test]
    fn stones_and_permeability_change_k() {
        assert_eq!(stone_factor(5.0), 1.0);
        assert!((stone_factor(30.0) - (-0.8f64).exp()).abs() < 1e-12);
        assert!((permeability_k_shift(1.0) - 0.0032925).abs() < 1e-9);
    }
}
