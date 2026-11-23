//! Proleptic Gregorian calendar helpers on days since 1970-01-01, and the seasonal position
//! used to interpolate monthly parameters.

/// Days since 1970-01-01 of a proleptic Gregorian date (Hinnant's days_from_civil).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`]: (year, month 1-12, day 1-31).
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if m <= 2 {
            yoe + era * 400 + 1
        } else {
            yoe + era * 400
        },
        m,
        d,
    )
}

pub fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
    }
}

/// `YYYY-MM-DD` text of a day number.
pub fn format_date(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Day number of a `YYYY-MM-DD` text (anything after the first ten characters is ignored).
pub fn parse_date(s: &str) -> Result<i64, String> {
    let p: Vec<i64> = s
        .get(..10)
        .ok_or(format!("bad date {s:?}"))?
        .split('-')
        .map(|x| x.parse().map_err(|_| format!("bad date {s:?}")))
        .collect::<Result<_, _>>()?;
    if p.len() != 3 {
        return Err(format!("bad date {s:?}"));
    }
    Ok(days_from_civil(p[0], p[1], p[2]))
}

/// Calendar year of a day.
pub fn year_of(day: i64) -> i64 {
    civil_from_days(day).0
}

/// Month index 0-11 of a day.
pub fn month_of(day: i64) -> usize {
    (civil_from_days(day).1 - 1) as usize
}

/// Decimal year of a day (year plus fraction of the year at the day's midpoint).
pub fn decimal_year(day: i64) -> f64 {
    let (y, _, _) = civil_from_days(day);
    let start = days_from_civil(y, 1, 1);
    let len = if is_leap(y) { 366.0 } else { 365.0 };
    y as f64 + (day - start) as f64 / len + 0.5 / len
}

/// Fraction of the year in [0, 1) at the day's midpoint.
pub fn year_fraction(day: i64) -> f64 {
    let (y, _, _) = civil_from_days(day);
    let start = days_from_civil(y, 1, 1);
    let len = if is_leap(y) { 366.0 } else { 365.0 };
    (day - start) as f64 / len + 0.5 / len
}

/// Position in the year in months, in [0, 12): month index plus the fraction through the
/// month at the day's midpoint. Monthly parameters sit at the node `m + 0.5`.
pub fn month_position(day: i64) -> f64 {
    let (y, m, d) = civil_from_days(day);
    (m - 1) as f64 + (d as f64 - 0.5) / days_in_month(y, m) as f64
}

/// The two month nodes around a day and the weight of the second: `(m0, m1, w)`, value =
/// `(1 - w) * p[m0] + w * p[m1]`.
pub fn month_blend(day: i64) -> (usize, usize, f64) {
    let p = month_position(day) - 0.5;
    let m0 = p.floor();
    let w = p - m0;
    let a = (m0 as i64).rem_euclid(12) as usize;
    (a, (a + 1) % 12, w)
}

/// Meteorological season, as the game's four turns per year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    /// December of the previous year to February.
    Winter,
    Spring,
    Summer,
    Autumn,
}

impl Season {
    pub const ALL: [Season; 4] = [
        Season::Winter,
        Season::Spring,
        Season::Summer,
        Season::Autumn,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Day range `[start, end)` of the season of `year`. Winter of `year` starts on 1 December
    /// of `year - 1`.
    pub fn days(self, year: i64) -> (i64, i64) {
        match self {
            Season::Winter => (
                days_from_civil(year - 1, 12, 1),
                days_from_civil(year, 3, 1),
            ),
            Season::Spring => (days_from_civil(year, 3, 1), days_from_civil(year, 6, 1)),
            Season::Summer => (days_from_civil(year, 6, 1), days_from_civil(year, 9, 1)),
            Season::Autumn => (days_from_civil(year, 9, 1), days_from_civil(year, 12, 1)),
        }
    }

    /// The season a day belongs to and its year (winter days of December belong to the next year).
    pub fn of_day(day: i64) -> (Season, i64) {
        let (y, m, _) = civil_from_days(day);
        match m {
            12 => (Season::Winter, y + 1),
            1 | 2 => (Season::Winter, y),
            3..=5 => (Season::Spring, y),
            6..=8 => (Season::Summer, y),
            _ => (Season::Autumn, y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trip_and_leap_years() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            days_from_civil(2000, 3, 1) - days_from_civil(2000, 2, 28),
            2
        );
        assert_eq!(
            days_from_civil(1900, 3, 1) - days_from_civil(1900, 2, 28),
            1
        );
        for z in [-10_000, -1, 0, 59, 11_016, 20_000, 30_000] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(
            parse_date("2023-12-31").map(format_date).unwrap(),
            "2023-12-31"
        );
    }

    #[test]
    fn month_blend_is_a_partition_of_unity_between_neighbouring_months() {
        let d0 = days_from_civil(2001, 1, 1);
        let (a, b, w) = month_blend(d0);
        assert_eq!((a, b), (11, 0));
        assert!(w > 0.5 && w < 1.0);
        for i in 0..365 {
            let (a, b, w) = month_blend(d0 + i);
            assert!(a < 12 && b < 12 && (0.0..1.0).contains(&w));
        }
        // Mid-month of a 31-day month sits on its node.
        let (a, _, w) = month_blend(days_from_civil(2001, 7, 16));
        assert_eq!(a, 6);
        assert!(w.abs() < 1e-9);
    }

    #[test]
    fn seasons_tile_the_year() {
        let mut next = Season::Winter.days(2001).0;
        for year in 2001..2003 {
            for s in Season::ALL {
                let (a, b) = s.days(year);
                assert_eq!(a, next);
                next = b;
                assert_eq!(Season::of_day(a), (s, year));
                assert_eq!(Season::of_day(b - 1), (s, year));
            }
        }
    }
}
