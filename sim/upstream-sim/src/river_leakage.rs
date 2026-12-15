//! Leakage of rivers into the aquifer cells below them (river-bank infiltration).
//!
//! A cell drains to its river when its head is above the drain level (`crate::groundwater`,
//! MODFLOW drain package). Where the head lies below the river, a river with a permeable bed
//! loses water to the aquifer instead: the gravel aquifers along the Danube, the March, the Leitha
//! and the Mur take river water through their banks. The flux follows the river package of
//! MODFLOW (Harbaugh 2005, USGS Techniques and Methods 6-A16, chapter on the River package; the
//! same form in MODFLOW 6, Langevin et al. 2017, USGS Techniques and Methods 6-A55):
//!
//! `Q = C (H_riv - h)` for `h > R_bot`, `Q = C (H_riv - R_bot)` for `h <= R_bot`,
//!
//! with the river stage `H_riv` at the cell's drain level (the river at the unit outlet), the bed
//! bottom `R_bot = H_riv - M` (bed thickness `M`) and the riverbed conductance
//! `C = K_b L W / M` (bed conductivity `K_b`, reach length `L`, channel width `W`). The width
//! comes from the downstream hydraulic geometry at the reach's mean flow, `W = 7.2 Q^0.5`
//! (Moody and Troutman 2002, as in [`crate::channel`]); a dry reach has no width and loses
//! nothing. Only the losing side is added here: a cell above its drain level keeps its calibrated
//! drain.
//!
//! Coupling in the basin ([`crate::basin::Basin`], same pattern as the managed recharge of
//! [`crate::managed_recharge`]): every day the cell asks its reach for `Q` at the head of the
//! start of the day, as a withdrawal; the routing gives what the reach can supply; the water
//! enters the cell as recharge the next day, with the nitrate and solids of the river water. The
//! request is at most half of what would lift the cell to the river stage, so the explicit lag
//! cannot overshoot. The steady start of the heads ([`crate::groundwater::Aquifer::steady_state`])
//! takes the same flux as a head-dependent term.
//!
//! Units: m, m2/s, m3, m3/s, days.

use crate::channel::hydraulic_geometry;
use crate::groundwater::Aquifer;

/// Riverbed properties, region-independent constants (`regions/common/groundwater.toml`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LeakageParams {
    /// Hydraulic conductivity of the riverbed, m/s.
    pub bed_conductivity_ms: f64,
    /// Thickness of the riverbed, m.
    pub bed_thickness_m: f64,
    /// Largest share of a reach's outflow of the day before that its cells take in a day: a
    /// losing reach keeps water for the nitrate and solids of its sources (a reach emptied by its
    /// bed would hold a day's local load in a few litres).
    pub max_share_of_flow: f64,
    /// Mean flow below which a reach does not leak, m3/s (0: every reach).
    pub min_mean_flow_m3s: f64,
    /// Depth below its river beyond which a cell counts as disconnected and takes no river water,
    /// m (0: no limit): judged once, on the steady heads without leakage of the first spin-up
    /// cycle. A cell far below the stream of its unit is a plateau or terrace above an incised
    /// valley (Traun-Enns-Platte), not the gravel floor beside a river.
    pub max_head_below_m: f64,
}

impl Default for LeakageParams {
    /// The riverbed of the MODFLOW valley-aquifer settings (`regions/common/modflow.toml`).
    fn default() -> Self {
        Self {
            bed_conductivity_ms: 1.0e-5,
            bed_thickness_m: 1.0,
            max_share_of_flow: 0.5,
            min_mean_flow_m3s: 0.0,
            max_head_below_m: 0.0,
        }
    }
}

