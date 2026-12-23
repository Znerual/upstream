//! How fast large blackouts were restored: rates from recorded curves and the test of what they depend on.
//!
//! The method was fixed before the first estimate:
//!
//! - The rate of a case is the slope of its curve between 20 % of the lost load and 80 %, or the last
//!   recorded share if the record ends earlier (at least 50 %). The delay is the time to the first 5 %.
//!   (Changed after the first look: the delay asks for a record that begins at 10 % or below. The first
//!   rule, more than three points, let in curves whose first point stands far above 5 %.)
//! - Rates and delays are compared as logarithms: they cannot be negative and differ by factors.
//! - Cases in the order of `restoration_cases.csv` (date, then name): the odd ones fit, the even ones
//!   are held out. A second test leaves out one case at a time.
//! - Four models: one constant; the size of the lost load; live neighbours; both. A driver is taken only
//!   if it lowers the error of the held-out cases in both tests.

pub const CASES: &str = include_str!("testdata/restoration_cases.csv");
pub const CURVES: &str = include_str!("testdata/restoration_curves.csv");

#[derive(Clone, Debug)]
pub struct Recorded {
    pub id: String,
    pub lost_mw: f64,
    /// Neighbours that stayed in operation gave voltage and power early.
    pub live: bool,
    /// Hours after the collapse, share of the lost load that is back.
    pub curve: Vec<(f64, f64)>,
}

/// Rows without comments and header. Commas stand only in the last, quoted column, which is not read.
fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .skip(1)
        .map(|l| l.split(',').collect())
}

pub fn parse(cases: &str, curves: &str) -> Result<Vec<Recorded>, String> {
    let number = |r: &[&str], k: usize| -> Result<f64, String> {
        r.get(k)
            .and_then(|x| x.parse().ok())
            .ok_or_else(|| format!("{r:?}: column {k}"))
    };
    let points: Vec<_> = rows(curves).collect();
    rows(cases)
        .map(|c| {
            let (before, left) = (number(&c, 8)?, number(&c, 9)?);
            let curve = points
                .iter()
                .filter(|q| q[0] == c[0])
                .map(|q| Ok((number(q, 1)?, (number(q, 2)? - left) / (before - left))))
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Recorded {
                id: c[0].to_string(),
                lost_mw: number(&c, 3)?,
                live: c[4] == "1",
                curve,
            })
        })
        .collect()
}

impl Recorded {
    /// First time at which the share is back, h; the curve starts at 0.
    pub fn time_to(&self, share: f64) -> Option<f64> {
        let mut last = (0.0, 0.0f64);
        for &(h, x) in &self.curve {
            if x >= share {
                return Some(last.0 + (h - last.0) * (share - last.1) / (x - last.1));
            }
            last = (h, x);
        }
        None
    }

    /// Share of the lost load restored per hour in the main part of the restoration.
    pub fn rate_per_h(&self) -> Option<f64> {
        let most = self.curve.iter().fold(0.0f64, |a, q| a.max(q.1)).min(0.8);
        if most < 0.5 {
            return None;
        }
        Some((most - 0.2) / (self.time_to(most)? - self.time_to(0.2)?))
    }

    /// Hours until 5 % of the lost load is back, where the record begins at 10 % or below.
    pub fn delay_h(&self) -> Option<f64> {
        let (_, first) = self.curve.iter().find(|q| q.1 > 0.0)?;
        (*first <= 0.1).then(|| self.time_to(0.05)).flatten()
    }

    /// Rate where the record begins at 20 % or below, so that no part of it is read from the time of the
    /// collapse.
    pub fn close_rate_per_h(&self) -> Option<f64> {
        let (_, first) = self.curve.iter().find(|q| q.1 > 0.0)?;
        (*first <= 0.2).then(|| self.rate_per_h()).flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    Constant,
    Size,
    Neighbours,
    Both,
}

pub const DRIVERS: [Driver; 4] = [
    Driver::Constant,
    Driver::Size,
    Driver::Neighbours,
    Driver::Both,
];

/// One value to be explained: its logarithm, the logarithm of the lost load in GW, live neighbours.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub ln_value: f64,
    pub ln_gw: f64,
    pub live: f64,
}

