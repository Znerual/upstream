//! Metrics for checking the frozen-ground index against soil temperature data.
//!
//! The index itself is [`crate::land::FrostParams`]. This module holds the verification logic
//! that `upstream-cli frost validate` uses: contingency scores (hit rate, false alarm rate,
//! Heidke skill score), the frost depth of a soil temperature profile, frozen-day counts per
//! winter, onset and thaw dates, an index series driven by temperature and snow depth, and a
//! grid search over the few constants of the index. Documentation: `docs/modules/soil-frost.md`.
//!
//! Dates are `YYYY-MM-DD` strings; winter `Y` runs from 1 October of `Y - 1` to 30 April of `Y`.
//! Heidke skill score (Heidke 1926): `2 (ad - bc) / ((a + c)(c + d) + (a + b)(b + d))` for the
//! 2 x 2 table with hits a, false alarms b, misses c and correct negatives d; 1 is perfect, 0
//! no better than chance (Wilks 2011, Statistical Methods in the Atmospheric Sciences, 3rd ed.,
//! section 8.2).

use crate::land::FrostParams;

/// Counts of a 2 x 2 contingency table of frozen / not frozen days.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contingency {
    /// Observed frozen, predicted frozen.
    pub hits: u64,
    /// Observed not frozen, predicted frozen.
    pub false_alarms: u64,
    /// Observed frozen, predicted not frozen.
    pub misses: u64,
    /// Observed not frozen, predicted not frozen.
    pub correct_negatives: u64,
}

impl Contingency {
    pub fn add(&mut self, observed: bool, predicted: bool) {
        match (observed, predicted) {
            (true, true) => self.hits += 1,
            (false, true) => self.false_alarms += 1,
            (true, false) => self.misses += 1,
            (false, false) => self.correct_negatives += 1,
        }
    }

    pub fn merge(&mut self, other: &Contingency) {
        self.hits += other.hits;
        self.false_alarms += other.false_alarms;
        self.misses += other.misses;
        self.correct_negatives += other.correct_negatives;
    }

    pub fn total(&self) -> u64 {
        self.hits + self.false_alarms + self.misses + self.correct_negatives
    }

    /// Observed frozen days, count.
    pub fn observed_frozen(&self) -> u64 {
        self.hits + self.misses
    }

    /// Hit rate (probability of detection): hits over observed frozen days; NaN without any.
    pub fn hit_rate(&self) -> f64 {
        ratio(self.hits, self.hits + self.misses)
    }

    /// False alarm rate (probability of false detection): false alarms over observed not
    /// frozen days; NaN without any.
    pub fn false_alarm_rate(&self) -> f64 {
        ratio(
            self.false_alarms,
            self.false_alarms + self.correct_negatives,
        )
    }

    /// False alarm ratio: false alarms over predicted frozen days; NaN without any.
    pub fn false_alarm_ratio(&self) -> f64 {
        ratio(self.false_alarms, self.hits + self.false_alarms)
    }

    /// Heidke skill score; NaN when the table has no variation in the observation or the
    /// prediction (the score is undefined there).
    pub fn heidke(&self) -> f64 {
        let (a, b, c, d) = (
            self.hits as f64,
            self.false_alarms as f64,
            self.misses as f64,
            self.correct_negatives as f64,
        );
        let denominator = (a + c) * (c + d) + (a + b) * (b + d);
        if denominator == 0.0 {
            f64::NAN
        } else {
            2.0 * (a * d - b * c) / denominator
        }
    }
}

fn ratio(n: u64, d: u64) -> f64 {
    if d == 0 {
        f64::NAN
    } else {
        n as f64 / d as f64
    }
}

/// Mid-depths of the four ERA5-Land soil layers (0-7, 7-28, 28-100 and 100-289 cm), cm.
pub const ERA5_LAYER_MID_CM: [f64; 4] = [3.5, 17.5, 64.0, 194.5];

/// Frost depth, cm, of a soil temperature profile `temperature_c` given at depths `depth_cm`
/// (increasing): the depth of the 0 degC isotherm found by linear interpolation between layer
/// mid-depths, taken at the deepest sign change from below to above zero. 0 when the first
/// layer is not below zero; the depth of the last layer when all layers are.
pub fn frost_depth_cm(depth_cm: &[f64], temperature_c: &[f64]) -> f64 {
    assert_eq!(depth_cm.len(), temperature_c.len());
    if temperature_c.is_empty() || temperature_c[0] >= 0.0 {
        return 0.0;
    }
    let mut depth = depth_cm[0];
    for k in 0..temperature_c.len() - 1 {
        if temperature_c[k] < 0.0 {
            if temperature_c[k + 1] >= 0.0 {
                let share = -temperature_c[k] / (temperature_c[k + 1] - temperature_c[k]);
                depth = depth_cm[k] + share * (depth_cm[k + 1] - depth_cm[k]);
            } else {
                depth = depth_cm[k + 1];
            }
        }
    }
    depth
}

