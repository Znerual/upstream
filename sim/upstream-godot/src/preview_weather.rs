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

use crate::{climate_game::amoc::AmocModel, package::Package};

/// Daily forcing of years: `[year][day][unit]`.
pub type History = Vec<Vec<Vec<Forcing>>>;

/// One calendar year of the record as a preview reads it.
#[derive(Debug)]
pub struct RecordYear {
    /// Package index of its first day.
    first: usize,
    /// Rise of CO2 the year is read with, ppm.
    co2_rise_ppm: Option<f64>,
    days: Vec<RecordDay>,
}

/// What a day is read with against the weather stored in the package.
#[derive(Clone, Copy, Debug, Default)]
pub struct DayChange {
    /// Warming, K.
    pub warming_k: f64,
    /// Loss of the Atlantic circulation beside it, share (`climate_game/amoc.rs`).
    pub amoc: f64,
}

/// One day of a [`RecordYear`].
#[derive(Debug)]
struct RecordDay {
    change: DayChange,
    /// The forcing of every unit, formed at the first read.
    forcing: OnceLock<Vec<Forcing>>,
}

/// The years of a preview, shared by its ensembles and kept for the next preview.
#[derive(Debug)]
pub enum PreviewYears {
    Record(Vec<RecordYear>),
    Stored(History),
}

impl PreviewYears {
    /// The calendar years of the first `days` days of the package; `change(day index, year)` is
    /// what a day is read with against the weather stored in the package, `co2_rise_ppm(year)`
    /// the rise of CO2. The years hold for the stored weather of this moment: whoever changes it
    /// (the sandbox warming and collapse, `climate_game.rs`) drops them.
    pub fn record(
        package: &Package,
        days: usize,
        change: impl Fn(usize, i32) -> DayChange,
        co2_rise_ppm: impl Fn(i32) -> Option<f64>,
    ) -> Self {
        let mut years: Vec<RecordYear> = Vec::new();
        let mut current = None;
        for (d, date) in package.dates.iter().enumerate().take(days) {
            if current != Some(date.year) {
                current = Some(date.year);
                years.push(RecordYear {
                    first: d,
                    co2_rise_ppm: co2_rise_ppm(date.year),
                    days: Vec::new(),
                });
            }
            years.last_mut().expect("pushed").days.push(RecordDay {
                change: change(d, date.year),
                forcing: OnceLock::new(),
            });
        }
        Self::Record(years)
    }

    /// The years read with the data of `package` and the perturbation of its units (empty: none).
    pub fn view<'a>(
        self: &Arc<Self>,
        package: &'a Package,
        perturbation: &'a [UnitPerturbation],
        amoc: Option<&'a AmocModel>,
    ) -> PreviewWeather<'a> {
        PreviewWeather {
            years: Arc::clone(self),
            package,
            perturbation,
            amoc,
        }
    }
}

/// [`PreviewYears`] with what its days are formed from.
pub struct PreviewWeather<'a> {
    years: Arc<PreviewYears>,
    package: &'a Package,
    perturbation: &'a [UnitPerturbation],
    amoc: Option<&'a AmocModel>,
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
                let record = &y.days[day];
                record.forcing.get_or_init(|| {
                    let d = y.first + day;
                    let date = self.package.dates[d];
                    self.package.forcing_warmed(d, y.co2_rise_ppm, |values| {
                        crate::time::warm_values(
                            values,
                            date.month as u8,
                            self.perturbation,
                            record.change.warming_k,
                        );
                        if let Some(m) = self.amoc {
                            let month = date.month as u8;
                            m.perturb_day(values, month, record.change.amoc, self.perturbation);
                        }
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
