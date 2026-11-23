//! The season loop: a catchment model stepped through the forcing series one
//! meteorological season at a time.
//!
//! All hydrology lives in `upstream-sim`; this module only splits the series into
//! seasons, derives PET and totals the fluxes of each season.

use std::collections::BTreeMap;

use upstream_sim::{
    catchment::Catchment,
    land::{Forcing, Params, State},
    pet,
};

use crate::{
    calendar::{Date, Season},
    input::{BandWeather, Day, Input, PetMethod},
};

/// Default latitude of the Ybbs catchment, degrees north.
pub const YBBS_LATITUDE_DEG: f64 = 47.85;

/// Silent warm-up before the first game turn, years.
pub const DEFAULT_WARMUP_YEARS: i32 = 2;

/// Totals and daily series of one simulated season. Water depths are catchment means in mm.
#[derive(Clone, Debug)]
pub struct SeasonReport {
    pub season: Season,
    /// Label year, see [`Date::season_year`].
    pub year: i32,
    pub start: Date,
    /// Last simulated day (inclusive).
    pub end: Date,
    pub days: usize,
    /// Area-weighted precipitation, mm.
    pub precipitation_mm: f64,
    /// Rain, mm.
    pub rain_mm: f64,
    /// Snowfall after snow correction, mm water equivalent.
    pub snowfall_mm: f64,
    /// Snowmelt, mm.
    pub melt_mm: f64,
    /// Actual evapotranspiration, mm.
    pub evapotranspiration_mm: f64,
    /// Simulated runoff, mm.
    pub runoff_mm: f64,
    /// Observed runoff, mm; sum over the days with observations.
    pub observed_runoff_mm: f64,
    /// Number of days with an observation.
    pub observed_days: usize,
    /// Daily simulated runoff, mm per day.
    pub daily_runoff_mm: Vec<f64>,
    /// Daily observed runoff, mm per day; NaN where missing.
    pub daily_observed_mm: Vec<f64>,
}

impl SeasonReport {
    /// Observed runoff scaled to the full season when some days are missing, mm; NaN if
    /// no day is observed.
    pub fn observed_runoff_complete_mm(&self) -> f64 {
        if self.observed_days == 0 {
            f64::NAN
        } else {
            self.observed_runoff_mm * self.days as f64 / self.observed_days as f64
        }
    }
}

/// A catchment run through the forcing series, one season per call.
pub struct Game {
    model: Catchment,
    days: Vec<Day>,
    observed: BTreeMap<Date, f64>,
    cursor: usize,
    latitude_deg: f64,
    pet_method: PetMethod,
}

impl Game {
    /// Builds the game from the loaded input and runs the silent warm-up.
    ///
    /// The first turn starts on the first season start on or after January 1 of
    /// `first_forcing_year + warmup_years`.
    pub fn new(input: Input, latitude_deg: f64, warmup_years: i32) -> Result<Self, String> {
        let first = input.days.first().ok_or("no forcing days")?.date;
        let params: Params = input.params;
        let initial = State {
            soil: 0.5 * params.field_capacity,
            ..State::default()
        };
        let total: f64 = input.bands.iter().map(|b| b.fraction).sum();
        if (total - 1.0).abs() >= 1e-3 {
            return Err(format!("band fractions sum to {total}, not 1"));
        }
        let mut game = Self {
            model: Catchment::new(input.bands, params, initial),
            days: input.days,
            observed: input.observed,
            cursor: 0,
            latitude_deg,
            pet_method: input.pet_method,
        };
        let start = Date::new(first.year + warmup_years, 1, 1).season_start_on_or_after();
        if start <= first {
            return Err("warm-up must end after the first forcing day".into());
        }
        while game.cursor < game.days.len() && game.days[game.cursor].date < start {
            game.step_day();
        }
        if game.is_finished() {
            return Err(format!("forcing ends before the game start {start}"));
        }
        Ok(game)
    }

    /// Method used for potential evapotranspiration.
    pub fn pet_method(&self) -> PetMethod {
        self.pet_method
    }

    /// The catchment model with its band states.
    pub fn catchment(&self) -> &Catchment {
        &self.model
    }

    /// Date of the next day to simulate (first day of the next turn).
    pub fn current_date(&self) -> Option<Date> {
        self.days.get(self.cursor).map(|d| d.date)
    }

    /// Whether the forcing series is exhausted.
    pub fn is_finished(&self) -> bool {
        self.cursor >= self.days.len()
    }

    /// Last date of the forcing series.
    pub fn last_date(&self) -> Date {
        self.days.last().expect("forcing is not empty").date
    }