impl LeakageParams {
    /// Reads `[river_leakage] bed_conductivity_ms, bed_thickness_m` of a TOML table; missing keys
    /// keep the defaults.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let value: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| format!("groundwater table: {e}"))?;
        let d = Self::default();
        let t = value.get("river_leakage");
        let num = |k: &str, default: f64| -> Result<f64, String> {
            match t.and_then(|t| t.get(k)) {
                None => Ok(default),
                Some(v) => v
                    .as_float()
                    .or_else(|| v.as_integer().map(|i| i as f64))
                    .ok_or(format!("river_leakage.{k} is not a number")),
            }
        };
        let p = Self {
            bed_conductivity_ms: num("bed_conductivity_ms", d.bed_conductivity_ms)?,
            bed_thickness_m: num("bed_thickness_m", d.bed_thickness_m)?,
            max_share_of_flow: num("max_share_of_flow", d.max_share_of_flow)?,
            min_mean_flow_m3s: num("min_mean_flow_m3s", d.min_mean_flow_m3s)?,
            max_head_below_m: num("max_head_below_m", d.max_head_below_m)?,
        };
        if p.bed_conductivity_ms < 0.0
            || p.bed_thickness_m <= 0.0
            || !(0.0..=1.0).contains(&p.max_share_of_flow)
        {
            return Err(
                "river_leakage: conductivity must be >= 0, thickness > 0, share of flow in 0..1"
                    .into(),
            );
        }
        Ok(p)
    }

    /// Like [`LeakageParams::from_toml`], `None` when the table sets `enabled = false` (or has no
    /// `[river_leakage]` table).
    pub fn from_toml_enabled(text: &str) -> Result<Option<Self>, String> {
        let value: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| format!("groundwater table: {e}"))?;
        let on = value
            .get("river_leakage")
            .and_then(|t| t.get("enabled"))
            .is_none_or(|v| v.as_bool().unwrap_or(true));
        if value.get("river_leakage").is_none() || !on {
            return Ok(None);
        }
        Self::from_toml(text).map(Some)
    }

    /// Riverbed conductance of a reach of `length_km` at the mean flow `mean_m3s`, m2/s.
    pub fn conductance_m2s(&self, length_km: f64, mean_m3s: f64) -> f64 {
        if mean_m3s <= 0.0 || length_km <= 0.0 || mean_m3s < self.min_mean_flow_m3s {
            return 0.0;
        }
        let (width, _) = hydraulic_geometry(mean_m3s);
        self.bed_conductivity_ms * length_km * 1000.0 * width / self.bed_thickness_m
    }
}

/// River leakage of a basin: requests, the water taken from the reaches that waits a day, and
/// its nitrate and solids.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RiverLeakage {
    pub params: LeakageParams,
    /// Water asked from every reach today, m3.
    pub requested_m3: Vec<f64>,
    /// Water taken from the reaches that enters the cells tomorrow, m3.
    pub pending_m3: Vec<f64>,
    /// Nitrate-N and dissolved solids of that water, g.
    pub pending_n_g: Vec<f64>,
    pub pending_tds_g: Vec<f64>,
    /// Cells judged disconnected from their river (`LeakageParams::max_head_below_m`; empty until
    /// the first spin-up cycle has judged them).
    pub disconnected: Vec<bool>,
    /// Outflow of every reach on the day before, m3 (caps the request).
    pub last_outflow_m3: Vec<f64>,
    /// Water that entered every cell from its river today (yesterday's take), m3, and its
    /// nitrate-N and dissolved solids, g.
    pub delivered_m3: Vec<f64>,
    pub delivered_n_g: Vec<f64>,
    pub delivered_tds_g: Vec<f64>,
}

impl RiverLeakage {
    pub fn new(params: LeakageParams, units: usize) -> Self {
        Self {
            params,
            requested_m3: vec![0.0; units],
            pending_m3: vec![0.0; units],
            pending_n_g: vec![0.0; units],
            pending_tds_g: vec![0.0; units],
            disconnected: Vec::new(),
            last_outflow_m3: vec![0.0; units],
            delivered_m3: vec![0.0; units],
            delivered_n_g: vec![0.0; units],
            delivered_tds_g: vec![0.0; units],
        }
    }

    /// Sets the riverbed conductance of every cell of `aquifer` from the reach lengths (km) and
    /// mean flows (m3/s), at most the conductance whose largest flux `C M` is
    /// `max_share_of_flow` of the mean flow.
    pub fn set_conductance(&self, aquifer: &mut Aquifer, length_km: &[f64], mean_m3s: &[f64]) {
        aquifer.river_conductance_m2s = length_km
            .iter()
            .zip(mean_m3s)
            .enumerate()
            .map(|(i, (l, q))| {
                if self.disconnected.get(i).copied().unwrap_or(false) {
                    return 0.0;
                }
                // The steady state has no daily flow: its leakage stays within the same share of
                // the mean flow (at most `C M`).
                let cap = self.params.max_share_of_flow * q.max(0.0) / self.params.bed_thickness_m;
                self.params.conductance_m2s(*l, *q).min(cap)
            })
            .collect();
        aquifer.river_bed_thickness_m = self.params.bed_thickness_m;
    }

