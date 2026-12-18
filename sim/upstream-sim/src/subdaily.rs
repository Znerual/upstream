//! Sub-daily hydrology nested in the daily model (`docs/modules/subdaily.md`): for the units that
//! need it, every day's rain is disaggregated into hours ([`crate::rain_cascade`]); the hours
//! drive the infiltration excess of the layered soil ([`crate::soil`], the hourly rain against an
//! hourly infiltration capacity instead of the daily expectation), the storm-water basins step by
//! the hour (their throttle cuts the urban peak; [`crate::stormwater::DetentionBasin::step_hours`])
//! and the quick part of the unit's local runoff passes an hourly linear reservoir whose constant
//! is the lag of the small catchment (0.6 times Giandotti's time of concentration, SCS lag). The
//! quick part is separated from the daily local runoff by the one-parameter digital filter of
//! Lyne and Hollick (1979), `q_f(t) = a q_f(t-1) + (1 + a)/2 (Q(t) - Q(t-1))`, `a = 0.925`
//! (Nathan and McMahon 1990, Water Resources Research 26, 1465-1473), so karst units, whose
//! fast runoff becomes spring flow, have a flood wave too. The river network stays
//! daily; the instantaneous peak of a nested unit is its daily outflow plus the hourly deviation
//! of the local quick flow from its daily mean (exact for a headwater unit, a lower bound where
//! upstream units add their own peaks).
//!
//! Units without nesting run the daily model unchanged; the layer costs one cascade and a few
//! sums per nested unit and day.

use crate::quickflow::{QuickDay, QuickPaths, hours_around_the_day};
use std::sync::Arc;

use crate::rain_cascade::{CascadeParams, Rng, SplitTables, season_of};
use crate::river::{Reach, RiverNetwork, upstream_areas};
use crate::storm_field::FieldPoint;

/// Hours of one nested unit on one day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnitHours {
    /// Rain of every hour, mm (the cascade of the day's precipitation).
    pub rain_mm: [f64; 24],
    /// Local quick flow leaving the unit's hourly reservoir, m3/s, per hour.
    pub quick_m3s: [f64; 24],
    /// Storm-water basins: urban inflow and throttled outflow, m3/s per hour (zero without).
    pub storm_in_m3s: [f64; 24],
    pub storm_out_m3s: [f64; 24],
    /// Flow at the unit's outlet per hour, m3/s; its mean is the daily outflow.
    pub flow_m3s: [f64; 24],
    /// Instantaneous peak at the unit outlet and the daily mean outflow, m3/s.
    pub peak_m3s: f64,
    pub daily_m3s: f64,
}

/// The nested units of a basin and their state.
#[derive(Clone, Debug)]
pub struct SubdailyLayer {
    pub cascade: CascadeParams,
    /// Units with the hourly step.
    pub nested: Vec<bool>,
    /// Lag of the quick flow of every unit, hours (linear reservoir constant).
    pub lag_h: Vec<f64>,
    pub seed: u64,
    /// Whether the days record the hours of the nested units ([`UnitHours`], the flash floods
    /// of the game); off in ensembles, which do not use them (the water balance is the same).
    pub record_hours: bool,
    /// Surface runoff and upper-zone quick flow with their own time constants, passed down the
    /// network by the hour ([`crate::quickflow`]); `None`: one reservoir per unit for the quick
    /// part of its local runoff ([`SubdailyLayer::end_day`]).
    pub quick: Option<QuickPaths>,
    /// Random stream of every unit's cascade ([`storm_streams`]); empty: one per unit.
    pub streams: Vec<usize>,
    /// Centroid of every unit, km (x towards the east, y towards the north, in the projected
    /// coordinates of the region): the place of the unit in the moving storm field
    /// ([`crate::storm_field`], [`SubdailyLayer::set_positions`]).
    positions_km: Vec<(f64, f64)>,
    /// The storm field's lattice positions and the split tables, when the cascade has the field
    /// and every unit has a position.
    field: Option<FieldDraws>,
    /// Rain hours of the day before per unit (cascade neighbours).
    prev_hours: Vec<[f64; 24]>,
    /// Water in the hourly quick-flow reservoir of every unit, m3.
    quick_store_m3: Vec<f64>,
    /// Day counter (the stream of the generator).
    day: u64,
    /// Baseflow filter state per unit: local runoff and quick flow of the day before, m3/day.
    filter_prev: Vec<(f64, f64)>,
    /// Rain hours of the current day as shares of the day (set before the land step).
    shape: Vec<Option<[f64; 24]>>,
}

