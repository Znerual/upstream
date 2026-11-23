//! The season loop: the distributed basin model stepped through the forcing series one
//! meteorological season at a time.
//!
//! All hydrology lives in `upstream-sim` ([`upstream_sim::basin::Basin`] with river
//! routing and the aquifer); this module splits the series into seasons, spins the model
//! up before the first turn and totals the fluxes of each season.
//!
//! # Spin-up
//!
//! The forcing starts on 1961-01-01 but the model has to begin with plausible stores
//! (soil, snow, groundwater, rivers). Starting from a guess and playing the first season
//! gives a large transient: the aquifer begins empty above its drain level, so the first
//! baseflow is too low or, in the elevation-band model, the first season overshoot. The
//! game therefore runs the model silently over one *cycle* of the first forcing years
//! (the `warmup_years` calendar years from the first forcing day) and repeats the cycle
//! until the active storage at the end of two consecutive cycles differs by less than
//! [`SPINUP_TOLERANCE`] (relative), at most [`MAX_SPINUP_CYCLES`] cycles. Then the model
//! runs once more from the end of the cycle to the first season start, and the calendar
//! stands at that date: the first turn starts from a state consistent with the climate of
//! the forcing years. The method is the standard repeated-forcing spin-up of land surface
//! and hydrological models (equilibrium of the storage terms under cyclic forcing).
//!
//! Active storage is [`Basin::storage_mm`] minus the water that sits below the drain level
//! of every aquifer cell, which is part of the constant initial state and would otherwise
//! hide changes of a few millimetres in a total of several hundred.

use upstream_sim::{
    basin::{Basin, build_aquifer},
    land::State,
};

use crate::{
    calendar::{Date, Season},
    package::Package,
};

/// Default latitude of the Ybbs catchment, degrees north.
pub const YBBS_LATITUDE_DEG: f64 = 47.85;

/// Calendar years of forcing in one spin-up cycle, and the number of silent years before
/// the first turn.
pub const DEFAULT_WARMUP_YEARS: i32 = 2;

/// Relative change of the active storage between two cycles below which the spin-up stops.
pub const SPINUP_TOLERANCE: f64 = 0.01;

/// Upper limit of spin-up cycles.
pub const MAX_SPINUP_CYCLES: usize = 40;

/// Outcome of the spin-up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinupReport {
    /// Cycles run.
    pub cycles: usize,
    /// Whether the tolerance was reached before the cycle cap.
    pub converged: bool,
    /// Relative change of the active storage over the last cycle.
    pub last_change: f64,
    /// Active storage at the end of the last cycle, mm.
    pub storage_mm: f64,
}

/// Totals and daily series of one simulated season. Water depths are basin means in mm.
#[derive(Clone, Debug)]
pub struct SeasonReport {
    pub season: Season,
    /// Label year, see [`Date::season_year`].
    pub year: i32,
    pub start: Date,
    /// Last simulated day (inclusive).
    pub end: Date,
    pub days: usize,
    /// Precipitation after correction (what enters the model), mm.
    pub precipitation_mm: f64,
    /// Actual evapotranspiration, mm.
    pub evapotranspiration_mm: f64,
    /// Runoff generated in the unit catchments (land and aquifer drain), before routing, mm.
    pub generated_runoff_mm: f64,
    /// Simulated discharge at the outlet expressed as depth over the basin, mm.
    pub discharge_mm: f64,
    /// Observed discharge as depth over the basin, mm; sum over the days with observations.
    pub observed_mm: f64,
    /// Number of days with an observation.
    pub observed_days: usize,
    /// Water stored in land, rivers and aquifer at the start and end of the season, mm.
    pub storage_start_mm: f64,
    pub storage_end_mm: f64,
    /// Daily simulated discharge at the outlet, m3/s.
    pub daily_discharge_m3s: Vec<f64>,
    /// Daily observed discharge at the outlet, m3/s; NaN where missing.
    pub daily_observed_m3s: Vec<f64>,
    /// Season mean outflow of every unit's reach, m3/s.
    pub unit_outflow_m3s: Vec<f64>,
}

