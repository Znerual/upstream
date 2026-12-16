//! Numerical helpers for the weather generator: normal distribution, bivariate normal
//! probabilities and tetrachoric correlation, dense symmetric linear algebra, empirical
//! quantiles and the generalised Pareto tail.
//!
//! Sources:
//! - Normal CDF: Hart (1968) rational approximation in the double-precision form of
//!   West (2005, Wilmott Magazine 9, 54-56), accurate to about 1e-15.
//! - Normal quantile: Acklam's rational approximation refined by Halley steps.
//! - Bivariate normal probability by Plackett's identity,
//!   `Phi2(h,k;r) = Phi(h) Phi(k) + int_0^r phi2(h,k;s) ds`, with the substitution `s = sin(theta)`
//!   (Drezner and Wesolowsky 1990, Journal of Statistical Computation and Simulation 35, 101-107)
//!   that removes the end-point singularity, integrated by Gauss-Legendre quadrature.
//! - Tetrachoric correlation: the correlation of a bivariate normal pair that gives an observed
//!   joint probability of two exceedances (Pearson 1900), as used for occurrence in multi-site
//!   precipitation generators (Wilks 1998, Journal of Hydrology 210, 178-191).
//! - Generalised Pareto fit by probability-weighted moments (Hosking and Wallis 1987,
//!   Technometrics 29, 339-349).

use std::f64::consts::{PI, TAU};

/// Standard normal density.
pub fn norm_pdf(x: f64) -> f64 {
    (-0.5 * x * x).exp() / TAU.sqrt()
}

/// Standard normal cumulative distribution function.
pub fn norm_cdf(x: f64) -> f64 {
    let xabs = x.abs();
    if xabs > 37.0 {
        return if x > 0.0 { 1.0 } else { 0.0 };
    }
    let e = (-0.5 * xabs * xabs).exp();
    let tail = if xabs < 7.071_067_811_865_47 {
        let mut b = 3.526_249_659_989_11e-2 * xabs + 0.700_383_064_443_688;
        b = b * xabs + 6.373_962_203_531_65;
        b = b * xabs + 33.912_866_078_383;
        b = b * xabs + 112.079_291_497_871;
        b = b * xabs + 221.213_596_169_931;
        b = b * xabs + 220.206_867_912_376;
        let num = e * b;
        let mut c = 8.838_834_764_831_84e-2 * xabs + 1.755_667_163_182_64;
        c = c * xabs + 16.064_177_579_207;
        c = c * xabs + 86.780_732_202_946_1;
        c = c * xabs + 296.564_248_779_674;
        c = c * xabs + 637.333_633_378_831;
        c = c * xabs + 793.826_512_519_948;
        c = c * xabs + 440.413_735_824_752;
        num / c
    } else {
        let mut b = xabs + 0.65;
        b = xabs + 4.0 / b;
        b = xabs + 3.0 / b;
        b = xabs + 2.0 / b;
        b = xabs + 1.0 / b;
        e / b / 2.506_628_274_631
    };
    if x > 0.0 { 1.0 - tail } else { tail }
}

