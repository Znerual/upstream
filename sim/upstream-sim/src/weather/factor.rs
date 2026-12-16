//! Factors of the correlated Gaussian fields of the generator: how one day's innovations are made
//! from independent standard normal deviates.
//!
//! - [`FieldFactor::Cholesky`]: the lower Cholesky factor `L` of the innovation covariance
//!   `Sigma` (`n` deviates per day, innovations `L z`): exact.
//! - [`FieldFactor::LowRank`]: `Sigma ~ W W^T + diag(d^2)` with `W` the leading `k` eigen-components
//!   (`W = V_k sqrt(Lambda_k)`) and the diagonal `d^2` the rest of each variance (a "nugget"), so
//!   every variance is kept exactly and the covariances up to the discarded components
//!   (innovations `W x + d * z` with `x` of `k` and `z` of `n` deviates). This is the factor-model
//!   approximation of a spatial covariance (principal components plus independent local noise,
//!   e.g. Wilks 2011, Statistical Methods in the Atmospheric Sciences, 3rd ed., section 12.2) and
//!   costs `n k` instead of `n^2 / 2` per day and in storage.
//!
//! - [`FieldFactor::Sparse`]: the nearest-neighbour (Vecchia) approximation: element `i` is drawn
//!   given at most `m` earlier elements, the ones most correlated with it,
//!   `y_i = sum_j b_ij y_j + d_i z_i` with the regression weights `b_i` and the conditional standard
//!   deviation `d_i` of the exact covariance (Vecchia 1988, Journal of the Royal Statistical
//!   Society B 50, 297-312; Katzfuss and Guinness 2021, Statistical Science 36, 124-141). It keeps
//!   every variance and the correlations with the chosen neighbours exactly; others follow from
//!   chains of neighbours. `n m` per day and in storage.
//!
//! Every form takes the same `n` deviates `z` per vector; the low-rank form takes `k` further
//! deviates `x` from a separate stream, so that a generator with either form draws the same numbers
//! for everything else (common random numbers: the forms can be compared realisation by
//! realisation).
//!
//! The leading components are found by randomised subspace iteration (Halko, Martinsson and Tropp
//! 2011, SIAM Review 53, 217-288, algorithms 4.4 and 5.3) on products with `L` and `L^T`, so the
//! covariance itself is never formed.

use rayon::prelude::*;

use super::numeric::{lower_mul, lower_mul_many_t, sum_start, symmetric_eigen_rows};
use crate::calibrate::Rng;

/// How one field's innovations are made from standard normal deviates.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldFactor {
    /// Lower Cholesky factor, `n x n` row-major (zero above the diagonal).
    Cholesky { n: usize, l: Vec<f64> },
    /// `W` (`n x k` row-major) and the nugget standard deviations `d` (`n`).
    LowRank {
        n: usize,
        k: usize,
        w: Vec<f64>,
        d: Vec<f64>,
    },
    /// Neighbour indices `idx` (`n x m`, each below its row; unused slots have weight 0), weights
    /// `b` (`n x m`) and conditional standard deviations `d` (`n`).
    Sparse {
        n: usize,
        m: usize,
        idx: Vec<u32>,
        b: Vec<f64>,
        d: Vec<f64>,
    },
}

impl FieldFactor {
    /// Number of field elements.
    pub fn n(&self) -> usize {
        match self {
            Self::Cholesky { n, .. } | Self::LowRank { n, .. } | Self::Sparse { n, .. } => *n,
        }
    }

    /// Extra standard normal deviates per innovation vector (besides the `n` of every form).
    pub fn extra_deviates(&self) -> usize {
        match self {
            Self::Cholesky { .. } | Self::Sparse { .. } => 0,
            Self::LowRank { k, .. } => *k,
        }
    }

    /// Short description, for example `Cholesky 6080` or `rank 200 + nugget`.
    pub fn describe(&self) -> String {
        match self {
            Self::Cholesky { n, .. } => format!("Cholesky {n}"),
            Self::LowRank { n, k, .. } => format!("rank {k} of {n} + nugget"),
            Self::Sparse { n, m, .. } => format!("{m} neighbours of {n}"),
        }
    }

