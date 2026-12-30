//! Weather measures for the links of the society layer to the simulation
//! (`upstream_game::links`, `upstream_game::energy`; `docs/modules/society.md`, "Links to the
//! simulation"): the household-weighted air temperature of a season against its normal (household
//! water demand) and the heating and cooling degree days of a season against the weather the
//! electricity record belongs to.
//!
//! Temperatures in degrees C, degree days in K d. The daily mean air temperature of a unit is the
//! mean of the package's minimum and maximum temperature; national values weight the units by
//! their household water demand at the start (where the people live). Degree days follow Eurostat
//! (`nrg_chdd`): `18 - T` on days with `T <= 15`, `T - 21` on days with `T >= 24`, per unit and then
//! weighted.
//!
//! The normals are the means over the days of the normal period (`[water_weather]` of
//! `rules.toml`, the record's part of it; the whole record when it does not reach the period).
//! The degree days of a record day are kept as read at the start: while a season lies in the
//! record the reference is the observed weather of the same days, so the electricity record of
//! those years stays as it is, and only a change of the weather (the sandbox warming, the collapse
//! of the Atlantic circulation) moves it. After the record the reference is the normal. The
//! campaign builds the normals when it is made, before a loaded save writes the sandbox offsets
//! back into the record days, so a loaded game goes on exactly as the one that was saved.

use crate::package::{Package, VARIABLES};

/// Heating degree days of a day with the mean temperature `t` (Eurostat).
pub fn hdd(t: f64) -> f64 {
    if t <= 15.0 { 18.0 - t } else { 0.0 }
}

/// Cooling degree days of a day with the mean temperature `t` (Eurostat).
pub fn cdd(t: f64) -> f64 {
    if t >= 24.0 { t - 21.0 } else { 0.0 }
}

/// Mean air temperature of unit `u` on package day `d`, degrees C.
fn unit_temp(p: &Package, d: usize, u: usize) -> f64 {
    let i = (d * p.units() + u) * VARIABLES;
    0.5 * (f64::from(p.forcing[i + 1]) + f64::from(p.forcing[i + 2]))
}

/// Normals of the package's record and the observed degree days of its days.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeatherNormals {
    /// Weight of every unit (sum 1).
    weights: Vec<f64>,
    /// The same for the units of the player's country alone, when the package has others.
    home: Option<Box<WeatherNormals>>,
    /// Weighted heating and cooling degree days of every record day.
    obs: Vec<(f64, f64)>,
    /// Per season (winter to autumn): mean temperature and mean daily degree days of the normal.
    normal_t: [f64; 4],
    normal_hdd_day: [f64; 4],
    normal_cdd_day: [f64; 4],
    /// Normal annual sums, K d.
    pub hdd_year: f64,
    pub cdd_year: f64,
}

/// What one season's weather is against its references.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeasonAnomaly {
    /// Season of the year of the first day, 0 winter to 3 autumn.
    pub season_in_year: usize,
    /// Weighted mean air temperature minus the normal of the season, K.
    pub temp_k: f64,
    /// Degree days minus their reference, K d (summed over the days).
    pub hdd: f64,
    pub cdd: f64,
    /// Cooling degree days of the season itself, K d.
    pub cdd_sum: f64,
}

impl WeatherNormals {
    /// Normals from the first `record_days` days of the package (the record), the units weighted
    /// by `weights` (any non-negative values; equal weights when they sum to zero), over the years
    /// `first_year` to `last_year`.
    pub fn new(
        p: &Package,
        record_days: usize,
        weights: &[f64],
        first_year: i32,
        last_year: i32,
    ) -> Self {
        let units = p.units();
        let total: f64 = weights.iter().take(units).map(|w| w.max(0.0)).sum();
        let weights: Vec<f64> = (0..units)
            .map(|u| {
                if total > 0.0 {
                    weights.get(u).copied().unwrap_or(0.0).max(0.0) / total
                } else {
                    1.0 / units.max(1) as f64
                }
            })
            .collect();
        let mut out = Self {
            weights,
            home: None,
            ..Self::default()
        };
        let record_days = record_days.min(p.dates.len());
        out.obs = (0..record_days).map(|d| out.degree_days(p, d)).collect();
        let in_period = |d: usize| (first_year..=last_year).contains(&p.dates[d].year);
        let days: Vec<usize> = if (0..record_days).any(in_period) {
            (0..record_days).filter(|d| in_period(*d)).collect()
        } else {
            (0..record_days).collect()
        };
        let mut sums = [(0.0, 0.0, 0.0, 0usize); 4];
        for &d in &days {
            let s = &mut sums[p.dates[d].season().index()];
            s.0 += out.temp(p, d);
            s.1 += out.obs[d].0;
            s.2 += out.obs[d].1;
            s.3 += 1;
        }
        for (k, s) in sums.iter().enumerate() {
            if s.3 > 0 {
                let n = s.3 as f64;
                out.normal_t[k] = s.0 / n;
                out.normal_hdd_day[k] = s.1 / n;
                out.normal_cdd_day[k] = s.2 / n;
            }
        }
        let years = days.len() as f64 / 365.2425;
        if years > 0.0 {
            out.hdd_year = days.iter().map(|d| out.obs[*d].0).sum::<f64>() / years;
            out.cdd_year = days.iter().map(|d| out.obs[*d].1).sum::<f64>() / years;
        }
        out
    }

