//! What is usual: the water of every unit in an average winter, spring, summer and autumn of a
//! reference period.
//!
//! The run of the hydrology over the record that gives the flood statistics
//! ([`crate::game::Game::simulated_annual_maxima`]) also adds up the ledgers of its seasons. It runs
//! with the model as it stands at the campaign start: the same land, the lakes and dams of the start
//! year, no water use. A season of the game compared with it therefore differs by its weather, by
//! what the country takes from its waters, and by what was built or changed since.
//!
//! The period is `[normal]` of `regions/common/actions.toml`. The sums are kept as rows of numbers
//! in a second file beside the flood record, with the same key (`flood_cache.rs`).

use serde::{Deserialize, Serialize};
use upstream_sim::{
    basin::{Basin, BasinDay},
    water_balance::{UnitLedger, UnitStores, UnitWater},
};

use crate::calendar::{Date, Season};

/// The reference period, season years (a winter counts to the year of its January).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub first_year: i32,
    pub last_year: i32,
}

/// Fewest years of the period the record must hold; with fewer the whole record is the reference.
const MIN_YEARS: i32 = 10;

impl Period {
    /// The period of `regions/common/actions.toml` (read here, not with the other tables of
    /// `water.rs`: that file is exporter code, and the packages do not depend on the period).
    pub fn of_tables() -> Self {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            normal: Period,
        }
        toml::from_str::<File>(include_str!("../../../../regions/common/actions.toml"))
            .expect("regions/common/actions.toml is valid")
            .normal
    }

    /// This period, or the years `first..=last` of a record that holds too little of it.
    pub fn within(self, first: i32, last: i32) -> Self {
        let shared = self.last_year.min(last) - self.first_year.max(first) + 1;
        if shared >= MIN_YEARS {
            self
        } else {
            Self {
                first_year: first,
                last_year: last,
            }
        }
    }
}

impl Default for Period {
    /// The climate normal the World Meteorological Organization keeps as the reference for
    /// long-term climate change (WMO-No. 1203, 2017, section 2).
    fn default() -> Self {
        Self {
            first_year: 1961,
            last_year: 1990,
        }
    }
}

/// Sums of the four seasons over the reference period.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Normals {
    pub period: Option<Period>,
    /// Seasons found in the record, per season of the year.
    pub count: [usize; 4],
    /// Sums per season of the year (empty without any); `days` counts all their days.
    sums: Vec<UnitLedger>,
}

impl Normals {
    /// Whether every season of the year has at least one sample for `units` units.
    pub fn complete(&self, units: usize) -> bool {
        self.sums.len() == 4
            && self.count.iter().all(|n| *n > 0)
            && self.sums.iter().all(|s| s.units() == units)
    }

    /// The usual water of `season` over `days` days; `None` when the record has none.
    pub fn season(&self, season: Season, days: usize) -> Option<UnitLedger> {
        self.sums
            .get(season.index())
            .filter(|s| s.days > 0)
            .map(|s| s.at_length(days))
    }

    /// Mean outflow of every unit over the seasons of the period, m3/s: what the game's own
    /// hydrology gives at each reach. `None` when the record has no whole season or not `units`
    /// units.
    pub fn mean_outflow_m3s(&self, units: usize) -> Option<Vec<f64>> {
        if !self.complete(units) {
            return None;
        }
        let days: usize = self.sums.iter().map(|s| s.days).sum();
        let seconds = days.max(1) as f64 * 86_400.0;
        Some(
            (0..units)
                .map(|u| self.sums.iter().map(|s| s.flows[u].outflow).sum::<f64>() / seconds)
                .collect(),
        )
    }

    /// The sums as rows of numbers for the cache file.
    pub fn to_rows(&self) -> Vec<Vec<f64>> {
        let p = self.period.unwrap_or_default();
        let mut head = vec![f64::from(p.first_year), f64::from(p.last_year)];
        head.extend(self.count.iter().map(|n| *n as f64));
        head.extend((0..4).map(|k| self.sums.get(k).map_or(0.0, |s| s.days as f64)));
        let mut rows = vec![head];
        for s in &self.sums {
            for (f, c) in s.flows.iter().zip(&s.change) {
                let mut row = f.to_list().to_vec();
                row.extend(c.to_list());
                rows.push(row);
            }
        }
        rows
    }

