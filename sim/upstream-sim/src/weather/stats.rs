//! Summary statistics of weather series used to fit and to validate the generator.
//!
//! All functions take plain slices; a "series" is one value per day starting at `first_day`.

use super::calendar::{civil_from_days, days_from_civil, days_in_month};

/// Basin mean of one variable from `days x units x variables` data; `weights` are per unit
/// (equal if `None`).
pub fn basin_mean(
    values: &[f32],
    units: usize,
    variables: usize,
    variable: usize,
    weights: Option<&[f64]>,
) -> Vec<f64> {
    let days = values.len() / (units * variables);
    let total: f64 = weights.map_or(units as f64, |w| w.iter().sum());
    (0..days)
        .map(|d| {
            (0..units)
                .map(|u| {
                    weights.map_or(1.0, |w| w[u])
                        * f64::from(values[(d * units + u) * variables + variable])
                })
                .sum::<f64>()
                / total
        })
        .collect()
}

/// Monthly and annual values of a daily series for the complete months and years it contains.
#[derive(Clone, Debug, PartialEq)]
pub struct PeriodTable {
    pub first_year: i64,
    /// `[year - first_year][month]`, NaN where the month is not complete.
    pub monthly: Vec<[f64; 12]>,
    /// `[year - first_year]`, NaN where the year is not complete.
    pub annual: Vec<f64>,
}

/// Monthly and annual sums (`sum = true`) or means of a daily series.
pub fn period_table(first_day: i64, series: &[f64], sum: bool) -> PeriodTable {
    let last_day = first_day + series.len() as i64 - 1;
    let (y0, _, _) = civil_from_days(first_day);
    let (y1, _, _) = civil_from_days(last_day);
    let mut monthly = vec![[f64::NAN; 12]; (y1 - y0 + 1) as usize];
    let mut annual = vec![f64::NAN; (y1 - y0 + 1) as usize];
    for y in y0..=y1 {
        let mut year_total = 0.0;
        let mut year_days = 0;
        let mut complete_year = true;
        for m in 1..=12 {
            let a = days_from_civil(y, m, 1);
            let n = days_in_month(y, m);
            if a < first_day || a + n - 1 > last_day {
                complete_year = false;
                continue;
            }
            let s: f64 = series[(a - first_day) as usize..(a - first_day + n) as usize]
                .iter()
                .sum();
            monthly[(y - y0) as usize][(m - 1) as usize] = if sum { s } else { s / n as f64 };
            year_total += s;
            year_days += n;
        }
        if complete_year {
            annual[(y - y0) as usize] = if sum {
                year_total
            } else {
                year_total / year_days as f64
            };
        }
    }
    PeriodTable {
        first_year: y0,
        monthly,
        annual,
    }
}

impl PeriodTable {
    /// Mean of each month over the years that have it.
    pub fn month_means(&self) -> [f64; 12] {
        std::array::from_fn(|m| mean(&self.monthly.iter().map(|r| r[m]).collect::<Vec<_>>()))
    }

    /// Standard deviation across years of each month.
    pub fn month_sds(&self) -> [f64; 12] {
        std::array::from_fn(|m| sd(&self.monthly.iter().map(|r| r[m]).collect::<Vec<_>>()))
    }

    pub fn annual_values(&self) -> Vec<f64> {
        self.annual
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .collect()
    }
}

/// Mean ignoring NaN.
pub fn mean(v: &[f64]) -> f64 {
    let (s, n) = v
        .iter()
        .filter(|x| x.is_finite())
        .fold((0.0, 0), |(s, n), x| (s + x, n + 1));
    s / n.max(1) as f64
}

/// Sample standard deviation ignoring NaN.
pub fn sd(v: &[f64]) -> f64 {
    let m = mean(v);
    let (s, n) = v
        .iter()
        .filter(|x| x.is_finite())
        .fold((0.0, 0), |(s, n), x| (s + (x - m).powi(2), n + 1));
    (s / (n.max(2) - 1) as f64).sqrt()
}

/// Pearson correlation of two equally long slices.
pub fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let (ma, mb) = (mean(a), mean(b));
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    sab / (saa * sbb).sqrt().max(1e-300)
}

/// Lag-`k` autocorrelation.
pub fn autocorrelation(v: &[f64], k: usize) -> f64 {
    if v.len() <= k + 2 {
        return f64::NAN;
    }
    correlation(&v[..v.len() - k], &v[k..])
}