/// Splits `YYYY-MM-DD` into (year, month, day).
pub fn parse_date(date: &str) -> Option<(i32, u32, u32)> {
    let mut parts = date.split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    Some((y, m, d))
}

/// Winter (year of the following spring) of a date, if it falls from 1 October to 30 April.
pub fn winter_of(date: &str) -> Option<i32> {
    let (y, m, _) = parse_date(date)?;
    match m {
        10..=12 => Some(y + 1),
        1..=4 => Some(y),
        _ => None,
    }
}

/// Whether the month is one of November to March (the months scored).
pub fn in_scoring_season(date: &str) -> bool {
    parse_date(date).is_some_and(|(_, m, _)| m >= 11 || m <= 3)
}

/// Days since 1 October of the winter's first year for a winter date (October 1 is 0).
fn winter_day(date: &str) -> Option<i64> {
    let (_, m, d) = parse_date(date)?;
    let winter = winter_of(date)?;
    let cumulative = |month: u32, leap: bool| -> i64 {
        // Days from 1 October to the first of `month` in the same winter.
        let feb = if leap { 29 } else { 28 };
        let lengths = [31, 30, 31, 31, feb, 31, 30]; // Oct Nov Dec Jan Feb Mar Apr
        let order = [10, 11, 12, 1, 2, 3, 4];
        let at = order.iter().position(|&o| o == month).unwrap();
        lengths[..at].iter().sum()
    };
    let leap = (winter % 4 == 0 && winter % 100 != 0) || winter % 400 == 0;
    Some(cumulative(m, leap) + i64::from(d) - 1)
}

/// Frozen-day statistics of one winter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WinterStats {
    pub winter: i32,
    /// Days with a value in the winter (1 October to 30 April).
    pub days: u32,
    /// Frozen days.
    pub frozen_days: u32,
    /// First day of the first spell of at least `min_spell` frozen days, days after 1 October.
    pub onset: Option<i64>,
    /// Last day of the last such spell, days after 1 October.
    pub thaw: Option<i64>,
}

/// Per-winter frozen-day counts and onset / thaw dates of a daily series (`None` = no value),
/// for winters with at least `min_days` valid days. Onset and thaw come from spells of at
/// least `min_spell` consecutive frozen days so that a single cold night does not count.
pub fn winter_stats(
    dates: &[String],
    frozen: &[Option<bool>],
    min_days: u32,
    min_spell: usize,
) -> Vec<WinterStats> {
    assert_eq!(dates.len(), frozen.len());
    let mut winters: std::collections::BTreeMap<i32, Vec<(i64, bool)>> = Default::default();
    for (date, state) in dates.iter().zip(frozen) {
        if let (Some(w), Some(day), Some(state)) = (winter_of(date), winter_day(date), state) {
            winters.entry(w).or_default().push((day, *state));
        }
    }
    winters
        .into_iter()
        .filter(|(_, v)| v.len() as u32 >= min_days)
        .map(|(winter, days)| {
            let frozen_days = days.iter().filter(|(_, f)| *f).count() as u32;
            let (mut onset, mut thaw) = (None, None);
            let mut run: Vec<i64> = Vec::new();
            let mut flush = |run: &mut Vec<i64>| {
                if run.len() >= min_spell {
                    onset.get_or_insert(run[0]);
                    thaw = Some(*run.last().unwrap());
                }
                run.clear();
            };
            for &(day, f) in &days {
                if !f {
                    flush(&mut run);
                } else {
                    if run.last().is_some_and(|&l| l + 1 != day) {
                        flush(&mut run);
                    }
                    run.push(day);
                }
            }
            flush(&mut run);
            WinterStats {
                winter,
                days: days.len() as u32,
                frozen_days,
                onset,
                thaw,
            }
        })
        .collect()
}

