//! Disaggregation of daily rain into hours by a microcanonical multiplicative random cascade
//! (Olsson 1998, Hydrology and Earth System Sciences 2, 19-30; position and volume classes as in
//! Guentner et al. 2001, HESS 5, 145-164, and Mueller and Haberlandt 2018, Journal of Hydrology 556,
//! 847-864). Every wet box of a level is split into two: all into the first (`P(1/0)`), all into the
//! second (`P(0/1)`), or the share `x` into the first and `1 - x` into the second with `x` from a
//! Beta distribution (`P(x/(1-x))`). The probabilities and the Beta parameters depend on the
//! level, the season (summer half-year April to September or winter), the position of the box
//! (isolated, starting, enclosed, ending: whether its neighbours at the same level are wet) and its
//! volume (quartile class among the wet boxes of the level). The volume of a day is kept exactly.
//!
//! Levels: 24 h into 8 + 16 h, 16 h into 8 + 8 h (three boxes of 8 h), then 8 into 4 + 4, 4 into
//! 2 + 2 and 2 into 1 + 1 hours. The parameters are fitted from hourly station records
//! ([`CascadeParams::fit`], `upstream-cli rain cascade-fit`) and stored in
//! `regions/<country>/rain_cascade.toml`.
//!
//! Random numbers: [`CascadeParams::disaggregate`] draws from one sequential stream per unit and
//! day ([`Rng`]). In the field mode ([`CascadeParams::storm`], [`crate::storm_field`]) every box
//! takes one uniform number from a moving, distance-correlated field instead
//! ([`CascadeParams::disaggregate_field`]); the number selects the branch and the Beta share
//! together through the quantile function of the box's branching distribution ([`SplitTables`]),
//! so that a higher number always gives more rain to the first child. Neighbouring units with
//! correlated numbers then split their boxes alike, and the marginal distribution of every split
//! is the fitted one.
//!
//! Units: mm per box, hours.

use crate::storm_field::StormField;

/// Splits of the cascade: (hours of the parent box, hours of its first child).
pub const LEVELS: [(usize, usize); 5] = [(24, 8), (16, 8), (8, 4), (4, 2), (2, 1)];

/// Position classes of a box by its neighbours at the same level.
pub const POSITIONS: [&str; 4] = ["isolated", "starting", "enclosed", "ending"];

/// Volume classes of the wet boxes of a level (quantiles of the fitted boxes).
pub const VOLUMES: usize = 4;

/// Rain of a box below which it counts as dry, mm.
pub const WET_MM: f64 = 0.05;

/// Branching statistics of one class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Branch {
    /// Probability that all goes to the first child, to the second, and of a split.
    pub p10: f64,
    pub p01: f64,
    pub pxx: f64,
    /// Beta parameters of the first child's share in a split.
    pub a: f64,
    pub b: f64,
    /// Wet boxes behind the statistics (fit).
    pub n: u32,
}

impl Default for Branch {
    fn default() -> Self {
        Self {
            p10: 0.0,
            p01: 0.0,
            pxx: 1.0,
            a: 1.0,
            b: 1.0,
            n: 0,
        }
    }
}

/// Cascade parameters: `branch[level][season][position][volume]` and the volume class bounds
/// of every level and season (quantiles of the wet boxes), mm.
#[derive(Clone, Debug, PartialEq)]
pub struct CascadeParams {
    pub branch: Vec<[[[Branch; VOLUMES]; 4]; 2]>,
    pub bounds_mm: Vec<[[f64; VOLUMES - 1]; 2]>,
    /// Upstream area up to which the units of a headwater catchment share the random stream of
    /// their cascades, so that a burst falls in the same hours in all of them
    /// ([`crate::subdaily::storm_streams`]), km2; 0: every unit draws on its own. The mode of
    /// the tables before the storm field; ignored when [`CascadeParams::storm`] is set.
    pub storm_km2: f64,
    /// The moving storm field (`[storm_field]` of the table): the draws of every unit come from
    /// [`crate::storm_field`] by the unit's position. `None`: [`CascadeParams::storm_km2`].
    pub storm: Option<StormField>,
}

impl Default for CascadeParams {
    /// Uniform splits (Beta(1, 1)) everywhere: the cascade without a fit.
    fn default() -> Self {
        Self {
            branch: vec![[[[Branch::default(); VOLUMES]; 4]; 2]; LEVELS.len()],
            bounds_mm: vec![[[1.0; VOLUMES - 1]; 2]; LEVELS.len()],
            storm_km2: 0.0,
            storm: None,
        }
    }
}

/// Season class of a day of the year (1..=366): summer half-year April to September.
pub fn season_of(day_of_year: u32) -> usize {
    usize::from((91..=273).contains(&day_of_year))
}

/// Volume class of a box: the number of class bounds it exceeds.
fn volume_class(bounds: &[f64; VOLUMES - 1], v: f64) -> usize {
    bounds.iter().filter(|b| v > **b).count()
}

/// Position class from the wetness of the neighbours before and after.
fn position(before: bool, after: bool) -> usize {
    match (before, after) {
        (false, false) => 0,
        (false, true) => 1,
        (true, true) => 2,
        (true, false) => 3,
    }
}

/// A small deterministic generator (SplitMix64) with the draws the cascade needs.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x2545_F491_4F6C_DD1D)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in (0, 1).
    pub fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform(), self.uniform());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }

    /// Gamma(shape, 1) after Marsaglia and Tsang (2000).
    fn gamma(&mut self, shape: f64) -> f64 {
        if shape < 1.0 {
            let u = self.uniform();
            return self.gamma(shape + 1.0) * u.powf(1.0 / shape);
        }
        let d = shape - 1.0 / 3.0;
        let c = 1.0 / (9.0 * d).sqrt();
        loop {
            let x = self.normal();
            let v = (1.0 + c * x).powi(3);
            if v <= 0.0 {
                continue;
            }
            let u = self.uniform();
            if u.ln() < 0.5 * x * x + d - d * v + d * v.ln() {
                return d * v;
            }
        }
    }

    /// Beta(a, b).
    pub fn beta(&mut self, a: f64, b: f64) -> f64 {
        let x = self.gamma(a.max(0.05));
        let y = self.gamma(b.max(0.05));
        if x + y > 0.0 { x / (x + y) } else { 0.5 }
    }
}

