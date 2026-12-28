//! Renewal works on the lines in use (`docs/research/transport.md`, sections 26 and 27): which body lets which works, where, how large and how long.
//!
//! Each kind of line (main road, other road, railway) has a table of its own in the region; a kind without a table has no works, because its
//! test failed or could not be made. A body lets contracts at a rate for every km of its lines, on some lines more often than on others. The size
//! follows a lognormal distribution above a least value, the days one that grows with the size. Place, number, size, days and payer were tested on
//! contracts that the fit had not seen; the slower traffic at a site was not.
//!
//! **No new money.** The contracts are a part of the maintenance that the bodies pay anyway, so nothing is charged to a budget here. The freight
//! pays for the longer time at the sites ([`super::effect`]).
//!
//! **Opt-in.** Only with `enabled` in the region's `transport_works.toml`. Without it nothing is drawn or saved.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::super::rules::Sourced;
use super::effect::SEASON_DAYS;
use super::graph::{Graph, Link, Mode};
use crate::rng;

/// `transport_works.toml` of a region.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksRules {
    pub enabled: bool,
    /// Share of the contracts that begin in winter, spring, summer and autumn.
    pub begin: Sourced<[f64; 4]>,
    /// Days of traffic at the site in these seasons, against the mean.
    pub site_season: Sourced<[f64; 4]>,
    pub main_road: Option<BodyRules>,
    pub other_road: Option<BodyRules>,
    pub rail: Option<BodyRules>,
}

/// Works that one body, or one kind of body, lets on its lines.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyRules {
    /// Name of the body; empty: the state in which the line lies.
    pub payer: Sourced<String>,
    /// Contracts a year for a km of line.
    pub per_km: Sourced<f64>,
    /// Factor on `per_km` by the id of the link; 1 on a link without one.
    pub by_link: Option<Sourced<BTreeMap<String, f64>>>,
    /// Lognormal distribution of the value, prices of 2024: median and spread of the logarithm of the whole distribution, cut at the least and
    /// the largest value, million EUR.
    pub size: Sourced<Size>,
    /// Median of the days of a contract, spread of their logarithm at equal size, and the exponent of the size.
    pub days: Sourced<[f64; 3]>,
    /// Km of a site: median, spread of the logarithm, most.
    pub site_km: Sourced<[f64; 3]>,
    /// Part of the days of the contract on which the site takes room from the traffic.
    pub site_days: Sourced<f64>,
    /// Speed of the freight at the site, share of the usual one.
    pub speed: Sourced<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub median: f64,
    pub spread: f64,
    pub least: f64,
    pub most: f64,
}

/// Works on a link; days as in [`super::closures::ClosureState`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Work {
    pub link: u16,
    /// Code of the state in which the site lies; 0 on a line between two junctions, which no state keeps.
    pub state: u32,
    pub from: f64,
    pub until: f64,
    /// Value of the contract, million EUR in prices of 2024.
    pub meur: f64,
    pub km: f64,
}

/// Works that ran in a season, for the report.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkSite {
    #[serde(flatten)]
    pub work: Work,
    /// Let in this season, not before.
    pub new: bool,
    /// Days that the contract runs after the end of the season.
    pub days_left: f64,
    /// Cost of the longer time of the freight, million EUR in the size of the economy of the season, with the transit.
    pub extra_meur: f64,
}

/// Seasons before the first one from which works may still run.
const LEAD: i32 = 16;

