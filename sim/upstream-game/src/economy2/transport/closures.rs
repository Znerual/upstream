//! Which links are closed, from when and how long.
//!
//! - **Flood**: a unit of the link has a flood above the protection of the link, and the flood maps show more than a set length of the
//!   link in the open under water at that return period. The length between the mapped return periods is interpolated over their logarithm.
//! - **Debris flow**: every trigger in a unit hits the link with the chance `1 - exp(-rate * km in the open)`.
//! - **Snow**: the snowfall of three days in a high unit reaches the threshold ([`SnowSum`]), on that day and the day after.
//!   A snowfall closes a link once. Only links with an avalanche risk ([`super::graph::Link::avalanche`]).
//!
//! The durations are drawn. Every draw depends only on the seed, the link, the day and the cause, so the order of the events
//! does not matter. Lines are closed as a whole and in both directions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::super::csv::Csv;
use super::graph::{Graph, LinkSet, Mode};
use super::rules::{ClosureRules, Days, TransportRules};
use crate::rng;

/// Weeks of a season.
pub const WEEKS: usize = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cause {
    Flood,
    DebrisFlow,
    /// Snowfall over the threshold.
    Snow,
    /// An avalanche of a snow model ([`LinkTrigger`]); no model gives it yet. A save names the cause, so using it changes no layout.
    Avalanche,
}

/// A closure that a model outside this module has decided for one link.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkTrigger {
    pub day: i32,
    pub link: u16,
    pub cause: Cause,
    /// Days that the link stays closed; `None`: drawn like the closures by snow.
    pub days: Option<f64>,
}

/// A closed link; days count from any fixed day.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Closure {
    pub link: u16,
    pub cause: Cause,
    pub from: f64,
    pub until: f64,
}

/// A link in a unit.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    link: usize,
    unit: u32,
    open_km: f64,
    /// Km in the open times the factor of the slopes above for debris flows.
    debris_km: f64,
    /// Km under water by return period.
    wet: Vec<f64>,
}

/// Where the links are exposed.
#[derive(Clone, Debug, PartialEq)]
pub struct Exposure {
    /// Logarithms of the return periods of the flood maps.
    periods: Vec<f64>,
    /// By link.
    parts: Vec<Part>,
    by_unit: BTreeMap<u32, Vec<usize>>,
}

/// Triggers of a stretch of time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Triggers {
    /// Return period of the largest flow by unit, years, and its day.
    pub floods: BTreeMap<u32, (f64, f64)>,
    /// Day and unit.
    pub debris: Vec<(i32, u32)>,
    pub snow: Vec<(i32, u32)>,
    /// Links that another model closes.
    pub links: Vec<LinkTrigger>,
}

impl Triggers {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The same with all days counted from `day` days earlier.
    pub fn after(&self, day: i32) -> Self {
        let later = |list: &[(i32, u32)]| list.iter().map(|(d, u)| (d + day, *u)).collect();
        Self {
            floods: self
                .floods
                .iter()
                .map(|(u, (years, d))| (*u, (*years, d + f64::from(day))))
                .collect(),
            debris: later(&self.debris),
            snow: later(&self.snow),
            links: self
                .links
                .iter()
                .map(|t| LinkTrigger {
                    day: t.day + day,
                    ..*t
                })
                .collect(),
        }
    }
}

impl Exposure {
    pub fn parse(graph: &Graph, text: &str, rules: &TransportRules) -> Result<Self, String> {
        let t = Csv::parse("link_units.csv", text)?;
        let link = t.column("link")?;
        let (unit, open) = (t.numbers("unit")?, t.numbers("open_km")?);
        // Packages of before 2026-12-25 have no terrain above the lines: every km counts the same.
        let debris = t.numbers("debris_km").unwrap_or_else(|_| {
            let mean = rules.paths.ruggedness_mean;
            open.iter().map(|km| km * mean).collect()
        });
        let years = &rules.paths.return_periods;
        let wet = years
            .iter()
            .map(|y| t.numbers(&format!("wet{y}")))
            .collect::<Result<Vec<_>, String>>()?;
        let mut parts = (0..t.len())
            .map(|r| {
                Ok(Part {
                    link: graph.link(t.text(r, link))?,
                    unit: unit[r] as u32,
                    open_km: open[r],
                    debris_km: debris[r],
                    wet: wet.iter().map(|w| w[r]).collect(),
                })
            })
            .collect::<Result<Vec<Part>, String>>()?;
        parts.sort_by_key(|p| (p.link, p.unit));
        let mut by_unit: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (i, p) in parts.iter().enumerate() {
            by_unit.entry(p.unit).or_default().push(i);
        }
        Ok(Self {
            periods: years.iter().map(|y| y.ln()).collect(),
            parts,
            by_unit,
        })
    }

