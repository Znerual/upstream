//! The true state of one season, as the observation model sees it.
//!
//! [`SeasonRecorder`] is fed with every simulated day (forcing and [`BasinDay`]) and condenses
//! them, together with the end-of-season [`Basin`] state, into a [`SeasonTruth`]. Only this
//! struct is handed to the observation step; the player never sees it.

use crate::basin::{Basin, BasinDay};
use crate::land::Forcing;
use crate::quality::river::ReachConcentration;

/// Season-aggregated true state. Per-unit vectors are indexed by unit (= reach = aquifer
/// cell).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeasonTruth {
    /// Number of simulated days.
    pub days: u32,
    /// Precipitation sum per unit, mm.
    pub precipitation_mm: Vec<f64>,
    /// Mean air temperature per unit, degrees C.
    pub temperature_c: Vec<f64>,
    /// Mean discharge at the outlet of each reach, m3/s.
    pub discharge_m3s: Vec<f64>,
    /// Highest and lowest daily discharge at the outlet of each reach during the season, m3/s.
    pub peak_discharge_m3s: Vec<f64>,
    pub low_discharge_m3s: Vec<f64>,
    /// Water stored in the lake or reservoir of a reach at the end of the season, m3.
    pub waterbody_storage_m3: Vec<Option<f64>>,
    /// Water-table head per aquifer cell at the end of the season, m above sea level (empty
    /// without an aquifer).
    pub groundwater_head_m: Vec<f64>,
    /// Mean spring discharge per unit, mm per day over its karst area (empty without karst).
    pub spring_mm_day: Vec<f64>,
    /// Soil moisture per unit relative to field capacity at the end of the season.
    pub soil_saturation: Vec<f64>,
    /// Snow water equivalent per unit at the end of the season, mm.
    pub snow_mm: Vec<f64>,
    /// Mean frozen fraction of the ground per unit over the season, 0 to 1 (empty unless the
    /// basin reports a frozen fraction, either from the routine or from the diagnostic index).
    pub frozen_fraction: Vec<f64>,
    /// River concentrations at the end of the season (empty without a quality layer).
    pub concentration: Vec<ReachConcentration>,
    /// Season mean suspended sediment of each reach (its lake where there is one), mg/L (empty
    /// without a sediment layer).
    pub suspended_sediment_mg_l: Vec<f64>,
    /// Water in land columns, rivers and aquifer at the end of the season, mm over the basin.
    pub basin_storage_mm: f64,
    /// Basin mean precipitation sum, mm.
    pub basin_precipitation_mm: f64,
    /// Basin mean evapotranspiration sum, mm.
    pub basin_evapotranspiration_mm: f64,
    /// Demand not delivered during the season, m3.
    pub shortage_m3: f64,
    /// Demand requested during the season, m3 (zero without a water system).
    pub demand_m3: f64,
    /// Local area of each unit, km2.
    pub area_km2: Vec<f64>,
    /// Area draining through each reach (own plus everything upstream), km2.
    pub upstream_area_km2: Vec<f64>,
    /// Downstream reach of each reach.
    pub downstream: Vec<Option<usize>>,
    /// Basin area, km2.
    pub total_area_km2: f64,
}

/// Accumulates the days of one season.
#[derive(Clone, Debug)]
pub struct SeasonRecorder {
    days: u32,
    precip: Vec<f64>,
    temp: Vec<f64>,
    discharge: Vec<f64>,
    discharge_max: Vec<f64>,
    discharge_min: Vec<f64>,
    spring: Vec<f64>,
    frozen: Vec<f64>,
    basin_precip: f64,
    basin_et: f64,
    shortage: f64,
    demand: f64,
}

impl SeasonRecorder {
    pub fn new(units: usize) -> Self {
        Self {
            days: 0,
            precip: vec![0.0; units],
            temp: vec![0.0; units],
            discharge: vec![0.0; units],
            discharge_max: vec![f64::NEG_INFINITY; units],
            discharge_min: vec![f64::INFINITY; units],
            spring: Vec::new(),
            frozen: Vec::new(),
            basin_precip: 0.0,
            basin_et: 0.0,
            shortage: 0.0,
            demand: 0.0,
        }
    }

    /// Records one day: the forcing that was fed to [`Basin::step`] and its result.
    pub fn record(&mut self, forcing: &[Forcing], day: &BasinDay) {
        self.days += 1;
        for (i, f) in forcing.iter().enumerate() {
            self.precip[i] += f.precipitation;
            self.temp[i] += f.temperature;
        }
        for (i, q) in day.outflow.iter().enumerate() {
            self.discharge[i] += q;
            self.discharge_max[i] = self.discharge_max[i].max(*q);
            self.discharge_min[i] = self.discharge_min[i].min(*q);
        }
        if !day.spring_mm.is_empty() {
            if self.spring.is_empty() {
                self.spring = vec![0.0; day.spring_mm.len()];
            }
            for (s, v) in self.spring.iter_mut().zip(&day.spring_mm) {
                *s += v;
            }
        }
        if !day.frozen_fraction.is_empty() {
            if self.frozen.is_empty() {
                self.frozen = vec![0.0; day.frozen_fraction.len()];
            }
            for (f, v) in self.frozen.iter_mut().zip(&day.frozen_fraction) {
                *f += v;
            }
        }
        self.basin_precip += day.precipitation;
        self.basin_et += day.evapotranspiration;
        if let Some(a) = &day.allocation {
            for c in &a.claims {
                self.shortage += c.shortage_m3d;
                self.demand += c.requested_m3d;
            }
        }
        if let Some(a) = &day.allocation_totals {
            for (requested, shortage) in &a.claims_m3d {
                self.shortage += shortage;
                self.demand += requested;
            }
        }
    }