/// Standard normal quantile function (inverse of [`norm_cdf`]); clamps `p` to (1e-300, 1 - 1e-16).
pub fn norm_inv(p: f64) -> f64 {
    const A: [f64; 6] = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    const B: [f64; 5] = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    const C: [f64; 6] = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    const D: [f64; 4] = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    let p = p.clamp(1e-300, 1.0 - 1e-16);
    let plow = 0.024_25;
    let mut x = if p < plow {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= 1.0 - plow {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };
    // Halley refinement.
    for _ in 0..2 {
        let err = norm_cdf(x) - p;
        let u = err * TAU.sqrt() * (0.5 * x * x).exp();
        x -= u / (1.0 + 0.5 * x * u);
    }
    x
}

/// Nodes and weights of the `n`-point Gauss-Legendre rule on [-1, 1].
pub fn gauss_legendre(n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut x = vec![0.0; n];
    let mut w = vec![0.0; n];
    for i in 0..n {
        let mut z = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
        let mut dp = 1.0;
        for _ in 0..100 {
            let (mut p1, mut p2) = (1.0, 0.0);
            for j in 0..n {
                let p3 = p2;
                p2 = p1;
                p1 = ((2 * j + 1) as f64 * z * p2 - j as f64 * p3) / (j + 1) as f64;
            }
            dp = n as f64 * (z * p1 - p2) / (z * z - 1.0);
            let dz = p1 / dp;
            z -= dz;
            if dz.abs() < 1e-15 {
                break;
            }
        }
        x[i] = z;
        w[i] = 2.0 / ((1.0 - z * z) * dp * dp);
    }
    (x, w)
}

/// Bivariate standard normal CDF `P(X <= h, Y <= k)` for correlation `rho` in (-1, 1).
pub fn bivariate_normal_cdf(h: f64, k: f64, rho: f64, rule: &(Vec<f64>, Vec<f64>)) -> f64 {
    let base = norm_cdf(h) * norm_cdf(k);
    if rho == 0.0 {
        return base;
    }
    let upper = rho.clamp(-0.999_999, 0.999_999).asin();
    let (half, mid) = (0.5 * upper, 0.5 * upper);
    let mut sum = 0.0;
    for (x, w) in rule.0.iter().zip(&rule.1) {
        let theta = mid + half * x;
        let (s, c) = theta.sin_cos();
        let q = h * h - 2.0 * s * h * k + k * k;
        sum += w * (-q / (2.0 * c * c)).exp();
    }
    base + sum * half / TAU
}

/// Correlation of a bivariate normal pair for which `P(X <= t1, Y <= t2) = p_both`.
/// Bisection on the monotone map from correlation to joint probability; values outside the
/// Frechet bounds give +-0.9999.
pub fn tetrachoric(t1: f64, t2: f64, p_both: f64, rule: &(Vec<f64>, Vec<f64>)) -> f64 {
    let f = |r: f64| bivariate_normal_cdf(t1, t2, r, rule) - p_both;
    let (mut lo, mut hi) = (-0.9999, 0.9999);
    if f(hi) <= 0.0 {
        return hi;
    }
    if f(lo) >= 0.0 {
        return lo;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Value of an empty `f64` sum (`Iterator::sum`), the start of every dot product below, so that
/// the tiled kernels reproduce `iter().map(..).sum()` bit for bit.
pub(super) fn sum_start() -> f64 {
    std::iter::empty::<f64>().sum()
}

/// Lower Cholesky factor of a symmetric positive-definite `n x n` matrix (row-major), or `None`.
///
/// Every entry is computed as in the textbook row-by-row algorithm,
/// `l_ij = (a_ij - sum_{k<j} l_ik l_jk) / l_jj` with the sum taken in the order `k = 0, 1, ...`,
/// so the factor is bit-identical to [`cholesky_serial`] and independent of the number of
/// threads. Only the order in which entries are computed changes: column blocks of
/// [`CHOLESKY_BLOCK`] columns, the part of each sum that runs over earlier blocks computed for 4 x 4
/// tiles of entries at once (independent accumulators, each still summed in order) and the rows
/// below the diagonal block in parallel.
pub fn cholesky(a: &[f64], n: usize) -> Option<Vec<f64>> {
    if n < 2 * CHOLESKY_BLOCK {
        return cholesky_serial(a, n);
    }
    use rayon::prelude::*;
    const B: usize = CHOLESKY_BLOCK;
    let mut l = vec![0.0; n * n];
    let mut packed = Vec::new();
    for j0 in (0..n).step_by(B) {
        let j1 = (j0 + B).min(n);
        let bw = j1 - j0;
        // Rows j0..j1, columns 0..j0, transposed: packed[k * bw + b] = l[j0 + b][k].
        packed.clear();
        packed.resize(j0 * bw, 0.0);
        for b in 0..bw {
            for k in 0..j0 {
                packed[k * bw + b] = l[(j0 + b) * n + k];
            }
        }
        // Diagonal block, row by row as in the serial algorithm.
        for i in j0..j1 {
            for j in j0..=i {
                let mut s = a[i * n + j];
                for k in 0..j {
                    s -= l[i * n + k] * l[j * n + k];
                }
                if i == j {
                    if s <= 1e-12 {
                        return None;
                    }
                    l[i * n + i] = s.sqrt();
                } else {
                    l[i * n + j] = s / l[j * n + j];
                }
            }
        }
        // Rows j0..j1, columns j0..j1 (the finished diagonal block): diag[b * bw + c] = l[j0+b][j0+c].
        let diag: Vec<f64> = (0..bw * bw)
            .map(|bc| l[(j0 + bc / bw) * n + j0 + bc % bw])
            .collect();
        let packed = &packed;
        let diag = &diag;
        l[j1 * n..]
            .par_chunks_mut(4 * n)
            .enumerate()
            .for_each(|(chunk, rows)| {
                let nr = rows.len() / n;
                let i0 = j1 + 4 * chunk;
                // Part of the sums over the earlier blocks (k < j0), tiles of 4 rows x 4 columns.
                let mut part = [[0.0f64; B]; 4];
                let mut b0 = 0;
                while b0 < bw {
                    let cw = (bw - b0).min(4);
                    let mut acc = [[0.0f64; 4]; 4];
                    for r in 0..nr {
                        for c in 0..cw {
                            acc[r][c] = a[(i0 + r) * n + j0 + b0 + c];
                        }
                    }
                    if nr == 4 && cw == 4 {
                        let (r0, rest) = rows.split_at(n);
                        let (r1, rest) = rest.split_at(n);
                        let (r2, r3) = rest.split_at(n);
                        for k in 0..j0 {
                            let p = &packed[k * bw + b0..k * bw + b0 + 4];
                            let x = [r0[k], r1[k], r2[k], r3[k]];
                            for r in 0..4 {
                                for c in 0..4 {
                                    acc[r][c] -= x[r] * p[c];
                                }
                            }
                        }
                    } else {
                        for k in 0..j0 {
                            for r in 0..nr {
                                let x = rows[r * n + k];
                                for c in 0..cw {
                                    acc[r][c] -= x * packed[k * bw + b0 + c];
                                }
                            }
                        }
                    }
                    for r in 0..nr {
                        for c in 0..cw {
                            part[r][b0 + c] = acc[r][c];
                        }
                    }
                    b0 += cw;
                }
                // Rest of each sum inside the diagonal block (k = j0..j), then the division.
                for r in 0..nr {
                    let row = &mut rows[r * n..(r + 1) * n];
                    for b in 0..bw {
                        let mut s = part[r][b];
                        for c in 0..b {
                            s -= row[j0 + c] * diag[b * bw + c];
                        }
                        row[j0 + b] = s / diag[b * bw + b];
                    }
                }
            });
    }
    Some(l)
}

/// Column-block width of the parallel [`cholesky`].
pub const CHOLESKY_BLOCK: usize = 32;

/// Reference row-by-row Cholesky factor (Golub and Van Loan, algorithm 4.2.1), used for small
/// matrices and as the reference of the tests.
pub fn cholesky_serial(a: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if s <= 1e-12 {
                    return None;
                }
                l[i * n + i] = s.sqrt();
            } else {
                l[i * n + j] = s / l[j * n + j];
            }
        }
    }
    Some(l)
}

