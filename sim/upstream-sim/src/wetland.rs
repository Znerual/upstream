//! Wetland water storage: a depth store over the wetland area of a unit that receives
//! rain and a share of the unit's runoff, evaporates at a multiple of reference
//! evapotranspiration and releases water slowly above a normal storage.
//!
//! Units: depths and fluxes in mm (over the wetland area unless a name ends in `_unit_mm`,
//! which is mm over the whole unit), mm per day, days, area shares as fractions of the unit.
//!
//! Formulation: the wetland routine of SWAT (Neitsch et al. 2011, Soil and Water Assessment
//! Tool Theoretical Documentation, version 2009, chapter 8:1 "Impoundment water routing",
//! section 8:1.2 ponds and wetlands), written in depth instead of volume because the area is
//! fixed by the data:
//!
//! - balance (eq. 8:1.2.1): `V = V_stored + V_flowin - V_flowout + V_pcp - V_evap - V_seep`;
//! - precipitation (eq. 8:1.2.7): `V_pcp = 10 R_day SA`, rain on the wetland surface;
//! - inflow (eq. 8:1.2.8): `V_flowin = fr_imp 10 (Q_surf + Q_gw + Q_lat) (Area - SA)`, the share
//!   `fr_imp` of the unit's runoff (surface, lateral and groundwater flow) that drains into
//!   the wetland; that water is taken from the unit's runoff to the river;
//! - evaporation (eq. 8:1.2.9): `V_evap = 10 alpha E_0 SA`, with SWAT's coefficient 0.6 for
//!   open impoundments; here a table value (default 1.05, the FAO-56 crop coefficient of
//!   shallow open water and of cattail and bulrush wetlands in table 12) on FAO-56 reference
//!   evapotranspiration, limited to the water present;
//! - outflow (eqs. 8:1.2.14 to 8:1.2.16): none below the normal volume `V_nor`,
//!   `(V - V_nor) / 10` between `V_nor` and the maximum volume `V_mx` (the 10 is a time
//!   constant in days, here `release_days`), and `V - V_mx` above `V_mx`;
//! - seepage (eq. 8:1.2.10) is left out: fens, bogs and floodplain gleys have a very low
//!   bottom conductivity and the groundwater discharge of a wetland is not modelled.
//!
//! The wetland area is not simulated as land: [`crate::basin::Basin`] removes it from the unit's
//! land share (as for a lake), so rain and evaporation are not counted twice. Without a
//! wetland layer nothing changes.
//!
//! Choice of formulation: SWAT's store needs four numbers (normal and maximum depth,
//! evaporation coefficient, draining share), all with physical meaning and no calibration;
//! HYPE's wetland (Lindstroem et al. 2010, Hydrology Research 41, 295-319) is a rating-curve
//! outlet on the same kind of store; WaterGAP (Doell et al. 2003, Journal of Hydrology 270,
//! 105-134) needs wetland maps with storage depth and global routing and is built for
//! continental scales; CaMa-Flood floodplain storage needs a high-resolution river
//! network with floodplain topography. The SWAT store is the smallest of them that still
//! delays flood water and supports low flows.

use std::collections::BTreeMap;

/// Wetland parameters (table `regions/common/wetlands.toml`). None is calibrated.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WetlandParams {
    /// Normal storage depth over the wetland, mm (`V_nor / SA`); water above it is released.
    pub normal_depth_mm: f64,
    /// Maximum storage depth, mm (`V_mx / SA`); water above it leaves in one day.
    pub max_depth_mm: f64,
    /// Time constant of the release between normal and maximum depth, days (SWAT: 10).
    pub release_days: f64,
    /// Evaporation as a multiple of reference evapotranspiration.
    pub evaporation_coefficient: f64,
    /// Contributing land area per wetland area, so that `fr_imp = min(1, ratio * share)`.
    pub catchment_ratio: f64,
    /// Share of the normal depth stored at the start of a run (0 to 1).
    pub initial_fraction: f64,
    /// Land-cover group whose share is taken over by the wetland layer (empty: none).
    pub landcover_group: String,
}

impl Default for WetlandParams {
    fn default() -> Self {
        Self {
            normal_depth_mm: 200.0,
            max_depth_mm: 600.0,
            release_days: 10.0,
            evaporation_coefficient: 1.05,
            catchment_ratio: 10.0,
            initial_fraction: 1.0,
            landcover_group: String::new(),
        }
    }
}

