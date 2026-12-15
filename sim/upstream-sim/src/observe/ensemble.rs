//! Preview ensembles: N copies of a cloned [`Basin`] run forward for one to several seasons
//! with perturbed weather, parameters and initial state, reported as percentile bands.
//!
//! Perturbations (all from [`super::stream`], so a seed gives the same ensemble):
//!
//! - Weather: each season of each member takes the daily forcing of a randomly chosen
//!   historical year (`WeatherSpread::resample`, the classical ensemble streamflow
//!   prediction approach of resampling past weather, Day 1985) or of one base year, then
//!   multiplies precipitation by a log-normal factor with mean 1 and adds a temperature offset.
//! - Parameters: the land parameters `field_capacity`, `beta`, `k1`, `k2` and
//!   `degree_day_factor` are multiplied by log-normal factors (`param_rel_sigma`).
//! - Initial state: the soil, response-zone, karst and aquifer stores are scaled by a common
//!   log-normal factor (`state_rel_sigma`); the aquifer head is shifted by a normal
//!   variable (`head_sigma_m`). The player does not know the true state; hand a basin that
//!   reflects the player's estimate if the true state should not be the centre.
//!
//! The spread of the members is the model spread. [`Band::scaled`] then narrows or widens it
//! with the knowledge level (see [`super::briefing`]).
//!
//! Day, Gerald R. (1985): Extended streamflow forecasting using NWSRFS. Journal of Water
//! Resources Planning and Management 111(2), 157-170.

use super::truth::{SeasonRecorder, SeasonTruth};
use super::{Quantity, stream};
use crate::basin::Basin;
use crate::calibrate::Rng;
use crate::land::Forcing;
use crate::land_batch::{LandEngine, Lockstep};

/// One quantity the ensemble reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Mean discharge at the outlet of a reach over the season, m3/s.
    Discharge(usize),
    /// Highest daily discharge at the outlet of a reach during the season, m3/s.
    PeakDischarge(usize),
    /// Lowest daily discharge at the outlet of a reach during the season, m3/s.
    LowDischarge(usize),
    /// Storage of the lake or reservoir at a reach at the end of the season, m3.
    WaterbodyStorage(usize),
    /// Water-table head in an aquifer cell at the end of the season, m.
    GroundwaterHead(usize),
    /// Demand not delivered during the season, m3.
    Shortage,
    /// Total basin storage at the end of the season, mm.
    BasinStorage,
}

impl Target {
    pub fn value(self, t: &SeasonTruth) -> Option<f64> {
        match self {
            Self::Discharge(r) => t.discharge_m3s.get(r).copied(),
            Self::PeakDischarge(r) => t.peak_discharge_m3s.get(r).copied(),
            Self::LowDischarge(r) => t.low_discharge_m3s.get(r).copied(),
            Self::WaterbodyStorage(r) => t.waterbody_storage_m3.get(r).copied().flatten(),
            Self::GroundwaterHead(c) => t.groundwater_head_m.get(c).copied(),
            Self::Shortage => Some(t.shortage_m3),
            Self::BasinStorage => Some(t.basin_storage_mm),
        }
    }

    /// Band quantity of the knowledge tree for this target.
    pub fn quantity(self) -> Quantity {
        match self {
            Self::Discharge(_) | Self::PeakDischarge(_) | Self::LowDischarge(_) => Quantity::Flow,
            Self::WaterbodyStorage(_) | Self::BasinStorage => Quantity::Storage,
            Self::GroundwaterHead(_) => Quantity::Groundwater,
            Self::Shortage => Quantity::Shortage,
        }
    }
}

/// Percentiles 5, 25, 50, 75 and 95 of a set of members.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Band {
    pub p05: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
}

