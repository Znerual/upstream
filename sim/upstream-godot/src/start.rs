//! Start of a campaign in another year of the record (historic scenarios, `docs/modules/modes.md`).
//!
//! A package holds the daily forcing of the whole record. The standard campaign spins up on the
//! first calendar year of the record and starts in its first spring. A scenario sets
//! [`StartAt`]: the model then spins up on the calendar year `lead_years` before the start year
//! and runs the observed days from there to 1 March of the start year, so soils, snow, rivers,
//! lakes and groundwater carry the real weather before the start. The record itself stays
//! whole: the flood statistics and the preview ensembles read every year of it.
//!
//! Limits (also in the module page): the spin-up takes the weather of one year as the climate
//! before the lead-in; nitrate in groundwater and phosphorus in lakes start at the level of the
//! lead-in year's loads (no older legacy); glaciers start from the inventory of the package
//! whatever the start year.

use crate::calendar::Date;
use crate::package::Package;

/// A campaign start inside the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartAt {
    /// Year of the first season (spring).
    pub year: i32,
    /// Calendar years simulated before the start year.
    pub lead_years: i32,
}

impl Package {
    /// First day the model uses: the first forcing day, or 1 January of the first lead-in year.
    pub fn first_day(&self) -> Option<Date> {
        let first = *self.dates.first()?;
        Some(match self.start {
            Some(s) => Date::new(s.year - s.lead_years.max(1), 1, 1).max(first),
            None => first,
        })
    }

    /// First day of the campaign (a season start): the first season start of the record, or
    /// 1 March of the start year.
    pub fn campaign_start(&self) -> Option<Date> {
        let first = self.dates.first()?.season_start_on_or_after();
        Some(match self.start {
            Some(s) => Date::new(s.year, 3, 1).max(first),
            None => first,
        })
    }

    /// Sets the start of the campaign. The start year itself must lie in the record (a start in
    /// the years of the weather generator would have no observed days before it).
    pub fn set_start(&mut self, start: StartAt) -> Result<(), String> {
        let (Some(a), Some(b)) = (self.dates.first(), self.dates.last()) else {
            return Err("no forcing days".into());
        };
        let first = a.season_start_on_or_after();
        if start.year < first.season_year() || Date::new(start.year, 3, 1) > *b {
            return Err(format!(
                "the campaign cannot start in {}: the record of this package covers {} to {}",
                start.year,
                first.season_year(),
                b.year
            ));
        }
        self.start = (start.year > first.season_year()).then_some(start);
        Ok(())
    }
}