/// Advances the frost index through a daily series of air temperature (degrees C) and snow
/// depth (cm); a NaN temperature leaves the index unchanged (a gap in the data).
pub fn index_series(
    params: &FrostParams,
    temperature_c: &[f64],
    snow_depth_cm: &[f64],
) -> Vec<f64> {
    assert_eq!(temperature_c.len(), snow_depth_cm.len());
    let mut index = 0.0;
    temperature_c
        .iter()
        .zip(snow_depth_cm)
        .map(|(&t, &d)| {
            if t.is_finite() {
                // `advance` takes snow water equivalent over the density; pass depth directly by
                // choosing the equivalent water amount (mm) = depth (cm) * density / 100.
                index = params.advance(index, t, d.max(0.0) * params.snow_density / 100.0);
            }
            index
        })
        .collect()
}

/// Pearson correlation of two equally long series (NaN pairs skipped); NaN if undefined.
pub fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let pairs: Vec<(f64, f64)> = a
        .iter()
        .zip(b)
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|(&x, &y)| (x, y))
        .collect();
    let n = pairs.len() as f64;
    if n < 3.0 {
        return f64::NAN;
    }
    let (mx, my) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx).powi(2);
        syy += (y - my).powi(2);
    }
    sxy / (sxx * syy).sqrt()
}

/// Cut-offs of the index (degrees C days) tried by [`best_cutoff`]: 5 to 200 in steps of 5.
pub fn cutoff_grid() -> Vec<f64> {
    (1..=40).map(|k| 5.0 * f64::from(k)).collect()
}

/// Contingency table of the rule "frozen if the index exceeds `cutoff`" against observed
/// frozen days (`None` = no observation, skipped).
pub fn score_cutoff(index: &[f64], observed: &[Option<bool>], cutoff: f64) -> Contingency {
    let mut table = Contingency::default();
    for (&i, o) in index.iter().zip(observed) {
        if let Some(o) = o {
            table.add(*o, i > cutoff);
        }
    }
    table
}

/// Counts of index values per cut-off bin, split by the observed state, so that the tables
/// for all cut-offs of [`cutoff_grid`] come from one pass over the data.
#[derive(Clone, Debug, PartialEq)]
pub struct CutoffHistogram {
    frozen: Vec<u64>,
    not_frozen: Vec<u64>,
}

impl Default for CutoffHistogram {
    fn default() -> Self {
        let bins = cutoff_grid().len() + 1;
        Self {
            frozen: vec![0; bins],
            not_frozen: vec![0; bins],
        }
    }
}

impl CutoffHistogram {
    /// Bin of an index value: the number of cut-offs of the grid below it.
    fn bin(index: f64) -> usize {
        let last = cutoff_grid().len();
        if index <= 5.0 {
            0
        } else {
            (((index / 5.0).ceil() as usize).saturating_sub(1)).min(last)
        }
    }

    pub fn add(&mut self, index: f64, observed: bool) {
        let bin = Self::bin(index);
        if observed {
            self.frozen[bin] += 1;
        } else {
            self.not_frozen[bin] += 1;
        }
    }

    pub fn merge(&mut self, other: &CutoffHistogram) {
        for (a, b) in self.frozen.iter_mut().zip(&other.frozen) {
            *a += b;
        }
        for (a, b) in self.not_frozen.iter_mut().zip(&other.not_frozen) {
            *a += b;
        }
    }