/// Reads the rules of a region (empty text = none) and checks what the code relies on.
pub fn parse(text: &str) -> Result<Option<WorksRules>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    let r: WorksRules = toml::from_str(text).map_err(|e| format!("transport_works.toml: {e}"))?;
    let body = |b: &BodyRules| {
        let (s, d, k) = (&b.size.value, &b.days.value, &b.site_km.value);
        b.per_km.value >= 0.0
            && b.by_link
                .iter()
                .all(|f| f.value.values().all(|x| *x >= 0.0))
            && 0.0 < s.median
            && s.spread > 0.0
            && 0.0 < s.least
            && s.least < s.most
            && d[0] > 0.0
            && k[0] > 0.0
            && (0.0..=1.0).contains(&b.site_days.value)
            && 0.0 < b.speed.value
            && b.speed.value <= 1.0
    };
    let shares = &r.begin.value;
    let good = [&r.main_road, &r.other_road, &r.rail]
        .into_iter()
        .flatten()
        .all(body)
        && shares.iter().all(|x| *x >= 0.0)
        && (shares.iter().sum::<f64>() - 1.0).abs() < 1e-6
        && r.site_season.value.iter().all(|x| *x >= 0.0);
    match good {
        true if r.enabled => Ok(Some(r)),
        true => Ok(None),
        false => Err(
            "transport_works.toml: a value is out of its range, or `begin` does not add up to 1"
                .into(),
        ),
    }
}

/// Standard normal distribution, error below 1e-7 (Abramowitz and Stegun 26.2.17).
fn normal_cdf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let poly = t
        * (0.319_381_530
            + t * (-0.356_563_782
                + t * (1.781_477_937 + t * (-1.821_255_978 + t * 1.330_274_429))));
    let tail = (-0.5 * x * x).exp() / std::f64::consts::TAU.sqrt() * poly;
    if x < 0.0 { tail } else { 1.0 - tail }
}

/// Its inverse, by halving.
fn normal_quantile(p: f64) -> f64 {
    let (mut low, mut high) = (-8.0, 8.0);
    for _ in 0..50 {
        let mid = 0.5 * (low + high);
        if normal_cdf(mid) < p {
            low = mid;
        } else {
            high = mid;
        }
    }
    0.5 * (low + high)
}

impl Size {
    /// Value at a share `u` of the contracts, million EUR.
    pub fn at(&self, u: f64) -> f64 {
        let z = |x: f64| (x / self.median).ln() / self.spread;
        let (low, high) = (normal_cdf(z(self.least)), normal_cdf(z(self.most)));
        let x = self.median * (self.spread * normal_quantile(low + (high - low) * u)).exp();
        x.clamp(self.least, self.most)
    }
}

impl WorksRules {
    /// Rules of the body that keeps a link; `None` for a waterway, abroad, and for a kind of line without works. Main roads are those with the protection of `main_years`.
    pub fn body(&self, graph: &Graph, link: usize, main_years: f64) -> Option<&BodyRules> {
        let l = graph.links.get(link).filter(|l| !l.abroad)?;
        match l.mode {
            Mode::Road if l.protection_years >= main_years => self.main_road.as_ref(),
            Mode::Road => self.other_road.as_ref(),
            Mode::Rail => self.rail.as_ref(),
            Mode::Water => None,
        }
    }

    /// Works that begin in the season `number`, `season` 0 winter to 3 autumn. The draws depend on the seed, the season and the link only.
    pub fn begin(
        &self,
        graph: &Graph,
        main_years: f64,
        seed: u64,
        number: i32,
        season: usize,
    ) -> Vec<Work> {
        let mut out = Vec::new();
        for (link, l) in graph.links.iter().enumerate() {
            let Some(b) = self.body(graph, link, main_years) else {
                continue;
            };
            let mut s = seed;
            for x in [link as u64, i64::from(number) as u64] {
                s ^= x;
                s = rng::next_u64(&mut s);
            }
            let mean = b.per_year(l) * self.begin.value[season];
            // Poisson: contracts until the sum of the waiting times is over the mean.
            let mut sum = -(1.0 - rng::next_f64(&mut s)).ln();
            while sum < mean {
                out.push(b.draw(graph, link, number, &mut s));
                sum -= (1.0 - rng::next_f64(&mut s)).ln();
            }
        }
        out
    }