/// Cholesky factor of `a` after adding the smallest tried multiple of the identity that makes
/// it positive definite (0, 1e-8, 1e-6, ..., 1e-1 times the mean diagonal).
pub fn cholesky_jittered(a: &[f64], n: usize) -> Vec<f64> {
    let mean_diag = (0..n).map(|i| a[i * n + i]).sum::<f64>() / n as f64;
    let mut m = a.to_vec();
    for jitter in [0.0, 1e-8, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1, 1.0] {
        for i in 0..n {
            m[i * n + i] = a[i * n + i] + jitter * mean_diag;
        }
        if let Some(l) = cholesky(&m, n) {
            return l;
        }
    }
    // Unreachable for any matrix with a positive diagonal; fall back to a diagonal factor.
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        l[i * n + i] = a[i * n + i].abs().sqrt();
    }
    l
}

/// `y = L x` for a lower-triangular row-major `L`.
pub fn lower_mul(l: &[f64], n: usize, x: &[f64], y: &mut [f64]) {
    for i in 0..n {
        let row = &l[i * n..i * n + i + 1];
        y[i] = row.iter().zip(x).map(|(a, b)| a * b).sum();
    }
}

/// [`lower_mul`] for several vectors at once: `xs` holds `xs.len() / n` vectors of length `n`
/// one after the other, `ys` receives the products in the same layout. Bit-identical to calling
/// [`lower_mul`] per vector (every dot product is summed in the same order).
pub fn lower_mul_many(l: &[f64], n: usize, xs: &[f64], ys: &mut [f64]) {
    let count = xs.len() / n.max(1);
    let mut t = vec![0.0; n * count];
    lower_mul_many_t(l, n, xs, &mut t);
    for i in 0..n {
        for v in 0..count {
            ys[v * n + i] = t[i * count + v];
        }
    }
}