impl Band {
    /// Percentiles by linear interpolation between order statistics (type 7).
    pub fn from_samples(samples: &[f64]) -> Self {
        let mut s = samples.to_vec();
        s.sort_by(f64::total_cmp);
        let q = |p: f64| -> f64 {
            if s.is_empty() {
                return f64::NAN;
            }
            let x = p * (s.len() - 1) as f64;
            let (i, f) = (x.floor() as usize, x.fract());
            if i + 1 < s.len() {
                s[i] * (1.0 - f) + s[i + 1] * f
            } else {
                s[i]
            }
        };
        Self {
            p05: q(0.05),
            p25: q(0.25),
            p50: q(0.5),
            p75: q(0.75),
            p95: q(0.95),
        }
    }

    /// Width of the 5 to 95 percent band.
    pub fn width90(&self) -> f64 {
        self.p95 - self.p05
    }

    /// The band with its distances from the median multiplied by `factor` (asymmetry is
    /// kept). The median stays.
    pub fn scaled(&self, factor: f64) -> Self {
        let f = |x: f64| self.p50 + (x - self.p50) * factor;
        Self {
            p05: f(self.p05),
            p25: f(self.p25),
            p50: self.p50,
            p75: f(self.p75),
            p95: f(self.p95),
        }
    }

    pub fn is_ordered(&self) -> bool {
        self.p05 <= self.p25 && self.p25 <= self.p50 && self.p50 <= self.p75 && self.p75 <= self.p95
    }
}

/// How the weather of the members is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherSpread {
    /// Draw a historical year for every season of every member; otherwise use `base_year`.
    pub resample: bool,
    /// Index of the year used without resampling.
    pub base_year: usize,
    /// Sigma of the log of the precipitation factor per season (0 = none).
    pub precip_log_sigma: f64,
    /// Sigma of the temperature offset per season, degrees C (0 = none).
    pub temp_sigma_c: f64,
}

