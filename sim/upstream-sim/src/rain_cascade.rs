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
//! Units: mm per box, hours.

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
    /// ([`crate::subdaily::storm_streams`]), km2; 0: every unit draws on its own.
    pub storm_km2: f64,
}

impl Default for CascadeParams {
    /// Uniform splits (Beta(1, 1)) everywhere: the cascade without a fit.
    fn default() -> Self {
        Self {
            branch: vec![[[[Branch::default(); VOLUMES]; 4]; 2]; LEVELS.len()],
            bounds_mm: vec![[[1.0; VOLUMES - 1]; 2]; LEVELS.len()],
            storm_km2: 0.0,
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
        let mut out = [0.0; 24];
        if total <= 0.0 {
            return out;
        }
        let s = season_of(day_of_year);
        let lens = level_lengths();
        let after = if after_wet { [1.0; 24] } else { [0.0; 24] };
        let mut stage = vec![total];
        for (l, &(parent, first)) in LEVELS.iter().enumerate() {
            let mut next = Vec::with_capacity(stage.len() + 1);
            for (k, &v) in stage.iter().enumerate() {
                let len = lens[l][k];
                if len != parent {
                    next.push(v);
                    continue;
                }
                if v <= 0.0 {
                    next.push(0.0);
                    next.push(0.0);
                    continue;
                }
                let (bw, aw) = neighbours(&stage, &lens[l], k, before, &after);
                let p = position(bw, aw);
                let vol = volume_class(&self.bounds_mm[l][s], v);
                let br = self.branch[l][s][p][vol];
                let u = rng.uniform() * (br.p10 + br.p01 + br.pxx).max(1e-12);
                let x = if u < br.p10 {
                    1.0
                } else if u < br.p10 + br.p01 {
                    0.0
                } else {
                    rng.beta(br.a, br.b)
                };
                let _ = first;
                next.push(v * x);
                next.push(v * (1.0 - x));
            }
            stage = next;
        }
        for (h, v) in out.iter_mut().zip(&stage) {
            *h = *v;
        }
        out
    }

    /// Writes the parameters as TOML (one table per level, season, position and volume class).
    pub fn to_toml(&self, header: &str) -> String {
        let mut s = String::from(header);
        if self.storm_km2 > 0.0 {
            s.push_str(&format!("\nstorm_km2 = {:.1}\n", self.storm_km2));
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