/// [`lower_mul_many`] with the products element-major: `ys[i * count + v]` is element `i` of the
/// product with vector `v`. `L` is read once for all vectors, and blocks of its rows are shared
/// between threads when the product is large; each dot product is summed in the order of
/// [`lower_mul`], so the result is bit-identical to it and independent of the number of threads.
pub fn lower_mul_many_t(l: &[f64], n: usize, xs: &[f64], ys: &mut [f64]) {
    let count = xs.len() / n.max(1);
    if count == 0 {
        return;
    }
    // Products below about a million multiplications are faster on one thread.
    if count == 1 || n * (n + 1) / 2 * count < 1 << 20 {
        let mut y = vec![0.0; n];
        for (v, x) in xs.chunks_exact(n).enumerate() {
            lower_mul(l, n, x, &mut y);
            for (i, &val) in y.iter().enumerate() {
                ys[i * count + v] = val;
            }
        }
        return;
    }
    use rayon::prelude::*;
    // Vectors in groups of LANES, interleaved per element within a group:
    // xt[(g * n + k) * LANES + j] = xs[g * LANES + j][k] (zero beyond the last vector).
    const LANES: usize = 8;
    let groups = count.div_ceil(LANES);
    let mut xt = vec![0.0; groups * n * LANES];
    for (v, x) in xs.chunks_exact(n).enumerate() {
        let (g, j) = (v / LANES, v % LANES);
        for (k, &val) in x.iter().enumerate() {
            xt[(g * n + k) * LANES + j] = val;
        }
    }
    let start = sum_start();
    // Two rows of L share every load of the vectors; each accumulator sums in the order of
    // `lower_mul` (k = 0, 1, ...), so the tiling does not change any value.
    const ROWS: usize = 16;
    ys[..n * count]
        .par_chunks_mut(ROWS * count)
        .enumerate()
        .for_each(|(block, out)| {
            let i0 = block * ROWS;
            let rows = out.len() / count;
            let mut r = 0;
            while r < rows {
                let pair = rows - r >= 2;
                let i = i0 + r;
                for g in 0..groups {
                    let xg = &xt[g * n * LANES..(g + 1) * n * LANES];
                    let mut acc0 = [start; LANES];
                    let mut acc1 = [start; LANES];
                    let row0 = &l[i * n..i * n + i + 1];
                    if pair {
                        let row1 = &l[(i + 1) * n..(i + 1) * n + i + 2];
                        // Shared part of the two rows, then the last term of row i + 1.
                        for (k, (&a0, &a1)) in row0.iter().zip(row1).enumerate() {
                            let x: &[f64; LANES] =
                                xg[k * LANES..(k + 1) * LANES].try_into().unwrap();
                            for j in 0..LANES {
                                acc0[j] += a0 * x[j];
                                acc1[j] += a1 * x[j];
                            }
                        }
                        let x: &[f64; LANES] =
                            xg[(i + 1) * LANES..(i + 2) * LANES].try_into().unwrap();
                        for j in 0..LANES {
                            acc1[j] += row1[i + 1] * x[j];
                        }
                    } else {
                        for (k, &a) in row0.iter().enumerate() {
                            let x: &[f64; LANES] =
                                xg[k * LANES..(k + 1) * LANES].try_into().unwrap();
                            for j in 0..LANES {
                                acc0[j] += a * x[j];
                            }
                        }
                    }
                    let lanes = (count - g * LANES).min(LANES);
                    out[r * count + g * LANES..r * count + g * LANES + lanes]
                        .copy_from_slice(&acc0[..lanes]);
                    if pair {
                        out[(r + 1) * count + g * LANES..(r + 1) * count + g * LANES + lanes]
                            .copy_from_slice(&acc1[..lanes]);
                    }
                }
                r += if pair { 2 } else { 1 };
            }
        });
}

/// Number of terms of the annual harmonic basis: constant and four cosine/sine pairs.
pub const HARMONICS: usize = 9;

/// Annual harmonic basis at the fraction `f` in [0, 1) of the year.
pub fn harmonic_basis(f: f64) -> [f64; HARMONICS] {
    let mut b = [1.0; HARMONICS];
    for h in 1..=4 {
        let a = TAU * h as f64 * f;
        b[2 * h - 1] = a.cos();
        b[2 * h] = a.sin();
    }
    b
}

/// Solves `A x = b` for a small dense system by Gaussian elimination with partial pivoting.
pub fn solve_linear(a: &[f64], b: &[f64], n: usize) -> Vec<f64> {
    let mut m = a.to_vec();
    let mut x = b.to_vec();
    for col in 0..n {
        let piv = (col..n)
            .max_by(|&i, &j| m[i * n + col].abs().total_cmp(&m[j * n + col].abs()))
            .unwrap_or(col);
        if m[piv * n + col].abs() < 1e-14 {
            continue;
        }
        for k in 0..n {
            m.swap(col * n + k, piv * n + k);
        }
        x.swap(col, piv);
        for r in col + 1..n {
            let f = m[r * n + col] / m[col * n + col];
            for k in col..n {
                m[r * n + k] -= f * m[col * n + k];
            }
            x[r] -= f * x[col];
        }
    }
    for col in (0..n).rev() {
        let mut s = x[col];
        for k in col + 1..n {
            s -= m[col * n + k] * x[k];
        }
        x[col] = if m[col * n + col].abs() < 1e-14 {
            0.0
        } else {
            s / m[col * n + col]
        };
    }
    x
}

