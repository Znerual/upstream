//! Third round of the voter model (`docs/modules/politics-voters.md`, section 15): camps that enter from zero, camps that vanish, and a
//! chance whose deviation grows with the measured volatility. The effects on the camps that stand stay those of [`super::panel`].

use serde::Deserialize;

use super::fit::minimum;
use super::model::{FLOOR, N, Shares, chance_deviation};
use super::normal;
use super::panel::{Case, SIX, Spread, unit};
use super::rules::Prior;
use crate::rng;

/// Largest share of a camp at its entry, and of all that enter at one election.
const LARGEST: f64 = 0.6;
/// Weight of the usual volatility in that of a country, values (as in the second round).
const VOLATILITY_WEIGHT: f64 = 10.0;
const FREE: Prior = [0.0, 100.0];
const SLOPE: Prior = [0.0, 1.0];

/// The frozen rule (`regions/common/voters_entry.toml`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Logit of the chance to enter: constant, logarithm of the family's share over 5 percent, votes at an earlier election,
    /// logarithm of the volatility over the usual one.
    pub enter: [f64; 4],
    /// Logarithm of the share at the entry: constant, family, earlier votes; and its deviation.
    pub size: [f64; 3],
    pub size_deviation: f64,
    /// Logit of the chance to vanish: constant, logarithm of the last share over 5 percent, logarithm of the elections in a row,
    /// volatility.
    pub exit: [f64; 4],
    /// Growth of the logarithm of the deviation per decade, and its addition in a young democracy.
    pub decade: f64,
    pub young: f64,
    /// Whether the forecast sets a camp to zero, or lets one enter, at a chance of 50 percent or more.
    pub threshold: bool,
    /// Deviation of the chance in a state election in 1990.
    #[serde(default)]
    pub states_deviation: f64,
    /// Whether the chance keeps the mean of a share and not its median (section 15.9).
    #[serde(default)]
    pub centred: bool,
    /// Whether the chance is drawn on the scale of shares ([`on_shares`]); then `centred` says nothing (section 24.1).
    #[serde(default)]
    pub on_shares: bool,
    /// Constants of the families beside the common ones (section 24.1).
    #[serde(default)]
    pub families: Families,
    /// `deviation` is that of 1990.
    pub spread: Spread,
}

/// Additions to the constants of [`Rule`] for each family; zero in the rounds before the sixth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Families {
    pub enter: [f64; SIX],
    pub size: [f64; SIX],
    pub exit: [f64; SIX],
}

/// What decides on one camp.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camp {
    pub last: f64,
    /// Share of the family abroad; of the camp in the nation at a state election.
    pub family: f64,
    pub returning: bool,
    /// Elections in a row with votes.
    pub stood: u32,
}

/// Chances of the camps at one election: to enter with the logarithm of the size, or to vanish.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chances {
    pub enter: Vec<f64>,
    pub size: Vec<f64>,
    pub exit: Vec<f64>,
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

fn family(share: f64) -> f64 {
    (share.max(FLOOR) / 0.05).ln()
}

/// Logarithm of the past volatility of a country over the usual one.
pub fn volatility(past: (f64, f64), usual: f64) -> f64 {
    let v = (VOLATILITY_WEIGHT * usual * usual + past.0) / (VOLATILITY_WEIGHT + past.1);
    0.5 * (v / (usual * usual)).ln()
}

impl Rule {
    /// The rule for the camp `i`.
    fn of(&self, i: usize) -> Rule {
        let mut r = *self;
        if i < SIX {
            r.enter[0] += self.families.enter[i];
            r.size[0] += self.families.size[i];
            r.exit[0] += self.families.exit[i];
        }
        r
    }

    pub fn enters(&self, c: &Camp, volatility: f64) -> f64 {
        let [a, b, d, e] = self.enter;
        logistic(a + b * family(c.family) + d * f64::from(u8::from(c.returning)) + e * volatility)
    }

    /// Logarithm of the median share at an entry.
    pub fn size(&self, c: &Camp) -> f64 {
        let [a, b, d] = self.size;
        a + b * family(c.family) + d * f64::from(u8::from(c.returning))
    }

    pub fn exits(&self, c: &Camp, volatility: f64) -> f64 {
        let [a, b, d, e] = self.exit;
        let age = f64::from(c.stood.max(1)).ln();
        logistic(a + b * (c.last.max(1e-4) / 0.05).ln() + d * age + e * volatility)
    }