impl Default for WeatherSpread {
    fn default() -> Self {
        Self {
            resample: true,
            base_year: 0,
            precip_log_sigma: 0.0,
            temp_sigma_c: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnsembleConfig {
    pub members: usize,
    /// Seasons to run forward.
    pub seasons: usize,
    /// Days per season.
    pub season_days: usize,
    pub seed: u64,
    pub weather: WeatherSpread,
    /// Relative sigma (log scale) of the land parameters.
    pub param_rel_sigma: f64,
    /// Relative sigma (log scale) of the initial stores.
    pub state_rel_sigma: f64,
    /// Sigma of the initial aquifer head shift, m.
    pub head_sigma_m: f64,
    /// Worker threads; 0 uses the available parallelism.
    pub threads: usize,
}

impl EnsembleConfig {
    pub fn new(members: usize, seasons: usize, season_days: usize, seed: u64) -> Self {
        Self {
            members,
            seasons,
            season_days,
            seed,
            weather: WeatherSpread::default(),
            param_rel_sigma: 0.1,
            state_rel_sigma: 0.1,
            head_sigma_m: 1.0,
            threads: 0,
        }
    }
}

/// Daily weather of the years the members draw from. A stored history is one
/// (`Vec<year><day><unit>`); a source that forms a day when it is first read
/// (a game that warms past weather to the climate of its year) saves the days nobody draws.
pub trait Weather: Sync {
    fn years(&self) -> usize;
    /// Days of year `year`.
    fn days(&self, year: usize) -> usize;
    /// Forcing of every unit on day `day` of year `year` (day 0 is day of year 1).
    fn day(&self, year: usize, day: usize) -> &[Forcing];
    /// Whether every day has one entry for each of `units` units.
    fn fits(&self, units: usize) -> bool;
}

impl Weather for Vec<Vec<Vec<Forcing>>> {
    fn years(&self) -> usize {
        self.len()
    }

    fn days(&self, year: usize) -> usize {
        self[year].len()
    }

    fn day(&self, year: usize, day: usize) -> &[Forcing] {
        &self[year][day]
    }

    fn fits(&self, units: usize) -> bool {
        self.iter().all(|y| y.iter().all(|d| d.len() == units))
    }
}

/// Result of an ensemble run.
#[derive(Clone, Debug, PartialEq)]
pub struct Ensemble {
    pub targets: Vec<Target>,
    /// `members[target][season][member]`.
    pub members: Vec<Vec<Vec<f64>>>,
    /// `bands[target][season]`: the model spread without knowledge scaling.
    pub bands: Vec<Vec<Band>>,
}

fn lognormal(rng: &mut Rng, sigma: f64) -> f64 {
    (sigma * rng.normal() - 0.5 * sigma * sigma).exp()
}

/// Applies the parameter and state perturbation of one member.
fn perturb(basin: &mut Basin, cfg: &EnsembleConfig, rng: &mut Rng) {
    let p = &mut basin.params.land;
    p.field_capacity *= lognormal(rng, cfg.param_rel_sigma);
    p.beta = (p.beta * lognormal(rng, cfg.param_rel_sigma)).max(0.1);
    p.k1 *= lognormal(rng, cfg.param_rel_sigma);
    p.k2 *= lognormal(rng, cfg.param_rel_sigma);
    p.degree_day_factor *= lognormal(rng, cfg.param_rel_sigma);
    let soil = lognormal(rng, cfg.state_rel_sigma);
    let zones = lognormal(rng, cfg.state_rel_sigma);
    for c in &mut basin.columns {
        c.soil *= soil;
        c.subsoil *= soil;
        c.upper *= zones;
        c.lower *= zones;
    }
    if let Some(k) = &mut basin.karst {
        for s in &mut k.states {
            s.conduit *= zones;
            s.matrix *= zones;
        }
    }
    let shift = cfg.head_sigma_m * rng.normal();
    if let Some(a) = &mut basin.aquifer {
        for (h, c) in a.head.iter_mut().zip(&a.cells) {
            *h = (*h + shift).clamp(c.bottom_m, c.top_m);
        }
    }
}

/// Weather year, precipitation factor and temperature offset of a member's next season.
fn draw_season(history: &dyn Weather, cfg: &EnsembleConfig, rng: &mut Rng) -> (usize, f64, f64) {
    let year = if cfg.weather.resample {
        (rng.next_u64() % history.years() as u64) as usize
    } else {
        cfg.weather.base_year
    };
    let f_precip = if cfg.weather.precip_log_sigma > 0.0 {
        lognormal(rng, cfg.weather.precip_log_sigma)
    } else {
        1.0
    };
    (year, f_precip, cfg.weather.temp_sigma_c * rng.normal())
}

fn run_member(
    basin: &Basin,
    history: &dyn Weather,
    targets: &[Target],
    cfg: &EnsembleConfig,
    member: usize,
) -> Vec<Vec<f64>> {
    let mut rng = stream(cfg.seed, &[0xE115, member as u64]);
    let mut b = basin.clone();
    // The CPU ensemble steps every member on the CPU.
    b.land_engine = None;
    b.only_totals();
    perturb(&mut b, cfg, &mut rng);
    let units = b.columns.len();
    let mut out = Vec::with_capacity(cfg.seasons);
    let mut day_index = (b.day_of_year as usize).saturating_sub(1);
    for _ in 0..cfg.seasons {
        let (year, f_precip, dt) = draw_season(history, cfg, &mut rng);
        let year_days = history.days(year);
        let mut rec = SeasonRecorder::new(units);
        let mut forcing: Vec<Forcing> = Vec::with_capacity(units);
        for _ in 0..cfg.season_days {
            let src = history.day(year, day_index % year_days);
            forcing.clear();
            forcing.extend(src.iter().map(|s| Forcing {
                precipitation: s.precipitation * f_precip,
                temperature: s.temperature + dt,
                pet: s.pet,
            }));
            let d = b.step(&forcing);
            rec.record(&forcing, &d);
            day_index += 1;
        }
        let truth = rec.finish(&b);
        out.push(
            targets
                .iter()
                .map(|t| t.value(&truth).unwrap_or(f64::NAN))
                .collect(),
        );
    }
    out
}

/// Checks the configuration, the history and the targets against the basin.
fn validate(
    basin: &Basin,
    history: &dyn Weather,
    targets: &[Target],
    cfg: &EnsembleConfig,
) -> Result<(), String> {
    if cfg.members == 0 || cfg.seasons == 0 || cfg.season_days == 0 {
        return Err("members, seasons and season_days must be positive".into());
    }
    if history.years() == 0 || (0..history.years()).any(|y| history.days(y) == 0) {
        return Err("history needs at least one year with daily forcing".into());
    }
    let units = basin.columns.len();
    if !history.fits(units) {
        return Err("history forcing must have one entry per unit".into());
    }
    if !cfg.weather.resample && cfg.weather.base_year >= history.years() {
        return Err("base_year outside the history".into());
    }
    for t in targets {
        let ok = match *t {
            Target::Discharge(r) | Target::PeakDischarge(r) | Target::LowDischarge(r) => r < units,
            Target::WaterbodyStorage(r) => {
                basin.river.waterbodies.get(r).is_some_and(Option::is_some)
            }
            Target::GroundwaterHead(c) => basin.aquifer.as_ref().is_some_and(|a| c < a.head.len()),
            Target::Shortage | Target::BasinStorage => true,
        };
        if !ok {
            return Err(format!("target {t:?} does not exist in the basin"));
        }
    }
    Ok(())
}

/// One ensemble of a set that shares the weather and the configuration ([`run_set`]).
#[derive(Clone, Copy, Debug)]
pub struct Case<'a> {
    /// The state at the start of the forecast.
    pub basin: &'a Basin,
    pub targets: &'a [Target],
}

/// Runs the ensemble. `history` is the daily forcing of past years; `basin` is the state at the
/// start of the forecast.
pub fn run(
    basin: &Basin,
    history: &dyn Weather,
    targets: &[Target],
    cfg: &EnsembleConfig,
) -> Result<Ensemble, String> {
    let mut set = run_set(&[Case { basin, targets }], history, cfg)?;
    Ok(set.pop().expect("one case"))
}

/// Runs several ensembles with the same members (a preview with and without an action): the result
/// of every case is the one of [`run`]. The members of all cases wait in one queue and every thread
/// takes the next one, so cores of different speed and a member count that is no multiple of the
/// threads leave no thread idle until the last members run.
pub fn run_set(
    cases: &[Case],
    history: &dyn Weather,
    cfg: &EnsembleConfig,
) -> Result<Vec<Ensemble>, String> {
    for c in cases {
        validate(c.basin, history, c.targets, cfg)?;
    }
    let jobs = cases.len() * cfg.members;
    let threads = if cfg.threads == 0 {
        std::thread::available_parallelism().map_or(1, usize::from)
    } else {
        cfg.threads
    }
    .min(jobs);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut results: Vec<Vec<Vec<Vec<f64>>>> = vec![vec![Vec::new(); cfg.members]; cases.len()];
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let job = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if job >= jobs {
                            return done;
                        }
                        let (c, m) = (job / cfg.members, job % cfg.members);
                        let case = &cases[c];
                        done.push((c, m, run_member(case.basin, history, case.targets, cfg, m)));
                    }
                })
            })
            .collect();
        for h in handles {
            for (c, m, r) in h.join().expect("ensemble worker panicked") {
                results[c][m] = r;
            }
        }
    });
    Ok(cases
        .iter()
        .zip(&results)
        .map(|(c, r)| collect(c.targets, cfg, r))
        .collect())
}

