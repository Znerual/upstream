//! Lake and reservoir water quality: total phosphorus, chlorophyll, cyanobacteria,
//! stratification, hypolimnetic oxygen and internal phosphorus load.
//!
//! The lake is one completely mixed box for phosphorus with a sediment store, plus a
//! two-layer thermal scheme for stratification and hypolimnetic oxygen. Units: masses in g,
//! volumes in m3, areas in m2, concentrations in mg/L (phosphorus and chlorophyll in ug/L),
//! temperatures in degrees C, time in days.
//!
//! Equations:
//! - Phosphorus retention (Vollenweider 1976, Mem. Ist. Ital. Idrobiol. 33, 53-83): in steady
//!   state TP = L / (q_s (1 + sqrt(tau))) with areal load L (mg/m2/yr), hydraulic load
//!   q_s = z / tau and residence time tau (yr). It is the steady solution of the mass balance
//!   dM/dt = L_in - Q TP - sigma V TP with the settling rate sigma = 1 / sqrt(tau) (1/yr),
//!   which is how the dynamic form is run here (Vollenweider 1976 treats sigma as a
//!   function of tau; the identity is shown in the unit test).
//! - Chlorophyll: log10 Chl = a log10 TP + b, default OECD annual-mean relation a = 0.91,
//!   b = -0.435 (Vollenweider and Kerekes 1982, OECD Eutrophication of Waters). NOT
//!   verified: the OECD report was not retrievable. The nearest published values found are
//!   in the comparison table of Phillips et al. (2008, Aquat. Ecol. 42, 213-226, table 2):
//!   slope 0.910 and constant -0.432 (R2 0.76) credited to Vollenweider (1976), and slope
//!   0.79 with constant -0.432 credited to OECD (1982). The default stays as a placeholder
//!   (see `docs/verification.md`).
//!   Scaled with temperature, 1.07^(T - 15), to give the summer peak (heuristic), and
//!   relaxed towards this value with a time constant of 1/0.1 days.
//! - Bloom: cyanobacteria bloom risk rises with chlorophyll above the WHO alert level 1
//!   (10 ug/L chlorophyll-a or 20 000 cells/mL, WHO 1999 Toxic Cyanobacteria in Water,
//!   Chorus and Bartram), with epilimnion temperature around 20 degrees C and above
//!   (Paerl and Huisman 2008, Environ. Microbiol. Rep. 1, 27; Rigosi et al. 2014, Limnol.
//!   Oceanogr. 59, 99) and with stratification. The logistic form and widths are heuristics.
//! - Internal load: when hypolimnetic oxygen falls below the anoxia threshold the
//!   sediment releases phosphorus at a rate per sediment area, limited by the mobile
//!   phosphorus in the sediment store, which fills from sedimentation. Rates by trophic
//!   state, second-hand (a 2020 lake study citing Nuernberg 1997): about 6.1 mesotrophic,
//!   10.8 eutrophic and 25.6 hypertrophic mg P/m2/day, none for oligotrophic; the Nuernberg
//!   papers themselves were not retrieved. (Nuernberg 1988, Can. J. Fish. Aquat. Sci. 45,
//!   453-462 relates release to sediment P fractions; the earlier citation to Limnol.
//!   Oceanogr. 33, 1190 could not be matched to that title.) The default is 10 mg P/m2/day.
//! - Hypolimnetic oxygen deficit: areal rate AHOD = ahod_base + ahod_per_chl Chl in
//!   g O2/m2/day, anchored on the Mortimer (1941) trophic limits 0.25 and 0.55 g/m2/day
//!   (heuristic; Cornett and Rigler 1980 give regressions on TP that were not retrieved).
//! - Oxygen saturation: table of fresh water at sea level (Standard Methods, 14.62 mg/L at
//!   0 and 9.09 mg/L at 20 degrees C).

use super::{CP_W, DAY_S, RHO_W, arrhenius, mixed_box_step};