/// Number of branching classes, `levels x seasons x positions x volumes`.
pub const CLASSES: usize = 5 * 2 * 4 * VOLUMES;

/// Index of the class `[level][season][position][volume]` in [`SplitTables`].
pub fn class_index(level: usize, season: usize, position: usize, volume: usize) -> usize {
    ((level * 2 + season) * 4 + position) * VOLUMES + volume
}

/// Intervals of the tabulated Beta quantile function of every class ([`SplitTables`]).
pub const SPLIT_STEPS: usize = 256;

/// Natural logarithm of the gamma function: Stirling's series (Abramowitz and Stegun 1964,
/// 6.1.41) at `x + 8` or above, brought down by the recurrence `Gamma(x + 1) = x Gamma(x)`.
fn ln_gamma(x: f64) -> f64 {
    let mut shift = 0.0;
    let mut z = x;
    while z < 8.0 {
        shift += z.ln();
        z += 1.0;
    }
    let r = 1.0 / (z * z);
    let series = (1.0 / 12.0 - r * (1.0 / 360.0 - r * (1.0 / 1260.0 - r / 1680.0))) / z;
    (z - 0.5) * z.ln() - z + 0.5 * std::f64::consts::TAU.ln() + series - shift
}

/// Regularised incomplete beta function `I_x(a, b)` by its continued fraction (DLMF 8.17.22),
/// evaluated with the modified Lentz method (Thompson and Barnett 1986), on the side of `x` where
/// it converges (DLMF 8.17.4 for the other).
pub fn incomplete_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - incomplete_beta(1.0 - x, b, a);
    }
    let ln_front = a * x.ln() + b * (1.0 - x).ln() - (ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b));
    const TINY: f64 = 1e-300;
    // 1 / (1 + d1 / (1 + d2 / (1 + ...))) with d_{2m+1} = -(a+m)(a+b+m)x / ((a+2m)(a+2m+1)),
    // d_{2m} = m(b-m)x / ((a+2m-1)(a+2m)).
    let mut f = 1.0;
    let mut c = 1.0;
    let mut d = 0.0;
    for k in 1..=400 {
        let m = (k / 2) as f64;
        let num = if k % 2 == 1 {
            -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))
        } else {
            m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m))
        };
        d = 1.0 + num * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + num / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let delta = c * d;
        f *= delta;
        if (delta - 1.0).abs() < 1e-15 {
            break;
        }
    }
    // f is the value of 1 + d1 / (1 + ...); the fraction is 1 / f.
    (ln_front.exp() / (a * f)).clamp(0.0, 1.0)
}

/// Quantile of the Beta(a, b) distribution: Newton's method on the logit of `x`, kept inside a
/// shrinking bracket (bisection where a step leaves it).
pub fn beta_quantile(p: f64, a: f64, b: f64) -> f64 {
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let ln_b = ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b);
    let sigmoid = |t: f64| 1.0 / (1.0 + (-t).exp());
    let (mut lo, mut hi) = (-700.0f64, 700.0f64);
    let mean = a / (a + b);
    let mut t = (mean / (1.0 - mean)).ln();
    for _ in 0..300 {
        let x = sigmoid(t);
        let err = incomplete_beta(x, a, b) - p;
        if err < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        if err.abs() < 1e-13 || hi - lo < 1e-12 {
            break;
        }
        // dF/dt = f(x) x (1 - x) = x^a (1 - x)^b / B(a, b).
        let slope = (a * x.ln() + b * (1.0 - x).ln() - ln_b).exp();
        let step = t - err / slope;
        t = if slope > 0.0 && step > lo && step < hi {
            step
        } else {
            0.5 * (lo + hi)
        };
    }
    sigmoid(t)
}

/// The quantile functions of the Beta splits of every class, tabulated at `k / SPLIT_STEPS`:
/// with them one uniform number gives the share of the first child of a box
/// ([`SplitTables::split`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SplitTables {
    /// `CLASSES x (SPLIT_STEPS + 1)` quantiles.
    pub quantiles: Vec<f64>,
}

impl SplitTables {
    pub fn new(p: &CascadeParams) -> Self {
        let mut quantiles = Vec::with_capacity(CLASSES * (SPLIT_STEPS + 1));
        let mut done: Vec<((u64, u64), usize)> = Vec::new();
        for (l, lv) in p.branch.iter().enumerate().take(LEVELS.len()) {
            for (s, ss) in lv.iter().enumerate() {
                for (po, ps) in ss.iter().enumerate() {
                    for (v, br) in ps.iter().enumerate() {
                        let (a, b) = (br.a.max(0.05), br.b.max(0.05));
                        let key = (a.to_bits(), b.to_bits());
                        let at = class_index(l, s, po, v) * (SPLIT_STEPS + 1);
                        debug_assert_eq!(at, quantiles.len());
                        if let Some(&(_, from)) = done.iter().find(|d| d.0 == key) {
                            quantiles.extend_from_within(from..from + SPLIT_STEPS + 1);
                            continue;
                        }
                        done.push((key, at));
                        quantiles.extend(
                            (0..=SPLIT_STEPS)
                                .map(|k| beta_quantile(k as f64 / SPLIT_STEPS as f64, a, b)),
                        );
                    }
                }
            }
        }
        Self { quantiles }
    }

