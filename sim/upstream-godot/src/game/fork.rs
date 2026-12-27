//! A copy of the game for a trial run (`actions/trial.rs`): the same basin, landscape and climate, but its own weather and only
//! the few days it needs. The forcing of a country package has 0.8 GB, so the copy holds the days of the trial and two
//! before them instead of the record.
//!
//! The weather of a trial is a stretch of the record, warmed to the climate of the game years like that of the preview
//! ensembles (`climate_game.rs`). It is never the weather the campaign will get: in the record a stretch near the present
//! season is left out, after it the campaign's weather comes from the generator.

use super::*;
use crate::climate_game::ClimateGame;
use crate::package::VARIABLES;

/// Days kept before the first day of the trial: a day looks at the one before it for the turn of a year.
const BEFORE: usize = 2;
/// Years around the present one that a trial does not borrow from.
const NEAR_YEARS: i32 = 1;

/// Which parts a trial runs. What is left out does not act on the water balance; it costs up to half of a season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    /// The quality chain (temperature, nitrate, germs, disease).
    pub quality: bool,
    /// The natural reference of the ecology model.
    pub natural: bool,
}

/// A stretch of the record a trial takes its weather from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretch {
    /// Package index of its first day.
    pub first: usize,
    /// Calendar year of that day.
    pub year: i32,
}

/// The first day of the season `seasons` after the one that begins on `d`.
pub fn seasons_after(d: Date, seasons: usize) -> Date {
    (0..seasons).fold(d, |d, _| d.next_season_start())
}

impl Game {
    /// Stretches of the record with `seasons` whole seasons that begin at the present day of the year.
    pub fn stretches(&self, seasons: usize) -> Vec<Stretch> {
        let Some(now) = self.current_date() else {
            return Vec::new();
        };
        let dates = &self.package.dates;
        let record = self.climate.as_ref().map_or(dates.len(), |c| {
            let end = c.record_end();
            dates.partition_point(|d| *d <= end)
        });
        let length = days_between(now, seasons_after(now, seasons));
        // A leap day more than the trial has.
        let last = record.saturating_sub(length + 1);
        let (Some(a), Some(b)) = (dates.first(), dates[..record].last()) else {
            return Vec::new();
        };
        (a.year..=b.year)
            .filter(|y| (y - now.year).abs() > NEAR_YEARS + seasons as i32 / 4)
            .filter_map(|year| {
                let first =
                    dates[..record].partition_point(|d| *d < Date::new(year, now.month, now.day));
                (first >= BEFORE && first <= last).then_some(Stretch { first, year })
            })
            .collect()
    }

    /// The copy for a trial of `seasons` seasons with the weather of `stretch`.
    pub fn fork(&self, stretch: Stretch, seasons: usize, parts: Parts) -> Result<Self, String> {
        let now = self.current_date().ok_or("the forcing series has ended")?;
        let days = days_between(now, seasons_after(now, seasons));
        let mut climate = self.climate.as_ref().map(ClimateGame::fork);
        let per_day = self.package.units() * VARIABLES;
        let mut dates = Vec::with_capacity(BEFORE + days);
        let mut forcing = Vec::with_capacity((BEFORE + days) * per_day);
        let mut date = now;
        let mut borrowed = Vec::with_capacity(days);
        for _ in 0..days {
            borrowed.push(date);
            date = date.next_day();
        }
        // The two days before are only asked for their date.
        let first = stretch.first - BEFORE;
        forcing.extend_from_slice(&self.package.forcing[first * per_day..stretch.first * per_day]);
        let day = crate::time::epoch_day(now);
        dates.extend([crate::time::date_of(day - 2), crate::time::date_of(day - 1)]);
        for (k, date) in borrowed.into_iter().enumerate() {
            let d = stretch.first + k;
            let from = forcing.len();
            forcing.extend_from_slice(&self.package.forcing[d * per_day..(d + 1) * per_day]);
            if let Some(c) = climate.as_mut() {
                c.ensure_year(date.season_year())?;
                let source = self.package.dates[d];
                // From calendar year to calendar year: a December belongs to the season year after it, but not to its climate.
                c.borrow_day(&mut forcing[from..], (d, source), date.year);
            }
            dates.push(date);
        }
        if let Some(c) = climate.as_mut() {
            c.lend(stretch.year - now.year);
        }
        let mut model = self.model.clone();
        if let Some(b) = model.boundary.as_mut() {
            // The rivers from abroad carry the water of the borrowed days.
            b.set_day(stretch.first);
        }
        let mut landscape = self.landscape.clone();
        if !parts.quality {
            model.quality = None;
            if let Some(l) = landscape.as_mut() {
                l.quality = None;
            }
        }
        let observed = vec![f64::NAN; dates.len()];
        Ok(self.copy_with(
            self.package.with_days(dates, forcing, observed),
            BEFORE,
            model,
            landscape,
            climate,
            self.natural.clone().filter(|_| parts.natural),
        ))
    }

    /// Another copy of a trial game.
    pub fn copy(&self) -> Self {
        let p = &self.package;
        let climate = self.climate.as_ref().map(|c| {
            let mut fork = c.fork();
            fork.lent(c);
            fork
        });
        self.copy_with(
            p.with_days(p.dates.clone(), p.forcing.clone(), p.observed_m3s.clone()),
            self.cursor,
            self.model.clone(),
            self.landscape.clone(),
            climate,
            self.natural.clone(),
        )
    }

    fn copy_with(
        &self,
        package: Package,
        cursor: usize,
        model: Basin,
        landscape: Option<Landscape>,
        climate: Option<ClimateGame>,
        natural: Option<Basin>,
    ) -> Self {
        Self {
            model,
            compute: crate::compute::Compute::default(),
            flood_record_tables: String::new(),
            package,
            cursor,
            dead_storage_mm: self.dead_storage_mm,
            spinup: self.spinup,
            start_outflow_m3s: self.start_outflow_m3s.clone(),
            start_spring_m3s: self.start_spring_m3s.clone(),
            knowledge: self.knowledge.clone(),
            last_truth: None,
            recorder: None,
            climate,
            landscape,
            facts: CampaignFacts::default(),
            natural,
            natural_day: None,
            season_water: None,
            subdaily: self.subdaily.clone(),
            weather: crate::weather_map::SeasonWeather::default(),
            hazards: self.hazards.clone(),
            hazard_season: Default::default(),
            snow_watch: None,
            // A preview never runs the layers of snow: nothing in it reads them.
            avalanches: None,
            avalanche_release: None,
            avalanche_events: None,
            avalanche_damage: None,
            avalanche_weather: Vec::new(),
            avalanche_facts: Default::default(),
            household_heat: None,
            last_heat: None,
            trial: true,
        }
    }
}

fn days_between(a: Date, b: Date) -> usize {
    (crate::time::epoch_day(b) - crate::time::epoch_day(a)).max(0) as usize
}