/// Parameters of one lake or reservoir.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LakeParams {
    /// Surface area, m2.
    pub area_m2: f64,
    /// Settling loss rate of phosphorus, 1/day (Vollenweider: 1/sqrt(tau)/365).
    pub sigma_per_day: f64,
    /// Fraction of settled phosphorus buried permanently (not available for release).
    pub burial_fraction: f64,
    /// Thickness of the epilimnion when stratified, m.
    pub mixed_depth_m: f64,
    /// Minimum mean depth for stratification, m (shallower lakes stay mixed).
    pub strat_min_depth_m: f64,
    /// Epilimnion minus mixed-column temperature needed to start stratification, K.
    pub strat_onset_dt: f64,
    /// Epilimnion minus hypolimnion difference below which the lake overturns, K.
    pub overturn_dt: f64,
    /// Bulk heat exchange coefficient, W/m2/K.
    pub heat_exchange: f64,
    /// Share of the lake area that is sediment below the thermocline when stratified
    /// (assumed 0.7 for a box-shaped basin with sloping shores).
    pub hypo_sediment_fraction: f64,
    /// Chlorophyll relation: log10 Chl = chl_a log10 TP + chl_b (ug/L).
    pub chl_a: f64,
    pub chl_b: f64,
    /// Relaxation rate of chlorophyll towards its equilibrium, 1/day.
    pub chl_relax: f64,
    /// Anoxic phosphorus release rate, mg P/m2/day.
    pub p_release_mg_m2_d: f64,
    /// Hypolimnion oxygen below which release starts (full release at zero), mg/L.
    pub anoxia_threshold: f64,
    /// Hypolimnetic oxygen demand at zero chlorophyll, g O2/m2/day.
    pub ahod_base: f64,
    /// Added demand per ug/L chlorophyll, g O2/m2/day.
    pub ahod_per_chl: f64,
    /// Chlorophyll at which bloom risk is 0.5, ug/L (WHO alert level 1).
    pub bloom_chl: f64,
    /// Epilimnion temperature at which bloom risk is 0.5, degrees C.
    pub bloom_temp: f64,
    /// Bloom risk multiplier when the lake is not stratified.
    pub mixed_bloom_weight: f64,
}

impl LakeParams {
    /// Parameters from lake geometry and long-term hydrology: `area_m2`, `volume_m3` and the
    /// long-term mean outflow `mean_outflow_m3_day`. Computes the Vollenweider settling rate
    /// from the residence time (capped at 100 years).
    pub fn new(area_m2: f64, volume_m3: f64, mean_outflow_m3_day: f64) -> Self {
        let tau_yr = (volume_m3 / mean_outflow_m3_day.max(1e-9) / 365.0).clamp(1e-4, 100.0);
        Self {
            area_m2,
            sigma_per_day: 1.0 / tau_yr.sqrt() / 365.0,
            burial_fraction: 0.3,
            mixed_depth_m: 8.0,
            strat_min_depth_m: 4.0,
            strat_onset_dt: 1.0,
            overturn_dt: 0.5,
            heat_exchange: 30.0,
            hypo_sediment_fraction: 0.7,
            chl_a: 0.91,
            chl_b: -0.435,
            chl_relax: 0.1,
            p_release_mg_m2_d: 10.0,
            anoxia_threshold: 1.0,
            ahod_base: 0.2,
            ahod_per_chl: 0.05,
            bloom_chl: 10.0,
            bloom_temp: 20.0,
            mixed_bloom_weight: 0.3,
        }
    }
}

/// Water fluxes of a lake and day, from the hydrology.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LakeWater {
    /// Mean volume of the day, m3.
    pub volume: f64,
    /// Total outflow of the day (spill, release and withdrawals), m3.
    pub outflow: f64,
}

/// State of a lake.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LakeState {
    /// Total phosphorus in the water, g P.
    pub tp_g: f64,
    /// Mobile phosphorus in the sediment, g P.
    pub sediment_p_g: f64,
    /// Surface-layer temperature, degrees C (while mixed, the temperature the surface layer
    /// would have if it decoupled).
    pub t_epi: f64,
    /// Hypolimnion temperature, or the whole-column temperature while mixed, degrees C.
    pub t_hypo: f64,
    pub stratified: bool,
    /// Oxygen in the hypolimnion, g O2 (only while stratified).
    pub hypo_do_g: f64,
    /// Chlorophyll-a, ug/L.
    pub chl: f64,
    /// Bloom risk, 0..1.
    pub bloom_risk: f64,
}