/// Runs the ensemble with the land phase of all members in one batch on `engine` (the GPU): every
/// day the members' land columns step together on the engine, then every member runs the rest of
/// its day (karst, glaciers, water use, aquifer, routing) on the CPU, `cfg.threads` members at a
/// time ([`crate::land_batch::Lockstep`]). The members draw their perturbations and weather as in
/// [`run`]; the land state stays on the engine for the whole run. With `engine_hours` the hourly
/// rain of the nested units is drawn on the engine as well (when it can).
///
/// The result agrees with [`run`] within the precision of the engine (f32 on the GPU).
pub fn run_batched(
    basin: &Basin,
    history: &dyn Weather,
    targets: &[Target],
    cfg: &EnsembleConfig,
    engine: &dyn LandEngine,
    engine_hours: bool,
) -> Result<Ensemble, String> {
    validate(basin, history, targets, cfg)?;
    let units = basin.columns.len();
    // Copies and perturbations of the members, on the threads (each member has its own stream).
    let (members, mut rngs): (Vec<Basin>, Vec<Rng>) = {
        use rayon::prelude::*;
        (0..cfg.members)
            .into_par_iter()
            .map(|m| {
                let mut rng = stream(cfg.seed, &[0xE115, m as u64]);
                let mut b = basin.clone();
                b.land_engine = None;
                perturb(&mut b, cfg, &mut rng);
                (b, rng)
            })
            .unzip()
    };
    let first_day = (basin.day_of_year as usize).saturating_sub(1);
    // Year, precipitation factor and temperature offset of every member's seasons.
    let draws: Vec<Vec<(usize, f64, f64)>> = rngs
        .iter_mut()
        .map(|rng| {
            (0..cfg.seasons)
                .map(|_| draw_season(history, cfg, rng))
                .collect()
        })
        .collect();
    let mut lock = Lockstep::new(members, engine, engine_hours, cfg.threads)?;
    // The season being recorded and the values of the seasons done, of every member.
    type Record = (SeasonRecorder, usize, Vec<Vec<f64>>);
    let records: Vec<std::sync::Mutex<Record>> = (0..cfg.members)
        .map(|_| std::sync::Mutex::new((SeasonRecorder::new(units), 0, Vec::new())))
        .collect();
    let forcing = |m: usize, d: usize| -> Vec<Forcing> {
        let (year, f_precip, dt) = draws[m][d / cfg.season_days];
        history
            .day(year, (first_day + d) % history.days(year))
            .iter()
            .map(|s| Forcing {
                precipitation: s.precipitation * f_precip,
                temperature: s.temperature + dt,
                pet: s.pet,
            })
            .collect()
    };
    lock.run_days(
        cfg.seasons * cfg.season_days,
        cfg.season_days,
        &forcing,
        &|m, b, f, d| {
            let mut record = records[m].lock().expect("recorder");
            let (recorder, days, seasons) = &mut *record;
            recorder.record(f, &d);
            *days += 1;
            if *days == cfg.season_days {
                let truth = std::mem::replace(recorder, SeasonRecorder::new(units)).finish(b);
                *days = 0;
                seasons.push(
                    targets
                        .iter()
                        .map(|t| t.value(&truth).unwrap_or(f64::NAN))
                        .collect(),
                );
            }
        },
    )?;
    let out: Vec<Vec<Vec<f64>>> = records
        .into_iter()
        .map(|r| r.into_inner().expect("recorder").2)
        .collect();
    Ok(collect(targets, cfg, &out))
}