    /// Beta quantile of class `class` at `w` (0..1), linear between the tabulated values.
    pub fn quantile(&self, class: usize, w: f64) -> f64 {
        let pos = w.clamp(0.0, 1.0) * SPLIT_STEPS as f64;
        let k = (pos as usize).min(SPLIT_STEPS - 1);
        let f = pos - k as f64;
        let q = &self.quantiles[class * (SPLIT_STEPS + 1)..];
        q[k] + f * (q[k + 1] - q[k])
    }

    /// Share of the first child of a box of class `class` with the branching `br` for the uniform
    /// number `u`: all to the second child below `P(0/1)`, a Beta split above it up to
    /// `P(0/1) + P(x/(1-x))`, all to the first child above that. The share grows with `u`, and for
    /// a uniform `u` it has the distribution of [`CascadeParams::disaggregate`].
    pub fn split(&self, class: usize, br: &Branch, u: f64) -> f64 {
        let w = u * (br.p10 + br.p01 + br.pxx).max(1e-12);
        if w < br.p01 {
            0.0
        } else if w < br.p01 + br.pxx {
            self.quantile(class, (w - br.p01) / br.pxx)
        } else {
            1.0
        }
    }
}

/// Boxes of a day at every level, from its 24 hours (the observed case) or filled level by level
/// (the disaggregation): `boxes[0]` is the day, `boxes[l + 1]` the children of level `l`.
fn level_lengths() -> Vec<Vec<usize>> {
    // Box lengths in hours at each stage: [24], [8, 16], [8, 8, 8], [4; 6], [2; 12], [1; 24].
    let mut out = vec![vec![24]];
    for &(parent, first) in &LEVELS {
        let prev = out.last().unwrap().clone();
        let mut next = Vec::new();
        for len in prev {
            if len == parent {
                next.push(first);
                next.push(parent - first);
            } else {
                next.push(len);
            }
        }
        out.push(next);
    }
    out
}

/// [`level_lengths`] as a table: the lengths of the first `BOXES[l]` boxes of stage `l`.
const BOX_HOURS: [[usize; 24]; LEVELS.len() + 1] = {
    let mut out = [[0; 24]; LEVELS.len() + 1];
    out[0][0] = 24;
    let mut l = 0;
    while l < LEVELS.len() {
        let (parent, first) = LEVELS[l];
        let (mut k, mut next) = (0, 0);
        while k < 24 && out[l][k] > 0 {
            if out[l][k] == parent {
                out[l + 1][next] = first;
                out[l + 1][next + 1] = parent - first;
                next += 2;
            } else {
                out[l + 1][next] = out[l][k];
                next += 1;
            }
            k += 1;
        }
        l += 1;
    }
    out
};

/// Sums of `hours` (24 values) over the boxes of every stage.
fn aggregate(hours: &[f64]) -> Vec<Vec<f64>> {
    level_lengths()
        .iter()
        .map(|lens| {
            let mut start = 0;
            lens.iter()
                .map(|&l| {
                    let s = hours[start..start + l].iter().sum();
                    start += l;
                    s
                })
                .collect()
        })
        .collect()
}

/// Wetness of the neighbours of box `k` at a stage: inside the day the adjacent boxes; at the
/// edges the last hours of the day before and the first hours of the day after of the box's
/// length (the next day's own rain where its hours are unknown).
fn neighbours(
    stage: &[f64],
    lens: &[usize],
    k: usize,
    before: &[f64],
    after: &[f64],
) -> (bool, bool) {
    let len = lens[k];
    let left = if k > 0 {
        stage[k - 1] > WET_MM
    } else {
        before.iter().rev().take(len).sum::<f64>() > WET_MM
    };
    let right = if k + 1 < stage.len() {
        stage[k + 1] > WET_MM
    } else {
        after.iter().take(len).sum::<f64>() > WET_MM
    };
    (left, right)
}