impl SeasonReport {
    /// Observed discharge scaled to the full season when some days are missing, mm; NaN
    /// if no day is observed.
    pub fn observed_complete_mm(&self) -> f64 {
        if self.observed_days == 0 {
            f64::NAN
        } else {
            self.observed_mm * self.days as f64 / self.observed_days as f64
        }
    }

    /// Water balance residual of the season, mm: storage change minus
    /// (precipitation - evapotranspiration - discharge). Zero up to rounding.
    pub fn balance_error_mm(&self) -> f64 {
        self.storage_end_mm
            - self.storage_start_mm
            - (self.precipitation_mm - self.evapotranspiration_mm - self.discharge_mm)
    }

    /// Mean simulated discharge at the outlet, m3/s.
    pub fn mean_discharge_m3s(&self) -> f64 {
        self.daily_discharge_m3s.iter().sum::<f64>() / self.days.max(1) as f64
    }

    /// Mean observed discharge over the observed days, m3/s; NaN if none.
    pub fn mean_observed_m3s(&self) -> f64 {
        let n = self.observed_days;
        if n == 0 {
            f64::NAN
        } else {
            self.daily_observed_m3s
                .iter()
                .filter(|v| !v.is_nan())
                .sum::<f64>()
                / n as f64
        }
    }
}

/// The distributed basin run through the forcing series, one season per call.
pub struct Game {
    model: Basin,
    package: Package,
    cursor: usize,
    latitude_deg: f64,
    /// Water below the aquifer drain level in the initial state, mm over the basin.
    dead_storage_mm: f64,
    spinup: SpinupReport,
}

impl Game {
    /// Builds the model from the package and runs the spin-up described in the module
    /// documentation. The first turn starts on the first season start on or after
    /// January 1 of `first_forcing_year + warmup_years`.
    pub fn new(package: Package, latitude_deg: f64, warmup_years: i32) -> Result<Self, String> {
        Self::with_spinup(
            package,
            latitude_deg,
            warmup_years,
            SPINUP_TOLERANCE,
            MAX_SPINUP_CYCLES,
        )
    }

    /// Like [`Game::new`] with an explicit spin-up tolerance and cycle cap.
    pub fn with_spinup(
        package: Package,
        latitude_deg: f64,
        warmup_years: i32,
        tolerance: f64,
        max_cycles: usize,
    ) -> Result<Self, String> {
        let first = *package.dates.first().ok_or("no forcing days")?;
        let start = Date::new(first.year + warmup_years, 1, 1).season_start_on_or_after();
        let cycle_end = Date::new(first.year + warmup_years, 1, 1);
        let day_index = |date: Date| package.dates.iter().position(|&d| d == date);
        let (cycle_days, start_index) = match (day_index(cycle_end), day_index(start)) {
            (Some(c), Some(s)) if warmup_years >= 1 && c > 0 => (c, s),
            _ => return Err(format!("forcing ends before the game start {start}")),
        };
        if start_index >= package.dates.len() {
            return Err(format!("forcing ends before the game start {start}"));
        }

        let initial = State {
            soil: 0.5 * package.params.land.field_capacity,
            ..State::default()
        };
        let mut model = Basin::new(package.reaches.clone(), package.params.clone(), initial);
        let mut dead_storage_mm = 0.0;
        if let Some(aq) = &package.aquifer {
            let aquifer = build_aquifer(
                &package.reaches,
                &package.geometry,
                package.links.clone(),
                aq,
            );
            let area_m2 = package.area_km2() * 1e6;
            dead_storage_mm = aquifer
                .cells
                .iter()
                .map(|c| c.specific_yield * c.area_m2 * (c.drain_m - c.bottom_m).max(0.0))
                .sum::<f64>()
                / area_m2
                * 1000.0;
            model = model.with_aquifer(aquifer);
        }
        let mut game = Self {
            model,
            package,
            cursor: 0,
            latitude_deg,
            dead_storage_mm,
            spinup: SpinupReport {
                cycles: 0,
                converged: false,
                last_change: f64::NAN,
                storage_mm: 0.0,
            },
        };
        game.spin_up(cycle_days, start_index, tolerance, max_cycles);
        Ok(game)
    }