impl Sample {
    pub fn new(case: &Recorded, value: f64) -> Self {
        Self {
            ln_value: value.ln(),
            ln_gw: (case.lost_mw / 1000.0).ln(),
            live: f64::from(u8::from(case.live)),
        }
    }

    fn row(&self, d: Driver) -> Vec<f64> {
        match d {
            Driver::Constant => vec![1.0],
            Driver::Size => vec![1.0, self.ln_gw],
            Driver::Neighbours => vec![1.0, self.live],
            Driver::Both => vec![1.0, self.ln_gw, self.live],
        }
    }
}

/// Least squares on the logarithms.
#[derive(Clone, Debug)]
pub struct Fit {
    pub driver: Driver,
    pub coefficients: Vec<f64>,
    pub standard_errors: Vec<f64>,
    /// Standard deviation of the residuals.
    pub spread: f64,
}

/// Solves `a x = b` and returns the inverse of `a` too (Gauss-Jordan).
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<(Vec<f64>, Vec<Vec<f64>>)> {
    let n = b.len();
    let mut inverse: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    for i in 0..n {
        let k = (i..n).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs()))?;
        a.swap(i, k);
        b.swap(i, k);
        inverse.swap(i, k);
        let d = a[i][i];
        if d.abs() < 1e-9 {
            return None;
        }
        a[i].iter_mut().for_each(|x| *x /= d);
        inverse[i].iter_mut().for_each(|x| *x /= d);
        b[i] /= d;
        for r in (0..n).filter(|r| *r != i) {
            let f = a[r][i];
            for c in 0..n {
                a[r][c] -= f * a[i][c];
                inverse[r][c] -= f * inverse[i][c];
            }
            b[r] -= f * b[i];
        }
    }
    Some((b, inverse))
}

impl Fit {
    /// `None` when the samples cannot tell the coefficients apart.
    pub fn new(driver: Driver, samples: &[Sample]) -> Option<Self> {
        let x: Vec<Vec<f64>> = samples.iter().map(|s| s.row(driver)).collect();
        let k = x.first()?.len();
        if samples.len() <= k {
            return None;
        }
        let sum = |f: &dyn Fn(usize) -> f64| (0..samples.len()).map(f).sum::<f64>();
        let a = (0..k)
            .map(|i| (0..k).map(|j| sum(&|r| x[r][i] * x[r][j])).collect())
            .collect();
        let b = (0..k)
            .map(|i| sum(&|r| x[r][i] * samples[r].ln_value))
            .collect();
        let (coefficients, inverse) = solve(a, b)?;
        let mut fit = Self {
            driver,
            coefficients,
            standard_errors: Vec::new(),
            spread: 0.0,
        };
        let squares: f64 = samples.iter().map(|s| fit.error(s).powi(2)).sum();
        fit.spread = (squares / (samples.len() - k) as f64).sqrt();
        fit.standard_errors = (0..k)
            .map(|i| fit.spread * inverse[i][i].max(0.0).sqrt())
            .collect();
        Some(fit)
    }

    pub fn predict(&self, s: &Sample) -> f64 {
        s.row(self.driver)
            .iter()
            .zip(&self.coefficients)
            .map(|(x, c)| x * c)
            .sum()
    }

    pub fn error(&self, s: &Sample) -> f64 {
        s.ln_value - self.predict(s)
    }
}

fn rms(errors: &[f64]) -> f64 {
    (errors.iter().map(|e| e * e).sum::<f64>() / errors.len() as f64).sqrt()
}

/// Root mean square error of the logarithm on the held-out half, and with one case left out at a time.
pub fn held_out(driver: Driver, samples: &[(usize, Sample)]) -> Option<(f64, f64)> {
    let half = |odd: usize| -> Vec<Sample> {
        samples
            .iter()
            .filter(|s| s.0 % 2 == odd)
            .map(|s| s.1)
            .collect()
    };
    let fit = Fit::new(driver, &half(0))?;
    let split: Vec<f64> = half(1).iter().map(|s| fit.error(s)).collect();
    let one: Vec<f64> = (0..samples.len())
        .map(|k| {
            let rest: Vec<Sample> = samples
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != k)
                .map(|(_, s)| s.1)
                .collect();
            Some(Fit::new(driver, &rest)?.error(&samples[k].1))
        })
        .collect::<Option<_>>()?;
    Some((rms(&split), rms(&one)))
}