    /// [`Normals::to_rows`] backwards; `None` when the rows do not fit `units` units.
    pub fn from_rows(rows: &[Vec<f64>], units: usize) -> Option<Self> {
        let (head, rest) = rows.split_first()?;
        if head.len() != 10 || units == 0 {
            return None;
        }
        let period = Some(Period {
            first_year: head[0] as i32,
            last_year: head[1] as i32,
        });
        // A record without a whole season.
        if rest.is_empty() {
            return Some(Self {
                period,
                ..Self::default()
            });
        }
        if rest.len() != 4 * units {
            return None;
        }
        if rest
            .iter()
            .any(|r| r.len() != UnitWater::LEN + UnitStores::LEN)
        {
            return None;
        }
        Some(Self {
            period,
            count: std::array::from_fn(|k| head[2 + k] as usize),
            sums: rest
                .chunks(units)
                .zip(&head[6..])
                .map(|(rows, days)| {
                    let (flows, change) = rows
                        .iter()
                        .map(|r| {
                            let (f, c) = r.split_at(UnitWater::LEN);
                            (UnitWater::from_list(f), UnitStores::from_list(c))
                        })
                        .unzip();
                    UnitLedger::from_parts(*days as usize, flows, change)
                })
                .collect(),
        })
    }
}

/// Adds up the seasons of a run over the record.
pub struct Collector {
    period: Period,
    open: Option<(Season, UnitLedger)>,
    out: Normals,
}

impl Collector {
    pub fn new(period: Period) -> Self {
        Self {
            period,
            open: None,
            out: Normals {
                period: Some(period),
                count: [0; 4],
                sums: vec![UnitLedger::default(); 4],
            },
        }
    }

    /// Call before the step of `date`: closes a finished season and opens the next one.
    pub fn before_day(&mut self, date: Date, basin: &mut Basin) {
        let starts = date.day == 1 && date.month == date.season().first_month();
        if !starts {
            return;
        }
        self.close(basin);
        let year = date.season_year();
        basin.record_units = (self.period.first_year..=self.period.last_year).contains(&year);
        if basin.record_units {
            self.open = Some((date.season(), UnitLedger::open(basin)));
        }
    }

    /// Call after the step.
    pub fn after_day(&mut self, day: &BasinDay) {
        if let Some((_, ledger)) = self.open.as_mut() {
            ledger.add_day(&day.units);
        }
    }

    fn close(&mut self, basin: &Basin) {
        if let Some((season, mut ledger)) = self.open.take() {
            ledger.finish(basin);
            self.out.count[season.index()] += 1;
            self.out.sums[season.index()].then(&ledger);
        }
    }

    /// The sums; a season the record cuts off at its end does not count.
    pub fn finish(mut self) -> Normals {
        if self.out.count.contains(&0) {
            (self.out.count, self.out.sums) = ([0; 4], Vec::new());
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_outflow_is_the_water_of_all_seasons_over_their_days() {
        // Two units, 90 days in every season; the first unit carries 2, 4, 6 and 8 m3/s.
        let mut rows = vec![vec![
            1961.0, 1990.0, 1.0, 1.0, 1.0, 1.0, 90.0, 90.0, 90.0, 90.0,
        ]];
        for season in 1..=4 {
            for flow in [2.0 * f64::from(season), 1.0] {
                let water = UnitWater {
                    outflow: flow * 90.0 * 86_400.0,
                    ..UnitWater::default()
                };
                let mut row = water.to_list().to_vec();
                row.extend(UnitStores::default().to_list());
                rows.push(row);
            }
        }
        let normals = Normals::from_rows(&rows, 2).unwrap();
        let mean = normals.mean_outflow_m3s(2).unwrap();
        assert!((mean[0] - 5.0).abs() < 1e-9 && (mean[1] - 1.0).abs() < 1e-9);
        assert_eq!(normals.mean_outflow_m3s(3), None);
        assert_eq!(Normals::default().mean_outflow_m3s(2), None);
    }
}
