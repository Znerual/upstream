//! Managed aquifer recharge (`docs/modules/managed-recharge.md`): infiltration basins fed by the
//! river's surplus, injection wells fed by treated wastewater, and bank filtration (wells beside
//! the river that draw part of their water from it). Each takes water from the reach of its unit
//! and puts it into the unit's aquifer cell the next day, with the nitrate and dissolved solids
//! of its source water; each clogs.
//!
//! - **Infiltration basin.** Capacity `C` (m3/day, the infiltration of the clean basin). On a
//!   day it takes `min(C f, Q - Q_t)`, the surplus of yesterday's outflow `Q` over the threshold
//!   `Q_t` (a multiple of the reach's mean flow). Clogging after the series resistance of a
//!   clogging layer whose resistance grows with the deposited solids (Bouwer 2002, Hydrogeology
//!   Journal 10, 121-142, eq. 7 and the section on hydraulic loading): `f = 1 / (1 + m)`, `m`
//!   growing on every flooded day by `(SSC (1 - r) / SSC_ref) / T_half`, `r` the share a settling
//!   pond removes first (Bouwer: desilting). When `f` falls to one half the
//!   basin is dried and cleaned for `T_dry` days and starts clean again (Bouwer's example: 1 m/day
//!   halves in 2 weeks of flooding, 2 weeks of drying, 0.37 m/day over the year).
//! - **Injection well.** Capacity `C`; takes `C / (1 + t / T_inj)` with `t` the days since the
//!   last redevelopment (once a year, on `redevelop_doy`); the water carries the nitrate and
//!   solids of treated effluent, not of the river.
//! - **Bank filtration.** Wells of capacity `C` in the cell; their pumping (from the water
//!   allocation) draws the share `s_b / (1 + m_b)` from the river (riverbed colmation `m_b`
//!   grows with the suspended sediment like `m`, over `T_bank` days, and is scoured away by a
//!   flood of `k` times the mean flow).
//!
//! Units: m3 per day, mg/L (g/m3), days.

/// Parameters (`regions/common/managed_recharge.toml`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RechargeParams {
    /// Basins take the outflow above this multiple of the reach's mean flow.
    pub basin_threshold_of_mean: f64,
    /// Flooded days in which the infiltration of a basin halves at the reference sediment.
    pub basin_halving_days: f64,
    /// Drying and cleaning, days.
    pub basin_drying_days: f64,
    /// Share of the suspended sediment a settling pond removes before the basins.
    pub basin_presettling_removal: f64,
    /// Suspended sediment at which the halving times hold, mg/L, and the least that counts
    /// (algae and dust clog clear water too).
    pub reference_ssc_mg_l: f64,
    pub min_ssc_mg_l: f64,
    /// Days after which an injection well takes half its capacity, and the day of the year it is
    /// redeveloped (back to full capacity).
    pub injection_halving_days: f64,
    pub injection_redevelop_doy: u32,
    /// Treated effluent injected: nitrate-N and dissolved solids, mg/L.
    pub injection_nitrate_n_mg_l: f64,
    pub injection_tds_mg_l: f64,
    /// Share of the pumping of bank-filtration wells that comes from the river (clean riverbed).
    pub bank_share: f64,
    /// Pumping days in which the riverbed colmation halves the river share at the reference
    /// sediment, and the flood (multiple of the mean flow) that scours it.
    pub bank_halving_days: f64,
    pub bank_scour_of_mean: f64,
    /// Largest sediment load (multiple of the reference) that colmates the riverbed on a day:
    /// the muddy water of high flows moves the bed rather than settling in it.
    pub bank_load_cap: f64,
    /// Infiltration rate of a clean basin, m/day (its area in the quote of the game).
    pub basin_clean_rate_m_d: f64,
    /// Treated wastewater per person served by the plants, m3/day (the injection limit).
    pub effluent_m3_per_person_day: f64,
    /// Basins and bank wells of a unit may take at most this share of the reach's mean flow.
    pub max_share_of_mean_flow: f64,
}