    /// Works that run in the season `number`: those of before, or of a stock that is drawn when the campaign has none yet, and the new ones.
    pub fn step(
        &self,
        graph: &Graph,
        main_years: f64,
        works: &mut Option<Vec<Work>>,
        seed: u64,
        number: i32,
        season: usize,
    ) {
        let at = |k: i32| (season as i32 + k - number).rem_euclid(4) as usize;
        let first = if works.is_none() {
            number - LEAD
        } else {
            number
        };
        let list = works.get_or_insert_default();
        for k in first..=number {
            list.extend(self.begin(graph, main_years, seed, k, at(k)));
        }
        let start = f64::from(number * SEASON_DAYS);
        list.retain(|w| w.until > start);
    }

    /// Days in the season from `start` on which the site slows the traffic, and the longer way that the lost time stands for, km.
    pub fn slows(
        &self,
        graph: &Graph,
        main_years: f64,
        w: &Work,
        start: f64,
        season: usize,
    ) -> (f64, f64) {
        let Some(b) = self.body(graph, usize::from(w.link), main_years) else {
            return (0.0, 0.0);
        };
        let days = w.until.min(start + f64::from(SEASON_DAYS)) - w.from.max(start);
        let part = (b.site_days.value * self.site_season.value[season]).min(1.0);
        (days.max(0.0) * part, w.km * (1.0 / b.speed.value - 1.0))
    }
}

impl BodyRules {
    /// Contracts a year on a link.
    pub fn per_year(&self, l: &Link) -> f64 {
        let by_link = self.by_link.as_ref().and_then(|f| f.value.get(&l.id));
        self.per_km.value * by_link.unwrap_or(&1.0) * l.km
    }