    /// Today's request of every cell from its reach at the current heads, m3 over `dt_s`: the
    /// river-package flux, at most half the water that lifts the cell to the river stage and at
    /// most `max_share_of_flow` of the reach's outflow of the day before; nothing from the reaches
    /// marked in `excluded` (a lake or reservoir at the outlet: the routing takes a withdrawal of
    /// such a unit from the water body, whose bed is sealed by its deposits, and a small body
    /// drained by the request held its nitrate in a few cubic metres).
    pub fn request(&mut self, aquifer: &Aquifer, excluded: &[bool], dt_s: f64) -> &[f64] {
        let n = aquifer.cells.len();
        self.requested_m3.resize(n, 0.0);
        for i in 0..n {
            if excluded.get(i).copied().unwrap_or(false) {
                self.requested_m3[i] = 0.0;
                continue;
            }
            let (q, _) = aquifer.river_inflow_m3s(i);
            let c = &aquifer.cells[i];
            let room = 0.5 * c.specific_yield * c.area_m2 * (c.drain_m - aquifer.head[i]).max(0.0);
            let flow =
                self.params.max_share_of_flow * self.last_outflow_m3.get(i).copied().unwrap_or(0.0);
            self.requested_m3[i] = (q * dt_s).min(room).min(flow).max(0.0);
        }
        &self.requested_m3
    }

    /// Records what the reaches gave (`taken_share` per reach, 0 to 1, of today's request) and
    /// their outflow of the day (m3): the water waits a day for the cells. Returns the water
    /// taken, m3.
    pub fn record(&mut self, taken_share: &[f64], outflow_m3: &[f64]) -> Vec<f64> {
        self.last_outflow_m3 = outflow_m3.to_vec();
        let n = self.requested_m3.len();
        self.pending_m3.resize(n, 0.0);
        (0..n)
            .map(|i| {
                let k = taken_share.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                let t = self.requested_m3[i] * k;
                self.pending_m3[i] += t;
                t
            })
            .collect()
    }

    /// Adds the nitrate-N and dissolved solids of the water `taken` today (m3 per reach) at the
    /// river concentrations (mg/L) to what the cells get tomorrow.
    pub fn queue_mass(&mut self, taken: &[f64], n_mg_l: &[f64], tds_mg_l: &[f64]) {
        let n = taken.len();
        self.pending_n_g.resize(n, 0.0);
        self.pending_tds_g.resize(n, 0.0);
        for (i, t) in taken.iter().enumerate() {
            self.pending_n_g[i] += t * n_mg_l.get(i).copied().unwrap_or(0.0);
            self.pending_tds_g[i] += t * tds_mg_l.get(i).copied().unwrap_or(0.0);
        }
    }

    /// Hands yesterday's water to the cells (m3 per cell); its nitrate-N and solids move to
    /// [`RiverLeakage::delivered_n_g`] and [`RiverLeakage::delivered_tds_g`].
    pub fn take_water(&mut self) -> Vec<f64> {
        let n = self.pending_m3.len();
        self.delivered_m3 = std::mem::replace(&mut self.pending_m3, vec![0.0; n]);
        let m = self.pending_n_g.len();
        self.delivered_n_g = std::mem::replace(&mut self.pending_n_g, vec![0.0; m]);
        self.delivered_tds_g = std::mem::replace(&mut self.pending_tds_g, vec![0.0; m]);
        self.delivered_m3.clone()
    }