    /// Closes the season with the state of `basin` after the last recorded day.
    pub fn finish(self, basin: &Basin) -> SeasonTruth {
        let n = f64::from(self.days.max(1));
        let reaches = &basin.river.reaches;
        let mut upstream_area: Vec<f64> = reaches.iter().map(|r| r.area_km2).collect();
        // Reaches are not necessarily sorted; propagate along the network in
        // upstream-first order by repeated passes (chains are short, trees are shallow).
        let mut pending: Vec<usize> = vec![0; reaches.len()];
        for r in reaches {
            if let Some(d) = r.downstream {
                pending[d] += 1;
            }
        }
        let mut queue: Vec<usize> = (0..reaches.len()).filter(|&i| pending[i] == 0).collect();
        let mut k = 0;
        while k < queue.len() {
            let i = queue[k];
            if let Some(d) = reaches[i].downstream {
                upstream_area[d] += upstream_area[i];
                pending[d] -= 1;
                if pending[d] == 0 {
                    queue.push(d);
                }
            }
            k += 1;
        }
        let fc = basin.params.land.field_capacity.max(1e-9);
        SeasonTruth {
            days: self.days,
            precipitation_mm: self.precip,
            temperature_c: self.temp.iter().map(|t| t / n).collect(),
            discharge_m3s: self.discharge.iter().map(|q| q / n).collect(),
            peak_discharge_m3s: self
                .discharge_max
                .iter()
                .map(|q| if q.is_finite() { *q } else { 0.0 })
                .collect(),
            low_discharge_m3s: self
                .discharge_min
                .iter()
                .map(|q| if q.is_finite() { *q } else { 0.0 })
                .collect(),
            waterbody_storage_m3: basin
                .river
                .waterbodies
                .iter()
                .map(|w| w.as_ref().map(|b| b.storage_m3()))
                .collect(),
            groundwater_head_m: basin
                .aquifer
                .as_ref()
                .map_or(Vec::new(), |a| a.head.clone()),
            spring_mm_day: self.spring.iter().map(|s| s / n).collect(),
            soil_saturation: basin.columns.iter().map(|c| c.soil_total() / fc).collect(),
            snow_mm: basin.columns.iter().map(|c| c.snow).collect(),
            frozen_fraction: self.frozen.iter().map(|f| f / n).collect(),
            concentration: basin.concentrations(),
            suspended_sediment_mg_l: basin.sediment.as_ref().map_or(Vec::new(), |s| {
                (0..reaches.len()).map(|i| s.season().ssc_mean(i)).collect()
            }),
            basin_storage_mm: basin.storage_mm(),
            basin_precipitation_mm: self.basin_precip,
            basin_evapotranspiration_mm: self.basin_et,
            shortage_m3: self.shortage,
            demand_m3: self.demand,
            area_km2: reaches.iter().map(|r| r.area_km2).collect(),
            upstream_area_km2: upstream_area,
            downstream: reaches.iter().map(|r| r.downstream).collect(),
            total_area_km2: basin.total_area_km2(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{Params, State};
    use crate::river::Reach;

    pub(crate) fn small_basin() -> Basin {
        let reaches = vec![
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
        ];
        Basin::new(
            reaches,
            crate::basin::BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            State {
                soil: 60.0,
                ..State::default()
            },
        )
    }

    #[test]
    fn season_truth_condenses_days() {
        let mut basin = small_basin();
        let mut rec = SeasonRecorder::new(3);
        let mut daily: Vec<f64> = Vec::new();
        for day in 0..10 {
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: 2.0 + u as f64,
                    temperature: 10.0 + day as f64,
                    pet: 1.0,
                })
                .collect();
            let d = basin.step(&forcing);
            daily.push(d.outflow[2]);
            rec.record(&forcing, &d);
        }
        let t = rec.finish(&basin);
        let max = daily.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let min = daily.iter().copied().fold(f64::INFINITY, f64::min);
        assert_eq!(t.peak_discharge_m3s[2], max);
        assert_eq!(t.low_discharge_m3s[2], min);
        assert!(min <= t.discharge_m3s[2] && t.discharge_m3s[2] <= max);
        assert_eq!(t.days, 10);
        assert!((t.precipitation_mm[1] - 30.0).abs() < 1e-9);
        assert!((t.temperature_c[0] - 14.5).abs() < 1e-9);
        assert_eq!(t.upstream_area_km2, vec![12.0, 8.0, 25.0]);
        assert!(t.discharge_m3s[2] > 0.0);
        assert!((t.basin_storage_mm - basin.storage_mm()).abs() < 1e-12);
    }
}