/// Eigenvalues and eigenvectors (columns, row-major `n x n`) of a symmetric matrix by cyclic
/// Jacobi rotations (Golub and Van Loan, section 8.5).
pub fn symmetric_eigen(a: &[f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let (vals, vt) = symmetric_eigen_rows(a, n);
    let mut v = vec![0.0; n * n];
    for k in 0..n {
        for i in 0..n {
            v[i * n + k] = vt[k * n + i];
        }
    }
    (vals, v)
}

/// [`symmetric_eigen`] with the eigenvectors as rows (`vt[k * n + i]` is component `i` of
/// eigenvector `k`). The rotations of the eigenvector matrix then run along rows (contiguous in
/// memory); the arithmetic and therefore every value is the same as with columns.
pub fn symmetric_eigen_rows(a: &[f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut m = a.to_vec();
    let mut vt = vec![0.0; n * n];
    for i in 0..n {
        vt[i * n + i] = 1.0;
    }
    for _ in 0..60 {
        let off: f64 = (0..n)
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .map(|(i, j)| m[i * n + j] * m[i * n + j])
            .sum();
        let diag: f64 = (0..n).map(|i| m[i * n + i] * m[i * n + i]).sum();
        if off <= 1e-24 * diag.max(1e-300) {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = m[p * n + q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (m[q * n + q] - m[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (m[k * n + p], m[k * n + q]);
                    m[k * n + p] = c * akp - s * akq;
                    m[k * n + q] = s * akp + c * akq;
                }
                let (head, tail) = m.split_at_mut(q * n);
                let (row_p, row_q) = (&mut head[p * n..p * n + n], &mut tail[..n]);
                for (apk, aqk) in row_p.iter_mut().zip(row_q.iter_mut()) {
                    let (x, y) = (*apk, *aqk);
                    *apk = c * x - s * y;
                    *aqk = s * x + c * y;
                }
                let (head, tail) = vt.split_at_mut(q * n);
                let (vp, vq) = (&mut head[p * n..p * n + n], &mut tail[..n]);
                for (vkp, vkq) in vp.iter_mut().zip(vq.iter_mut()) {
                    let (x, y) = (*vkp, *vkq);
                    *vkp = c * x - s * y;
                    *vkq = s * x + c * y;
                }
            }
        }
    }
    ((0..n).map(|i| m[i * n + i]).collect(), vt)
}

/// Nearest valid correlation matrix: eigenvalues below `floor` are raised to it and the
/// diagonal is rescaled to one (Higham-style clipping; adequate for matrices that are nearly
/// positive semi-definite). Rows of the result are computed in parallel; each entry sums over the
/// eigenvectors in the same order as a serial loop.
pub fn clip_to_correlation(a: &[f64], n: usize, floor: f64) -> Vec<f64> {
    use rayon::prelude::*;
    let (vals, vt) = symmetric_eigen_rows(a, n);
    let lam: Vec<f64> = vals.iter().map(|v| v.max(floor)).collect();
    let mut out = vec![0.0; n * n];
    out.par_chunks_mut(n.max(1))
        .enumerate()
        .for_each(|(i, row)| {
            for k in 0..n {
                let vik = vt[k * n + i] * lam[k];
                let vk = &vt[k * n..(k + 1) * n];
                for (o, &vjk) in row.iter_mut().zip(vk) {
                    *o += vik * vjk;
                }
            }
        });
    let d: Vec<f64> = (0..n).map(|i| out[i * n + i].max(1e-12).sqrt()).collect();
    out.par_chunks_mut(n.max(1))
        .enumerate()
        .for_each(|(i, row)| {
            for (j, o) in row.iter_mut().enumerate() {
                *o /= d[i] * d[j];
            }
            row[i] = 1.0;
        });
    out
}

/// Quantile of a sorted sample by linear interpolation between order statistics
/// (Hazen plotting positions `(i + 0.5) / n`).
pub fn quantile_sorted(sorted: &[f32], q: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return f64::NAN;
    }
    let pos = q * n as f64 - 0.5;
    if pos <= 0.0 {
        return f64::from(sorted[0]);
    }
    if pos >= (n - 1) as f64 {
        return f64::from(sorted[n - 1]);
    }
    let i = pos.floor() as usize;
    let f = pos - i as f64;
    f64::from(sorted[i]) * (1.0 - f) + f64::from(sorted[i + 1]) * f
}

/// Empirical non-exceedance level of `x` in a sorted sample, with ties at their mid-rank,
/// kept inside (0.5/n, 1 - 0.5/n).
pub fn empirical_level(sorted: &[f32], x: f32) -> f64 {
    let n = sorted.len() as f64;
    let lo = sorted.partition_point(|&v| v < x) as f64;
    let hi = sorted.partition_point(|&v| v <= x) as f64;
    (0.5 * (lo + hi) / n).clamp(0.5 / n, 1.0 - 0.5 / n)
}

/// Generalised Pareto parameters `(sigma, xi)` of excesses over a threshold, by probability-
/// weighted moments, with `xi` limited to `[xi_min, xi_max]`.
pub fn gpd_fit_pwm(excesses: &mut [f64], xi_min: f64, xi_max: f64) -> (f64, f64) {
    let n = excesses.len();
    if n < 8 {
        let mean = excesses.iter().sum::<f64>() / n.max(1) as f64;
        return (mean.max(1e-6), 0.1);
    }
    excesses.sort_by(f64::total_cmp);
    let nf = n as f64;
    let a0 = excesses.iter().sum::<f64>() / nf;
    let a1 = excesses
        .iter()
        .enumerate()
        .map(|(i, &y)| (1.0 - (i as f64 + 0.65) / nf) * y)
        .sum::<f64>()
        / nf;
    let xi = (2.0 - a0 / (a0 - 2.0 * a1)).clamp(xi_min, xi_max);
    // Scale from the mean for the clamped shape: mean excess = sigma / (1 - xi).
    ((a0 * (1.0 - xi)).max(1e-6), xi)
}

/// Quantile of the generalised Pareto distribution at exceedance probability `s` in (0, 1]
/// (the excess over the threshold).
pub fn gpd_excess(sigma: f64, xi: f64, s: f64) -> f64 {
    let s = s.clamp(1e-12, 1.0);
    if xi.abs() < 1e-6 {
        -sigma * s.ln()
    } else {
        sigma / xi * (s.powf(-xi) - 1.0)
    }
}

/// Exceedance probability of an excess `y >= 0` under the generalised Pareto distribution.
pub fn gpd_survival(sigma: f64, xi: f64, y: f64) -> f64 {
    if xi.abs() < 1e-6 {
        (-y / sigma).exp()
    } else {
        (1.0 + xi * y / sigma).max(1e-300).powf(-1.0 / xi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibrate::Rng;

    #[test]
    fn normal_cdf_matches_reference_values() {
        // Abramowitz and Stegun table 26.1.
        for (x, p) in [
            (0.0, 0.5),
            (1.0, 0.841_344_746_068_542_9),
            (-3.0, 0.001_349_898_031_630_09),
            (1.96, 0.975_002_104_851_779_5),
            (-8.0, 6.220_960_574_271_8e-16),
        ] {
            assert!(
                (norm_cdf(x) - p).abs() < 1e-12 * p.max(1e-3),
                "{x}: {}",
                norm_cdf(x)
            );
        }
    }

    #[test]
    fn normal_quantile_inverts_the_cdf() {
        for p in [
            1e-12,
            1e-6,
            0.001,
            0.02,
            0.2,
            0.5,
            0.77,
            0.975,
            0.999,
            1.0 - 1e-9,
        ] {
            let x = norm_inv(p);
            assert!(
                (norm_cdf(x) - p).abs() < 1e-12 * p.min(1.0 - p).max(1e-12) + 1e-14,
                "{p}"
            );
        }
        assert!((norm_inv(0.975) - 1.959_963_984_540_054).abs() < 1e-9);
    }

    #[test]
    fn bivariate_normal_matches_the_closed_form_at_the_origin() {
        // P(X<=0, Y<=0) = 1/4 + asin(rho) / (2 pi) (Sheppard 1898).
        let rule = gauss_legendre(24);
        for rho in [-0.9, -0.3, 0.0, 0.5, 0.95, 0.999] {
            let exact = 0.25 + f64::asin(rho) / TAU;
            assert!(
                (bivariate_normal_cdf(0.0, 0.0, rho, &rule) - exact).abs() < 1e-9,
                "{rho}"
            );
        }
        // Independence and the comonotone limit.
        assert!(
            (bivariate_normal_cdf(0.3, -0.4, 0.0, &rule) - norm_cdf(0.3) * norm_cdf(-0.4)).abs()
                < 1e-15
        );
        assert!((bivariate_normal_cdf(0.3, 0.3, 0.999_999, &rule) - norm_cdf(0.3)).abs() < 1e-3);
    }

    #[test]
    fn tetrachoric_recovers_the_correlation() {
        let rule = gauss_legendre(24);
        for (t1, t2, rho) in [
            (-0.3, 0.2, 0.7),
            (0.8, -0.5, 0.2),
            (0.0, 0.0, -0.4),
            (-0.4, -0.3, 0.97),
        ] {
            let p = bivariate_normal_cdf(t1, t2, rho, &rule);
            assert!(
                (tetrachoric(t1, t2, p, &rule) - rho).abs() < 1e-6,
                "{t1} {t2} {rho}"
            );
        }
    }

    #[test]
    fn cholesky_and_eigen_agree_with_a_known_matrix() {
        let a = [4.0, 2.0, 0.6, 2.0, 3.0, 0.5, 0.6, 0.5, 2.0];
        let l = cholesky(&a, 3).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                let v: f64 = (0..3).map(|k| l[i * 3 + k] * l[j * 3 + k]).sum();
                assert!((v - a[i * 3 + j]).abs() < 1e-12);
            }
        }
        let (vals, _) = symmetric_eigen(&a, 3);
        assert!((vals.iter().sum::<f64>() - 9.0).abs() < 1e-10);
        assert!(cholesky(&[1.0, 2.0, 2.0, 1.0], 2).is_none());
        let fixed = clip_to_correlation(&[1.0, 1.2, 1.2, 1.0], 2, 1e-6);
        assert!(cholesky(&fixed, 2).is_some());
        assert!((fixed[0] - 1.0).abs() < 1e-12);
    }

    /// Random correlation-like symmetric positive-definite matrix `B B^T / n + 0.1 I`.
    fn random_spd(n: usize, seed: u64) -> Vec<f64> {
        let mut rng = Rng::new(seed);
        let b: Vec<f64> = (0..n * n).map(|_| rng.normal()).collect();
        let mut a = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..n {
                let s: f64 = (0..n).map(|k| b[i * n + k] * b[j * n + k]).sum();
                a[i * n + j] = s / n as f64 + if i == j { 0.1 } else { 0.0 };
            }
        }
        a
    }

    fn bits(v: &[f64]) -> Vec<u64> {
        v.iter().map(|x| x.to_bits()).collect()
    }

    fn pool(threads: usize) -> rayon::ThreadPool {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
    }

    #[test]
    fn parallel_cholesky_is_bit_identical_to_the_serial_one() {
        for n in [70, 131, 203] {
            let a = random_spd(n, n as u64);
            let reference = cholesky_serial(&a, n).unwrap();
            for threads in [1, 3, 8] {
                let l = pool(threads).install(|| cholesky(&a, n)).unwrap();
                assert_eq!(bits(&l), bits(&reference), "n {n}, {threads} threads");
            }
            // A matrix that is not positive definite fails in both.
            let mut bad = a.clone();
            bad[(n - 3) * n + n - 3] = -1.0;
            assert!(cholesky_serial(&bad, n).is_none());
            assert!(cholesky(&bad, n).is_none());
        }
    }

    #[test]
    fn batched_lower_mul_is_bit_identical_to_single_products() {
        // Large enough for the parallel path (n (n + 1) / 2 x vectors above 2^20).
        let (n, count) = (450, 12);
        let l = cholesky_serial(&random_spd(n, 3), n).unwrap();
        let mut rng = Rng::new(5);
        let xs: Vec<f64> = (0..count * n).map(|_| rng.normal()).collect();
        let mut single = vec![0.0; count * n];
        for (x, y) in xs.chunks_exact(n).zip(single.chunks_exact_mut(n)) {
            lower_mul(&l, n, x, y);
        }
        for threads in [1, 4] {
            let mut many = vec![0.0; count * n];
            pool(threads).install(|| lower_mul_many(&l, n, &xs, &mut many));
            assert_eq!(bits(&many), bits(&single));
        }
    }

    /// The Jacobi eigensolver before the eigenvectors were stored as rows.
    fn symmetric_eigen_columns(a: &[f64], n: usize) -> (Vec<f64>, Vec<f64>) {
        let mut m = a.to_vec();
        let mut v = vec![0.0; n * n];
        for i in 0..n {
            v[i * n + i] = 1.0;
        }
        for _ in 0..60 {
            let off: f64 = (0..n)
                .flat_map(|i| (0..i).map(move |j| (i, j)))
                .map(|(i, j)| m[i * n + j] * m[i * n + j])
                .sum();
            let diag: f64 = (0..n).map(|i| m[i * n + i] * m[i * n + i]).sum();
            if off <= 1e-24 * diag.max(1e-300) {
                break;
            }
            for p in 0..n {
                for q in p + 1..n {
                    let apq = m[p * n + q];
                    if apq.abs() < 1e-300 {
                        continue;
                    }
                    let theta = (m[q * n + q] - m[p * n + p]) / (2.0 * apq);
                    let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                    let t = if theta == 0.0 { 1.0 } else { t };
                    let c = 1.0 / (t * t + 1.0).sqrt();
                    let s = t * c;
                    for k in 0..n {
                        let (akp, akq) = (m[k * n + p], m[k * n + q]);
                        m[k * n + p] = c * akp - s * akq;
                        m[k * n + q] = s * akp + c * akq;
                    }
                    for k in 0..n {
                        let (apk, aqk) = (m[p * n + k], m[q * n + k]);
                        m[p * n + k] = c * apk - s * aqk;
                        m[q * n + k] = s * apk + c * aqk;
                    }
                    for k in 0..n {
                        let (vkp, vkq) = (v[k * n + p], v[k * n + q]);
                        v[k * n + p] = c * vkp - s * vkq;
                        v[k * n + q] = s * vkp + c * vkq;
                    }
                }
            }
        }
        ((0..n).map(|i| m[i * n + i]).collect(), v)
    }

    #[test]
    fn row_stored_eigenvectors_and_clipping_match_the_column_version() {
        let n = 60;
        // An indefinite correlation-like matrix, as the pairwise estimates can be.
        let mut a = random_spd(n, 11);
        for i in 0..n {
            for j in 0..n {
                if i != j {
                    a[i * n + j] *= 1.6;
                }
            }
        }
        let (vals_ref, vecs_ref) = symmetric_eigen_columns(&a, n);
        let (vals, vecs) = symmetric_eigen(&a, n);
        assert_eq!(bits(&vals), bits(&vals_ref));
        assert_eq!(bits(&vecs), bits(&vecs_ref));
        // Clipping as before the change (serial loops over the column-stored vectors).
        let floor = 1e-4;
        let mut reference = vec![0.0; n * n];
        for k in 0..n {
            let lam = vals_ref[k].max(floor);
            for i in 0..n {
                let vik = vecs_ref[i * n + k] * lam;
                for j in 0..n {
                    reference[i * n + j] += vik * vecs_ref[j * n + k];
                }
            }
        }
        let d: Vec<f64> = (0..n)
            .map(|i| reference[i * n + i].max(1e-12).sqrt())
            .collect();
        for i in 0..n {
            for j in 0..n {
                reference[i * n + j] /= d[i] * d[j];
            }
            reference[i * n + i] = 1.0;
        }
        for threads in [1, 4] {
            let clipped = pool(threads).install(|| clip_to_correlation(&a, n, floor));
            assert_eq!(bits(&clipped), bits(&reference));
        }
    }

    #[test]
    fn gpd_fit_recovers_parameters_and_is_a_quantile_pair() {
        let (sigma, xi) = (8.0, 0.2);
        let mut rng = Rng::new(7);
        let mut y: Vec<f64> = (0..20_000)
            .map(|_| gpd_excess(sigma, xi, 1.0 - rng.uniform()))
            .collect();
        let (s, x) = gpd_fit_pwm(&mut y, -0.2, 0.5);
        assert!((s - sigma).abs() < 0.5 && (x - xi).abs() < 0.04, "{s} {x}");
        for ex in [0.01, 0.3, 1.0] {
            let v = gpd_excess(sigma, xi, ex);
            assert!((gpd_survival(sigma, xi, v) - ex).abs() < 1e-12);
        }
    }

    #[test]
    fn quantiles_and_levels_are_consistent() {
        let v: Vec<f32> = (0..1000).map(|i| i as f32).collect();
        assert!((quantile_sorted(&v, 0.5) - 499.5).abs() < 1e-9);
        assert!((empirical_level(&v, 499.0) - 0.4995).abs() < 1e-9);
        let ties = [1.0f32, 1.0, 1.0, 1.0];
        assert!((empirical_level(&ties, 1.0) - 0.5).abs() < 1e-12);
    }
}
