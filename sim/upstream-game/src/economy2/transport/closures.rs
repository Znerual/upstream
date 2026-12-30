//! Which links are closed, from when and how long.
//!
//! - **Flood**: a unit of the link has a flood above the protection of the link, and the flood maps show more than a set length of the
//!   link in the open under water at that return period. The length between the mapped return periods is interpolated over their logarithm.
//! - **Debris flow**: every trigger in a unit hits the link with the chance `1 - exp(-rate * km in the open)`.
//! - **Avalanche danger**: the snowfall of three days in a high unit reaches the threshold ([`SnowSum`]), on that day and the day after.
//!   A snowfall closes a link once. Only links with an avalanche risk ([`super::graph::Link::avalanche`])
//!   that a mapped avalanche path reaches.
//! - **Snow** on the line slows it down ([`super::winter`], [`Restriction`]). A closure by snow is rare and lasts hours: stuck lorries, fallen trees.
//!
//! The durations are drawn. Every draw depends only on the seed, the link, the day and the cause, so the order of the events
//! does not matter. Lines are closed as a whole and in both directions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::super::csv::Csv;
use super::graph::{Graph, LinkSet, Mode};
use super::rules::{ClosureRules, Days, TransportRules};
use super::winter::SnowDay;
use crate::rng;

/// Weeks of a season.
pub const WEEKS: usize = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cause {
    Flood,
    DebrisFlow,
    /// Snow on the line: a [`Restriction`], or a closure of some hours. In saves of before 2026-12-26 the closures for avalanche danger.
    Snow,
    /// An avalanche of a snow model ([`LinkTrigger`]); no model gives it yet. A save names the cause, so using it changes no layout.
    Avalanche,
    /// A hot day on a railway ([`super::winter::Lines::temperature`]).
    Heat,
    /// A cold day on a railway.
    Cold,
    /// The bad condition of the line itself; no model gives it yet.
    Wear,
    /// Closed as a precaution, by the snowfall of three days.
    AvalancheDanger,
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

/// An open link that carries less or is slower for some days, by snow, heat, cold, damage or works. The freight on it takes
/// its usual way and pays for the longer time (`effect.rs`); the capacity costs nothing yet.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Restriction {
    pub link: u16,
    pub cause: Cause,
    pub from: f64,
    pub until: f64,
    /// Shares of the usual speed and capacity that are left, 0 to 1.
    pub speed: f64,
    pub capacity: f64,
}

/// What a link offers on a day, as shares of the usual speed and capacity; both 0 when it is closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Service {
    pub speed: f64,
    pub capacity: f64,
}