    /// Units with a link at home.
    pub fn units(&self) -> impl Iterator<Item = u32> + '_ {
        self.by_unit.keys().copied()
    }

    /// Km under water at a return period; the first and the last map hold beyond them.
    fn wet(&self, part: &Part, years: f64) -> f64 {
        let x = years.max(1.0).ln();
        let above = self.periods.partition_point(|p| *p <= x);
        if above == 0 {
            return part.wet[0];
        }
        let Some(high) = self.periods.get(above) else {
            return part.wet[above - 1];
        };
        let low = self.periods[above - 1];
        let share = (x - low) / (high - low);
        part.wet[above - 1] + share * (part.wet[above] - part.wet[above - 1])
    }

    /// Links that the floods close, with the day of the largest flood on them.
    pub fn flooded(
        &self,
        graph: &Graph,
        floods: &BTreeMap<u32, (f64, f64)>,
        rules: &ClosureRules,
    ) -> Vec<(usize, f64)> {
        // Link to km under water, largest return period and its day.
        let mut found: BTreeMap<usize, (f64, f64, f64)> = BTreeMap::new();
        for (unit, (years, day)) in floods {
            for i in self.by_unit.get(unit).into_iter().flatten() {
                let p = &self.parts[*i];
                if *years <= graph.links[p.link].protection_years {
                    continue;
                }
                let e = found.entry(p.link).or_insert((0.0, 0.0, *day));
                e.0 += self.wet(p, *years);
                if *years > e.1 {
                    (e.1, e.2) = (*years, *day);
                }
            }
        }
        found
            .into_iter()
            .filter(|(_, (km, _, _))| *km > rules.flood_km.value)
            .map(|(l, (_, _, day))| (l, day))
            .collect()
    }

    /// Links in the open in a unit, with their km there weighted for debris flows.
    fn open_in<'a>(
        &'a self,
        unit: u32,
        rules: &'a ClosureRules,
    ) -> impl Iterator<Item = (usize, f64)> + 'a {
        let parts = self.by_unit.get(&unit).into_iter().flatten();
        parts
            .map(|i| &self.parts[*i])
            .filter(|p| p.open_km > rules.least_open_km.value)
            .map(|p| (p.link, p.debris_km))
    }
}

/// Snowfall of three days by unit, without the reset that the avalanche cycles of `upstream_sim::hazards` have.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SnowSum {
    last: Vec<[f64; 2]>,
    /// The threshold was reached on the day before.
    over: Vec<bool>,
}

impl SnowSum {
    /// One day: `snow_mm` by unit (water equivalent), `elevation_m` of the units, `ground_mm` the snow on the ground after the day.
    /// The units where the snow can close a link: the fall of three days reaches the threshold on snow that lay there before.
    pub fn step(
        &mut self,
        snow_mm: &[f64],
        elevation_m: &[f64],
        ground_mm: &[f64],
        rules: &ClosureRules,
    ) -> Vec<u32> {
        self.last.resize(snow_mm.len(), [0.0; 2]);
        self.over.resize(snow_mm.len(), false);
        let mut out = Vec::new();
        for (u, mm) in snow_mm.iter().enumerate() {
            let sum = self.last[u][0] + self.last[u][1] + mm;
            self.last[u] = [self.last[u][1], *mm];
            let over = sum >= rules.snow_3d_mm.value
                && elevation_m[u] >= rules.snow_min_elevation_m.value
                && ground_mm[u] - sum >= rules.snow_base_mm.value;
            if over || self.over[u] {
                out.push(u as u32);
            }
            self.over[u] = over;
        }
        out
    }
}

/// Closed links and what is needed to draw the next ones; part of a save.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClosureState {
    seed: u64,
    pub closures: Vec<Closure>,
}

/// A set of closed links and the share of every week that it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosedSet {
    pub links: LinkSet,
    pub weeks: [f64; WEEKS],
}

impl ClosedSet {
    pub fn days(&self) -> f64 {
        7.0 * self.weeks.iter().sum::<f64>()
    }
}

/// Duration for a uniform number `u` that picks the kind and `v` that picks the length.
fn duration(d: &Days, u: f64, v: f64) -> f64 {
    let [low, high] = if u < d.long { d.long_days } else { d.short };
    low * (high / low).powf(v)
}

