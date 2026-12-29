//! Price spikes of imported food after the record as a scenario card: a feature of class C (`docs/design/feature-classes.md`,
//! `docs/design/food-price-spikes.md`, option a). No tested law says when a spike comes, so nothing in the game causes one.
//!
//! - The chance of a year is a property of the campaign, drawn once and evenly from the 80 % interval of Clopper and Pearson of
//!   the recorded frequency. It counts episodes: spike years that follow each other are one.
//! - The size of a spike is that of a recorded episode, its highest year. Half of it comes again in the year after.
//! - The draws have a stream of their own by seed and year. Nothing the player does moves them, and a preview has none.

use std::collections::BTreeMap;

use super::FoodConfig;

/// Confidence of the interval of the chance.
const CONFIDENCE: f64 = 0.8;
const STREAM: u64 = 0xF00D_5CA1_E0CA_4D01;

/// A recorded episode: its years and the largest excess of the index.
#[derive(Clone, Debug, PartialEq)]
pub struct Episode {
    pub years: Vec<i32>,
    pub size: f64,
}

/// What a message says about a drawn spike.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Drawn {
    /// Recorded episodes and the years of the record.
    pub episodes: usize,
    pub years: usize,
    /// World crises that the measure misses.
    pub not_seen: Vec<i32>,
}

/// The draw of a campaign.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Card {
    seed: u64,
    chance: f64,
}

/// The episodes of a record of the price index.
pub fn episodes(record: &BTreeMap<i32, f64>, threshold: f64) -> Vec<Episode> {
    let mut out: Vec<Episode> = Vec::new();
    for (year, p) in record.iter().filter(|(_, p)| **p > 1.0 + threshold) {
        match out.last_mut() {
            Some(e) if e.years.last() == Some(&(year - 1)) => {
                e.years.push(*year);
                e.size = e.size.max(p - 1.0);
            }
            _ => out.push(Episode {
                years: vec![*year],
                size: p - 1.0,
            }),
        }
    }
    out
}

/// Chance of at most `k` events in `n` years at the chance `p` of a year.
fn at_most(k: usize, n: usize, p: f64) -> f64 {
    let mut term = (1.0 - p).powi(n as i32);
    let mut sum = term;
    for i in 0..k.min(n) {
        term *= (n - i) as f64 / (i + 1) as f64 * p / (1.0 - p);
        sum += term;
    }
    sum
}

/// Interval of Clopper and Pearson of the chance of a year, from `k` events in `n` years.
pub fn interval(k: usize, n: usize) -> (f64, f64) {
    let tail = 0.5 * (1.0 - CONFIDENCE);
    // The value of a falling function `f` at which it reaches `y`.
    let solve = |y: f64, f: &dyn Fn(f64) -> f64| {
        let (mut a, mut b) = (0.0, 1.0);
        for _ in 0..60 {
            let m = 0.5 * (a + b);
            if f(m) > y { a = m } else { b = m }
        }
        0.5 * (a + b)
    };
    let low = if k == 0 {
        0.0
    } else {
        solve(1.0 - tail, &|p| at_most(k - 1, n, p))
    };
    let high = if k >= n {
        1.0
    } else {
        solve(tail, &|p| at_most(k, n, p))
    };
    (low, high)
}

impl FoodConfig {
    /// Range of the chance of a spike in a year.
    pub fn chance_range(&self) -> (f64, f64) {
        interval(self.episodes.len(), self.price_record.len())
    }

    /// What a message says about the spike of `year`; none for a year of the record.
    pub fn drawn(&self, year: i32) -> Option<Drawn> {
        (year > self.last_record_year()).then(|| Drawn {
            episodes: self.episodes.len(),
            years: self.price_record.len(),
            not_seen: self.region.crises_not_seen.clone(),
        })
    }
}

impl Card {
    /// The draw of a new campaign; none without a recorded episode.
    pub fn new(f: &FoodConfig, seed: u64) -> Option<Self> {
        let mut s = seed ^ STREAM;
        let (low, high) = f.chance_range();
        let drawn = crate::rng::next_f64(&mut s);
        let chance = low + (high - low) * f.params.prices.card_position.unwrap_or(drawn);
        (!f.episodes.is_empty()).then_some(Self { seed: s, chance })
    }