    /// Keeps the normals of the player's country alone, `own` says which units are its own.
    pub fn with_home(
        mut self,
        p: &Package,
        own: impl Fn(usize) -> bool,
        period: (i32, i32),
    ) -> Self {
        let weights: Vec<f64> = (self.weights.iter().enumerate())
            .map(|(u, w)| if own(u) { *w } else { 0.0 })
            .collect();
        self.home = (weights != self.weights && weights.iter().sum::<f64>() > 0.0)
            .then(|| Box::new(Self::new(p, self.obs.len(), &weights, period.0, period.1)));
        self
    }

    /// The normals of the player's country: the electricity consumption there answers the weather there.
    pub fn home(&self) -> &Self {
        self.home.as_deref().unwrap_or(self)
    }

    /// Weighted mean air temperature of package day `d`, degrees C.
    pub fn temp(&self, p: &Package, d: usize) -> f64 {
        self.weights
            .iter()
            .enumerate()
            .map(|(u, w)| w * unit_temp(p, d, u))
            .sum()
    }

    /// Weighted heating and cooling degree days of package day `d`, K d.
    pub fn degree_days(&self, p: &Package, d: usize) -> (f64, f64) {
        self.weights
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(h, c), (u, w)| {
                let t = unit_temp(p, d, u);
                (h + w * hdd(t), c + w * cdd(t))
            })
    }

    /// Weighted cooling degree days of a calendar year of the record, K d; `None` for a year that the record does not hold whole.
    pub fn record_cdd(&self, p: &Package, year: i32) -> Option<f64> {
        let from = p.dates.partition_point(|d| d.year < year);
        let to = p.dates.partition_point(|d| d.year <= year);
        (to - from >= 365).then_some(())?;
        Some(self.obs.get(from..to)?.iter().map(|x| x.1).sum())
    }

    /// The season of the package days `from..to` against its references (module documentation).
    pub fn season(&self, p: &Package, from: usize, to: usize) -> SeasonAnomaly {
        let to = to.min(p.dates.len());
        if from >= to {
            return SeasonAnomaly::default();
        }
        let k = p.dates[from].season().index();
        let mut out = SeasonAnomaly {
            season_in_year: k,
            ..SeasonAnomaly::default()
        };
        let mut t = 0.0;
        for d in from..to {
            t += self.temp(p, d);
            let (h, c) = self.degree_days(p, d);
            let s = p.dates[d].season().index();
            let (rh, rc) = self
                .obs
                .get(d)
                .copied()
                .unwrap_or((self.normal_hdd_day[s], self.normal_cdd_day[s]));
            out.hdd += h - rh;
            out.cdd += c - rc;
            out.cdd_sum += c;
        }
        out.temp_k = t / (to - from) as f64 - self.normal_t[k];
        out
    }
}

/// What the campaign asks the game to apply to the household demand of the coming season once its
/// weather is known (`Game::advance_season`).
#[derive(Clone, Debug)]
pub struct HeatOrder {
    pub normals: std::sync::Arc<WeatherNormals>,
    pub rules: upstream_game::links::WaterWeatherRules,
}

/// The heat response applied to a season.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeatApplied {
    /// Weighted mean air temperature of the season minus its normal, K.
    pub anomaly_k: f64,
    /// Factor on the household demand.
    pub factor: f64,
}