    /// Chances of the camps; the last one (the small lists) neither enters nor vanishes.
    pub fn chances(&self, camps: &[Camp], volatility: f64) -> Chances {
        let mut out = Chances::default();
        for (i, c) in camps.iter().enumerate() {
            let (real, own) = (i != N - 1, self.of(i));
            let stands = c.last > 0.0;
            out.enter.push(if real && !stands {
                own.enters(c, volatility)
            } else {
                0.0
            });
            out.size.push(own.size(c));
            out.exit.push(if real && stands {
                own.exits(c, volatility)
            } else {
                0.0
            });
        }
        out
    }

    /// Logarithm of the factor on the deviation of 1990.
    pub fn growth(&self, year: f64, since: f64) -> f64 {
        self.decade * (year - 1990.0) / 10.0 + if since >= 1989.0 { self.young } else { 0.0 }
    }

    /// The forecast after the rule on the forecast `p` in which nobody enters or vanishes.
    pub fn forecast(&self, p: &Shares, c: &Chances) -> Shares {
        if !self.threshold {
            return *p;
        }
        let mut out = *p;
        for (p, exit) in out.iter_mut().zip(&c.exit) {
            if *exit >= 0.5 {
                *p = 0.0;
            }
        }
        let sizes = c.enter.iter().zip(&c.size);
        let new: Vec<f64> = sizes
            .map(|(enter, size)| {
                if *enter >= 0.5 {
                    size.exp().min(LARGEST)
                } else {
                    0.0
                }
            })
            .collect();
        together(&mut out, &new);
        out
    }
}

/// Scales the shares that stand to what the new ones leave.
fn together(p: &mut [f64], new: &[f64]) {
    let all: f64 = new.iter().sum();
    let k = if all > LARGEST { LARGEST / all } else { 1.0 };
    let sum: f64 = p.iter().sum();
    let left = 1.0 - k * all;
    for (p, n) in p.iter_mut().zip(new) {
        *p = if sum > 0.0 { *p * left / sum } else { 0.0 } + k * n;
    }
}

/// One election: exits, entries and the chance of the camps that stand. `p` is the forecast in which nobody enters or vanishes.
pub fn draw(p: &[f64], c: &Chances, r: &Rule, deviation: f64, rng: &mut u64) -> Vec<f64> {
    let w = super::panel::scale(r.spread.freedom, rng);
    if r.on_shares {
        return on_shares(p, c, r, w * deviation, rng);
    }
    let mut out = Vec::with_capacity(p.len());
    let mut new = Vec::with_capacity(p.len());
    // Every camp takes the same numbers whatever happens to it.
    for (i, p) in p.iter().enumerate() {
        let (u, z) = (rng::next_f64(rng), normal(rng));
        out.push(if u < c.exit[i] {
            0.0
        } else {
            let d = w * chance_deviation(deviation, *p);
            let kept = if r.centred { 0.5 * d * d } else { 0.0 };
            p * (d * z - kept).exp()
        });
        new.push(if u < c.enter[i] {
            (c.size[i] + r.size_deviation * z).exp().min(LARGEST)
        } else {
            0.0
        });
    }
    if out.iter().sum::<f64>() <= 0.0 {
        out.copy_from_slice(p);
    }
    together(&mut out, &new);
    out
}

/// The chance on the scale of shares: a Dirichlet draw with the forecast as mean and `deviation x sqrt(p (1 - p))` as deviation. A camp that
/// survives counts by its forecast over the chance to survive, so exits leave the expected shares as they are.
fn on_shares(p: &[f64], c: &Chances, r: &Rule, deviation: f64, rng: &mut u64) -> Vec<f64> {
    let mut mean = Vec::with_capacity(p.len());
    let mut new = Vec::with_capacity(p.len());
    for (i, p) in p.iter().enumerate() {
        let (u, z) = (rng::next_f64(rng), normal(rng));
        mean.push(if u < c.exit[i] {
            0.0
        } else {
            p / (1.0 - c.exit[i]).max(0.05)
        });
        new.push(if u < c.enter[i] {
            (c.size[i] + r.size_deviation * z).exp().min(LARGEST)
        } else {
            0.0
        });
    }
    if mean.iter().sum::<f64>() <= 0.0 {
        mean.copy_from_slice(p);
    }
    let all: f64 = mean.iter().sum();
    let weight = (1.0 / (deviation * deviation).max(1e-9) - 1.0).max(0.5);
    let mut out: Vec<f64> = mean
        .iter()
        .map(|m| {
            if *m > 0.0 {
                gamma(weight * m / all, rng)
            } else {
                0.0
            }
        })
        .collect();
    if out.iter().sum::<f64>() <= 0.0 {
        out.copy_from_slice(&mean);
    }
    together(&mut out, &new);
    out
}