    /// Repeats the first `cycle_days` days until the active storage settles, then runs
    /// on to `start_index` and leaves the calendar there.
    fn spin_up(
        &mut self,
        cycle_days: usize,
        start_index: usize,
        tolerance: f64,
        max_cycles: usize,
    ) {
        let mut previous = self.active_storage_mm();
        let mut report = self.spinup;
        for cycle in 1..=max_cycles {
            for day in 0..cycle_days {
                self.step_day(day);
            }
            let now = self.active_storage_mm();
            report = SpinupReport {
                cycles: cycle,
                converged: false,
                last_change: (now - previous).abs() / now.abs().max(1.0),
                storage_mm: now,
            };
            previous = now;
            if report.last_change < tolerance {
                report.converged = true;
                break;
            }
        }
        for day in cycle_days..start_index {
            self.step_day(day);
        }
        self.cursor = start_index;
        self.spinup = report;
    }

    /// Storage that takes part in the dynamics, mm over the basin.
    fn active_storage_mm(&self) -> f64 {
        self.model.storage_mm() - self.dead_storage_mm
    }

    /// Result of the spin-up.
    pub fn spinup(&self) -> SpinupReport {
        self.spinup
    }

    /// The basin model with its unit states.
    pub fn basin(&self) -> &Basin {
        &self.model
    }

    /// The loaded package.
    pub fn package(&self) -> &Package {
        &self.package
    }

    /// Total water stored in land, rivers and aquifer, mm over the basin.
    pub fn storage_mm(&self) -> f64 {
        self.model.storage_mm()
    }

    /// Date of the next day to simulate (first day of the next turn).
    pub fn current_date(&self) -> Option<Date> {
        self.package.dates.get(self.cursor).copied()
    }

    /// Whether the forcing series is exhausted.
    pub fn is_finished(&self) -> bool {
        self.cursor >= self.package.dates.len()
    }

    /// Last date of the forcing series.
    pub fn last_date(&self) -> Date {
        *self.package.dates.last().expect("forcing is not empty")
    }

    /// Whether a complete season remains in the forcing series.
    pub fn has_full_season(&self) -> bool {
        match self.current_date() {
            Some(d) => d.next_season_start() <= self.last_date().next_day(),
            None => false,
        }
    }

    /// Steps the model one day with the forcing of day index `day`.
    fn step_day(&mut self, day: usize) -> upstream_sim::basin::BasinDay {
        let forcing = self.package.forcing(day, self.latitude_deg);
        self.model.step(&forcing)
    }