impl ClosureState {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            closures: Vec::new(),
        }
    }

    /// Draws of the next closures from another stream; the links that are closed stay as they are.
    pub fn reseed(&mut self, seed: u64) {
        self.seed = seed;
    }

    /// Random numbers of a link, a day and a cause.
    fn stream(&self, link: usize, day: i32, cause: Cause, unit: u32) -> u64 {
        let mut s = self.seed;
        for x in [
            link as u64,
            i64::from(day) as u64,
            cause as u64,
            u64::from(unit),
        ] {
            s ^= x;
            s = rng::next_u64(&mut s);
        }
        s
    }

    fn closed_on(&self, link: usize, cause: Cause, day: f64) -> bool {
        self.closures.iter().any(|c| {
            usize::from(c.link) == link && c.cause == cause && c.from <= day && day < c.until
        })
    }

    /// Adds the closures of the triggers. A trigger on a link that is closed for the same cause adds none.
    pub fn add(&mut self, graph: &Graph, x: &Exposure, t: &Triggers, rules: &ClosureRules) {
        for (link, day) in x.flooded(graph, &t.floods, rules) {
            if self.closed_on(link, Cause::Flood, day) {
                continue;
            }
            let mut s = self.stream(link, day.floor() as i32, Cause::Flood, 0);
            let days = match graph.links[link].mode {
                Mode::Road => &rules.flood_days_road,
                Mode::Rail => &rules.flood_days_rail,
                Mode::Water => &rules.flood_days_water,
            };
            let (u, v) = (rng::next_f64(&mut s), rng::next_f64(&mut s));
            self.close(link, Cause::Flood, day, duration(&days.value, u, v));
        }
        let mut debris = t.debris.clone();
        debris.sort_unstable();
        for (day, unit) in debris {
            for (link, km) in x.open_in(unit, rules) {
                let mut s = self.stream(link, day, Cause::DebrisFlow, unit);
                let hit = rng::next_f64(&mut s) < 1.0 - (-rules.debris_per_km.value * km).exp();
                if graph.links[link].mode == Mode::Water
                    || !hit
                    || self.closed_on(link, Cause::DebrisFlow, f64::from(day))
                {
                    continue;
                }
                let (u, v) = (rng::next_f64(&mut s), rng::next_f64(&mut s));
                let days = duration(&rules.debris_days.value, u, v);
                self.close(link, Cause::DebrisFlow, f64::from(day), days);
            }
        }
        let mut snow: Vec<(i32, usize)> = t
            .snow
            .iter()
            .flat_map(|(day, unit)| x.open_in(*unit, rules).map(|(l, _)| (*day, l)))
            .filter(|(_, l)| graph.links[*l].avalanche)
            .collect();
        snow.sort_unstable();
        snow.dedup();
        for (i, (day, link)) in snow.iter().copied().enumerate() {
            // The recorded durations hold for the whole snowfall: only its first day closes the link.
            let goes_on = snow[..i].binary_search(&(day - 1, link)).is_ok();
            if goes_on || self.closed_on(link, Cause::Snow, f64::from(day)) {
                continue;
            }
            let days = self.snow_days(link, day, Cause::Snow, rules);
            self.close(link, Cause::Snow, f64::from(day), days);
        }
        let mut links = t.links.clone();
        links.sort_by_key(|x| (x.day, x.link, x.cause));
        for x in links {
            let link = usize::from(x.link);
            if link >= graph.links.len() || self.closed_on(link, x.cause, f64::from(x.day)) {
                continue;
            }
            let days = x
                .days
                .unwrap_or_else(|| self.snow_days(link, x.day, x.cause, rules));
            self.close(link, x.cause, f64::from(x.day), days);
        }
    }

    /// One of the recorded durations of closures by snow.
    fn snow_days(&self, link: usize, day: i32, cause: Cause, rules: &ClosureRules) -> f64 {
        let mut s = self.stream(link, day, cause, 0);
        let list = &rules.snow_days.value;
        let k = (rng::next_f64(&mut s) * list.len() as f64) as usize;
        list[k.min(list.len() - 1)]
    }

    fn close(&mut self, link: usize, cause: Cause, from: f64, days: f64) {
        self.closures.push(Closure {
            link: link as u16,
            cause,
            from,
            until: from + days,
        });
    }

    /// Forgets the closures that ended before `day`.
    pub fn forget(&mut self, day: f64) {
        self.closures.retain(|c| c.until > day);
    }

    /// The sets of closed links in the season that starts on `start`, the longest first, at most `most`; the time of a further set
    /// goes to the most similar one that is kept.
    pub fn sets(&self, start: f64, most: usize) -> Vec<ClosedSet> {
        let end = start + 7.0 * WEEKS as f64;
        let inside: Vec<&Closure> = self
            .closures
            .iter()
            .filter(|c| c.from < end && c.until > start)
            .collect();
        let mut cuts: Vec<f64> = (0..=WEEKS).map(|w| start + 7.0 * w as f64).collect();
        cuts.extend(
            inside
                .iter()
                .flat_map(|c| [c.from, c.until])
                .filter(|d| start < *d && *d < end),
        );
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let mut sets: BTreeMap<LinkSet, [f64; WEEKS]> = BTreeMap::new();
        for w in cuts.windows(2) {
            let mut links = LinkSet::default();
            for c in inside.iter().filter(|c| c.from <= w[0] && c.until >= w[1]) {
                links.insert(usize::from(c.link));
            }
            if !links.is_empty() {
                let week = (((w[0] + w[1]) / 2.0 - start) / 7.0) as usize;
                sets.entry(links).or_insert([0.0; WEEKS])[week.min(WEEKS - 1)] +=
                    (w[1] - w[0]) / 7.0;
            }
        }
        let mut out: Vec<ClosedSet> = sets
            .into_iter()
            .map(|(links, weeks)| ClosedSet { links, weeks })
            .collect();
        out.sort_by(|a, b| b.days().total_cmp(&a.days()).then(a.links.cmp(&b.links)));
        for s in out.split_off(most.min(out.len())) {
            let near = out.iter_mut().min_by_key(|o| o.links.difference(&s.links));
            if let Some(o) = near {
                o.weeks.iter_mut().zip(s.weeks).for_each(|(a, b)| *a += b);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::graph::tests::square;
    use super::super::rules;
    use super::*;

    const UNITS: &str = "link,unit,km,open_km,wet10,wet20,wet50,wet100,wet200,wet500\n\
        road:N0-N1,7,10,8,0,0,0,0,1,2\n\
        road:N1-N3,7,10,0.1,0,0,0,0,0.1,0.1\n\
        rail:N0-N1,7,5,5,0,1,2,2,2,2\n\
        rail:N0-N1,9,5,5,0,0,0,0,0,0\n";

    fn setup() -> (Graph, Exposure, ClosureRules) {
        let r = rules::parse(rules::tests::TEXT).unwrap();
        let mut g = square(0.0, 1);
        let l = g.link("rail:N0-N1").unwrap();
        g.links[l].protection_years = 30.0;
        let x = Exposure::parse(&g, UNITS, &r).unwrap();
        (g, x, r.closures)
    }

    #[test]
    fn a_flood_closes_by_protection_and_length() {
        let (g, x, r) = setup();
        let closed = |years: f64| -> Vec<String> {
            let f = BTreeMap::from([(7, (years, 12.0))]);
            let links = x.flooded(&g, &f, &r);
            links.iter().map(|l| g.links[l.0].id.clone()).collect()
        };
        assert!(closed(30.0).is_empty());
        assert_eq!(closed(31.0), ["rail:N0-N1"]);
        // 0.2 km of the road are wet from ln-interpolated 115 years on; the other road stays below 0.2 km.
        assert_eq!(closed(110.0), ["rail:N0-N1"]);
        assert_eq!(closed(120.0), ["road:N0-N1", "rail:N0-N1"]);
        assert_eq!(closed(5000.0).len(), 2);
    }

    #[test]
    fn debris_hits_as_often_as_its_rate_says() {
        let (g, x, r) = setup();
        let mean = rules::parse(rules::tests::TEXT)
            .unwrap()
            .paths
            .ruggedness_mean;
        let t = Triggers {
            debris: vec![(0, 7)],
            ..Default::default()
        };
        let n = 20_000;
        let mut hits = [0; 2];
        for seed in 0..n {
            let mut s = ClosureState::new(seed);
            s.add(&g, &x, &t, &r);
            for c in &s.closures {
                assert_eq!(c.cause, Cause::DebrisFlow);
                let days = c.until - c.from;
                assert!((1.0..=4.0).contains(&days) || (60.0..=110.0).contains(&days));
                hits[usize::from(g.links[usize::from(c.link)].mode == Mode::Rail)] += 1;
            }
        }
        let want =
            |km: f64| f64::from(n as u32) * (1.0 - (-r.debris_per_km.value * mean * km).exp());
        // Four standard deviations; the road with 0.1 km in the open is never hit.
        for (h, km) in hits.iter().zip([8.0, 5.0]) {
            assert!(
                (f64::from(*h) - want(km)).abs() < 4.0 * want(km).sqrt(),
                "{h}"
            );
        }
    }

    #[test]
    fn slopes_above_the_line_raise_the_hits() {
        let (g, _, r) = setup();
        let text = "link,unit,km,open_km,wet10,wet20,wet50,wet100,wet200,wet500,debris_km\n\
            road:N0-N1,7,10,8,0,0,0,0,0,0,0\nrail:N0-N1,7,8,8,0,0,0,0,0,0,40\n";
        let rules = rules::parse(rules::tests::TEXT).unwrap();
        let x = Exposure::parse(&g, text, &rules).unwrap();
        let open: Vec<f64> = x.open_in(7, &r).map(|p| p.1).collect();
        assert_eq!(open, [0.0, 40.0]);
    }

    #[test]
    fn snow_needs_height_three_days_and_an_exposed_link() {
        let (mut g, x, r) = setup();
        let high = r.snow_min_elevation_m.value + 100.0;
        let mut sum = SnowSum::default();
        // On bare ground the same fall closes nothing.
        let mut bare = SnowSum::default();
        assert!((1..4).all(|k| {
            let ground = [40.0 * f64::from(k); 2];
            bare.step(&[40.0; 2], &[high, 500.0], &ground, &r)
                .is_empty()
        }));
        let mut step = |mm: f64| sum.step(&[mm, mm], &[high, 500.0], &[500.0; 2], &r);
        assert!(step(40.0).is_empty() && step(40.0).is_empty());
        assert_eq!(step(40.0), [0]);
        // Still open to avalanches on the day after, and closed no more after that.
        assert_eq!(step(0.0), [0]);
        assert!(step(0.0).is_empty());
        let t = Triggers {
            snow: vec![(3, 7), (4, 7), (4, 9)],
            ..Default::default()
        };
        g.links[0].avalanche = false;
        let mut s = ClosureState::new(1);
        s.add(&g, &x, &t, &r);
        assert!(!s.closures.is_empty());
        assert!(s.closures.iter().all(|c| {
            c.link == 6
                && r.snow_days
                    .value
                    .iter()
                    .any(|d| (c.until - c.from - d).abs() < 1e-9)
        }));
        // The same triggers in another order close the same links.
        let mut other = ClosureState::new(1);
        let turned = Triggers {
            snow: t.snow.iter().rev().copied().collect(),
            ..Default::default()
        };
        other.add(&g, &x, &turned, &r);
        assert_eq!(s, other);
    }

    #[test]
    fn sets_split_the_season_and_keep_all_days() {
        let mut s = ClosureState::new(1);
        s.close(1, Cause::Flood, 95.0, 10.0);
        s.close(2, Cause::Snow, 100.0, 3.0);
        s.close(3, Cause::Snow, 180.0, 60.0);
        let sets = s.sets(100.0, 6);
        let find = |links: &[usize]| {
            let l = LinkSet::of(links);
            sets.iter().find(|s| s.links == l).map(ClosedSet::days)
        };
        // Season from 100 to 191: both for 3 days, the first alone for 2, the third for 11.
        assert!((find(&[1, 2]).unwrap() - 3.0).abs() < 1e-9);
        assert!((find(&[1]).unwrap() - 2.0).abs() < 1e-9);
        assert!((find(&[3]).unwrap() - 11.0).abs() < 1e-9);
        assert_eq!(sets[0].links, LinkSet::of(&[3]));
        assert!(
            (sets[0].weeks[11] - 4.0 / 7.0).abs() < 1e-9 && (sets[0].weeks[12] - 1.0).abs() < 1e-9
        );
        // With two sets the two days go to the more similar one.
        let few = s.sets(100.0, 2);
        assert_eq!(few.len(), 2);
        assert!((few[1].days() - 5.0).abs() < 1e-9 && few[1].links == LinkSet::of(&[1, 2]));
        s.forget(191.0);
        assert_eq!(s.closures.len(), 1);
        assert!(s.sets(191.0, 6)[0].days() - 49.0 < 1e-9);
        assert!(ClosureState::new(1).sets(0.0, 6).is_empty());
    }
}
