//! Avalanches by unit and day (`docs/research/avalanche.md`, sections 30 and 31), for information, and the days on which avalanches can damage the works
//! of a unit (sections 35 and 36).
//!
//! 1. **Rate** of a unit and day: the expected number of days with an avalanche that a cadastre would record. It is the geometric mean of a log-linear
//!    law and of boosted trees, both fitted offline to the event cadastre and read from a table of the region.
//! 2. **Clusters**: gamma factors with mean 1 for the winter, for five days in the country and for five days in a group of warning regions.
//! 3. **Draw**: from the seed, the unit and the day, never from a running stream.
//!
//! **Damages** have a law of the same form, fitted to the avalanches that damaged roads. A unit has such a day when the rate reaches a limit; the limit
//! gives as many days as the snowfall rule of `crate::hazards` in the same months. Nothing is drawn here: the hazards draw what is hit.
//!
//! The laws need the weather of 30 days. [`Events::step`] therefore gives nothing until it has seen a bare summer day.

use std::collections::BTreeMap;

use rayon::prelude::*;

use super::danger::RegionMeans;
use super::release::{Gumbel, STORM_DAYS, day_number, gamma, uniform};
use super::{Cell, DayOf, fast};

/// Days of snowfall and wetness that a unit remembers, with the day itself, and days of the rest.
const LONG: usize = 31;
const SHORT: usize = 4;
/// Smallest chance in a year of a snowfall sum that the law tells apart.
const LEAST_CHANCE: f64 = 1e-4;
/// Range of the logarithm of a rate.
const RANGE: (f64, f64) = (-30.0, 2.0);

/// A node of a tree: up to the limit it goes to the first of `next`. A leaf holds its value in `limit` and leads to itself.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Node {
    limit: f64,
    feature: u32,
    next: [u32; 2],
}

/// The nodes of all trees one after the other, and the first node of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Forest {
    nodes: Vec<Node>,
    roots: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct ForestTable {
    pub base: f64,
    pub trees: Vec<Vec<Vec<f64>>>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct LineTable {
    pub base: f64,
    /// Exponent of the release terrain.
    pub area: f64,
    /// Mean, standard deviation and weight by feature.
    pub features: BTreeMap<String, [f64; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct Variances {
    pub winter: f64,
    pub storm: f64,
    pub group: f64,
}

/// The fitted law, as the fit wrote it (`pipeline/avalanche_forest.py`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Law {
    pub line: LineTable,
    pub tree_features: Vec<String>,
    pub forest: ForestTable,
    pub variance: Variances,
}

/// `[events]` of the `avalanche.toml` of a region.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventParams {
    /// File of the [`Law`] beside it.
    pub law: String,
    /// Units with less release terrain give none, km2.
    pub min_unit_km2: f64,
    /// Release terrain at which the area counts as one, km2.
    pub area_km2: f64,
    /// Exponent of the release terrain in the trees.
    pub tree_area: f64,
}

/// `[works]` of the `avalanche.toml` of a region: the days on which avalanches can damage works.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksParams {
    /// File of the [`Law`] beside it.
    pub law: String,
    /// Rate from which a day counts.
    pub limit: f64,
    /// Days after such a day without another one in the unit.
    pub quiet_days: u8,
}

#[derive(Clone, Debug, PartialEq)]
struct Unit {
    unit: usize,
    /// Cells with their share of the release terrain.
    cells: Vec<(usize, f64)>,
    km2: f64,
    group: usize,
    /// Largest snowfall sums of a winter over 3, 15 and 30 days.
    sums: [Gumbel; 3],
}

/// What a unit remembers, the newest day last; single precision keeps the saves small.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Past {
    snow: [f32; LONG],
    wet_worst: [f32; LONG],
    rain: [f32; SHORT],
    drift: [f32; SHORT],
    depth: [f32; SHORT],
    air_c: [f32; SHORT],
}

