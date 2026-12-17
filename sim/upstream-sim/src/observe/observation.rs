//! The observation step: from the true season to what the player sees.
//!
//! [`Network::observe`] walks over the stations, applies failure, decay, sampling, the
//! resolution limit of satellite products and the error model of every channel, and then
//! fills places without a measurement with flagged estimates. Without any station only a
//! [`Qualitative`] statement is produced (tier 0 of the knowledge tree).
//!
//! Every random draw comes from [`super::stream`] keyed by seed, season, station, channel and
//! location, so the result does not depend on the order of stations or calls.

use super::stations::{Location, Measurand, Network, Scope};
use super::stream;
use super::truth::SeasonTruth;

/// Why a reading is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MissingReason {
    /// The sensor failed and has not been maintained.
    SensorFailure,
    /// The sampling interval is longer than a season and this season has no sample.
    NoOverpass,
    /// The area is below what the product resolves (GRACE-class, SWOT-class).
    BelowResolution,
    /// The station stands where the quantity does not exist (a lake gauge without a lake).
    NotPresent,
}

/// Kind of a reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ReadingKind {
    /// Measured by a station, with its errors.
    Measured,
    /// Derived from neighbouring measurements; shown with a wider sigma and a flag.
    Estimated,
    Missing(MissingReason),
}

/// One value (or gap) of the briefing.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reading {
    pub measurand: Measurand,
    pub location: Location,
    /// Station that produced it (`None` for estimates).
    pub station: Option<usize>,
    /// The value in the unit of the measurand; `None` when missing.
    pub value: Option<f64>,
    /// Expected 1-sigma uncertainty of the value as the player may state it (random part,
    /// persistent part, extrapolation, decay; not the unknown fixed bias).
    pub sigma: f64,
    pub kind: ReadingKind,
}

/// Qualitative statement of tier 0 ("probably enough water").
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Qualitative {
    ProbablyEnough,
    PossiblyTight,
    ProbablyShort,
}

/// What the player learns about one season from the monitoring network.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Observation {
    pub season: u64,
    pub readings: Vec<Reading>,
    /// Set only when the network has no station at all.
    pub qualitative: Option<Qualitative>,
}

impl Observation {
    pub fn measured(&self) -> impl Iterator<Item = &Reading> {
        self.readings
            .iter()
            .filter(|r| r.kind == ReadingKind::Measured)
    }

    pub fn estimates(&self) -> impl Iterator<Item = &Reading> {
        self.readings
            .iter()
            .filter(|r| r.kind == ReadingKind::Estimated)
    }

    /// First reading with a value for a measurand at a location (measured before
    /// estimated).
    pub fn value(&self, measurand: Measurand, location: Location) -> Option<&Reading> {
        let mut found = None;
        for r in &self.readings {
            if r.measurand == measurand && r.location == location && r.value.is_some() {
                if r.kind == ReadingKind::Measured {
                    return Some(r);
                }
                found = Some(r);
            }
        }
        found
    }
}

/// Settings of the observation step.
#[derive(Clone, Debug, PartialEq)]
pub struct ObserveConfig {
    /// Seed of all random streams.
    pub seed: u64,
    /// Season counter; part of every random stream.
    pub season: u64,
    /// Relative sigma added to estimates for unobserved places.
    pub estimate_rel_sigma: f64,
    /// Absolute sigma floor of temperature estimates, degrees C.
    pub estimate_temperature_sigma: f64,
    /// Absolute sigma floor of groundwater head estimates, m.
    pub estimate_head_sigma_m: f64,
    /// Probability that the expert opinion is one class off.
    pub expert_error: f64,
    /// Normal basin precipitation of a season, mm; a season below 70 percent of it is
    /// noticed as dry even without stations.
    pub reference_precipitation_mm: Option<f64>,
}

impl ObserveConfig {
    pub fn new(seed: u64, season: u64) -> Self {
        Self {
            seed,
            season,
            estimate_rel_sigma: 0.25,
            estimate_temperature_sigma: 1.5,
            estimate_head_sigma_m: 5.0,
            expert_error: 0.2,
            reference_precipitation_mm: None,
        }
    }
}

