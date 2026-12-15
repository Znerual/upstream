//! Weather of the preview ensembles: the years the members draw from.
//!
//! In the record a preview resamples the record years, warmed to the climate of the game year
//! (`climate_game.rs`). A member draws one year per season, so an ensemble of 24 members over four
//! seasons reads at most 96 seasons of the about 300 of the record. Forming all of them cost 4 s
//! and 0.8 GB on the country package (2026-12-15, the first preview of every game year, one
//! thread), so [`PreviewYears::Record`] forms a day when a member first reads it, on that member's
//! thread, and keeps it for the other members and the next previews of the season. The values are
//! the same bits.
//!
//! Past the record the years come from the weather generator and are all read
//! ([`PreviewYears::Stored`]).

use std::sync::{Arc, OnceLock};

use upstream_sim::{climate_delta::UnitPerturbation, land::Forcing, observe::ensemble::Weather};

use crate::package::Package;

/// Daily forcing of years: `[year][day][unit]`.
pub type History = Vec<Vec<Vec<Forcing>>>;

/// One calendar year of the record as a preview reads it.
#[derive(Debug)]
pub struct RecordYear {
    /// Package index of its first day.
    first: usize,
    /// Warming against the weather of the year, K, and the rise of CO2, ppm.
    warming_k: f64,
    co2_rise_ppm: Option<f64>,
    /// The days formed so far.
    days: Vec<OnceLock<Vec<Forcing>>>,
}

/// The years of a preview, shared by its ensembles and kept for the next preview.
#[derive(Debug)]
pub enum PreviewYears {
    Record(Vec<RecordYear>),
    Stored(History),
}

impl PreviewYears {
    /// The calendar years of the first `days` days of the package; `climate(year)` gives the warming
    /// (K) and the rise of CO2 (ppm) the weather of a year is read with.
    pub fn record(
        package: &Package,
        days: usize,
        climate: impl Fn(i32) -> (f64, Option<f64>),
    ) -> Self {
        let mut years: Vec<RecordYear> = Vec::new();
        let mut current = None;
        for (d, date) in package.dates.iter().enumerate().take(days) {
            if current != Some(date.year) {
                current = Some(date.year);
                let (warming_k, co2_rise_ppm) = climate(date.year);
                years.push(RecordYear {
                    first: d,
                    warming_k,
                    co2_rise_ppm,
                    days: Vec::new(),
                });
            }
            years.last_mut().expect("pushed").days.push(OnceLock::new());
        }
        Self::Record(years)
    }

    /// The years read with the data of `package` and the perturbation of its units (empty: none).
    pub fn view<'a>(
        self: &Arc<Self>,
        package: &'a Package,
        perturbation: &'a [UnitPerturbation],
    ) -> PreviewWeather<'a> {
        PreviewWeather {
            years: Arc::clone(self),
            package,
            perturbation,
        }
    }
}

/// [`PreviewYears`] with what its days are formed from.
pub struct PreviewWeather<'a> {
    years: Arc<PreviewYears>,
    package: &'a Package,
    perturbation: &'a [UnitPerturbation],
}

impl PreviewWeather<'_> {
    /// The years themselves (what tells one preview weather from another).
    pub fn source(&self) -> &Arc<PreviewYears> {
        &self.years
    }
}

impl Weather for PreviewWeather<'_> {
    fn years(&self) -> usize {
        match &*self.years {
            PreviewYears::Record(y) => y.len(),
            PreviewYears::Stored(h) => h.len(),
        }
    }

    fn days(&self, year: usize) -> usize {
        match &*self.years {
            PreviewYears::Record(y) => y[year].days.len(),
            PreviewYears::Stored(h) => h[year].len(),
        }
    }

    fn day(&self, year: usize, day: usize) -> &[Forcing] {
        match &*self.years {
            PreviewYears::Record(years) => {
                let y = &years[year];
                y.days[day].get_or_init(|| {
                    let d = y.first + day;
                    let date = self.package.dates[d];
                    self.package.forcing_warmed(d, y.co2_rise_ppm, |values| {
                        crate::time::warm_values(
                            values,
                            date.month as u8,
                            self.perturbation,
                            y.warming_k,
                        );
                    })
                })
            }
            PreviewYears::Stored(h) => &h[year][day],
        }
    }

    fn fits(&self, units: usize) -> bool {
        match &*self.years {
            PreviewYears::Record(_) => self.package.units() == units,
            PreviewYears::Stored(h) => h.fits(units),
        }
    }
}