/// Quantile (linear interpolation, `q` in [0, 1]) of an unsorted slice.
pub fn quantile(v: &[f64], q: f64) -> f64 {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if s.is_empty() {
        return f64::NAN;
    }
    s.sort_by(f64::total_cmp);
    let pos = q.clamp(0.0, 1.0) * (s.len() - 1) as f64;
    let i = pos.floor() as usize;
    let f = pos - i as f64;
    if i + 1 < s.len() {
        s[i] * (1.0 - f) + s[i + 1] * f
    } else {
        s[i]
    }
}

/// Lengths of the runs where `flag` is true (`want = true`) or false.
pub fn run_lengths(flags: &[bool], want: bool) -> Vec<usize> {
    let mut out = Vec::new();
    let mut run = 0;
    for &f in flags {
        if f == want {
            run += 1;
        } else if run > 0 {
            out.push(run);
            run = 0;
        }
    }
    if run > 0 {
        out.push(run);
    }
    out
}

/// Annual maxima of a daily series over the complete calendar years it covers.
pub fn annual_maxima(first_day: i64, series: &[f64]) -> Vec<f64> {
    let last_day = first_day + series.len() as i64 - 1;
    let (y0, _, _) = civil_from_days(first_day);
    let (y1, _, _) = civil_from_days(last_day);
    let mut out = Vec::new();
    for y in y0..=y1 {
        let a = days_from_civil(y, 1, 1);
        let b = days_from_civil(y + 1, 1, 1);
        if a >= first_day && b - 1 <= last_day {
            out.push(
                series[(a - first_day) as usize..(b - first_day) as usize]
                    .iter()
                    .copied()
                    .fold(f64::NEG_INFINITY, f64::max),
            );
        }
    }
    out
}

/// Return level of a Gumbel distribution fitted to annual maxima by L-moments (Hosking 1990),
/// for return period `years`.
pub fn gumbel_return_level(maxima: &[f64], years: f64) -> f64 {
    let mut s: Vec<f64> = maxima.iter().copied().filter(|x| x.is_finite()).collect();
    s.sort_by(f64::total_cmp);
    let n = s.len() as f64;
    if s.len() < 3 {
        return f64::NAN;
    }
    let b0 = s.iter().sum::<f64>() / n;
    let b1 = s
        .iter()
        .enumerate()
        .map(|(i, x)| i as f64 / (n - 1.0) * x)
        .sum::<f64>()
        / n;
    let l2 = 2.0 * b1 - b0;
    let scale = l2 / std::f64::consts::LN_2;
    let loc = b0 - std::f64::consts::EULER_GAMMA * scale;
    loc - scale * (-(1.0 - 1.0 / years).ln()).ln()
}

/// Sum over a sliding window of `n` values.
pub fn rolling_sum(v: &[f64], n: usize) -> Vec<f64> {
    if v.len() < n {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(v.len() - n + 1);
    let mut s: f64 = v[..n].iter().sum();
    out.push(s);
    for i in n..v.len() {
        s += v[i] - v[i - n];
        out.push(s);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_table_sums_complete_months_and_years_only() {
        let first = days_from_civil(2000, 1, 15);
        let n = (days_from_civil(2002, 12, 31) - first + 1) as usize;
        let series = vec![1.0; n];
        let t = period_table(first, &series, true);
        assert!(t.monthly[0][0].is_nan() && t.monthly[0][1] == 29.0);
        assert!(t.annual[0].is_nan() && t.annual[1] == 365.0 && t.annual[2] == 365.0);
        let m = period_table(first, &series, false);
        assert_eq!(m.annual[1], 1.0);
    }

    #[test]
    fn gumbel_levels_and_runs() {
        // Gumbel(loc 50, scale 10): the 100-year level is 50 + 10 * 4.6 = 96.0.
        let n = 4000;
        let maxima: Vec<f64> = (0..n)
            .map(|i| {
                let p = (i as f64 + 0.5) / n as f64;
                50.0 - 10.0 * (-p.ln()).ln()
            })
            .collect();
        assert!((gumbel_return_level(&maxima, 100.0) - 96.0).abs() < 0.3);
        assert_eq!(
            run_lengths(&[true, true, false, true, false, false], true),
            vec![2, 1]
        );
        assert_eq!(
            run_lengths(&[true, true, false, true, false, false], false),
            vec![1, 2]
        );
        assert_eq!(rolling_sum(&[1.0, 2.0, 3.0, 4.0], 2), vec![3.0, 5.0, 7.0]);
        assert!((autocorrelation(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 1) - 1.0).abs() < 1e-12);
    }
}