    /// Water taken from the rivers that has not reached the cells yet, m3.
    pub fn pending_total_m3(&self) -> f64 {
        self.pending_m3.iter().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::groundwater::{Aquifer, Cell};

    fn cell(drain: f64) -> Cell {
        Cell {
            area_m2: 1.0e8,
            top_m: drain + 20.0,
            bottom_m: drain - 30.0,
            conductivity_ms: 1e-3,
            specific_yield: 0.1,
            drain_m: drain,
            drain_conductance_m2s: 1.0,
        }
    }

    #[test]
    fn conductance_follows_the_riverbed_and_the_hydraulic_geometry() {
        let p = LeakageParams::default();
        // Danube-sized reach: 1,900 m3/s, W = 7.2 sqrt(1900) = 313.8 m, 10 km, K/M = 1e-5 /s.
        let c = p.conductance_m2s(10.0, 1900.0);
        assert!((c - 1e-5 * 10_000.0 * 7.2 * 1900.0_f64.sqrt()).abs() < 1e-9);
        assert_eq!(p.conductance_m2s(10.0, 0.0), 0.0);
        let large = LeakageParams {
            min_mean_flow_m3s: 50.0,
            ..LeakageParams::default()
        };
        assert_eq!(large.conductance_m2s(10.0, 20.0), 0.0);
        assert!(large.conductance_m2s(10.0, 60.0) > 0.0);
        let parsed =
            LeakageParams::from_toml("[river_leakage]\nbed_conductivity_ms = 2e-6\n").unwrap();
        assert_eq!(parsed.bed_conductivity_ms, 2e-6);
        assert_eq!(parsed.bed_thickness_m, 1.0);
        assert!(
            LeakageParams::from_toml_enabled("[river_leakage]\nenabled = false\n")
                .unwrap()
                .is_none()
        );
        assert!(LeakageParams::from_toml_enabled("").unwrap().is_none());
    }

    #[test]
    fn flux_is_the_river_package_on_the_losing_side_only() {
        let mut a = Aquifer::new(vec![cell(100.0)], vec![], vec![99.6]);
        a.river_conductance_m2s = vec![2.0];
        a.river_bed_thickness_m = 1.0;
        // Head 0.4 m below the stage: C (H - h).
        let (q, dq) = a.river_inflow_m3s(0);
        assert!((q - 0.8).abs() < 1e-9 && (dq + 2.0).abs() < 1e-12);
        // Below the bed bottom: constant C M.
        a.head[0] = 95.0;
        let (q, dq) = a.river_inflow_m3s(0);
        assert!((q - 2.0).abs() < 1e-9 && dq == 0.0);
        // Above the stage: the drain acts, no leakage.
        a.head[0] = 100.5;
        assert_eq!(a.river_inflow_m3s(0), (0.0, 0.0));
    }

    #[test]
    fn request_never_lifts_the_cell_above_half_way_to_the_stage() {
        let mut a = Aquifer::new(vec![cell(100.0)], vec![], vec![99.99]);
        a.river_conductance_m2s = vec![1.0e3];
        a.river_bed_thickness_m = 1.0;
        let mut l = RiverLeakage::new(LeakageParams::default(), 1);
        l.last_outflow_m3 = vec![1.0e9];
        let r = l.request(&a, &[], 86_400.0)[0];
        assert!((r - 5.0e4).abs() < 1e-6);
        // A small reach gives at most half of its flow.
        l.last_outflow_m3 = vec![2.0e4];
        let r = l.request(&a, &[], 86_400.0)[0];
        assert!((r - 1.0e4).abs() < 1e-6);
        l.last_outflow_m3 = vec![1.0e9];
        let r = l.request(&a, &[], 86_400.0)[0];
        // Room: 0.5 * 0.1 * 1e8 * 0.01 = 5e4 m3, far below C (H - h) dt = 8.64e5 m3.
        assert!((r - 5.0e4).abs() < 1e-6);
    }

    #[test]
    fn disconnected_cells_get_no_riverbed() {
        let mut a = Aquifer::new(vec![cell(100.0), cell(100.0)], vec![], vec![99.0, 70.0]);
        let mut l = RiverLeakage::new(LeakageParams::default(), 2);
        l.disconnected = vec![false, true];
        l.set_conductance(&mut a, &[10.0, 10.0], &[100.0, 100.0]);
        assert!(a.river_conductance_m2s[0] > 0.0);
        assert_eq!(a.river_conductance_m2s[1], 0.0);
        let p = LeakageParams::from_toml("[river_leakage]\nmax_head_below_m = 10\n").unwrap();
        assert_eq!(p.max_head_below_m, 10.0);
    }

    #[test]
    fn taken_water_and_mass_wait_a_day_and_are_conserved() {
        let mut l = RiverLeakage::new(LeakageParams::default(), 2);
        l.requested_m3 = vec![1000.0, 500.0];
        let taken = l.record(&[1.0, 0.4], &[1.0e5, 1.0e5]);
        assert_eq!(taken, vec![1000.0, 200.0]);
        l.queue_mass(&taken, &[3.0, 2.0], &[400.0, 300.0]);
        assert_eq!(l.pending_total_m3(), 1200.0);
        let water = l.take_water();
        assert_eq!(water, vec![1000.0, 200.0]);
        assert_eq!(l.pending_total_m3(), 0.0);
        assert_eq!(l.delivered_n_g, vec![3000.0, 400.0]);
        assert_eq!(l.delivered_tds_g, vec![400_000.0, 60_000.0]);
        assert_eq!(l.take_water(), vec![0.0, 0.0]);
        assert_eq!(l.delivered_n_g, vec![0.0, 0.0]);
    }
}