    /// The innovations `y` of one vector from `n` deviates `z` and [`Self::extra_deviates`]
    /// deviates `x`.
    pub fn apply(&self, z: &[f64], x: &[f64], y: &mut [f64]) {
        match self {
            Self::Cholesky { n, l } => lower_mul(l, *n, z, y),
            Self::LowRank { n, k, w, d } => {
                for i in 0..*n {
                    let row = &w[i * k..(i + 1) * k];
                    let s: f64 = row.iter().zip(&x[..*k]).map(|(a, b)| a * b).sum();
                    y[i] = s + d[i] * z[i];
                }
            }
            Self::Sparse { n, m, idx, b, d } => {
                for i in 0..*n {
                    let mut s = d[i] * z[i];
                    for c in 0..*m {
                        let w = b[i * m + c];
                        if w != 0.0 {
                            s += w * y[idx[i * m + c] as usize];
                        }
                    }
                    y[i] = s;
                }
            }
        }
    }

    /// [`Self::apply`] for `count` vectors stored one after the other in `zs` (`n` each) and `xs`
    /// ([`Self::extra_deviates`] each), with the products element-major: `ys[i * count + v]` is
    /// element `i` of vector `v`. For the Cholesky form this is [`lower_mul_many_t`]
    /// (bit-identical to [`Self::apply`] per vector); the low-rank form sums in the order of
    /// [`Self::apply`] as well, with rows in parallel.
    pub fn apply_many_t(&self, zs: &[f64], xs: &[f64], ys: &mut [f64]) {
        match self {
            Self::Cholesky { n, l } => lower_mul_many_t(l, *n, zs, ys),
            Self::LowRank { n, k, w, d } => {
                let (n, k) = (*n, *k);
                let count = zs.len() / n.max(1);
                if count == 0 {
                    return;
                }
                // Several vectors at once: the sum of every vector runs over the factors in the
                // order of `apply` (the same bits), but the sums advance side by side, where a
                // single one waits for each of its additions. `xt`: groups of LANES vectors, the
                // deviates of a factor together.
                const LANES: usize = 8;
                let start = sum_start();
                let groups = count.div_ceil(LANES);
                let mut xt = vec![0.0; groups * k * LANES];
                for v in 0..count {
                    for (c, x) in xs[v * k..(v + 1) * k].iter().enumerate() {
                        xt[((v / LANES) * k + c) * LANES + v % LANES] = *x;
                    }
                }
                let row = |i: usize, out: &mut [f64]| {
                    let wr = &w[i * k..(i + 1) * k];
                    for (g, o) in out.chunks_mut(LANES).enumerate() {
                        let mut s = [start; LANES];
                        let x = &xt[g * k * LANES..(g + 1) * k * LANES];
                        for (a, x) in wr.iter().zip(x.as_chunks::<LANES>().0) {
                            for (s, x) in s.iter_mut().zip(x) {
                                *s += a * x;
                            }
                        }
                        for (v, (o, s)) in o.iter_mut().zip(s).enumerate() {
                            *o = s + d[i] * zs[(g * LANES + v) * n + i];
                        }
                    }
                };
                if n * k * count < 1 << 18 {
                    for (i, out) in ys[..n * count].chunks_mut(count).enumerate() {
                        row(i, out);
                    }
                } else {
                    ys[..n * count]
                        .par_chunks_mut(count)
                        .enumerate()
                        .for_each(|(i, out)| row(i, out));
                }
            }
            Self::Sparse { n, m, idx, b, d } => {
                // Elements in order (each needs earlier ones), all vectors at once; the
                // arithmetic per vector is that of `apply`.
                let (n, m) = (*n, *m);
                let count = zs.len() / n.max(1);
                for i in 0..n {
                    let (done, rest) = ys.split_at_mut(i * count);
                    let out = &mut rest[..count];
                    for (v, o) in out.iter_mut().enumerate() {
                        *o = d[i] * zs[v * n + i];
                    }
                    for c in 0..m {
                        let (j, w) = (idx[i * m + c] as usize, b[i * m + c]);
                        if w == 0.0 {
                            continue;
                        }
                        let src = &done[j * count..(j + 1) * count];
                        for (o, s) in out.iter_mut().zip(src) {
                            *o += w * s;
                        }
                    }
                }
            }
        }
    }

    /// Variance of every element, `diag(F F^T)`.
    pub fn variances(&self) -> Vec<f64> {
        match self {
            Self::Cholesky { n, l } => (0..*n)
                .map(|i| l[i * n..i * n + i + 1].iter().map(|x| x * x).sum())
                .collect(),
            Self::LowRank { n, k, w, d } => (0..*n)
                .map(|i| w[i * k..(i + 1) * k].iter().map(|x| x * x).sum::<f64>() + d[i] * d[i])
                .collect(),
            Self::Sparse { .. } => self.dense().variances(),
        }
    }