impl CascadeParams {
    /// Fits the branching statistics from complete days of hourly rain: `days` is a series of
    /// (day of year, 24 hourly values or `None` where the day is incomplete).
    pub fn fit(days: &[(u32, Option<[f64; 24]>)]) -> Self {
        let lens = level_lengths();
        // Medians of the wet parent boxes per level and season.
        let mut volumes: Vec<[Vec<f64>; 2]> = vec![[Vec::new(), Vec::new()]; LEVELS.len()];
        for (doy, h) in days {
            let Some(h) = h else { continue };
            let s = season_of(*doy);
            let stages = aggregate(h);
            for (l, &(parent, _)) in LEVELS.iter().enumerate() {
                for (k, v) in stages[l].iter().enumerate() {
                    if lens[l][k] == parent && *v > WET_MM {
                        volumes[l][s].push(*v);
                    }
                }
            }
        }
        let quantiles = |v: &mut Vec<f64>| -> [f64; VOLUMES - 1] {
            let mut q = [1.0; VOLUMES - 1];
            if v.is_empty() {
                return q;
            }
            v.sort_by(f64::total_cmp);
            for (k, slot) in q.iter_mut().enumerate() {
                *slot = v[(v.len() * (k + 1) / VOLUMES).min(v.len() - 1)];
            }
            q
        };
        let bounds_mm: Vec<[[f64; VOLUMES - 1]; 2]> = volumes
            .iter_mut()
            .map(|[a, b]| [quantiles(a), quantiles(b)])
            .collect();
        // Counts and the moments of the split shares per class.
        #[derive(Clone, Copy, Default)]
        struct Acc {
            n10: u32,
            n01: u32,
            nxx: u32,
            sx: f64,
            sxx: f64,
        }
        let mut acc = vec![[[[Acc::default(); VOLUMES]; 4]; 2]; LEVELS.len()];
        let empty = [0.0; 24];
        for (i, (doy, h)) in days.iter().enumerate() {
            let Some(h) = h else { continue };
            let s = season_of(*doy);
            let before = i
                .checked_sub(1)
                .and_then(|j| days[j].1.as_ref())
                .unwrap_or(&empty);
            let after = days.get(i + 1).and_then(|d| d.1.as_ref()).unwrap_or(&empty);
            let stages = aggregate(h);
            for (l, &(parent, _)) in LEVELS.iter().enumerate() {
                let mut child = 0;
                for (k, v) in stages[l].iter().enumerate() {
                    let len = lens[l][k];
                    if len != parent {
                        child += 1;
                        continue;
                    }
                    let (c1, c2) = (stages[l + 1][child], stages[l + 1][child + 1]);
                    child += 2;
                    if *v <= WET_MM {
                        continue;
                    }
                    let (bw, aw) = neighbours(&stages[l], &lens[l], k, before, after);
                    let p = position(bw, aw);
                    let vol = volume_class(&bounds_mm[l][s], *v);
                    let a = &mut acc[l][s][p][vol];
                    if c2 <= WET_MM * 0.5 {
                        a.n10 += 1;
                    } else if c1 <= WET_MM * 0.5 {
                        a.n01 += 1;
                    } else {
                        let x = c1 / v;
                        a.nxx += 1;
                        a.sx += x;
                        a.sxx += x * x;
                    }
                }
            }
        }
        let mut branch = vec![[[[Branch::default(); VOLUMES]; 4]; 2]; LEVELS.len()];
        let add = |x: Acc, y: Acc| Acc {
            n10: x.n10 + y.n10,
            n01: x.n01 + y.n01,
            nxx: x.nxx + y.nxx,
            sx: x.sx + y.sx,
            sxx: x.sxx + y.sxx,
        };
        let count = |a: &Acc| a.n10 + a.n01 + a.nxx;
        for l in 0..LEVELS.len() {
            for s in 0..2 {
                // Pools for classes with few boxes: the neighbouring volume classes of the
                // position, then all positions of the volume class, then the whole level and
                // season.
                let by_volume: Vec<Acc> = (0..VOLUMES)
                    .map(|v| (0..4).fold(Acc::default(), |t, p| add(t, acc[l][s][p][v])))
                    .collect();
                let whole = by_volume.iter().fold(Acc::default(), |t, a| add(t, *a));
                for p in 0..4 {
                    for v in 0..VOLUMES {
                        let own = acc[l][s][p][v];
                        let lo = v.saturating_sub(1);
                        let hi = (v + 1).min(VOLUMES - 1);
                        let position =
                            (lo..=hi).fold(Acc::default(), |t, w| add(t, acc[l][s][p][w]));
                        let a = [own, position, by_volume[v], whole]
                            .into_iter()
                            .find(|a| count(a) >= 10)
                            .unwrap_or(whole);
                        let n = count(&a);
                        if n == 0 {
                            continue;
                        }
                        let nf = f64::from(n);
                        let (mut alpha, mut beta) = (1.0, 1.0);
                        if a.nxx >= 5 {
                            let m = a.sx / f64::from(a.nxx);
                            let var = (a.sxx / f64::from(a.nxx) - m * m).max(1e-6);
                            // Method of moments; a concentration of at least 0.2.
                            let c = (m * (1.0 - m) / var - 1.0).max(0.2);
                            alpha = (m * c).max(0.05);
                            beta = ((1.0 - m) * c).max(0.05);
                        }
                        branch[l][s][p][v] = Branch {
                            p10: f64::from(a.n10) / nf,
                            p01: f64::from(a.n01) / nf,
                            pxx: f64::from(a.nxx) / nf,
                            a: alpha,
                            b: beta,
                            n,
                        };
                    }
                }
            }
        }
        Self {
            branch,
            bounds_mm,
            storm_km2: 0.0,
            storm: None,
        }
    }

    /// Disaggregates the rain of one day (`total` mm) into 24 hourly values; `before` are the
    /// hours of the day before (already disaggregated), `after_wet` whether the next day is wet.
    pub fn disaggregate(
        &self,
        total: f64,
        day_of_year: u32,
        before: &[f64; 24],
        after_wet: bool,
        rng: &mut Rng,
    ) -> [f64; 24] {
        self.cascade(total, day_of_year, before, after_wet, |_, _, br, _| {
            let u = rng.uniform() * (br.p10 + br.p01 + br.pxx).max(1e-12);
            if u < br.p10 {
                1.0
            } else if u < br.p10 + br.p01 {
                0.0
            } else {
                rng.beta(br.a, br.b)
            }
        })
    }

    /// [`CascadeParams::disaggregate`] with one uniform number per box from `draw(level, hour)`
    /// (`hour` the centre hour of the box within the day, 1 to 23), turned into the share of the
    /// first child by [`SplitTables::split`]: the field mode of [`crate::storm_field`].
    pub fn disaggregate_field(
        &self,
        total: f64,
        day_of_year: u32,
        before: &[f64; 24],
        after_wet: bool,
        tables: &SplitTables,
        mut draw: impl FnMut(usize, usize) -> f64,
    ) -> [f64; 24] {
        self.cascade(
            total,
            day_of_year,
            before,
            after_wet,
            |l, class, br, hour| tables.split(class, br, draw(l, hour)),
        )
    }

    /// The cascade of one day; `split(level, class, branch, centre hour)` gives the share of the
    /// first child of every wet box, the boxes in the order of time within each level. `class`
    /// indexes `[level][season][position][volume]` ([`class_index`]).
    fn cascade(
        &self,
        total: f64,
        day_of_year: u32,
        before: &[f64; 24],
        after_wet: bool,
        mut split: impl FnMut(usize, usize, &Branch, usize) -> f64,
    ) -> [f64; 24] {
        if total <= 0.0 {
            return [0.0; 24];
        }
        let s = season_of(day_of_year);
        let after = if after_wet { [1.0; 24] } else { [0.0; 24] };
        // The boxes of a stage and of the next one, the first `boxes` in use.
        let (mut stage, mut boxes) = ([0.0; 24], 1);
        stage[0] = total;
        for (l, &(parent, _)) in LEVELS.iter().enumerate() {
            let lens = &BOX_HOURS[l][..boxes];
            let (mut next, mut at) = ([0.0; 24], 0);
            let mut start = 0;
            for (k, (&v, &len)) in stage[..boxes].iter().zip(lens).enumerate() {
                let centre = start + len / 2;
                start += len;
                if len != parent {
                    next[at] = v;
                    at += 1;
                    continue;
                }
                if v <= 0.0 {
                    at += 2;
                    continue;
                }
                let (bw, aw) = neighbours(&stage[..boxes], lens, k, before, &after);
                let p = position(bw, aw);
                let vol = volume_class(&self.bounds_mm[l][s], v);
                let br = self.branch[l][s][p][vol];
                let x = split(l, class_index(l, s, p, vol), &br, centre);
                next[at] = v * x;
                next[at + 1] = v * (1.0 - x);
                at += 2;
            }
            (stage, boxes) = (next, at);
        }
        stage
    }

