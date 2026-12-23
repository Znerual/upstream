//! Estimates of the business cycle from the quarterly record by ordinary least squares, and the backtest
//! (`docs/modules/economy.md`, sections 3 and 7).

use super::csv::Csv;
use super::cycle::{
    self, AREA_CONFIDENCE, AREA_GDP, CONSUMERS, CONSUMPTION, Coefficient, Cycle, EQUATIONS,
    EXPORTS, GAP, GDP, GOVERNMENT, INDUSTRY, INTEREST, INVESTMENT, Quarter, SHOCKS, Shock,
    UNEMPLOYMENT, VARIABLES,
};

/// Growth, balances and rates of the record by quarter, not yet as deviations; missing values are NaN.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// Index of the first quarter ([`cycle::quarter_index`]).
    pub first: i32,
    pub rows: Vec<Quarter>,
    /// 100 x log of GDP.
    pub log_gdp: Vec<f64>,
    /// Growth of the linear trend behind the gap, percent a quarter.
    pub slope: Vec<f64>,
    /// Quarters left out of every estimate (pandemic).
    pub excluded: (i32, i32),
}

/// Quarters of the trend behind the one-sided gap, and the fewest that give a trend.
const TREND: usize = 40;
const TREND_MIN: usize = 21;

impl Record {
    /// Reads `quarterly.csv`.
    pub fn parse(text: &str, excluded: (i32, i32)) -> Result<Self, String> {
        let t = Csv::parse("quarterly.csv", text)?;
        let quarters = (0..t.len())
            .map(|r| {
                cycle::quarter_index(t.text(r, 0))
                    .ok_or(format!("quarterly.csv row {}: quarter", r + 2))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if quarters.windows(2).any(|w| w[1] != w[0] + 1) || quarters.is_empty() {
            return Err("quarterly.csv: quarters not consecutive".into());
        }
        let column = |name: &str| -> Result<Vec<f64>, String> {
            let c = t.column(name)?;
            (0..t.len())
                .map(|r| Ok(t.maybe(r, c)?.unwrap_or(f64::NAN)))
                .collect()
        };
        let growth = |name: &str| -> Result<Vec<f64>, String> {
            let v = column(name)?;
            Ok((0..v.len())
                .map(|i| {
                    if i == 0 {
                        f64::NAN
                    } else {
                        100.0 * (v[i] / v[i - 1]).ln()
                    }
                })
                .collect())
        };
        let tenth = |name: &str| -> Result<Vec<f64>, String> {
            Ok(column(name)?.iter().map(|x| x / 10.0).collect())
        };
        let mut columns: Vec<Vec<f64>> = vec![Vec::new(); VARIABLES];
        for (k, name) in [
            (AREA_GDP, "gdp_area"),
            (EXPORTS, "exports"),
            (CONSUMPTION, "consumption"),
            (INVESTMENT, "investment"),
            (GOVERNMENT, "government"),
            (GDP, "gdp"),
        ] {
            columns[k] = growth(name)?;
        }
        columns[AREA_CONFIDENCE] = tenth("industry_confidence_area")?;
        columns[INDUSTRY] = tenth("industry_confidence")?;
        columns[CONSUMERS] = tenth("consumer_confidence")?;
        columns[INTEREST] = column("interest")?;
        columns[UNEMPLOYMENT] = column("unemployment")?;
        let log_gdp: Vec<f64> = column("gdp")?.iter().map(|x| 100.0 * x.ln()).collect();
        let outside = |i: usize| {
            let q = quarters[0] + i as i32;
            q < excluded.0 || q > excluded.1
        };
        let (mut gap, mut slope) = (vec![f64::NAN; t.len()], vec![f64::NAN; t.len()]);
        for i in TREND_MIN - 1..t.len() {
            let from = (i + 1).saturating_sub(TREND);
            let points: Vec<(f64, f64)> = (from..=i)
                .filter(|k| outside(*k))
                .map(|k| ((k - from) as f64, log_gdp[k]))
                .collect();
            let n = points.len() as f64;
            let (mx, my) = (
                points.iter().map(|p| p.0).sum::<f64>() / n,
                points.iter().map(|p| p.1).sum::<f64>() / n,
            );
            let b = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>()
                / points.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>();
            gap[i] = log_gdp[i] - (my + b * ((i - from) as f64 - mx));
            slope[i] = b;
        }
        columns[GAP] = gap;
        let rows = (0..t.len())
            .map(|i| std::array::from_fn(|k| columns[k][i]))
            .collect();
        Ok(Self {
            first: quarters[0],
            rows,
            log_gdp,
            slope,
            excluded,
        })
    }

    pub fn last(&self) -> i32 {
        self.first + self.rows.len() as i32 - 1
    }

    pub fn at(&self, quarter: i32) -> Option<&Quarter> {
        usize::try_from(quarter - self.first)
            .ok()
            .and_then(|i| self.rows.get(i))
    }

    pub fn is_excluded(&self, quarter: i32) -> bool {
        quarter >= self.excluded.0 && quarter <= self.excluded.1
    }

    /// Mean of every variable up to `end`, without the excluded quarters and missing values.
    pub fn means(&self, end: i32) -> Quarter {
        std::array::from_fn(|k| {
            let v: Vec<f64> = (self.first..=end)
                .filter(|q| !self.is_excluded(*q))
                .filter_map(|q| self.at(q).map(|r| r[k]))
                .filter(|x| x.is_finite())
                .collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        })
    }
}

/// Least squares of `y` on the columns of `x` (rows of equal length) by the normal equations with pivoting.
pub fn least_squares(x: &[Vec<f64>], y: &[f64]) -> Option<Vec<f64>> {
    let n = x.first()?.len();
    let mut a = vec![vec![0.0; n + 1]; n];
    for (row, y) in x.iter().zip(y) {
        for i in 0..n {
            for j in 0..n {
                a[i][j] += row[i] * row[j];
            }
            a[i][n] += row[i] * y;
        }
    }
    for c in 0..n {
        let p = (c..n).max_by(|p, q| a[*p][c].abs().total_cmp(&a[*q][c].abs()))?;
        if a[p][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, p);
        for r in 0..n {
            if r != c {
                let f = a[r][c] / a[c][c];
                let pivot = a[c].clone();
                a[r].iter_mut()
                    .zip(&pivot)
                    .skip(c)
                    .for_each(|(x, p)| *x -= f * p);
            }
        }
    }
    Some((0..n).map(|i| a[i][n] / a[i][i]).collect())
}

/// Estimated equations with constants.
#[derive(Clone, Debug)]
pub struct Estimates {
    pub equations: Vec<(usize, Vec<Coefficient>)>,
    pub constants: Vec<f64>,
    /// Standard deviation of the residuals by equation.
    pub deviation: Vec<f64>,
    /// Residuals of the equations of demand and confidence of the quarters in which all of them exist.
    pub residuals: Vec<(i32, [f64; SHOCKS - 1])>,
}

/// Estimates the equations on the quarters up to `end`. `with_gap` keeps the correction towards the trend.
pub fn estimate(r: &Record, end: i32, with_gap: bool) -> Result<Estimates, String> {
    let mut out = Estimates {
        equations: Vec::new(),
        constants: Vec::new(),
        deviation: Vec::new(),
        residuals: Vec::new(),
    };
    let mut by_quarter: Vec<Vec<(i32, f64)>> = Vec::new();
    for (y, terms) in EQUATIONS {
        let terms: Vec<_> = terms
            .iter()
            .filter(|t| with_gap || t.0 != GAP)
            .copied()
            .collect();
        let (mut xs, mut ys, mut quarters) = (Vec::new(), Vec::new(), Vec::new());
        for q in r.first + 1..=end.min(r.last()) {
            if r.is_excluded(q) || r.is_excluded(q - 1) {
                continue;
            }
            let (Some(now), Some(before)) = (r.at(q), r.at(q - 1)) else {
                continue;
            };
            let mut row = vec![1.0];
            row.extend(
                terms
                    .iter()
                    .map(|(v, lag)| if *lag == 0 { now[*v] } else { before[*v] }),
            );
            if now[y].is_finite() && row.iter().all(|x| x.is_finite()) {
                xs.push(row);
                ys.push(now[y]);
                quarters.push(q);
            }
        }
        let b = least_squares(&xs, &ys)
            .ok_or(format!("equation of {} not identified", cycle::NAMES[y]))?;
        let e: Vec<f64> = xs
            .iter()
            .zip(&ys)
            .map(|(x, y)| y - x.iter().zip(&b).map(|(x, b)| x * b).sum::<f64>())
            .collect();
        let sd = (e.iter().map(|x| x * x).sum::<f64>() / (e.len() as f64 - 1.0)).sqrt();
        out.deviation.push(sd);
        out.constants.push(b[0]);
        out.equations.push((
            y,
            terms
                .iter()
                .zip(&b[1..])
                .map(|((variable, lag), value)| Coefficient {
                    variable: *variable,
                    lag: *lag,
                    value: *value,
                })
                .collect(),
        ));
        by_quarter.push(quarters.into_iter().zip(e).collect());
    }
    for (q, first) in &by_quarter[0] {
        let mut row = [*first; SHOCKS - 1];
        let all = (1..SHOCKS - 1).all(|k| {
            by_quarter[k]
                .iter()
                .find(|(p, _)| p == q)
                .is_some_and(|(_, e)| {
                    row[k] = *e;
                    true
                })
        });
        if all {
            out.residuals.push((*q, row));
        }
    }
    Ok(out)
}

/// GDP growth that the weighted components do not explain (imports for final use, stocks, statistical difference).
fn identity(row: &Quarter, w: &[f64; 4]) -> f64 {
    row[GDP]
        - w[0] * row[CONSUMPTION]
        - w[1] * row[INVESTMENT]
        - w[2] * row[GOVERNMENT]
        - w[3] * row[EXPORTS]
}

/// Residuals with that of the GDP identity of the same quarter, centred.
pub fn with_identity(r: &Record, e: &Estimates, w: &[f64; 4]) -> Vec<(i32, Shock)> {
    let rest: Vec<f64> = e
        .residuals
        .iter()
        .map(|(q, _)| r.at(*q).map_or(f64::NAN, |row| identity(row, w)))
        .collect();
    let mean = rest.iter().sum::<f64>() / rest.len() as f64;
    e.residuals
        .iter()
        .zip(&rest)
        .map(|((q, row), x)| {
            let mut s = [0.0; SHOCKS];
            s[..SHOCKS - 1].copy_from_slice(row);
            s[SHOCKS - 1] = x - mean;
            (*q, s)
        })
        .collect()
}

/// Mean of the GDP identity up to `end`.
fn drift(r: &Record, end: i32, w: &[f64; 4]) -> f64 {
    let v: Vec<f64> = (r.first..=end)
        .filter(|q| !r.is_excluded(*q))
        .filter_map(|q| r.at(q).map(|row| identity(row, w)))
        .filter(|x| x.is_finite())
        .collect();
    v.iter().sum::<f64>() / v.len() as f64
}

/// Errors of the forecasts of cumulated GDP growth from one origin at one horizon, percentage points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForecastError {
    pub origin: i32,
    pub horizon: usize,
    pub model: f64,
    pub with_gap: f64,
    pub autoregression: f64,
    pub mean: f64,
    pub zero: f64,
    /// The outcome lies inside the 80 % band of the bootstrapped paths.
    pub inside: bool,
}

/// Cumulated GDP growth of `h` quarters from `origin`, with the constants of the estimates, percent.
fn forecast(
    e: &Estimates,
    w: &[f64; 4],
    drift: f64,
    slope: f64,
    origin: &Quarter,
    shocks: &[Shock],
) -> Vec<f64> {
    let model = Cycle {
        equations: e.equations.clone(),
        weights: *w,
        pool: Vec::new(),
        crisis: Vec::new(),
        crisis_chance: 0.0,
        quarters: (Vec::new(), Vec::new()),
    };
    let (mut last, mut sum) = (*origin, 0.0);
    shocks
        .iter()
        .map(|s| {
            let mut c = [0.0; SHOCKS];
            for k in 0..SHOCKS - 1 {
                c[k] = s[k] + e.constants[k];
            }
            c[SHOCKS - 1] = s[SHOCKS - 1] + drift;
            last = model.advance(&last, &c);
            last[GAP] -= slope;
            sum += last[GDP];
            sum
        })
        .collect()
}

/// Backtest with an expanding window: at every origin the equations are estimated again on the quarters up to it.
/// `weights(year)` gives the GDP weights of the input-output table known at the origin.
pub fn backtest(
    r: &Record,
    origins: (i32, i32),
    horizon: usize,
    paths: usize,
    weights: &dyn Fn(i32) -> [f64; 4],
) -> Result<Vec<ForecastError>, String> {
    let mut out = Vec::new();
    for o in origins.0..=origins.1 {
        let (Some(row), true) = (r.at(o), o + horizon as i32 <= r.last()) else {
            continue;
        };
        let (plain, gap) = (estimate(r, o, false)?, estimate(r, o, true)?);
        let w = weights(o.div_euclid(4));
        let d = drift(r, o, &w);
        let none = vec![[0.0; SHOCKS]; horizon];
        let slope = r.slope[(o - r.first) as usize];
        let model = forecast(&plain, &w, d, 0.0, row, &none);
        let with_gap = forecast(&gap, &w, d, slope, row, &none);
        // Autoregression of first order and the mean, on the same quarters.
        let (mut x, mut y, mut all) = (Vec::new(), Vec::new(), Vec::new());
        for q in r.first + 1..=o {
            let g = r.at(q).map_or(f64::NAN, |v| v[GDP]);
            if r.is_excluded(q) || !g.is_finite() {
                continue;
            }
            // The quarters of the model start in 1996.
            if q > r.first + 3 {
                all.push(g);
            }
            let before = r.at(q - 1).map_or(f64::NAN, |v| v[GDP]);
            if before.is_finite() && q > r.first + 4 {
                x.push(vec![1.0, before]);
                y.push(g);
            }
        }
        let b = least_squares(&x, &y).ok_or("autoregression not identified")?;
        let mean = all.iter().sum::<f64>() / all.len() as f64;
        let pool = with_identity(r, &plain, &w);
        let mut seed = o as u64;
        let mut ends: Vec<Vec<f64>> = vec![Vec::new(); horizon];
        for _ in 0..paths {
            let drawn: Vec<Shock> = (0..horizon)
                .map(|_| {
                    let k = (crate::rng::next_f64(&mut seed) * pool.len() as f64) as usize;
                    pool[k.min(pool.len() - 1)].1
                })
                .collect();
            for (h, v) in forecast(&plain, &w, d, 0.0, row, &drawn).iter().enumerate() {
                ends[h].push(*v);
            }
        }
        let i = (o - r.first) as usize;
        let (mut growth, mut ar) = (row[GDP], 0.0);
        for h in 1..=horizon {
            growth = b[0] + b[1] * growth;
            ar += growth;
            let actual = r.log_gdp[i + h] - r.log_gdp[i];
            let band = &mut ends[h - 1];
            band.sort_by(f64::total_cmp);
            let (low, high) = (quantile(band, 0.1), quantile(band, 0.9));
            out.push(ForecastError {
                origin: o,
                horizon: h,
                model: model[h - 1] - actual,
                with_gap: with_gap[h - 1] - actual,
                autoregression: ar - actual,
                mean: mean * h as f64 - actual,
                zero: -actual,
                inside: (low..=high).contains(&actual),
            });
        }
    }
    Ok(out)
}

/// Quantile of a sorted sample, linear between the points.
pub fn quantile(sorted: &[f64], p: f64) -> f64 {
    let x = p * (sorted.len() - 1) as f64;
    let i = x.floor() as usize;
    let next = sorted[(i + 1).min(sorted.len() - 1)];
    sorted[i] + (x - i as f64) * (next - sorted[i])
}

/// Statistic of Diebold and Mariano for equal squared errors of two forecasts `h` quarters ahead, with the small-sample
/// factor of Harvey, Leybourne and Newbold (1997); beyond +-2 the difference is significant at about 5 %.
pub fn diebold_mariano(a: &[f64], b: &[f64], h: usize) -> f64 {
    let d: Vec<f64> = a.iter().zip(b).map(|(x, y)| x * x - y * y).collect();
    let n = d.len() as f64;
    let mean = d.iter().sum::<f64>() / n;
    let cov = |lag: usize| -> f64 {
        (lag..d.len())
            .map(|i| (d[i] - mean) * (d[i - lag] - mean))
            .sum::<f64>()
            / n
    };
    let mut s = cov(0);
    for lag in 1..h.min(d.len()) {
        s += 2.0 * (1.0 - lag as f64 / h as f64) * cov(lag);
    }
    let h = h as f64;
    let correction = ((n + 1.0 - 2.0 * h + h * (h - 1.0) / n) / n)
        .max(0.0)
        .sqrt();
    mean / (s.max(1e-12) / n).sqrt() * correction
}