/// What the field mode of the cascade needs besides its parameters: the units' lattice positions
/// and the quantile tables of the Beta splits ([`SplitTables`], shared by the members of an
/// ensemble).
#[derive(Clone, Debug)]
pub struct FieldDraws {
    pub points: Vec<FieldPoint>,
    pub tables: Arc<SplitTables>,
}

/// Giandotti's (1934) time of concentration, hours, of a catchment of `area_km2` with a main stream
/// of `length_m` and a mean elevation `height_m` above the outlet:
/// `t_c = (4 sqrt(A) + 1.5 L) / (0.8 sqrt(H))` (km2, km, m). Fitted to catchments of 170 km2 and more;
/// Kirpich's (1940) formula, used until 2026-12-17, comes from fields of less than a square kilometre.
pub fn giandotti_tc_hours(area_km2: f64, length_m: f64, height_m: f64) -> f64 {
    (4.0 * area_km2.sqrt() + 1.5 * length_m / 1000.0) / (0.8 * height_m.max(1.0).sqrt())
}

/// Main stream length of a catchment of `area_km2`, m: Hack (1957), `1.4 A^0.6` in miles and
/// square miles.
pub fn hack_length_m(area_km2: f64) -> f64 {
    1.4 * (area_km2 / 2.59).powf(0.6) * 1609.0
}

/// Lag of a catchment of `area_km2` whose mean elevation lies `height_m` above its outlet, hours:
/// 0.6 times the time of concentration (SCS lag) over the stream length of [`hack_length_m`], at
/// least an hour.
pub fn catchment_lag_hours(area_km2: f64, height_m: f64) -> f64 {
    (0.6 * giandotti_tc_hours(area_km2, hack_length_m(area_km2), height_m)).max(1.0)
}

/// Random stream of every unit's rain cascade when neighbouring units share their storms: the
/// units of one headwater catchment of at most `storm_km2` of upstream area draw with the same
/// random numbers (the stream of the catchment's outlet unit), so a burst falls in the same hours
/// in all of them; their volumes and wetness classes still differ. Units with more upstream area
/// keep their own stream. `upstream_km2` is the upstream area of every unit.
pub fn storm_streams(
    downstream: &[Option<usize>],
    upstream_km2: &[f64],
    storm_km2: f64,
) -> Vec<usize> {
    (0..downstream.len())
        .map(|u| {
            let mut at = u;
            for _ in 0..downstream.len() {
                match downstream[at] {
                    Some(d) if upstream_km2[d] <= storm_km2 => at = d,
                    _ => break,
                }
            }
            at
        })
        .collect()
}

/// [`storm_streams`] of a river network with the cascade's `storm_km2`, empty (one stream per
/// unit) when it is 0. With the storm field in the cascade the streams are the fallback for a
/// layer whose units have no positions ([`SubdailyLayer::stream`]).
pub fn network_streams(cascade: &CascadeParams, reaches: &[Reach]) -> Vec<usize> {
    if cascade.storm_km2 <= 0.0 {
        return Vec::new();
    }
    let down: Vec<Option<usize>> = reaches.iter().map(|r| r.downstream).collect();
    storm_streams(&down, &upstream_areas(reaches), cascade.storm_km2)
}

impl SubdailyLayer {
    pub fn new(cascade: CascadeParams, nested: Vec<bool>, lag_h: Vec<f64>, seed: u64) -> Self {
        let n = nested.len();
        Self {
            cascade,
            nested,
            lag_h,
            seed,
            record_hours: true,
            quick: None,
            streams: Vec::new(),
            positions_km: Vec::new(),
            field: None,
            prev_hours: vec![[0.0; 24]; n],
            quick_store_m3: vec![0.0; n],
            day: 0,
            shape: vec![None; n],
            filter_prev: vec![(f64::NAN, 0.0); n],
        }
    }

