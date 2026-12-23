//! Long records of GDP: are there cycles of fixed length, and how long are the waits between crises
//! (`docs/modules/economy.md`, section 3a)? Used by `examples/economy2_cycles.rs`; the game reads only the results in the rules table.
//!
//! **Cycles.** The growth of every country is compared with an autoregression of first order ("red noise"). The power of the
//! growth at a period is the share of its variance that a sine and a cosine of this period explain, which also works with gaps (Lomb
//! and Scargle). The null distribution comes from simulated autoregressions with the same gaps, whose shocks are drawn by year for
//! all countries together, so that a common world cycle does not count as many witnesses.
//!
//! **Waits.** A crisis is a fall of GDP per head from a peak by at least a threshold. The years from its end to the next start
//! follow a Weibull distribution; shape 1 is a constant hazard without memory, above 1 crises become more likely with time.

use std::collections::BTreeMap;

use super::csv::Csv;
use super::estimate::least_squares;
use crate::rng;

/// 100 x log of GDP per head by country and year.
pub type Panel = BTreeMap<String, BTreeMap<i32, f64>>;

pub fn parse(text: &str) -> Result<Panel, String> {
    let t = Csv::parse("long_gdp.csv", text)?;
    let (c, y, g) = (
        t.column("country")?,
        t.numbers("year")?,
        t.numbers("gdppc")?,
    );
    let mut out = Panel::new();
    for r in 0..t.len() {
        out.entry(t.text(r, c).into())
            .or_default()
            .insert(y[r] as i32, 100.0 * g[r].ln());
    }
    Ok(out)
}

/// Growth of the years in `years` for which `use_year` holds; NaN elsewhere.
pub fn growth(
    levels: &BTreeMap<i32, f64>,
    years: (i32, i32),
    use_year: &dyn Fn(i32) -> bool,
) -> Vec<f64> {
    (years.0..=years.1)
        .map(|y| match (levels.get(&y), levels.get(&(y - 1))) {
            (Some(a), Some(b)) if use_year(y) => a - b,
            _ => f64::NAN,
        })
        .collect()
}

/// Mean, persistence and shocks (NaN where one of the two years is missing).
pub fn autoregression(g: &[f64]) -> (f64, f64, Vec<f64>) {
    let (x, y): (Vec<Vec<f64>>, Vec<f64>) = g
        .windows(2)
        .filter(|w| w[0].is_finite() && w[1].is_finite())
        .map(|w| (vec![1.0, w[0]], w[1]))
        .unzip();
    let b = least_squares(&x, &y).unwrap_or(vec![0.0, 0.0]);
    let e = std::iter::once(f64::NAN)
        .chain(g.windows(2).map(|w| w[1] - b[0] - b[1] * w[0]))
        .collect();
    (b[0] / (1.0 - b[1]).max(0.05), b[1], e)
}

/// Share of the variance that a wave of `period` years explains.
pub fn power(g: &[f64], period: f64) -> f64 {
    let points: Vec<(f64, f64)> = g
        .iter()
        .enumerate()
        .filter(|x| x.1.is_finite())
        .map(|(i, x)| (i as f64, *x))
        .collect();
    let x: Vec<Vec<f64>> = points
        .iter()
        .map(|(t, _)| {
            let a = std::f64::consts::TAU * t / period;
            vec![1.0, a.cos(), a.sin()]
        })
        .collect();
    let y: Vec<f64> = points.iter().map(|p| p.1).collect();
    let mean = y.iter().sum::<f64>() / y.len() as f64;
    let all: f64 = y.iter().map(|y| (y - mean).powi(2)).sum();
    let left: f64 = least_squares(&x, &y).map_or(all, |b| {
        x.iter()
            .zip(&y)
            .map(|(x, y)| (y - x.iter().zip(&b).map(|(x, b)| x * b).sum::<f64>()).powi(2))
            .sum()
    });
    1.0 - left / all.max(1e-12)
}

/// Periods of a band, evenly spaced in frequency.
pub fn periods(band: (f64, f64)) -> Vec<f64> {
    const STEPS: usize = 8;
    (0..STEPS)
        .map(|k| {
            let f = k as f64 / (STEPS - 1) as f64;
            1.0 / ((1.0 - f) / band.0 + f / band.1)
        })
        .collect()
}

/// Mean power of the countries in every band.
fn band_power(all: &[Vec<f64>], bands: &[(f64, f64)]) -> Vec<f64> {
    bands
        .iter()
        .map(|b| {
            let p = periods(*b);
            let sum: f64 = all
                .iter()
                .flat_map(|g| p.iter().map(move |t| power(g, *t)))
                .sum();
            sum / (all.len() * p.len()) as f64
        })
        .collect()
}