/// A number of the gamma distribution with the scale one (Marsaglia and Tsang 2000).
fn gamma(shape: f64, rng: &mut u64) -> f64 {
    let small = shape < 1.0;
    let d = if small { shape + 1.0 } else { shape } - 1.0 / 3.0;
    let k = 1.0 / (9.0 * d).sqrt();
    loop {
        let z = normal(rng);
        let v = (1.0 + k * z).powi(3);
        if v <= 0.0 {
            continue;
        }
        let u = 1.0 - rng::next_f64(rng);
        if u.ln() < 0.5 * z * z + d * (1.0 - v + v.ln()) {
            // A camp that stands keeps some votes.
            return if small {
                (d * v * (1.0 - rng::next_f64(rng)).powf(1.0 / shape)).max(1e-12)
            } else {
                d * v
            };
        }
    }
}

/// The camps of a case of the table of countries.
pub fn camps(c: &Case) -> Vec<Camp> {
    (0..N)
        .map(|i| Camp {
            last: c.last[i],
            family: c.tide[1][i],
            returning: c.mean[0][i] > 0.0,
            stood: c.stood[i],
        })
        .collect()
}

pub fn chances(r: &Rule, usual: f64, c: &Case) -> Chances {
    r.chances(&camps(c), volatility(c.past, usual))
}

/// Which slopes are free; the constants always are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Free {
    pub enter_volatility: bool,
    pub exit_volatility: bool,
    pub decade: bool,
    pub young: bool,
}

/// Signed root of the deviance of an event with the chance `p`; its square is minus twice the logarithm of the likelihood.
pub(super) fn root(p: f64, happened: bool) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    let q = if happened { p } else { 1.0 - p };
    let d = (-2.0 * q.ln()).sqrt();
    if happened { d } else { -d }
}

/// Entries, exits and sizes estimated on `cases`; the spread and the growth stay those of `start`.
pub fn fit(start: &Rule, free: Free, usual: f64, cases: &[&Case]) -> Rule {
    let mut r = *start;
    let rows: Vec<(Camp, f64, f64)> = cases
        .iter()
        .flat_map(|c| {
            let v = volatility(c.past, usual);
            camps(c)
                .into_iter()
                .take(SIX)
                .enumerate()
                .map(move |(i, k)| (k, v, c.result[i]))
        })
        .collect();
    let array = |a: &[f64]| -> [f64; 4] { [a[0], a[1], a[2], a[3]] };
    let slope = |on: bool| if on { SLOPE } else { [0.0; 2] };

    let events = |a: &[f64], stands: bool| -> Vec<f64> {
        let mut t = *start;
        (t.enter, t.exit) = (array(a), array(a));
        rows.iter()
            .filter(|x| (x.0.last > 0.0) == stands)
            .map(|(c, v, result)| {
                if stands {
                    root(t.exits(c, *v), *result <= 0.0)
                } else {
                    root(t.enters(c, *v), *result > 0.0)
                }
            })
            .collect()
    };
    let prior = |on| [FREE, SLOPE, SLOPE, slope(on)];
    r.enter = array(&minimum(
        &|a: &[f64]| events(a, false),
        &prior(free.enter_volatility),
    ));
    r.exit = array(&minimum(
        &|a: &[f64]| events(a, true),
        &prior(free.exit_volatility),
    ));

    // The size with a deviation of one in the likelihood: it only weighs the priors.
    let entered: Vec<_> = rows
        .iter()
        .filter(|x| x.0.last <= 0.0 && x.2 > 0.0)
        .collect();
    let sizes = |a: &[f64]| -> Vec<f64> {
        let mut t = *start;
        t.size = [a[0], a[1], a[2]];
        entered
            .iter()
            .map(|(c, _, result)| result.ln() - t.size(c))
            .collect()
    };
    let a = minimum(&sizes, &[FREE, SLOPE, SLOPE]);
    let e = sizes(&a);
    r.size = [a[0], a[1], a[2]];
    r.size_deviation =
        (e.iter().map(|e| e * e).sum::<f64>() / (e.len() as f64 - 3.0).max(1.0)).sqrt();
    r
}