    /// Places the units in the storm field (centroids in km, x towards the east). With the field
    /// in the cascade and a position for every unit the cascade draws from the field
    /// ([`CascadeParams::disaggregate_field`]); otherwise from the shared-storm streams
    /// (`streams`, [`network_streams`]), with a warning when the cascade has the field.
    pub fn set_positions(&mut self, positions_km: Vec<(f64, f64)>) {
        if self.cascade.storm.is_some() && positions_km.len() != self.nested.len() {
            eprintln!(
                "rain cascade: {} unit positions for {} units, the storm field stays off \
                 (shared storms of storm_km2 instead)",
                positions_km.len(),
                self.nested.len()
            );
        }
        self.positions_km = positions_km;
        self.field = match &self.cascade.storm {
            Some(f) if self.positions_km.len() == self.nested.len() => Some(FieldDraws {
                points: self
                    .positions_km
                    .iter()
                    .map(|&(x, y)| f.point(x, y))
                    .collect(),
                tables: Arc::new(SplitTables::new(&self.cascade)),
            }),
            _ => None,
        };
    }

    /// The units' positions, km ([`SubdailyLayer::set_positions`]).
    pub fn positions_km(&self) -> &[(f64, f64)] {
        &self.positions_km
    }

    /// The field draws, when the cascade runs in the field mode.
    pub fn field(&self) -> Option<&FieldDraws> {
        self.field.as_ref()
    }

    pub fn is_nested(&self, unit: usize) -> bool {
        self.nested.get(unit).copied().unwrap_or(false)
    }

    /// Disaggregates the day's precipitation of every nested unit and keeps the hourly shares
    /// for the land step; returns the shares of unit `u` with [`SubdailyLayer::shape`].
    pub fn begin_day(&mut self, precipitation_mm: &[f64], day_of_year: u32) {
        self.day += 1;
        let season = season_of(day_of_year);
        for (u, p) in precipitation_mm.iter().enumerate() {
            if !self.is_nested(u) {
                continue;
            }
            let total = p.max(0.0);
            let hours = match (&self.field, &self.cascade.storm) {
                (Some(fd), Some(f)) => {
                    let (point, day) = (fd.points[u], self.day);
                    self.cascade.disaggregate_field(
                        total,
                        day_of_year,
                        &self.prev_hours[u],
                        false,
                        &fd.tables,
                        |level, hour| {
                            f.uniform(self.seed, point, u as u64, season, level, day, hour as u64)
                        },
                    )
                }
                _ => {
                    let mut rng = Rng::new(
                        self.seed
                            ^ self.day.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                            ^ (self.stream(u) as u64).wrapping_mul(0xD1B5_4A32_D192_ED03),
                    );
                    self.cascade.disaggregate(
                        total,
                        day_of_year,
                        &self.prev_hours[u],
                        false,
                        &mut rng,
                    )
                }
            };
            self.prev_hours[u] = hours;
            self.shape[u] = (total > 0.0).then(|| hours.map(|h| h / total));
        }
    }

    /// Random stream of unit `u` (the unit itself in the field mode, whose draws carry the
    /// correlation between units).
    pub fn stream(&self, u: usize) -> usize {
        if self.field.is_some() {
            return u;
        }
        self.streams.get(u).copied().unwrap_or(u)
    }

    /// Hourly shares of the day's rain of unit `u` (sum 1), `None` without nesting or rain.
    pub fn shape(&self, u: usize) -> Option<[f64; 24]> {
        self.shape.get(u).copied().flatten()
    }

    /// Quick part of the unit's local runoff of the day (`local_m3`, m3) by the Lyne and Hollick
    /// filter, m3.
    /// Hours of the day before of unit `u` (mm per hour), the state of its cascade.
    pub fn prev_hours(&self, u: usize) -> [f64; 24] {
        self.prev_hours.get(u).copied().unwrap_or([0.0; 24])
    }

    /// Days counted so far (the counter of the last day).
    pub fn day_count(&self) -> u64 {
        self.day
    }

    /// Advances the day counter as [`SubdailyLayer::begin_day`] does and returns it, for an
    /// engine that draws the hours itself (`crate::land_batch`).
    pub fn advance_day(&mut self) -> u64 {
        self.day += 1;
        self.day
    }

    /// Sets the hours of nested unit `u` drawn elsewhere (an engine) for the day's precipitation
    /// `total` (mm), as [`SubdailyLayer::begin_day`] sets them.
    pub fn set_hours(&mut self, u: usize, hours: [f64; 24], total: f64) {
        self.prev_hours[u] = hours;
        self.shape[u] = (total > 0.0).then(|| hours.map(|h| h / total));
    }