impl WetlandParams {
    /// Reads the `[wetland]` table of a TOML text; missing keys keep their defaults.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut p = Self::default();
        let Some(t) = root.get("wetland").and_then(toml::Value::as_table) else {
            return Err("no [wetland] table".into());
        };
        let num = |key: &str, slot: &mut f64| -> Result<(), String> {
            match t.get(key) {
                None => Ok(()),
                Some(v) => {
                    *slot = v
                        .as_float()
                        .or_else(|| v.as_integer().map(|i| i as f64))
                        .ok_or(format!("wetland.{key} is not a number"))?;
                    Ok(())
                }
            }
        };
        num("normal_depth_mm", &mut p.normal_depth_mm)?;
        num("max_depth_mm", &mut p.max_depth_mm)?;
        num("release_days", &mut p.release_days)?;
        num("evaporation_coefficient", &mut p.evaporation_coefficient)?;
        num("catchment_ratio", &mut p.catchment_ratio)?;
        num("initial_fraction", &mut p.initial_fraction)?;
        if let Some(g) = t.get("landcover_group").and_then(toml::Value::as_str) {
            p.landcover_group = g.to_string();
        }
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(self.normal_depth_mm >= 0.0 && self.max_depth_mm >= self.normal_depth_mm) {
            return Err("wetland depths need 0 <= normal <= maximum".into());
        }
        if self.release_days < 1.0
            || self.evaporation_coefficient < 0.0
            || self.catchment_ratio < 0.0
            || !(0.0..=1.0).contains(&self.initial_fraction)
        {
            return Err("wetland parameter out of range".into());
        }
        Ok(())
    }
}

/// Fluxes of one wetland day, mm over the wetland area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WetlandDay {
    pub precipitation_mm: f64,
    pub inflow_mm: f64,
    pub evaporation_mm: f64,
    pub outflow_mm: f64,
}

/// One wetland store: depth over the wetland area, mm.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Wetland {
    pub depth_mm: f64,
}

impl Wetland {
    /// Advances the store by one day: adds rain and inflow, removes evaporation (limited to
    /// the water present) and then releases water by the SWAT outflow rule on the stored
    /// depth. Inputs and outputs in mm over the wetland area.
    pub fn step(
        &mut self,
        p: &WetlandParams,
        precipitation_mm: f64,
        et0_mm: f64,
        inflow_mm: f64,
    ) -> WetlandDay {
        let rain = precipitation_mm.max(0.0);
        let inflow = inflow_mm.max(0.0);
        let available = self.depth_mm + rain + inflow;
        let evaporation = (p.evaporation_coefficient * et0_mm.max(0.0)).min(available);
        let v = available - evaporation;
        let outflow = if v <= p.normal_depth_mm {
            0.0
        } else if v <= p.max_depth_mm {
            (v - p.normal_depth_mm) / p.release_days
        } else {
            v - p.max_depth_mm
        };
        self.depth_mm = v - outflow;
        WetlandDay {
            precipitation_mm: rain,
            inflow_mm: inflow,
            evaporation_mm: evaporation,
            outflow_mm: outflow,
        }
    }
}

/// Wetland layer of a basin: area share and store of every unit.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WetlandLayer {
    pub params: WetlandParams,
    /// Wetland share of every unit area, 0 to 1.
    pub share: Vec<f64>,
    pub stores: Vec<Wetland>,
}

impl WetlandLayer {
    /// A layer with the given area shares; every wetland starts at `initial_fraction` of its
    /// normal depth.
    pub fn new(params: WetlandParams, share: Vec<f64>) -> Self {
        let start = params.initial_fraction * params.normal_depth_mm;
        let stores = share
            .iter()
            .map(|&s| Wetland {
                depth_mm: if s > 0.0 { start } else { 0.0 },
            })
            .collect();
        Self {
            params,
            share: share.into_iter().map(|s| s.clamp(0.0, 0.95)).collect(),
            stores,
        }
    }

    /// Share of the unit's runoff that drains into its wetland (`fr_imp`).
    pub fn draining_share(&self, unit: usize) -> f64 {
        (self.params.catchment_ratio * self.share[unit]).min(1.0)
    }

    /// Water in the wetlands of a unit, mm over the unit.
    pub fn storage_unit_mm(&self, unit: usize) -> f64 {
        self.stores[unit].depth_mm * self.share[unit]
    }