impl Default for RechargeParams {
    fn default() -> Self {
        Self {
            basin_threshold_of_mean: 1.0,
            basin_halving_days: 14.0,
            basin_drying_days: 14.0,
            basin_presettling_removal: 0.8,
            reference_ssc_mg_l: 10.0,
            min_ssc_mg_l: 2.0,
            injection_halving_days: 180.0,
            injection_redevelop_doy: 100,
            injection_nitrate_n_mg_l: 10.0,
            injection_tds_mg_l: 600.0,
            bank_share: 0.6,
            bank_halving_days: 365.0,
            bank_scour_of_mean: 3.0,
            bank_load_cap: 5.0,
            basin_clean_rate_m_d: 1.0,
            effluent_m3_per_person_day: 0.2,
            max_share_of_mean_flow: 0.2,
        }
    }
}

impl RechargeParams {
    /// Reads `[basin]`, `[injection]`, `[bank]` and `[sediment]`; missing keys keep their defaults.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut p = Self::default();
        let num = |table: &str, key: &str| -> Result<Option<f64>, String> {
            let Some(v) = root
                .get(table)
                .and_then(toml::Value::as_table)
                .and_then(|t| t.get(key))
            else {
                return Ok(None);
            };
            let v = v.as_table().and_then(|t| t.get("value")).unwrap_or(v);
            v.as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .map(Some)
                .ok_or(format!(
                    "managed recharge table: {table}.{key} is not a number"
                ))
        };
        let set = |table: &str, key: &str, slot: &mut f64| -> Result<(), String> {
            if let Some(v) = num(table, key)? {
                *slot = v;
            }
            Ok(())
        };
        set("basin", "threshold_of_mean", &mut p.basin_threshold_of_mean)?;
        set("basin", "halving_days", &mut p.basin_halving_days)?;
        set("basin", "drying_days", &mut p.basin_drying_days)?;
        set(
            "basin",
            "presettling_removal",
            &mut p.basin_presettling_removal,
        )?;
        set("bank", "load_cap", &mut p.bank_load_cap)?;
        set("sediment", "reference_ssc_mg_l", &mut p.reference_ssc_mg_l)?;
        set("sediment", "min_ssc_mg_l", &mut p.min_ssc_mg_l)?;
        set("injection", "halving_days", &mut p.injection_halving_days)?;
        let mut doy = f64::from(p.injection_redevelop_doy);
        set("injection", "redevelop_doy", &mut doy)?;
        p.injection_redevelop_doy = doy.round().clamp(1.0, 365.0) as u32;
        set(
            "injection",
            "nitrate_n_mg_l",
            &mut p.injection_nitrate_n_mg_l,
        )?;
        set("injection", "tds_mg_l", &mut p.injection_tds_mg_l)?;
        set("bank", "share", &mut p.bank_share)?;
        set("bank", "halving_days", &mut p.bank_halving_days)?;
        set("bank", "scour_of_mean", &mut p.bank_scour_of_mean)?;
        set("basin", "clean_rate_m_d", &mut p.basin_clean_rate_m_d)?;
        set(
            "injection",
            "effluent_m3_per_person_day",
            &mut p.effluent_m3_per_person_day,
        )?;
        set(
            "game",
            "max_share_of_mean_flow",
            &mut p.max_share_of_mean_flow,
        )?;
        if !(0.0..=1.0).contains(&p.bank_share) {
            return Err("managed recharge table: bank.share must lie in 0..1".into());
        }
        if p.basin_halving_days <= 0.0
            || p.injection_halving_days <= 0.0
            || p.bank_halving_days <= 0.0
            || p.reference_ssc_mg_l <= 0.0
        {
            return Err(
                "managed recharge table: halving times and reference SSC must be > 0".into(),
            );
        }
        Ok(p)
    }
}

/// The works of one unit, m3 per day.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RechargeSite {
    /// Infiltration capacity of the clean basins.
    pub basin_m3d: f64,
    /// Injection capacity of the freshly redeveloped wells.
    pub injection_m3d: f64,
    /// Pumping capacity of the bank-filtration wells.
    pub bank_m3d: f64,
}