    /// The equivalent lower-triangular factor `A` (`A A^T` is the covariance of the form), from the
    /// responses to unit deviates. For the sparse form only (the others are returned as they are).
    pub fn dense(&self) -> Self {
        match self {
            Self::Sparse { n, .. } => {
                let n = *n;
                // Column j of A is the response to z = e_j; it is zero above j.
                let cols: Vec<Vec<f64>> = (0..n)
                    .into_par_iter()
                    .map(|j| {
                        let mut z = vec![0.0; n];
                        z[j] = 1.0;
                        let mut y = vec![0.0; n];
                        self.apply(&z, &[], &mut y);
                        y
                    })
                    .collect();
                let mut l = vec![0.0; n * n];
                for (j, c) in cols.iter().enumerate() {
                    for i in j..n {
                        l[i * n + j] = c[i];
                    }
                }
                Self::Cholesky { n, l }
            }
            other => other.clone(),
        }
    }

    /// The covariance `F F^T` (`n x n`, row-major).
    pub fn covariance(&self) -> Vec<f64> {
        match self {
            Self::Cholesky { n, l } => {
                let n = *n;
                let mut s = vec![0.0; n * n];
                s.par_chunks_mut(n).enumerate().for_each(|(i, row)| {
                    let li = &l[i * n..i * n + i + 1];
                    for (j, cell) in row[..=i].iter_mut().enumerate() {
                        let lj = &l[j * n..j * n + j + 1];
                        *cell = li[..=j].iter().zip(lj).map(|(a, b)| a * b).sum();
                    }
                });
                for i in 0..n {
                    for j in i + 1..n {
                        s[i * n + j] = s[j * n + i];
                    }
                }
                s
            }
            Self::LowRank { n, k, w, d } => {
                let (n, k) = (*n, *k);
                let mut s = vec![0.0; n * n];
                s.par_chunks_mut(n).enumerate().for_each(|(i, row)| {
                    for (j, cell) in row.iter_mut().enumerate() {
                        *cell = (0..k).map(|a| w[i * k + a] * w[j * k + a]).sum::<f64>()
                            + if i == j { d[i] * d[i] } else { 0.0 };
                    }
                });
                s
            }
            Self::Sparse { .. } => self.dense().covariance(),
        }
    }