/// Mean power by band and the share of `runs` red-noise panels with at least as much.
pub fn red_noise_test(
    all: &[Vec<f64>],
    bands: &[(f64, f64)],
    runs: usize,
    seed: u64,
) -> Vec<(f64, f64)> {
    let found = band_power(all, bands);
    let fits: Vec<_> = all.iter().map(|g| autoregression(g)).collect();
    let years: Vec<usize> = (0..all[0].len())
        .filter(|t| fits.iter().filter(|f| f.2[*t].is_finite()).count() * 2 > all.len())
        .collect();
    let mut seed = seed;
    let mut above = vec![0.0; bands.len()];
    const WARM: usize = 20;
    for _ in 0..runs {
        let drawn: Vec<usize> = (0..all[0].len() + WARM)
            .map(|_| years[(rng::next_f64(&mut seed) * years.len() as f64) as usize % years.len()])
            .collect();
        let panel: Vec<Vec<f64>> = all
            .iter()
            .zip(&fits)
            .map(|(g, (mean, keep, e))| {
                let mut x = 0.0;
                let path: Vec<f64> = drawn
                    .iter()
                    .map(|t| {
                        x = keep * x + if e[*t].is_finite() { e[*t] } else { 0.0 };
                        mean + x
                    })
                    .collect();
                path[WARM..]
                    .iter()
                    .zip(g)
                    .map(|(x, g)| if g.is_finite() { *x } else { f64::NAN })
                    .collect()
            })
            .collect();
        for (a, (p, f)) in above
            .iter_mut()
            .zip(band_power(&panel, bands).iter().zip(&found))
        {
            *a += f64::from(u8::from(p >= f));
        }
    }
    found
        .into_iter()
        .zip(above)
        .map(|(f, a)| (f, (a + 1.0) / (runs as f64 + 1.0)))
        .collect()
}

/// Errors of forecasts of the mean growth over `horizon` years: autoregression alone, and with the wave of the band that fits best
/// up to the origin.
pub fn wave_forecast(g: &[f64], band: (f64, f64), first: usize, horizon: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for o in first..g.len().saturating_sub(horizon) {
        let past = &g[..=o];
        let next = &g[o + 1..=o + horizon];
        if !g[o].is_finite() || next.iter().any(|x| !x.is_finite()) {
            continue;
        }
        let actual = next.iter().sum::<f64>() / horizon as f64;
        let ahead = |mean: f64, keep: f64, last: f64| {
            (1..=horizon)
                .map(|h| mean + keep.powi(h as i32) * (last - mean))
                .sum::<f64>()
                / horizon as f64
        };
        let (mean, keep, _) = autoregression(past);
        let plain = ahead(mean, keep, g[o]);
        let best = periods(band)
            .into_iter()
            .max_by(|a, b| power(past, *a).total_cmp(&power(past, *b)))
            .unwrap_or(band.0);
        let wave = |t: usize, b: &[f64]| {
            let a = std::f64::consts::TAU * t as f64 / best;
            b[1] * a.cos() + b[2] * a.sin()
        };
        let (x, y): (Vec<Vec<f64>>, Vec<f64>) = past
            .iter()
            .enumerate()
            .filter(|p| p.1.is_finite())
            .map(|(t, x)| {
                let a = std::f64::consts::TAU * t as f64 / best;
                (vec![1.0, a.cos(), a.sin()], *x)
            })
            .unzip();
        let Some(b) = least_squares(&x, &y) else {
            continue;
        };
        let rest: Vec<f64> = past
            .iter()
            .enumerate()
            .map(|(t, x)| x - wave(t, &b))
            .collect();
        let (mean, keep, _) = autoregression(&rest);
        let with = ahead(mean, keep, rest[o])
            + (o + 1..=o + horizon).map(|t| wave(t, &b)).sum::<f64>() / horizon as f64;
        out.push((plain - actual, with - actual));
    }
    out
}

/// Crises of a country in `years`: first and last year of every fall from a peak by at least `depth` percent.
pub fn crises(levels: &BTreeMap<i32, f64>, years: (i32, i32), depth: f64) -> Vec<(i32, i32)> {
    let limit = -100.0 * (1.0 - depth / 100.0).ln();
    let mut out: Vec<(i32, i32)> = Vec::new();
    let mut peak: Option<(i32, f64)> = None;
    let mut low: Option<(i32, f64)> = None;
    let close = |peak: Option<(i32, f64)>, low: Option<(i32, f64)>, out: &mut Vec<(i32, i32)>| {
        if let (Some(p), Some(l)) = (peak, low)
            && p.1 - l.1 >= limit
        {
            out.push((p.0 + 1, l.0));
        }
    };
    for (y, x) in levels.range(years.0..=years.1) {
        // A year without a fall ends the crisis.
        match low.or(peak) {
            Some((_, last)) if *x < last => low = Some((*y, *x)),
            _ => {
                close(peak, low, &mut out);
                (peak, low) = (Some((*y, *x)), None);
            }
        }
    }
    close(peak, low, &mut out);
    out
}

/// Waits between crises: years from the end of one to the start of the next, and whether the wait ended (false: the record did).
pub fn waits(crises: &[(i32, i32)], end: i32) -> Vec<(f64, bool)> {
    let mut out: Vec<(f64, bool)> = crises
        .windows(2)
        .map(|w| (f64::from(w[1].0 - w[0].1), true))
        .collect();
    if let Some(last) = crises.last().filter(|l| l.1 < end) {
        out.push((f64::from(end - last.1), false));
    }
    out
}