    ///
    /// Returns the quick flow and the part of it carried from the days before (`a q_f(t-1)`, the
    /// recession of earlier quick flow), m3.
    pub fn quick_part(&mut self, u: usize, local_m3: f64) -> (f64, f64) {
        const A: f64 = 0.925;
        let Some(prev) = self.filter_prev.get_mut(u) else {
            return (0.0, 0.0);
        };
        let q = local_m3.max(0.0);
        let quick = if prev.0.is_nan() {
            0.0
        } else {
            (A * prev.1 + 0.5 * (1.0 + A) * (q - prev.0)).clamp(0.0, q)
        };
        let carried = (A * prev.1).min(quick);
        *prev = (q, quick);
        (quick, carried)
    }

    /// The hours of a nested unit after the day: `local_m3` is the unit's local runoff of the day
    /// (m3), `m3_per_mm` its area (m3 per mm), `storm` the storm basin's hourly inflow and outflow
    /// (m3 per hour) if it has one, `daily_m3s` the unit's daily outflow from the river network.
    ///
    /// Only the quick flow the day's rain can have made follows the rain's hours: the rise of the
    /// filter's quick flow over its recession from the days before, at most the day's
    /// precipitation over the unit. The recession and the rest (snowmelt, slow quick flow of the
    /// daily soil) enter evenly over the day. Before 2026-11-25 all of the day's quick flow
    /// followed the rain hours, so a trace of rain on a day of snowmelt or of yesterday's
    /// recession put the whole day's quick flow into one hour (flash floods "after 0 mm of rain",
    /// peaks of the small units 3.7 times the observed).
    pub fn end_day(
        &mut self,
        u: usize,
        local_m3: f64,
        m3_per_mm: f64,
        storm: Option<(&[f64; 24], &[f64; 24])>,
        daily_m3s: f64,
    ) -> UnitHours {
        let storm_out: f64 = storm.map_or(0.0, |(_, o)| o.iter().sum());
        // The basin's outflow keeps its own hours; the rest of the quick flow as above.
        let (quick, carried) = self.quick_part(u, local_m3);
        let quick_m3 = (quick - storm_out).max(0.0);
        let rain_m3 = self.prev_hours(u).iter().sum::<f64>() * m3_per_mm.max(0.0);
        let event_m3 = match self.shape(u) {
            Some(_) => (quick - carried).clamp(0.0, quick_m3).min(rain_m3),
            None => 0.0,
        };
        let even_m3 = quick_m3 - event_m3;
        let shape = self.shape(u).unwrap_or([1.0 / 24.0; 24]);
        let k = self.lag_h.get(u).copied().unwrap_or(1.0).max(0.1);
        let keep = (-1.0 / k).exp();
        let mut h = UnitHours {
            rain_mm: self.prev_hours.get(u).copied().unwrap_or([0.0; 24]),
            daily_m3s,
            ..UnitHours::default()
        };
        let mut store = self.quick_store_m3.get(u).copied().unwrap_or(0.0);
        let mut total_out = 0.0;
        for t in 0..24 {
            let mut input = event_m3 * shape[t] + even_m3 / 24.0;
            if let Some((inflow, outflow)) = storm {
                input += outflow[t];
                h.storm_in_m3s[t] = inflow[t] / 3600.0;
                h.storm_out_m3s[t] = outflow[t] / 3600.0;
            }
            store += input;
            let out = store * (1.0 - keep);
            store -= out;
            h.quick_m3s[t] = out / 3600.0;
            total_out += out;
        }
        if let Some(s) = self.quick_store_m3.get_mut(u) {
            *s = store;
        }
        let mean = total_out / 86_400.0;
        let max = h.quick_m3s.iter().copied().fold(0.0, f64::max);
        h.peak_m3s = daily_m3s + (max - mean).max(0.0);
        h.flow_m3s = h.quick_m3s.map(|q| (daily_m3s + q - mean).max(0.0));
        h
    }