impl RechargeSite {
    pub fn is_empty(&self) -> bool {
        self.basin_m3d <= 0.0 && self.injection_m3d <= 0.0 && self.bank_m3d <= 0.0
    }
}

/// Clogging state of one unit's works.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Clogging {
    /// Relative resistance of the basins' clogging layer (`f = 1 / (1 + m)`).
    pub basin: f64,
    /// Days of drying and cleaning left.
    pub drying_days_left: f64,
    /// Days since the injection wells were redeveloped.
    pub injection_days: f64,
    /// Relative resistance of the colmated riverbed at the bank-filtration wells.
    pub bank: f64,
}

/// Water the works of one unit ask for or took on a day, m3.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RechargeFlows {
    pub basin: f64,
    pub injection: f64,
    pub bank: f64,
}

impl RechargeFlows {
    pub fn total(&self) -> f64 {
        self.basin + self.injection + self.bank
    }

    fn scaled(&self, k: f64) -> Self {
        Self {
            basin: self.basin * k,
            injection: self.injection * k,
            bank: self.bank * k,
        }
    }
}

/// Managed recharge of a basin: the works per unit (the unit's reach and aquifer cell), their
/// clogging, the thresholds and the water on its way into the aquifer.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RechargeLayer {
    pub params: RechargeParams,
    pub sites: Vec<RechargeSite>,
    pub clogging: Vec<Clogging>,
    /// Mean flow of every reach, m3/day (thresholds and floods).
    pub mean_flow_m3d: Vec<f64>,
    /// Suspended sediment of every reach yesterday, mg/L (set by the basin).
    pub ssc_mg_l: Vec<f64>,
    /// Outflow of every reach yesterday, m3/day (set by [`RechargeLayer::record`]).
    pub last_outflow_m3d: Vec<f64>,
    /// Water taken today that enters the aquifer cell tomorrow, m3, and its nitrate-N and
    /// dissolved solids, g.
    pub pending_m3: Vec<f64>,
    pub pending_n_g: Vec<f64>,
    pub pending_tds_g: Vec<f64>,
    /// Water every unit's works have put into the aquifer since the layer was attached, m3.
    pub recharged_m3: Vec<RechargeFlows>,
    /// Requests of the day (set by [`RechargeLayer::requests`]).
    requested: Vec<RechargeFlows>,
}

impl RechargeLayer {
    pub fn new(params: RechargeParams, units: usize) -> Self {
        Self {
            params,
            sites: vec![RechargeSite::default(); units],
            clogging: vec![Clogging::default(); units],
            mean_flow_m3d: vec![0.0; units],
            ssc_mg_l: vec![0.0; units],
            last_outflow_m3d: vec![0.0; units],
            pending_m3: vec![0.0; units],
            pending_n_g: vec![0.0; units],
            pending_tds_g: vec![0.0; units],
            recharged_m3: vec![RechargeFlows::default(); units],
            requested: vec![RechargeFlows::default(); units],
        }
    }

    /// Infiltration factor of the basins of `u` now (0 while they dry).
    pub fn basin_factor(&self, u: usize) -> f64 {
        let c = &self.clogging[u];
        if c.drying_days_left > 0.0 {
            0.0
        } else {
            1.0 / (1.0 + c.basin)
        }
    }

    /// Injection factor of the wells of `u` now.
    pub fn injection_factor(&self, u: usize) -> f64 {
        1.0 / (1.0 + self.clogging[u].injection_days / self.params.injection_halving_days)
    }

    /// Share of the bank wells' pumping of `u` that comes from the river now.
    pub fn bank_share(&self, u: usize) -> f64 {
        self.params.bank_share / (1.0 + self.clogging[u].bank)
    }

    /// Water pending for the aquifer, m3 (part of the basin's storage).
    pub fn pending_total_m3(&self) -> f64 {
        self.pending_m3.iter().sum()
    }