    /// Whether a complete season remains in the forcing series.
    pub fn has_full_season(&self) -> bool {
        match self.current_date() {
            Some(d) => d.next_season_start() <= self.last_date().next_day(),
            None => false,
        }
    }

    /// Potential evapotranspiration of one band on day `doy`, mm per day.
    fn pet(&self, w: &BandWeather, elevation_m: f64, doy: u32) -> f64 {
        match (self.pet_method, w.pm) {
            (PetMethod::PenmanMonteith, Some(pm)) => pet::penman_monteith(
                &pet::DailyWeather {
                    t_min_c: w.t_min_c,
                    t_max_c: w.t_max_c,
                    vapour_pressure_kpa: pm.vapour_pressure_kpa,
                    solar_radiation_mj: pm.solar_radiation_mj,
                    wind_2m_ms: pm.wind_2m_ms,
                    elevation_m,
                },
                self.latitude_deg,
                doy,
            ),
            _ => pet::hargreaves(w.t_min_c, w.t_max_c, self.latitude_deg, doy),
        }
    }

    /// Steps one day; returns (precipitation, fluxes).
    fn step_day(&mut self) -> (f64, upstream_sim::land::Fluxes) {
        let day = &self.days[self.cursor];
        let doy = day.date.day_of_year();
        let forcing: Vec<Forcing> = day
            .bands
            .iter()
            .zip(&self.model.bands)
            .map(|(w, band)| Forcing {
                precipitation: w.precipitation_mm,
                temperature: 0.5 * (w.t_min_c + w.t_max_c),
                pet: self.pet(w, band.mean_elevation_m, doy),
            })
            .collect();
        let precipitation: f64 = day
            .bands
            .iter()
            .zip(&self.model.bands)
            .map(|(w, b)| b.fraction * w.precipitation_mm)
            .sum();
        let fluxes = self.model.step(&forcing);
        self.cursor += 1;
        (precipitation, fluxes)
    }