    /// The hours of all units after the day by the paths of their quick flow
    /// ([`crate::quickflow`]): `quick` the components of every unit, `storm` the hourly inflow and
    /// outflow (m3) of its storm-water basins, `river` the network (reach lengths,
    /// water bodies), `daily_m3s` the daily outflows.
    pub fn end_day_by_paths(
        &mut self,
        quick: &[QuickDay],
        storm: &[Option<([f64; 24], [f64; 24])>],
        river: &RiverNetwork,
        daily_m3s: &[f64],
    ) -> Vec<Option<UnitHours>> {
        let n = quick.len();
        let Some(mut paths) = self.quick.take() else {
            return vec![None; n];
        };
        let local: Vec<[f64; 24]> = (0..n)
            .map(|u| {
                if !self.is_nested(u) {
                    return [0.0; 24];
                }
                let rain = if self.shape(u).is_some() {
                    self.prev_hours[u]
                } else {
                    [0.0; 24]
                };
                let out = storm[u].as_ref().map(|s| &s.1);
                paths.unit_hours(u, &quick[u], &rain, river.reaches[u].area_km2 * 1000.0, out)
            })
            .collect();
        let flows = paths.route(
            &local,
            river.order(),
            &|i| river.reaches[i].downstream,
            &|i| river.reaches[i].length_km,
            &|i| {
                if river.waterbodies[i].is_some() {
                    1.0 - river.waterbody_share.get(i).copied().unwrap_or(1.0)
                } else {
                    1.0
                }
            },
            daily_m3s,
        );
        self.quick = Some(paths);
        (0..n)
            .map(|u| {
                self.is_nested(u).then(|| {
                    let flow = hours_around_the_day(daily_m3s[u], &flows[u]);
                    let mut h = UnitHours {
                        rain_mm: self.prev_hours[u],
                        quick_m3s: local[u].map(|q| q / 3600.0),
                        flow_m3s: flow,
                        peak_m3s: flow.iter().copied().fold(daily_m3s[u], f64::max),
                        daily_m3s: daily_m3s[u],
                        ..UnitHours::default()
                    };
                    if let Some((inflow, outflow)) = &storm[u] {
                        h.storm_in_m3s = inflow.map(|x| x / 3600.0);
                        h.storm_out_m3s = outflow.map(|x| x / 3600.0);
                    }
                    h
                })
            })
            .collect()
    }
}