impl Qualitative {
    /// The expert statement: visible shortages and dry seasons are noticed, everything else
    /// is "probably enough water"; with probability `expert_error` the opinion is one class
    /// off.
    pub fn statement(truth: &SeasonTruth, cfg: &ObserveConfig) -> Self {
        let deficit = if truth.demand_m3 > 0.0 {
            truth.shortage_m3 / truth.demand_m3
        } else {
            0.0
        };
        let mut score: i32 = if deficit > 0.15 {
            2
        } else if deficit > 0.02 {
            1
        } else {
            0
        };
        if cfg
            .reference_precipitation_mm
            .is_some_and(|r| truth.basin_precipitation_mm < 0.7 * r)
        {
            score += 1;
        }
        let mut rng = stream(cfg.seed, &[0xE8, cfg.season]);
        if rng.uniform() < cfg.expert_error {
            score += if rng.uniform() < 0.5 { -1 } else { 1 };
        }
        match score.clamp(0, 2) {
            0 => Self::ProbablyEnough,
            1 => Self::PossiblyTight,
            _ => Self::ProbablyShort,
        }
    }
}

impl Network {
    /// Produces the observation of one season and ages the network by one season (decay,
    /// failures). `cfg.season` must increase from call to call.
    pub fn observe(&mut self, truth: &SeasonTruth, cfg: &ObserveConfig) -> Observation {
        let mut readings = Vec::new();
        if self.is_empty() {
            return Observation {
                season: cfg.season,
                readings,
                qualitative: Some(Qualitative::statement(truth, cfg)),
            };
        }
        let season_days = f64::from(truth.days.max(1));
        for si in 0..self.stations.len() {
            let st = self.types.get(&self.stations[si].type_id).cloned();
            let Some(st) = st else { continue };
            let station = &mut self.stations[si];
            if station.closed {
                continue;
            }
            if !station.failed
                && stream(cfg.seed, &[0xFA11, cfg.season, si as u64]).uniform() < st.failure_prob
            {
                station.failed = true;
            }
            let decay = 1.0 + st.decay_sigma_growth * f64::from(station.seasons_since_maintenance);
            let (failed, reference, location) =
                (station.failed, station.reference, station.location);
            let every = (st.interval_days / season_days).ceil().max(1.0) as u64;
            let overpass = every == 1 || cfg.season % every == si as u64 % every;
            let n_samples = (season_days / st.interval_days).max(1.0);
            for (ci, ch) in st.channels.iter().enumerate() {
                let missing = |loc: Location, why: MissingReason| Reading {
                    measurand: ch.measurand,
                    location: loc,
                    station: Some(si),
                    value: None,
                    sigma: f64::NAN,
                    kind: ReadingKind::Missing(why),
                };
                if failed {
                    readings.push(missing(location, MissingReason::SensorFailure));
                    continue;
                }
                if !overpass {
                    readings.push(missing(location, MissingReason::NoOverpass));
                    continue;
                }
                // Locations served by this channel.
                let places: Vec<usize> = if st.wide_area {
                    let all = ch.measurand.locations(truth);
                    let ok: Vec<usize> = all
                        .iter()
                        .copied()
                        .filter(|&i| match ch.measurand.scope() {
                            Scope::Basin => truth.total_area_km2 >= st.min_area_km2,
                            Scope::Reach => truth.upstream_area_km2[i] >= st.min_area_km2,
                            Scope::Unit => true,
                        })
                        .collect();
                    if ok.is_empty() {
                        readings.push(missing(location, MissingReason::BelowResolution));
                    }
                    ok
                } else {
                    match location {
                        Location::Unit(i) => vec![i],
                        Location::Basin => vec![0],
                    }
                };
                let (z_rel, z_abs) = Network::systematic_draw(cfg.seed, si, ci);
                let range = reference
                    .zip(ch.error.range_rel)
                    .map(|(r, (lo, hi))| (r * lo, r * hi));
                for i in places {
                    let loc = if ch.measurand.scope() == Scope::Basin {
                        Location::Basin
                    } else {
                        Location::Unit(i)
                    };
                    let Some(v) = ch.measurand.truth(truth, i) else {
                        readings.push(missing(loc, MissingReason::NotPresent));
                        continue;
                    };
                    if !st.wide_area
                        && st.min_area_km2 > 0.0
                        && truth
                            .upstream_area_km2
                            .get(i)
                            .is_some_and(|a| *a < st.min_area_km2)
                    {
                        readings.push(missing(loc, MissingReason::BelowResolution));
                        continue;
                    }
                    let e = &ch.error;
                    let (rand, _) = e.parts(v, n_samples, decay);
                    let ext = e.extrapolation_sigma(v, decay, range);
                    let draw = stream(
                        cfg.seed,
                        &[0x0B5E, cfg.season, si as u64, ci as u64, i as u64],
                    )
                    .normal();
                    let ext_draw = stream(
                        cfg.seed,
                        &[0xE7, cfg.season, si as u64, ci as u64, i as u64],
                    )
                    .normal();
                    let sys = (z_rel * e.systematic_rel_sigma * v + z_abs * e.systematic_abs_sigma)
                        * decay;
                    let mut m =
                        v * (1.0 + e.bias_rel) + e.bias_abs + sys + draw * rand + ext * ext_draw;
                    if ch.measurand.non_negative() {
                        m = m.max(0.0);
                    }
                    readings.push(Reading {
                        measurand: ch.measurand,
                        location: loc,
                        station: Some(si),
                        value: Some(m),
                        sigma: e.total_sigma(v, n_samples, decay, range),
                        kind: ReadingKind::Measured,
                    });
                }
            }
        }
        for s in &mut self.stations {
            s.seasons_since_maintenance += 1;
        }
        let estimates = estimate_unobserved(&readings, truth, cfg);
        readings.extend(estimates);
        Observation {
            season: cfg.season,
            readings,
            qualitative: None,
        }
    }
}