    /// Writes the parameters as TOML (one table per level, season, position and volume class).
    pub fn to_toml(&self, header: &str) -> String {
        let mut s = String::from(header);
        if self.storm_km2 > 0.0 {
            s.push_str(&format!("\nstorm_km2 = {:.1}\n", self.storm_km2));
        }
        if let Some(f) = &self.storm {
            let pair = |v: [f64; 2]| format!("[{}, {}]", v[0], v[1]);
            s.push_str(&format!(
                "\n[storm_field]\nlength_km = {}\nnugget = {}\nspeed_kmh = {}\n",
                pair(f.length_km),
                pair(f.nugget),
                pair(f.speed_kmh)
            ));
        }
        s.push_str("\n[bounds_mm]\n");
        for (l, m) in self.bounds_mm.iter().enumerate() {
            let row = |b: &[f64; VOLUMES - 1]| {
                b.iter()
                    .map(|x| format!("{x:.4}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            s.push_str(&format!(
                "level{l} = [[{}], [{}]]\n",
                row(&m[0]),
                row(&m[1])
            ));
        }
        for (l, lv) in self.branch.iter().enumerate() {
            for (se, ss) in lv.iter().enumerate() {
                for (p, ps) in ss.iter().enumerate() {
                    for (v, b) in ps.iter().enumerate() {
                        s.push_str(&format!(
                            "\n[[branch]]\nlevel = {l}\nseason = {se}\nposition = {p}\nvolume = {v}\np10 = {:.5}\np01 = {:.5}\npxx = {:.5}\na = {:.4}\nb = {:.4}\nn = {}\n",
                            b.p10, b.p01, b.pxx, b.a, b.b, b.n
                        ));
                    }
                }
            }
        }
        s
    }

    /// Reads [`CascadeParams::to_toml`].
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut p = Self::default();
        let num = |v: &toml::Value| {
            v.as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or("rain cascade: a number is expected".to_string())
        };
        if let Some(v) = root.get("storm_km2") {
            p.storm_km2 = num(v)?;
        }
        if let Some(t) = root.get("storm_field") {
            let t = t
                .as_table()
                .ok_or("rain cascade: storm_field must be a table")?;
            // Two values [winter, summer], or one for both seasons.
            let pair = |k: &str| -> Result<[f64; 2], String> {
                let v = t
                    .get(k)
                    .ok_or(format!("rain cascade: storm_field.{k} missing"))?;
                match v.as_array() {
                    Some(a) if a.len() == 2 => Ok([num(&a[0])?, num(&a[1])?]),
                    Some(_) => Err(format!("rain cascade: storm_field.{k} needs two values")),
                    None => num(v).map(|x| [x, x]),
                }
            };
            let f = StormField {
                length_km: pair("length_km")?,
                nugget: pair("nugget")?,
                speed_kmh: pair("speed_kmh")?,
            };
            f.validate()?;
            p.storm = Some(f);
        }
        if let Some(m) = root.get("bounds_mm").and_then(toml::Value::as_table) {
            for (l, slot) in p.bounds_mm.iter_mut().enumerate() {
                let Some(a) = m.get(&format!("level{l}")).and_then(toml::Value::as_array) else {
                    continue;
                };
                for (se, row) in a.iter().take(2).enumerate() {
                    let row = row.as_array().ok_or("rain cascade: bounds row")?;
                    for (k, v) in row.iter().take(VOLUMES - 1).enumerate() {
                        slot[se][k] = num(v)?;
                    }
                }
            }
        }
        for b in root
            .get("branch")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            let t = b.as_table().ok_or("rain cascade: branch must be a table")?;
            let get = |k: &str| t.get(k).ok_or(format!("rain cascade: branch.{k} missing"));
            let idx = |k: &str, max: usize| -> Result<usize, String> {
                let v = num(get(k)?)? as usize;
                if v < max {
                    Ok(v)
                } else {
                    Err(format!("rain cascade: branch.{k} out of range"))
                }
            };
            let (l, se, po, vo) = (
                idx("level", LEVELS.len())?,
                idx("season", 2)?,
                idx("position", 4)?,
                idx("volume", VOLUMES)?,
            );
            p.branch[l][se][po][vo] = Branch {
                p10: num(get("p10")?)?,
                p01: num(get("p01")?)?,
                pxx: num(get("pxx")?)?,
                a: num(get("a")?)?,
                b: num(get("b")?)?,
                n: num(get("n")?)? as u32,
            };
        }
        Ok(p)
    }
}

/// Statistics of hourly rain on wet days (daily total at least 1 mm) for the validation:
/// mean share of the wettest hour, mean number of wet hours, mean annual maximum hourly rain
/// (mm), the 99th percentile of wet hours (mm), and the number of wet days.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HourlyStats {
    pub max_share: f64,
    pub wet_hours: f64,
    pub annual_max_mm: f64,
    pub p99_mm: f64,
    pub days: usize,
}