    /// Nearest-neighbour (Vecchia) form with at most `m` neighbours per element, chosen among the
    /// earlier elements by the size of their correlation with it in the covariance `Sigma` of
    /// `self`. The weights solve `C_NN b = Sigma_Ni` with `C` the covariance the form itself gives
    /// to the earlier elements (built along, row by row), and `d^2 = Sigma_ii - b . Sigma_Ni`, so
    /// the form reproduces every variance and every covariance with the chosen neighbours exactly
    /// (Vecchia's form with the conditioning on the model's own covariance).
    pub fn sparse(&self, m: usize) -> Self {
        let n = self.n();
        let sigma = self.covariance();
        let m = m.min(n.saturating_sub(1));
        // Neighbours by correlation in Sigma (independent per element).
        let neighbours: Vec<Vec<usize>> = (0..n)
            .into_par_iter()
            .map(|i| {
                let var_i = sigma[i * n + i].max(1e-300);
                let mut cand: Vec<(f64, usize)> = (0..i)
                    .map(|j| {
                        let c = sigma[i * n + j];
                        (c * c / (var_i * sigma[j * n + j].max(1e-300)), j)
                    })
                    .collect();
                let take = m.min(cand.len());
                if take < cand.len() {
                    cand.select_nth_unstable_by(take, |a, b| {
                        b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
                    });
                }
                cand.truncate(take);
                let mut nb: Vec<usize> = cand.into_iter().map(|c| c.1).collect();
                nb.sort_unstable();
                nb
            })
            .collect();
        // The form's own covariance of the elements so far (full symmetric storage).
        let mut c = vec![0.0; n * n];
        let mut idx = vec![0u32; n * m];
        let mut b = vec![0.0; n * m];
        let mut d = vec![0.0; n];
        for i in 0..n {
            let nb = &neighbours[i];
            let k = nb.len();
            let rhs: Vec<f64> = nb.iter().map(|&j| sigma[i * n + j]).collect();
            let w = if k > 0 {
                let mut a = vec![0.0; k * k];
                for (p, &jp) in nb.iter().enumerate() {
                    for (q, &jq) in nb.iter().enumerate() {
                        a[p * k + q] = c[jp * n + jq];
                    }
                }
                let l = super::numeric::cholesky_jittered(&a, k);
                let mut t = rhs.clone();
                for p in 0..k {
                    let s: f64 = (0..p).map(|q| l[p * k + q] * t[q]).sum();
                    t[p] = (t[p] - s) / l[p * k + p];
                }
                for p in (0..k).rev() {
                    let s: f64 = (p + 1..k).map(|q| l[q * k + p] * t[q]).sum();
                    t[p] = (t[p] - s) / l[p * k + p];
                }
                t
            } else {
                Vec::new()
            };
            // Variance the neighbours carry in the form, b^T C_NN b; with an ill-conditioned C_NN
            // (very similar neighbours) the solve is regularised by the jitter, so this is not
            // exactly b . Sigma_Ni: the nugget is taken from it, so that the variance is exact,
            // and the weights are shrunk if they alone would exceed the variance.
            let mut w = w;
            let quad = |w: &[f64]| -> f64 {
                let mut q = 0.0;
                for (p, &jp) in nb.iter().enumerate() {
                    for (r, &jr) in nb.iter().enumerate() {
                        q += w[p] * c[jp * n + jr] * w[r];
                    }
                }
                q
            };
            let mut explained = quad(&w);
            let var_i = sigma[i * n + i];
            if explained > 0.999 * var_i && explained > 0.0 {
                let f = (0.999 * var_i / explained).sqrt();
                w.iter_mut().for_each(|x| *x *= f);
                explained = quad(&w);
            }
            d[i] = (var_i - explained).max(0.0).sqrt();
            for (slot, (&j, &wj)) in nb.iter().zip(&w).enumerate() {
                idx[i * m + slot] = j as u32;
                b[i * m + slot] = wj;
            }
            // Row i of the form's covariance: C_ij = sum_c b_c C_(nb_c) j for j < i.
            let (done, rest) = c.split_at_mut(i * n);
            let row = &mut rest[..n];
            row[..i].par_iter_mut().enumerate().for_each(|(j, cell)| {
                *cell = nb
                    .iter()
                    .zip(&w)
                    .map(|(&q, &wq)| wq * done[q * n + j])
                    .sum();
            });
            row[i] = explained + d[i] * d[i];
            for j in 0..i {
                let v = c[i * n + j];
                c[j * n + i] = v;
            }
        }
        Self::Sparse { n, m, idx, b, d }
    }

    /// Low-rank form with `rank` leading components of the covariance `F F^T` and the nugget that
    /// keeps every variance. `seed` fixes the random start of the subspace iteration, so the
    /// result is reproducible. Returns the form and the share of the total variance carried by
    /// the components (the rest is in the nugget).
    pub fn low_rank(&self, rank: usize, seed: u64) -> (Self, f64) {
        let n = self.n();
        let k = rank.min(n);
        let variances = self.variances();
        let total: f64 = variances.iter().sum();
        let (vectors, values) = leading_eigen(self, k, seed);
        // W = V sqrt(Lambda), row-major n x k.
        let mut w = vec![0.0; n * k];
        for (c, (v, &lam)) in vectors.iter().zip(&values).enumerate() {
            let s = lam.max(0.0).sqrt();
            for i in 0..n {
                w[i * k + c] = v[i] * s;
            }
        }
        let d: Vec<f64> = (0..n)
            .map(|i| {
                let explained: f64 = w[i * k..(i + 1) * k].iter().map(|x| x * x).sum();
                (variances[i] - explained).max(0.0).sqrt()
            })
            .collect();
        let share = values.iter().map(|v| v.max(0.0)).sum::<f64>() / total.max(1e-300);
        (Self::LowRank { n, k, w, d }, share)
    }
}