    /// What every unit's works ask of its reach today, m3: `outflow_m3d` is yesterday's outflow
    /// of the reaches, `pumping_m3d` the pumping of the aquifer cells allocated today, `cell_wells_m3d`
    /// the well capacity of each cell (the bank wells' part of the pumping is their share of it).
    pub fn requests(
        &mut self,
        outflow_m3d: &[f64],
        pumping_m3d: &[f64],
        cell_wells_m3d: &[f64],
    ) -> &[RechargeFlows] {
        let p = self.params.clone();
        for u in 0..self.sites.len() {
            let s = self.sites[u];
            let q = outflow_m3d.get(u).copied().unwrap_or(0.0);
            let mean = self.mean_flow_m3d.get(u).copied().unwrap_or(0.0);
            let surplus = (q - p.basin_threshold_of_mean * mean).max(0.0);
            let basin = (s.basin_m3d * self.basin_factor(u)).min(surplus);
            // Injection draws treated effluent (taken at the reach the plant discharges to),
            // never more than half the reach's flow.
            let injection = (s.injection_m3d * self.injection_factor(u)).min(0.5 * q);
            let bank = if s.bank_m3d > 0.0 {
                let pumped = pumping_m3d.get(u).copied().unwrap_or(0.0);
                let wells = cell_wells_m3d
                    .get(u)
                    .copied()
                    .unwrap_or(0.0)
                    .max(s.bank_m3d);
                let bank_pumping = pumped * s.bank_m3d / wells;
                (bank_pumping * self.bank_share(u)).min(0.5 * q)
            } else {
                0.0
            };
            self.requested[u] = RechargeFlows {
                basin,
                injection,
                bank,
            };
        }
        &self.requested
    }

    /// Requests of the day.
    pub fn requested(&self) -> &[RechargeFlows] {
        &self.requested
    }

    /// Water delivered to the aquifer cells today (yesterday's take), m3 per unit; the pending
    /// mass stays for [`RechargeLayer::take_pending_mass`].
    pub fn take_pending_water(&mut self) -> Vec<f64> {
        std::mem::replace(&mut self.pending_m3, vec![0.0; self.sites.len()])
    }

    /// Nitrate-N and dissolved solids delivered with today's water, g per unit.
    pub fn take_pending_mass(&mut self) -> (Vec<f64>, Vec<f64>) {
        let n = self.sites.len();
        (
            std::mem::replace(&mut self.pending_n_g, vec![0.0; n]),
            std::mem::replace(&mut self.pending_tds_g, vec![0.0; n]),
        )
    }

    /// Records what the works took (`taken_share` per unit: the share of the requests its reach
    /// could supply), queues it for the aquifer and advances the clogging by one day;
    /// `outflow_m3d` is today's outflow of the reaches (floods scour the riverbed). Returns the
    /// water taken per unit.
    pub fn record(
        &mut self,
        taken_share: &[f64],
        outflow_m3d: &[f64],
        day_of_year: u32,
    ) -> Vec<RechargeFlows> {
        let p = self.params.clone();
        let mut taken = Vec::with_capacity(self.sites.len());
        for u in 0..self.sites.len() {
            let k = taken_share.get(u).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let t = self.requested[u].scaled(k);
            self.pending_m3[u] += t.total();
            let r = &mut self.recharged_m3[u];
            r.basin += t.basin;
            r.injection += t.injection;
            r.bank += t.bank;
            let ssc = self.ssc_mg_l.get(u).copied().unwrap_or(0.0);
            let basin_load = (ssc * (1.0 - p.basin_presettling_removal)).max(p.min_ssc_mg_l)
                / p.reference_ssc_mg_l;
            let bank_load = (ssc.max(p.min_ssc_mg_l) / p.reference_ssc_mg_l).min(p.bank_load_cap);
            let site = self.sites[u];
            let c = &mut self.clogging[u];
            // Basins: clog while flooded, dry and clean when the infiltration has halved.
            if c.drying_days_left > 0.0 {
                c.drying_days_left -= 1.0;
                if c.drying_days_left <= 0.0 {
                    c.drying_days_left = 0.0;
                    c.basin = 0.0;
                }
            } else if t.basin > 0.0 {
                c.basin += basin_load / p.basin_halving_days;
                if c.basin >= 1.0 {
                    c.drying_days_left = p.basin_drying_days;
                }
            }
            // Injection wells: clog with time in use, redeveloped once a year.
            if day_of_year == p.injection_redevelop_doy {
                c.injection_days = 0.0;
            } else if site.injection_m3d > 0.0 {
                c.injection_days += 1.0;
            }
            // Riverbed at the bank wells: colmation while pumping, scoured by floods.
            let mean = self.mean_flow_m3d.get(u).copied().unwrap_or(0.0);
            if mean > 0.0
                && outflow_m3d.get(u).copied().unwrap_or(0.0) > p.bank_scour_of_mean * mean
            {
                c.bank = 0.0;
            } else if t.bank > 0.0 {
                c.bank += bank_load / p.bank_halving_days;
            }
            taken.push(t);
        }
        self.last_outflow_m3d = outflow_m3d.to_vec();
        taken
    }

