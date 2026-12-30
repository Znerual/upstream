//! Renewal works on the main roads in use (`docs/research/transport.md`, sections 26 to 28): where they are, how many, how large and how long.
//!
//! **Shown, without any effect.** The works are class C (`docs/design/feature-classes.md`): no line is slower, no budget pays, and no other
//! module reads them. They follow from the seed of the campaign and the number of the season alone, so nothing is saved, and a game without them has the same
//! results and the same save.
//!
//! The body that keeps the main roads lets a number of contracts a year, spread over the links in proportion to their km. The value follows a
//! lognormal distribution between two limits, the days one whose median grows with the value.

use serde::Deserialize;
use upstream_sim::weather::numeric::{norm_cdf, norm_inv};

use super::super::rules::Sourced;
use super::effect::SEASON_DAYS;
use super::graph::{Graph, Mode};
use crate::rng;

/// `transport_works.toml` of a region.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksRules {
    pub enabled: bool,
    /// First year with works.
    pub from_year: i32,
    /// The body that keeps the main roads and pays.
    pub payer: Sourced<String>,
    /// Contracts a year on all main roads.
    pub per_year: Sourced<f64>,
    pub size: Sourced<Size>,
    pub days: Sourced<Length>,
    /// Share of the contracts that begin in winter, spring, summer and autumn.
    pub begin: Sourced<[f64; 4]>,
}

/// Value of a contract: mean and spread of the logarithm of the value in EUR, and the limits in million EUR, prices of 2024.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub log_mean: f64,
    pub log_spread: f64,
    pub least: f64,
    pub most: f64,
}

/// Days of a contract: median at the median value, spread of the logarithm at equal value, and the exponent of the value.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Length {
    pub median: f64,
    pub spread: f64,
    pub grows: f64,
}

/// Works that run in a season.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Work {
    /// Place of the link in the graph.
    pub link: usize,
    /// Value of the contract, million EUR in prices of 2024.
    pub meur: f64,
    /// Days from the contract to its end, and the days that are left after the season.
    pub days: f64,
    pub days_left: f64,
    /// Let in this season, not before.
    pub new: bool,
}

/// Longest time that a contract runs, seasons.
const LONGEST: i32 = 16;
/// Separates the draws of the works from the others of the same seed.
const STREAM: u64 = 0x3C6E_F372_FE94_F82B;

/// Reads the rules of a region (empty text = none) and checks what the code relies on; `None` with the switch off.
pub fn parse(text: &str) -> Result<Option<WorksRules>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    let r: WorksRules = toml::from_str(text).map_err(|e| format!("transport_works.toml: {e}"))?;
    let (s, d, shares) = (&r.size.value, &r.days.value, &r.begin.value);
    let good = r.per_year.value >= 0.0
        && s.log_spread > 0.0
        && 0.0 < s.least
        && s.least < s.most
        && d.median > 0.0
        && d.spread >= 0.0
        && shares.iter().all(|x| *x >= 0.0)
        && (shares.iter().sum::<f64>() - 1.0).abs() < 1e-6;
    if !good {
        return Err(
            "transport_works.toml: a value is out of its range, or `begin` does not add up to 1"
                .into(),
        );
    }
    Ok(r.enabled.then_some(r))
}

impl Size {
    /// Value at a share `u` of the contracts, million EUR.
    pub fn at(&self, u: f64) -> f64 {
        let z = |meur: f64| ((meur * 1e6).ln() - self.log_mean) / self.log_spread;
        let (low, high) = (norm_cdf(z(self.least)), norm_cdf(z(self.most)));
        let share = (low + (high - low) * u).clamp(1e-12, 1.0 - 1e-12);
        let eur = (self.log_mean + self.log_spread * norm_inv(share)).exp();
        (eur / 1e6).clamp(self.least, self.most)
    }
}