impl HeatOrder {
    /// Multiplies the household claims of every node by the heat factor of the package days
    /// `from..to` (`upstream_game::links::heat_factor_with`).
    pub fn apply(
        &self,
        p: &Package,
        from: usize,
        to: usize,
        water: Option<&mut upstream_sim::basin::WaterSystem>,
    ) -> HeatApplied {
        let a = self.normals.season(p, from, to);
        let factor =
            upstream_game::links::heat_factor_with(&self.rules, a.season_in_year, a.temp_k);
        if let Some(w) = water {
            for n in &mut w.nodes {
                for d in n
                    .demands
                    .iter_mut()
                    .filter(|d| d.sector == upstream_sim::water_use::allocate::Sector::Household)
                {
                    d.demand_m3d *= factor;
                }
            }
        }
        HeatApplied {
            anomaly_k: a.temp_k,
            factor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over the normal period itself the anomalies average out; a record day keeps its observed
    /// degree days as reference (anomaly zero), and warming a record day after the start raises
    /// the temperature anomaly and lowers the heating degree days against the record.
    #[test]
    fn the_record_is_its_own_reference_and_warming_shows() {
        let mut p = crate::climate_game::tests::package();
        let days = p.dates.len();
        let n = WeatherNormals::new(&p, days, &[1.0, 2.0, 0.0], 1990, 2001);
        assert!(n.hdd_year > 1000.0 && n.hdd_year < 6000.0, "{}", n.hdd_year);
        // Every season of the record: the degree days equal the observed ones.
        let first_summer = (0..days)
            .find(|d| p.dates[*d].season().index() == 2)
            .unwrap();
        let end = (first_summer..days)
            .find(|d| p.dates[*d].season().index() != 2)
            .unwrap();
        let a = n.season(&p, first_summer, end);
        assert_eq!(a.season_in_year, 2);
        assert_eq!((a.hdd, a.cdd), (0.0, 0.0));
        // The temperature anomalies of all seasons average out over the normal period.
        let mut sum = 0.0;
        let mut from = 0;
        let mut count = 0;
        for d in 1..=days {
            if d == days || p.dates[d].season() != p.dates[from].season() {
                sum += n.season(&p, from, d).temp_k * (d - from) as f64;
                count += d - from;
                from = d;
            }
        }
        assert!((sum / count as f64).abs() < 1e-6, "{}", sum / count as f64);
        // Warm the winter after the start by 2 K: warmer, fewer heating degree days.
        let winter = (0..days)
            .find(|d| p.dates[*d].season().index() == 0 && p.dates[*d].year == 1995)
            .unwrap();
        let winter_end = (winter..days)
            .find(|d| p.dates[*d].season().index() != 0)
            .unwrap();
        let before = n.season(&p, winter, winter_end);
        let units = p.units();
        for d in winter..winter_end {
            for u in 0..units {
                let i = (d * units + u) * VARIABLES;
                p.forcing[i + 1] += 2.0;
                p.forcing[i + 2] += 2.0;
            }
        }
        let after = n.season(&p, winter, winter_end);
        assert!((after.temp_k - before.temp_k - 2.0).abs() < 1e-4);
        assert!(
            after.hdd < -1.5 * (winter_end - winter) as f64,
            "{}",
            after.hdd
        );
        // A day after the record has the normal as reference.
        let short = WeatherNormals::new(&p, winter, &[1.0, 1.0, 1.0], 1990, 1994);
        let s = short.season(&p, winter, winter_end);
        let normal_days = (winter_end - winter) as f64 * short.normal_hdd_day[0];
        let own: f64 = (winter..winter_end)
            .map(|d| short.degree_days(&p, d).0)
            .sum();
        assert!((s.hdd - (own - normal_days)).abs() < 1e-6);
    }

    /// The degree days at home leave out the units abroad; a package without any keeps one set of normals.
    #[test]
    fn the_country_has_normals_of_its_own() {
        let mut p = crate::climate_game::tests::package();
        let units = p.units();
        let day = p.dates.partition_point(|d| d.month < 7);
        for (u, t) in [30.0, 10.0, 10.0].into_iter().enumerate() {
            let i = (day * units + u) * VARIABLES;
            p.forcing[i + 1] = t;
            p.forcing[i + 2] = t;
        }
        let days = p.dates.len();
        let normals = || WeatherNormals::new(&p, days, &[1.0, 1.0, 1.0], 1990, 1994);
        let split = normals().with_home(&p, |u| u == 0, (1990, 1994));
        assert!((split.degree_days(&p, day).1 - 3.0).abs() < 1e-6);
        assert!((split.home().degree_days(&p, day).1 - 9.0).abs() < 1e-6);
        assert!(split.home().record_cdd(&p, p.dates[day].year) >= Some(9.0));
        let whole = normals().with_home(&p, |_| true, (1990, 1994));
        assert_eq!(whole.home(), &whole);
    }

    #[test]
    fn degree_days_follow_the_eurostat_definition() {
        assert_eq!(hdd(10.0), 8.0);
        assert_eq!(hdd(15.0), 3.0);
        assert_eq!(hdd(15.5), 0.0);
        assert_eq!(cdd(23.9), 0.0);
        assert_eq!(cdd(24.0), 3.0);
        assert_eq!(cdd(26.0), 5.0);
    }
}