/// Weibull distribution of waits, by maximum likelihood with censoring: shape, scale, and twice the gain of the log likelihood over
/// shape 1 (chi squared with one degree of freedom: above 3.84 significant at 5 %).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weibull {
    pub shape: f64,
    pub scale: f64,
    pub gain: f64,
    /// Mean wait with shape 1, years.
    pub constant: f64,
}

pub fn weibull(waits: &[(f64, bool)]) -> Option<Weibull> {
    let ended = waits.iter().filter(|w| w.1).count() as f64;
    if ended < 3.0 {
        return None;
    }
    // Waits are known to the year: half a year is taken off, so that a wait of one year has a place inside the distribution.
    let t: Vec<(f64, bool)> = waits.iter().map(|w| ((w.0 - 0.5).max(0.5), w.1)).collect();
    let at = |k: f64| -> (f64, f64) {
        let sum: f64 = t.iter().map(|w| w.0.powf(k)).sum();
        let scale = (sum / ended).powf(1.0 / k);
        let logs: f64 = t.iter().filter(|w| w.1).map(|w| w.0.ln()).sum();
        (
            ended * (k.ln() - k * scale.ln()) + (k - 1.0) * logs - ended,
            scale,
        )
    };
    let (mut low, mut high) = (0.2_f64, 6.0_f64);
    for _ in 0..100 {
        let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if at(a).0 < at(b).0 { low = a } else { high = b }
    }
    let shape = (low + high) / 2.0;
    let ((best, scale), (one, constant)) = (at(shape), at(1.0));
    Some(Weibull {
        shape,
        scale,
        gain: 2.0 * (best - one),
        constant: constant + 0.5,
    })
}

/// Quarters between the peaks of a series of deviations from the trend: a peak is the highest value within `half` quarters on both
/// sides and above the trend.
pub fn peak_distances(gap: &[f64], half: usize) -> Vec<usize> {
    let peaks: Vec<usize> = (half..gap.len().saturating_sub(half))
        .filter(|i| gap[*i] > 0.0 && (i - half..=i + half).all(|k| k == *i || gap[k] < gap[*i]))
        .collect();
    peaks.windows(2).map(|w| w[1] - w[0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize, keep: f64, seed: u64) -> Vec<f64> {
        let (mut s, mut x) = (seed, 0.0);
        (0..n)
            .map(|_| {
                let draw: f64 = (0..12).map(|_| rng::next_f64(&mut s)).sum::<f64>() - 6.0;
                x = keep * x + draw;
                x
            })
            .collect()
    }

    #[test]
    fn a_wave_is_found_and_red_noise_is_not() {
        let bands = [(3.0, 5.0), (7.0, 11.0)];
        let red: Vec<Vec<f64>> = (0..4).map(|k| noise(120, 0.4, 100 + k)).collect();
        let wave: Vec<Vec<f64>> = red
            .iter()
            .map(|g| {
                g.iter()
                    .enumerate()
                    .map(|(t, x)| x + 1.5 * (std::f64::consts::TAU * t as f64 / 9.0).sin())
                    .collect()
            })
            .collect();
        let p = red_noise_test(&wave, &bands, 200, 1);
        assert!(p[1].1 < 0.01, "{p:?}");
        let p = red_noise_test(&red, &bands, 200, 1);
        assert!(p.iter().all(|x| x.1 > 0.02), "{p:?}");
        let g = &wave[0];
        assert!(power(g, 9.0) > 2.0 * power(g, 5.0));
    }

    #[test]
    fn crises_and_waits_of_a_small_record() {
        let levels: BTreeMap<i32, f64> = [
            100.0, 110.0, 104.0, 102.0, 108.0, 107.0, 112.0, 100.0, 103.0,
        ]
        .iter()
        .zip(2000..)
        .map(|(x, y)| (y, 100.0 * f64::ln(*x)))
        .collect();
        let c = crises(&levels, (2000, 2008), 3.0);
        assert_eq!(c, vec![(2002, 2003), (2007, 2007)]);
        assert_eq!(waits(&c, 2008), vec![(4.0, true), (1.0, false)]);
    }

    #[test]
    fn the_shape_tells_a_clock_from_a_constant_hazard() {
        let mut s = 3_u64;
        let draw = |k: f64, s: &mut u64| {
            (0..400)
                .map(|_| {
                    (
                        0.5 + 15.0 * (-(1.0 - rng::next_f64(s)).ln()).powf(1.0 / k),
                        true,
                    )
                })
                .collect::<Vec<_>>()
        };
        let w = weibull(&draw(1.0, &mut s)).expect("waits");
        assert!((w.shape - 1.0).abs() < 0.15 && w.gain < 6.0, "{w:?}");
        let w = weibull(&draw(3.0, &mut s)).expect("waits");
        assert!((w.shape - 3.0).abs() < 0.4 && w.gain > 50.0, "{w:?}");
    }
}