impl LakeState {
    /// Initial mixed lake with `tp_ug_l` phosphorus, `volume_m3`, temperature `t` and a
    /// mobile sediment store of `sediment_p_g`.
    pub fn new(tp_ug_l: f64, volume_m3: f64, t: f64, sediment_p_g: f64) -> Self {
        Self {
            tp_g: tp_ug_l / 1000.0 * volume_m3,
            sediment_p_g,
            t_epi: t,
            t_hypo: t,
            stratified: false,
            hypo_do_g: 0.0,
            chl: 0.0,
            bloom_risk: 0.0,
        }
    }

    /// Total phosphorus, ug/L.
    pub fn tp_ug_l(&self, volume_m3: f64) -> f64 {
        self.tp_g / volume_m3.max(1.0) * 1000.0
    }
}

/// Phosphorus budget of one day, g P.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LakeDay {
    pub load_in: f64,
    pub outflow: f64,
    /// Settled to the sediment (before burial).
    pub settled: f64,
    /// Buried permanently.
    pub buried: f64,
    /// Internal load released from the sediment.
    pub released: f64,
    pub water_change: f64,
    pub sediment_change: f64,
    /// Hypolimnetic oxygen, mg/L (0 when mixed or no hypolimnion).
    pub hypo_do_mg_l: f64,
}

impl LakeDay {
    /// `load_in - outflow - buried - water change - sediment change`; zero up to rounding.
    pub fn residual(&self) -> f64 {
        self.load_in - self.outflow - self.buried - self.water_change - self.sediment_change
    }
}

/// Dissolved oxygen saturation of fresh water at sea level, mg/L, by linear interpolation of
/// the standard table (0 to 30 degrees C).
pub fn oxygen_saturation(temp_c: f64) -> f64 {
    const T: [f64; 7] = [0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0];
    const C: [f64; 7] = [14.62, 12.77, 11.29, 10.08, 9.09, 8.26, 7.56];
    let t = temp_c.clamp(0.0, 30.0);
    let i = ((t / 5.0) as usize).min(5);
    C[i] + (C[i + 1] - C[i]) * (t - T[i]) / 5.0
}

/// Chlorophyll equilibrium for a TP concentration (ug/L), before the temperature scaling.
pub fn chlorophyll_from_tp(p: &LakeParams, tp_ug_l: f64) -> f64 {
    if tp_ug_l <= 0.0 {
        0.0
    } else {
        10f64.powf(p.chl_a * tp_ug_l.log10() + p.chl_b)
    }
}