impl Past {
    pub(super) fn add(&mut self, m: &RegionMeans) {
        fn push(days: &mut [f32], x: f64) {
            days.rotate_left(1);
            days[days.len() - 1] = x as f32;
        }
        push(&mut self.snow, m.new_snow);
        push(&mut self.wet_worst, m.wet_worst);
        push(&mut self.rain, m.rain);
        push(&mut self.drift, m.drift);
        push(&mut self.depth, m.depth);
        push(&mut self.air_c, m.air_c);
    }
}

/// Sum of the last n days.
fn total(days: &[f32], n: usize) -> f64 {
    days[days.len() - n..].iter().map(|x| f64::from(*x)).sum()
}

/// The value n days ago.
fn ago(days: &[f32], n: usize) -> f64 {
    f64::from(days[days.len() - 1 - n])
}

/// The geometric mean of a log-linear law and of trees.
#[derive(Clone, Debug)]
struct Rate {
    /// Constants of the two laws by unit.
    base: Vec<[f64; 2]>,
    /// Position in the features, mean, standard deviation and weight.
    terms: Vec<(usize, [f64; 3])>,
    trees: Forest,
}

/// What a day brings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fallen {
    /// Units with an avalanche.
    pub units: Vec<usize>,
    /// Units whose works an avalanche can damage, and their snowfall of three days, mm.
    pub works: Vec<(usize, f64)>,
}

/// Law, memory and draws of the units of a country.
#[derive(Clone, Debug)]
pub struct Events {
    months: Vec<u32>,
    seed: u64,
    variance: Variances,
    law: Rate,
    /// Law of the damages, its limit and its days of quiet.
    works: Option<(Rate, f64, u8)>,
    units: Vec<Unit>,
    /// Memory by unit.
    past: Vec<Past>,
    /// A bare summer day was seen, so the memory is whole.
    ready: bool,
    /// Days since the last damage by unit; empty: long ago everywhere.
    since: Vec<u8>,
}

