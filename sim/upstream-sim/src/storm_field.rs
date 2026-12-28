//! Moving storm field of the rain cascade (`docs/modules/subdaily.md`, section 1): the random
//! numbers of the cascade boxes of neighbouring units are correlated by their distance, and the
//! pattern travels from west to east.
//!
//! Every branching draw of the cascade ([`crate::rain_cascade`]) takes one uniform number `U`. In
//! the field mode `U = Phi(Z)` (a Gaussian copula) with
//!
//! `Z = sqrt(1 - n) G(x - v t, y) + sqrt(n) E`,
//!
//! where `G` is a smooth standard Gaussian random field, frozen and advected eastwards with the
//! speed `v` during the day (Taylor's hypothesis: the field a unit sees at hour `t` of the day is
//! the field at `x - v t`), `E` a standard normal number of the unit alone (the nugget, share `n`
//! of the variance), `t` the centre hour of the cascade box (0 to 24) and `(x, y)` the unit's
//! centroid. Every day and every cascade level has a field of its own, so the draws of different
//! levels stay independent as in the fitted cascade, and a slow or standing field does not put a
//! unit's bursts into the same hours day after day.
//!
//! `G` is white noise on a square lattice of spacing `L` smoothed with the quadratic B-spline
//! (nine nodes around a point) and divided by the root of the sum of the squared weights, so its
//! variance is 1 everywhere. Its correlation along an axis is that of the quintic B-spline:
//! about 0.90 at `L / 3`, 0.39 at `L`, 0.015 at `2 L` and 0 beyond `3 L`. The node values come
//! from a hash of the seed, the season, the level, the day and the node, so every draw is independent of
//! the order of evaluation (counter-based) and the GPU draws the same numbers
//! (`sim/upstream-gpu/shaders/cascade.wgsl`): lattice coordinates are fixed-point integers (1/65536
//! of a cell), the hashes 64-bit integer arithmetic, the normal numbers a table lookup.
//!
//! Units: km, km/h, hours.

use crate::rain_cascade::LEVELS;
use std::sync::OnceLock;

/// Fixed-point scale of the lattice coordinates (1/65536 of a cell).
pub const FIXED: i64 = 1 << 16;

/// Entries of the table of the standard normal quantiles ([`normal_table`]) minus one.
pub const NORMAL_STEPS: usize = 1024;

/// Parameters of the field per season (index 0 winter, October to March; 1 summer, as
/// [`crate::rain_cascade::season_of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StormField {
    /// Lattice spacing of the field, km (the correlation of `G` is 0.39 at this distance).
    pub length_km: [f64; 2],
    /// Share of the variance of every draw that belongs to the unit alone (0 to 1).
    pub nugget: [f64; 2],
    /// Speed of the field towards the east, km/h (negative: towards the west).
    pub speed_kmh: [f64; 2],
}

/// Position of a unit on the lattices of both seasons, in 1/65536 of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldPoint {
    pub x: [i32; 2],
    pub y: [i32; 2],
}