/// `y_v = F F^T x_v` for vectors stored one after the other (each of length `n`).
fn covariance_times(f: &FieldFactor, xs: &[Vec<f64>]) -> Vec<Vec<f64>> {
    if let FieldFactor::Sparse { .. } = f {
        return covariance_times(&f.dense(), xs);
    }
    match f {
        FieldFactor::Cholesky { n, l } => {
            let n = *n;
            // t_v = L^T x_v: rows of L scanned once per group of vectors.
            const GROUP: usize = 16;
            let t: Vec<Vec<f64>> = xs
                .par_chunks(GROUP)
                .flat_map_iter(|group| {
                    let mut out = vec![vec![0.0; n]; group.len()];
                    for i in 0..n {
                        let row = &l[i * n..i * n + i + 1];
                        for (o, x) in out.iter_mut().zip(group) {
                            let xi = x[i];
                            for (a, b) in o[..=i].iter_mut().zip(row) {
                                *a += b * xi;
                            }
                        }
                    }
                    out
                })
                .collect();
            // y_v = L t_v: rows in parallel.
            let mut rows = vec![vec![0.0; t.len()]; n];
            rows.par_iter_mut().enumerate().for_each(|(i, r)| {
                let row = &l[i * n..i * n + i + 1];
                for (o, tv) in r.iter_mut().zip(&t) {
                    *o = row.iter().zip(tv).map(|(a, b)| a * b).sum();
                }
            });
            (0..t.len())
                .map(|v| rows.iter().map(|r| r[v]).collect())
                .collect()
        }
        FieldFactor::LowRank { n, k, w, d } => {
            let (n, k) = (*n, *k);
            xs.par_iter()
                .map(|x| {
                    let mut c = vec![0.0; k];
                    for i in 0..n {
                        for j in 0..k {
                            c[j] += w[i * k + j] * x[i];
                        }
                    }
                    (0..n)
                        .map(|i| {
                            let s: f64 = (0..k).map(|j| w[i * k + j] * c[j]).sum();
                            s + d[i] * d[i] * x[i]
                        })
                        .collect()
                })
                .collect()
        }
        FieldFactor::Sparse { .. } => unreachable!("converted above"),
    }
}

/// Orthonormalises vectors in place by classical Gram-Schmidt applied twice ("CGS2", Giraud et
/// al. 2005, Numerische Mathematik 101, 87-100: as accurate as modified Gram-Schmidt with
/// reorthogonalisation), with the projections of each vector computed in parallel.
fn orthonormalise(vs: &mut [Vec<f64>]) {
    for a in 0..vs.len() {
        let (done, rest) = vs.split_at_mut(a);
        let v = &mut rest[0];
        for _ in 0..2 {
            let dots: Vec<f64> = done
                .par_iter()
                .map(|q| q.iter().zip(v.iter()).map(|(x, y)| x * y).sum())
                .collect();
            v.par_iter_mut().enumerate().for_each(|(i, x)| {
                let s: f64 = done.iter().zip(&dots).map(|(q, d)| d * q[i]).sum();
                *x -= s;
            });
        }
        let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        let inv = if norm > 1e-300 { 1.0 / norm } else { 0.0 };
        v.iter_mut().for_each(|x| *x *= inv);
    }
}

