//! Aquifer water quality: nitrate with vadose-zone delay, salinity, geogenic arsenic and
//! fluoride.
//!
//! Units: masses in g (nitrate as g N), volumes in m3, concentrations in mg/L, time in days
//! unless a name says years.
//!
//! - Nitrate leaves the root zone as a leaching flux (surplus times leaching fraction) and
//!   travels through the vadose zone before it reaches the water table. The travel time is
//!   decades where the vadose zone is thick (Ascott et al. 2017, Nat. Commun. 8, 1416: a
//!   global 1900-2000 nitrate storage of 605 to 1814 Tg N in the vadose zone). The delay is a
//!   cascade of `n` equal linear reservoirs with total mean travel time `tau`, which gives a
//!   gamma-distributed travel time with a lag before the response (Nash 1957 cascade); plug
//!   flow estimate for the mean: tau = depth * volumetric water content / recharge.
//! - The saturated zone is a completely mixed box (aquifer water volume from the groundwater
//!   module) with outflow (baseflow, drains, pumping) and optional first-order
//!   denitrification, [`crate::quality::mixed_box_step`].
//! - Salinity is a conservative mass in the same box, with loads from recharge water and
//!   from outside (irrigation return, intrusion computed by the groundwater module).
//! - Arsenic and fluoride are static inputs from geogenic probability maps (Podgorski and
//!   Berg 2020, Science 368, 845; Podgorski and Berg 2022, Nat. Commun. 13, 4232): the
//!   module only compares them with guideline values.
//! - Guideline values, verified in WHO Guidelines for drinking-water quality, 4th ed.
//!   incorporating the 1st addendum (2017), chemical fact sheet table: nitrate 50 mg/L as
//!   NO3 ("based on short-term effects", 11.3 mg/L as N), arsenic 10 ug/L (marked A, T:
//!   provisional because of analytical and treatment limits), fluoride 1.5 mg/L, microcystin-LR
//!   1 ug/L (provisional, total free plus cell-bound). The WHO 2020 background document
//!   "Cyanobacterial toxins: microcystins" (WHO/HEP/ECH/WSH/2020.6, section 8.1) keeps a
//!   provisional lifetime guideline value of 1 ug/L for microcystins and adds a short-term
//!   value of 12 ug/L (for about two weeks) and a recreational value of 24 ug/L.

use super::mixed_box_step;

/// Ratio of molar masses NO3 / N.
pub const NO3_PER_N: f64 = 62.004 / 14.007;

/// Converts mg N/L to mg NO3/L.
pub fn nitrate_n_to_no3(mg_n_l: f64) -> f64 {
    mg_n_l * NO3_PER_N
}

/// WHO guideline values for drinking water.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Guidelines {
    /// Nitrate, mg/L as NO3.
    pub nitrate_no3_mg_l: f64,
    /// Arsenic, ug/L.
    pub arsenic_ug_l: f64,
    /// Fluoride, mg/L.
    pub fluoride_mg_l: f64,
    /// Microcystin-LR, ug/L.
    pub microcystin_ug_l: f64,
}

impl Default for Guidelines {
    fn default() -> Self {
        Self {
            nitrate_no3_mg_l: 50.0,
            arsenic_ug_l: 10.0,
            fluoride_mg_l: 1.5,
            microcystin_ug_l: 1.0,
        }
    }
}

/// Mean vadose-zone travel time in years from a plug-flow estimate: `depth_m` of unsaturated
/// zone, volumetric water content `theta` (m3/m3, typically 0.1 to 0.3) and `recharge_mm_yr`.
pub fn vadose_travel_time_years(depth_m: f64, theta: f64, recharge_mm_yr: f64) -> f64 {
    depth_m.max(0.0) * theta.max(0.0) / (recharge_mm_yr.max(1e-3) / 1000.0)
}

/// Vadose zone as a cascade of linear reservoirs holding nitrate-N (g).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vadose {
    /// Stored nitrate-N per reservoir, g.
    pub stores: Vec<f64>,
    /// Outflow rate of each reservoir, 1/day.
    rate_per_day: f64,
}

