//! Calendar dates and meteorological seasons.
//!
//! One game turn is one meteorological season: winter (DJF), spring (MAM), summer (JJA)
//! and autumn (SON). Seasons start on the first day of December, March, June and
//! September. The proleptic Gregorian calendar is used throughout.

use std::fmt;

/// A calendar date.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Date {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
    /// 1 to 31.
    pub day: u32,
}

/// Meteorological season.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Season {
    /// December to February.
    Winter,
    /// March to May.
    Spring,
    /// June to August.
    Summer,
    /// September to November.
    Autumn,
}

impl Season {
    /// Season that contains `month` (1 to 12).
    pub fn of_month(month: u32) -> Self {
        match month {
            12 | 1 | 2 => Season::Winter,
            3..=5 => Season::Spring,
            6..=8 => Season::Summer,
            _ => Season::Autumn,
        }
    }

    /// Index 0 (winter) to 3 (autumn), in calendar order of the year.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Month in which the season starts.
    pub fn first_month(self) -> u32 {
        match self {
            Season::Winter => 12,
            Season::Spring => 3,
            Season::Summer => 6,
            Season::Autumn => 9,
        }
    }

    /// Short name such as `DJF`.
    pub fn code(self) -> &'static str {
        match self {
            Season::Winter => "DJF",
            Season::Spring => "MAM",
            Season::Summer => "JJA",
            Season::Autumn => "SON",
        }
    }

    /// English name.
    pub fn name(self) -> &'static str {
        match self {
            Season::Winter => "Winter",
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
        }
    }
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    /// Parses `YYYY-MM-DD`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("bad date {text:?}: expected YYYY-MM-DD");
        let mut parts = text.trim().split('-');
        let year = parts
            .next()
            .and_then(|p| p.parse::<i32>().ok())
            .ok_or_else(bad)?;
        let month = parts
            .next()
            .and_then(|p| p.parse::<u32>().ok())
            .ok_or_else(bad)?;
        let day = parts
            .next()
            .and_then(|p| p.parse::<u32>().ok())
            .ok_or_else(bad)?;
        if parts.next().is_some()
            || !(1..=12).contains(&month)
            || day < 1
            || day > Self::days_in_month(year, month)
        {
            return Err(bad());
        }
        Ok(Self { year, month, day })
    }

    /// Number of days in `month` of `year`.
    pub fn days_in_month(year: i32, month: u32) -> u32 {
        match month {
            2 if is_leap(year) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// Day of the year, 1 to 366.
    pub fn day_of_year(self) -> u32 {
        const CUMULATIVE: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        let leap_day = u32::from(self.month > 2 && is_leap(self.year));
        CUMULATIVE[self.month as usize - 1] + self.day + leap_day
    }

    /// The following calendar day.
    pub fn next_day(self) -> Self {
        if self.day < Self::days_in_month(self.year, self.month) {
            Self::new(self.year, self.month, self.day + 1)
        } else if self.month < 12 {
            Self::new(self.year, self.month + 1, 1)
        } else {
            Self::new(self.year + 1, 1, 1)
        }
    }

    /// Season of this date.
    pub fn season(self) -> Season {
        Season::of_month(self.month)
    }

    /// Season label year: the year in which the season ends for winter (so that DJF
    /// 1963/64 is "winter 1964"), the calendar year for the other seasons.
    pub fn season_year(self) -> i32 {
        if self.month == 12 {
            self.year + 1
        } else {
            self.year
        }
    }

    /// First day of the first season that starts on or after this date.
    pub fn season_start_on_or_after(self) -> Self {
        let starts = [3, 6, 9, 12];
        if self.day == 1 && starts.contains(&self.month) {
            return self;
        }
        match starts.iter().find(|&&m| m > self.month) {
            Some(&m) => Self::new(self.year, m, 1),
            None => Self::new(self.year + 1, 3, 1),
        }
    }

    /// First day of the season after the one that starts on this date.
    ///
    /// `self` must be a season start (day 1 of March, June, September or December).
    pub fn next_season_start(self) -> Self {
        match self.month {
            3 => Self::new(self.year, 6, 1),
            6 => Self::new(self.year, 9, 1),
            9 => Self::new(self.year, 12, 1),
            12 => Self::new(self.year + 1, 3, 1),
            _ => panic!("{self} is not a season start"),
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_rejects_dates() {
        assert_eq!(Date::parse("1961-03-01").unwrap(), Date::new(1961, 3, 1));
        assert!(Date::parse("1961-02-29").is_err());
        assert!(Date::parse("1960-02-29").is_ok());
        assert!(Date::parse("1961-13-01").is_err());
        assert!(Date::parse("1961-01").is_err());
        assert!(Date::parse("1961-01-01-02").is_err());
    }

    #[test]
    fn day_of_year_handles_leap_years() {
        assert_eq!(Date::new(2023, 3, 1).day_of_year(), 60);
        assert_eq!(Date::new(2024, 3, 1).day_of_year(), 61);
        assert_eq!(Date::new(1900, 12, 31).day_of_year(), 365);
        assert_eq!(Date::new(2000, 12, 31).day_of_year(), 366);
    }

    #[test]
    fn next_day_rolls_over_months_and_years() {
        assert_eq!(Date::new(2023, 2, 28).next_day(), Date::new(2023, 3, 1));
        assert_eq!(Date::new(2024, 2, 28).next_day(), Date::new(2024, 2, 29));
        assert_eq!(Date::new(2023, 12, 31).next_day(), Date::new(2024, 1, 1));
    }

    #[test]
    fn seasons_follow_meteorological_definition() {
        assert_eq!(Date::new(2023, 12, 1).season(), Season::Winter);
        assert_eq!(Date::new(2024, 2, 29).season(), Season::Winter);
        assert_eq!(Date::new(2024, 3, 1).season(), Season::Spring);
        assert_eq!(Date::new(2024, 8, 31).season(), Season::Summer);
        assert_eq!(Date::new(2024, 11, 30).season(), Season::Autumn);
        assert_eq!(Date::new(2023, 12, 15).season_year(), 2024);
        assert_eq!(Date::new(2024, 1, 15).season_year(), 2024);
    }

    #[test]
    fn season_starts_are_found_and_chained() {
        assert_eq!(
            Date::new(1963, 1, 1).season_start_on_or_after(),
            Date::new(1963, 3, 1)
        );
        assert_eq!(
            Date::new(1963, 3, 1).season_start_on_or_after(),
            Date::new(1963, 3, 1)
        );
        assert_eq!(
            Date::new(1963, 3, 2).season_start_on_or_after(),
            Date::new(1963, 6, 1)
        );
        assert_eq!(
            Date::new(1963, 12, 2).season_start_on_or_after(),
            Date::new(1964, 3, 1)
        );
        let mut d = Date::new(1963, 12, 1);
        let mut seen = Vec::new();
        for _ in 0..4 {
            d = d.next_season_start();
            seen.push(d);
        }
        assert_eq!(
            seen,
            [
                Date::new(1964, 3, 1),
                Date::new(1964, 6, 1),
                Date::new(1964, 9, 1),
                Date::new(1964, 12, 1)
            ]
        );
    }

    fn season_length(start: Date) -> u32 {
        let end = start.next_season_start();
        let (mut n, mut day) = (0, start);
        while day < end {
            n += 1;
            day = day.next_day();
        }
        n
    }

    #[test]
    fn season_lengths_include_leap_day_in_winter() {
        let lengths: Vec<u32> = [
            Date::new(2024, 3, 1),
            Date::new(2024, 6, 1),
            Date::new(2024, 9, 1),
            Date::new(2024, 12, 1),
        ]
        .map(season_length)
        .to_vec();
        assert_eq!(lengths, [92, 92, 91, 90]);
        assert_eq!(season_length(Date::new(2023, 12, 1)), 91);
    }
}