    /// Table of the rule "frozen if the index exceeds `cutoff`" for the `k`-th grid cut-off
    /// (`k` from 0, cut-off `5 (k + 1)`).
    pub fn table(&self, k: usize) -> Contingency {
        // Predicted frozen: bins above k.
        let above = |v: &[u64]| v[k + 1..].iter().sum::<u64>();
        let below = |v: &[u64]| v[..=k].iter().sum::<u64>();
        Contingency {
            hits: above(&self.frozen),
            false_alarms: above(&self.not_frozen),
            misses: below(&self.frozen),
            correct_negatives: below(&self.not_frozen),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heidke_matches_a_worked_example() {
        // Finley's tornado forecasts (Wilks 2011, table 8.1): a = 28, b = 72, c = 23, d = 2680;
        // Heidke skill score 0.355.
        let t = Contingency {
            hits: 28,
            false_alarms: 72,
            misses: 23,
            correct_negatives: 2680,
        };
        assert!((t.heidke() - 0.355).abs() < 1e-3, "{}", t.heidke());
        assert!((t.hit_rate() - 28.0 / 51.0).abs() < 1e-12);
        assert!((t.false_alarm_rate() - 72.0 / 2752.0).abs() < 1e-12);
        assert!((t.false_alarm_ratio() - 0.72).abs() < 1e-12);
        let perfect = Contingency {
            hits: 5,
            correct_negatives: 10,
            ..Default::default()
        };
        assert!((perfect.heidke() - 1.0).abs() < 1e-12);
        assert!(Contingency::default().heidke().is_nan());
    }

    #[test]
    fn frost_depth_interpolates_the_zero_isotherm() {
        let depth = ERA5_LAYER_MID_CM;
        assert_eq!(frost_depth_cm(&depth, &[1.0, 2.0, 3.0, 4.0]), 0.0);
        // Surface layer -1, second +1: the isotherm lies halfway between the mid-depths.
        let d = frost_depth_cm(&depth, &[-1.0, 1.0, 3.0, 4.0]);
        assert!((d - 10.5).abs() < 1e-12, "{d}");
        // Frozen to the bottom.
        assert_eq!(frost_depth_cm(&depth, &[-5.0, -4.0, -3.0, -2.0]), 194.5);
        // An unfrozen pocket above a frozen layer is ignored in favour of the deepest crossing.
        let d = frost_depth_cm(&depth, &[-1.0, 1.0, -1.0, 1.0]);
        assert!(d > 17.5 && d < 194.5);
    }

    #[test]
    fn winters_split_at_october_and_spells_set_onset_and_thaw() {
        let mut dates = Vec::new();
        let mut frozen = Vec::new();
        // Winter 2001: 1 Oct 2000 to 30 Apr 2001; frozen 10-12 December and 20-22 January,
        // plus a single cold day on 1 November.
        for (y, m, d_max) in [
            (2000, 10, 31),
            (2000, 11, 30),
            (2000, 12, 31),
            (2001, 1, 31),
            (2001, 2, 28),
            (2001, 3, 31),
            (2001, 4, 30),
        ] {
            for d in 1..=d_max {
                dates.push(format!("{y}-{m:02}-{d:02}"));
                let f = (m == 12 && (10..=12).contains(&d))
                    || (m == 1 && (20..=22).contains(&d))
                    || (m == 11 && d == 1);
                frozen.push(Some(f));
            }
        }
        dates.push("2001-07-01".into());
        frozen.push(Some(true)); // summer day is not in any winter
        let w = winter_stats(&dates, &frozen, 100, 3);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].winter, 2001);
        assert_eq!(w[0].frozen_days, 7);
        // 10 December is 31 + 30 + 9 = 70 days after 1 October, 22 January is 31 + 30 + 31 + 21 = 113.
        assert_eq!(w[0].onset, Some(70));
        assert_eq!(w[0].thaw, Some(113));
    }

    #[test]
    fn index_series_follows_the_recursion_and_skips_gaps() {
        let p = FrostParams::default();
        let t = vec![-5.0, -5.0, f64::NAN, -5.0];
        let d = vec![0.0; 4];
        let s = index_series(&p, &t, &d);
        assert!((s[0] - 5.0).abs() < 1e-12);
        assert!((s[1] - (0.97 * 5.0 + 5.0)).abs() < 1e-12);
        assert_eq!(s[2], s[1]);
        // Snow depth in cm acts like the water equivalent of the model at the same density.
        let covered = index_series(&p, &[-5.0], &[40.0])[0];
        let by_swe = p.advance(0.0, -5.0, 100.0);
        assert!((covered - by_swe).abs() < 1e-12);
    }

    #[test]
    fn histogram_tables_equal_direct_scoring() {
        let index: Vec<f64> = (0..400).map(|k| (k as f64 * 0.7) % 190.0).collect();
        let observed: Vec<Option<bool>> =
            index.iter().map(|&i| Some(i > 60.0 && i < 160.0)).collect();
        let mut h = CutoffHistogram::default();
        for (&i, o) in index.iter().zip(&observed) {
            h.add(i, o.unwrap());
        }
        for (k, c) in cutoff_grid().into_iter().enumerate() {
            assert_eq!(h.table(k), score_cutoff(&index, &observed, c), "cutoff {c}");
        }
    }

    #[test]
    fn best_cutoff_separates_a_clean_signal() {
        let index: Vec<f64> = (0..100).map(|k| k as f64 * 2.0).collect();
        let observed: Vec<Option<bool>> = index.iter().map(|&i| Some(i > 90.0)).collect();
        let best = cutoff_grid()
            .into_iter()
            .map(|c| (score_cutoff(&index, &observed, c).heidke(), c))
            .fold((f64::MIN, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        assert!((best.1 - 90.0).abs() <= 5.0 && best.0 > 0.9, "{best:?}");
        assert!((correlation(&index, &index) - 1.0).abs() < 1e-12);
    }
}