crate::snapshot! { Events {
    saved { past: Vec<Past>, ready: bool, #[serde(default)] since: Vec<u8> }
    fixed { months, seed, variance, law, works, units }
} }

/// Names of the features, in the order of [`features`].
pub(super) const FEATURES: [&str; 43] = [
    "new_snow",
    "snow_y",
    "snow_3d",
    "snow_7d",
    "snow_15d",
    "snow_30d",
    "drift",
    "drift_3d",
    "rain_3d",
    "natural_worst",
    "natural_mean",
    "skier_worst",
    "skier_mean",
    "persistent",
    "natural_share",
    "weak_load",
    "crack",
    "crack_worst",
    "wet",
    "wet_worst",
    "wetting_worst",
    "wet_old",
    "depth",
    "old_depth",
    "air_c",
    "warming_3d",
    "day",
    "t3",
    "t15",
    "t30",
    "l1",
    "l3",
    "l30",
    "ld",
    "season_sin",
    "season_cos",
    "rr",
    "ts",
    "tl",
    "mean_t3",
    "mean_t15",
    "mean_t30",
    "mean_snow_3d",
];
/// Place of `snow_3d`.
const SNOW_3D: usize = 2;
/// Places of `t3`, `t15`, `t30` and `snow_3d`, and of their means over the country.
const COUNTRY: [(usize, usize); 4] = [(27, 39), (28, 40), (29, 41), (2, 42)];

/// The numbers of a unit; the means of the country are still 0.
pub(super) fn features(
    day_of_year: u32,
    m: &RegionMeans,
    past: &Past,
    sums: &[Gumbel; 3],
) -> [f64; FEATURES.len()] {
    let snow = |n: usize| total(&past.snow, n);
    let rain = total(&past.rain, 3);
    let wettest = |n: usize| {
        let days = (1..=n).map(|k| ago(&past.wet_worst, k));
        days.fold(0.0, f64::max)
    };
    let ln1 = |x: f64| fast::ln(1.0 + x);
    let period = |g: &Gumbel, n: usize| {
        let z = ((snow(n) - g.location) / g.scale).clamp(-5.0, 50.0);
        let above = 1.0 - fast::exp(-fast::exp(-z));
        -fast::ln(above.max(LEAST_CHANCE))
    };
    let [t3, t15, t30] = [
        period(&sums[0], 3),
        period(&sums[1], 15),
        period(&sums[2], 30),
    ];
    let l3 = ln1(snow(3) / 10.0);
    let angle = 2.0 * std::f64::consts::PI * f64::from(day_of_year) / 365.0;
    [
        m.new_snow,
        ago(&past.snow, 1),
        snow(3),
        snow(7),
        snow(15),
        snow(30),
        m.drift,
        total(&past.drift, 3),
        rain,
        m.natural_worst,
        m.natural_mean,
        m.skier_worst,
        m.skier_mean,
        m.persistent,
        m.natural_share,
        m.weak_load,
        m.crack,
        m.crack_worst,
        m.wet,
        m.wet_worst,
        (m.wet_worst - wettest(5)).max(0.0),
        wettest(30),
        m.depth,
        ago(&past.depth, 3),
        m.air_c,
        m.air_c - ago(&past.air_c, 3),
        // Days since the start of September.
        f64::from((day_of_year + 366 - 245) % 366),
        t3,
        t15,
        t30,
        ln1(m.new_snow / 10.0),
        l3,
        ln1(snow(30) / 50.0),
        ln1(5.0 * m.depth),
        angle.sin(),
        angle.cos(),
        rain.max(0.0).sqrt(),
        t3 * l3,
        t30 * l3,
        0.0,
        0.0,
        0.0,
        0.0,
    ]
}

impl Forest {
    /// Sum of the trees for a row of features.
    pub(super) fn grow(&self, x: &[f64]) -> f64 {
        let value = |root: &u32| {
            let mut at = *root;
            loop {
                let node = &self.nodes[at as usize];
                let next = node.next[usize::from(x[node.feature as usize] > node.limit)];
                if next == at {
                    return node.limit;
                }
                at = next;
            }
        };
        self.roots.iter().map(value).sum()
    }

    /// Adds a tree of the table: a node is `[feature, limit, left, right]`, a leaf `[value]`. Every branch leads forward, so that a walk ends.
    pub(super) fn add(&mut self, rows: &[Vec<f64>], names: &[usize]) -> Result<(), String> {
        let bad = || "events: a tree of the law is broken".to_string();
        let first = self.nodes.len();
        if rows.is_empty() {
            return Err(bad());
        }
        for (k, row) in rows.iter().enumerate() {
            let own = (first + k) as u32;
            let node = match row[..] {
                [value] => Node {
                    limit: value,
                    feature: 0,
                    next: [own; 2],
                },
                [feature, limit, left, right] => {
                    let next = [left as usize, right as usize];
                    if next.iter().any(|n| *n <= k || *n >= rows.len()) {
                        return Err(bad());
                    }
                    Node {
                        limit,
                        feature: *names.get(feature as usize).ok_or_else(bad)? as u32,
                        next: next.map(|n| (first + n) as u32),
                    }
                }
                _ => return Err(bad()),
            };
            if !node.limit.is_finite() {
                return Err(bad());
            }
            self.nodes.push(node);
        }
        self.roots.push(first as u32);
        Ok(())
    }
}

pub(super) fn place(name: &str) -> Result<usize, String> {
    FEATURES
        .iter()
        .position(|f| *f == name)
        .ok_or(format!("events: unknown feature {name}"))
}

impl Rate {
    fn new(law: &Law, params: &EventParams, units: &[Unit]) -> Result<Self, String> {
        let names = law.tree_features.iter().map(|n| place(n));
        let names: Vec<usize> = names.collect::<Result<_, _>>()?;
        let mut trees = Forest::default();
        for t in &law.forest.trees {
            trees.add(t, &names)?;
        }
        let terms = law.line.features.iter().map(|(n, t)| Ok((place(n)?, *t)));
        let terms: Vec<(usize, [f64; 3])> = terms.collect::<Result<_, String>>()?;
        if terms.iter().any(|(_, [_, sd, _])| *sd <= 0.0) {
            return Err("events: a deviation must be positive".into());
        }
        let base = units.iter().map(|u| {
            let area = (u.km2 / params.area_km2).ln();
            [
                law.line.base + law.line.area * area,
                law.forest.base + params.tree_area * area,
            ]
        });
        Ok(Self {
            base: base.collect(),
            terms,
            trees,
        })
    }

    /// Expected days of a unit from its features.
    fn of(&self, unit: usize, x: &[f64]) -> f64 {
        let [line, forest] = self.base[unit];
        let terms = self.terms.iter();
        let line = line
            + terms
                .map(|(k, [mean, sd, w])| w * (x[*k] - mean) / sd)
                .sum::<f64>();
        let forest = forest + self.trees.grow(x);
        let cut = |e: f64| e.clamp(RANGE.0, RANGE.1);
        fast::exp(0.5 * (cut(line) + cut(forest)))
    }
}

impl Events {
    pub const FILE: &'static str = "event_units.csv";
    pub const UNITS: &'static str =
        "unit,group,snow_3d_mm,scale_3d_mm,snow_15d_mm,scale_15d_mm,snow_30d_mm,scale_30d_mm";

    /// `months` of [`super::Params`], `cells` of [`super::Avalanches::cells`] and the text of [`Events::FILE`].
    pub fn new(
        params: &EventParams,
        law: &Law,
        months: &[u32],
        cells: &[Cell],
        text: &str,
        seed: u64,
    ) -> Result<Self, String> {
        let mut lines = text.lines();
        if lines.next() != Some(Self::UNITS) {
            return Err(format!(
                "{}: the header must be {}",
                Self::FILE,
                Self::UNITS
            ));
        }
        let (mut units, mut groups): (Vec<Unit>, Vec<String>) = (Vec::new(), Vec::new());
        for line in lines {
            let bad = || format!("{}: {line}", Self::FILE);
            let row: Vec<&str> = line.split(',').collect();
            let [unit, group, numbers @ ..] = &row[..] else {
                return Err(bad());
            };
            let unit: usize = unit.parse().map_err(|_| bad())?;
            let v: Vec<f64> = numbers
                .iter()
                .map(|x| x.parse().ok().filter(|x: &f64| x.is_finite()))
                .collect::<Option<_>>()
                .ok_or_else(bad)?;
            let [a, sa, b, sb, c, sc] = v[..] else {
                return Err(bad());
            };
            let sums = [(a, sa), (b, sb), (c, sc)];
            if sums.iter().any(|s| s.1 <= 0.0)
                || units.last().is_some_and(|u: &Unit| u.unit >= unit)
            {
                return Err(bad());
            }
            let own: Vec<(usize, f64)> = cells
                .iter()
                .enumerate()
                .filter(|(_, c)| c.unit == unit)
                .map(|(k, c)| (k, c.release_km2.iter().sum()))
                .collect();
            let km2: f64 = own.iter().map(|c| c.1).sum();
            // Units abroad have no group and no law.
            if km2 <= params.min_unit_km2 || *group == "none" {
                continue;
            }
            let group = groups.iter().position(|g| g == group).unwrap_or_else(|| {
                groups.push(group.to_string());
                groups.len() - 1
            });
            units.push(Unit {
                unit,
                cells: own.iter().map(|(k, a)| (*k, a / km2)).collect(),
                km2,
                group,
                sums: sums.map(|(location, scale)| Gumbel { location, scale }),
            });
        }
        Ok(Self {
            months: months.to_vec(),
            seed,
            variance: law.variance,
            law: Rate::new(law, params, &units)?,
            works: None,
            past: vec![Past::default(); units.len()],
            units,
            ready: false,
            since: Vec::new(),
        })
    }

    /// With the law of the damages.
    pub fn with_works(
        mut self,
        params: &EventParams,
        works: &WorksParams,
        law: &Law,
    ) -> Result<Self, String> {
        if works.limit.is_nan() || works.limit <= 0.0 {
            return Err("works: the limit must be positive".into());
        }
        let rate = Rate::new(law, params, &self.units)?;
        self.works = Some((rate, works.limit, works.quiet_days));
        Ok(self)
    }

    /// Whether the damages have a law.
    pub fn has_works(&self) -> bool {
        self.works.is_some()
    }

    /// Months of the laws.
    pub fn months(&self) -> &[u32] {
        &self.months
    }

    /// Units with a law, in the order of [`Events::rates`].
    pub fn units(&self) -> impl Iterator<Item = usize> + '_ {
        self.units.iter().map(|u| u.unit)
    }

    /// Whether the memory is whole, so that days can have avalanches.
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// The slopes are bare: the memory begins anew and is whole.
    pub fn begin(&mut self) {
        self.past.fill(Past::default());
        self.since.clear();
        self.ready = true;
    }

    /// Remembers the day and gives the features of every unit; none outside the winter months. `means` holds the cells of the day (none in summer).
    /// Expected days of every unit by the law of the avalanches and by that of the damages (zero without it).
    fn of(&self, rows: &[[f64; FEATURES.len()]]) -> Vec<[f64; 2]> {
        let works = self.works.as_ref().map(|w| &w.0);
        rows.par_iter()
            .enumerate()
            .with_min_len(64)
            .map(|(u, x)| [self.law.of(u, x), works.map_or(0.0, |w| w.of(u, x))])
            .collect()
    }

    fn rows(&mut self, day: DayOf, means: &[RegionMeans]) -> Vec<[f64; FEATURES.len()]> {
        if means.is_empty() {
            self.begin();
            return Vec::new();
        }
        let winter = self.months.contains(&day.month);
        let mut rows = Vec::with_capacity(self.units.len());
        for (u, past) in self.units.iter().zip(&mut self.past) {
            let m = RegionMeans::mix(u.cells.iter().map(|(c, w)| (*w, &means[*c])));
            past.add(&m);
            if winter {
                rows.push(features(day.day_of_year, &m, past, &u.sums));
            }
        }
        let all: f64 = self.units.iter().map(|u| u.km2).sum();
        for (from, to) in COUNTRY {
            let sum = self.units.iter().zip(&rows).map(|(u, x)| u.km2 * x[from]);
            let mean = sum.sum::<f64>() / all.max(1e-9);
            rows.iter_mut().for_each(|x| x[to] = mean);
        }
        rows
    }

    /// Expected days with an avalanche and with a damage in every unit, without the clusters; 0 outside the winter months, no damages without their law.
    pub fn rates(&mut self, day: DayOf, means: &[RegionMeans]) -> [Vec<f64>; 2] {
        let rows = self.rows(day, means);
        if rows.is_empty() {
            let none = vec![0.0; self.units.len()];
            return [none.clone(), none];
        }
        let (events, works) = self.of(&rows).into_iter().map(Into::into).unzip();
        [events, works]
    }

    /// The avalanches of a day.
    pub fn step(&mut self, day: DayOf, means: &[RegionMeans]) -> Fallen {
        let rows = self.rows(day, means);
        if rows.is_empty() || !self.ready {
            return Fallen::default();
        }
        let v = self.variance;
        let winter = (day.year + i32::from(day.month >= 9)) as u64;
        let storm = day_number(day).div_euclid(STORM_DAYS) as u64;
        let common =
            gamma(self.seed, &[11, winter], v.winter) * gamma(self.seed, &[12, storm], v.storm);
        let mut groups: BTreeMap<usize, f64> = BTreeMap::new();
        let mut out = Fallen::default();
        let rates = self.of(&rows);
        for (u, [rate, _]) in self.units.iter().zip(&rates) {
            let own = *groups
                .entry(u.group)
                .or_insert_with(|| gamma(self.seed, &[13, storm, u.group as u64], v.group));
            let chance = 1.0 - fast::exp(-rate * common * own);
            if uniform(self.seed, &[14, u.unit as u64, day_number(day) as u64]) < chance {
                out.units.push(u.unit);
            }
        }
        if let Some((_, limit, quiet)) = &self.works {
            self.since.resize(self.units.len(), u8::MAX);
            let of_unit = self.units.iter().zip(&rows).zip(&rates);
            for (((u, x), [_, rate]), since) in of_unit.zip(&mut self.since) {
                if *rate >= *limit && *since >= *quiet {
                    out.works.push((u.unit, x[SNOW_3D]));
                    *since = 0;
                } else {
                    *since = since.saturating_add(1);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Snapshot;

    fn law() -> Law {
        Law {
            line: LineTable {
                base: -3.0,
                area: 1.0,
                features: BTreeMap::from([("l3".to_string(), [0.0, 1.0, 1.0])]),
            },
            tree_features: vec!["snow_3d".into(), "mean_snow_3d".into()],
            forest: ForestTable {
                base: -3.0,
                trees: vec![vec![
                    vec![0.0, 30.0, 1.0, 2.0],
                    vec![0.0],
                    vec![1.0, 40.0, 3.0, 4.0],
                    vec![1.0],
                    vec![2.0],
                ]],
            },
            variance: Variances {
                winter: 0.5,
                storm: 0.5,
                group: 0.5,
            },
        }
    }

    fn events(law: &Law) -> Result<Events, String> {
        let params = EventParams {
            law: String::new(),
            min_unit_km2: 1.0,
            area_km2: 4.0,
            tree_area: 1.0,
        };
        let cell = |unit, km2| Cell {
            unit,
            band: 0,
            height_m: 2000.0,
            crest_wind: 4.0,
            release_km2: [km2; 4],
        };
        let cells = [cell(0, 1.0), cell(2, 0.1), cell(5, 3.0), cell(7, 3.0)];
        let sums = "40,10,100,30,150,40";
        let text = format!(
            "{}\n0,A,{sums}\n2,A,{sums}\n5,B,{sums}\n7,none,{sums}\n",
            Events::UNITS
        );
        Events::new(&params, law, &[1, 2], &cells, &text, 7)
    }

    fn day(k: u32) -> DayOf {
        DayOf {
            year: 2001,
            month: 1,
            day_of_year: 1 + k,
        }
    }

    fn snow(mm: [f64; 2]) -> Vec<RegionMeans> {
        let m = |new_snow| RegionMeans {
            new_snow,
            ..RegionMeans::default()
        };
        vec![m(mm[0]), m(0.0), m(mm[1]), m(0.0)]
    }

    #[test]
    fn the_rate_is_the_geometric_mean_of_both_laws() {
        let mut e = events(&law()).unwrap();
        // Too little terrain in unit 2, no group for unit 7.
        assert_eq!(e.units().collect::<Vec<_>>(), [0, 5]);
        e.rates(day(0), &[]);
        let calm = e.rates(day(0), &snow([0.0, 0.0]))[0].clone();
        assert!((calm[0] - (-3f64).exp()).abs() < 1e-9);
        assert!((calm[1] / calm[0] - 3.0).abs() < 1e-9);
        // 40 mm in unit 0 alone: a mean of 10 mm over 4 and 12 km2, so the second branch stays left.
        let one = e.rates(day(1), &snow([40.0, 0.0]))[0].clone();
        assert!((one[0] - (-3.0 + 0.5 * (5f64.ln() + 1.0)).exp()).abs() < 1e-9);
        // 80 and 60 mm in three days: both branches right.
        let both = e.rates(day(2), &snow([40.0, 60.0]))[0].clone();
        assert!((both[0] - (-3.0 + 0.5 * (9f64.ln() + 2.0)).exp()).abs() < 1e-9);
        // No avalanche in other months, and summer forgets.
        let march = DayOf { month: 3, ..day(3) };
        assert_eq!(e.rates(march, &snow([90.0, 90.0]))[0], [0.0, 0.0]);
        e.rates(day(4), &[]);
        assert_eq!(e.rates(day(5), &snow([0.0, 0.0]))[0], calm);
    }

    #[test]
    fn a_broken_law_is_refused() {
        let mut back = law();
        back.forest.trees[0][2] = vec![1.0, 40.0, 0.0, 4.0];
        assert!(events(&back).unwrap_err().contains("tree"));
        let mut name = law();
        name.tree_features[0] = "moon".into();
        assert!(events(&name).unwrap_err().contains("moon"));
    }

    #[test]
    fn avalanches_come_as_often_as_the_rate() {
        let mut e = events(&law()).unwrap();
        e.rates(day(0), &[]);
        let (mut n, mut expected) = (0.0, 0.0);
        for year in 1..6000 {
            for k in 0..5 {
                let d = DayOf { year, ..day(k) };
                expected += e.clone().rates(d, &snow([0.0, 0.0]))[0].iter().sum::<f64>();
                n += e.step(d, &snow([0.0, 0.0])).units.len() as f64;
            }
        }
        // A little fewer: at most one a day and unit.
        assert!((0.80..1.02).contains(&(n / expected)), "{n} {expected}");
    }

    #[test]
    fn nothing_before_a_summer_and_a_restored_state_draws_the_same() {
        let mut much = law();
        (much.line.base, much.forest.base) = (0.0, 0.0);
        let mut a = events(&much).unwrap();
        for k in 0..20 {
            assert_eq!(a.step(day(k), &snow([50.0, 50.0])), Fallen::default());
            assert!(!a.ready());
        }
        a.step(day(20), &[]);
        for k in 20..30 {
            a.step(day(k), &snow([f64::from(k), 5.0]));
        }
        let bytes = rmp_serde::to_vec_named(&a.capture()).unwrap();
        let mut b = events(&much).unwrap();
        b.restore(rmp_serde::from_slice(&bytes).unwrap()).unwrap();
        let mut n = 0;
        for k in 30..58 {
            let m = snow([f64::from(k % 7) * 10.0, 20.0]);
            let drawn = a.step(day(k), &m);
            assert_eq!(drawn, b.step(day(k), &m));
            n += drawn.units.len();
        }
        assert!(n > 10);
    }

    #[test]
    fn works_are_hit_from_the_limit_on_and_then_not_for_two_days() {
        let params = EventParams {
            law: String::new(),
            min_unit_km2: 1.0,
            area_km2: 4.0,
            tree_area: 1.0,
        };
        let rule = WorksParams {
            law: String::new(),
            limit: (-3.0 + 0.5 * (5f64.ln() + 1.0)).exp() * 0.999,
            quiet_days: 2,
        };
        let plain = events(&law()).unwrap();
        assert!(!plain.has_works());
        let mut e = plain.clone().with_works(&params, &rule, &law()).unwrap();
        // Nothing before a summer.
        assert_eq!(e.step(day(0), &snow([90.0, 0.0])), Fallen::default());
        e.step(day(0), &[]);
        // 40 mm a day in unit 0: from the first day on, then every third.
        let of = |e: &mut Events, k: u32| e.step(day(k), &snow([40.0, 0.0])).works;
        let got: Vec<_> = (1..=7).map(|k| of(&mut e, k)).collect();
        let hit = |mm: f64| vec![(0, mm)];
        assert_eq!(got[0], hit(40.0));
        assert_eq!((&got[3], &got[6]), (&hit(120.0), &hit(120.0)));
        assert!([1, 2, 4, 5].iter().all(|k| got[*k].is_empty()));
        // A restored state keeps the quiet days, an old one without them has none.
        let bytes = rmp_serde::to_vec_named(&e.capture()).unwrap();
        let mut b = plain.clone().with_works(&params, &rule, &law()).unwrap();
        b.restore(rmp_serde::from_slice(&bytes).unwrap()).unwrap();
        assert!(of(&mut b, 8).is_empty());
        b.since.clear();
        assert_eq!(of(&mut b, 9).len(), 1);
        // The law of the damages changes no avalanche.
        let mut p = plain;
        p.step(day(0), &[]);
        e.step(day(0), &[]);
        for k in 1..60 {
            let m = snow([f64::from(k % 5) * 9.0, 30.0]);
            assert_eq!(p.step(day(k), &m).units, e.step(day(k), &m).units);
        }
        let wrong = WorksParams { limit: 0.0, ..rule };
        assert!(
            events(&law())
                .unwrap()
                .with_works(&params, &wrong, &law())
                .is_err()
        );
    }
}