impl WorksRules {
    /// The works that run in the season `number` of a campaign with the seed `seed`, the largest first. `season` is that of the year, 0
    /// (winter) to 3; `main_years` the protection from which a road is a main road.
    pub fn running(
        &self,
        graph: &Graph,
        main_years: f64,
        seed: u64,
        number: i32,
        season: usize,
    ) -> Vec<Work> {
        let main = |link: &usize| {
            let l = &graph.links[*link];
            l.mode == Mode::Road && !l.abroad && l.protection_years >= main_years
        };
        let links: Vec<usize> = (0..graph.links.len()).filter(main).collect();
        let km: f64 = links.iter().map(|l| graph.links[*l].km).sum();
        let start = f64::from(number * SEASON_DAYS);
        let end = start + f64::from(SEASON_DAYS);
        let middle = self.size.value.at(0.5);
        let mut out = Vec::new();
        for k in number - LONGEST..=number {
            let of_year = (season as i32 + k - number).rem_euclid(4) as usize;
            for &link in &links {
                let mut s = seed ^ STREAM;
                for x in [link as u64, i64::from(k) as u64] {
                    s ^= x;
                    s = rng::next_u64(&mut s);
                }
                let share = graph.links[link].km / km * self.begin.value[of_year];
                // Poisson: contracts until the sum of the waiting times is over the mean.
                let wait = |s: &mut u64| -(1.0 - rng::next_f64(s)).ln();
                let mut sum = wait(&mut s);
                while sum < self.per_year.value * share {
                    let meur = self.size.value.at(rng::next_f64(&mut s));
                    let d = &self.days.value;
                    let z = norm_inv(rng::next_f64(&mut s).clamp(1e-9, 1.0 - 1e-9));
                    let days = d.median * (meur / middle).powf(d.grows) * (d.spread * z).exp();
                    let days = days.clamp(1.0, f64::from(LONGEST * SEASON_DAYS));
                    let from = (f64::from(k) + rng::next_f64(&mut s)) * f64::from(SEASON_DAYS);
                    if from + days > start {
                        out.push(Work {
                            link,
                            meur,
                            days,
                            days_left: (from + days - end).max(0.0),
                            new: k == number,
                        });
                    }
                    sum += wait(&mut s);
                }
            }
        }
        out.sort_by(|a, b| b.meur.total_cmp(&a.meur).then(a.link.cmp(&b.link)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::graph::tests::square;
    use super::*;

    const TEXT: &str = include_str!("../../../../../regions/austria/transport_works.toml");
    const MAIN: f64 = 100.0;

    /// Two main roads, one three times as long as the other.
    fn setup() -> (Graph, WorksRules) {
        let mut g = square(0.0, 1);
        for l in &mut g.links {
            l.protection_years = 30.0;
        }
        for (id, km) in [("road:N0-N1", 30.0), ("road:N1-N3", 90.0)] {
            let l = g.link(id).unwrap();
            (g.links[l].protection_years, g.links[l].km) = (MAIN, km);
        }
        // Whatever the switch of the region says.
        let on = TEXT.replacen("enabled = false", "enabled = true", 1);
        (g, parse(&on).unwrap().unwrap())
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
    fn the_sizes_are_those_of_the_frozen_law() {
        let (_, r) = setup();
        let s = r.size.value;
        for (u, meur) in [(0.1, 0.90), (0.5, 2.22), (0.9, 12.94)] {
            assert!((s.at(u) / meur - 1.0).abs() < 0.01, "{u}: {}", s.at(u));
        }
        assert!((s.at(0.0) - s.least).abs() < 1e-3 && (s.at(1.0) / s.most - 1.0).abs() < 1e-3);
    }

    #[test]
    fn works_come_by_length_and_only_on_main_roads() {
        let (g, r) = setup();
        let years = 400;
        let mut n = vec![0.0; g.links.len()];
        let mut days = Vec::new();
        for k in 0..4 * years {
            for w in r.running(&g, MAIN, 7, k, k as usize % 4) {
                assert!(w.days_left < w.days || !w.new);
                assert!((r.size.value.least..=r.size.value.most).contains(&w.meur));
                if w.new {
                    n[w.link] += 1.0;
                    days.push(w.days);
                }
            }
        }
        // A new contract is missed only when it ends in its first season: none, because a season counts from its start.
        for (link, share) in [("road:N0-N1", 0.25), ("road:N1-N3", 0.75)] {
            let l = g.link(link).unwrap();
            let want = share * r.per_year.value * f64::from(years);
            assert!((n[l] - want).abs() < 4.0 * want.sqrt(), "{link}: {}", n[l]);
            n[l] = 0.0;
        }
        assert!(n.iter().all(|x| *x == 0.0));
        days.sort_by(f64::total_cmp);
        let median = days[days.len() / 2];
        // The median of the frozen law.
        assert!((median / 276.0 - 1.0).abs() < 0.03, "{median}");
    }

    #[test]
    fn works_go_on_in_the_next_season() {
        let (g, r) = setup();
        let now = r.running(&g, MAIN, 3, 40, 1);
        let next = r.running(&g, MAIN, 3, 41, 2);
        let goes_on: Vec<_> = now.iter().filter(|w| w.days_left > 0.0).collect();
        assert!(!goes_on.is_empty() && goes_on.len() < now.len());
        assert_eq!(goes_on.len(), next.iter().filter(|w| !w.new).count());
        for w in goes_on {
            assert!(next.iter().any(|x| x.meur == w.meur && x.days == w.days));
        }
        assert!(now.windows(2).all(|w| w[0].meur >= w[1].meur));
        assert_ne!(now, r.running(&g, MAIN, 4, 40, 1));
    }
}