/// Sum of the squared errors in units of `p (1 - p)` over the camps that stood and stand, and their number.
pub fn errors(p: &Shares, c: &Case) -> (f64, f64) {
    let mine = (0..SIX).filter(|i| c.last[*i] > 0.0 && c.result[*i] > 0.0);
    mine.fold((0.0, 0.0), |(s, n), i| {
        (s + unit(p[i] - c.result[i], p[i]), n + 1.0)
    })
}

/// Deviation in 1990, its growth per decade and its addition in young democracies, by the likelihood of normal errors.
pub fn fit_growth(free: Free, p: &[Shares], cases: &[Case], leave: &str) -> [f64; 3] {
    let rows: Vec<(f64, f64, f64, f64)> = p
        .iter()
        .zip(cases)
        .filter(|(_, c)| c.country != leave)
        .map(|(p, c)| {
            let (s, n) = errors(p, c);
            (s, n, c.year, c.since)
        })
        .filter(|r| r.1 > 0.0)
        .collect();
    let f = |a: &[f64]| -> Vec<f64> {
        let t = Rule {
            decade: a[1],
            young: a[2],
            ..Rule::default()
        };
        rows.iter()
            .map(|(s, n, year, since)| {
                let y = (s / n).max(1e-9) / (2.0 * (a[0] + t.growth(*year, *since))).exp();
                (n * (y - 1.0 - y.ln())).max(0.0).sqrt() * (y - 1.0).signum()
            })
            .collect()
    };
    let slope = |on: bool| if on { SLOPE } else { [0.0; 2] };
    let a = minimum(&f, &[[-1.8, 100.0], slope(free.decade), slope(free.young)]);
    [a[0].exp(), a[1], a[2]]
}

/// Deviation of the chance at an election with the logarithm `growth` of its factor, after the errors gathered in `past`.
pub fn deviation(s: &Spread, growth: f64, past: (f64, f64)) -> f64 {
    let v = (s.weight * s.deviation.powi(2) + past.0) / (s.weight + past.1);
    growth.exp() * v.sqrt()
}

/// Adds the errors of an election, in units of its own time, to those of the past.
pub fn gather(s: &Spread, growth: f64, past: &mut (f64, f64), errors: (f64, f64)) {
    let keep = 0.5f64.powf(1.0 / s.half);
    past.0 = keep * past.0 + errors.0 / (2.0 * growth).exp();
    past.1 = keep * past.1 + errors.1;
}

/// Deviation of the chance at each election.
pub fn deviations(r: &Rule, p: &[Shares], cases: &[Case]) -> Vec<f64> {
    let mut past = (0.0, 0.0);
    let mut out = Vec::with_capacity(cases.len());
    for (k, (p, c)) in p.iter().zip(cases).enumerate() {
        if k == 0 || cases[k - 1].country != c.country {
            past = (0.0, 0.0);
        }
        let g = r.growth(c.year, c.since);
        out.push(deviation(&r.spread, g, past));
        gather(&r.spread, g, &mut past, errors(p, c));
    }
    out
}

/// Draws of every camp, sorted.
pub fn draws(
    p: &Shares,
    c: &Chances,
    r: &Rule,
    deviation: f64,
    number: usize,
    seed: u64,
) -> Vec<Vec<f64>> {
    let mut rng = seed;
    let mut all = vec![Vec::new(); N];
    for _ in 0..number {
        let x = draw(p, c, r, deviation, &mut rng);
        all.iter_mut().zip(x).for_each(|(a, x)| a.push(x));
    }
    all.iter_mut().for_each(|x| x.sort_by(f64::total_cmp));
    all
}

/// Minus the mean logarithm of the likelihood of the entries (`stands` false) or exits, for the choice of the causes.
pub fn log_score(chances: &[Chances], cases: &[Case], stands: bool) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (x, c) in chances.iter().zip(cases) {
        for i in (0..SIX).filter(|i| (c.last[*i] > 0.0) == stands) {
            let (p, happened) = if stands {
                (x.exit[i], c.result[i] <= 0.0)
            } else {
                (x.enter[i], c.result[i] > 0.0)
            };
            sum += root(p, happened).powi(2) / 2.0;
            n += 1.0;
        }
    }
    sum / n
}