impl Vadose {
    /// `n_tanks` reservoirs (at least 1) with total mean travel time `tau_years`.
    pub fn new(n_tanks: usize, tau_years: f64) -> Self {
        let n = n_tanks.max(1);
        Self {
            stores: vec![0.0; n],
            rate_per_day: n as f64 / (tau_years.max(1e-3) * 365.0),
        }
    }

    /// Fills the cascade with the steady-state storage for a constant leaching flux
    /// `leaching_g_day` (long-term fertiliser history before the simulation).
    pub fn spin_up(&mut self, leaching_g_day: f64) {
        // Fixed point of the daily scheme of `step`: s = (s + L) (1 - frac) with the
        // outflow fraction frac = 1 - exp(-rate).
        let frac = -(-self.rate_per_day).exp_m1();
        for s in &mut self.stores {
            *s = leaching_g_day * (1.0 - frac) / frac;
        }
    }

    /// Total stored nitrate-N, g.
    pub fn total(&self) -> f64 {
        self.stores.iter().sum()
    }

    /// Adds the day's leaching (g N) and returns the nitrate-N reaching the water table, g.
    /// The scheme moves mass between reservoirs and conserves it exactly.
    pub fn step(&mut self, leaching_g: f64) -> f64 {
        let frac = -(-self.rate_per_day).exp_m1();
        let mut inflow = leaching_g.max(0.0);
        for s in &mut self.stores {
            *s += inflow;
            let out = *s * frac;
            *s -= out;
            inflow = out;
        }
        inflow
    }
}

/// Saturated-zone quality state of one aquifer cell or unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AquiferQuality {
    /// Nitrate-N in the saturated zone, g N.
    pub nitrate_n_g: f64,
    /// Dissolved solids in the saturated zone, g.
    pub tds_g: f64,
}

/// Daily water fluxes of an aquifer cell from the groundwater module.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AquiferWater {
    /// Mean saturated water volume of the day (area times thickness times specific yield), m3.
    pub volume: f64,
    /// Total outflow (drain to rivers, pumping, lateral), m3 per day.
    pub outflow: f64,
}

/// Mass balance of the day, g.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AquiferDay {
    pub nitrate_in: f64,
    pub nitrate_out: f64,
    pub nitrate_denitrified: f64,
    pub nitrate_storage_change: f64,
    pub tds_in: f64,
    pub tds_out: f64,
    pub tds_storage_change: f64,
}

impl AquiferQuality {
    /// Initial state from concentrations (mg N/L, mg/L) and volume (m3).
    pub fn new(nitrate_n_mg_l: f64, tds_mg_l: f64, volume_m3: f64) -> Self {
        Self {
            nitrate_n_g: nitrate_n_mg_l * volume_m3,
            tds_g: tds_mg_l * volume_m3,
        }
    }

    /// Nitrate as mg NO3/L.
    pub fn nitrate_no3_mg_l(&self, volume_m3: f64) -> f64 {
        nitrate_n_to_no3(self.nitrate_n_g / volume_m3.max(1.0))
    }

    /// Dissolved solids, mg/L.
    pub fn tds_mg_l(&self, volume_m3: f64) -> f64 {
        self.tds_g / volume_m3.max(1.0)
    }

    /// Advances one day. `nitrate_in_g` is the output of [`Vadose::step`], `tds_in_g` the
    /// salt carried by recharge and external sources, `k_denit` the denitrification rate in
    /// 1/day (0 for a conservative aquifer).
    pub fn step(
        &mut self,
        w: &AquiferWater,
        nitrate_in_g: f64,
        tds_in_g: f64,
        k_denit: f64,
    ) -> AquiferDay {
        let n = mixed_box_step(
            self.nitrate_n_g,
            nitrate_in_g,
            w.volume,
            w.outflow,
            k_denit,
            1.0,
        );
        let t = mixed_box_step(self.tds_g, tds_in_g, w.volume, w.outflow, 0.0, 1.0);
        let day = AquiferDay {
            nitrate_in: nitrate_in_g,
            nitrate_out: n.out,
            nitrate_denitrified: n.decay,
            nitrate_storage_change: n.mass - self.nitrate_n_g,
            tds_in: tds_in_g,
            tds_out: t.out,
            tds_storage_change: t.mass - self.tds_g,
        };
        self.nitrate_n_g = n.mass;
        self.tds_g = t.mass;
        day
    }