/// A link in a unit.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    link: usize,
    unit: u32,
    open_km: f64,
    /// Km in the open times the factor of the slopes above for debris flows.
    debris_km: f64,
    /// Mean height of the line in the open; `None` in a package without it.
    elevation_m: Option<f64>,
    /// Km in the open below mapped avalanche paths; `None` in a package without them.
    path_km: Option<f64>,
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
    /// Snowfall of three days over the threshold of the avalanche danger.
    pub snow: Vec<(i32, u32)>,
    /// Snow on the lines.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub winter: Vec<SnowDay>,
    /// Links that another model closes.
    pub links: Vec<LinkTrigger>,
    /// Links that another model slows down or narrows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub restrictions: Vec<Restriction>,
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
            winter: self
                .winter
                .iter()
                .map(|x| SnowDay {
                    day: x.day + day,
                    ..*x
                })
                .collect(),
            links: self
                .links
                .iter()
                .map(|t| LinkTrigger {
                    day: t.day + day,
                    ..*t
                })
                .collect(),
            restrictions: self
                .restrictions
                .iter()
                .map(|x| Restriction {
                    from: x.from + f64::from(day),
                    until: x.until + f64::from(day),
                    ..*x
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
        let height = t.numbers("elevation_m").ok();
        let paths = t.numbers("path_km").ok();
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
                    elevation_m: height.as_ref().map(|h| h[r]),
                    path_km: paths.as_ref().map(|p| p[r]),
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

    /// Whether a mapped avalanche path reaches a link; without a map every link counts as reached.
    fn below_paths(&self, link: usize) -> bool {
        let mut parts = self.parts.iter().filter(|p| p.link == link);
        parts.any(|p| p.path_km.is_none_or(|km| km > 0.0))
    }

    /// Link, unit, km in the open and height of every part with more than `least_km` in the open, by link.
    pub fn in_the_open(
        &self,
        least_km: f64,
    ) -> impl Iterator<Item = (usize, u32, f64, Option<f64>)> + '_ {
        let parts = self.parts.iter().filter(move |p| p.open_km > least_km);
        parts.map(|p| (p.link, p.unit, p.open_km, p.elevation_m))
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
    /// Absent from a save without any, as the condition: older saves read the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub restrictions: Vec<Restriction>,
    /// Condition by link, 1 good to 0 worn out; empty: all good. For the model of the maintenance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition: Vec<f64>,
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

/// The recorded value that the uniform number `u` picks.
fn one_of(list: &[f64], u: f64) -> f64 {
    let k = (u * list.len() as f64) as usize;
    list[k.min(list.len() - 1)]
}

/// Separates the draws of a campaign from those of single closures.
const OF_CAMPAIGN: u64 = 0x5A3D_91C7_0E64_B28F;

impl ClosureState {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    /// Draws of the next closures from another stream; the links that are closed stay as they are.
    pub fn reseed(&mut self, seed: u64) {
        self.seed = seed;
    }

    /// Random number of a value that is drawn once for the campaign, by the number `which` of the value. It follows from the seed in
    /// the save; a trial run has another seed ([`Self::reseed`]) and so does not show the value of the campaign.
    fn of_campaign(&self, which: u64) -> f64 {
        let mut s = self.seed ^ OF_CAMPAIGN.rotate_left(11 * which as u32);
        rng::next_f64(&mut s)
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

    /// Condition of a link, 1 good to 0 worn out.
    pub fn condition(&self, link: usize) -> f64 {
        self.condition.get(link).copied().unwrap_or(1.0)
    }

    /// Speed and capacity that a link has left on a day; of several restrictions the strongest one counts.
    pub fn service(&self, link: usize, day: f64) -> Service {
        let mut out = Service {
            speed: 1.0,
            capacity: 1.0,
        };
        let now =
            |l: u16, from: f64, until: f64| usize::from(l) == link && from <= day && day < until;
        if self.closures.iter().any(|c| now(c.link, c.from, c.until)) {
            return Service {
                speed: 0.0,
                capacity: 0.0,
            };
        }
        for r in self
            .restrictions
            .iter()
            .filter(|r| now(r.link, r.from, r.until))
        {
            out.speed = out.speed.min(r.speed.clamp(0.0, 1.0));
            out.capacity = out.capacity.min(r.capacity.clamp(0.0, 1.0));
        }
        out
    }

    /// Adds the closures of the triggers. A trigger on a link that is closed for the same cause adds none.
    pub fn add(&mut self, graph: &Graph, x: &Exposure, t: &Triggers, rules: &ClosureRules) {
        for (link, day) in x.flooded(graph, &t.floods, rules) {
            if self.closed_on(link, Cause::Flood, day) {
                continue;
            }
            let mut s = self.stream(link, day.floor() as i32, Cause::Flood, 0);
            let (u, v) = (rng::next_f64(&mut s), rng::next_f64(&mut s));
            let days = match graph.links[link].mode {
                Mode::Road => one_of(&rules.flood_days_road.value, u),
                Mode::Rail => duration(&rules.flood_days_rail.value, u, v),
                Mode::Water => duration(&rules.flood_days_water.value, u, v),
            };
            self.close(link, Cause::Flood, day, days);
        }
        let per_km = rules.debris_per_km.value.at(self.of_campaign(1));
        let mut debris = t.debris.clone();
        debris.sort_unstable();
        for (day, unit) in debris {
            for (link, km) in x.open_in(unit, rules) {
                let mut s = self.stream(link, day, Cause::DebrisFlow, unit);
                let hit = rng::next_f64(&mut s) < 1.0 - (-per_km * km).exp();
                if graph.links[link].mode == Mode::Water
                    || !hit
                    || self.closed_on(link, Cause::DebrisFlow, f64::from(day))
                {
                    continue;
                }
                let lengths = match graph.links[link].mode {
                    Mode::Rail => &rules.debris_days_rail.value,
                    _ => &rules.debris_days_road.value,
                };
                let days = one_of(lengths, rng::next_f64(&mut s));
                self.close(link, Cause::DebrisFlow, f64::from(day), days);
            }
        }
        let mut snow: Vec<(i32, usize)> = t
            .snow
            .iter()
            .flat_map(|(day, unit)| x.open_in(*unit, rules).map(|(l, _)| (*day, l)))
            .filter(|(_, l)| graph.links[*l].avalanche && x.below_paths(*l))
            .collect();
        snow.sort_unstable();
        snow.dedup();
        for (i, (day, link)) in snow.iter().copied().enumerate() {
            // The recorded durations hold for the whole snowfall: only its first day closes the link.
            let goes_on = snow[..i].binary_search(&(day - 1, link)).is_ok();
            if goes_on || self.closed_on(link, Cause::AvalancheDanger, f64::from(day)) {
                continue;
            }
            let days = self.snow_days(link, day, Cause::AvalancheDanger, rules);
            self.close(link, Cause::AvalancheDanger, f64::from(day), days);
        }
        let stuck_rail = rules.stuck_rail.value.at(self.of_campaign(2));
        let stuck_road = rules.stuck_road.value.at(self.of_campaign(3));
        // Days of one snowfall and link: the chance of a short closure is that of its heaviest day.
        let mut fall: BTreeMap<u16, (i32, f64)> = BTreeMap::new();
        for x in &t.winter {
            let link = usize::from(x.link);
            if link >= graph.links.len() {
                continue;
            }
            let from = f64::from(x.day);
            self.restrictions.push(Restriction {
                link: x.link,
                cause: Cause::Snow,
                from,
                until: from + x.hours / 24.0,
                speed: x.speed,
                capacity: x.capacity,
            });
            let before = match fall.get(&x.link) {
                Some((day, most)) if x.day - day <= 1 => *most,
                _ => 0.0,
            };
            fall.insert(x.link, (x.day, before.max(x.stuck)));
            let mut s = self.stream(link, x.day, Cause::Snow, 0);
            let rail = graph.links[link].mode == Mode::Rail;
            let factor = if rail { stuck_rail } else { stuck_road };
            let stuck = 1.0 - (-factor * (x.stuck - before).max(0.0)).exp();
            if rng::next_f64(&mut s) < stuck && !self.closed_on(link, Cause::Snow, from) {
                let v = rng::next_f64(&mut s);
                let hours = if rail {
                    let [low, high] = rules.stuck_hours_rail.value;
                    low * (high / low).powf(v)
                } else {
                    one_of(&rules.stuck_hours_road.value, v)
                };
                self.close(link, Cause::Snow, from, hours / 24.0);
            }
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
        let known = |r: &&Restriction| usize::from(r.link) < graph.links.len() && r.until > r.from;
        self.restrictions
            .extend(t.restrictions.iter().filter(known));
    }

    /// One of the recorded durations of closures by snow.
    fn snow_days(&self, link: usize, day: i32, cause: Cause, rules: &ClosureRules) -> f64 {
        let mut s = self.stream(link, day, cause, 0);
        one_of(&rules.snow_days.value, rng::next_f64(&mut s))
    }

    fn close(&mut self, link: usize, cause: Cause, from: f64, days: f64) {
        self.closures.push(Closure {
            link: link as u16,
            cause,
            from,
            until: from + days,
        });
    }

    /// Forgets the closures and restrictions that ended before `day`.
    pub fn forget(&mut self, day: f64) {
        self.closures.retain(|c| c.until > day);
        self.restrictions.retain(|r| r.until > day);
    }

    /// The sets of closed links in the season that starts on `start`, the longest first, at most `most`; the time of a further set
    /// goes to the most similar one that is kept. Closures of some hours by snow are left out: the freight waits.
    pub fn sets(&self, start: f64, most: usize) -> Vec<ClosedSet> {
        let end = start + 7.0 * WEEKS as f64;
        let inside: Vec<&Closure> = self
            .closures
            .iter()
            .filter(|c| c.from < end && c.until > start && c.cause != Cause::Snow)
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
    use super::super::rules::{self, Draw};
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
    fn avalanche_danger_needs_a_path_above_the_link() {
        let (g, x, r) = setup();
        let t = Triggers {
            snow: vec![(5, 7)],
            ..Default::default()
        };
        let closed = |x: &Exposure| {
            let mut s = ClosureState::new(1);
            s.add(&g, x, &t, &r);
            let links = s
                .closures
                .iter()
                .map(|c| g.links[usize::from(c.link)].id.clone());
            links.collect::<Vec<_>>()
        };
        let all = closed(&x);
        assert_eq!(all.len(), 2);
        let rows: Vec<String> = UNITS
            .lines()
            .enumerate()
            .map(|(i, l)| format!("{l},{}", ["path_km", "0", "0", "0", "0.3"][i]))
            .collect();
        let rules = rules::parse(rules::tests::TEXT).unwrap();
        let mapped = Exposure::parse(&g, &rows.join("\n"), &rules).unwrap();
        assert_eq!(closed(&mapped), ["rail:N0-N1"]);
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
                let recorded = match g.links[usize::from(c.link)].mode {
                    Mode::Rail => &r.debris_days_rail.value,
                    _ => &r.debris_days_road.value,
                };
                assert!(recorded.iter().any(|d| (d - days).abs() < 1e-9));
                hits[usize::from(g.links[usize::from(c.link)].mode == Mode::Rail)] += 1;
            }
        }
        // Over many campaigns the drawn rates lie evenly in the range; so near to zero hits their mean counts.
        let rate = r.debris_per_km.value.middle();
        let want = |km: f64| f64::from(n as u32) * (1.0 - (-rate * mean * km).exp());
        // Four standard deviations; the road with 0.1 km in the open is never hit.
        for (h, km) in hits.iter().zip([8.0, 5.0]) {
            assert!(
                (f64::from(*h) - want(km)).abs() < 4.0 * want(km).sqrt(),
                "{h}"
            );
        }
    }

    #[test]
    fn an_open_link_can_be_slow_and_old_saves_stay_the_same() {
        let (g, x, r) = setup();
        let mut s = ClosureState::new(3);
        #[derive(serde::Serialize)]
        struct Old {
            seed: u64,
            closures: Vec<Closure>,
        }
        let old = rmp_serde::to_vec_named(&Old {
            seed: 3,
            closures: Vec::new(),
        })
        .unwrap();
        assert_eq!(rmp_serde::to_vec_named(&s).unwrap(), old);
        assert_eq!(rmp_serde::from_slice::<ClosureState>(&old).unwrap(), s);
        let slow = |link, from, until, speed, capacity| Restriction {
            link,
            cause: Cause::Heat,
            from,
            until,
            speed,
            capacity,
        };
        let t = Triggers {
            links: vec![LinkTrigger {
                day: 8,
                link: 1,
                cause: Cause::Wear,
                days: Some(1.0),
            }],
            restrictions: vec![
                slow(1, 2.0, 9.0, 0.6, 1.0),
                slow(1, 4.0, 5.0, 0.8, 0.5),
                slow(9999, 2.0, 9.0, 0.1, 0.1),
            ],
            ..Default::default()
        };
        s.add(&g, &x, &t.after(100), &r);
        s.condition = vec![1.0, 0.4];
        let at = |day: f64| {
            let y = s.service(1, 100.0 + day);
            (y.speed, y.capacity)
        };
        assert_eq!(at(1.0), (1.0, 1.0));
        assert_eq!(at(3.0), (0.6, 1.0));
        assert_eq!(at(4.0), (0.6, 0.5));
        assert_eq!(at(8.5), (0.0, 0.0));
        assert_eq!((s.condition(1), s.condition(7)), (0.4, 1.0));
        let bytes = rmp_serde::to_vec_named(&s).unwrap();
        assert_eq!(rmp_serde::from_slice::<ClosureState>(&bytes).unwrap(), s);
        assert_eq!(s.restrictions.len(), 2);
        s.forget(200.0);
        assert!(s.restrictions.is_empty() && s.closures.is_empty());
    }

    #[test]
    fn a_snowfall_of_some_days_has_one_chance_to_block_a_line() {
        let (g, x, mut r) = setup();
        for d in [&mut r.stuck_road.value, &mut r.stuck_rail.value] {
            (d.range, d.draw) = ([1.0, 2.0], Draw::Low);
        }
        let days = |list: &[(i32, f64)]| Triggers {
            winter: list
                .iter()
                .map(|(day, stuck)| SnowDay {
                    day: *day,
                    link: 1,
                    hours: 48.0,
                    speed: 0.9,
                    capacity: 1.0,
                    stuck: *stuck,
                })
                .collect(),
            ..Default::default()
        };
        let n = 20_000;
        let closures = |t: &Triggers| -> usize {
            (0..n)
                .map(|seed| {
                    let mut s = ClosureState::new(seed);
                    s.add(&g, &x, t, &r);
                    s.closures.len()
                })
                .sum()
        };
        let near = |k: usize, mean: f64| (k as f64 - mean).abs() < 4.0 * mean.sqrt();
        let once = n as f64 * (1.0 - (-0.1_f64).exp());
        assert!(near(closures(&days(&[(3, 0.1)])), once));
        assert!(near(
            closures(&days(&[(3, 0.04), (4, 0.1), (5, 0.1)])),
            once
        ));
        assert!(near(closures(&days(&[(3, 0.1), (6, 0.1)])), 2.0 * once));
    }

    #[test]
    fn a_campaign_keeps_its_drawn_values_and_the_switch_takes_the_middle() {
        let (g, x, mut r) = setup();
        let t = Triggers {
            debris: (0..400).map(|d| (9 * d, 7)).collect(),
            ..Default::default()
        };
        let hits = |seed, r: &ClosureRules| {
            let mut s = ClosureState::new(seed);
            s.add(&g, &x, &t, r);
            s.closures.len()
        };
        let drawn: Vec<f64> = (0..200)
            .map(|seed| ClosureState::new(seed).of_campaign(1))
            .collect();
        let mean = drawn.iter().sum::<f64>() / 200.0;
        assert!((mean - 0.5).abs() < 0.09, "{mean}");
        assert!(drawn.iter().any(|u| *u < 0.1) && drawn.iter().any(|u| *u > 0.9));
        let s = ClosureState::new(7);
        let saved = rmp_serde::to_vec_named(&s).unwrap();
        let read: ClosureState = rmp_serde::from_slice(&saved).unwrap();
        assert_eq!(read.of_campaign(1), s.of_campaign(1));
        assert_ne!(s.of_campaign(1), s.of_campaign(2));
        let mut trial = s.clone();
        trial.reseed(8);
        assert_ne!(trial.of_campaign(1), s.of_campaign(1));
        let mut total = |draw| {
            r.debris_per_km.value.draw = draw;
            (0..60).map(|seed| hits(seed, &r)).sum::<usize>()
        };
        let [low, middle, high] = [Draw::Low, Draw::Middle, Draw::High].map(&mut total);
        assert!(low < middle && middle < high, "{low} {middle} {high}");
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
        s.close(2, Cause::AvalancheDanger, 100.0, 3.0);
        s.close(3, Cause::AvalancheDanger, 180.0, 60.0);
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