/// WHO alert level for cyanobacteria-dominated waters: 0 below 10 ug/L chlorophyll-a, 1
/// from 10 (about 20 000 cells/mL), 2 from 50 ug/L (about 100 000 cells/mL), after WHO 1999.
pub fn who_alert_level(chl_ug_l: f64) -> u8 {
    if chl_ug_l >= 50.0 {
        2
    } else if chl_ug_l >= 10.0 {
        1
    } else {
        0
    }
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// Advances a lake one day. `load_p_g` is the phosphorus load reaching the lake (river
/// inflow plus direct loads), `air_temp_c` the daily air temperature. Returns the budget.
pub fn step(
    p: &LakeParams,
    s: &mut LakeState,
    water: &LakeWater,
    load_p_g: f64,
    air_temp_c: f64,
) -> LakeDay {
    let v = water.volume.max(1.0);
    let z = v / p.area_m2.max(1.0);
    let h_epi = p.mixed_depth_m.min(z).max(0.1);
    let k_of = |h: f64| p.heat_exchange * DAY_S / (RHO_W * CP_W * h);
    let relax = |t: f64, k: f64| air_temp_c + (t - air_temp_c) * (-k).exp();

    // Thermal scheme and oxygen.
    let frac_hypo = (1.0 - h_epi / z).max(0.0);
    let v_hypo = v * frac_hypo;
    // Box-shaped basin: the sediment below the thermocline is a fixed share of the lake
    // area, so shore slopes are covered by `hypo_sediment_fraction`.
    let a_hypo = if v_hypo > 0.0 {
        p.area_m2 * p.hypo_sediment_fraction
    } else {
        0.0
    };
    if s.stratified {
        s.t_epi = relax(s.t_epi, k_of(h_epi)).max(0.0);
        if s.t_epi - s.t_hypo < p.overturn_dt || v_hypo < 1.0 {
            let t = s.t_epi * (1.0 - frac_hypo) + s.t_hypo * frac_hypo;
            s.t_epi = t;
            s.t_hypo = t;
            s.stratified = false;
            s.hypo_do_g = 0.0;
        }
    } else {
        // Mixed: the surface layer and the whole column warm at different rates; the
        // surface layer decouples once it is warmer than the column by `strat_onset_dt`.
        s.t_epi = relax(s.t_epi, k_of(h_epi)).max(0.0);
        s.t_hypo = relax(s.t_hypo, k_of(z)).max(0.0);
        if z >= p.strat_min_depth_m
            && v_hypo >= 1.0
            && s.t_hypo >= 4.0
            && s.t_epi - s.t_hypo >= p.strat_onset_dt
        {
            s.stratified = true;
            s.hypo_do_g = oxygen_saturation(s.t_hypo) * v_hypo;
        } else if z < p.strat_min_depth_m {
            // Shallow lakes stay uniform.
            s.t_epi = s.t_hypo;
        }
    }
    if s.stratified {
        let ahod = p.ahod_base + p.ahod_per_chl * s.chl;
        s.hypo_do_g = (s.hypo_do_g - ahod * a_hypo).max(0.0);
        s.hypo_do_g = s.hypo_do_g.min(oxygen_saturation(s.t_hypo) * v_hypo);
    }
    let hypo_do_mg_l = if s.stratified {
        s.hypo_do_g / v_hypo.max(1.0)
    } else {
        0.0
    };

    // Internal load.
    let released = if s.stratified && hypo_do_mg_l < p.anoxia_threshold {
        let f_an = (1.0 - hypo_do_mg_l / p.anoxia_threshold).clamp(0.0, 1.0);
        (f_an * p.p_release_mg_m2_d / 1000.0 * a_hypo).min(s.sediment_p_g)
    } else {
        0.0
    };
    s.sediment_p_g -= released;

    // Phosphorus mass balance.
    let m0 = s.tp_g;
    let b = mixed_box_step(
        m0,
        load_p_g + released,
        v,
        water.outflow,
        p.sigma_per_day,
        1.0,
    );
    s.tp_g = b.mass;
    let buried = b.decay * p.burial_fraction.clamp(0.0, 1.0);
    s.sediment_p_g += b.decay - buried;

    // Chlorophyll and bloom risk.
    let tp = s.tp_ug_l(v);
    let temp_factor = arrhenius(1.0, 1.07, s.t_epi + 5.0);
    let chl_eq = chlorophyll_from_tp(p, tp) * temp_factor;
    s.chl += (chl_eq - s.chl) * (1.0 - (-p.chl_relax).exp());
    let strat_w = if s.stratified {
        1.0
    } else {
        p.mixed_bloom_weight
    };
    s.bloom_risk =
        logistic((s.chl - p.bloom_chl) / 3.0) * logistic((s.t_epi - p.bloom_temp) / 2.5) * strat_w;

    LakeDay {
        load_in: load_p_g,
        outflow: b.out,
        settled: b.decay,
        buried,
        released,
        water_change: b.mass - m0,
        sediment_change: (b.decay - buried) - released,
        hypo_do_mg_l,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seasonal_air(day: usize) -> f64 {
        10.0 + 12.0 * (2.0 * std::f64::consts::PI * (day as f64 - 110.0) / 365.0).sin()
    }

    #[test]
    fn steady_state_matches_vollenweider() {
        // L = 600 mg/m2/yr, z = 10 m, tau = 2 yr: TP = L / (qs (1 + sqrt tau)), qs = z / tau.
        let area = 1.0e7;
        let z = 10.0;
        let v = area * z;
        let tau_yr: f64 = 2.0;
        let q_day = v / (tau_yr * 365.0);
        let l_areal = 600.0; // mg/m2/yr
        let load_day = l_areal * area / 1000.0 / 365.0; // g/day
        let expected = l_areal / (z / tau_yr * (1.0 + tau_yr.sqrt())); // mg/m3 = ug/L
        let p = LakeParams::new(area, v, q_day);
        let mut s = LakeState::new(1.0, v, 10.0, 0.0);
        let w = LakeWater {
            volume: v,
            outflow: q_day,
        };
        // Cold, well-mixed lake: no stratification, no internal load.
        for _ in 0..(365 * 30) {
            step(&p, &mut s, &w, load_day, 4.0);
        }
        let tp = s.tp_ug_l(v);
        assert!((tp - expected).abs() / expected < 1e-3, "{tp} {expected}");
        // Retention R = 1 - Q TP / L_in equals sigma-based retention 1 / (1 + 1/sqrt(tau)).
        let r = 1.0 - q_day * tp / 1000.0 / load_day;
        assert!((r - 1.0 / (1.0 + 1.0 / tau_yr.sqrt())).abs() < 1e-3);
    }

    #[test]
    fn phosphorus_budget_closes_with_internal_load() {
        let area = 5.0e6;
        let v = area * 12.0;
        let p = LakeParams::new(area, v, v / 400.0);
        let mut s = LakeState::new(40.0, v, 5.0, 2.0e6);
        let w = LakeWater {
            volume: v,
            outflow: v / 400.0,
        };
        let start = s.tp_g + s.sediment_p_g;
        let (mut input, mut out, mut buried) = (0.0, 0.0, 0.0);
        let mut released = 0.0;
        for d in 0..(365 * 3) {
            let day = step(&p, &mut s, &w, 6000.0, seasonal_air(d % 365));
            assert!(day.residual().abs() < 1e-6 * (1.0 + day.load_in));
            assert!(s.tp_g >= 0.0 && s.sediment_p_g >= 0.0 && s.chl >= 0.0);
            assert!((0.0..=1.0).contains(&s.bloom_risk));
            input += day.load_in;
            out += day.outflow;
            buried += day.buried;
            released += day.released;
        }
        let end = s.tp_g + s.sediment_p_g;
        assert!((start + input - out - buried - end).abs() < 1e-6 * (start + input));
        assert!(
            released > 0.0,
            "a productive stratified lake must release P"
        );
    }

    #[test]
    fn summer_blooms_and_anoxia_in_productive_lake() {
        let area = 5.0e6;
        let v = area * 12.0;
        let q = v / 400.0;
        let p = LakeParams::new(area, v, q);
        let w = LakeWater {
            volume: v,
            outflow: q,
        };
        let run = |load: f64| {
            let mut s = LakeState::new(60.0, v, 5.0, 1.0e6);
            let (mut summer, mut winter, mut strat_summer, mut strat_winter) =
                (0.0f64, 0.0f64, false, false);
            let mut anoxic = false;
            for d in 0..(365 * 4) {
                let day = step(&p, &mut s, &w, load, seasonal_air(d % 365));
                if d >= 365 * 3 {
                    let doy = d % 365;
                    if (170..260).contains(&doy) {
                        summer = summer.max(s.bloom_risk);
                        strat_summer |= s.stratified;
                        anoxic |= day.hypo_do_mg_l < 1.0 && s.stratified;
                    }
                    if !(50..345).contains(&doy) {
                        winter = winter.max(s.bloom_risk);
                        strat_winter |= s.stratified;
                    }
                }
            }
            (
                summer,
                winter,
                strat_summer,
                strat_winter,
                anoxic,
                s.tp_ug_l(v),
            )
        };
        let (summer, winter, ss, sw, anoxic, tp_hi) = run(9000.0);
        assert!(ss && !sw, "stratified in summer, mixed in winter");
        assert!(summer > 0.5 && winter < 0.05, "{summer} {winter}");
        assert!(anoxic);
        // Low load: no bloom, oxic hypolimnion.
        let (summer_lo, _, _, _, anoxic_lo, tp_lo) = run(300.0);
        assert!(summer_lo < 0.1, "{summer_lo}");
        assert!(!anoxic_lo);
        assert!(tp_lo < tp_hi);
    }

    #[test]
    fn oecd_reference_value() {
        // log10 Chl = 0.91 log10 TP - 0.435 gives about 12.9 ug/L at TP = 50 ug/L.
        let p = LakeParams::new(1.0e6, 1.0e7, 1.0e4);
        let chl = chlorophyll_from_tp(&p, 50.0);
        assert!((chl - 12.9).abs() < 0.2, "{chl}");
        assert_eq!(who_alert_level(chl), 1);
        assert!((oxygen_saturation(20.0) - 9.09).abs() < 1e-9);
    }
}