    /// [`Self::step`] of a cell with a reduced part `r` ([`super::coupling::ReducedPart`]): each part gets its share
    /// of the water and of the nitrate.
    pub fn step_parts(
        &mut self,
        w: &AquiferWater,
        nitrate_in_g: f64,
        tds_in_g: f64,
        k_denit: f64,
        r: &mut super::coupling::ReducedPart,
    ) -> AquiferDay {
        let before = self.nitrate_n_g;
        let part = |mass: f64, share: f64, k: f64| {
            let (v, q) = (share * w.volume, share * w.outflow);
            mixed_box_step(mass, share * nitrate_in_g, v, q, k, 1.0)
        };
        let oxic = part((before - r.nitrate_n_g).max(0.0), 1.0 - r.share, k_denit);
        let reduced = part(r.nitrate_n_g, r.share, k_denit + r.k_per_day);
        let mut day = self.step(w, 0.0, tds_in_g, 0.0);
        r.nitrate_n_g = reduced.mass;
        self.nitrate_n_g = oxic.mass + reduced.mass;
        day.nitrate_in = nitrate_in_g;
        day.nitrate_out = oxic.out + reduced.out;
        day.nitrate_denitrified = oxic.decay + reduced.decay;
        day.nitrate_storage_change = self.nitrate_n_g - before;
        day
    }
}

/// Static geogenic hazard of a cell, from the input maps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GeogenicHazard {
    /// Probability that a well exceeds the arsenic guideline (0..1).
    pub p_arsenic: f64,
    /// Probability that a well exceeds the fluoride guideline (0..1).
    pub p_fluoride: f64,
    /// Arsenic in contaminated wells, ug/L.
    pub arsenic_ug_l: f64,
    /// Fluoride in contaminated wells, mg/L.
    pub fluoride_mg_l: f64,
}

/// Result of the drawing of a new well.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WellChemistry {
    pub arsenic_ug_l: f64,
    pub fluoride_mg_l: f64,
}

impl GeogenicHazard {
    /// Chemistry of a new well from two uniform random numbers in 0..1 supplied by the
    /// caller (the crate has no random state): the well is contaminated with probability
    /// `p_*`.
    pub fn draw_well(&self, u_arsenic: f64, u_fluoride: f64) -> WellChemistry {
        WellChemistry {
            arsenic_ug_l: if u_arsenic < self.p_arsenic {
                self.arsenic_ug_l
            } else {
                0.0
            },
            fluoride_mg_l: if u_fluoride < self.p_fluoride {
                self.fluoride_mg_l
            } else {
                0.0
            },
        }
    }

    /// Expected share of wells above the guidelines (arsenic, fluoride).
    pub fn exceedance_shares(&self, g: &Guidelines) -> (f64, f64) {
        (
            if self.arsenic_ug_l > g.arsenic_ug_l {
                self.p_arsenic
            } else {
                0.0
            },
            if self.fluoride_mg_l > g.fluoride_mg_l {
                self.p_fluoride
            } else {
                0.0
            },
        )
    }
}