    /// Simulates the next meteorological season and returns its report, or `None` if
    /// the forcing series does not contain the whole season.
    pub fn advance_season(&mut self) -> Option<SeasonReport> {
        if !self.has_full_season() {
            return None;
        }
        let start = self.current_date()?;
        let end_exclusive = start.next_season_start();
        let mut report = SeasonReport {
            season: start.season(),
            year: start.season_year(),
            start,
            end: start,
            days: 0,
            precipitation_mm: 0.0,
            rain_mm: 0.0,
            snowfall_mm: 0.0,
            melt_mm: 0.0,
            evapotranspiration_mm: 0.0,
            runoff_mm: 0.0,
            observed_runoff_mm: 0.0,
            observed_days: 0,
            daily_runoff_mm: Vec::new(),
            daily_observed_mm: Vec::new(),
        };
        while self.cursor < self.days.len() && self.days[self.cursor].date < end_exclusive {
            let date = self.days[self.cursor].date;
            let (p, f) = self.step_day();
            report.end = date;
            report.days += 1;
            report.precipitation_mm += p;
            report.rain_mm += f.rain;
            report.snowfall_mm += f.snowfall;
            report.melt_mm += f.melt;
            report.evapotranspiration_mm += f.evapotranspiration;
            report.runoff_mm += f.runoff();
            report.daily_runoff_mm.push(f.runoff());
            match self.observed.get(&date) {
                Some(&q) => {
                    report.observed_runoff_mm += q;
                    report.observed_days += 1;
                    report.daily_observed_mm.push(q);
                }
                None => report.daily_observed_mm.push(f64::NAN),
            }
        }
        Some(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{BandWeather, Day};
    use upstream_sim::catchment::Band;

    /// Synthetic input: `years` of contiguous days from 2000-01-01, one band, with
    /// constant precipitation and a seasonal temperature cycle.
    fn input(years: i32, precipitation: f64) -> Input {
        let mut days = Vec::new();
        let mut date = Date::new(2000, 1, 1);
        let end = Date::new(2000 + years, 1, 1);
        let mut observed = BTreeMap::new();
        while date < end {
            let phase = f64::from(date.day_of_year()) / 365.0 * std::f64::consts::TAU;
            let t = 8.0 - 12.0 * phase.cos();
            days.push(Day {
                date,
                bands: vec![BandWeather {
                    precipitation_mm: precipitation,
                    t_min_c: t - 4.0,
                    t_max_c: t + 4.0,
                    pm: None,
                }],
            });
            if date.day != 15 {
                observed.insert(date, 1.0);
            }
            date = date.next_day();
        }
        Input {
            bands: vec![Band {
                fraction: 1.0,
                mean_elevation_m: 800.0,
            }],
            days,
            observed,
            params: Params::default(),
            pet_method: PetMethod::Hargreaves,
            params_source: None,
        }
    }

    #[test]
    fn first_turn_starts_at_a_season_start_after_warmup() {
        let game = Game::new(input(6, 3.0), YBBS_LATITUDE_DEG, 2).unwrap();
        assert_eq!(game.current_date(), Some(Date::new(2002, 3, 1)));
    }

    #[test]
    fn seasons_tile_the_series_without_gap_or_overlap() {
        let mut game = Game::new(input(6, 3.0), YBBS_LATITUDE_DEG, 2).unwrap();
        let mut expected_start = game.current_date().unwrap();
        let mut seasons = Vec::new();
        while let Some(r) = game.advance_season() {
            assert_eq!(r.start, expected_start);
            assert_eq!(r.end.next_day(), r.start.next_season_start());
            assert_eq!(r.daily_runoff_mm.len(), r.days);
            assert_eq!(r.daily_observed_mm.len(), r.days);
            expected_start = r.start.next_season_start();
            seasons.push((r.season, r.year));
        }
        // 2002-03 to 2005-12 holds 15 full seasons; the series ends on 2005-12-31 so the
        // last winter (Dec 2005 to Feb 2006) is incomplete and must not run.
        assert_eq!(seasons.len(), 15);
        assert_eq!(seasons[0], (Season::Spring, 2002));
        assert_eq!(seasons[3], (Season::Winter, 2003));
        assert_eq!(seasons[14].0, Season::Autumn);
        assert!(game.advance_season().is_none());
        assert_eq!(game.current_date(), Some(Date::new(2005, 12, 1)));
    }

    #[test]
    fn season_totals_follow_the_forcing() {
        let mut game = Game::new(input(6, 3.0), YBBS_LATITUDE_DEG, 2).unwrap();
        let spring = game.advance_season().unwrap();
        assert_eq!(spring.days, 92);
        assert!((spring.precipitation_mm - 3.0 * 92.0).abs() < 1e-9);
        assert_eq!(spring.observed_days, 92 - 3); // the 15th of three months is missing
        assert!((spring.observed_runoff_complete_mm() - 92.0).abs() < 1e-9);
        let nan_days = spring
            .daily_observed_mm
            .iter()
            .filter(|v| v.is_nan())
            .count();
        assert_eq!(nan_days, 3);
    }

    #[test]
    fn water_balance_closes_over_turns() {
        let mut game = Game::new(input(6, 4.0), YBBS_LATITUDE_DEG, 2).unwrap();
        let start = game.catchment().storage();
        let (mut input_mm, mut output_mm) = (0.0, 0.0);
        while let Some(r) = game.advance_season() {
            input_mm += r.rain_mm + r.snowfall_mm;
            output_mm += r.evapotranspiration_mm + r.runoff_mm;
        }
        let error = start + input_mm - output_mm - game.catchment().storage();
        assert!(error.abs() < 1e-6, "balance error {error}");
        assert!(input_mm > 0.0 && output_mm > 0.0);
    }

    #[test]
    fn penman_monteith_forcing_changes_pet_and_runoff() {
        let mut pm_input = input(6, 3.0);
        pm_input.pet_method = PetMethod::PenmanMonteith;
        for day in &mut pm_input.days {
            for band in &mut day.bands {
                // Dry, sunny, windy air: much higher demand than Hargreaves gives.
                band.pm = Some(crate::input::PmInputs {
                    vapour_pressure_kpa: 0.3,
                    solar_radiation_mj: 18.0,
                    wind_2m_ms: 4.0,
                });
            }
        }
        let mut hargreaves = Game::new(input(6, 3.0), YBBS_LATITUDE_DEG, 2).unwrap();
        let mut penman = Game::new(pm_input, YBBS_LATITUDE_DEG, 2).unwrap();
        assert_eq!(penman.pet_method(), PetMethod::PenmanMonteith);
        let (h, p) = (
            hargreaves.advance_season().unwrap(),
            penman.advance_season().unwrap(),
        );
        assert!(
            (h.evapotranspiration_mm - p.evapotranspiration_mm).abs() > 1.0,
            "PET method has no effect: {} vs {}",
            h.evapotranspiration_mm,
            p.evapotranspiration_mm
        );
    }

    #[test]
    fn rejects_bad_band_fractions_and_short_series() {
        let mut bad = input(6, 3.0);
        bad.bands[0].fraction = 0.5;
        assert!(Game::new(bad, YBBS_LATITUDE_DEG, 2).is_err());
        assert!(Game::new(input(2, 3.0), YBBS_LATITUDE_DEG, 2).is_err());
    }
}