/// Hop distances from `from` over the undirected river graph.
fn hops(downstream: &[Option<usize>], from: usize) -> Vec<u32> {
    let n = downstream.len();
    let mut adj = vec![Vec::new(); n];
    for (i, d) in downstream.iter().enumerate() {
        if let Some(d) = d {
            adj[i].push(*d);
            adj[*d].push(i);
        }
    }
    let mut dist = vec![u32::MAX; n];
    dist[from] = 0;
    let mut queue = vec![from];
    let mut k = 0;
    while k < queue.len() {
        let i = queue[k];
        for &j in &adj[i] {
            if dist[j] == u32::MAX {
                dist[j] = dist[i] + 1;
                queue.push(j);
            }
        }
        k += 1;
    }
    dist
}

/// Estimates for places without a measurement: inverse-square hop-distance weighting of the
/// measured values of the same quantity on the river graph; discharge is scaled by upstream
/// area (specific discharge). The sigma combines the spread between neighbours, their own
/// sigma and a method error.
fn estimate_unobserved(
    readings: &[Reading],
    truth: &SeasonTruth,
    cfg: &ObserveConfig,
) -> Vec<Reading> {
    let mut out = Vec::new();
    let mut kinds: Vec<Measurand> = readings
        .iter()
        .filter(|r| r.kind == ReadingKind::Measured)
        .map(|r| r.measurand)
        .collect();
    kinds.sort();
    kinds.dedup();
    for m in kinds {
        if !m.interpolatable() || m.scope() == Scope::Basin {
            continue;
        }
        let measured: Vec<(usize, f64, f64)> = readings
            .iter()
            .filter(|r| r.kind == ReadingKind::Measured && r.measurand == m)
            .filter_map(|r| match (r.location, r.value) {
                (Location::Unit(i), Some(v)) => Some((i, v, r.sigma)),
                _ => None,
            })
            .collect();
        if measured.is_empty() {
            continue;
        }
        let have: std::collections::BTreeSet<usize> = measured.iter().map(|x| x.0).collect();
        for i in m.locations(truth) {
            if have.contains(&i) {
                continue;
            }
            let d = hops(&truth.downstream, i);
            let scale = |j: usize| -> f64 {
                if m == Measurand::Discharge {
                    truth.upstream_area_km2[i] / truth.upstream_area_km2[j].max(1e-9)
                } else {
                    1.0
                }
            };
            let (mut wsum, mut mean, mut sig2) = (0.0, 0.0, 0.0);
            let mut pts = Vec::new();
            for &(j, v, s) in &measured {
                let hop = d[j];
                let w = if hop == u32::MAX {
                    1e-6
                } else {
                    1.0 / f64::from((1 + hop) * (1 + hop))
                };
                let k = scale(j);
                pts.push((w, v * k));
                wsum += w;
                mean += w * v * k;
                sig2 += w * (s * k).powi(2);
            }
            mean /= wsum;
            sig2 /= wsum;
            let var: f64 = pts.iter().map(|(w, x)| w * (x - mean).powi(2)).sum::<f64>() / wsum;
            let method = match m {
                Measurand::Temperature | Measurand::WaterTemperature => {
                    cfg.estimate_temperature_sigma
                }
                Measurand::GroundwaterHead => cfg.estimate_head_sigma_m,
                _ => cfg.estimate_rel_sigma * mean.abs(),
            };
            let mut value = mean;
            if m.non_negative() {
                value = value.max(0.0);
            }
            out.push(Reading {
                measurand: m,
                location: Location::Unit(i),
                station: None,
                value: Some(value),
                sigma: (var + sig2 + method * method).sqrt(),
                kind: ReadingKind::Estimated,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::stations::{ErrorModel, StationTypes};

    /// Chain 0 -> 1 -> 2 -> 3 with a side unit 4 -> 3.
    pub(crate) fn truth() -> SeasonTruth {
        SeasonTruth {
            days: 91,
            precipitation_mm: vec![300.0, 320.0, 280.0, 340.0, 250.0],
            temperature_c: vec![8.0, 9.0, 10.0, 11.0, 7.0],
            discharge_m3s: vec![1.0, 2.5, 3.0, 4.5, 0.8],
            peak_discharge_m3s: Vec::new(),
            low_discharge_m3s: Vec::new(),
            waterbody_storage_m3: vec![None, None, Some(2.0e6), None, None],
            groundwater_head_m: vec![600.0, 590.0, 580.0, 570.0, 610.0],
            soil_saturation: vec![0.7; 5],
            snow_mm: vec![0.0; 5],
            basin_storage_mm: 900.0,
            basin_precipitation_mm: 300.0,
            area_km2: vec![10.0; 5],
            upstream_area_km2: vec![10.0, 20.0, 30.0, 50.0, 10.0],
            downstream: vec![Some(1), Some(2), Some(3), None, Some(3)],
            total_area_km2: 50.0,
            ..SeasonTruth::default()
        }
    }

    fn perfect_types() -> StationTypes {
        let mut t = StationTypes::default_table();
        for st in t.types.values_mut() {
            st.failure_prob = 0.0;
            st.decay_sigma_growth = 0.0;
            st.min_area_km2 = 0.0;
            for c in &mut st.channels {
                c.error = ErrorModel::perfect();
            }
        }
        t
    }

    #[test]
    fn zero_error_reproduces_truth() {
        let tr = truth();
        let mut n = Network::new(perfect_types());
        n.add("rain_gauge", Location::Unit(1), None).unwrap();
        n.add("stream_gauge", Location::Unit(3), Some(4.0)).unwrap();
        n.add("groundwater_well", Location::Unit(2), None).unwrap();
        n.add("lake_level_gauge", Location::Unit(2), None).unwrap();
        n.add("grace_satellite", Location::Basin, None).unwrap();
        let o = n.observe(&tr, &ObserveConfig::new(7, 0));
        let get = |m, i| o.value(m, Location::Unit(i)).unwrap().value.unwrap();
        assert_eq!(get(Measurand::Precipitation, 1), 320.0);
        assert_eq!(get(Measurand::Discharge, 3), 4.5);
        assert_eq!(get(Measurand::GroundwaterHead, 2), 580.0);
        assert_eq!(get(Measurand::WaterbodyStorage, 2), 2.0e6);
        assert_eq!(
            o.value(Measurand::TotalWaterStorage, Location::Basin)
                .unwrap()
                .value,
            Some(900.0)
        );
        assert!(o.qualitative.is_none());
    }

    #[test]
    fn observation_is_deterministic_for_a_seed() {
        let tr = truth();
        let build = || {
            let mut n = Network::new(StationTypes::default_table());
            n.add("rain_gauge", Location::Unit(1), None).unwrap();
            n.add("weather_radar", Location::Basin, None).unwrap();
            n.add("stream_gauge", Location::Unit(3), Some(4.0)).unwrap();
            n
        };
        let a = build().observe(&tr, &ObserveConfig::new(11, 5));
        let b = build().observe(&tr, &ObserveConfig::new(11, 5));
        let c = build().observe(&tr, &ObserveConfig::new(12, 5));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn random_error_matches_configured_distribution() {
        let tr = truth();
        let mut types = perfect_types();
        {
            let st = types.types.get_mut("rain_gauge").unwrap();
            st.interval_days = 91.0; // one sample per season
            let e = &mut st.channels[0].error;
            e.rel_sigma = 0.1;
            e.bias_rel = -0.05;
        }
        let mut n = Network::new(types);
        n.add("rain_gauge", Location::Unit(1), None).unwrap();
        let samples: Vec<f64> = (0..20_000)
            .map(|s| {
                let o = n.observe(&tr, &ObserveConfig::new(3, s));
                o.value(Measurand::Precipitation, Location::Unit(1))
                    .unwrap()
                    .value
                    .unwrap()
            })
            .collect();
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        let sd =
            (samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / samples.len() as f64).sqrt();
        assert!((mean - 320.0 * 0.95).abs() < 0.8, "mean {mean}");
        assert!((sd - 32.0).abs() < 0.8, "sd {sd}");
    }

    #[test]
    fn systematic_error_is_persistent_and_distributed_over_stations() {
        let tr = truth();
        let mut types = perfect_types();
        types.types.get_mut("rain_gauge").unwrap().channels[0]
            .error
            .systematic_rel_sigma = 0.1;
        let mut n = Network::new(types);
        for _ in 0..4000 {
            n.add("rain_gauge", Location::Unit(1), None).unwrap();
        }
        let o1 = n.observe(&tr, &ObserveConfig::new(3, 0));
        let o2 = n.observe(&tr, &ObserveConfig::new(3, 1));
        assert_eq!(
            o1.readings, o2.readings,
            "persistent error repeats each season"
        );
        let rel: Vec<f64> = o1
            .measured()
            .map(|r| r.value.unwrap() / 320.0 - 1.0)
            .collect();
        let mean = rel.iter().sum::<f64>() / rel.len() as f64;
        let sd = (rel.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / rel.len() as f64).sqrt();
        assert!(
            mean.abs() < 0.005 && (sd - 0.1).abs() < 0.005,
            "{mean} {sd}"
        );
    }

    #[test]
    fn failure_and_decay_and_maintenance() {
        let tr = truth();
        let mut types = perfect_types();
        {
            let st = types.types.get_mut("rain_gauge").unwrap();
            st.failure_prob = 1.0;
        }
        let mut n = Network::new(types);
        n.add("rain_gauge", Location::Unit(1), None).unwrap();
        let o = n.observe(&tr, &ObserveConfig::new(1, 0));
        assert_eq!(
            o.readings[0].kind,
            ReadingKind::Missing(MissingReason::SensorFailure)
        );
        n.maintain(0);
        assert!(!n.stations[0].failed);

        let mut types = perfect_types();
        {
            let st = types.types.get_mut("stream_gauge").unwrap();
            st.decay_sigma_growth = 0.5;
            st.channels[0].error.systematic_rel_sigma = 0.05;
        }
        let mut n = Network::new(types);
        n.add("stream_gauge", Location::Unit(3), Some(4.0)).unwrap();
        let s0 = n.observe(&tr, &ObserveConfig::new(1, 0)).readings[0].sigma;
        let s2 = {
            n.observe(&tr, &ObserveConfig::new(1, 1));
            n.observe(&tr, &ObserveConfig::new(1, 2)).readings[0].sigma
        };
        assert!((s2 / s0 - 2.0).abs() < 1e-9, "decay {s0} {s2}");
        n.maintain(0);
        let s3 = n.observe(&tr, &ObserveConfig::new(1, 3)).readings[0].sigma;
        assert!((s3 - s0).abs() < 1e-12);
    }

    #[test]
    fn satellite_resolution_limit_and_overpass() {
        let tr = truth();
        let mut n = Network::new(StationTypes::default_table());
        n.add("grace_satellite", Location::Basin, None).unwrap();
        n.add("swot_satellite", Location::Basin, None).unwrap();
        let o = n.observe(&tr, &ObserveConfig::new(1, 0));
        assert!(
            o.readings
                .iter()
                .all(|r| r.kind == ReadingKind::Missing(MissingReason::BelowResolution))
        );
        // A 30 day product has data every season (91 day season); a 200 day one would not.
        let mut types = perfect_types();
        types
            .types
            .get_mut("groundwater_well")
            .unwrap()
            .interval_days = 182.0;
        let mut n = Network::new(types);
        n.add("groundwater_well", Location::Unit(0), None).unwrap();
        let with_data = (0..4)
            .filter(|s| {
                n.observe(&tr, &ObserveConfig::new(1, *s)).readings[0]
                    .value
                    .is_some()
            })
            .count();
        assert_eq!(with_data, 2);
    }

    #[test]
    fn rating_curve_error_grows_for_extreme_flow() {
        let mut tr = truth();
        let mut n = Network::new(StationTypes::default_table());
        n.add("stream_gauge", Location::Unit(3), Some(4.5)).unwrap();
        let normal = n.observe(&tr, &ObserveConfig::new(1, 0)).readings[0].sigma / 4.5;
        tr.discharge_m3s[3] = 30.0; // far above 2 x reference
        let flood = n.observe(&tr, &ObserveConfig::new(1, 1)).readings[0].sigma / 30.0;
        assert!(flood > 3.0 * normal, "{normal} {flood}");
    }

    #[test]
    fn estimates_are_flagged_and_wider() {
        let tr = truth();
        let mut n = Network::new(perfect_types());
        n.add("rain_gauge", Location::Unit(1), None).unwrap();
        n.add("rain_gauge", Location::Unit(3), None).unwrap();
        n.add("stream_gauge", Location::Unit(3), Some(4.5)).unwrap();
        let o = n.observe(&tr, &ObserveConfig::new(1, 0));
        let est = o
            .value(Measurand::Precipitation, Location::Unit(2))
            .unwrap();
        assert_eq!(est.kind, ReadingKind::Estimated);
        assert!(est.station.is_none());
        // Between the gauges (320 and 340) and with a positive sigma.
        let v = est.value.unwrap();
        assert!((320.0..=340.0).contains(&v));
        assert!(est.sigma > 0.2 * v * 0.9);
        // Specific discharge scaling: unit 2 drains 30 km2, unit 3 drains 50 km2 and has 4.5.
        let q = o.value(Measurand::Discharge, Location::Unit(2)).unwrap();
        assert!((q.value.unwrap() - 4.5 * 30.0 / 50.0).abs() < 1e-9);
        assert_eq!(q.kind, ReadingKind::Estimated);
        // No lake gauge, no estimate of storage.
        assert!(
            o.value(Measurand::WaterbodyStorage, Location::Unit(2))
                .is_none()
        );
    }

    #[test]
    fn no_stations_gives_a_qualitative_statement_only() {
        let mut tr = truth();
        let mut n = Network::new(StationTypes::default_table());
        let mut cfg = ObserveConfig::new(1, 0);
        cfg.expert_error = 0.0;
        let o = n.observe(&tr, &cfg);
        assert!(o.readings.is_empty());
        assert_eq!(o.qualitative, Some(Qualitative::ProbablyEnough));
        tr.demand_m3 = 100.0;
        tr.shortage_m3 = 40.0;
        assert_eq!(
            n.observe(&tr, &cfg).qualitative,
            Some(Qualitative::ProbablyShort)
        );
    }
}