crate::snapshot! { SubdailyLayer {
    saved {
        nested: Vec<bool>,
        seed: u64,
        record_hours: bool,
        prev_hours: Vec<[f64; 24]>,
        quick_store_m3: Vec<f64>,
        day: u64,
        filter_prev: Vec<(f64, f64)>,
    }
    nested { quick: Option<QuickPaths> }
    fixed { cascade, lag_h, streams, positions_km }
    runtime { shape, field }
} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concentration_time_and_lag_of_catchments() {
        // 100 km2, 20 km of stream, 400 m above the outlet: (40 + 30) / 16 = 4.375 hours.
        assert!((giandotti_tc_hours(100.0, 20_000.0, 400.0) - 4.375).abs() < 1e-12);
        // A small steep catchment answers within the hour, a flat or large one later.
        assert_eq!(catchment_lag_hours(1.0, 400.0), 1.0);
        assert!(catchment_lag_hours(100.0, 50.0) > catchment_lag_hours(100.0, 800.0));
        assert!(catchment_lag_hours(200.0, 400.0) > catchment_lag_hours(50.0, 400.0));
        // A flat unit (mean elevation at or below the outlet) stays finite.
        assert!(catchment_lag_hours(100.0, -5.0).is_finite());
    }

    /// The same daily quick runoff falling in a short burst gives a higher instantaneous peak
    /// than spread over the day; a longer lag damps it; volumes are kept over the days.
    #[test]
    fn bursts_raise_the_peak_and_the_lag_damps_it() {
        let run = |shape: [f64; 24], lag: f64| {
            let mut l = SubdailyLayer::new(CascadeParams::default(), vec![true], vec![lag], 1);
            // A dry day first (the filter needs the day before), then the storm day.
            // 10 km2 (1e4 m3 per mm) and 50 mm of rain on the storm day.
            l.shape[0] = Some([1.0 / 24.0; 24]);
            l.end_day(0, 0.0, 1e4, None, 10.0);
            l.shape[0] = Some(shape);
            l.prev_hours[0] = shape.map(|s| 50.0 * s);
            let a = l.end_day(0, 360_000.0, 1e4, None, 10.0);
            l.shape[0] = Some([1.0 / 24.0; 24]);
            l.prev_hours[0] = [0.0; 24];
            let b = l.end_day(0, 0.0, 1e4, None, 10.0);
            let c = l.end_day(0, 0.0, 1e4, None, 10.0);
            let out: f64 = [a.clone(), b, c]
                .iter()
                .map(|h| h.quick_m3s.iter().sum::<f64>() * 3600.0)
                .sum();
            let quick = 0.5 * 1.925 * 360_000.0;
            (a.peak_m3s, out + l.quick_store_m3[0] - quick)
        };
        let mut burst = [0.0; 24];
        burst[14] = 0.7;
        burst[15] = 0.3;
        let (p_burst, v1) = run(burst, 1.0);
        let (p_even, v2) = run([1.0 / 24.0; 24], 1.0);
        let (p_slow, _) = run(burst, 6.0);
        assert!(p_burst > p_even + 10.0, "{p_burst} {p_even}");
        assert!(p_slow < p_burst);
        // What entered the hourly reservoir left it or is still in it.
        assert!(v1.abs() < 1e-6 && v2.abs() < 1e-6, "{v1} {v2}");
        // Even rain over a day keeps the peak near the daily mean.
        assert!(p_even < 10.0 + 4.5, "{p_even}");
    }

    /// A trace of rain on a day of snowmelt (or of yesterday's recession) does not put the
    /// day's quick flow into its one wet hour: only what the rain can have made follows it.
    #[test]
    fn a_trace_of_rain_does_not_concentrate_the_day_s_quick_flow() {
        let mut l = SubdailyLayer::new(CascadeParams::default(), vec![true], vec![1.0], 1);
        l.shape[0] = None;
        l.end_day(0, 0.0, 1e4, None, 10.0);
        let mut shape = [0.0; 24];
        shape[12] = 1.0;
        l.shape[0] = Some(shape);
        l.prev_hours[0] = shape.map(|s| 0.1 * s);
        let h = l.end_day(0, 360_000.0, 1e4, None, 10.0);
        // 0.1 mm over 10 km2 is 1,000 m3: an hour of at most 1,000 m3 on top of an even day.
        let even = h.quick_m3s[11];
        assert!(
            h.quick_m3s[12] - even < 1_000.0 / 3600.0,
            "{:?}",
            h.quick_m3s
        );
        assert!(h.peak_m3s < 10.0 + 1.0, "{}", h.peak_m3s);
    }

    /// Units of a small headwater catchment share its storms, larger rivers draw on their own.
    #[test]
    fn neighbouring_headwaters_share_the_hours_of_a_storm() {
        // 0 and 1 drain into 2, 2 and 3 into 4.
        let down = [Some(2), Some(2), Some(4), Some(4), None];
        let area = [100.0, 120.0, 300.0, 200.0, 620.0];
        assert_eq!(storm_streams(&down, &area, 500.0), vec![2, 2, 2, 3, 4]);
        assert_eq!(storm_streams(&down, &area, 1000.0), vec![4; 5]);
        assert_eq!(storm_streams(&down, &area, 50.0), vec![0, 1, 2, 3, 4]);
        let mut l = SubdailyLayer::new(CascadeParams::default(), vec![true; 5], vec![1.0; 5], 3);
        l.begin_day(&[10.0; 5], 200);
        assert_ne!(l.shape(0), l.shape(1));
        l.streams = storm_streams(&down, &area, 500.0);
        l.begin_day(&[10.0; 5], 201);
        assert_eq!(l.shape(0), l.shape(1));
        assert_ne!(l.shape(0), l.shape(3));
    }

    /// The storm field: neighbouring units draw correlated hours, distant ones independent hours;
    /// a unit's hours do not depend on which other units are drawn (counter-based); without
    /// positions the layer draws as before.
    #[test]
    fn the_storm_field_correlates_neighbouring_units() {
        let mut cascade =
            CascadeParams::from_toml(include_str!("../../../regions/austria/rain_cascade.toml"))
                .unwrap();
        cascade.storm = Some(crate::storm_field::StormField {
            length_km: [100.0; 2],
            nugget: [0.1; 2],
            speed_kmh: [130.0, 65.0],
        });
        let positions = vec![(4600.0, 2800.0), (4605.0, 2803.0), (5000.0, 2800.0)];
        let layer = |nested: Vec<bool>| {
            let mut l = SubdailyLayer::new(cascade.clone(), nested, vec![1.0; 3], 11);
            l.set_positions(positions.clone());
            assert!(l.field().is_some());
            l
        };
        let mut all = layer(vec![true; 3]);
        let mut alone = layer(vec![true, false, false]);
        let corr = |a: &[f64], b: &[f64]| {
            let n = a.len() as f64;
            let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
            let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
            for (x, y) in a.iter().zip(b) {
                ab += (x - ma) * (y - mb);
                aa += (x - ma).powi(2);
                bb += (y - mb).powi(2);
            }
            ab / (aa * bb).sqrt()
        };
        let (mut near, mut far) = (0.0, 0.0);
        let days = 1500;
        for d in 0..days {
            let doy = (d % 365 + 1) as u32;
            all.begin_day(&[15.0, 18.0, 15.0], doy);
            alone.begin_day(&[15.0, 0.0, 0.0], doy);
            assert_eq!(all.prev_hours(0), alone.prev_hours(0));
            let h: Vec<[f64; 24]> = (0..3).map(|u| all.prev_hours(u)).collect();
            near += corr(&h[0], &h[1]) / days as f64;
            far += corr(&h[0], &h[2]) / days as f64;
            for x in &h {
                assert!(x.iter().all(|v| *v >= 0.0));
            }
            assert!((h[1].iter().sum::<f64>() - 18.0).abs() < 1e-9);
        }
        // About 6 km apart: the stations' 0.6 to 0.7 at 18 km; 400 km apart: what independent
        // draws give on days that are all wet (the position classes of the boxes alike), about 0.1.
        assert!(near > 0.6, "{near}");
        assert!(far.abs() < 0.15 && near > far + 0.45, "{far}");
        // Without positions every unit draws from its own stream, as before the field.
        let mut plain = SubdailyLayer::new(cascade.clone(), vec![true; 3], vec![1.0; 3], 11);
        let mut old = SubdailyLayer::new(
            CascadeParams {
                storm: None,
                ..cascade.clone()
            },
            vec![true; 3],
            vec![1.0; 3],
            11,
        );
        plain.begin_day(&[15.0, 18.0, 15.0], 200);
        old.begin_day(&[15.0, 18.0, 15.0], 200);
        assert!(plain.field().is_none());
        assert_eq!(plain.prev_hours(2), old.prev_hours(2));
    }

    /// A cascade with the storm field whose units get no positions (or the wrong number) keeps
    /// the shared storms of `storm_km2`: the streams of the network are there, the field is off.
    #[test]
    fn without_positions_the_storm_field_falls_back_to_shared_storms() {
        let mut cascade =
            CascadeParams::from_toml(include_str!("../../../regions/austria/rain_cascade.toml"))
                .unwrap();
        assert!(cascade.storm.is_some());
        cascade.storm_km2 = 500.0;
        // 0 and 1 drain into 2, 2 and 3 into 4.
        let reaches: Vec<Reach> = [
            (Some(2), 100.0),
            (Some(2), 120.0),
            (Some(4), 80.0),
            (Some(4), 200.0),
            (None, 120.0),
        ]
        .into_iter()
        .map(|(downstream, area_km2)| Reach {
            downstream,
            area_km2,
            length_km: 10.0,
        })
        .collect();
        let streams = network_streams(&cascade, &reaches);
        assert_eq!(streams, vec![2, 2, 2, 3, 4]);
        let shared = |positions: Vec<(f64, f64)>| {
            let mut l = SubdailyLayer::new(cascade.clone(), vec![true; 5], vec![1.0; 5], 3);
            l.streams = streams.clone();
            l.set_positions(positions);
            assert!(l.field().is_none());
            assert_eq!(l.stream(1), 2);
            l.begin_day(&[10.0; 5], 200);
            assert_eq!(l.shape(0), l.shape(1));
            assert_ne!(l.shape(0), l.shape(3));
            l.shape(0)
        };
        let none = shared(Vec::new());
        let wrong = shared(vec![(4600.0, 2800.0); 3]);
        assert_eq!(none, wrong);
        // With a position for every unit the field is on and every unit draws its own numbers.
        let mut l = SubdailyLayer::new(cascade.clone(), vec![true; 5], vec![1.0; 5], 3);
        l.streams = streams.clone();
        l.set_positions((0..5).map(|u| (4600.0 + 30.0 * u as f64, 2800.0)).collect());
        assert!(l.field().is_some());
        assert_eq!(l.stream(1), 1);
    }

    #[test]
    fn cascades_are_drawn_only_for_nested_units_and_keep_the_shares() {
        let mut l = SubdailyLayer::new(
            CascadeParams::default(),
            vec![true, false],
            vec![1.0, 1.0],
            42,
        );
        l.begin_day(&[12.0, 12.0], 200);
        let s = l.shape(0).unwrap();
        assert!((s.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(l.shape(1).is_none());
        l.begin_day(&[0.0, 5.0], 201);
        assert!(l.shape(0).is_none());
    }
}