/// Hazard quotient: concentration over guideline value (above 1 exceeds the guideline).
pub fn hazard_quotient(concentration: f64, guideline: f64) -> f64 {
    concentration / guideline
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vadose_conserves_mass_and_delays() {
        let mut v = Vadose::new(3, 30.0);
        let mut input = 0.0;
        let mut output = 0.0;
        // Constant leaching of 1000 g/day for 5 years: little arrives; then stop.
        for d in 0..(365 * 100) {
            let l = if d < 365 * 5 { 1000.0 } else { 0.0 };
            input += l;
            let out = v.step(l);
            output += out;
            if d == 365 * 5 {
                // Cascade of 3 with 30-year mean: after 5 years only a small share has passed.
                assert!(output / input < 0.2, "{}", output / input);
            }
        }
        assert!((input - output - v.total()).abs() < 1e-6 * input);
        // After 100 years most of the pulse has arrived.
        assert!(output / input > 0.9);
    }

    #[test]
    fn nitrate_response_to_reduced_fertiliser_takes_decades() {
        // Spin up under 20 kg N/ha/yr on 10 km2, then halve the leaching.
        let area_ha = 1000.0;
        let leach = 20.0 * 1000.0 * area_ha / 365.0; // g/day
        let tau = vadose_travel_time_years(30.0, 0.2, 100.0); // 60 years
        assert!((tau - 60.0).abs() < 1e-9);
        let mut vad = Vadose::new(4, tau);
        vad.spin_up(leach);
        let volume = 1.0e6 * 10.0 * 0.1; // 10 km2, 10 m, 0.1
        let outflow = leach / 8.0; // steady state: leach = C Q with C = 8 mg N/L
        let w = AquiferWater { volume, outflow };
        let c_ss = leach / w.outflow;
        let mut aq = AquiferQuality::new(c_ss, 0.0, volume);
        let (mut nin, mut nout, mut den) = (0.0, 0.0, 0.0);
        let start = aq.nitrate_n_g + vad.total();
        let mut c_10y = 0.0;
        let mut c_60y = 0.0;
        for d in 0..(365 * 100) {
            let arriving = vad.step(0.5 * leach);
            nin += 0.5 * leach;
            let day = aq.step(&w, arriving, 0.0, 0.0);
            nout += day.nitrate_out;
            den += day.nitrate_denitrified;
            if d == 365 * 10 {
                c_10y = aq.nitrate_n_g / volume;
            }
            if d == 365 * 60 {
                c_60y = aq.nitrate_n_g / volume;
            }
            assert!(aq.nitrate_n_g >= 0.0);
        }
        // Budget: start + input = out + denitrified + end storage.
        let end = aq.nitrate_n_g + vad.total();
        assert!((start + nin - nout - den - end).abs() < 1e-8 * (start + nin));
        // After 10 years the concentration has barely moved (delay), after 60 years it has
        // fallen noticeably, and it approaches half the old value only much later.
        assert!(c_10y > 0.95 * c_ss, "{c_10y} {c_ss}");
        assert!(c_60y < 0.85 * c_ss && c_60y > 0.5 * c_ss, "{c_60y} {c_ss}");
        assert!((aq.nitrate_n_g / volume - 0.5 * c_ss).abs() < 0.15 * c_ss);
    }

    #[test]
    fn salinity_is_conservative_and_converges() {
        let mut aq = AquiferQuality::new(0.0, 200.0, 1.0e6);
        let w = AquiferWater {
            volume: 1.0e6,
            outflow: 500.0,
        };
        // Inflow salt 100 kg/day -> steady state C = L/Q = 200 mg/L.
        let mut s_in = 0.0;
        let mut s_out = 0.0;
        for _ in 0..(365 * 20) {
            let d = aq.step(&w, 0.0, 1.0e5, 0.0);
            s_in += d.tds_in;
            s_out += d.tds_out;
        }
        assert!((200.0e6 + s_in - s_out - aq.tds_g).abs() < 1e-3 * s_in);
        assert!((aq.tds_mg_l(1.0e6) - 200.0).abs() < 1.0);
    }

    #[test]
    fn guidelines_and_hazards() {
        let g = Guidelines::default();
        assert_eq!(g.nitrate_no3_mg_l, 50.0);
        // 11.3 mg N/L is the 50 mg/L nitrate guideline.
        assert!((nitrate_n_to_no3(11.29) - 50.0).abs() < 0.1);
        let h = GeogenicHazard {
            p_arsenic: 0.3,
            p_fluoride: 0.1,
            arsenic_ug_l: 40.0,
            fluoride_mg_l: 1.2,
        };
        assert_eq!(h.exceedance_shares(&g), (0.3, 0.0));
        assert_eq!(h.draw_well(0.2, 0.2).arsenic_ug_l, 40.0);
        assert_eq!(h.draw_well(0.5, 0.05).arsenic_ug_l, 0.0);
        assert!(hazard_quotient(40.0, g.arsenic_ug_l) > 1.0);
    }
}