    /// Queues the nitrate-N and dissolved solids of today's take for the aquifer: river water at
    /// the reach's concentrations `river_n_mg_l`, `river_tds_mg_l` (basins and bank filtrate),
    /// treated effluent at the table's (injection).
    pub fn queue_mass(
        &mut self,
        taken: &[RechargeFlows],
        river_n_mg_l: &[f64],
        river_tds_mg_l: &[f64],
    ) {
        for (u, t) in taken.iter().enumerate() {
            let river = t.basin + t.bank;
            self.pending_n_g[u] += river * river_n_mg_l.get(u).copied().unwrap_or(0.0)
                + t.injection * self.params.injection_nitrate_n_mg_l;
            self.pending_tds_g[u] += river * river_tds_mg_l.get(u).copied().unwrap_or(0.0)
                + t.injection * self.params.injection_tds_mg_l;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(site: RechargeSite) -> RechargeLayer {
        // Bouwer's example has no settling pond.
        let params = RechargeParams {
            basin_presettling_removal: 0.0,
            ..RechargeParams::default()
        };
        let mut l = RechargeLayer::new(params, 1);
        l.sites[0] = site;
        l.mean_flow_m3d = vec![100_000.0];
        l.ssc_mg_l = vec![10.0];
        l
    }

    #[test]
    fn basins_take_the_surplus_and_follow_bouwers_cycle() {
        let mut l = layer(RechargeSite {
            basin_m3d: 10_000.0,
            ..RechargeSite::default()
        });
        // Below the threshold nothing is taken.
        assert_eq!(l.requests(&[90_000.0], &[0.0], &[0.0])[0].basin, 0.0);
        // A small surplus limits the take.
        assert_eq!(l.requests(&[104_000.0], &[0.0], &[0.0])[0].basin, 4_000.0);
        // Flooded at the reference sediment: the infiltration halves in 14 days, then 14 days of
        // drying; over the cycle 0.37 of the clean capacity (Bouwer 2002: 0.75 x 0.5 = 0.37).
        let mut sum = 0.0;
        let days = 28 * 20;
        for d in 0..days {
            let r = l.requests(&[1.0e6], &[0.0], &[0.0])[0].basin;
            sum += r;
            l.record(&[1.0], &[1.0e6], 200 + (d % 100) as u32);
        }
        let mean = sum / f64::from(days) / 10_000.0;
        assert!((mean - 0.37).abs() < 0.03, "{mean}");
        // Muddier water clogs faster.
        let mut muddy = layer(RechargeSite {
            basin_m3d: 10_000.0,
            ..RechargeSite::default()
        });
        muddy.ssc_mg_l = vec![50.0];
        let mut sum_muddy = 0.0;
        for _ in 0..days {
            sum_muddy += muddy.requests(&[1.0e6], &[0.0], &[0.0])[0].basin;
            muddy.record(&[1.0], &[1.0e6], 200);
        }
        assert!(sum_muddy < 0.7 * sum);
        // A settling pond that removes 80 % of the sediment keeps the muddy basin open longer.
        let mut settled = layer(RechargeSite {
            basin_m3d: 10_000.0,
            ..RechargeSite::default()
        });
        settled.params.basin_presettling_removal = 0.8;
        settled.ssc_mg_l = vec![50.0];
        let mut sum_settled = 0.0;
        for _ in 0..days {
            sum_settled += settled.requests(&[1.0e6], &[0.0], &[0.0])[0].basin;
            settled.record(&[1.0], &[1.0e6], 200);
        }
        assert!(
            (sum_settled - sum).abs() < 0.03 * sum,
            "{sum_settled} {sum}"
        );
        // What was taken waits one day, then enters the aquifer with its mass.
        let pending = l.pending_total_m3();
        assert!(pending > 0.0);
        let water = l.take_pending_water();
        assert!((water[0] - pending).abs() < 1e-9 && l.pending_total_m3() == 0.0);
    }

    #[test]
    fn injection_wells_clog_with_time_and_recover_when_redeveloped() {
        let mut l = layer(RechargeSite {
            injection_m3d: 1_000.0,
            ..RechargeSite::default()
        });
        assert_eq!(l.requests(&[1.0e6], &[0.0], &[0.0])[0].injection, 1_000.0);
        for d in 0..180 {
            l.requests(&[1.0e6], &[0.0], &[0.0]);
            l.record(&[1.0], &[1.0e6], 101 + d);
        }
        let r = l.requests(&[1.0e6], &[0.0], &[0.0])[0].injection;
        assert!((r - 500.0).abs() < 1.0, "{r}");
        l.record(&[1.0], &[1.0e6], l.params.injection_redevelop_doy);
        assert_eq!(l.requests(&[1.0e6], &[0.0], &[0.0])[0].injection, 1_000.0);
        // Effluent quality, not river quality.
        let taken = l.record(&[1.0], &[1.0e6], 120);
        l.queue_mass(&taken, &[1.0], &[100.0]);
        assert!((l.pending_n_g[0] - 1_000.0 * 10.0).abs() < 1e-6);
    }

    #[test]
    fn bank_filtration_draws_a_share_of_the_pumping_from_the_river_until_colmation_or_flood() {
        let mut l = layer(RechargeSite {
            bank_m3d: 2_000.0,
            ..RechargeSite::default()
        });
        // The bank wells are half of the cell's wells: half the pumping is theirs.
        let r = l.requests(&[1.0e6], &[3_000.0], &[4_000.0])[0].bank;
        assert!((r - 0.6 * 1_500.0).abs() < 1e-9, "{r}");
        for _ in 0..365 {
            l.requests(&[1.0e6], &[3_000.0], &[4_000.0]);
            l.record(&[1.0], &[100_000.0], 200);
        }
        assert!((l.bank_share(0) - 0.3).abs() < 0.01);
        // A flood scours the riverbed.
        l.requests(&[1.0e6], &[3_000.0], &[4_000.0]);
        l.record(&[1.0], &[600_000.0], 200);
        assert_eq!(l.bank_share(0), 0.6);
        // River water carries the river's nitrate into the aquifer.
        let taken = [RechargeFlows {
            bank: 100.0,
            ..RechargeFlows::default()
        }];
        let before = l.pending_n_g[0];
        l.queue_mass(&taken, &[2.0], &[300.0]);
        assert!((l.pending_n_g[0] - before - 200.0).abs() < 1e-9);
    }

    #[test]
    fn table_parses_and_checks() {
        let p = RechargeParams::from_toml(
            "[basin]\nhalving_days = 7\n[bank]\nshare = { value = 0.8 }\n[injection]\nredevelop_doy = 50\n",
        )
        .unwrap();
        assert_eq!(p.basin_halving_days, 7.0);
        assert_eq!(p.bank_share, 0.8);
        assert_eq!(p.injection_redevelop_doy, 50);
        assert!(RechargeParams::from_toml("[bank]\nshare = 2\n").is_err());
    }
}
