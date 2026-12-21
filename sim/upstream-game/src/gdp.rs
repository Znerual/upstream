//! Historic real GDP series of a country (`regions/<region>/gdp.csv`, optional).
//!
//! The file has the columns `year, gdp_meur_2020, source, status`: annual real GDP in million EUR
//! at 2020 prices. `status` is `observed` (national accounts, or a reconstruction of them),
//! `forecast` (official short-term forecast) or `projection` (trend continuation to the end of the
//! campaign). Each value is the mean of its calendar year, so the series is placed at the middle
//! of the year and interpolated geometrically between the middles of neighbouring years (constant
//! growth inside a pair of years). Outside the table the last growth rate continues.
//!
//! The series is *potential output* of the game: what the country produces without the player's
//! mistakes. Shocks that are already part of the observed years (oil crises, 2008, COVID-19,
//! Iron Curtain, EU accession) must not be applied a second time, so the output and potential
//! effects of historic world events are switched off while the series is observed
//! ([`GdpSeries::is_observed`], `world_events.rs`). The output gap from water shortages, sanctions
//! and floods still applies on top. Without a table a region falls back to the trend growth of
//! `rules.toml [economy]`.

/// Status of one year of the series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GdpStatus {
    Observed,
    Forecast,
    Projection,
}

/// Annual real GDP by year, million EUR at 2020 prices.
#[derive(Clone, Debug, PartialEq)]
pub struct GdpSeries {
    first_year: i32,
    values: Vec<f64>,
    status: Vec<GdpStatus>,
}

impl GdpSeries {
    /// Parse the CSV text. Years must be consecutive and ascending, values positive.
    pub fn from_csv(text: &str) -> Result<GdpSeries, String> {
        let mut first_year = 0;
        let mut values: Vec<f64> = Vec::new();
        let mut status = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || i == 0 && line.starts_with("year") {
                continue;
            }
            let err = |m: &str| format!("gdp.csv line {}: {m}", i + 1);
            let (y, rest) = line.split_once(',').ok_or_else(|| err("no value"))?;
            let (v, rest) = rest.split_once(',').ok_or_else(|| err("no source"))?;
            let (src, st) = rest.rsplit_once(',').ok_or_else(|| err("no status"))?;
            if src.trim().trim_matches('"').is_empty() {
                return Err(err("empty source"));
            }
            let year: i32 = y.trim().parse().map_err(|_| err("bad year"))?;
            let v: f64 = v.trim().parse().map_err(|_| err("bad value"))?;
            if !(v > 0.0 && v.is_finite()) {
                return Err(err("value must be positive"));
            }
            let st = match st.trim() {
                "observed" => GdpStatus::Observed,
                "forecast" => GdpStatus::Forecast,
                "projection" => GdpStatus::Projection,
                o => return Err(err(&format!("unknown status {o}"))),
            };
            if values.is_empty() {
                first_year = year;
            } else if year != first_year + values.len() as i32 {
                return Err(err("years must be consecutive"));
            }
            values.push(v);
            status.push(st);
        }
        if values.len() < 2 {
            return Err("gdp.csv: at least two years needed".into());
        }
        Ok(GdpSeries {
            first_year,
            values,
            status,
        })
    }

    pub fn first_year(&self) -> i32 {
        self.first_year
    }

    pub fn last_year(&self) -> i32 {
        self.first_year + self.values.len() as i32 - 1
    }

    /// Value of the calendar year (clamped to the table), million EUR.
    pub fn year_value(&self, year: i32) -> f64 {
        let i = (year - self.first_year).clamp(0, self.values.len() as i32 - 1);
        self.values[i as usize]
    }

    /// True when the table holds observed output for `year`.
    pub fn is_observed(&self, year: i32) -> bool {
        year >= self.first_year
            && year <= self.last_year()
            && self.status[(year - self.first_year) as usize] == GdpStatus::Observed
    }

    /// First year of the trend projection (after the observed and forecast years); the last
    /// year plus one when the table holds no projection.
    pub fn projection_start_year(&self) -> i32 {
        self.status
            .iter()
            .position(|s| *s == GdpStatus::Projection)
            .map_or(self.last_year() + 1, |i| self.first_year + i as i32)
    }

    /// Annual real GDP at the calendar time `t` (years, 2000.5 = middle of 2000), million EUR a
    /// year.
    pub fn at(&self, t: f64) -> f64 {
        let x = t - 0.5 - f64::from(self.first_year);
        let n = self.values.len();
        let i = x.floor().clamp(0.0, (n - 2) as f64) as usize;
        let f = x - i as f64;
        // Geometric interpolation; the same rate extends the table at both ends.
        self.values[i] * (self.values[i + 1] / self.values[i]).powf(f)
    }

    /// Smooth growth of the potential at time `t` (compound rate a year over the ten years
    /// around it, clamped to the table): the reference of the prosperity driver.
    pub fn trend_growth(&self, year: i32) -> f64 {
        let a = (year - 5).max(self.first_year);
        let b = (year + 5).min(self.last_year());
        if b <= a {
            return 0.0;
        }
        (self.year_value(b) / self.year_value(a)).powf(1.0 / f64::from(b - a)) - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "year,gdp_meur_2020,source,status\n\
        1950,100,\"a, b\",observed\n1951,110,a,observed\n1952,121,a,forecast\n1953,133.1,a,projection\n";

    #[test]
    fn parses_and_interpolates_geometrically() {
        let s = GdpSeries::from_csv(CSV).unwrap();
        assert_eq!((s.first_year(), s.last_year()), (1950, 1953));
        assert!((s.at(1950.5) - 100.0).abs() < 1e-9);
        assert!((s.at(1951.5) - 110.0).abs() < 1e-9);
        assert!((s.at(1951.0) - 100.0 * 1.1f64.powf(0.5)).abs() < 1e-9);
        // The last growth continues beyond the table.
        assert!((s.at(1954.5) - 146.41).abs() < 1e-6);
        assert!(s.is_observed(1951) && !s.is_observed(1952) && !s.is_observed(1949));
        assert_eq!(s.projection_start_year(), 1953);
        assert!((s.trend_growth(1951) - 0.1).abs() < 1e-9);
    }

    #[test]
    fn rejects_gaps_and_bad_rows() {
        assert!(GdpSeries::from_csv("year,g,s,t\n1950,1,a,observed\n1952,1,a,observed").is_err());
        assert!(GdpSeries::from_csv("year,g,s,t\n1950,1,a,observed\n1951,-1,a,observed").is_err());
        assert!(GdpSeries::from_csv("year,g,s,t\n1950,1,a,odd\n1951,1,a,observed").is_err());
        assert!(GdpSeries::from_csv("year,g,s,t\n1950,1,,observed\n1951,1,a,observed").is_err());
    }
}