/// SplitMix64 output function (Steele, Lea and Flood 2014), the mixer of every key.
pub fn mix(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

const K_LEVEL: u64 = 0x9E37_79B9_7F4A_7C15;
const K_X: u64 = 0xD1B5_4A32_D192_ED03;
const K_Y: u64 = 0x8CB9_2BA7_2F3D_8DD7;
const K_UNIT: u64 = 0xA076_1D64_78BD_642F;
const K_HOUR: u64 = 0xE703_7ED1_A0B4_28DB;
const K_FIELD: u64 = 0x5707_2F1E_1D5E_ED00;
const K_DAY: u64 = 0xC2B2_AE3D_27D4_EB4F;

/// Key of the field of one season, cascade level and day (the day count of the layer).
pub fn field_key(seed: u64, season: usize, level: usize, day: u64) -> u64 {
    let level_key = mix(seed ^ K_FIELD ^ ((season * 8 + level + 1) as u64).wrapping_mul(K_LEVEL));
    mix(level_key ^ day.wrapping_mul(K_DAY))
}

/// Hash of the lattice node `(i, j)` of the field `key`.
pub fn node_hash(key: u64, i: i64, j: i64) -> u64 {
    mix(mix(key ^ (i as u64).wrapping_mul(K_X)) ^ (j as u64).wrapping_mul(K_Y))
}

/// Hash of the unit's own number (the nugget) for the box of the field `key` at `hour`.
pub fn own_hash(key: u64, unit: u64, hour: u64) -> u64 {
    mix(mix(key ^ K_UNIT ^ unit.wrapping_mul(K_X)) ^ hour.wrapping_mul(K_HOUR))
}

/// Standard normal distribution function after Abramowitz and Stegun (1964), formula 26.2.17
/// (absolute error below 7.5e-8).
pub fn normal_cdf(z: f64) -> f64 {
    const P: f64 = 0.231_641_9;
    const B: [f64; 5] = [
        0.319_381_530,
        -0.356_563_782,
        1.781_477_937,
        -1.821_255_978,
        1.330_274_429,
    ];
    let x = z.abs();
    let t = 1.0 / (1.0 + P * x);
    let poly = t * (B[0] + t * (B[1] + t * (B[2] + t * (B[3] + t * B[4]))));
    let tail = (-0.5 * x * x).exp() * 0.398_942_280_401_432_7 * poly;
    if z >= 0.0 { 1.0 - tail } else { tail }
}

/// Standard normal quantile by bisection of [`normal_cdf`].
fn normal_quantile(p: f64) -> f64 {
    let (mut lo, mut hi) = (-9.0, 9.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if normal_cdf(mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Quantiles of the standard normal distribution at `k / NORMAL_STEPS`, `k = 0..=NORMAL_STEPS`;
/// the two end values are set so that the linear interpolation over the outermost intervals keeps
/// the mean of the tail (`2 E[Z | Z < z_1] - z_1`).
pub fn normal_table() -> &'static [f64] {
    static TABLE: OnceLock<Vec<f64>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let n = NORMAL_STEPS;
        let mut t: Vec<f64> = (0..=n)
            .map(|k| normal_quantile(k as f64 / n as f64))
            .collect();
        let z1 = t[n - 1];
        let pdf = (-0.5 * z1 * z1).exp() * 0.398_942_280_401_432_7;
        let tail_mean = pdf * n as f64;
        t[n] = 2.0 * tail_mean - z1;
        t[0] = -t[n];
        t
    })
}

/// Standard normal number from the top 24 bits of a hash (the GPU's precision of a uniform), by
/// the table of [`normal_table`].
pub fn normal_of(hash: u64) -> f64 {
    normal_from(normal_table(), hash)
}

/// [`normal_of`] with the table at hand.
fn normal_from(t: &[f64], hash: u64) -> f64 {
    let u = (hash >> 40) as usize;
    let k = u >> 14;
    let f = (u & 0x3FFF) as f64 / 16_384.0;
    t[k] + f * (t[k + 1] - t[k])
}

/// Nearest node and quadratic B-spline weights of the nodes before, at and after it for a
/// fixed-point coordinate.
fn axis(c: i64) -> (i64, [f64; 3]) {
    let s = c.wrapping_add(FIXED / 2);
    let m = s >> 16;
    let g = (s & (FIXED - 1)) as f64 / FIXED as f64 - 0.5;
    (
        m,
        [
            0.5 * (0.5 - g) * (0.5 - g),
            0.75 - g * g,
            0.5 * (0.5 + g) * (0.5 + g),
        ],
    )
}

impl StormField {
    /// Checks the parameters: a lattice of at least 1 km, a nugget within 0..1 and a finite speed
    /// of less than 256 cells an hour (the GPU holds the shift in an f32). Any speed down to 0 is
    /// valid: every day has a field of its own, so a standing field still varies from day to day.
    pub fn validate(&self) -> Result<(), String> {
        for s in 0..2 {
            if !(self.length_km[s] >= 1.0 && self.length_km[s] <= 10_000.0) {
                return Err(format!(
                    "storm field: length_km {} out of 1..10000",
                    self.length_km[s]
                ));
            }
            if !(0.0..=1.0).contains(&self.nugget[s]) {
                return Err(format!(
                    "storm field: nugget {} out of 0..1",
                    self.nugget[s]
                ));
            }
            let cells_per_hour = self.speed_kmh[s].abs() / self.length_km[s];
            if cells_per_hour.is_nan() || cells_per_hour >= 256.0 {
                return Err(format!(
                    "storm field: speed_kmh {} too large for the lattice",
                    self.speed_kmh[s]
                ));
            }
        }
        Ok(())
    }

    /// Lattice position of a point at `(x_km, y_km)` (x towards the east); coordinates beyond
    /// 32,768 cells from the origin are clamped.
    pub fn point(&self, x_km: f64, y_km: f64) -> FieldPoint {
        let q = |v: f64, s: usize| {
            (v / self.length_km[s] * FIXED as f64)
                .round()
                .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
        };
        FieldPoint {
            x: [q(x_km, 0), q(x_km, 1)],
            y: [q(y_km, 0), q(y_km, 1)],
        }
    }

    /// Eastward shift of the field per hour, 1/65536 of a cell.
    pub fn shift(&self, season: usize) -> i64 {
        (self.speed_kmh[season] / self.length_km[season] * FIXED as f64).round() as i64
    }

    /// Weight of the field and of the unit's own number: `sqrt(1 - n)` and `sqrt(n)`.
    pub fn weights(&self, season: usize) -> (f64, f64) {
        let n = self.nugget[season].clamp(0.0, 1.0);
        ((1.0 - n).sqrt(), n.sqrt())
    }

    /// The field of day `day` (the day count) in `season`, for the numbers of many boxes.
    pub fn day(&self, seed: u64, season: usize, day: u64) -> FieldDay {
        FieldDay {
            keys: std::array::from_fn(|level| field_key(seed, season, level, day)),
            season,
            shift: self.shift(season),
            weights: self.weights(season),
        }
    }

    /// The smooth field `G` of `key` at the fixed-point lattice position `(xi, eta)`.
    pub fn smooth(key: u64, xi: i64, eta: i64) -> f64 {
        let (mx, wx) = axis(xi);
        let (my, wy) = axis(eta);
        let table = normal_table();
        let mut sum = 0.0;
        for (b, wb) in wy.iter().enumerate() {
            let mut row = 0.0;
            for (a, wa) in wx.iter().enumerate() {
                let hash = node_hash(key, mx + a as i64 - 1, my + b as i64 - 1);
                row += wa * normal_from(table, hash);
            }
            sum += wb * row;
        }
        let norm = |w: &[f64; 3]| w.iter().map(|x| x * x).sum::<f64>();
        sum / (norm(&wx) * norm(&wy)).sqrt()
    }

    /// The normal number `Z` of the box of `level` centred at `hour` (0 to 24) of day `day` (the
    /// day count) for the unit `unit` at `p` in `season`.
    #[allow(clippy::too_many_arguments)]
    pub fn normal(
        &self,
        seed: u64,
        p: FieldPoint,
        unit: u64,
        season: usize,
        level: usize,
        day: u64,
        hour: u64,
    ) -> f64 {
        self.day(seed, season, day).normal(p, unit, level, hour)
    }

    /// The uniform number `Phi(Z)` of [`StormField::normal`], in (0, 1).
    #[allow(clippy::too_many_arguments)]
    pub fn uniform(
        &self,
        seed: u64,
        p: FieldPoint,
        unit: u64,
        season: usize,
        level: usize,
        day: u64,
        hour: u64,
    ) -> f64 {
        normal_cdf(self.normal(seed, p, unit, season, level, day, hour)).clamp(1e-12, 1.0 - 1e-12)
    }
}

/// The storm field of one day: what [`StormField::normal`] computes once for all its boxes.
#[derive(Clone, Copy, Debug)]
pub struct FieldDay {
    keys: [u64; LEVELS.len()],
    season: usize,
    shift: i64,
    weights: (f64, f64),
}

impl FieldDay {
    /// [`StormField::normal`] of the day.
    pub fn normal(&self, p: FieldPoint, unit: u64, level: usize, hour: u64) -> f64 {
        let key = self.keys[level];
        let xi = i64::from(p.x[self.season]).wrapping_sub(self.shift.wrapping_mul(hour as i64));
        let g = StormField::smooth(key, xi, i64::from(p.y[self.season]));
        let (wf, wn) = self.weights;
        wf * g + wn * normal_of(own_hash(key, unit, hour))
    }

    /// [`StormField::uniform`] of the day.
    pub fn uniform(&self, p: FieldPoint, unit: u64, level: usize, hour: u64) -> f64 {
        normal_cdf(self.normal(p, unit, level, hour)).clamp(1e-12, 1.0 - 1e-12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELD: StormField = StormField {
        length_km: [60.0, 40.0],
        nugget: [0.2, 0.3],
        speed_kmh: [80.0, 50.0],
    };

    fn corr(a: &[f64], b: &[f64]) -> f64 {
        let n = a.len() as f64;
        let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (x, y) in a.iter().zip(b) {
            ab += (x - ma) * (y - mb);
            aa += (x - ma).powi(2);
            bb += (y - mb).powi(2);
        }
        ab / (aa * bb).sqrt()
    }

    #[test]
    fn the_normal_distribution_function_and_its_table() {
        // Abramowitz and Stegun, Table 26.1: Phi(1) = 0.8413447, Phi(1.96) = 0.9750021.
        assert!((normal_cdf(1.0) - 0.841_344_7).abs() < 1e-7);
        assert!((normal_cdf(1.96) - 0.975_002_1).abs() < 1e-7);
        assert!((normal_cdf(-1.0) - 0.158_655_3).abs() < 1e-7);
        let t = normal_table();
        assert_eq!(t.len(), NORMAL_STEPS + 1);
        assert!(t[NORMAL_STEPS / 2].abs() < 1e-9);
        assert!(t.windows(2).all(|w| w[1] > w[0]));
        // Normal numbers from hashes: mean 0, variance 1, and the tails.
        let z: Vec<f64> = (0..200_000u64).map(|k| normal_of(mix(k))).collect();
        let n = z.len() as f64;
        let mean = z.iter().sum::<f64>() / n;
        let var = z.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        assert!(mean.abs() < 0.01, "{mean}");
        assert!((var - 1.0).abs() < 0.01, "{var}");
        let above = z.iter().filter(|x| **x > 1.96).count() as f64 / n;
        assert!((above - 0.025).abs() < 0.002, "{above}");
    }

    /// The draws are the same whatever the order, and the uniforms are uniform.
    #[test]
    fn draws_are_deterministic_and_uniform() {
        let p = FIELD.point(4600.0, 2800.0);
        let a = FIELD.uniform(7, p, 3, 1, 2, 51, 12);
        let _ = FIELD.uniform(7, p, 4, 1, 2, 51, 12);
        assert_eq!(a, FIELD.uniform(7, p, 3, 1, 2, 51, 12));
        assert_ne!(a, FIELD.uniform(8, p, 3, 1, 2, 51, 12));
        assert_ne!(a, FIELD.uniform(7, p, 3, 1, 3, 51, 12));
        assert_ne!(a, FIELD.uniform(7, p, 3, 1, 2, 52, 12));
        let mut bins = [0usize; 10];
        let n = 50_000;
        for k in 0..n {
            let q = FIELD.point(4600.0 + 0.37 * k as f64, 2800.0 + 0.11 * k as f64);
            let u = FIELD.uniform(1, q, k, k as usize % 2, 0, k, 12);
            bins[(u * 10.0) as usize] += 1;
        }
        for b in bins {
            assert!((b as f64 / n as f64 - 0.1).abs() < 0.006, "{bins:?}");
        }
    }

    /// Correlation of the draws of two units by their distance: `1 - n` at the same place, the
    /// quintic B-spline along an axis, none beyond three lattice cells.
    #[test]
    fn correlation_falls_with_distance() {
        let field = FIELD;
        let s = 1;
        // Two units at a fixed offset, every sample on another day (a field of its own), so the
        // samples are independent.
        let draws = |dx: f64, dy: f64| -> (Vec<f64>, Vec<f64>) {
            (0..40_000u64)
                .map(|k| {
                    let x = 4600.0 + (k % 97) as f64 * 3.1;
                    let y = 2800.0 + (k % 89) as f64 * 2.3;
                    let (pa, pb) = (field.point(x, y), field.point(x + dx, y + dy));
                    (
                        field.normal(5, pa, 0, s, 1, k, 13),
                        field.normal(5, pb, 1, s, 1, k, 13),
                    )
                })
                .unzip()
        };
        let l = field.length_km[s];
        let (a, b) = draws(0.0, 0.0);
        assert!((corr(&a, &b) - 0.7).abs() < 0.02, "{}", corr(&a, &b));
        let (a, b) = draws(l, 0.0);
        let r1 = corr(&a, &b);
        let (a, b) = draws(0.0, l / 3.0);
        let r3 = corr(&a, &b);
        let (a, b) = draws(2.0 * l, 0.0);
        let r2 = corr(&a, &b);
        let (a, b) = draws(3.1 * l, 0.0);
        let r4 = corr(&a, &b);
        println!("correlation at L/3 {r3:.3}, L {r1:.3}, 2L {r2:.3}, 3.1L {r4:.3}");
        // Along an axis about `(1 - n) B5(d) / B5(0)`: 0.39 at one cell, 0.015 at two.
        assert!((r1 - 0.7 * 0.39).abs() < 0.04, "{r1}");
        assert!(r3 > r1 && r3 < 0.7, "{r3}");
        assert!(r2.abs() < 0.04, "{r2}");
        assert!(r4.abs() < 0.03, "{r4}");
    }

    /// The field travels east: a unit at `d` km east of another draws at `t + d / v` what the
    /// other drew at `t` (up to the nugget), not at the same hour.
    #[test]
    fn the_field_moves_east() {
        let field = StormField {
            nugget: [0.0; 2],
            length_km: [40.0; 2],
            speed_kmh: [50.0; 2],
        };
        let p = field.point(4500.0, 2700.0);
        let east = field.point(4600.0, 2700.0);
        for (day, h) in [(0u64, 1u64), (40, 10), (3625, 21)] {
            let here = field.normal(3, p, 0, 0, 4, day, h);
            let later = field.normal(3, east, 1, 0, 4, day, h + 2);
            assert!((here - later).abs() < 1e-9, "{here} {later}");
        }
        let (a, b): (Vec<f64>, Vec<f64>) = (0..5000u64)
            .map(|k| {
                (
                    field.normal(3, p, 0, 0, 4, k, 7),
                    field.normal(3, east, 1, 0, 4, k, 7),
                )
            })
            .unzip();
        assert!(corr(&a, &b).abs() < 0.05);
    }

    /// Every day has a field of its own: a standing field (speed 0) does not give a unit the same
    /// draw at the same hour day after day, and the field is the same for all units of a day.
    #[test]
    fn a_standing_field_changes_from_day_to_day() {
        let field = StormField {
            nugget: [0.0; 2],
            length_km: [100.0; 2],
            speed_kmh: [0.0; 2],
        };
        assert!(field.validate().is_ok());
        let p = field.point(4500.0, 2700.0);
        let near = field.point(4505.0, 2700.0);
        let (mut today, mut next, mut neighbour) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..5000u64 {
            today.push(field.normal(2, p, 0, 1, 3, 2 * k, 10));
            next.push(field.normal(2, p, 0, 1, 3, 2 * k + 1, 10));
            neighbour.push(field.normal(2, near, 1, 1, 3, 2 * k, 10));
        }
        assert!(corr(&today, &next).abs() < 0.05, "{}", corr(&today, &next));
        assert!(corr(&today, &neighbour) > 0.95);
        let bad = StormField {
            speed_kmh: [f64::NAN, 10.0],
            ..field
        };
        assert!(bad.validate().is_err());
        let fast = StormField {
            speed_kmh: [f64::INFINITY, 10.0],
            ..field
        };
        assert!(fast.validate().is_err());
    }
}