/// [`HourlyStats`] of a series of days (year, 24 hours).
pub fn hourly_stats(days: &[(i32, [f64; 24])]) -> HourlyStats {
    let mut st = HourlyStats::default();
    let mut wet: Vec<f64> = Vec::new();
    let mut by_year: std::collections::BTreeMap<i32, f64> = std::collections::BTreeMap::new();
    for (y, h) in days {
        let total: f64 = h.iter().sum();
        let max = h.iter().copied().fold(0.0, f64::max);
        let e = by_year.entry(*y).or_insert(0.0);
        *e = e.max(max);
        if total < 1.0 {
            continue;
        }
        st.days += 1;
        st.max_share += max / total;
        st.wet_hours += h.iter().filter(|x| **x > 0.1).count() as f64;
        wet.extend(h.iter().copied().filter(|x| *x > 0.1));
    }
    if st.days > 0 {
        st.max_share /= st.days as f64;
        st.wet_hours /= st.days as f64;
    }
    if !by_year.is_empty() {
        st.annual_max_mm = by_year.values().sum::<f64>() / by_year.len() as f64;
    }
    if !wet.is_empty() {
        wet.sort_by(f64::total_cmp);
        st.p99_mm = wet[((wet.len() as f64 * 0.99) as usize).min(wet.len() - 1)];
    }
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_of_box_lengths_is_that_of_the_levels() {
        for (row, lens) in BOX_HOURS.iter().zip(level_lengths()) {
            assert_eq!(row[..lens.len()], lens);
            assert!(row[lens.len()..].iter().all(|h| *h == 0));
        }
    }

    #[test]
    fn gamma_draws_have_the_mean_and_variance_of_their_shape() {
        // Marsaglia and Tsang (2000): Gamma(k, 1) has mean and variance k.
        let mut rng = Rng(7);
        for shape in [0.3, 1.0, 2.5, 8.0] {
            let n = 40_000;
            let draws: Vec<f64> = (0..n).map(|_| rng.gamma(shape)).collect();
            let mean = draws.iter().sum::<f64>() / n as f64;
            let var = draws.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
            assert!(
                (mean / shape - 1.0).abs() < 0.03,
                "shape {shape}: mean {mean}"
            );
            assert!(
                (var / shape - 1.0).abs() < 0.06,
                "shape {shape}: variance {var}"
            );
        }
    }

    #[test]
    fn levels_end_in_24_hours() {
        let lens = level_lengths();
        assert_eq!(lens.last().unwrap(), &vec![1; 24]);
        assert_eq!(lens[2], vec![8, 8, 8]);
    }

    #[test]
    fn disaggregation_keeps_the_daily_volume_and_is_deterministic() {
        let p = CascadeParams::default();
        let mut r1 = Rng::new(7);
        let mut r2 = Rng::new(7);
        let a = p.disaggregate(23.4, 200, &[0.0; 24], true, &mut r1);
        let b = p.disaggregate(23.4, 200, &[0.0; 24], true, &mut r2);
        assert_eq!(a, b);
        assert!((a.iter().sum::<f64>() - 23.4).abs() < 1e-9);
        assert!(a.iter().all(|x| *x >= 0.0));
    }

    /// A fit on a synthetic series where all rain of a day falls in one hour gives `P(1/0)` or
    /// `P(0/1)` of 1 at every level, and the disaggregation then puts the day into one hour.
    #[test]
    fn a_fit_recovers_concentrated_rain_and_uniform_rain() {
        let mut days = Vec::new();
        let mut rng = Rng::new(3);
        for d in 0..2000u32 {
            let mut h = [0.0; 24];
            if d % 3 == 0 {
                h[(rng.uniform() * 24.0) as usize] = 5.0 + 10.0 * rng.uniform();
            }
            days.push(((d % 365) + 1, Some(h)));
        }
        let p = CascadeParams::fit(&days);
        let mut r = Rng::new(11);
        for _ in 0..50 {
            let h = p.disaggregate(12.0, 200, &[0.0; 24], false, &mut r);
            let max = h.iter().copied().fold(0.0, f64::max);
            assert!((max - 12.0).abs() < 1e-9, "{h:?}");
        }
        // Rain spread evenly over the day: splits near one half (or one third at the first
        // level) with a narrow Beta.
        let even: Vec<(u32, Option<[f64; 24]>)> = (0..800u32)
            .map(|d| ((d % 365) + 1, Some([0.5; 24])))
            .collect();
        let q = CascadeParams::fit(&even);
        let h = q.disaggregate(12.0, 200, &[0.5; 24], true, &mut r);
        assert!(h.iter().all(|x| *x > 0.1 && *x < 1.5), "{h:?}");
        let s = hourly_stats(&[(2000, h)]);
        assert!(s.max_share < 0.15);
    }

    #[test]
    fn the_incomplete_beta_function_and_its_quantiles() {
        // Closed forms: I_x(1, 1) = x, I_x(a, 1) = x^a, I_x(1, b) = 1 - (1 - x)^b, I_1/2(a, a) = 1/2.
        for x in [0.01, 0.3, 0.5, 0.77, 0.999] {
            // The Stirling series of ln Gamma holds to about 1e-12.
            assert!((incomplete_beta(x, 1.0, 1.0) - x).abs() < 1e-10);
            assert!((incomplete_beta(x, 2.5, 1.0) - x.powf(2.5)).abs() < 1e-10);
            assert!((incomplete_beta(x, 1.0, 0.3) - (1.0 - (1.0 - x).powf(0.3))).abs() < 1e-10);
        }
        for a in [0.05, 0.4, 3.0, 40.0] {
            assert!((incomplete_beta(0.5, a, a) - 0.5).abs() < 1e-10, "{a}");
        }
        // I_0.3(2, 3) = 0.3483 (the binomial sum 1 - sum_{j<2} C(4, j) 0.3^j 0.7^(4-j)).
        assert!((incomplete_beta(0.3, 2.0, 3.0) - 0.3483).abs() < 1e-10);
        for (a, b) in [(0.05, 0.05), (0.3, 2.0), (2.5, 2.4), (8.0, 0.6)] {
            for p in [1e-6, 0.01, 0.25, 0.5, 0.9, 0.999_999] {
                let x = beta_quantile(p, a, b);
                // Within 1e-12 of 0 or 1 (Beta(0.05, 0.05)) the f64 resolution of x limits it.
                let edge = x.min(1.0 - x) < 1e-12;
                assert!(
                    edge || (incomplete_beta(x, a, b) - p).abs() < 1e-9,
                    "{a} {b} {p}: {x}"
                );
            }
        }
    }

    /// One uniform number per box through the split tables gives the branching distribution of
    /// the sequential draws: the same probabilities of the cases and the moments of the Beta.
    #[test]
    fn split_tables_give_the_fitted_branching() {
        let mut p = CascadeParams::default();
        let br = Branch {
            p10: 0.25,
            p01: 0.35,
            pxx: 0.4,
            a: 2.5,
            b: 1.2,
            n: 100,
        };
        p.branch[2][1][0][3] = br;
        let t = SplitTables::new(&p);
        let class = class_index(2, 1, 0, 3);
        let n = 200_000;
        let (mut ones, mut zeros, mut sx, mut sxx, mut m) = (0, 0, 0.0, 0.0, 0.0);
        let mut last = 0.0;
        for k in 0..n {
            let u = (k as f64 + 0.5) / n as f64;
            let x = t.split(class, &br, u);
            assert!(x >= last, "the share grows with u");
            last = x;
            if x == 1.0 {
                ones += 1;
            } else if x == 0.0 {
                zeros += 1;
            } else {
                sx += x;
                sxx += x * x;
                m += 1.0;
            }
        }
        assert!((ones as f64 / n as f64 - 0.25).abs() < 1e-3);
        assert!((zeros as f64 / n as f64 - 0.35).abs() < 1e-3);
        // Beta(2.5, 1.2): mean a / (a + b), variance ab / ((a + b)^2 (a + b + 1)).
        let mean = sx / m;
        let var = sxx / m - mean * mean;
        assert!((mean - 2.5 / 3.7).abs() < 1e-3, "{mean}");
        assert!((var - 3.0 / (3.7 * 3.7 * 4.7)).abs() < 5e-4, "{var}");
        // The same moments from the gamma draws of the sequential mode.
        let mut rng = Rng::new(1);
        let draws: Vec<f64> = (0..100_000).map(|_| rng.beta(2.5, 1.2)).collect();
        let dm = draws.iter().sum::<f64>() / draws.len() as f64;
        assert!((dm - mean).abs() < 5e-3);
    }

    /// The field mode with independent uniform numbers has the hourly statistics of the
    /// sequential mode, keeps the day's volume, and equal numbers give equal hours.
    #[test]
    fn the_field_mode_keeps_the_cascade_statistics() {
        let p =
            CascadeParams::from_toml(include_str!("../../../regions/austria/rain_cascade.toml"))
                .unwrap();
        let t = SplitTables::new(&p);
        let mut rng = Rng::new(9);
        let mut uni = Rng::new(10);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let (mut prev_a, mut prev_b) = ([0.0; 24], [0.0; 24]);
        for d in 0..20_000u32 {
            let total = if d % 3 == 0 {
                0.0
            } else {
                0.5 + (d % 37) as f64
            };
            let doy = d % 365 + 1;
            let h = p.disaggregate(total, doy, &prev_a, false, &mut rng);
            let g = p.disaggregate_field(total, doy, &prev_b, false, &t, |_, _| uni.uniform());
            assert!((g.iter().sum::<f64>() - total).abs() < 1e-9 * total.max(1.0));
            assert!(g.iter().all(|x| *x >= 0.0));
            prev_a = h;
            prev_b = g;
            a.push((2000 + (d / 365) as i32, h));
            b.push((2000 + (d / 365) as i32, g));
        }
        let (sa, sb) = (hourly_stats(&a), hourly_stats(&b));
        assert!(
            (sa.max_share / sb.max_share - 1.0).abs() < 0.02,
            "{sa:?} {sb:?}"
        );
        assert!(
            (sa.wet_hours / sb.wet_hours - 1.0).abs() < 0.02,
            "{sa:?} {sb:?}"
        );
        assert!((sa.p99_mm / sb.p99_mm - 1.0).abs() < 0.05, "{sa:?} {sb:?}");
        // The same numbers for two units with different volumes: the same wet hours.
        let x = p.disaggregate_field(20.0, 200, &[0.0; 24], false, &t, |l, h| {
            ((l * 24 + h) as f64 * 0.618).fract()
        });
        let y = p.disaggregate_field(26.0, 200, &[0.0; 24], false, &t, |l, h| {
            ((l * 24 + h) as f64 * 0.618).fract()
        });
        let wet = |v: &[f64; 24]| v.map(|h| h > 0.0);
        assert_eq!(wet(&x), wet(&y));
    }

    /// Statistics of one unit's hours on wet days: share of dry hours, mean share of the
    /// wettest hour in the day's total, lag-1 autocorrelation of the hours within the day.
    fn unit_stats(days: &[[f64; 24]]) -> [f64; 3] {
        let wet: Vec<&[f64; 24]> = days
            .iter()
            .filter(|h| h.iter().sum::<f64>() > 0.0)
            .collect();
        let n = wet.len() as f64;
        let dry = wet
            .iter()
            .map(|h| h.iter().filter(|x| **x <= 0.0).count() as f64)
            .sum::<f64>()
            / (24.0 * n);
        let max_share = wet
            .iter()
            .map(|h| h.iter().cloned().fold(0.0, f64::max) / h.iter().sum::<f64>())
            .sum::<f64>()
            / n;
        // Shares of the day's total, so that wet and dry days of every size weigh alike.
        let shares: Vec<[f64; 24]> = wet
            .iter()
            .map(|h| {
                let t: f64 = h.iter().sum();
                h.map(|x| x / t)
            })
            .collect();
        let mean = 1.0 / 24.0;
        let (mut ab, mut aa) = (0.0, 0.0);
        for h in &shares {
            for k in 0..24 {
                aa += (h[k] - mean).powi(2);
                if k + 1 < 24 {
                    ab += (h[k] - mean) * (h[k + 1] - mean);
                }
            }
        }
        [dry, max_share, ab / aa * 24.0 / 23.0]
    }

    fn mix_u32(d: u32) -> u64 {
        crate::storm_field::mix(u64::from(d) ^ 0x1234_5678)
    }

    /// The real field draws of one unit (the fitted Austrian field) against the sequential
    /// cascade. The boxes of one level within the day see the field where it has moved to, so in
    /// summer two consecutive two-hour boxes draw with a correlation of about 0.2 (1.2 lattice
    /// cells apart) where the fit assumes none. Measured with 12 seeds of 30,000 days: share of
    /// dry hours 0.6375 / 0.6374 (summer), 0.4850 / 0.4853 (winter); mean share of the wettest
    /// hour 0.4655 / 0.4645, 0.3208 / 0.3210; lag-1 autocorrelation of the hourly shares 0.1964 /
    /// 0.1926, 0.3583 / 0.3585. The summer autocorrelation is 0.004 lower, less than the sampling
    /// error of one station's 16 summers (about 0.005).
    #[test]
    fn the_field_draws_keep_the_statistics_of_a_unit() {
        let p =
            CascadeParams::from_toml(include_str!("../../../regions/austria/rain_cascade.toml"))
                .unwrap();
        let f = p.storm.expect("the Austrian table has the storm field");
        let t = SplitTables::new(&p);
        let point = f.point(4600.0, 2800.0);
        let days = 30_000u32;
        let total = |d: u32| match mix_u32(d) % 10 {
            0..=3 => 0.0,
            k => 0.5 + (mix_u32(d ^ 0xABCD) % 40) as f64 * (k as f64) / 6.0,
        };
        let run = |summer: bool, seed: u64, field: bool| -> [f64; 3] {
            let mut rng = Rng::new(seed);
            let mut prev = [0.0; 24];
            let mut out = Vec::new();
            for d in 0..days {
                let doy = if summer {
                    120 + d % 120
                } else {
                    (300 + d % 150) % 365 + 1
                };
                let s = season_of(doy);
                let h = if field {
                    p.disaggregate_field(total(d), doy, &prev, false, &t, |l, hour| {
                        f.uniform(seed, point, 0, s, l, u64::from(d), hour as u64)
                    })
                } else {
                    p.disaggregate(total(d), doy, &prev, false, &mut rng)
                };
                prev = h;
                out.push(h);
            }
            unit_stats(&out)
        };
        for summer in [true, false] {
            let mean = |field: bool| {
                let v: Vec<[f64; 3]> = (1..=4).map(|k| run(summer, k, field)).collect();
                [0, 1, 2].map(|i| v.iter().map(|x| x[i]).sum::<f64>() / v.len() as f64)
            };
            let (seq, fld) = (mean(false), mean(true));
            assert!((seq[0] - fld[0]).abs() < 0.005, "{seq:?} {fld:?}");
            assert!((seq[1] - fld[1]).abs() < 0.005, "{seq:?} {fld:?}");
            assert!((seq[2] - fld[2]).abs() < 0.01, "{seq:?} {fld:?}");
        }
        // The correlation of consecutive two-hour boxes of the finest level in summer.
        let (a, b): (Vec<f64>, Vec<f64>) = (0..20_000u64)
            .map(|d| {
                (
                    f.normal(3, point, 0, 1, 4, d, 9),
                    f.normal(3, point, 0, 1, 4, d, 11),
                )
            })
            .unzip();
        let n = a.len() as f64;
        let r = a.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>() / n;
        assert!(r > 0.1 && r < 0.35, "{r}");
    }

    #[test]
    fn the_storm_field_round_trips() {
        let mut p = CascadeParams {
            storm_km2: 500.0,
            ..CascadeParams::default()
        };
        p.storm = Some(StormField {
            length_km: [90.0, 60.0],
            nugget: [0.1, 0.25],
            speed_kmh: [70.0, 50.0],
        });
        let q = CascadeParams::from_toml(&p.to_toml("# test\n")).unwrap();
        assert_eq!(q.storm, p.storm);
        assert_eq!(q.storm_km2, 500.0);
        // One value for both seasons; a bad nugget is refused.
        let one = CascadeParams::from_toml(
            "[storm_field]\nlength_km = 50\nnugget = 0.2\nspeed_kmh = [40, 60]\n",
        )
        .unwrap();
        assert_eq!(one.storm.unwrap().length_km, [50.0, 50.0]);
        assert!(
            CascadeParams::from_toml("[storm_field]\nlength_km = 50\nnugget = 2\nspeed_kmh = 4\n")
                .is_err()
        );
        // Tables without the field load as before.
        assert!(
            CascadeParams::from_toml("storm_km2 = 500\n")
                .unwrap()
                .storm
                .is_none()
        );
    }

    #[test]
    fn the_table_round_trips() {
        let mut p = CascadeParams::default();
        p.branch[3][1][2][1] = Branch {
            p10: 0.2,
            p01: 0.1,
            pxx: 0.7,
            a: 1.5,
            b: 1.2,
            n: 99,
        };
        p.bounds_mm[3] = [[0.7, 1.0, 1.2], [1.9, 2.5, 4.0]];
        let q = CascadeParams::from_toml(&p.to_toml("# test\n")).unwrap();
        assert_eq!(q.branch[3][1][2][1].n, 99);
        assert!((q.branch[3][1][2][1].a - 1.5).abs() < 1e-9);
        assert!((q.bounds_mm[3][1][0] - 1.9).abs() < 1e-9);
    }
}