/// Bands of the targets from the results of every member (`results[member][season][target]`).
fn collect(targets: &[Target], cfg: &EnsembleConfig, results: &[Vec<Vec<f64>>]) -> Ensemble {
    let mut members = vec![vec![Vec::with_capacity(cfg.members); cfg.seasons]; targets.len()];
    for r in results {
        for (season, values) in r.iter().enumerate() {
            for (t, v) in values.iter().enumerate() {
                members[t][season].push(*v);
            }
        }
    }
    let bands = members
        .iter()
        .map(|per_season| per_season.iter().map(|m| Band::from_samples(m)).collect())
        .collect();
    Ensemble {
        targets: targets.to_vec(),
        members,
        bands,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::basin::BasinParams;
    use crate::land::{Params, State};
    use crate::river::Reach;

    /// A tree of `n` units draining to the last one.
    pub(crate) fn tree_basin(n: usize) -> Basin {
        let reaches = (0..n)
            .map(|i| Reach {
                downstream: (i + 1 < n).then(|| (i + 1 + usize::from(i % 3 == 0)).min(n - 1)),
                area_km2: 4.0 + (i % 5) as f64,
                length_km: 3.0,
            })
            .collect();
        let mut b = Basin::new(
            reaches,
            BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            State {
                soil: 80.0,
                lower: 40.0,
                ..State::default()
            },
        );
        b.day_of_year = 1;
        b
    }

    /// Synthetic years of daily forcing with wet and dry years.
    pub(crate) fn history(units: usize, years: usize) -> Vec<Vec<Vec<Forcing>>> {
        (0..years)
            .map(|y| {
                let wet = 0.6 + 0.8 * (y as f64 / years.max(2) as f64);
                (0..365)
                    .map(|d| {
                        let t = 8.0 - 12.0 * (d as f64 / 365.0 * std::f64::consts::TAU).cos();
                        (0..units)
                            .map(|u| Forcing {
                                precipitation: if (d + u + y * 3) % 3 == 0 {
                                    6.0 * wet
                                } else {
                                    0.0
                                },
                                temperature: t - u as f64 * 0.1,
                                pet: (1.5 + t / 10.0).max(0.2),
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect()
    }

    fn cfg(members: usize, seasons: usize, seed: u64) -> EnsembleConfig {
        EnsembleConfig::new(members, seasons, 91, seed)
    }

    #[test]
    fn a_set_of_ensembles_equals_every_ensemble_on_its_own() {
        let dry = tree_basin(6);
        let mut wet = dry.clone();
        for c in &mut wet.columns {
            c.soil += 30.0;
        }
        let h = history(6, 8);
        let (a, b) = (
            [Target::Discharge(5)],
            [Target::BasinStorage, Target::PeakDischarge(2)],
        );
        let cases = [
            Case {
                basin: &dry,
                targets: &a,
            },
            Case {
                basin: &wet,
                targets: &b,
            },
        ];
        let mut c = cfg(5, 2, 3);
        for threads in [1, 3, 64] {
            c.threads = threads;
            let set = run_set(&cases, &h, &c).unwrap();
            assert_eq!(set.len(), 2);
            for (case, e) in cases.iter().zip(&set) {
                assert_eq!(*e, run(case.basin, &h, case.targets, &c).unwrap());
            }
        }
    }

    #[test]
    fn percentiles_are_ordered_and_interpolated() {
        let b = Band::from_samples(&[5.0, 1.0, 3.0, 2.0, 4.0]);
        assert!((b.p05 - 1.2).abs() < 1e-12 && b.p50 == 3.0 && (b.p95 - 4.8).abs() < 1e-12);
        assert!(b.is_ordered());
        let basin = tree_basin(6);
        let h = history(6, 8);
        let e = run(
            &basin,
            &h,
            &[Target::Discharge(5), Target::BasinStorage, Target::Shortage],
            &cfg(24, 2, 1),
        )
        .unwrap();
        for per_target in &e.bands {
            assert_eq!(per_target.len(), 2);
            assert!(per_target.iter().all(Band::is_ordered));
        }
        assert!(e.bands[0][0].width90() > 0.0, "weather spread must show");
    }

    #[test]
    fn ensemble_is_deterministic_for_a_seed_independent_of_threads() {
        let basin = tree_basin(6);
        let h = history(6, 6);
        let t = [Target::Discharge(5)];
        let mut c1 = cfg(12, 1, 9);
        c1.threads = 1;
        let mut c4 = c1.clone();
        c4.threads = 4;
        let a = run(&basin, &h, &t, &c1).unwrap();
        let b = run(&basin, &h, &t, &c4).unwrap();
        let c = run(&basin, &h, &t, &cfg(12, 1, 10)).unwrap();
        assert_eq!(a, b);
        assert_ne!(a.members, c.members);
    }

    #[test]
    fn without_perturbation_all_members_agree() {
        let basin = tree_basin(4);
        let h = history(4, 3);
        let mut c = cfg(5, 1, 1);
        c.weather.resample = false;
        c.param_rel_sigma = 0.0;
        c.state_rel_sigma = 0.0;
        c.head_sigma_m = 0.0;
        let e = run(&basin, &h, &[Target::Discharge(3)], &c).unwrap();
        assert_eq!(e.bands[0][0].width90(), 0.0);
        // And equals a plain run of the same forcing.
        let mut b = basin.clone();
        let mut rec = SeasonRecorder::new(4);
        for f in h[0].iter().take(91) {
            let day = b.step(f);
            rec.record(f, &day);
        }
        let truth = rec.finish(&b);
        assert!((e.bands[0][0].p50 - truth.discharge_m3s[3]).abs() < 1e-12);
    }

    #[test]
    fn spread_grows_with_perturbation_and_scaling_narrows_it() {
        let basin = tree_basin(6);
        let h = history(6, 6);
        let t = [Target::Discharge(5)];
        let mut small = cfg(40, 1, 3);
        small.weather.resample = false;
        small.param_rel_sigma = 0.0;
        small.state_rel_sigma = 0.0;
        small.weather.precip_log_sigma = 0.05;
        let mut large = small.clone();
        large.weather.precip_log_sigma = 0.4;
        let w_small = run(&basin, &h, &t, &small).unwrap().bands[0][0].width90();
        let w_large = run(&basin, &h, &t, &large).unwrap().bands[0][0].width90();
        assert!(w_large > 2.0 * w_small, "{w_small} {w_large}");
        let band = run(&basin, &h, &t, &large).unwrap().bands[0][0];
        let mut last = f64::MAX;
        for m in [1.0, 0.7, 0.4, 0.15] {
            let s = band.scaled(m);
            assert!(s.is_ordered() && s.width90() < last);
            assert_eq!(s.p50, band.p50);
            last = s.width90();
        }
    }

    #[test]
    fn invalid_targets_and_inputs_are_rejected() {
        let basin = tree_basin(4);
        let h = history(4, 2);
        assert!(run(&basin, &h, &[Target::GroundwaterHead(0)], &cfg(2, 1, 1)).is_err());
        assert!(run(&basin, &h, &[Target::WaterbodyStorage(1)], &cfg(2, 1, 1)).is_err());
        assert!(run(&basin, &h, &[Target::Discharge(9)], &cfg(2, 1, 1)).is_err());
        assert!(run(&basin, &Vec::new(), &[Target::Shortage], &cfg(2, 1, 1)).is_err());
        assert!(run(&basin, &h, &[Target::Shortage], &cfg(0, 1, 1)).is_err());
    }

    /// Timing of the game-sized case: 50 members x 1 season on 23 units. Run with
    /// `cargo test --release -p upstream-sim ensemble_speed -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ensemble_speed() {
        use crate::basin::{AquiferParams, Karst, UnitGeometry, build_aquifer};
        use crate::groundwater::Link;
        use crate::karst::KarstParams;
        let land_only = tree_basin(23);
        let reaches = land_only.river.reaches.clone();
        let geometry: Vec<UnitGeometry> = (0..23)
            .map(|i| UnitGeometry {
                mean_elevation_m: 900.0 - 20.0 * i as f64,
                outlet_elevation_m: 700.0 - 20.0 * i as f64,
            })
            .collect();
        let links: Vec<Link> = (0..22)
            .map(|i| Link {
                a: i,
                b: i + 1,
                width_m: 2000.0,
                distance_m: 3000.0,
            })
            .collect();
        let aquifer = build_aquifer(
            &reaches,
            &geometry,
            links,
            &AquiferParams {
                conductivity_ms: 1e-4,
                specific_yield: 0.05,
                thickness_m: 50.0,
                drain_time_days: 60.0,
            },
        );
        let full = tree_basin(23)
            .with_aquifer(aquifer)
            .with_karst(Karst::new(KarstParams::default(), vec![0.4; 23]));
        let h = history(23, 10);
        let t = [Target::Discharge(22), Target::BasinStorage];
        for (name, basin) in [("land only", &land_only), ("aquifer+karst", &full)] {
            for threads in [1usize, 0] {
                let mut c = cfg(50, 1, 1);
                c.threads = threads;
                let start = std::time::Instant::now();
                run(basin, &h, &t, &c).unwrap();
                println!(
                    "{name}: 50 members x 1 season x 23 units, threads={threads}: {:?}",
                    start.elapsed()
                );
            }
        }
    }
}