    /// A preview does not know the spikes to come: its future has none.
    pub fn hide(&mut self) {
        self.chance = 0.0;
    }

    /// Index, whether the year is a spike, and the carry, as [`super::price_index`].
    pub(super) fn price_index(&self, f: &FoodConfig, year: i32, carry: f64) -> (f64, bool, f64) {
        let mut s = self.seed ^ (year as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let spike = crate::rng::next_f64(&mut s) < self.chance;
        let which = (crate::rng::next_f64(&mut s) * f.episodes.len() as f64) as usize;
        let excess = match f.episodes.get(which) {
            Some(e) if spike => e.size,
            _ => 0.0,
        };
        let excess = match f.params.prices.card_position {
            Some(x) if spike => {
                let sizes = || f.episodes.iter().map(|e| e.size);
                let (low, high) = (
                    sizes().fold(f64::MAX, f64::min),
                    sizes().fold(0.0, f64::max),
                );
                low + (high - low) * x
            }
            _ => excess,
        };
        (1.0 + excess + carry, spike, 0.5 * excess)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::config;
    use super::*;

    #[test]
    fn the_interval_is_that_of_clopper_and_pearson() {
        let (low, high) = interval(5, 64);
        assert!(
            (low - 0.039).abs() < 0.001 && (high - 0.140).abs() < 0.001,
            "{low} {high}"
        );
        assert_eq!(interval(0, 10).0, 0.0);
        assert_eq!(interval(10, 10).1, 1.0);
    }

    #[test]
    fn spike_years_in_a_row_are_one_episode() {
        let record = [(1, 1.0), (2, 1.09), (3, 1.12), (4, 1.0), (5, 1.2)]
            .into_iter()
            .collect();
        let e = episodes(&record, 0.08);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].years, [2, 3]);
        assert!((e[0].size - 0.12).abs() < 1e-12);
    }

    #[test]
    fn spikes_have_recorded_sizes_and_a_chance_inside_the_range() {
        let f = config();
        let (low, high) = f.chance_range();
        let first = f.last_record_year() + 1;
        let mut spikes = 0;
        for seed in 0..40 {
            let c = Card::new(&f, seed).expect("episodes in the record");
            assert!((low..=high).contains(&c.chance));
            assert_eq!(Some(c), Card::new(&f, seed));
            for year in first..first + 100 {
                let (p, spike, carry) = c.price_index(&f, year, 0.0);
                assert!(spike == f.episodes.iter().any(|e| p == 1.0 + e.size));
                assert_eq!(carry, 0.5 * (p - 1.0));
                spikes += usize::from(spike);
            }
        }
        let share = spikes as f64 / 4000.0;
        assert!((share - 0.5 * (low + high)).abs() < 0.02, "{share}");
        let mut hidden = Card::new(&f, 1).unwrap();
        hidden.hide();
        assert!((first..first + 100).all(|y| !hidden.price_index(&f, y, 0.0).1));
        assert!(f.drawn(first).is_some() && f.drawn(first - 1).is_none());
    }

    #[test]
    fn a_measurement_can_hold_the_card_at_an_end_of_its_range() {
        let mut f = config();
        let (low, high) = f.chance_range();
        for (x, chance) in [(0.0, low), (1.0, high)] {
            f.params.prices.card_position = Some(x);
            let c = Card::new(&f, 7).expect("card");
            assert!((c.chance - chance).abs() < 1e-12);
            let sizes = f.episodes.iter().map(|e| e.size);
            let want = if x == 0.0 {
                sizes.fold(f64::MAX, f64::min)
            } else {
                sizes.fold(0.0, f64::max)
            };
            let spikes: Vec<f64> = (2030..2330)
                .map(|y| c.price_index(&f, y, 0.0))
                .filter(|p| p.1)
                .map(|p| p.0 - 1.0)
                .collect();
            assert!(!spikes.is_empty() && spikes.iter().all(|s| (s - want).abs() < 1e-12));
        }
    }
}