    /// Simulates the next meteorological season and returns its report, or `None` if
    /// the forcing series does not contain the whole season.
    pub fn advance_season(&mut self) -> Option<SeasonReport> {
        if !self.has_full_season() {
            return None;
        }
        let start = self.current_date()?;
        let end_exclusive = start.next_season_start();
        let units = self.package.units();
        let outlet = self.package.outlet;
        let to_mm = 86_400.0 / (self.package.area_km2() * 1000.0);
        let mut report = SeasonReport {
            season: start.season(),
            year: start.season_year(),
            start,
            end: start,
            days: 0,
            precipitation_mm: 0.0,
            evapotranspiration_mm: 0.0,
            generated_runoff_mm: 0.0,
            discharge_mm: 0.0,
            observed_mm: 0.0,
            observed_days: 0,
            storage_start_mm: self.model.storage_mm(),
            storage_end_mm: 0.0,
            daily_discharge_m3s: Vec::new(),
            daily_observed_m3s: Vec::new(),
            unit_outflow_m3s: vec![0.0; units],
        };
        while self.cursor < self.package.dates.len()
            && self.package.dates[self.cursor] < end_exclusive
        {
            let day = self.cursor;
            let d = self.step_day(day);
            self.cursor += 1;
            report.end = self.package.dates[day];
            report.days += 1;
            report.precipitation_mm += d.precipitation;
            report.evapotranspiration_mm += d.evapotranspiration;
            report.generated_runoff_mm += d.runoff;
            let q = d.outflow[outlet];
            report.discharge_mm += q * to_mm;
            report.daily_discharge_m3s.push(q);
            for (sum, out) in report.unit_outflow_m3s.iter_mut().zip(&d.outflow) {
                *sum += out;
            }
            let observed = self.package.observed_m3s[day];
            if observed.is_nan() {
                report.daily_observed_m3s.push(f64::NAN);
            } else {
                report.observed_mm += observed * to_mm;
                report.observed_days += 1;
                report.daily_observed_m3s.push(observed);
            }
        }
        for v in &mut report.unit_outflow_m3s {
            *v /= report.days as f64;
        }
        report.storage_end_mm = self.model.storage_mm();
        Some(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use upstream_sim::{
        basin::{AquiferParams, BasinParams, UnitGeometry},
        groundwater::Link,
        land::Params,
        river::Reach,
    };

    /// Synthetic package: `years` of contiguous days from 2000-01-01 on three units with
    /// seasonal temperature and a rain pattern; observed discharge is constant 1 m3/s
    /// except on the 15th of each month.
    fn package(years: i32, precipitation: f64, aquifer: bool) -> Package {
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
        let geometry = [(900.0, 700.0), (850.0, 650.0), (700.0, 600.0)]
            .into_iter()
            .map(|(m, o)| UnitGeometry {
                mean_elevation_m: m,
                outlet_elevation_m: o,
            })
            .collect();
        let links = vec![
            Link {
                a: 0,
                b: 2,
                width_m: 3000.0,
                distance_m: 4000.0,
            },
            Link {
                a: 1,
                b: 2,
                width_m: 2000.0,
                distance_m: 3500.0,
            },
        ];
        let (mut dates, mut p, mut tn, mut tx, mut obs) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut date = Date::new(2000, 1, 1);
        let end = Date::new(2000 + years, 1, 1);
        let mut k = 0usize;
        while date < end {
            let phase = f64::from(date.day_of_year()) / 365.0 * std::f64::consts::TAU;
            let t = 8.0 - 12.0 * phase.cos();
            for u in 0..3usize {
                // Rain on every third day, same long-term mean as `precipitation`.
                p.push(if (k + u).is_multiple_of(3) {
                    (3.0 * precipitation) as f32
                } else {
                    0.0
                });
                tn.push((t - 4.0 - u as f64) as f32);
                tx.push((t + 4.0 - u as f64) as f32);
            }
            obs.push(if date.day == 15 { f64::NAN } else { 1.0 });
            dates.push(date);
            date = date.next_day();
            k += 1;
        }
        Package {
            reaches,
            geometry,
            links,
            outlet: 2,
            params: BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            aquifer: aquifer.then_some(AquiferParams {
                conductivity_ms: 1e-4,
                specific_yield: 0.05,
                thickness_m: 50.0,
                drain_time_days: 60.0,
            }),
            dates,
            precipitation: p,
            t_min: tn,
            t_max: tx,
            observed_m3s: obs,
        }
    }

    fn game(years: i32, precipitation: f64, aquifer: bool) -> Game {
        Game::new(package(years, precipitation, aquifer), YBBS_LATITUDE_DEG, 2).unwrap()
    }

    #[test]
    fn first_turn_starts_at_a_season_start_after_warmup() {
        let g = game(6, 3.0, true);
        assert_eq!(g.current_date(), Some(Date::new(2002, 3, 1)));
    }

    #[test]
    fn seasons_tile_the_series_without_gap_or_overlap() {
        let mut g = game(6, 3.0, true);
        let mut expected_start = g.current_date().unwrap();
        let mut seasons = Vec::new();
        while let Some(r) = g.advance_season() {
            assert_eq!(r.start, expected_start);
            assert_eq!(r.end.next_day(), r.start.next_season_start());
            assert_eq!(r.daily_discharge_m3s.len(), r.days);
            assert_eq!(r.daily_observed_m3s.len(), r.days);
            expected_start = r.start.next_season_start();
            seasons.push((r.season, r.year));
        }
        // 2002-03 to 2005-12 holds 15 full seasons; the last winter is incomplete.
        assert_eq!(seasons.len(), 15);
        assert_eq!(seasons[0], (Season::Spring, 2002));
        assert_eq!(seasons[14].0, Season::Autumn);
        assert!(g.advance_season().is_none());
    }

    #[test]
    fn observed_discharge_is_counted_and_scaled() {
        let mut g = game(6, 3.0, true);
        let spring = g.advance_season().unwrap();
        assert_eq!(spring.days, 92);
        assert_eq!(spring.observed_days, 92 - 3);
        let to_mm = 86_400.0 / (25.0 * 1000.0);
        assert!((spring.observed_complete_mm() - 92.0 * to_mm).abs() < 1e-9);
        assert!((spring.mean_observed_m3s() - 1.0).abs() < 1e-12);
        assert_eq!(
            spring
                .daily_observed_m3s
                .iter()
                .filter(|v| v.is_nan())
                .count(),
            3
        );
    }

    #[test]
    fn water_balance_closes_every_season_and_over_all_turns() {
        for aquifer in [true, false] {
            let mut g = game(6, 4.0, aquifer);
            let start = g.storage_mm();
            let (mut input, mut output) = (0.0, 0.0);
            while let Some(r) = g.advance_season() {
                assert!(
                    r.balance_error_mm().abs() < 1e-6,
                    "season balance error {} mm (aquifer {aquifer})",
                    r.balance_error_mm()
                );
                input += r.precipitation_mm;
                output += r.evapotranspiration_mm + r.discharge_mm;
            }
            let error = start + input - output - g.storage_mm();
            assert!(
                error.abs() < 1e-6,
                "balance error {error} (aquifer {aquifer})"
            );
            assert!(input > 0.0 && output > 0.0);
        }
    }

    #[test]
    fn spinup_converges_and_leaves_a_stationary_state() {
        let g = game(6, 3.0, true);
        let s = g.spinup();
        assert!(s.converged, "no convergence: {s:?}");
        assert!(s.last_change < SPINUP_TOLERANCE);
        assert!(s.cycles >= 2 && s.cycles <= MAX_SPINUP_CYCLES);
        assert!(s.storage_mm.is_finite());

        // Running the spin-up to a far tighter tolerance leaves the game start state
        // close to the default one: the remaining drift of a slowly converging store is a
        // few times the change over the last cycle.
        let tight =
            Game::with_spinup(package(6, 3.0, true), YBBS_LATITUDE_DEG, 2, 1e-12, 60).unwrap();
        let (a, b) = (g.active_storage_mm(), tight.active_storage_mm());
        assert!(
            (a - b).abs() / b.abs().max(1.0) < 5.0 * SPINUP_TOLERANCE,
            "default {a} mm, tight {b} mm"
        );
    }

    #[test]
    fn spinup_removes_the_transient_of_a_cold_start() {
        // Same forcing; compare the first season against a model that starts the game
        // straight away from the initial guess.
        let spun = game(6, 3.0, true).advance_season().unwrap();
        let mut cold = {
            let p = package(6, 3.0, true);
            let mut g = Game::new(p, YBBS_LATITUDE_DEG, 2).unwrap();
            // Reset to the initial guess and jump to the game start without spin-up.
            let initial = State {
                soil: 0.5 * g.package.params.land.field_capacity,
                ..State::default()
            };
            let aq = g.package.aquifer.clone().unwrap();
            g.model = Basin::new(g.package.reaches.clone(), g.package.params.clone(), initial)
                .with_aquifer(build_aquifer(
                    &g.package.reaches,
                    &g.package.geometry,
                    g.package.links.clone(),
                    &aq,
                ));
            g
        };
        let cold = cold.advance_season().unwrap();
        // The cold aquifer starts empty above its drain: it fills first, so the cold
        // start discharges less water than the spun-up state in the first season.
        assert!(
            cold.discharge_mm < spun.discharge_mm,
            "cold {} spun {}",
            cold.discharge_mm,
            spun.discharge_mm
        );
    }

    #[test]
    fn season_splitting_equals_one_continuous_run() {
        let mut g = game(6, 3.0, true);
        let mut reference = game(6, 3.0, true);
        let first_day = reference.cursor;
        let (mut split_q, mut split_et) = (0.0, 0.0);
        let mut days = 0;
        while let Some(r) = g.advance_season() {
            split_q += r.discharge_mm;
            split_et += r.evapotranspiration_mm;
            days += r.days;
        }
        let to_mm = 86_400.0 / (25.0 * 1000.0);
        let (mut q, mut et) = (0.0, 0.0);
        for day in first_day..first_day + days {
            let d = reference.step_day(day);
            q += d.outflow[2] * to_mm;
            et += d.evapotranspiration;
        }
        assert!((split_q - q).abs() < 1e-9 && (split_et - et).abs() < 1e-9);
        assert!((g.storage_mm() - reference.storage_mm()).abs() < 1e-9);
    }

    #[test]
    fn unit_outflows_are_season_means_and_the_outlet_matches_the_series() {
        let mut g = game(6, 3.0, true);
        let r = g.advance_season().unwrap();
        assert_eq!(r.unit_outflow_m3s.len(), 3);
        assert!((r.unit_outflow_m3s[2] - r.mean_discharge_m3s()).abs() < 1e-9);
        assert!(r.unit_outflow_m3s[2] >= r.unit_outflow_m3s[0]);
    }

    #[test]
    fn rejects_short_series() {
        assert!(Game::new(package(2, 3.0, true), YBBS_LATITUDE_DEG, 2).is_err());
    }

    /// Needs the exported package (`cargo run --release -p upstream-godot --bin
    /// export_package`); run with `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the exported game package"]
    fn real_package_spinup_and_first_seasons() {
        let dir = std::env::var("UPSTREAM_DATA")
            .unwrap_or_else(|_| format!("{}/../../data/export/ybbs", env!("CARGO_MANIFEST_DIR")));
        let package = Package::load(std::path::Path::new(&dir)).unwrap();
        let mut g = Game::new(package, YBBS_LATITUDE_DEG, DEFAULT_WARMUP_YEARS).unwrap();
        let s = g.spinup();
        println!("spin-up: {s:?}, start {:?}", g.current_date());
        assert!(s.converged);
        let area = g.package().area_km2();
        let snow: f64 = g
            .basin()
            .columns
            .iter()
            .zip(&g.package().reaches)
            .map(|(c, r)| c.snow * r.area_km2 / area)
            .sum();
        let soil: f64 = g
            .basin()
            .columns
            .iter()
            .zip(&g.package().reaches)
            .map(|(c, r)| c.soil * r.area_km2 / area)
            .sum();
        println!("at game start: snow {snow:.0} mm, soil {soil:.0} mm");
        for _ in 0..8 {
            let r = g.advance_season().unwrap();
            println!(
                "{:?} {}: P {:.0} ET {:.0} Q sim {:.0} obs {:.0} mm, mean {:.1} / {:.1} m3/s, storage {:.0} -> {:.0}, balance {:.1e}",
                r.season,
                r.year,
                r.precipitation_mm,
                r.evapotranspiration_mm,
                r.discharge_mm,
                r.observed_complete_mm(),
                r.mean_discharge_m3s(),
                r.mean_observed_m3s(),
                r.storage_start_mm,
                r.storage_end_mm,
                r.balance_error_mm()
            );
            assert!(r.balance_error_mm().abs() < 1e-6);
        }
    }
}