/// The `k` leading eigenvectors (unit length) and eigenvalues, largest first, of `F F^T`.
fn leading_eigen(f: &FieldFactor, k: usize, seed: u64) -> (Vec<Vec<f64>>, Vec<f64>) {
    let n = f.n();
    if k == 0 {
        return (Vec::new(), Vec::new());
    }
    let p = (k + 16).min(n);
    let mut rng = Rng::new(seed);
    let mut q: Vec<Vec<f64>> = (0..p)
        .map(|_| (0..n).map(|_| rng.normal()).collect())
        .collect();
    orthonormalise(&mut q);
    // Subspace (power) iterations; the spectra of the fields decay slowly, so a few more than
    // usual.
    for _ in 0..6 {
        q = covariance_times(f, &q);
        orthonormalise(&mut q);
    }
    // Rayleigh-Ritz: B = Q^T Sigma Q, B = U Lambda U^T.
    let sq = covariance_times(f, &q);
    let mut b = vec![0.0; p * p];
    for a in 0..p {
        for c in 0..p {
            b[a * p + c] = q[a].iter().zip(&sq[c]).map(|(x, y)| x * y).sum();
        }
    }
    for a in 0..p {
        for c in 0..a {
            let s = 0.5 * (b[a * p + c] + b[c * p + a]);
            b[a * p + c] = s;
            b[c * p + a] = s;
        }
    }
    let (vals, ut) = symmetric_eigen_rows(&b, p);
    let mut order: Vec<usize> = (0..p).collect();
    order.sort_by(|&a, &c| vals[c].total_cmp(&vals[a]));
    let vectors: Vec<Vec<f64>> = order[..k]
        .iter()
        .map(|&e| {
            let u = &ut[e * p..(e + 1) * p];
            (0..n)
                .map(|i| q.iter().zip(u).map(|(qv, uv)| qv[i] * uv).sum())
                .collect()
        })
        .collect();
    let values = order[..k].iter().map(|&e| vals[e]).collect();
    (vectors, values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::numeric::cholesky;

    /// Covariance with a few strong components and local noise, like the residual fields.
    fn covariance(n: usize) -> Vec<f64> {
        let mut rng = Rng::new(5);
        let comps: Vec<Vec<f64>> = (0..4)
            .map(|c| (0..n).map(|_| rng.normal() / (1.0 + c as f64)).collect())
            .collect();
        let mut s = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..n {
                s[i * n + j] =
                    comps.iter().map(|c| c[i] * c[j]).sum::<f64>() + if i == j { 0.3 } else { 0.0 };
            }
        }
        s
    }

    #[test]
    fn the_low_rank_form_keeps_the_variances_and_the_leading_covariance() {
        let n = 60;
        let s = covariance(n);
        let f = FieldFactor::Cholesky {
            n,
            l: cholesky(&s, n).unwrap(),
        };
        let (lr, share) = f.low_rank(4, 1);
        assert!(share > 0.5 && share < 1.0, "{share}");
        for (a, b) in lr.variances().iter().zip(f.variances()) {
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
        // Off-diagonal covariance of W W^T + D against Sigma: four components carry all of it
        // (the noise is diagonal), up to the subspace accuracy.
        if let FieldFactor::LowRank { k, w, .. } = &lr {
            let mut worst = 0.0f64;
            for i in 0..n {
                for j in 0..i {
                    let c: f64 = (0..*k).map(|a| w[i * k + a] * w[j * k + a]).sum();
                    worst = worst.max((c - s[i * n + j]).abs());
                }
            }
            assert!(worst < 0.05, "{worst}");
        }
        assert_eq!(lr.extra_deviates(), 4);
        assert_eq!(f.low_rank(4, 1).0, lr, "reproducible");
    }

    #[test]
    fn the_sparse_form_keeps_the_variances_and_the_neighbour_covariances() {
        let n = 50;
        let s = covariance(n);
        let f = FieldFactor::Cholesky {
            n,
            l: cholesky(&s, n).unwrap(),
        };
        // With every earlier element as a neighbour the form is exact.
        let exact = f.sparse(n);
        let c = exact.covariance();
        for (a, b) in c.iter().zip(&s) {
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
        let sp = f.sparse(8);
        for (a, b) in sp.variances().iter().zip(f.variances()) {
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
        if let FieldFactor::Sparse { m, idx, b, .. } = &sp {
            let c = sp.covariance();
            for i in 0..n {
                for k in 0..*m {
                    let j = idx[i * m + k] as usize;
                    if b[i * m + k] != 0.0 {
                        assert!((c[i * n + j] - s[i * n + j]).abs() < 1e-9);
                    }
                }
            }
        }
    }

    #[test]
    fn batched_products_equal_single_products() {
        let n = 40;
        let s = covariance(n);
        let f = FieldFactor::Cholesky {
            n,
            l: cholesky(&s, n).unwrap(),
        };
        let (lr, _) = f.low_rank(6, 2);
        let sp = f.sparse(5);
        let mut rng = Rng::new(9);
        let counts = [1, 7, 8, 19];
        for (form, count) in [&f, &lr, &sp]
            .into_iter()
            .flat_map(|f| counts.map(|c| (f, c)))
        {
            let extra = form.extra_deviates();
            let zs: Vec<f64> = (0..n * count).map(|_| rng.normal()).collect();
            let xs: Vec<f64> = (0..extra * count).map(|_| rng.normal()).collect();
            let mut ys = vec![0.0; n * count];
            form.apply_many_t(&zs, &xs, &mut ys);
            for v in 0..count {
                let mut y = vec![0.0; n];
                form.apply(
                    &zs[v * n..(v + 1) * n],
                    &xs[v * extra..(v + 1) * extra],
                    &mut y,
                );
                for i in 0..n {
                    assert_eq!(ys[i * count + v].to_bits(), y[i].to_bits());
                }
            }
        }
    }
}