    /// One day of a unit. `runoff_unit_mm` is the unit's runoff to the river (mm over the
    /// unit); returns the new runoff (mm over the unit) and the day's fluxes expressed over
    /// the unit, as `(runoff, precipitation, evaporation)`.
    pub fn step_unit(
        &mut self,
        unit: usize,
        precipitation_mm: f64,
        et0_mm: f64,
        runoff_unit_mm: f64,
    ) -> (f64, f64, f64) {
        let share = self.share[unit];
        if share <= 0.0 {
            return (runoff_unit_mm, 0.0, 0.0);
        }
        let taken = self.draining_share(unit) * runoff_unit_mm.max(0.0);
        let day = self.stores[unit].step(&self.params, precipitation_mm, et0_mm, taken / share);
        (
            runoff_unit_mm - taken + day.outflow_mm * share,
            day.precipitation_mm * share,
            day.evaporation_mm * share,
        )
    }
}

/// Reads a `unit,share` CSV (header required, further columns ignored) into one share per
/// unit; units not listed get 0.
pub fn parse_shares(text: &str, n_units: usize) -> Result<Vec<f64>, String> {
    let mut by_unit: BTreeMap<usize, f64> = BTreeMap::new();
    for (k, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let mut f = line.split(',');
        let unit: usize = f
            .next()
            .and_then(|v| v.trim().parse().ok())
            .ok_or(format!("wetland table line {}: bad unit", k + 1))?;
        let share: f64 = f
            .next()
            .and_then(|v| v.trim().parse().ok())
            .ok_or(format!("wetland table line {}: bad share", k + 1))?;
        if unit >= n_units {
            return Err(format!(
                "wetland table line {}: unit {unit} not in basin",
                k + 1
            ));
        }
        by_unit.insert(unit, share);
    }
    Ok((0..n_units)
        .map(|u| by_unit.get(&u).copied().unwrap_or(0.0))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> WetlandParams {
        WetlandParams {
            normal_depth_mm: 100.0,
            max_depth_mm: 300.0,
            ..WetlandParams::default()
        }
    }

    #[test]
    fn no_outflow_below_normal_depth() {
        let p = params();
        let mut w = Wetland { depth_mm: 50.0 };
        let d = w.step(&p, 20.0, 0.0, 10.0);
        assert_eq!(d.outflow_mm, 0.0);
        assert!((w.depth_mm - 80.0).abs() < 1e-12);
    }

    #[test]
    fn outflow_between_normal_and_maximum_is_a_tenth_of_the_excess() {
        // SWAT eq. 8:1.2.15.
        let p = params();
        let mut w = Wetland { depth_mm: 200.0 };
        let d = w.step(&p, 0.0, 0.0, 0.0);
        assert!((d.outflow_mm - 10.0).abs() < 1e-12);
        assert!((w.depth_mm - 190.0).abs() < 1e-12);
    }

    #[test]
    fn everything_above_maximum_leaves_in_one_day() {
        // SWAT eq. 8:1.2.16.
        let p = params();
        let mut w = Wetland { depth_mm: 290.0 };
        let d = w.step(&p, 60.0, 0.0, 0.0);
        assert!((d.outflow_mm - 50.0).abs() < 1e-12);
        assert!((w.depth_mm - 300.0).abs() < 1e-12);
    }

    #[test]
    fn evaporation_is_limited_to_the_water_present() {
        let p = params();
        let mut w = Wetland { depth_mm: 1.0 };
        let d = w.step(&p, 0.0, 5.0, 0.0);
        assert!((d.evaporation_mm - 1.0).abs() < 1e-12);
        assert_eq!(w.depth_mm, 0.0);
        let mut w = Wetland { depth_mm: 50.0 };
        let d = w.step(&p, 0.0, 4.0, 0.0);
        assert!((d.evaporation_mm - 4.0 * 1.05).abs() < 1e-12);
    }

    #[test]
    fn the_store_conserves_water_and_stays_non_negative() {
        let p = params();
        let mut w = Wetland { depth_mm: 120.0 };
        let mut seed = 12345u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        for _ in 0..20_000 {
            let (rain, et0, inflow) =
                (next() * 60.0 * next(), next() * 6.0, next() * 80.0 * next());
            let before = w.depth_mm;
            let d = w.step(&p, rain, et0, inflow);
            let closure =
                before + d.precipitation_mm + d.inflow_mm - d.evaporation_mm - d.outflow_mm;
            assert!((closure - w.depth_mm).abs() < 1e-9);
            assert!(w.depth_mm >= 0.0 && w.depth_mm <= p.max_depth_mm + 1e-9);
        }
    }

    #[test]
    fn steady_state_release_matches_the_analytic_value() {
        // Constant inflow I (mm/day over the wetland), no evaporation: the depth settles where
        // (V - V_nor)/10 = I, that is V = V_nor + 10 I (below V_mx).
        let p = params();
        let mut w = Wetland { depth_mm: 0.0 };
        for _ in 0..2000 {
            w.step(&p, 0.0, 0.0, 5.0);
        }
        // The store after the release is V - (V - V_nor)/10 = V_nor + 9 I.
        assert!((w.depth_mm - (100.0 + 9.0 * 5.0)).abs() < 1e-6);
    }

    #[test]
    fn layer_takes_runoff_and_returns_it_delayed() {
        let mut layer = WetlandLayer::new(
            WetlandParams {
                catchment_ratio: 10.0,
                initial_fraction: 0.0,
                ..params()
            },
            vec![0.05],
        );
        assert!((layer.draining_share(0) - 0.5).abs() < 1e-12);
        let mut total_in = 0.0;
        let mut total_out = 0.0;
        for day in 0..400 {
            let q = if day < 10 { 20.0 } else { 0.0 };
            total_in += q;
            let (r, _, _) = layer.step_unit(0, 0.0, 0.0, q);
            total_out += r;
            if day == 0 {
                // Half of the runoff is held back on the first day.
                assert!(r < q);
            }
        }
        let held = layer.storage_unit_mm(0);
        assert!((total_in - total_out - held).abs() < 1e-9);
    }

    #[test]
    fn layer_without_area_changes_nothing() {
        let mut layer = WetlandLayer::new(params(), vec![0.0]);
        assert_eq!(layer.step_unit(0, 5.0, 3.0, 7.0), (7.0, 0.0, 0.0));
    }

    #[test]
    fn parameters_from_toml() {
        let p = WetlandParams::from_toml(
            "[wetland]\nnormal_depth_mm = 150\nmax_depth_mm = 450.0\nlandcover_group = \"wetland\"\n",
        )
        .unwrap();
        assert_eq!(p.normal_depth_mm, 150.0);
        assert_eq!(p.max_depth_mm, 450.0);
        assert_eq!(p.landcover_group, "wetland");
        assert!(
            WetlandParams::from_toml("[wetland]\nnormal_depth_mm = 500\nmax_depth_mm = 100\n")
                .is_err()
        );
    }

    #[test]
    fn share_table_parses() {
        let s = parse_shares("unit,share,x\n2,0.01,a\n0,0.5,b\n", 3).unwrap();
        assert_eq!(s, vec![0.5, 0.0, 0.01]);
        assert!(parse_shares("unit,share\n5,0.1\n", 3).is_err());
    }
}

#[cfg(test)]
mod basin_tests {
    use super::*;
    use crate::basin::{Basin, BasinParams};
    use crate::land::{Forcing, Params, State};
    use crate::river::Reach;

    fn reaches() -> Vec<Reach> {
        vec![
            Reach {
                downstream: Some(2),
                area_km2: 12.0,
                length_km: 4.0,
            },
            Reach {
                downstream: Some(2),
                area_km2: 8.0,
                length_km: 3.0,
            },
            Reach {
                downstream: None,
                area_km2: 5.0,
                length_km: 2.0,
            },
        ]
    }

    fn basin() -> Basin {
        Basin::new(
            reaches(),
            BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            State {
                soil: 60.0,
                ..State::default()
            },
        )
    }

    fn forcing(day: usize) -> Vec<Forcing> {
        let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
        (0..3)
            .map(|u| Forcing {
                precipitation: ((day + u) % 4) as f64 * 3.0
                    + if day.is_multiple_of(40) { 40.0 } else { 0.0 },
                temperature: t - u as f64,
                pet: 1.5,
            })
            .collect()
    }

    #[test]
    fn wetlands_off_are_bit_identical() {
        // No layer, and a layer without any wetland area, give exactly the same discharge.
        let mut plain = basin();
        let mut empty = basin().with_wetlands(WetlandLayer::new(
            WetlandParams::default(),
            vec![0.0, 0.0, 0.0],
        ));
        for day in 0..1200 {
            let f = forcing(day);
            let a = plain.step(&f);
            let b = empty.step(&f);
            assert_eq!(a.outflow, b.outflow, "day {day}");
            assert_eq!(a.runoff, b.runoff);
            assert_eq!(a.evapotranspiration, b.evapotranspiration);
        }
        assert_eq!(plain.storage_mm(), empty.storage_mm());
    }

    #[test]
    fn basin_water_balance_closes_with_wetlands() {
        let mut basin = basin().with_wetlands(WetlandLayer::new(
            WetlandParams::default(),
            vec![0.05, 0.0, 0.2],
        ));
        let start = basin.storage_mm();
        let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
        for day in 0..1500 {
            let d = basin.step(&forcing(day));
            p += d.precipitation;
            et += d.evapotranspiration;
            q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
            assert!(d.wetland_storage >= 0.0);
        }
        let error = start + p - et - q_out - basin.storage_mm();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    /// A lake placed on a unit with a wetland share moves only the land water that the basin
    /// storage counts (the share outside the wetland) into the reach.
    #[test]
    fn a_lake_on_a_wetland_unit_keeps_the_balance() {
        use crate::lakes::{Bathymetry, Lake, LakeParams, Waterbody};
        let mut basin = basin().with_wetlands(WetlandLayer::new(
            WetlandParams::default(),
            vec![0.05, 0.3, 0.2],
        ));
        let m3_per_mm = 25.0 * 1000.0;
        let start = basin.storage_mm();
        let mut balance = 0.0;
        for day in 0..600 {
            if day == 200 {
                let lake = Waterbody::Lake(Lake::new(LakeParams {
                    bathymetry: Bathymetry::from_volume_area(2.0e6, 1.0e6, 1.5),
                    sill_level_m: 3.0,
                    weir_width_m: 3.0,
                    weir_coefficient: 1.8,
                }));
                balance += basin.set_waterbody(1, lake) / m3_per_mm;
            }
            let d = basin.step(&forcing(day));
            balance += d.precipitation - d.evapotranspiration
                + (d.waterbody_precipitation_m3
                    - d.waterbody_evaporation_m3
                    - d.outflow[2] * 86_400.0)
                    / m3_per_mm;
        }
        let error = start + balance - basin.storage_mm();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    #[test]
    fn wetlands_cut_the_flood_peak() {
        let run = |share: f64| {
            let mut b = basin().with_wetlands(WetlandLayer::new(
                WetlandParams {
                    catchment_ratio: 5.0,
                    ..WetlandParams::default()
                },
                vec![share; 3],
            ));
            (0..1500)
                .map(|d| b.step(&forcing(d)).outflow[2])
                .collect::<Vec<f64>>()
        };
        let (dry, wet) = (run(0.0), run(0.1));
        let peak = |q: &[f64]| q.iter().cloned().fold(0.0, f64::max);
        assert!(peak(&wet) < peak(&dry), "{} {}", peak(&wet), peak(&dry));
    }

    #[test]
    fn rain_and_snowfall_add_up_to_the_precipitation_with_wetlands() {
        let mut b = basin().with_wetlands(WetlandLayer::new(
            WetlandParams::default(),
            vec![0.1, 0.0, 0.05],
        ));
        for d in 0..800 {
            let day = b.step(&forcing(d));
            assert!(
                (day.rain + day.snowfall - day.precipitation).abs() < 1e-9,
                "day {d}: {} + {} != {}",
                day.rain,
                day.snowfall,
                day.precipitation
            );
        }
    }

    #[test]
    fn draining_and_restoring_conserve_water() {
        let mut basin = basin().with_wetlands(WetlandLayer::new(
            WetlandParams::default(),
            vec![0.1, 0.0, 0.1],
        ));
        for day in 0..300 {
            basin.step(&forcing(day));
        }
        let before = basin.storage_mm();
        let released = basin.set_wetland_share(0, 0.02);
        assert!(released > 0.0);
        assert!((basin.storage_mm() - before).abs() < 1e-9);
        let before = basin.storage_mm();
        basin.set_wetland_share(0, 0.0);
        assert!((basin.storage_mm() - before).abs() < 1e-9);
        // Restoring a drained unit floods land, whose water goes to the reach.
        let before = basin.storage_mm();
        basin.set_wetland_share(1, 0.08);
        assert!((basin.storage_mm() - before).abs() < 1e-9);
        assert_eq!(basin.wetland_share(1), 0.08);
        for day in 300..600 {
            basin.step(&forcing(day));
        }
    }
}