    fn draw(&self, graph: &Graph, link: usize, number: i32, s: &mut u64) -> Work {
        let l = &graph.links[link];
        let normal = |s: &mut u64| normal_quantile(rng::next_f64(s).clamp(1e-9, 1.0 - 1e-9));
        let meur = self.size.value.at(rng::next_f64(s));
        let [median, spread, grows] = self.days.value;
        let size = meur / self.size.value.at(0.5);
        let days = median * size.powf(grows) * (spread * normal(s)).exp();
        let [km, km_spread, most] = self.site_km.value;
        let km = (km * (km_spread * normal(s)).exp()).min(most).min(l.km);
        // The site lies in the state of the nearer end; an end abroad gives way to the other one.
        let ends = [l.a, l.b].map(|n| graph.nodes[n].state);
        let near = usize::from(rng::next_f64(s) >= 0.5);
        let state = if ends[near] > 0 {
            ends[near]
        } else {
            ends[1 - near]
        };
        let from = f64::from(number * SEASON_DAYS) + rng::next_f64(s) * f64::from(SEASON_DAYS);
        Work {
            link: link as u16,
            state,
            from,
            until: from + days.clamp(1.0, f64::from(LEAD * SEASON_DAYS)),
            meur,
            km,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::graph::tests::square;
    use super::*;

    const TEXT: &str = include_str!("../../../../../regions/austria/transport_works.toml");
    const MAIN: f64 = 100.0;

    fn setup() -> (Graph, WorksRules) {
        let mut g = square(0.0, 1);
        let l = g.link("road:N0-N1").unwrap();
        g.links[l].protection_years = MAIN;
        // Whatever the switch of the region says.
        let on = TEXT.replacen("enabled = false", "enabled = true", 1);
        let mut r = parse(&on).unwrap().unwrap();
        // Every kind of line has works here, and one line twice as many as its km say.
        let any = r.main_road.clone().or(r.rail.clone()).unwrap();
        for b in [&mut r.main_road, &mut r.other_road, &mut r.rail] {
            b.get_or_insert_with(|| any.clone());
        }
        let one = BTreeMap::from([("road:N0-N1".to_string(), 2.0)]);
        let twice = |s: &Sourced<f64>| Sourced {
            value: one.clone(),
            status: s.status,
            source: s.source.clone(),
        };
        let b = r.main_road.as_mut().unwrap();
        b.by_link = Some(twice(&b.per_km));
        (g, r)
    }

    #[test]
    fn the_switch_and_bad_rules() {
        assert_eq!(parse("").unwrap(), None);
        let off = TEXT.replacen("enabled = true", "enabled = false", 1);
        assert_eq!(parse(&off).unwrap(), None);
        assert!(parse(&TEXT.replacen("0.15, 0.35", "0.25, 0.35", 1)).is_err());
        assert!(parse(&TEXT.replacen("least = 0.75", "least = 175.0", 1)).is_err());
    }

    #[test]
    fn the_sizes_lie_between_the_least_and_the_largest() {
        let (_, r) = setup();
        for b in [&r.main_road, &r.other_road, &r.rail].into_iter().flatten() {
            let s = &b.size.value;
            let median = s.at(0.5);
            assert!(median > s.least && median < s.most / 10.0);
            assert!((s.at(0.0) / s.least - 1.0).abs() < 1e-3);
            assert!((s.at(1.0) / s.most - 1.0).abs() < 0.02, "{}", s.at(1.0));
        }
        for p in [0.001, 0.3, 0.975] {
            assert!((normal_cdf(normal_quantile(p)) - p).abs() < 1e-9);
        }
    }

    #[test]
    fn a_kind_of_line_without_a_table_has_no_works() {
        let (g, mut r) = setup();
        let road = g.link("road:N0-N1").unwrap();
        assert!(r.body(&g, road, MAIN).is_some());
        (r.main_road, r.other_road, r.rail) = (None, None, None);
        assert!((0..g.links.len()).all(|l| r.body(&g, l, MAIN).is_none()));
        assert!((0..400).all(|k| r.begin(&g, MAIN, 1, k, 1).is_empty()));
    }

    #[test]
    fn works_come_by_length_and_body() {
        let (g, r) = setup();
        let (mut n, mut want) = (vec![0.0; g.links.len()], vec![0.0; g.links.len()]);
        let years = 4000;
        for k in 0..4 * years {
            for w in r.begin(&g, MAIN, 7, k, k as usize % 4) {
                n[usize::from(w.link)] += 1.0;
                let l = &g.links[usize::from(w.link)];
                assert!([g.nodes[l.a].state, g.nodes[l.b].state].contains(&w.state));
                assert!(w.km <= l.km && w.until > w.from);
                assert!(w.from >= f64::from(k * SEASON_DAYS));
            }
        }
        for (l, link) in g.links.iter().enumerate() {
            let b = r.body(&g, l, MAIN);
            want[l] = b.map_or(0.0, |b| b.per_year(link) * f64::from(years));
            // Four standard deviations.
            assert!(
                (n[l] - want[l]).abs() <= 4.0 * want[l].sqrt(),
                "{}",
                link.id
            );
        }
        assert!(want.iter().sum::<f64>() > 0.0);
    }

    #[test]
    fn a_campaign_starts_with_works_that_run_and_goes_on_from_the_save() {
        let (mut g, r) = setup();
        g.links.iter_mut().for_each(|l| l.km *= 20.0);
        let mut works = None;
        r.step(&g, MAIN, &mut works, 3, 40, 1);
        let first = works.clone().unwrap();
        let start = f64::from(40 * SEASON_DAYS);
        assert!(first.iter().any(|w| w.from < start) && first.iter().all(|w| w.until > start));
        let mut other = Some(first);
        for (list, seed) in [(&mut works, 3), (&mut other, 4)] {
            r.step(&g, MAIN, list, seed, 41, 2);
        }
        // Another stream changes the next works, not those that run.
        let old = |l: &Option<Vec<Work>>| -> Vec<Work> {
            let next = f64::from(41 * SEASON_DAYS);
            l.iter()
                .flatten()
                .filter(|w| w.from < next)
                .copied()
                .collect()
        };
        assert!(works != other && old(&works) == old(&other));
        let (days, km) = r.slows(&g, MAIN, &works.unwrap()[0], start, 0);
        assert!(days <= f64::from(SEASON_DAYS) && km > 0.0);
    }
}
